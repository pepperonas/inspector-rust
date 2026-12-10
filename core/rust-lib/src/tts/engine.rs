//! The two voices behind one trait: OpenAI's speech API (cloud) and the
//! macOS `say` command (local). `render` tries the chosen engine and falls
//! back to the local one on any cloud failure, with a note saying why.
//!
//! Request building and the fallback order are pure and tested; the HTTP
//! call sits behind `Transport` so a fake can stand in.

use super::audio;
use super::lang::TtsLang;
use super::text::Segment;
use super::voices::Voice;
use crate::ai_tasks::provider::HttpRequest;
use serde::Serialize;
use serde_json::json;
use std::path::{Path, PathBuf};
use std::time::Duration;

pub const OPENAI_MODEL: &str = "gpt-4o-mini-tts";
pub const OPENAI_URL: &str = "https://api.openai.com/v1/audio/speech";
/// OpenAI voices offered in the settings.
pub const OPENAI_VOICES: &[&str] =
    &["alloy", "ash", "ballad", "coral", "echo", "fable", "nova", "onyx", "sage", "shimmer", "verse"];
/// Pieces requested at the same time.
pub const PARALLEL: usize = 3;
/// Silence between two pieces of the local engine.
pub const PIECE_PAUSE_MS: u32 = 350;
/// `say` speaks about this many words per minute at speed 1.0.
pub const SAY_BASE_WPM: f32 = 185.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum EngineId {
    Cloud,
    Local,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum AudioKind {
    Mp3,
    Wav,
}

/// A finished rendering.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rendered {
    pub path: PathBuf,
    pub kind: AudioKind,
    pub engine: EngineId,
    /// Set when the cloud failed and the local voice took over: the reason.
    pub note: Option<String>,
}

pub trait TtsEngine: Sync {
    fn id(&self) -> EngineId;
    /// Write the audio for `segs` next to `stem` (the engine picks the
    /// extension) and say which file and kind it wrote.
    fn synthesize(&self, segs: &[Segment], stem: &Path) -> Result<(PathBuf, AudioKind), String>;
}

/// Try `primary`, fall back to `local` on any error (the error becomes the
/// note). Without a primary the local engine runs directly.
pub fn render(primary: Option<&dyn TtsEngine>, local: &dyn TtsEngine, segs: &[Segment], stem: &Path) -> Result<Rendered, String> {
    if segs.is_empty() {
        return Err("tts.err.empty".into());
    }
    let mut note = None;
    if let Some(p) = primary {
        match p.synthesize(segs, stem) {
            Ok((path, kind)) => return Ok(Rendered { path, kind, engine: p.id(), note: None }),
            Err(e) => note = Some(e),
        }
    }
    let (path, kind) = local.synthesize(segs, stem)?;
    Ok(Rendered { path, kind, engine: local.id(), note })
}

// ── Cloud (OpenAI) ───────────────────────────────────────────────────────────

/// How the voice should sound, per language; a tempo wish rides along
/// because `gpt-4o-mini-tts` ignores the `speed` parameter.
pub fn instructions(l: TtsLang, speed: f32) -> String {
    let base = match l {
        TtsLang::De => "Sprich natürliches, klares Hochdeutsch mit ruhiger, freundlicher Betonung, wie ein Sprecher, der einen Text vorliest.",
        TtsLang::En => "Speak natural, clear English with a calm, friendly tone, like a narrator reading a text aloud.",
    };
    let tempo = if speed >= 1.15 {
        match l {
            TtsLang::De => " Sprich zügig.",
            TtsLang::En => " Speak at a brisk pace.",
        }
    } else if speed <= 0.85 {
        match l {
            TtsLang::De => " Sprich langsam und deutlich.",
            TtsLang::En => " Speak slowly and clearly.",
        }
    } else {
        ""
    };
    format!("{base}{tempo}")
}

/// The request for one piece. The key goes in the `Authorization` header
/// only — never into the URL or the body.
pub fn speech_request(key: &str, voice: &str, seg: &Segment, speed: f32) -> HttpRequest {
    HttpRequest {
        url: OPENAI_URL.into(),
        headers: vec![("authorization", format!("Bearer {key}")), ("content-type", "application/json".into())],
        body: json!({
            "model": OPENAI_MODEL,
            "input": seg.text,
            "voice": voice,
            "instructions": instructions(seg.lang, speed),
            "response_format": "mp3",
        }),
    }
}

/// Sends a request and returns the response bytes, or an error sentinel.
pub trait Transport: Sync {
    fn send(&self, req: &HttpRequest) -> Result<Vec<u8>, String>;
}

pub struct UreqTransport;

