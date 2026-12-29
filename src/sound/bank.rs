//! Decode one short bank at startup. No file reads or decoding in the game loop.
use super::{Clip, RATE};
use crate::files;
use rodio::{Decoder, Source};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::io::Cursor;
use std::path::Path;

#[derive(Deserialize)]
struct Index {
    format: u32,
    bytes: usize,
    rate: u32,
    clips: BTreeMap<String, [usize; 2]>,
}

/// Read a Foley bank and its adjacent .json index from the filesystem or a mounted pack.
pub fn load_bank(path: &Path) -> Result<BTreeMap<String, Clip>, String> {
    let mut index = path.as_os_str().to_owned();
    index.push(".json");
    decode_bank(files::read(path)?, &files::read(Path::new(&index))?)
        .map_err(|e| format!("{}: {e}", path.display()))
}

/// Split the mono stream produced by `python tools/foley pack` into named, ready-to-play clips.
/// The index uses frames from the start of the decoded stream. A silent guard separates cues.
pub fn decode_bank(data: Vec<u8>, index: &[u8]) -> Result<BTreeMap<String, Clip>, String> {
    let index: Index = serde_json::from_slice(index).map_err(|e| e.to_string())?;
    if index.format != 1
        || index.bytes != data.len()
        || index.rate != RATE
        || index.clips.is_empty()
    {
        return Err("unsupported bank or mismatched index".into());
    }
    let stream = Decoder::builder()
        .with_byte_len(data.len() as u64)
        .with_data(Cursor::new(data))
        .with_seekable(true)
        .with_gapless(true)
        .build()
        .map_err(|e| e.to_string())?;
    if stream.channels().get() != 1 || stream.sample_rate().get() != RATE {
        return Err(format!("expected a mono bank at {RATE} Hz"));
    }
    let mut ranges: Vec<_> = index.clips.into_iter().collect();
    ranges.sort_by_key(|(_, [start, _])| *start);
    let mut clips = BTreeMap::new();
    let mut pos = 0;
    let mut samples = stream;
    for (name, [start, count]) in ranges {
        let end = start.saturating_add(count);
        if name.is_empty() || start < pos || count == 0 || end > RATE as usize * 60 {
            return Err(format!("invalid bank range for {name}"));
        }
        let audio: Clip = samples
            .by_ref()
            .skip(start - pos)
            .take(count)
            .collect::<Vec<_>>()
            .into();
        if audio.len() != count || !audio.iter().all(|v| v.is_finite()) {
            return Err(format!("incomplete or invalid clip {name}"));
        }
        clips.insert(name, audio);
        pos = end;
    }
    Ok(clips)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(clips: &str) -> Result<BTreeMap<String, Clip>, String> {
        let mut wav = b"RIFF\x2c\0\0\0WAVEfmt \x10\0\0\0\x01\0\x01\0\x44\xac\0\0\x88\x58\x01\0\x02\0\x10\0data\x08\0\0\0".to_vec();
        for v in [0i16, 16384, 0, -8192] {
            wav.extend(v.to_le_bytes());
        }
        let json = format!(r#"{{"format":1,"bytes":52,"rate":44100,"clips":{clips}}}"#);
        decode_bank(wav, json.as_bytes())
    }

    #[test]
    fn named_offsets_are_exact_and_independent_of_key_order() {
        let bank = read(r#"{"a":[3,1],"z":[1,1]}"#).unwrap();
        assert_eq!(&*bank["z"], &[0.5]);
        assert_eq!(&*bank["a"], &[-0.25]);
    }

    #[test]
    fn refuse_overlapping_empty_or_truncated_clips() {
        for ranges in [
            r#"{"a":[0,3],"b":[1,1]}"#,
            r#"{"a":[1,0]}"#,
            r#"{"a":[3,2]}"#,
            "{}",
        ] {
            assert!(read(ranges).is_err());
        }
    }
}
