use super::*;

struct Scratch(std::path::PathBuf);

impl Scratch {
    fn new(tag: &str) -> Scratch {
        let dir = std::env::temp_dir().join(format!("gl-import-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("建得了临时目录");
        Scratch(dir)
    }

    fn file(&self, name: &str, bytes: &[u8]) -> String {
        let p = self.0.join(name);
        std::fs::write(&p, bytes).expect("写得了临时档");
        p.display().to_string()
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn refused(got: Result<(Vec<u8>, Option<Value>), crate::actions::Refusal>) -> String {
    got.err().map(|r| r.name()).unwrap_or_default()
}

#[test]
fn an_import_with_no_note_chosen_says_choose_one_first() {
    let s = Scratch::new("unpicked");
    let audit = s.file("audit.json", b"{}");
    assert_eq!(refused(picked_import("", "")), DISPATCH_UNPICKED);
    assert_eq!(refused(picked_import("  \t", "")), DISPATCH_UNPICKED, "只有空白的路径同没选");
    assert_eq!(refused(picked_import("", &audit)), DISPATCH_UNPICKED, "选了账本档、没选派遣书,仍说先选派遣书");
}

#[test]
fn a_chosen_note_is_read_or_refused_by_name() {
    let s = Scratch::new("note");
    let note = s.file("note.json", b"{\"kind\":\"x\"}");
    let gone = s.0.join("gone.json").display().to_string();
    assert_eq!(refused(picked_import(&gone, "")), crate::desk_action::R_UNREADABLE);
    let (bytes, audit) = picked_import(&note, "").expect("读得了派遣书");
    assert_eq!(bytes, b"{\"kind\":\"x\"}".to_vec());
    assert!(audit.is_none(), "没选账本档即不带");
}

#[test]
fn a_chosen_ledger_file_is_read_as_json_or_refused_never_dropped() {
    let s = Scratch::new("audit");
    let note = s.file("note.json", b"{}");
    let audit = s.file("audit.json", b"{\"a\":1}");
    let not_json = s.file("audit.txt", b"not json");
    let gone = s.0.join("gone.json").display().to_string();
    assert!(picked_import(&note, &audit).expect("两档都读得了").1.is_some());
    assert_eq!(refused(picked_import(&note, &not_json)), crate::desk_action::R_UNREADABLE, "不是 JSON 的账本档具名拒");
    assert_eq!(refused(picked_import(&note, &gone)), crate::desk_action::R_UNREADABLE, "读不到的账本档具名拒,不当没选");
}
