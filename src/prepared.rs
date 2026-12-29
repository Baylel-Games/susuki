//! Susuki release assets. Adapted from Harmony Arena's host baker and streaming loader.
//! The metadata, stacked pixels, flat pixels and auxiliary files travel separately.
//! Both CPU loaders and WebAssembly fill the final pixel buffers incrementally.

use crate::assets::{Assets, ATLAS_W, MAX_BLINKS, MAX_PADDED_ROWS};
use crate::files;
use serde::{Deserialize, Serialize};
use std::path::Path;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::*;

const VERSION: &[u8] = b"SUSUKI\x01";
const PARTS: [&str; 3] = ["slices.bin", "sprites.bin", "files.pack"];
const MAX_INDEX: usize = 64 << 20;

#[derive(Serialize, Deserialize)]
struct Index {
    assets: Assets,
    lengths: [u32; 3],
    checksums: [u32; 3],
}

impl Index {
    fn check(&self) -> Result<(), String> {
        let a = &self.assets;
        let s = &a.sprites;
        let [layers, sprites, files] = self.lengths;
        if !a.atlas.is_empty()
            || !s.atlas.is_empty()
            || !(1..=MAX_PADDED_ROWS).contains(&a.atlas_h)
            || a.atlas_h % a.atlas_layers() != 0
            || layers != ATLAS_W * a.atlas_h * 4
            || !(1..=4096).contains(&s.atlas_w)
            || !(1..=65_535).contains(&s.atlas_h)
            || sprites != s.atlas_w * s.atlas_h * 4
            || !(4..=1 << 30).contains(&files)
            || a.blinks.len() > MAX_BLINKS
            || a.dirs.is_empty()
            || a.defs.iter().any(|d| d.pack >= a.dirs.len())
        {
            return Err("Invalid prepared texture dimensions, file sizes or pack indices".into());
        }
        Ok(())
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn encode(&self) -> Result<Vec<u8>, String> {
        self.check()?;
        let mut bytes = VERSION.to_vec();
        bytes.extend(postcard::to_allocvec(self).map_err(|e| e.to_string())?);
        bytes.extend(crc32fast::hash(&bytes).to_le_bytes());
        Ok(bytes)
    }

    fn decode(bytes: &[u8]) -> Result<Self, String> {
        if !(VERSION.len() + 4..=MAX_INDEX).contains(&bytes.len()) || !bytes.starts_with(VERSION) {
            return Err("Unsupported Susuki asset index".into());
        }
        let (data, tail) = bytes.split_at(bytes.len() - 4);
        if crc32fast::hash(data).to_le_bytes() != tail {
            return Err("Corrupt Susuki asset index".into());
        }
        let (index, extra) = postcard::take_from_bytes::<Self>(&data[VERSION.len()..])
            .map_err(|e| format!("Unreadable Susuki asset index: {e}"))?;
        if !extra.is_empty() {
            return Err("Extra data in Susuki asset index".into());
        }
        index.check()?;
        Ok(index)
    }
}

/// Uses the engine's own source loader. `extra` is for levels, tile images, music
/// and other game files. Original slice and sprite PNGs are unnecessary at runtime.
#[cfg(not(target_arch = "wasm32"))]
pub fn bake(mut assets: Assets, extra: &[&Path], out: &Path) -> Result<(), String> {
    let (_, files) = files::pack_bytes(extra)?;
    let data = [
        std::mem::take(&mut assets.atlas),
        std::mem::take(&mut assets.sprites.atlas),
        files,
    ];
    let index = Index {
        assets,
        lengths: data
            .each_ref()
            .map(|p| p.len().try_into().unwrap_or(u32::MAX)),
        checksums: data.each_ref().map(|p| crc32fast::hash(p)),
    };
    let bytes = index.encode()?;
    if Index::decode(&bytes)?.encode()? != bytes {
        return Err("The prepared index failed its round-trip check".into());
    }
    std::fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
    for (name, part) in PARTS.into_iter().zip(&data).chain([("index.bin", &bytes)]) {
        let file = out.join(name);
        std::fs::write(&file, part).map_err(|e| format!("{}: {e}", file.display()))?;
    }
    let a = index.assets;
    println!(
        "Baked {} definitions, {} slices, {} layers: {} stack bytes, {} flat sprite bytes into {}",
        a.defs.len(),
        a.slice_count,
        a.atlas_layers(),
        data[0].len(),
        data[1].len(),
        out.display()
    );
    Ok(())
}

#[cfg_attr(target_arch = "wasm32", wasm_bindgen)]
pub struct PreparedLoader {
    index: Index,
    extra: Vec<u8>,
}

#[cfg_attr(target_arch = "wasm32", wasm_bindgen)]
impl PreparedLoader {
    #[cfg_attr(target_arch = "wasm32", wasm_bindgen(constructor))]
    pub fn new(bytes: &[u8]) -> Result<PreparedLoader, String> {
        let index = Index::decode(bytes)?;
        Ok(Self {
            index,
            extra: Vec::new(),
        })
    }

    /// Streams 0, 1 and 2 hold the slice pixels, flat sprite pixels and files.
    pub fn append(&mut self, stream: usize, chunk: &[u8]) -> Result<(), String> {
        let buf = match stream {
            0 => &mut self.index.assets.atlas,
            1 => &mut self.index.assets.sprites.atlas,
            2 => &mut self.extra,
            _ => return Err("Unknown Susuki asset stream".into()),
        };
        let expected = self.index.lengths[stream] as usize;
        if chunk.len() > expected - buf.len() {
            return Err(format!("{} exceeds its declared size", PARTS[stream]));
        }
        if buf.is_empty() {
            buf.try_reserve_exact(expected)
                .map_err(|_| format!("Not enough memory for {}", PARTS[stream]))?;
        }
        buf.extend_from_slice(chunk);
        Ok(())
    }
}

impl PreparedLoader {
    /// Check all streams before making the file pack visible to a game.
    pub fn finish(self, dirs: &[&Path]) -> Result<Assets, String> {
        let a = self.index.assets;
        if !a.dirs.iter().map(|d| d.as_path()).eq(dirs.iter().copied()) {
            return Err("Prepared assets use different pack names or order".into());
        }
        for (i, data) in [&a.atlas, &a.sprites.atlas, &self.extra]
            .into_iter()
            .enumerate()
        {
            if data.len() != self.index.lengths[i] as usize
                || crc32fast::hash(data) != self.index.checksums[i]
            {
                return Err(format!("Incomplete or mismatched {}", PARTS[i]));
            }
        }
        files::mount(&self.extra)?;
        Ok(a)
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub fn load(folder: &Path, dirs: &[&Path]) -> Result<Assets, String> {
    use std::io::Read;
    let open = |name| {
        let file = folder.join(name);
        std::fs::File::open(&file).map_err(|e| format!("{}: {e}", file.display()))
    };
    let mut bytes = Vec::new();
    open("index.bin")?
        .take(MAX_INDEX as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    let mut loader = PreparedLoader::new(&bytes)?;
    let mut buf = vec![0; 256 * 1024];
    for (i, name) in PARTS.into_iter().enumerate() {
        let mut file = open(name)?;
        loop {
            let n = file.read(&mut buf).map_err(|e| e.to_string())?;
            if n == 0 {
                break;
            }
            loader.append(i, &buf[..n])?;
        }
    }
    loader.finish(dirs)
}
