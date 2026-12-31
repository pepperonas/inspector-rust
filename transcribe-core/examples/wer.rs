//! Word error rate of a Whisper model on recorded speech — how the dictation
//! model was chosen (docs/transcribe.md → "Which model").
//!
//! `cargo run --release -p transcribe-core --example wer -- <model.bin> <clips.tsv> [prompt]`
//! `clips.tsv`: `<path to 16 kHz mono wav>\t<reference text>` per line. Uses
//! the engine's own final decode (beam search, forced German).

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
fn main() {
    use transcribe_core::decode::DecodeOpts;
    use transcribe_core::protocol::Lang;
    use transcribe_core::queue::JobKind;
    use transcribe_core::text::normalize;

    let args: Vec<String> = std::env::args().skip(1).collect();
    let [model, tsv, rest @ ..] = args.as_slice() else {
        eprintln!("usage: wer <model.bin> <clips.tsv> [prompt]");
        std::process::exit(2);
    };
    let engine = transcribe_core::engine::Engine::load(std::path::Path::new(model)).expect("model");
    let mut stream = engine.new_stream().expect("state");
    let opts = DecodeOpts {
        kind: JobKind::Final,
        lang: Lang::De,
        last_lang: None,
        prompt: rest.first().cloned().unwrap_or_default(),
        threads: 4,
        careful: false,
    };
    let (mut errors, mut words, mut audio_s) = (0usize, 0usize, 0f32);
    let mut decode = std::time::Duration::ZERO;
    for line in std::fs::read_to_string(tsv).expect("tsv").lines() {
        let Some((path, reference)) = line.split_once('\t') else { continue };
        let mut r = hound::WavReader::open(path).expect("wav");
        let spec = r.spec();
        assert_eq!((spec.sample_rate, spec.channels), (16_000, 1), "{path}");
        let samples: Vec<f32> = match spec.sample_format {
            hound::SampleFormat::Float => r.samples::<f32>().map(|s| s.expect("sample")).collect(),
            hound::SampleFormat::Int => r.samples::<i16>().map(|s| s.expect("sample") as f32 / 32768.0).collect(),
        };
        audio_s += samples.len() as f32 / 16_000.0;
        let t = std::time::Instant::now();
        let got = stream.decode(&samples, &opts).expect("decode").text;
        decode += t.elapsed();
        let (a, b) = (normalize(reference), normalize(&got));
        let (a, b): (Vec<&str>, Vec<&str>) = (a.split(' ').collect(), b.split(' ').collect());
        let e = distance(&a, &b);
        if e > 0 {
            println!("{e}\tREF {reference}\n\tGOT {got}");
        }
        errors += e;
        words += a.len();
    }
    println!(
        "WER {:.2} % ({errors}/{words} words), {:.0} s audio in {:.1} s",
        100.0 * errors as f64 / words.max(1) as f64,
        audio_s,
        decode.as_secs_f32()
    );
}

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
fn distance(a: &[&str], b: &[&str]) -> usize {
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.iter().enumerate() {
        let mut cur = vec![i + 1];
        for (j, y) in b.iter().enumerate() {
            cur.push((prev[j + 1] + 1).min(cur[j] + 1).min(prev[j] + usize::from(x != y)));
        }
        prev = cur;
    }
    prev[b.len()]
}

#[cfg(not(all(target_os = "macos", target_arch = "aarch64")))]
fn main() {
    eprintln!("Apple Silicon only");
}
