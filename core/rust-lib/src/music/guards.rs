//! Start and abort rules for a generation job — pure.
//!
//! Measured in the spike: a 150-s job peaks at ~11.5 GB phys_footprint and
//! drives memory pressure to critical on every run. So a job starts only with
//! enough free disk (swap lands on the data volume), never while pressure is
//! already critical, never next to a transcription (whisper needs ~1.5 GB
//! more) or a running setup. **During** a run critical pressure is expected and
//! is not a reason to stop; the hard stops are the disk and the helper's own
//! footprint.

/// Free space a job needs to start.
pub const START_FREE: u64 = super::MIN_FREE_RESERVE;
/// Below this the running job is stopped.
pub const ABORT_FREE: u64 = super::ABORT_FREE;
/// The helper's phys_footprint ceiling (spike maximum 11.8 GB).
pub const FOOTPRINT_ABORT: u64 = 14_000_000_000;
/// `kern.memorystatus_vm_pressure_level` for critical.
pub const PRESSURE_CRITICAL: u8 = 4;

/// May a job start now? `busy` = a setup or another helper is running.
pub fn may_start(free_bytes: u64, pressure: Option<u8>, transcribe_busy: bool, busy: bool) -> Result<(), &'static str> {
    if busy {
        return Err("music.busy");
    }
    if transcribe_busy {
        return Err("music.transcribe_busy");
    }
    if free_bytes < START_FREE {
        return Err("music.disk_low");
    }
    if pressure == Some(PRESSURE_CRITICAL) {
        return Err("music.memory_critical");
    }
    Ok(())
}

/// Must the running job stop? Checked every 0.5 s by the watchdog.
pub fn must_abort(free_bytes: Option<u64>, footprint_bytes: Option<u64>) -> Option<&'static str> {
    if free_bytes.is_some_and(|f| f < ABORT_FREE) {
        return Some("music.disk_abort");
    }
    if footprint_bytes.is_some_and(|f| f > FOOTPRINT_ABORT) {
        return Some("music.footprint_abort");
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    const GB: u64 = 1_000_000_000;

    #[test]
    fn start_needs_four_and_a_half_gigabytes() {
        assert_eq!(may_start(4_500_000_000, Some(1), false, false), Ok(()));
        assert_eq!(may_start(4_499_999_999, Some(1), false, false), Err("music.disk_low"));
    }

    #[test]
    fn critical_pressure_before_the_start_refuses_warn_does_not() {
        assert_eq!(may_start(20 * GB, Some(4), false, false), Err("music.memory_critical"));
        assert_eq!(may_start(20 * GB, Some(2), false, false), Ok(()));
        assert_eq!(may_start(20 * GB, None, false, false), Ok(()));
    }

    #[test]
    fn transcription_and_another_helper_block() {
        assert_eq!(may_start(20 * GB, Some(1), true, false), Err("music.transcribe_busy"));
        assert_eq!(may_start(20 * GB, Some(1), false, true), Err("music.busy"));
    }

    #[test]
    fn disk_abort_is_strictly_below_three_gigabytes() {
        assert_eq!(must_abort(Some(3 * GB), Some(GB)), None);
        assert_eq!(must_abort(Some(3 * GB - 1), Some(GB)), Some("music.disk_abort"));
    }

    #[test]
    fn footprint_abort_is_strictly_above_fourteen_gigabytes() {
        assert_eq!(must_abort(Some(20 * GB), Some(14 * GB)), None);
        assert_eq!(must_abort(Some(20 * GB), Some(14 * GB + 1)), Some("music.footprint_abort"));
    }

    #[test]
    fn unknown_readings_never_abort() {
        assert_eq!(must_abort(None, None), None);
    }
}
