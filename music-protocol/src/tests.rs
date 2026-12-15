use super::*;
use std::collections::BTreeSet;

fn job() -> GenerateJob {
    GenerateJob {
        job_id: "j-20261211-1".into(),
        caption: "deep house, warm, instrumental".into(),
        bpm: Some(122),
        key: Some(Key::AMinor),
        time_signature: 4,
        duration_s: 90.0,
        seeds: vec![1, 2, 3],
        steps: STEPS,
    }
}

fn job_json() -> serde_json::Map<String, serde_json::Value> {
    match serde_json::to_value(job()).unwrap() {
        serde_json::Value::Object(m) => m,
        _ => panic!("a job serializes to an object"),
    }
}

// ---- legal pins -----------------------------------------------------------

#[test]
fn generate_job_has_exactly_the_allowed_fields() {
    let keys: BTreeSet<String> = job_json().keys().cloned().collect();
    let allowed: BTreeSet<String> =
        ["job_id", "caption", "bpm", "key", "time_signature", "duration_s", "seeds", "steps"]
            .iter()
            .map(|s| s.to_string())
            .collect();
    assert_eq!(keys, allowed, "GenerateJob may carry only text, numbers and seeds");
}

#[test]
fn generate_job_rejects_audio_and_path_fields() {
    for extra in
        ["reference_audio", "src_audio", "audio_codes", "audio", "path", "template", "task_type", "file"]
    {
        let mut m = job_json();
        m.insert(extra.into(), serde_json::Value::String("/tmp/x.wav".into()));
        let plain = serde_json::Value::Object(m.clone()).to_string();
        assert!(serde_json::from_str::<GenerateJob>(&plain).is_err(), "job with `{extra}` must be refused");
        // …and also when it arrives as a command line.
        m.insert("cmd".into(), serde_json::Value::String("generate".into()));
        let line = serde_json::Value::Object(m).to_string();
        assert!(decode_command(&line).is_err(), "generate command with `{extra}` must be refused");
    }
}

#[test]
fn generate_job_source_has_no_path_or_audio_types() {
    let src = include_str!("lib.rs");
    let start = src.find("pub struct GenerateJob {").expect("struct present");
    let end = start + src[start..].find('}').expect("struct closes");
    let body = &src[start..end];
    for forbidden in ["PathBuf", "Path", "Vec<u8>", "Vec<f32>", "Vec<i16>", "[f32"] {
        assert!(!body.contains(forbidden), "GenerateJob must not hold `{forbidden}`");
    }
}

// ---- roundtrips -----------------------------------------------------------

#[test]
fn every_command_roundtrips_on_one_line() {
    let cmds = vec![
        Command::Probe,
        Command::Generate(job()),
        Command::Analyze { path: PathBuf::from("/a/b c.wav"), want_features: true, tempo_hint: None },
        Command::Analyze { path: PathBuf::from("/x.flac"), want_features: false, tempo_hint: Some(122.5) },
        Command::Shutdown,
    ];
    for c in cmds {
        let line = encode(&c);
        assert!(line.ends_with('\n'));
        assert!(!line[..line.len() - 1].contains('\n'));
        assert_eq!(decode_command(&line).unwrap(), c);
    }
}

#[test]
fn every_event_roundtrips_on_one_line() {
    let analysis = Analysis {
        duration_s: 12.5,
        bpm: 122.0,
        bpm_confidence: 0.8,
        key: Some(Key::FSharpMinor),
        key_confidence: 0.6,
        lufs: -9.5,
        energy: 0.4,
        brightness_hz: 2100.0,
        beats_s: vec![0.0, 0.49],
        downbeat_phase: 1,
        boundaries_s: vec![0.0, 6.0],
        section_energy: vec![0.2, 0.7],
        features: Some(Features {
            chroma: vec![[0.1; 12]],
            melody: vec![Some(63), None],
            rhythm: vec![[0.25; 4]],
            version: FEATURES_VERSION,
        }),
    };
    let evs = vec![
        Event::Ready {
            helper_version: "0.297.0".into(),
            torch: "2.10.0".into(),
            mps: true,
            cuda: false,
            python: "3.12.11".into(),
        },
        Event::Progress { phase: Phase::Generate, variant: 1, of: 3, done: 4, total: 8 },
        Event::Variant {
            index: 0,
            seed: 7,
            file_name: "v0.wav".into(),
            duration_s: 90.0,
            gen_ms: 74000,
            peaks: vec![[-0.5, 0.5]],
        },
        Event::Analysis(analysis),
        Event::Done,
        Event::Error { error: "music.mps_unavailable\nsecond".into() },
    ];
    for e in evs {
        let line = encode(&e);
        assert!(!line[..line.len() - 1].contains('\n'), "a line break inside a message: {line}");
        assert_eq!(decode_event(&line).unwrap(), e);
    }
}

