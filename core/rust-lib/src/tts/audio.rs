//! Joining audio pieces. MP3 frames can be concatenated as they are, as long
//! as only the first piece keeps its ID3 tag; PCM WAV files of one format are
//! joined with a short silence between them. Pure.

/// The bytes after a leading ID3v2 tag.
pub fn strip_id3v2(b: &[u8]) -> &[u8] {
    if b.len() >= 10 && &b[..3] == b"ID3" {
        let size = ((b[6] as usize & 0x7f) << 21)
            | ((b[7] as usize & 0x7f) << 14)
            | ((b[8] as usize & 0x7f) << 7)
            | (b[9] as usize & 0x7f);
        let footer = if b[5] & 0x10 != 0 { 10 } else { 0 };
        let end = (10 + size + footer).min(b.len());
        return &b[end..];
    }
    b
}

/// The bytes before a trailing ID3v1 tag (128 bytes starting with `TAG`).
pub fn strip_id3v1(b: &[u8]) -> &[u8] {
    if b.len() >= 128 && &b[b.len() - 128..b.len() - 125] == b"TAG" {
        return &b[..b.len() - 128];
    }
    b
}

/// One MP3 from pieces: the first keeps its leading tag, the others lose
/// theirs; no piece keeps a trailing v1 tag.
pub fn concat_mp3(parts: &[Vec<u8>]) -> Vec<u8> {
    let mut out = Vec::with_capacity(parts.iter().map(Vec::len).sum());
    for (i, p) in parts.iter().enumerate() {
        let body = strip_id3v1(p);
        out.extend_from_slice(if i == 0 { body } else { strip_id3v2(body) });
    }
    out
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wav<'a> {
    /// The `fmt ` chunk's payload.
    pub fmt: &'a [u8],
    pub data: &'a [u8],
}

impl Wav<'_> {
    #[cfg(test)]
    pub fn channels(&self) -> u16 {
        u16::from_le_bytes([self.fmt[2], self.fmt[3]])
    }
    pub fn rate(&self) -> u32 {
        u32::from_le_bytes([self.fmt[4], self.fmt[5], self.fmt[6], self.fmt[7]])
    }
    pub fn block_align(&self) -> u16 {
        u16::from_le_bytes([self.fmt[12], self.fmt[13]])
    }
}

/// The `fmt ` and `data` chunks of a RIFF/WAVE file.
pub fn parse_wav(b: &[u8]) -> Option<Wav<'_>> {
    if b.len() < 12 || &b[..4] != b"RIFF" || &b[8..12] != b"WAVE" {
        return None;
    }
    let mut pos = 12;
    let mut fmt = None;
    while pos + 8 <= b.len() {
        let id = &b[pos..pos + 4];
        let size = u32::from_le_bytes([b[pos + 4], b[pos + 5], b[pos + 6], b[pos + 7]]) as usize;
        let start = pos + 8;
        let end = start.saturating_add(size).min(b.len());
        if id == b"fmt " && end - start >= 16 {
            fmt = Some(&b[start..end]);
        } else if id == b"data" {
            return Some(Wav { fmt: fmt?, data: &b[start..end] });
        }
        pos = end + (size & 1);
    }
    None
}

/// One WAV from pieces of the same format, `pause_ms` of silence between
/// them. Errors when a piece isn't WAV or has another format.
pub fn concat_wav(parts: &[Vec<u8>], pause_ms: u32) -> Result<Vec<u8>, String> {
    let parsed: Vec<Wav> = parts.iter().map(|p| parse_wav(p).ok_or("tts.err.audio")).collect::<Result<_, _>>()?;
    let first = parsed.first().ok_or("tts.err.audio")?;
    if parsed.iter().any(|w| w.fmt != first.fmt) {
        return Err("tts.err.audio".into());
    }
    let align = first.block_align().max(1) as usize;
    let silence = (first.rate() as usize * pause_ms as usize / 1000) * align;
    let mut data: Vec<u8> = Vec::new();
    for (i, w) in parsed.iter().enumerate() {
        if i > 0 {
            data.extend(std::iter::repeat_n(0u8, silence));
        }
        data.extend_from_slice(w.data);
    }
    let mut out = Vec::with_capacity(44 + data.len());
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&((4 + 8 + first.fmt.len() + 8 + data.len()) as u32).to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&(first.fmt.len() as u32).to_le_bytes());
    out.extend_from_slice(first.fmt);
    out.extend_from_slice(b"data");
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    out.extend_from_slice(&data);
    Ok(out)
}

