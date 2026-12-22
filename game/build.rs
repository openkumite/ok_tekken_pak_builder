//! The game's fingerprint (`TEKKEN_BUILD`, said in the online hello): a hash of what two computers in a match must
//! share, this project's sources and Cargo.lock (another version of a maths crate may round otherwise). Another build
//! would desync mid-match; it is refused at the hello instead. Line ends are left out (a Windows checkout converts them).
use std::path::{Path, PathBuf};

fn files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for p in rd.flatten().map(|e| e.path()) {
        if p.is_dir() {
            files(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs") {
            out.push(p);
        }
    }
}

fn main() {
    let root = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap_or_default()).join("..");
    let mut all = Vec::new();
    for dir in ["game/src", "sim/src"] {
        files(&root.join(dir), &mut all);
        println!("cargo:rerun-if-changed={}", root.join(dir).display());
    }
    for f in ["Cargo.toml", "Cargo.lock", "game/Cargo.toml", "sim/Cargo.toml"].map(|f| root.join(f)) {
        println!("cargo:rerun-if-changed={}", f.display());
        all.push(f);
    }
    all.sort();
    // FNV-1a, 64 bits: names (relative) and contents
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mut eat = |b: &[u8]| {
        for &x in b {
            h = (h ^ u64::from(x)).wrapping_mul(0x0100_0000_01b3);
        }
    };
    for p in &all {
        eat(p.strip_prefix(&root).unwrap_or(p).to_string_lossy().replace('\\', "/").as_bytes());
        eat(&[0]);
        let text: Vec<u8> = std::fs::read(p).unwrap_or_default().into_iter().filter(|&b| b != b'\r').collect();
        eat(&text);
    }
    println!("cargo:rustc-env=TEKKEN_BUILD={h:016x}");
}