#[test]
fn tags_are_snake_case() {
    assert!(encode(&Command::Probe).contains("\"cmd\":\"probe\""));
    assert!(encode(&Command::Generate(job())).contains("\"cmd\":\"generate\""));
    assert!(encode(&Event::Done).contains("\"event\":\"done\""));
    assert!(encode(&Event::Progress { phase: Phase::Load, variant: 0, of: 2, done: 0, total: 1 })
        .contains("\"phase\":\"load\""));
}

// ---- validation -----------------------------------------------------------

#[test]
fn a_valid_job_passes() {
    assert_eq!(job().validate(), Ok(()));
    let mut j = job();
    j.bpm = None;
    j.key = None;
    assert_eq!(j.validate(), Ok(()));
}

#[test]
fn validation_refuses_each_out_of_range_field() {
    type Mutate = Box<dyn Fn(&mut GenerateJob)>;
    let cases: Vec<(Mutate, &str)> = vec![
        (Box::new(|j| j.caption = String::new()), "music.bad_caption"),
        (Box::new(|j| j.caption = "x".repeat(MAX_CAPTION_CHARS + 1)), "music.bad_caption"),
        (Box::new(|j| j.caption = "a\nb".into()), "music.bad_caption"),
        (Box::new(|j| j.bpm = Some(MIN_BPM - 1)), "music.bad_bpm"),
        (Box::new(|j| j.bpm = Some(MAX_BPM + 1)), "music.bad_bpm"),
        (Box::new(|j| j.time_signature = 5), "music.bad_time_signature"),
        (Box::new(|j| j.duration_s = MIN_DURATION_S - 0.1), "music.bad_duration"),
        (Box::new(|j| j.duration_s = MAX_DURATION_S + 0.1), "music.bad_duration"),
        (Box::new(|j| j.duration_s = f32::NAN), "music.bad_duration"),
        (Box::new(|j| j.seeds = vec![1]), "music.bad_variants"),
        (Box::new(|j| j.seeds = vec![1, 2, 3, 4, 5]), "music.bad_variants"),
        (Box::new(|j| j.steps = 9), "music.bad_steps"),
        (Box::new(|j| j.job_id = "../x".into()), "music.bad_job_id"),
        (Box::new(|j| j.job_id = String::new()), "music.bad_job_id"),
    ];
    for (mutate, want) in cases {
        let mut j = job();
        mutate(&mut j);
        assert_eq!(j.validate(), Err(want));
    }
}

#[test]
fn limits_are_inclusive() {
    let mut j = job();
    j.duration_s = MIN_DURATION_S;
    j.seeds = vec![1; MIN_VARIANTS];
    j.bpm = Some(MIN_BPM);
    assert_eq!(j.validate(), Ok(()));
    j.duration_s = MAX_DURATION_S;
    j.seeds = vec![1; MAX_VARIANTS];
    j.bpm = Some(MAX_BPM);
    j.caption = "é".repeat(MAX_CAPTION_CHARS);
    assert_eq!(j.validate(), Ok(()));
}

// ---- keys -----------------------------------------------------------------

#[test]
fn keys_spell_like_acestep_expects() {
    let all: Vec<String> = Key::ALL.iter().map(|k| k.as_acestep()).collect();
    assert_eq!(all.len(), 24);
    assert_eq!(all.iter().collect::<BTreeSet<_>>().len(), 24, "every key spelled differently");
    assert_eq!(Key::AMinor.as_acestep(), "A minor");
    assert_eq!(Key::FSharpMajor.as_acestep(), "F# major");
    assert_eq!(Key::CMajor.as_acestep(), "C major");
    // Shape of acestep/constants.py VALID_KEYSCALES: note, optional '#', space, mode.
    for s in &all {
        let (note, mode) = s.split_once(' ').unwrap();
        assert!(mode == "major" || mode == "minor");
        assert!(note.len() <= 2 && "ABCDEFG".contains(&note[..1]));
        assert!(note.len() == 1 || note.ends_with('#'));
    }
}

#[test]
fn features_without_a_version_read_as_the_old_pitch_class_encoding() {
    let old: Features = serde_json::from_str(r#"{"chroma":[],"melody":[3,null],"rhythm":[]}"#).unwrap();
    assert_eq!(old.version, 1);
    let new: Features = serde_json::from_str(r#"{"chroma":[],"melody":[63],"rhythm":[],"version":2}"#).unwrap();
    assert_eq!(new.version, FEATURES_VERSION);
}
