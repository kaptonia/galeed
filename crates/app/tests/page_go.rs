use std::path::{Path, PathBuf};

fn crates_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("the crates folder").to_path_buf()
}

fn window_files(crates: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![crates.join("app/src/window")];
    while let Some(d) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().is_some_and(|x| x == "rs") {
                out.push(p);
            }
        }
    }
    out.sort();
    out
}

fn code_lines(text: &str) -> Vec<(usize, &str)> {
    let mut out = Vec::new();
    let mut skipping: Option<Option<i64>> = None;
    let mut depth: i64 = 0;
    for (i, line) in text.lines().enumerate() {
        let t = line.trim_start();
        if t.starts_with("//") {
            continue;
        }
        let code = line.split("//").next().unwrap_or("");
        let opens = code.matches('{').count() as i64;
        let closes = code.matches('}').count() as i64;
        if skipping.is_none() && t.starts_with("#[cfg(test)]") {
            skipping = Some(None);
            continue;
        }
        if let Some(at) = skipping {
            let start = at.unwrap_or(depth);
            depth += opens - closes;
            match at {
                None if opens == 0 => {
                    if code.trim_end().ends_with(';') || code.trim_end().ends_with(',') {
                        skipping = None;
                    }
                }
                None => skipping = if depth <= start { None } else { Some(Some(start)) },
                Some(s0) => {
                    if depth <= s0 {
                        skipping = None;
                    }
                }
            }
            continue;
        }
        depth += opens - closes;
        out.push((i + 1, code));
    }
    out
}

fn sets_a_page(line: &str) -> bool {
    line.match_indices(".page").any(|(at, m)| {
        let rest = line[at + m.len()..].trim_start();
        rest.strip_prefix('=').filter(|r| !r.starts_with('=')).is_some_and(|r| {
            let r = r.trim_start();
            r.starts_with("Page::") || r.starts_with("crate::state::Page::") || r.starts_with("state::Page::")
        })
    })
}

fn page_set_in(crates: &Path) -> Vec<String> {
    let mut found = Vec::new();
    for f in window_files(crates) {
        let rel = f.strip_prefix(crates).unwrap_or(&f).to_string_lossy().replace('\\', "/");
        let Ok(text) = std::fs::read_to_string(&f) else { continue };
        for (n, line) in code_lines(&text) {
            if sets_a_page(line) {
                found.push(format!("{rel}:{n}"));
            }
        }
    }
    found
}

#[test]
fn a_window_page_moves_only_through_go() {
    let found = page_set_in(&crates_dir());
    assert!(found.is_empty(), "a page named straight into the desk's page is drawn back over on the next frame (move through Shell::go or Shell::go_place):\n{}", found.join("\n"));
}

#[test]
fn a_page_named_straight_is_caught() {
    let root = std::env::temp_dir().join(format!("page-go-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let page = root.join("app/src/window/others.rs");
    std::fs::create_dir_all(page.parent().expect("a folder")).expect("a folder");
    std::fs::write(&page, "fn draw(s: &mut Shell) {\n    // s.page = Page::Ledger;\n    s.page = Page::Ledger;\n    s.page = crate::state::Page::Studio;\n    s.page = page;\n    if s.page == Page::Home {}\n    s.go(Page::Ledger);\n}\n#[cfg(test)]\nmod tests { fn t(s: &mut Shell) { s.page = Page::Cases; } }\nfn after(s: &mut Shell) { s.page = Page::Wallet; }\n").expect("written");
    assert_eq!(page_set_in(&root), vec!["app/src/window/others.rs:3".to_string(), "app/src/window/others.rs:4".to_string(), "app/src/window/others.rs:11".to_string()]);
    let _ = std::fs::remove_dir_all(&root);
}
