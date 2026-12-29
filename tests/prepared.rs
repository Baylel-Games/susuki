//! A successful load mounts the file pack for the whole process. Keep all disk
//! and browser-style checks in this one test, with the successful loads last.
#![cfg(not(target_arch = "wasm32"))]

use std::{fs, path::Path};
use susuki::{
    assets::{self, Assets},
    files,
    level::Level,
    prepared::{self, PreparedLoader},
};

fn check_index(index: &[u8]) {
    assert!(PreparedLoader::new(&[]).is_err());
    assert!(PreparedLoader::new(&index[..index.len() - 1]).is_err());
    for pos in [0, index.len() / 2, index.len() - 1] {
        let mut damaged = index.to_vec();
        damaged[pos] ^= 1;
        assert!(PreparedLoader::new(&damaged).is_err());
    }
}

fn check_streams(index: &[u8], parts: &[Vec<u8>; 3], dirs: &[&Path]) {
    for stream in 0..3 {
        let mut short = PreparedLoader::new(index).unwrap();
        let mut corrupt = PreparedLoader::new(index).unwrap();
        for (i, data) in parts.iter().enumerate() {
            if i == stream {
                short.append(i, &data[..data.len() - 1]).unwrap();
                let mut damaged = data.clone();
                damaged[data.len() / 2] ^= 1;
                corrupt.append(i, &damaged).unwrap();
            } else {
                short.append(i, data).unwrap();
                corrupt.append(i, data).unwrap();
            }
        }
        assert!(short.finish(dirs).is_err(), "short stream {stream}");
        assert!(corrupt.finish(dirs).is_err(), "corrupt stream {stream}");
        assert!(
            files::is_file(Path::new("Cargo.toml")),
            "mounted on failure"
        );
    }
}

#[test]
fn prepared_assets_are_checked_before_mounting_and_match_the_source() {
    let dirs = [
        Path::new("assets"),
        Path::new("examples/lamplighter/assets"),
    ];
    let level = Path::new("levels/tiles.json");
    let out = Path::new(env!("CARGO_TARGET_TMPDIR")).join("prepared-lab");
    let source = assets::load_packs(&dirs, None).unwrap();
    assert!(!source.sprites.sheets.is_empty());
    let extra_id = source.def("lantern-out").unwrap();
    assert_eq!(source.defs[extra_id].pack, 1);
    // Include every animation, collision bound, atlas address and pixel in the comparison.
    let expected = postcard::to_allocvec(&source).unwrap();
    prepared::bake(source, &[level, Path::new("assets/tiles")], &out).unwrap();

    // Reject inconsistent source metadata before overwriting a working bake.
    for invalidate in [
        (|a: &mut Assets| a.atlas_h = 0) as fn(&mut Assets),
        |a| a.sprites.atlas_w += 1,
        |a| a.defs[0].pack = a.dirs.len(),
    ] {
        let mut bad = postcard::from_bytes(&expected).unwrap();
        invalidate(&mut bad);
        assert!(prepared::bake(bad, &[], &out).is_err());
    }

    let index = fs::read(out.join("index.bin")).unwrap();
    let parts =
        ["slices.bin", "sprites.bin", "files.pack"].map(|name| fs::read(out.join(name)).unwrap());
    check_index(&index);
    check_streams(&index, &parts, &dirs);
    assert!(prepared::load(&out, &[dirs[1], dirs[0]]).is_err());
    assert!(prepared::load(&out, &dirs[..1]).is_err());
    assert!(files::is_file(Path::new("Cargo.toml")));

    // Interleave streams and split individual pixels and file headers across appends.
    // A rejected append must leave the loader at the last accepted byte.
    let mut loader = PreparedLoader::new(&index).unwrap();
    assert!(loader.append(3, &[0]).is_err());
    for (i, data) in parts.iter().enumerate() {
        loader.append(i, &data[..1]).unwrap();
        assert!(loader.append(i, data).is_err());
    }
    for (i, data) in parts.iter().enumerate().rev() {
        for chunk in data[1..].chunks(8191) {
            loader.append(i, chunk).unwrap();
        }
        assert!(loader.append(i, &[0]).is_err());
    }
    let streamed = loader.finish(&dirs).unwrap();
    assert!(postcard::to_allocvec(&streamed).unwrap() == expected);
    assert_eq!(streamed.def("lantern-out"), Some(extra_id));
    assert!(!files::is_file(Path::new("assets/objects.json")));
    assert!(Level::load(level)
        .unwrap()
        .scene(&streamed)
        .unwrap()
        .tiles
        .is_some());
    let native = prepared::load(&out, &dirs).unwrap();
    assert!(postcard::to_allocvec(&native).unwrap() == expected);
}
