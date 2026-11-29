//! Lists the chunks of a `.pri` file (tag and body size), or with a tag
//! given, writes every chunk of that kind to `<out>/<n>.<TAG>` for
//! inspecting its bytes.
//!
//! Usage: `cargo run --example dump_chunks -- <file.pri> [<TAG> <out>]`
use primus_scores::PriFile;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let file = PriFile::open(&args[1]).expect("read");
    let chunks = file.document.chunks();
    let Some(tag) = args.get(2) else {
        for (tag, body) in &chunks {
            println!("{} {:>8} bytes", String::from_utf8_lossy(tag), body.len());
        }
        return;
    };
    let out = std::path::Path::new(&args[3]);
    std::fs::create_dir_all(out).expect("create output directory");
    let mut n = 0;
    for (t, body) in chunks.iter().filter(|(t, _)| t == tag.as_bytes()) {
        std::fs::write(
            out.join(format!("{n}.{}", String::from_utf8_lossy(t))),
            body,
        )
        .expect("write");
        n += 1;
    }
    println!("{n} chunks");
}
