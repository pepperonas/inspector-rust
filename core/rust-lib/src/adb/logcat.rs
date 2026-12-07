//! Logcat stream for the Android-Werkbank (v0.286.0).
//!
//! One `adb -s <serial> logcat -v threadtime [-b …]` process at a time. A
//! reader thread parses every line ([`parse_line`]), keeps the newest
//! [`RING`] lines in memory and sends new ones to the window in batches
//! ([`EVENT`], at most ~10 per second). The window filters on its own copy,
//! so changing a filter re-applies to everything already received (ADBOSS
//! only filtered lines arriving after the change).

use std::collections::VecDeque;
use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter};

use super::{adb_path, valid_serial, ERR_NO_ADB};

pub const EVENT: &str = "adb-logcat";
pub const EVENT_END: &str = "adb-logcat-end";
/// Lines kept in memory (also what a re-opened window gets back).
pub const RING: usize = 50_000;
/// Batches go out at most this often.
const BATCH_EVERY: Duration = Duration::from_millis(100);
/// Buffers `logcat -b` accepts here.
pub const BUFFERS: [&str; 5] = ["main", "system", "crash", "events", "radio"];

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct LogLine {
    pub seq: u64,
    /// "12-07 19:49:19.021"
    pub time: String,
    pub pid: u32,
    pub tid: u32,
    /// V D I W E F (A = assert, shown as F); '-' for a line logcat didn't format.
    pub level: char,
    pub tag: String,
    pub msg: String,
}

/// Pure: one `threadtime` line. `None` for `--------- beginning of …` and
/// empty lines; anything else unparsable comes back as a level '-' line
/// with the whole text as message (a multi-line message keeps its parts).
pub fn parse_line(raw: &str, seq: u64) -> Option<LogLine> {
    let line = raw.trim_end_matches(['\r', '\n']);
    if line.trim().is_empty() || line.starts_with("--------- ") {
        return None;
    }
    let other = || LogLine {
        seq,
        time: String::new(),
        pid: 0,
        tid: 0,
        level: '-',
        tag: String::new(),
        msg: line.to_string(),
    };
    let mut it = line.split_whitespace();
    let (Some(date), Some(clock), Some(pid), Some(tid), Some(level)) = (it.next(), it.next(), it.next(), it.next(), it.next())
    else {
        return Some(other());
    };
    let shape_ok = date.len() == 5 && date.as_bytes()[2] == b'-' && clock.contains(':');
    let (Ok(pid), Ok(tid)) = (pid.parse::<u32>(), tid.parse::<u32>()) else { return Some(other()) };
    let lv = level.chars().next().unwrap_or('-');
    if !shape_ok || level.len() != 1 || !"VDIWEFA".contains(lv) {
        return Some(other());
    }
    // The rest after the level letter: "<tag padded>: <message>".
    let after_level = {
        let idx = line.find(&format!(" {level} ")).map(|i| i + 3).unwrap_or(line.len());
        &line[idx..]
    };
    let (tag, msg) = match after_level.find(": ") {
        Some(i) => (after_level[..i].trim(), &after_level[i + 2..]),
        None => match after_level.strip_suffix(':') {
            Some(t) => (t.trim(), ""),
            None => ("", after_level),
        },
    };
    Some(LogLine {
        seq,
        time: format!("{date} {clock}"),
        pid,
        tid,
        level: if lv == 'A' { 'F' } else { lv },
        tag: tag.to_string(),
        msg: msg.to_string(),
    })
}

/// Pure: argv for the stream (after `adb`). Unknown buffers are dropped.
pub fn stream_args(serial: &str, buffers: &[String]) -> Result<Vec<String>, String> {
    if !valid_serial(serial) {
        return Err("invalid serial".into());
    }
    let mut a = vec!["-s".into(), serial.into(), "logcat".into(), "-v".into(), "threadtime".into()];
    let bufs: Vec<&str> = BUFFERS.iter().copied().filter(|b| buffers.iter().any(|x| x == b)).collect();
    if !bufs.is_empty() {
        a.push("-b".into());
        a.push(bufs.join(","));
    }
    Ok(a)
}

