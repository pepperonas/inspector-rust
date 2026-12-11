//! The state of one generation job — pure, driven by helper events.
//!
//! `apply` feeds an event, `finish` closes the job with how the helper process
//! ended. Guarantees (tested): overall progress never runs backwards, a
//! `Variant` with an unknown index is ignored, and after `finish` no variant is
//! left `running` or `pending`.

use super::similarity::Similarity;
use super::template::Template;
use music_protocol::{Event, GenerateJob, Phase};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// Fixed cost of one variant on top of its length (text encoding, the eight
/// diffusion steps' constant part, VAE setup). Live: a 10-s variant took
/// ~34 s, the spike's 150-s variants ~124 s → ≈ 25 s + 0.65 s per second.
pub const VARIANT_OVERHEAD_S: f32 = 25.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VariantState {
    Pending,
    Running,
    Done,
    Failed,
    Cancelled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JobState {
    Queued,
    Running,
    Done,
    Failed,
    Cancelled,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VariantRow {
    pub index: u8,
    pub seed: u32,
    pub state: VariantState,
    /// File name inside the job folder (`v0.wav`), once written.
    pub file: Option<String>,
    /// Absolute path for playback (set by the queue, not by the helper).
    pub path: Option<String>,
    pub duration_s: f32,
    pub gen_ms: u64,
    pub peaks: Vec<[f32; 2]>,
    /// The similarity check against the template (file modes, after the
    /// variant was written). `None` = not checked (export refused).
    #[serde(default)]
    pub similarity: Option<Similarity>,
}

/// What the panel may know about a job's template: name and hash, never the
/// path.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TemplateInfo {
    pub file_name: String,
    pub sha256: String,
}

/// How the helper process ended.
#[derive(Debug, Clone, PartialEq)]
pub enum Exit {
    /// The helper said `Done`.
    Ok,
    /// stdout ended without `Done`/`Error`, or the process crashed.
    Died,
    /// The user cancelled.
    Cancelled,
    /// A guard or a helper `Error` stopped it (sentinel).
    Failed(String),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Job {
    pub id: String,
    pub job: GenerateJob,
    /// `text`, `like` or `meta`.
    pub mode: String,
    /// The template of a file-mode job (name + hash only).
    #[serde(default)]
    pub template: Option<TemplateInfo>,
    /// The analysed template, kept for the similarity check — never sent to
    /// the panel and never to the generate process.
    #[serde(skip)]
    pub check: Option<Arc<Template>>,
    /// The similarity check of the finished variants is running.
    #[serde(default)]
    pub checking: bool,
    pub state: JobState,
    pub phase: Option<Phase>,
    /// 0..1 over all variants, monotonic.
    pub progress: f32,
    pub variants: Vec<VariantRow>,
    pub error: Option<String>,
    /// The sentence for `error` (filled by the queue).
    pub message: Option<String>,
    pub created_ms: i64,
    pub started_ms: Option<i64>,
    pub finished_ms: Option<i64>,
    /// When the model was loaded (ms since start), for the estimate.
    pub load_ms: Option<u64>,
}

impl Job {
    pub fn new(job: GenerateJob, mode: &str, now_ms: i64) -> Job {
        let variants = job
            .seeds
            .iter()
            .enumerate()
            .map(|(i, s)| VariantRow {
                index: i as u8,
                seed: *s,
                state: VariantState::Pending,
                file: None,
                path: None,
                duration_s: 0.0,
                gen_ms: 0,
                peaks: Vec::new(),
                similarity: None,
            })
            .collect();
        Job {
            id: job.job_id.clone(),
            job,
            mode: mode.to_string(),
            template: None,
            check: None,
            checking: false,
            state: JobState::Queued,
            phase: None,
            progress: 0.0,
            variants,
            error: None,
            message: None,
            created_ms: now_ms,
            started_ms: None,
            finished_ms: None,
            load_ms: None,
        }
    }

    /// Attaches the analysed template of a file-mode job.
    pub fn with_template(mut self, t: Arc<Template>) -> Job {
        self.template = Some(TemplateInfo { file_name: t.file_name.clone(), sha256: t.sha256.clone() });
        self.check = Some(t);
        self
    }

    pub fn start(&mut self, now_ms: i64) {
        if self.state == JobState::Queued {
            self.state = JobState::Running;
            self.started_ms = Some(now_ms);
        }
    }

    fn n(&self) -> usize {
        self.variants.len().max(1)
    }

    fn bump(&mut self, p: f32) {
        if p.is_finite() {
            self.progress = self.progress.max(p.clamp(0.0, 1.0));
        }
    }

    pub fn apply(&mut self, ev: &Event, now_ms: i64) {
        if !matches!(self.state, JobState::Running | JobState::Queued) {
            return;
        }
        self.start(now_ms);
        match ev {
            Event::Progress { phase, variant, done, total, .. } => {
                self.phase = Some(*phase);
                if *phase == Phase::Load {
                    if *total > 0 && done >= total && self.load_ms.is_none() {
                        self.load_ms = self.started_ms.map(|s| (now_ms - s).max(0) as u64);
                    }
                    return;
                }
                let i = *variant as usize;
                let Some(v) = self.variants.get_mut(i) else { return };
                if v.state == VariantState::Pending {
                    v.state = VariantState::Running;
                }
                let frac = match phase {
                    Phase::Write => 1.0,
                    _ if *total > 0 => (*done as f32 / *total as f32).clamp(0.0, 1.0),
                    _ => 0.0,
                };
                let p = (i as f32 + frac) / self.n() as f32;
                self.bump(p);
            }
            Event::Variant { index, seed, file_name, duration_s, gen_ms, peaks } => {
                let i = *index as usize;
                let n = self.n();
                let Some(v) = self.variants.get_mut(i) else { return };
                if v.state == VariantState::Done {
                    return;
                }
                v.state = VariantState::Done;
                v.seed = *seed;
                v.file = Some(file_name.clone());
                v.duration_s = *duration_s;
                v.gen_ms = *gen_ms;
                v.peaks = peaks.clone();
                self.bump((i + 1) as f32 / n as f32);
            }
            Event::Error { error } => {
                if self.error.is_none() {
                    self.error = Some(error.clone());
                }
            }
            Event::Done | Event::Ready { .. } | Event::Analysis(_) => {}
        }
    }

    pub fn finish(&mut self, exit: Exit, now_ms: i64) {
        if matches!(self.state, JobState::Done | JobState::Failed | JobState::Cancelled) {
            return;
        }
        let (state, leftover) = match &exit {
            Exit::Ok if self.error.is_none() && self.variants.iter().all(|v| v.state == VariantState::Done) => {
                (JobState::Done, VariantState::Failed)
            }
            Exit::Ok => {
                if self.error.is_none() {
                    self.error = Some("music.helper_died".into());
                }
                (JobState::Failed, VariantState::Failed)
            }
            Exit::Died => {
                if self.error.is_none() {
                    self.error = Some("music.helper_died".into());
                }
                (JobState::Failed, VariantState::Failed)
            }
            Exit::Cancelled => (JobState::Cancelled, VariantState::Cancelled),
            Exit::Failed(e) => {
                // A guard's reason beats whatever the killed helper said last.
                self.error = Some(e.clone());
                (JobState::Failed, VariantState::Failed)
            }
        };
        for v in &mut self.variants {
            if matches!(v.state, VariantState::Pending | VariantState::Running) {
                v.state = leftover;
            }
        }
        if state == JobState::Done {
            self.progress = 1.0;
        }
        self.state = state;
        self.phase = None;
        self.finished_ms = Some(now_ms);
    }

    #[cfg(test)]
    pub fn is_finished(&self) -> bool {
        matches!(self.state, JobState::Done | JobState::Failed | JobState::Cancelled)
    }

    /// Seconds of generation per second of music beyond the fixed cost per
    /// variant ([`VARIANT_OVERHEAD_S`]) — what the estimate scales with the
    /// length. `None` without a finished variant.
    pub fn slope(&self) -> Option<f32> {
        let done: Vec<&VariantRow> =
            self.variants.iter().filter(|v| v.state == VariantState::Done && v.duration_s > 0.0).collect();
        if done.is_empty() {
            return None;
        }
        let sum: f32 = done
            .iter()
            .map(|v| ((v.gen_ms as f32 / 1000.0 - VARIANT_OVERHEAD_S).max(0.0) / v.duration_s).clamp(0.1, 5.0))
            .sum();
        Some(sum / done.len() as f32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn job(n: usize) -> Job {
        let g = GenerateJob {
            job_id: "j1".into(),
            caption: "deep house".into(),
            bpm: Some(122),
            key: None,
            time_signature: 4,
            duration_s: 10.0,
            seeds: (1..=n as u32).collect(),
            steps: music_protocol::STEPS,
        };
        Job::new(g, "text", 0)
    }

    fn prog(phase: Phase, variant: u8, done: u32, total: u32) -> Event {
        Event::Progress { phase, variant, of: 2, done, total }
    }

    fn variant(index: u8) -> Event {
        Event::Variant {
            index,
            seed: index as u32 + 1,
            file_name: format!("v{index}.wav"),
            duration_s: 10.0,
            gen_ms: 8000,
            peaks: vec![[-0.5, 0.5]],
        }
    }

    #[test]
    fn progress_runs_over_both_variants_and_never_backwards() {
        let mut j = job(2);
        j.apply(&prog(Phase::Load, 0, 0, 1), 10);
        assert_eq!(j.state, JobState::Running);
        assert_eq!(j.progress, 0.0);
        j.apply(&prog(Phase::Generate, 0, 500, 1000), 20);
        assert!((j.progress - 0.25).abs() < 1e-6);
        // A later generate tick of the same variant with a smaller value.
        j.apply(&prog(Phase::Generate, 0, 100, 1000), 30);
        assert!((j.progress - 0.25).abs() < 1e-6, "went backwards: {}", j.progress);
        j.apply(&variant(0), 40);
        assert!((j.progress - 0.5).abs() < 1e-6);
        // Variant 1 starts at 0 of its own range: still 0.5 overall.
        j.apply(&prog(Phase::Generate, 1, 0, 1000), 50);
        assert!((j.progress - 0.5).abs() < 1e-6);
        j.apply(&prog(Phase::Decode, 1, 900, 1000), 60);
        assert!((j.progress - 0.95).abs() < 1e-6);
        j.apply(&variant(1), 70);
        j.apply(&Event::Done, 71);
        j.finish(Exit::Ok, 72);
        assert_eq!(j.state, JobState::Done);
        assert_eq!(j.progress, 1.0);
    }

    #[test]
    fn load_time_is_recorded_once() {
        let mut j = job(2);
        j.apply(&prog(Phase::Load, 0, 0, 1), 1000);
        j.apply(&prog(Phase::Load, 0, 1, 1), 21000);
        assert_eq!(j.load_ms, Some(20000));
    }

    #[test]
    fn unknown_variant_index_is_ignored() {
        let mut j = job(2);
        j.apply(&variant(7), 1);
        j.apply(&prog(Phase::Generate, 9, 500, 1000), 2);
        assert!(j.variants.iter().all(|v| v.state == VariantState::Pending));
        assert_eq!(j.progress, 0.0);
    }

    #[test]
    fn a_dead_helper_fails_every_unfinished_variant() {
        let mut j = job(3);
        j.apply(&variant(0), 1);
        j.apply(&prog(Phase::Generate, 1, 300, 1000), 2);
        j.finish(Exit::Died, 3);
        assert_eq!(j.state, JobState::Failed);
        assert_eq!(j.error.as_deref(), Some("music.helper_died"));
        let states: Vec<VariantState> = j.variants.iter().map(|v| v.state).collect();
        assert_eq!(states, [VariantState::Done, VariantState::Failed, VariantState::Failed]);
    }

    #[test]
    fn cancel_marks_the_rest_cancelled() {
        let mut j = job(2);
        j.apply(&prog(Phase::Generate, 0, 300, 1000), 2);
        j.finish(Exit::Cancelled, 3);
        assert_eq!(j.state, JobState::Cancelled);
        assert!(j.variants.iter().all(|v| v.state == VariantState::Cancelled));
    }

    #[test]
    fn nothing_stays_running_after_any_finish() {
        for exit in [Exit::Ok, Exit::Died, Exit::Cancelled, Exit::Failed("music.disk_abort".into())] {
            let mut j = job(4);
            j.apply(&variant(0), 1);
            j.apply(&prog(Phase::Generate, 1, 10, 1000), 2);
            j.finish(exit.clone(), 3);
            assert!(j.is_finished(), "{exit:?}");
            assert!(
                j.variants.iter().all(|v| !matches!(v.state, VariantState::Pending | VariantState::Running)),
                "{exit:?} left {:?}",
                j.variants
            );
        }
    }

    #[test]
    fn ok_exit_without_all_variants_is_a_failure_and_a_guard_reason_wins() {
        let mut j = job(2);
        j.apply(&variant(0), 1);
        j.finish(Exit::Ok, 2);
        assert_eq!(j.state, JobState::Failed);

        let mut j = job(2);
        j.apply(&Event::Error { error: "music.internal:RuntimeError".into() }, 1);
        j.finish(Exit::Failed("music.footprint_abort".into()), 2);
        assert_eq!(j.error.as_deref(), Some("music.footprint_abort"));
    }

    #[test]
    fn helper_error_then_exit_keeps_the_helper_reason() {
        let mut j = job(2);
        j.apply(&Event::Error { error: "music.weights_missing".into() }, 1);
        j.finish(Exit::Died, 2);
        assert_eq!(j.error.as_deref(), Some("music.weights_missing"));
        assert_eq!(j.state, JobState::Failed);
    }

    #[test]
    fn events_after_finish_change_nothing() {
        let mut j = job(2);
        j.finish(Exit::Cancelled, 1);
        j.apply(&variant(0), 2);
        assert!(j.variants.iter().all(|v| v.state == VariantState::Cancelled));
    }

    #[test]
    fn slope_takes_the_fixed_cost_off_before_scaling() {
        let mut j = job(2);
        assert_eq!(j.slope(), None);
        // 8 s for 10 s of music: all of it is fixed cost → the floor.
        j.apply(&variant(0), 1);
        assert!((j.slope().unwrap() - 0.1).abs() < 1e-6);
        let mut j = job(2);
        j.apply(
            &Event::Variant { index: 0, seed: 1, file_name: "v0.wav".into(), duration_s: 150.0, gen_ms: 124_000, peaks: vec![] },
            1,
        );
        assert!((j.slope().unwrap() - 0.66).abs() < 1e-6);
    }
}
