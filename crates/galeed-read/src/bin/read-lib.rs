#![forbid(unsafe_code)]

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

const TARGET: &str = "wasm32-unknown-unknown";
const WASM: &str = "galeed-read.wasm";
const PAGE: [&str; 2] = ["galeed-read.js", "galeed-read.d.ts"];

fn local(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|v| v.len() > 1)
}

fn traces(root: &Path, bytes: &[u8]) -> Vec<String> {
    let own = [Some(root.display().to_string()), local("HOME"), local("CARGO_HOME"), local("RUSTUP_HOME"), local("USER")];
    let user = |w: &String| w.contains('/') || w.len() > 3;
    own.into_iter().flatten().filter(user).chain(["/Users/".to_string(), "/Volumes/".to_string()]).filter(|w| bytes.windows(w.len()).any(|x| x == w.as_bytes())).collect()
}

fn flags(root: &Path, target: &Path) -> String {
    let own = galeed_pack::windows::encoded_flags(root, target);
    let unsupported = "--cfg=getrandom_backend=\"unsupported\"";
    if own.is_empty() { unsupported.to_string() } else { format!("{own}\u{1f}{unsupported}") }
}

fn built(root: &Path, target: &Path) -> Result<PathBuf, String> {
    let cargo = local("CARGO").unwrap_or_else(|| "cargo".into());
    let done = Command::new(cargo).args(["build", "--release", "--offline", "--locked", "-p", "galeed-read", "--lib", "--target", TARGET]).current_dir(root).env("CARGO_ENCODED_RUSTFLAGS", flags(root, target)).env("CARGO_TARGET_DIR", target).status().map_err(|e| e.to_string())?;
    if done.success() { Ok(target.join(TARGET).join("release/galeed_read.wasm")) } else { Err("the build did not finish".into()) }
}

fn made(root: &Path, out: &Path, wasm: &Path) -> Result<(), String> {
    let bytes = std::fs::read(wasm).map_err(|e| e.to_string())?;
    let left = traces(root, &bytes);
    if !left.is_empty() {
        return Err(format!("a local path is left in the file: {left:?}"));
    }
    std::fs::write(out.join(WASM), &bytes).map_err(|e| e.to_string())?;
    let mut sums = vec![(WASM, galeed::cryptox::sha256(&bytes))];
    for name in PAGE {
        let text = std::fs::read(root.join("crates/galeed-read/js").join(name)).map_err(|e| format!("{name}: {e}"))?;
        std::fs::write(out.join(name), &text).map_err(|e| e.to_string())?;
        sums.push((name, galeed::cryptox::sha256(&text)));
    }
    let lines: String = sums.iter().map(|(n, h)| format!("{}  {n}\n", &galeed::hexform::encode(h)[2..])).collect();
    std::fs::write(out.join("SHA256SUMS"), &lines).map_err(|e| e.to_string())?;
    print!("{lines}");
    println!("{} bytes", bytes.len());
    Ok(())
}

fn asked() -> Result<bool, String> {
    let args: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().map_err(|e| e.to_string())?;
    match args.as_slice() {
        [word, target] if word.as_os_str() == "--flags" => print!("{}", flags(&root, target)),
        [out] | [out, _] => {
            std::fs::create_dir_all(out).map_err(|e| e.to_string())?;
            let out = out.canonicalize().map_err(|e| e.to_string())?;
            let wasm = args.get(1).cloned().map_or_else(|| built(&root, &out.join("build")), Ok)?;
            made(&root, &out, &wasm)?;
        }
        _ => return Ok(false),
    }
    Ok(true)
}

fn main() -> ExitCode {
    match asked() {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => {
            eprintln!("usage: read-lib <folder> [built.wasm] | read-lib --flags <target folder>");
            ExitCode::from(2)
        }
        Err(why) => {
            eprintln!("read-lib: {why}");
            ExitCode::FAILURE
        }
    }
}
