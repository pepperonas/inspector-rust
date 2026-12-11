//! Export of generated music. Stage 3 holds only the gate every export
//! command must pass first (stage 4 adds the export itself and a source pin
//! that its first statement calls [`export_allowed`]).
//!
//! **Fail closed:** a variant made from a template ("like"/"meta") is
//! exportable only with a similarity result that says `clear`. No result (the
//! check failed or has not run), `too_close` and `unverified` (the check
//! cannot vouch for it — see `similarity::CALIBRATED`) all refuse. Only text
//! mode — where the spec accepts the residual risk and says so in the panel
//! and the receipt — needs no check. An unknown mode counts as a file mode.

use super::similarity::{Similarity, Verdict};

// The export (stage 4) calls this before writing a file; until then only
// the tests and the panel's mirror (`lib/music.ts::exportBlock`) use it.
#[allow(dead_code)]
pub fn export_allowed(mode: &str, similarity: Option<&Similarity>) -> Result<(), &'static str> {
    if mode == "text" {
        return Ok(());
    }
    match similarity.map(|s| s.verdict) {
        Some(Verdict::Clear) => Ok(()),
        Some(Verdict::TooClose) => Err("music.too_close"),
        Some(Verdict::Unverified) | None => Err("music.not_checked"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sim(verdict: Verdict, score: f32) -> Similarity {
        Similarity { score, threshold: 1.0, melody: 0.1, harmony: 0.2, window_beat: 0, verdict, calibrated: true }
    }

    #[test]
    fn text_mode_needs_no_check() {
        assert_eq!(export_allowed("text", None), Ok(()));
    }

    #[test]
    fn a_file_mode_without_a_result_is_refused() {
        for mode in ["like", "meta", "something-new", ""] {
            assert_eq!(export_allowed(mode, None), Err("music.not_checked"), "{mode}");
        }
    }

    #[test]
    fn the_verdict_decides_not_the_score() {
        assert_eq!(export_allowed("like", Some(&sim(Verdict::TooClose, 0.2))), Err("music.too_close"));
        assert_eq!(export_allowed("meta", Some(&sim(Verdict::Unverified, 0.1))), Err("music.not_checked"));
        assert_eq!(export_allowed("like", Some(&sim(Verdict::Clear, 0.4))), Ok(()));
    }
}
