//! Checks every chunk codec against real `.pri` files: each voice's
//! `VCBA`, `SPAN`, `TUPL`, `TIES` and `BEAM` chunk decodes and re-encodes to
//! the same bytes. The files aren't part of the repo, so the test is
//! ignored by default: point `PRI_SAMPLES_DIR` at a directory of `.pri`
//! files (searched recursively) and run
//! `cargo test --lib corpus -- --ignored --nocapture`.

use std::path::{Path, PathBuf};

use crate::PriFile;

fn pri_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            // PriMus's crash-recovery copies (of whatever it last had open).
            if path.file_name().is_some_and(|n| n == "Autosave") {
                continue;
            }
            pri_files(&path, out);
        } else if path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("pri"))
        {
            out.push(path);
        }
    }
}

#[test]
#[ignore]
fn corpus_chunks_round_trip() {
    let dir =
        std::env::var("PRI_SAMPLES_DIR").expect("set PRI_SAMPLES_DIR to a directory of .pri files");
    let mut files = Vec::new();
    pri_files(Path::new(&dir), &mut files);
    let mut failures = Vec::new();
    let mut chunks = 0;
    for path in &files {
        let Ok(file) = PriFile::open(path) else {
            continue;
        };
        let doc = &file.document;
        let name = path.file_name().unwrap().to_string_lossy();
        for v in 0..doc.voice_count() {
            let mut check = |tag: &[u8; 4], ok: fn(&[u8]) -> Option<bool>| {
                if let Some(raw) = doc.voice_chunk_raw(v, *tag) {
                    chunks += 1;
                    match ok(&raw) {
                        Some(true) => {}
                        Some(false) => failures.push(format!(
                            "{name} voice {v}: {} re-encodes differently",
                            String::from_utf8_lossy(tag)
                        )),
                        None => failures.push(format!(
                            "{name} voice {v}: {} not decoded",
                            String::from_utf8_lossy(tag)
                        )),
                    }
                }
            };
            check(b"VCBA", |raw| {
                crate::vcba::decode(raw).map(|e| crate::vcba::encode(&e) == raw)
            });
            check(b"SPAN", |raw| {
                crate::span::decode_entries(raw).map(|e| crate::span::encode_entries(&e) == raw)
            });
            check(b"TUPL", |raw| {
                crate::tuplet::decode(raw).map(|r| crate::tuplet::encode(&r) == raw)
            });
            check(b"TIES", |raw| {
                crate::ties::decode(raw).map(|t| {
                    let mut out = crate::ties::encode(&t);
                    out.extend_from_slice(crate::ties::trailer(raw).unwrap_or_default());
                    out == raw
                })
            });
            check(b"BEAM", |raw| {
                crate::beam::decode(raw).map(|b| crate::beam::encode(&b) == raw)
            });
        }
    }
    println!("{} files, {chunks} chunks", files.len());
    for f in &failures {
        println!("{f}");
    }
    assert!(
        failures.is_empty(),
        "{} chunks not byte-exact",
        failures.len()
    );
}