#[cfg(test)]
pub(crate) fn wav_for_test(rate: u32, samples: &[i16]) -> Vec<u8> {
    let mut fmt = Vec::new();
    fmt.extend_from_slice(&1u16.to_le_bytes()); // PCM
    fmt.extend_from_slice(&1u16.to_le_bytes()); // mono
    fmt.extend_from_slice(&rate.to_le_bytes());
    fmt.extend_from_slice(&(rate * 2).to_le_bytes());
    fmt.extend_from_slice(&2u16.to_le_bytes());
    fmt.extend_from_slice(&16u16.to_le_bytes());
    let data: Vec<u8> = samples.iter().flat_map(|s| s.to_le_bytes()).collect();
    let mut out = Vec::new();
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&((4 + 8 + 16 + 8 + data.len()) as u32).to_le_bytes());
    out.extend_from_slice(b"WAVE");
    // An extra chunk before fmt, like `say` writes (FLLR padding).
    out.extend_from_slice(b"FLLR");
    out.extend_from_slice(&3u32.to_le_bytes());
    out.extend_from_slice(&[0, 0, 0, 0]); // 3 bytes + 1 pad
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&fmt);
    out.extend_from_slice(b"data");
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    out.extend_from_slice(&data);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id3v2(payload: usize) -> Vec<u8> {
        let mut t = b"ID3\x04\x00\x00".to_vec();
        let s = payload;
        t.extend_from_slice(&[((s >> 21) & 0x7f) as u8, ((s >> 14) & 0x7f) as u8, ((s >> 7) & 0x7f) as u8, (s & 0x7f) as u8]);
        t.extend(std::iter::repeat_n(b'x', payload));
        t
    }

    fn v1() -> Vec<u8> {
        let mut t = b"TAG".to_vec();
        t.extend(std::iter::repeat_n(0u8, 125));
        t
    }

    #[test]
    fn mp3_keeps_the_tag_only_on_the_first_piece() {
        let frames_a = vec![0xFF, 0xFB, 1, 2];
        let frames_b = vec![0xFF, 0xFB, 3, 4];
        let a = [id3v2(300), frames_a.clone(), v1()].concat();
        let b = [id3v2(200), frames_b.clone(), v1()].concat();
        let out = concat_mp3(&[a, b]);
        assert_eq!(&out[..3], b"ID3");
        assert_eq!(out.len(), 10 + 300 + 4 + 4);
        assert_eq!(&out[out.len() - 8..], &[frames_a, frames_b].concat()[..]);
        // Untagged pieces pass unchanged.
        assert_eq!(concat_mp3(&[vec![1, 2], vec![3]]), vec![1, 2, 3]);
        // Large tags use the syncsafe size (7 bits per byte).
        let big = [id3v2(70_000), vec![9]].concat();
        assert_eq!(strip_id3v2(&big), &[9]);
    }

    #[test]
    fn wav_pieces_join_with_a_pause() {
        let a = wav_for_test(1000, &[1, 2, 3]);
        let b = wav_for_test(1000, &[4, 5]);
        let out = concat_wav(&[a, b], 10).unwrap();
        let w = parse_wav(&out).unwrap();
        assert_eq!(w.rate(), 1000);
        assert_eq!(w.channels(), 1);
        // 3 samples + 10 ms × 1000 Hz silence + 2 samples, 2 bytes each.
        assert_eq!(w.data.len(), (3 + 10 + 2) * 2);
        assert_eq!(&w.data[..6], &[1, 0, 2, 0, 3, 0]);
        assert!(w.data[6..26].iter().all(|&x| x == 0));
        assert_eq!(&w.data[26..], &[4, 0, 5, 0]);
        // The RIFF size matches the file.
        let riff = u32::from_le_bytes([out[4], out[5], out[6], out[7]]) as usize;
        assert_eq!(riff + 8, out.len());
    }

    #[test]
    fn mismatched_or_broken_wavs_are_refused() {
        let a = wav_for_test(1000, &[1]);
        let b = wav_for_test(2000, &[1]);
        assert!(concat_wav(&[a.clone(), b], 0).is_err());
        assert!(concat_wav(&[a, b"nope".to_vec()], 0).is_err());
        assert!(concat_wav(&[], 0).is_err());
    }
}
