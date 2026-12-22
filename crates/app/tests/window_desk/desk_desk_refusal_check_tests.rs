use super::*;
use crate::window::desk_frames::walk::Walk;

static ANSWER: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());

fn picks(_: crate::platform::Pick) -> Result<crate::platform::Wait, crate::fault::Fault> {
    let at = ANSWER.lock().unwrap_or_else(|e| e.into_inner()).clone();
    Ok(Box::new(move || Ok(Some(at))))
}

fn settled(w: &mut Walk) {
    for _ in 0..400 {
        w.idle(1);
        let sh = w.p.shell();
        if !sh.desk.worker.busy() && !sh.desk.reader.busy() && sh.tasks.flying().is_empty() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    w.idle(4);
}

fn choose(w: &mut Walk, at: &std::path::Path) {
    *ANSWER.lock().unwrap_or_else(|e| e.into_inner()) = at.display().to_string();
    let last = w.all(t(Key::PickFile)).len().checked_sub(1).unwrap_or_else(|| panic!("no key to choose a file: {:?}", w.painted()));
    w.press(t(Key::PickFile), last);
    settled(w);
}

fn verify(w: &mut Walk) {
    w.press(t(Key::DoorCheck), 0);
    settled(w);
}

#[test]
fn the_exported_bundle_checks_on_the_card_and_another_file_takes_the_conclusion_with_it() {
    let (_turn, d, me) = crate::desk_port::bench::vault(&[0x39u8; 16], "verifier");
    crate::lang::set(crate::lang::Lang::Zh);
    let b = crate::dispatching::dispatching_pairs_tests::blocked(&d, &me, "09");
    let (bundle, alone, broken) = (d.join("refusal-out.json"), d.join("refusal-alone.json"), d.join("refusal-broken.json"));
    std::fs::write(&bundle, &b.bundle).unwrap();
    std::fs::write(&alone, &b.record).unwrap();
    std::fs::write(&broken, br#"{"note":"0x11","refusal":"0x22"}"#).unwrap();
    let mut w = Walk::new(crate::roles::Role::Verifier);
    w.p.set_asker(picks);
    w.p.shell().desk.desk.tasks_tab = 1;
    w.go(crate::state::Page::Tasks);
    let paired = t(Key::of_pair("REFUSAL_PAIRED").expect("its words"));
    let all_four = |w: &Walk| w.shows(paired) && w.shows(&short(&b.hash)) && w.shows(&short(&b.pass)) && w.painted().iter().any(|x| x.starts_with(t(Key::AuditPass)));
    choose(&mut w, &bundle);
    assert!(!w.shows(t(Key::CheckRowPair)), "nothing is concluded before the key: {:?}", w.painted());
    verify(&mut w);
    assert!(all_four(&w), "victim: one who exports the record for the judge and finds this card cannot read it: {:?}", w.painted());
    choose(&mut w, &alone);
    assert!(!w.shows(t(Key::CheckRowPair)) && !w.shows(paired), "victim: one reading the last file's conclusion as the new file's: {:?}", w.painted());
    verify(&mut w);
    assert!(all_four(&w), "the bare record reads as before: {:?}", w.painted());
    choose(&mut w, &broken);
    verify(&mut w);
    assert!(!w.shows(t(Key::CheckRowPair)), "a bundle missing a paper leaves no conclusion: {:?}", w.painted());
    assert_eq!(w.p.shell().desk.refusal.as_ref().map(|r| r.name()).as_deref(), Some(crate::doorcheck::R_BUNDLE), "and is said by name");
}

#[test]
fn another_report_file_takes_the_last_reports_conclusion_with_it() {
    let (_turn, d, _me) = crate::desk_port::bench::vault(&[0x3au8; 16], "judge");
    crate::lang::set(crate::lang::Lang::Zh);
    let (one, two) = (d.join("one.json"), d.join("two.json"));
    std::fs::write(&one, br#"{"not":"a report"}"#).unwrap();
    std::fs::write(&two, br#"{"not":"one either"}"#).unwrap();
    let mut w = Walk::new(crate::roles::Role::Judge);
    w.p.set_asker(picks);
    w.p.shell().desk.tools_at = 0;
    w.go(crate::state::Page::Tools);
    choose(&mut w, &one);
    verify(&mut w);
    assert!(w.shows(t(Key::CheckRowPair)), "{:?}", w.painted());
    choose(&mut w, &two);
    assert!(!w.shows(t(Key::CheckRowPair)), "victim: a judge reading the last report's conclusion as the new one's: {:?}", w.painted());
}