impl Transport for UreqTransport {
    fn send(&self, req: &HttpRequest) -> Result<Vec<u8>, String> {
        let agent = ureq::AgentBuilder::new().timeout(Duration::from_secs(120)).build();
        let mut call = agent.post(&req.url);
        for (k, v) in &req.headers {
            call = call.set(k, v);
        }
        match call.send_string(&req.body.to_string()) {
            Ok(resp) => {
                let mut buf = Vec::new();
                std::io::Read::read_to_end(&mut resp.into_reader(), &mut buf).map_err(|_| "tts.err.cloud_net".to_string())?;
                Ok(buf)
            }
            Err(ureq::Error::Status(code, _)) => Err(format!("tts.err.cloud_status:{code}")),
            Err(ureq::Error::Transport(_)) => Err("tts.err.cloud_net".into()),
        }
    }
}

pub struct CloudEngine<'a> {
    pub key: String,
    pub voice_de: String,
    pub voice_en: String,
    pub speed: f32,
    pub transport: &'a dyn Transport,
}

impl CloudEngine<'_> {
    fn voice(&self, l: TtsLang) -> &str {
        let v = match l {
            TtsLang::De => &self.voice_de,
            TtsLang::En => &self.voice_en,
        };
        if OPENAI_VOICES.contains(&v.as_str()) {
            v
        } else {
            "alloy"
        }
    }

    /// The MP3 bytes of every piece, in order, at most `PARALLEL` at once.
    pub fn fetch(&self, segs: &[Segment]) -> Result<Vec<Vec<u8>>, String> {
        let mut out: Vec<Vec<u8>> = Vec::with_capacity(segs.len());
        for group in segs.chunks(PARALLEL) {
            let results: Vec<Result<Vec<u8>, String>> = std::thread::scope(|s| {
                let handles: Vec<_> = group
                    .iter()
                    .map(|seg| {
                        let req = speech_request(&self.key, self.voice(seg.lang), seg, self.speed);
                        s.spawn(move || self.transport.send(&req))
                    })
                    .collect();
                handles.into_iter().map(|h| h.join().unwrap_or_else(|_| Err("tts.err.cloud_net".into()))).collect()
            });
            for r in results {
                let bytes = r?;
                if bytes.is_empty() {
                    return Err("tts.err.cloud_empty".into());
                }
                out.push(bytes);
            }
        }
        Ok(out)
    }
}

impl TtsEngine for CloudEngine<'_> {
    fn id(&self) -> EngineId {
        EngineId::Cloud
    }
    fn synthesize(&self, segs: &[Segment], stem: &Path) -> Result<(PathBuf, AudioKind), String> {
        let parts = self.fetch(segs)?;
        let path = stem.with_extension("mp3");
        std::fs::write(&path, audio::concat_mp3(&parts)).map_err(|_| "tts.err.write".to_string())?;
        Ok((path, AudioKind::Mp3))
    }
}

// ── Local (macOS `say`) ──────────────────────────────────────────────────────

/// Paragraph breaks become a `say` pause command.
pub fn say_text(text: &str) -> String {
    text.replace("\n\n", " [[slnc 450]] ")
}

pub fn say_rate(speed: f32) -> u32 {
    (SAY_BASE_WPM * speed.clamp(0.5, 2.0)).round() as u32
}

pub struct LocalEngine {
    pub voice_de: Option<Voice>,
    pub voice_en: Option<Voice>,
    pub speed: f32,
}

impl LocalEngine {
    fn voice(&self, l: TtsLang) -> Option<&Voice> {
        match l {
            TtsLang::De => self.voice_de.as_ref().or(self.voice_en.as_ref()),
            TtsLang::En => self.voice_en.as_ref().or(self.voice_de.as_ref()),
        }
    }
}

impl TtsEngine for LocalEngine {
    fn id(&self) -> EngineId {
        EngineId::Local
    }