#[derive(Serialize, Clone)]
pub struct Batch {
    pub gen: u64,
    pub lines: Vec<LogLine>,
}

#[derive(Default)]
pub struct LogcatState {
    child: parking_lot::Mutex<Option<Child>>,
    ring: Arc<parking_lot::Mutex<VecDeque<LogLine>>>,
    /// Bumped per start; batches of an older stream are ignored by the window.
    gen: Arc<AtomicU64>,
    serial: parking_lot::Mutex<Option<String>>,
}

#[derive(Serialize)]
pub struct LogcatStatus {
    pub running: bool,
    pub serial: Option<String>,
    pub gen: u64,
    pub lines: Vec<LogLine>,
}

impl LogcatState {
    pub fn running(&self) -> bool {
        let mut g = self.child.lock();
        match g.as_mut().map(|c| c.try_wait()) {
            Some(Ok(None)) => true,
            Some(_) => {
                *g = None;
                false
            }
            None => false,
        }
    }

    /// Everything kept so far (a window that opens later starts here).
    pub fn status(&self) -> LogcatStatus {
        LogcatStatus {
            running: self.running(),
            serial: self.serial.lock().clone(),
            gen: self.gen.load(Ordering::SeqCst),
            lines: self.ring.lock().iter().cloned().collect(),
        }
    }

    pub fn start(&self, app: &AppHandle, serial: &str, buffers: &[String]) -> Result<u64, String> {
        let args = stream_args(serial, buffers)?;
        let adb = adb_path().ok_or(ERR_NO_ADB)?;
        self.stop();
        let mut child = Command::new(adb)
            .args(&args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("logcat: {e}"))?;
        let stdout = child.stdout.take().ok_or("logcat: no output")?;
        let gen = self.gen.fetch_add(1, Ordering::SeqCst) + 1;
        self.ring.lock().clear();
        *self.serial.lock() = Some(serial.to_string());
        *self.child.lock() = Some(child);

        let ring = self.ring.clone();
        let gen_now = self.gen.clone();
        let app = app.clone();
        std::thread::Builder::new()
            .name("ir-adb-logcat".into())
            .spawn(move || {
                let mut reader = BufReader::new(stdout);
                let mut seq = 0u64;
                let mut pending: Vec<LogLine> = Vec::new();
                let mut last = Instant::now();
                let mut buf = Vec::new();
                loop {
                    buf.clear();
                    match reader.read_until(b'\n', &mut buf) {
                        Ok(0) | Err(_) => break,
                        Ok(_) => {}
                    }
                    if gen_now.load(Ordering::SeqCst) != gen {
                        return;
                    }
                    let text = String::from_utf8_lossy(&buf);
                    if let Some(l) = parse_line(&text, seq) {
                        seq += 1;
                        {
                            let mut r = ring.lock();
                            if r.len() >= RING {
                                r.pop_front();
                            }
                            r.push_back(l.clone());
                        }
                        pending.push(l);
                    }
                    if !pending.is_empty() && last.elapsed() >= BATCH_EVERY {
                        let _ = app.emit(EVENT, Batch { gen, lines: std::mem::take(&mut pending) });
                        last = Instant::now();
                    }
                }
                if !pending.is_empty() {
                    let _ = app.emit(EVENT, Batch { gen, lines: pending });
                }
                if gen_now.load(Ordering::SeqCst) == gen {
                    let _ = app.emit(EVENT_END, gen);
                }
            })
            .map_err(|e| e.to_string())?;
        Ok(gen)
    }

