use std::path::{Path, PathBuf};

fn src() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("src")
}

fn code_only(s: &str) -> String {
    s.lines().filter(|l| !l.trim_start().starts_with("//")).collect::<Vec<_>>().join("\n")
}

#[test]
fn a_flag_value_becomes_a_place_only_through_the_path_door() {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(&p, out);
            } else if p.extension().and_then(|x| x.to_str()) == Some("rs") {
                out.push(p);
            }
        }
    }
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("crates 目录").to_path_buf();
    let mut files = Vec::new();
    walk(&crates.join("galeed-cli").join("src"), &mut files);
    walk(&src(), &mut files);
    files.sort();
    assert!(files.len() > 100, "两个 crate 的源都读到了:{}", files.len());
    let door = crates.join("galeed-cli").join("src").join("cmd.rs");
    let reads = ["o.get(", "o.req(", "o.many("];
    let makers = ["PathBuf::from", "Path::new(", "std::fs::", "canonicalize("];
    let mut found = Vec::new();
    for p in files.iter().filter(|p| **p != door) {
        let code = code_only(&std::fs::read_to_string(p).expect("读得出源"));
        let bound: Vec<String> = code
            .lines()
            .filter_map(|l| {
                let t = l.trim_start().strip_prefix("let ")?;
                let (name, rest) = t.split_once(" = ")?;
                let name = name.trim().trim_start_matches("mut ");
                (name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') && reads.iter().any(|r| rest.trim_start().starts_with(r)) && !rest.contains("cmd::")).then(|| name.to_string())
            })
            .collect();
        for (i, l) in code.lines().enumerate() {
            if l.contains("cmd::path") {
                continue;
            }
            let maker = makers.iter().any(|m| l.contains(m));
            let direct = maker && reads.iter().any(|r| l.contains(r));
            let through = bound.iter().find(|b| makers.iter().any(|m| l.contains(&format!("{m}&{b})")) || l.contains(&format!("{m}{b})"))));
            if direct || through.is_some() {
                found.push(format!("{}:{}: {}", p.strip_prefix(&crates).unwrap_or(p).display(), i + 1, l.trim()));
            }
        }
    }
    assert!(found.is_empty(), "旗的值不经路径口即作路径:\n{}", found.join("\n"));
}
