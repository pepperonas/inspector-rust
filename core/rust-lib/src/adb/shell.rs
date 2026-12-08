//! Interactive shell of the Android-Werkbank (v0.288.0).
//!
//! `adb -s <serial> shell` (or `shell su` for root) with its stdin piped: no
//! terminal, so there is no prompt and no line editing on the phone — the
//! window sends whole lines and shows what comes back. State like `cd`
//! survives between lines because it is one session. A running command
//! cannot be interrupted (no TTY, no Ctrl+C); "Neu starten" ends the session.

use std::io::{Read, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use serde::Serialize;
use tauri::{AppHandle, Emitter};

use super::{adb_path, valid_serial, ERR_NO_ADB};

pub const EVENT: &str = "adb-shell";
pub const EVENT_END: &str = "adb-shell-end";
/// Longest line the window may send (a pasted script fits, a runaway does not).
pub const MAX_LINE: usize = 16 * 1024;

#[derive(Debug, Clone, Serialize)]
pub struct Chunk {
    pub gen: u64,
    pub text: String,
    pub err: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct ShellStatus {
    pub running: bool,
    pub gen: u64,
    pub root: bool,
    pub serial: Option<String>,
}

#[derive(Default)]
pub struct ShellState {
    gen: Arc<AtomicU64>,
    inner: Mutex<Option<Session>>,
}

struct Session {
    child: Child,
    stdin: ChildStdin,
    root: bool,
    serial: String,
}

/// Remove terminal colour and cursor codes (CSI `ESC [ … letter`, OSC
/// `ESC ] … BEL|ESC \`, single `ESC x`) and carriage returns.
pub fn strip_ansi(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        match c {
            '\u{1b}' => match it.next() {
                Some('[') => {
                    for d in it.by_ref() {
                        if ('@'..='~').contains(&d) {
                            break;
                        }
                    }
                }
                Some(']') => {
                    while let Some(d) = it.next() {
                        if d == '\u{7}' || (d == '\u{1b}' && it.peek() == Some(&'\\')) {
                            if d == '\u{1b}' {
                                it.next();
                            }
                            break;
                        }
                    }
                }
                _ => {}
            },
            '\r' => {}
            c => out.push(c),
        }
    }
    out
}

/// A line the window may send: no NUL, one line, bounded.
pub fn valid_line(line: &str) -> bool {
    line.len() <= MAX_LINE && !line.contains(['\0', '\n', '\r'])
}

impl ShellState {
    pub fn status(&self) -> ShellStatus {
        let g = self.inner.lock().unwrap();
        ShellStatus {
            running: g.is_some(),
            gen: self.gen.load(Ordering::SeqCst),
            root: g.as_ref().is_some_and(|s| s.root),
            serial: g.as_ref().map(|s| s.serial.clone()),
        }
    }

    pub fn stop(&self) {
        if let Some(mut s) = self.inner.lock().unwrap().take() {
            let _ = s.child.kill();
            let _ = s.child.wait();
        }
    }

    pub fn start(&self, app: &AppHandle, serial: &str, root: bool) -> Result<u64, String> {
        if !valid_serial(serial) {
            return Err("adb.bad_serial".into());
        }
        self.stop();
        let adb = adb_path().ok_or_else(|| ERR_NO_ADB.to_string())?;
        let mut args = vec!["-s", serial, "shell"];
        if root {
            args.push("su");
        }
        let mut child = Command::new(adb)
            .args(&args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("adb spawn: {e}"))?;
        let stdin = child.stdin.take().ok_or("no stdin")?;
        let gen = self.gen.fetch_add(1, Ordering::SeqCst) + 1;
        let out = child.stdout.take().ok_or("no stdout")?;
        let err = child.stderr.take().ok_or("no stderr")?;
        let live = Arc::new(AtomicU64::new(2));
        for (stream, is_err) in [(Box::new(out) as Box<dyn Read + Send>, false), (Box::new(err), true)] {
            let app = app.clone();
            let live = live.clone();
            let gens = self.gen.clone();
            std::thread::Builder::new()
                .name("ir-adb-shell".into())
                .spawn(move || {
                    let mut stream = stream;
                    let mut buf = [0u8; 8192];
                    let mut pending: Vec<u8> = Vec::new();
                    loop {
                        match stream.read(&mut buf) {
                            Ok(0) | Err(_) => break,
                            Ok(n) => {
                                pending.extend_from_slice(&buf[..n]);
                                // Keep an incomplete UTF-8 tail for the next read.
                                let cut = match std::str::from_utf8(&pending) {
                                    Ok(_) => pending.len(),
                                    Err(e) => e.valid_up_to(),
                                };
                                if cut == 0 && pending.len() < 4 {
                                    continue;
                                }
                                let cut = if cut == 0 { pending.len() } else { cut };
                                let text = String::from_utf8_lossy(&pending[..cut]).into_owned();
                                pending.drain(..cut);
                                let _ = app.emit(EVENT, Chunk { gen, text: strip_ansi(&text), err: is_err });
                            }
                        }
                    }
                    if !pending.is_empty() {
                        let text = String::from_utf8_lossy(&pending).into_owned();
                        let _ = app.emit(EVENT, Chunk { gen, text: strip_ansi(&text), err: is_err });
                    }
                    // The last of the two readers reports the end (and only
                    // if no newer session replaced this one).
                    if live.fetch_sub(1, Ordering::SeqCst) == 1 && gens.load(Ordering::SeqCst) == gen {
                        let _ = app.emit(EVENT_END, gen);
                    }
                })
                .map_err(|e| e.to_string())?;
        }
        *self.inner.lock().unwrap() = Some(Session { child, stdin, root, serial: serial.to_string() });
        Ok(gen)
    }

    pub fn send(&self, line: &str) -> Result<(), String> {
        if !valid_line(line) {
            return Err("adb.shell.bad_line".into());
        }
        let mut g = self.inner.lock().unwrap();
        let s = g.as_mut().ok_or("adb.shell.not_running")?;
        if let Ok(Some(_)) = s.child.try_wait() {
            *g = None;
            return Err("adb.shell.not_running".into());
        }
        s.stdin
            .write_all(format!("{line}\n").as_bytes())
            .and_then(|_| s.stdin.flush())
            .map_err(|_| "adb.shell.not_running".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_and_cursor_codes_go() {
        assert_eq!(strip_ansi("\u{1b}[1;32mok\u{1b}[0m\r\n"), "ok\n");
        assert_eq!(strip_ansi("\u{1b}]0;title\u{7}x"), "x");
        assert_eq!(strip_ansi("\u{1b}]8;;http://a\u{1b}\\link"), "link");
        assert_eq!(strip_ansi("umlaut ä ✓"), "umlaut ä ✓");
    }

    #[test]
    fn only_single_bounded_lines_are_sent() {
        assert!(valid_line("ls -la /sdcard | head"));
        assert!(!valid_line("a\nb"));
        assert!(!valid_line("a\0b"));
        assert!(!valid_line(&"x".repeat(MAX_LINE + 1)));
    }

    #[test]
    fn sending_without_a_session_says_so() {
        let s = ShellState::default();
        assert_eq!(s.send("id").unwrap_err(), "adb.shell.not_running");
        assert!(!s.status().running);
    }
}
