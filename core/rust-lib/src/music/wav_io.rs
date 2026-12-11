//! Reading and writing RIFF WAV files without a decoder dependency.
//!
//! The library stores every variant as PCM 24-bit 48 kHz stereo (the helper
//! writes it with soundfile), and the export writes the same format. Reading
//! accepts PCM 16/24/32-bit and IEEE float32, mono or stereo (WAVE_FORMAT_PCM,
//! WAVE_FORMAT_IEEE_FLOAT and WAVE_FORMAT_EXTENSIBLE carrying either) — enough
//! for anything the helper or a test writes. Samples are interleaved `f32`
//! in −1..1.

use std::path::Path;

/// Interleaved audio.
#[derive(Debug, Clone, PartialEq)]
pub struct Pcm {
    pub rate: u32,
    pub channels: u16,
    pub samples: Vec<f32>,
}

impl Pcm {
    /// Frames (samples per channel).
    pub fn frames(&self) -> usize {
        if self.channels == 0 {
            0
        } else {
            self.samples.len() / self.channels as usize
        }
    }

    pub fn duration_s(&self) -> f64 {
        if self.rate == 0 {
            0.0
        } else {
            self.frames() as f64 / self.rate as f64
        }
    }
}

const PCM: u16 = 1;
const FLOAT: u16 = 3;
const EXTENSIBLE: u16 = 0xFFFE;

fn u16_at(b: &[u8], i: usize) -> Option<u16> {
    b.get(i..i + 2).map(|s| u16::from_le_bytes([s[0], s[1]]))
}

fn u32_at(b: &[u8], i: usize) -> Option<u32> {
    b.get(i..i + 4).map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}

/// Decodes a WAV file's bytes. Errors are `music.*` sentinels.
pub fn decode(b: &[u8]) -> Result<Pcm, &'static str> {
    if b.len() < 12 || &b[0..4] != b"RIFF" || &b[8..12] != b"WAVE" {
        return Err("music.wav_unreadable");
    }
    let mut i = 12;
    let mut fmt: Option<(u16, u16, u32, u16)> = None;
    let mut data: Option<&[u8]> = None;
    while i + 8 <= b.len() {
        let id = &b[i..i + 4];
        let len = u32_at(b, i + 4).ok_or("music.wav_unreadable")? as usize;
        let start = i + 8;
        let end = start.saturating_add(len).min(b.len());
        let body = &b[start..end];
        if id == b"fmt " {
            let mut tag = u16_at(body, 0).ok_or("music.wav_unreadable")?;
            let ch = u16_at(body, 2).ok_or("music.wav_unreadable")?;
            let rate = u32_at(body, 4).ok_or("music.wav_unreadable")?;
            let bits = u16_at(body, 14).ok_or("music.wav_unreadable")?;
            if tag == EXTENSIBLE {
                // The sub-format GUID starts with the real format tag.
                tag = u16_at(body, 24).ok_or("music.wav_unreadable")?;
            }
            fmt = Some((tag, ch, rate, bits));
        } else if id == b"data" {
            data = Some(body);
        }
        i = start.saturating_add(len).saturating_add(len & 1);
    }
    let (tag, channels, rate, bits) = fmt.ok_or("music.wav_unreadable")?;
    let data = data.ok_or("music.wav_unreadable")?;
    if !(channels == 1 || channels == 2) || rate == 0 {
        return Err("music.wav_unsupported");
    }
    let samples: Vec<f32> = match (tag, bits) {
        (PCM, 16) => data.as_chunks::<2>().0.iter().map(|c| i16::from_le_bytes([c[0], c[1]]) as f32 / 32_768.0).collect(),
        (PCM, 24) => data
            .as_chunks::<3>()
            .0
            .iter()
            .map(|c| ((((c[2] as i32) << 24) | ((c[1] as i32) << 16) | ((c[0] as i32) << 8)) >> 8) as f32 / 8_388_608.0)
            .collect(),
        (PCM, 32) => data
            .as_chunks::<4>()
            .0
            .iter()
            .map(|c| (i32::from_le_bytes([c[0], c[1], c[2], c[3]]) as f64 / 2_147_483_648.0) as f32)
            .collect(),
        (FLOAT, 32) => data.as_chunks::<4>().0.iter().map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect(),
        _ => return Err("music.wav_unsupported"),
    };
    if samples.iter().any(|s| !s.is_finite()) {
        return Err("music.wav_unreadable");
    }
    Ok(Pcm { rate, channels, samples })
}

pub fn read(path: &Path) -> Result<Pcm, &'static str> {
    let b = std::fs::read(path).map_err(|_| "music.wav_unreadable")?;
    decode(&b)
}

