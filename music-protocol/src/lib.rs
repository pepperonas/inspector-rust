//! Wire protocol between Inspector Rust and its `ir_music` Python helper.
//!
//! One JSON object per line in both directions: commands carry a `"cmd"` tag,
//! events an `"event"` tag. `encode` never emits a line break inside the
//! object (serde_json escapes `\n` in strings), so a line is always one
//! message. `music-helper/ir_music/protocol.py` mirrors these names; a test in
//! the app (`music::tests`) keeps the two in step.
//!
//! **The legal core of the music feature lives in [`GenerateJob`]:** a
//! generation job carries prompt text, numbers and seeds — never a path, never
//! audio, not even an output location (the helper writes into the working
//! directory the app gives it). A template file can only ever reach the
//! helper through [`Command::Analyze`], which a `--mode generate` process
//! refuses. The tests in `tests.rs` pin the exact field set.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Shortest track the app asks for (seconds).
pub const MIN_DURATION_S: f32 = 10.0;
/// Longest track: 150 s is what the spike measured on a 16 GB Mac. Longer
/// lengths need a new measurement first.
pub const MAX_DURATION_S: f32 = 150.0;
/// Fewest variants per job.
pub const MIN_VARIANTS: usize = 2;
/// Most variants per job.
pub const MAX_VARIANTS: usize = 4;
/// Diffusion steps of the turbo model — fixed.
pub const STEPS: u8 = 8;
/// Longest prompt (characters).
pub const MAX_CAPTION_CHARS: usize = 500;
/// Tempo range the app offers.
pub const MIN_BPM: u16 = 40;
pub const MAX_BPM: u16 = 220;

/// A musical key: 12 tonics × major/minor. Sharps only (ASCII `#`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Key {
    CMajor,
    CSharpMajor,
    DMajor,
    DSharpMajor,
    EMajor,
    FMajor,
    FSharpMajor,
    GMajor,
    GSharpMajor,
    AMajor,
    ASharpMajor,
    BMajor,
    CMinor,
    CSharpMinor,
    DMinor,
    DSharpMinor,
    EMinor,
    FMinor,
    FSharpMinor,
    GMinor,
    GSharpMinor,
    AMinor,
    ASharpMinor,
    BMinor,
}

impl Key {
    /// All 24 keys, majors first, tonics in chromatic order from C.
    pub const ALL: [Key; 24] = [
        Key::CMajor,
        Key::CSharpMajor,
        Key::DMajor,
        Key::DSharpMajor,
        Key::EMajor,
        Key::FMajor,
        Key::FSharpMajor,
        Key::GMajor,
        Key::GSharpMajor,
        Key::AMajor,
        Key::ASharpMajor,
        Key::BMajor,
        Key::CMinor,
        Key::CSharpMinor,
        Key::DMinor,
        Key::DSharpMinor,
        Key::EMinor,
        Key::FMinor,
        Key::FSharpMinor,
        Key::GMinor,
        Key::GSharpMinor,
        Key::AMinor,
        Key::ASharpMinor,
        Key::BMinor,
    ];

    /// Pitch class of the tonic (C = 0).
    pub fn tonic(self) -> u8 {
        (Key::ALL.iter().position(|k| *k == self).unwrap_or(0) % 12) as u8
    }

    pub fn is_minor(self) -> bool {
        Key::ALL.iter().position(|k| *k == self).unwrap_or(0) >= 12
    }

    /// The spelling ACE-Step accepts (`acestep/constants.py`
    /// `VALID_KEYSCALES`: note + optional ASCII `#` + ` major`/` minor`).
    pub fn as_acestep(self) -> String {
        const NOTES: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
        let mode = if self.is_minor() { "minor" } else { "major" };
        format!("{} {}", NOTES[self.tonic() as usize], mode)
    }
}

/// The only thing a generation process ever receives. **Text, numbers and
/// seeds only** — no `PathBuf`, no audio, no file reference, not even for the
/// output. `deny_unknown_fields`: a job carrying anything else (say a
/// `reference_audio`) is refused at decode time.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GenerateJob {
    pub job_id: String,
    pub caption: String,
    pub bpm: Option<u16>,
    pub key: Option<Key>,
    pub time_signature: u8,
    pub duration_s: f32,
    pub seeds: Vec<u32>,
    pub steps: u8,
}

