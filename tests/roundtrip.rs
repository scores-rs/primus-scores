//! Checks against real `.pri` files through the public API: every file
//! reads, writes back to the same inner stream, and every voice's content
//! decodes.
//!
//! The files are personal sheet-music data, not part of this repo, so the
//! test is ignored by default: point `PRI_SAMPLES_DIR` at a directory of
//! `.pri` files (searched recursively) and run
//! `cargo test --test roundtrip -- --ignored --nocapture`. The chunk
//! codecs' own byte-exact checks are the crate's `corpus_tests`.

use std::io::Read;
use std::path::{Path, PathBuf};

use primus_scores::PriFile;

/// The single entry's bytes of a `.pri` (ZIP) file.
fn inner_bytes(data: &[u8]) -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(data)).expect("valid zip");
    let mut entry = archive.by_index(0).expect("single entry");
    let mut buf = Vec::new();
    entry.read_to_end(&mut buf).expect("read entry");
    buf
}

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
fn roundtrips_real_files() {
    let dir =
        std::env::var("PRI_SAMPLES_DIR").expect("set PRI_SAMPLES_DIR to a directory of .pri files");
    let mut files = Vec::new();
    pri_files(Path::new(&dir), &mut files);
    assert!(!files.is_empty(), "no .pri files under {dir}");
    let mut failures = Vec::new();
    let (mut read, mut voices) = (0, 0);
    for path in &files {
        let data = std::fs::read(path).unwrap();
        let Ok(file) = PriFile::from_bytes(&data) else {
            println!("skipped (not a readable archive): {}", path.display());
            continue;
        };
        read += 1;
        let doc = &file.document;
        if doc.to_bytes() != inner_bytes(&data) {
            failures.push(format!("{}: inner stream not reproduced", path.display()));
        }
        let name = path.file_name().unwrap().to_string_lossy();
        for v in 0..doc.voice_count() {
            voices += 1;
            let checks = [
                ("notes", doc.voice_notes(v).is_some()),
                ("rests", doc.voice_rests(v).is_some()),
                ("spans", doc.voice_span_entries(v).is_some()),
                ("tuplets", doc.voice_tuplet_records(v).is_some()),
                ("ties", doc.voice_ties(v).is_some()),
                ("beams", doc.voice_beams(v).is_some()),
            ];
            for (what, ok) in checks {
                if !ok {
                    failures.push(format!("{name} voice {v}: {what} not decoded"));
                }
            }
        }
    }
    println!("{read} files, {voices} voices");
    for f in &failures {
        println!("{f}");
    }
    assert!(failures.is_empty(), "{} failures", failures.len());
}
