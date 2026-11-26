use super::*;

#[test]
fn a_result_shows_only_under_the_task_it_was_about() {
    let done = crate::work::DeskDone { what: crate::work::DeskWhat::Gate, ok: true, says: String::new(), gate: None, files: Vec::new(), note: Some("0xa".into()), reread: None };
    assert!(about(Some(&done), Some("0xa")).is_some());
    assert!(about(Some(&done), Some("0xb")).is_none(), "任务 A 的核验结果不显示在任务 B 下");
    assert!(about(Some(&done), None).is_none());
}