impl GenerateJob {
    /// Checks every field against the limits above. Returns a `music.*`
    /// sentinel on the first problem.
    pub fn validate(&self) -> Result<(), &'static str> {
        if self.job_id.is_empty()
            || self.job_id.len() > 64
            || !self.job_id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        {
            return Err("music.bad_job_id");
        }
        let n = self.caption.chars().count();
        if n == 0 || n > MAX_CAPTION_CHARS || self.caption.chars().any(|c| c.is_control()) {
            return Err("music.bad_caption");
        }
        if let Some(b) = self.bpm {
            if !(MIN_BPM..=MAX_BPM).contains(&b) {
                return Err("music.bad_bpm");
            }
        }
        if ![2u8, 3, 4, 6].contains(&self.time_signature) {
            return Err("music.bad_time_signature");
        }
        if !self.duration_s.is_finite() || !(MIN_DURATION_S..=MAX_DURATION_S).contains(&self.duration_s) {
            return Err("music.bad_duration");
        }
        if !(MIN_VARIANTS..=MAX_VARIANTS).contains(&self.seeds.len()) {
            return Err("music.bad_variants");
        }
        if self.steps != STEPS {
            return Err("music.bad_steps");
        }
        Ok(())
    }
}

/// Phases a helper reports progress for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    Load,
    Generate,
    Decode,
    Write,
    Analyze,
}

/// Beat-synchronous features for the similarity check (template and variants).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Features {
    pub chroma: Vec<[f32; 12]>,
    /// The melody note per beat. Version 2: a MIDI note number from the
    /// contour tracker; version 1 (no `version` field): a pitch class 0..11
    /// from the old skyline rule. The check never compares two versions.
    pub melody: Vec<Option<u8>>,
    pub rhythm: Vec<[f32; 4]>,
    /// Encoding of `melody` (see there). Missing in data from before stage
    /// 3b, which reads as 1.
    #[serde(default = "features_v1")]
    pub version: u8,
}

/// The current melody encoding of [`Features`].
pub const FEATURES_VERSION: u8 = 2;

fn features_v1() -> u8 {
    1
}

/// Measured numbers of one audio file — never the audio itself.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Analysis {
    pub duration_s: f32,
    pub bpm: f32,
    pub bpm_confidence: f32,
    pub key: Option<Key>,
    pub key_confidence: f32,
    pub lufs: f32,
    pub energy: f32,
    pub brightness_hz: f32,
    pub beats_s: Vec<f32>,
    pub downbeat_phase: u8,
    pub boundaries_s: Vec<f32>,
    pub section_energy: Vec<f32>,
    pub features: Option<Features>,
}

/// App → helper.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum Command {
    /// Check the environment → `Ready`, then `Done`.
    Probe,
    /// Only accepted by a `--mode generate` process.
    Generate(GenerateJob),
    /// Only accepted by a `--mode analyze` process. `tempo_hint` (the
    /// template's tempo when a variant is checked against it) keeps the beat
    /// tracker within ±12 % of it, so a copy and its template land on the same
    /// beat grid even when a tracker would lock onto half or two thirds of the
    /// tempo.
    Analyze {
        path: PathBuf,
        want_features: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        tempo_hint: Option<f32>,
    },
    Shutdown,
}

/// Helper → app.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum Event {
    Ready { helper_version: String, torch: String, mps: bool, cuda: bool, python: String },
    Progress { phase: Phase, variant: u8, of: u8, done: u32, total: u32 },
    /// `file_name` is relative to the helper's working directory.
    Variant {
        index: u8,
        seed: u32,
        file_name: String,
        duration_s: f32,
        gen_ms: u64,
        peaks: Vec<[f32; 2]>,
    },
    Analysis(Analysis),
    Done,
    /// A `music.*` sentinel — never a raw message that could carry user data.
    Error { error: String },
}

/// One message as a single `\n`-terminated line.
pub fn encode<T: Serialize>(v: &T) -> String {
    let mut s = serde_json::to_string(v).unwrap_or_else(|_| {
        serde_json::to_string(&Event::Error { error: "music.encode".into() }).unwrap_or_default()
    });
    s.push('\n');
    s
}

pub fn decode_command(line: &str) -> Result<Command, String> {
    serde_json::from_str(line.trim()).map_err(|e| e.to_string())
}

pub fn decode_event(line: &str) -> Result<Event, String> {
    serde_json::from_str(line.trim()).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests;