/// Encodes 24-bit PCM. Samples outside −1..1 are clipped (the export keeps
/// the true peak at −1 dBTP, so this only guards against rounding).
pub fn encode_24(p: &Pcm) -> Vec<u8> {
    let data_len = p.samples.len() * 3;
    let mut out = Vec::with_capacity(44 + data_len);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&((36 + data_len) as u32).to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&PCM.to_le_bytes());
    out.extend_from_slice(&p.channels.to_le_bytes());
    out.extend_from_slice(&p.rate.to_le_bytes());
    let block = p.channels as u32 * 3;
    out.extend_from_slice(&(p.rate * block).to_le_bytes());
    out.extend_from_slice(&(block as u16).to_le_bytes());
    out.extend_from_slice(&24u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&(data_len as u32).to_le_bytes());
    for &s in &p.samples {
        let v = (s.clamp(-1.0, 1.0) as f64 * 8_388_607.0).round() as i32;
        let b = v.to_le_bytes();
        out.extend_from_slice(&b[0..3]);
    }
    if data_len & 1 == 1 {
        out.push(0);
    }
    out
}

pub fn write_24(path: &Path, p: &Pcm) -> Result<(), &'static str> {
    std::fs::write(path, encode_24(p)).map_err(|_| "music.export_failed")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sine(frames: usize, ch: u16) -> Pcm {
        let mut s = Vec::new();
        for i in 0..frames {
            for c in 0..ch {
                s.push(0.7 * (i as f32 * 0.01 + c as f32).sin());
            }
        }
        Pcm { rate: 48_000, channels: ch, samples: s }
    }

    #[test]
    fn a_24_bit_roundtrip_stays_within_one_lsb() {
        let p = sine(4800, 2);
        let back = decode(&encode_24(&p)).unwrap();
        assert_eq!((back.rate, back.channels, back.frames()), (48_000, 2, 4800));
        let lsb = 1.0 / 8_388_607.0;
        for (a, b) in p.samples.iter().zip(&back.samples) {
            assert!((a - b).abs() <= lsb * 1.01, "{a} vs {b}");
        }
    }

    #[test]
    fn header_sizes_match_the_data() {
        let p = sine(1000, 2);
        let b = encode_24(&p);
        assert_eq!(&b[0..4], b"RIFF");
        assert_eq!(u32_at(&b, 4).unwrap() as usize, b.len() - 8);
        assert_eq!(u32_at(&b, 40).unwrap() as usize, 1000 * 2 * 3);
        assert_eq!(u16_at(&b, 34), Some(24));
        assert_eq!(u32_at(&b, 28), Some(48_000 * 6));
    }

    #[test]
    fn other_sample_formats_are_read() {
        // 16-bit mono: full scale, zero, minus full scale.
        let mut b = Vec::new();
        b.extend_from_slice(b"RIFF\0\0\0\0WAVEfmt ");
        b.extend_from_slice(&16u32.to_le_bytes());
        b.extend_from_slice(&1u16.to_le_bytes());
        b.extend_from_slice(&1u16.to_le_bytes());
        b.extend_from_slice(&44_100u32.to_le_bytes());
        b.extend_from_slice(&88_200u32.to_le_bytes());
        b.extend_from_slice(&2u16.to_le_bytes());
        b.extend_from_slice(&16u16.to_le_bytes());
        b.extend_from_slice(b"data");
        b.extend_from_slice(&6u32.to_le_bytes());
        for v in [i16::MAX, 0, i16::MIN] {
            b.extend_from_slice(&v.to_le_bytes());
        }
        let p = decode(&b).unwrap();
        assert_eq!((p.rate, p.channels), (44_100, 1));
        assert!((p.samples[0] - 1.0).abs() < 1e-4 && p.samples[1] == 0.0 && p.samples[2] == -1.0);
        // Float32 stereo.
        let mut f = b[..20].to_vec();
        f.extend_from_slice(&3u16.to_le_bytes());
        f.extend_from_slice(&2u16.to_le_bytes());
        f.extend_from_slice(&48_000u32.to_le_bytes());
        f.extend_from_slice(&384_000u32.to_le_bytes());
        f.extend_from_slice(&8u16.to_le_bytes());
        f.extend_from_slice(&32u16.to_le_bytes());
        f.extend_from_slice(b"data");
        f.extend_from_slice(&8u32.to_le_bytes());
        f.extend_from_slice(&0.5f32.to_le_bytes());
        f.extend_from_slice(&(-0.25f32).to_le_bytes());
        let p = decode(&f).unwrap();
        assert_eq!(p.samples, vec![0.5, -0.25]);
    }

    #[test]
    fn non_riff_and_odd_formats_are_refused() {
        assert_eq!(decode(b"ID3\x03 not a wav file at all"), Err("music.wav_unreadable"));
        assert_eq!(decode(b""), Err("music.wav_unreadable"));
        let mut b = encode_24(&sine(10, 2));
        b[22] = 6; // six channels
        assert_eq!(decode(&b), Err("music.wav_unsupported"));
    }
}