    pub fn stop(&self) {
        if let Some(mut c) = self.child.lock().take() {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

/// `logcat -c` — empties the phone's buffers (and ours).
pub fn clear_device(state: &LogcatState, serial: &str) -> Result<(), String> {
    if !valid_serial(serial) {
        return Err("invalid serial".into());
    }
    super::run(&["-s", serial, "logcat", "-c"], super::T_FAST)?;
    state.ring.lock().clear();
    Ok(())
}

/// `pidof <pkg>` → the app's process ids (an app can run several).
pub fn pids_of(serial: &str, pkg: &str) -> Result<Vec<u32>, String> {
    if !valid_serial(serial) || !super::valid_package(pkg) {
        return Err("invalid package".into());
    }
    let out = super::shell(serial, &format!("pidof {pkg}"), super::T_FAST).unwrap_or_default();
    Ok(out.split_whitespace().filter_map(|p| p.parse().ok()).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_threadtime_lines_from_a_real_phone() {
        let l = parse_line("12-07 19:49:19.021  2427  2427 I cnss-daemon: nl80211_response_handler: cmd 103", 7).unwrap();
        assert_eq!(l.seq, 7);
        assert_eq!(l.time, "12-07 19:49:19.021");
        assert_eq!((l.pid, l.tid, l.level), (2427, 2427, 'I'));
        assert_eq!(l.tag, "cnss-daemon");
        assert_eq!(l.msg, "nl80211_response_handler: cmd 103", "only the first ': ' splits");
        let padded = parse_line("12-07 19:49:19.068  5604  5604 I adbd    : adbd service requested", 0).unwrap();
        assert_eq!(padded.tag, "adbd");
        assert_eq!(padded.msg, "adbd service requested");
        let dotted = parse_line("12-07 19:49:19.062  1276  6896 I android.system.suspend-service: !@SystemSuspend", 0).unwrap();
        assert_eq!(dotted.tag, "android.system.suspend-service");
    }

    #[test]
    fn section_marks_vanish_and_odd_lines_survive() {
        assert!(parse_line("--------- beginning of main\n", 0).is_none());
        assert!(parse_line("   \n", 0).is_none());
        let odd = parse_line("\tat com.example.Foo.bar(Foo.java:12)", 3).unwrap();
        assert_eq!(odd.level, '-');
        assert_eq!(odd.msg, "\tat com.example.Foo.bar(Foo.java:12)");
    }

    #[test]
    fn assert_counts_as_fatal_and_empty_messages_parse() {
        let a = parse_line("12-07 10:00:00.000   1   2 A DEBUG: abort", 0).unwrap();
        assert_eq!(a.level, 'F');
        let e = parse_line("12-07 10:00:00.000   1   2 E Tag:", 0).unwrap();
        assert_eq!((e.tag.as_str(), e.msg.as_str()), ("Tag", ""));
    }

    #[test]
    fn stream_args_name_the_device_and_known_buffers_only() {
        let a = stream_args("R5CX", &["crash".into(), "main".into(), "bogus;rm".into()]).unwrap();
        assert_eq!(a, vec!["-s", "R5CX", "logcat", "-v", "threadtime", "-b", "main,crash"]);
        assert_eq!(stream_args("R5CX", &[]).unwrap().len(), 5);
        assert!(stream_args("a b", &[]).is_err());
    }

    /// Read-only, real phone: `IR_ADB_SERIAL=<serial> cargo test -p inspector-rust-core --lib logcat_live -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn logcat_live() {
        let serial = std::env::var("IR_ADB_SERIAL").expect("IR_ADB_SERIAL");
        let out = crate::adb::run(&["-s", &serial, "logcat", "-d", "-v", "threadtime", "-t", "3000"], std::time::Duration::from_secs(20)).unwrap();
        let lines: Vec<LogLine> = out.lines().enumerate().filter_map(|(i, l)| parse_line(l, i as u64)).collect();
        let odd = lines.iter().filter(|l| l.level == '-').count();
        println!("{} lines, {} unformatted", lines.len(), odd);
        for l in lines.iter().filter(|l| l.level == '-').take(5) {
            println!("  odd: {:?}", l.msg.chars().take(100).collect::<String>());
        }
        assert!(lines.len() > 1000);
        assert!(odd * 20 < lines.len(), "almost every line parses");
    }
}