    fn synthesize(&self, segs: &[Segment], stem: &Path) -> Result<(PathBuf, AudioKind), String> {
        if !cfg!(target_os = "macos") {
            return Err("tts.err.local_unsupported".into());
        }
        let mut parts = Vec::with_capacity(segs.len());
        for (i, seg) in segs.iter().enumerate() {
            let txt = stem.with_extension(format!("{i}.txt"));
            let wav = stem.with_extension(format!("{i}.wav"));
            std::fs::write(&txt, say_text(&seg.text)).map_err(|_| "tts.err.write".to_string())?;
            let mut cmd = std::process::Command::new("/usr/bin/say");
            if let Some(v) = self.voice(seg.lang) {
                cmd.arg("-v").arg(&v.name);
            }
            // Text from a file: a text starting with "-" can't become an option.
            let status = cmd
                .arg("-r")
                .arg(say_rate(self.speed).to_string())
                .arg("--file-format=WAVE")
                .arg("--data-format=LEI16@22050")
                .arg("-o")
                .arg(&wav)
                .arg("-f")
                .arg(&txt)
                .status();
            let _ = std::fs::remove_file(&txt);
            match status {
                Ok(s) if s.success() => {}
                _ => return Err("tts.err.local".into()),
            }
            let bytes = std::fs::read(&wav).map_err(|_| "tts.err.local".to_string())?;
            let _ = std::fs::remove_file(&wav);
            parts.push(bytes);
        }
        let joined = audio::concat_wav(&parts, PIECE_PAUSE_MS)?;
        let path = stem.with_extension("wav");
        std::fs::write(&path, joined).map_err(|_| "tts.err.write".to_string())?;
        Ok((path, AudioKind::Wav))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    fn seg(l: TtsLang, t: &str) -> Segment {
        Segment { lang: l, text: t.into() }
    }

    #[test]
    fn the_key_travels_only_in_the_header() {
        let r = speech_request("sk-SECRET", "nova", &seg(TtsLang::De, "Hallo"), 1.0);
        assert_eq!(r.url, OPENAI_URL);
        assert!(!r.url.contains("SECRET"));
        assert!(!r.body.to_string().contains("SECRET"));
        assert!(r.headers.iter().any(|(k, v)| *k == "authorization" && v == "Bearer sk-SECRET"));
        assert_eq!(r.body["model"], OPENAI_MODEL);
        assert_eq!(r.body["response_format"], "mp3");
        assert_eq!(r.body["voice"], "nova");
        assert_eq!(r.body["input"], "Hallo");
        assert!(r.body["instructions"].as_str().unwrap().contains("Hochdeutsch"));
        assert!(r.body.get("speed").is_none(), "gpt-4o-mini-tts ignores speed");
    }

    #[test]
    fn instructions_follow_language_and_tempo() {
        assert!(instructions(TtsLang::En, 1.0).contains("English"));
        assert!(instructions(TtsLang::De, 1.3).contains("zügig"));
        assert!(instructions(TtsLang::En, 0.7).contains("slowly"));
    }

    struct Fake {
        fail: bool,
        seen: Mutex<Vec<String>>,
    }
    impl Transport for Fake {
        fn send(&self, req: &HttpRequest) -> Result<Vec<u8>, String> {
            self.seen.lock().unwrap().push(req.body["input"].as_str().unwrap().to_string());
            if self.fail {
                Err("tts.err.cloud_status:401".into())
            } else {
                Ok(req.body["input"].as_str().unwrap().as_bytes().to_vec())
            }
        }
    }

    struct FakeLocal;
    impl TtsEngine for FakeLocal {
        fn id(&self) -> EngineId {
            EngineId::Local
        }
        fn synthesize(&self, _segs: &[Segment], stem: &Path) -> Result<(PathBuf, AudioKind), String> {
            Ok((stem.with_extension("wav"), AudioKind::Wav))
        }
    }

    fn cloud(t: &Fake) -> CloudEngine<'_> {
        CloudEngine { key: "k".into(), voice_de: "nova".into(), voice_en: "bogus".into(), speed: 1.0, transport: t }
    }

    #[test]
    fn pieces_come_back_in_order() {
        let t = Fake { fail: false, seen: Mutex::new(vec![]) };
        let segs: Vec<Segment> = (0..7).map(|i| seg(TtsLang::De, &format!("p{i}"))).collect();
        let parts = cloud(&t).fetch(&segs).unwrap();
        let got: Vec<String> = parts.iter().map(|b| String::from_utf8(b.clone()).unwrap()).collect();
        assert_eq!(got, (0..7).map(|i| format!("p{i}")).collect::<Vec<_>>());
        assert_eq!(t.seen.lock().unwrap().len(), 7);
        // An unknown voice falls back to a real one.
        assert_eq!(cloud(&t).voice(TtsLang::En), "alloy");
    }

    #[test]
    fn a_cloud_failure_falls_back_to_the_local_voice() {
        let dir = std::env::temp_dir().join(format!("ir-tts-fb-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let t = Fake { fail: true, seen: Mutex::new(vec![]) };
        let c = cloud(&t);
        let r = render(Some(&c), &FakeLocal, &[seg(TtsLang::De, "Hallo")], &dir.join("x")).unwrap();
        assert_eq!(r.engine, EngineId::Local);
        assert_eq!(r.note.as_deref(), Some("tts.err.cloud_status:401"));
        // A working cloud is used and leaves no note.
        let ok = Fake { fail: false, seen: Mutex::new(vec![]) };
        let c = cloud(&ok);
        let r = render(Some(&c), &FakeLocal, &[seg(TtsLang::De, "Hallo")], &dir.join("y")).unwrap();
        assert_eq!(r.engine, EngineId::Cloud);
        assert_eq!(r.kind, AudioKind::Mp3);
        assert!(r.note.is_none());
        assert_eq!(std::fs::read(&r.path).unwrap(), b"Hallo");
        // Nothing to read is an error, not an empty file.
        assert!(render(None, &FakeLocal, &[], &dir.join("z")).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn say_helpers() {
        assert_eq!(say_text("a\n\nb"), "a [[slnc 450]] b");
        assert_eq!(say_rate(1.0), 185);
        assert_eq!(say_rate(10.0), 370);
    }
}
