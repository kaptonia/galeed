use super::*;

#[test]
fn a_pack_opened_from_its_sealed_copy_has_its_zikaron_kit_found_and_keeps_no_earlier_failure() {
    use galeed_evidence::FileItem;
    let (_turn, d, _me) = crate::desk_port::bench::vault(&[0x87; 16], "judge");
    crate::lang::set(crate::lang::Lang::Zh);
    let mut w = crate::window::desk_frames::walk::Walk::new(crate::roles::Role::Judge);
    let account = w.p.shell().desk.account().expect("an account");
    let prefix = crate::dossier::kit_prefix().expect("the kit folder's name");
    let files: Vec<(String, Vec<u8>)> = vec![("photo.jpg".into(), b"photo".to_vec()), (format!("{prefix}{}", galeed_cli::zikaron::kit_manifest()), b"{}".to_vec()), (format!("{prefix}record.json"), b"[]".to_vec())];
    let id = galeed::cryptox::AgeIdentity::generate();
    let place = d.join("in").join("sealed");
    let case = format!("0x{}", "c1".repeat(32));
    let venue = format!("0x{}", "ee".repeat(20));
    let subject = galeed::json::read_open(format!(r#"{{"chainId":1,"codeHash":"{case}","contract":"{venue}","id":"{case}","kind":"{}"}}"#, galeed::body::KIND_EVM).as_bytes()).expect("a case");
    let sealed = |files: &[(String, Vec<u8>)]| {
        let _ = std::fs::remove_dir_all(&place);
        let items = files.iter().map(|(n, b)| FileItem::listed(n, b, "application/octet-stream").expect("listed")).collect();
        let raw = galeed_evidence::build(&galeed_evidence::Manifest { subject_ref: subject.clone(), party: account.clone(), files: items, note_md: None }).expect("a manifest");
        for (n, b) in files.iter().chain([&(verdict::MANIFEST_FILE.to_string(), raw.clone())]) {
            let at = place.join(format!("{n}{}", crate::reports::CIPHER_SUFFIX));
            std::fs::create_dir_all(at.parent().expect("a folder")).expect("made");
            std::fs::write(at, galeed::cryptox::age_encrypt(&id.recipient(), b).expect("sealed")).expect("written");
        }
        galeed::hexform::encode(&galeed::cryptox::sha256(&raw))
    };
    let manifest = sealed(&files);
    let sub = |manifest: &str| verdict::Committed { chain: 0, case_id: case.clone(), at: venue.clone(), manifest: manifest.to_string(), by: format!("0x{}", "b2".repeat(20)), block: 7, log_index: 0, verifier: None, note_hash: None, produced: false };
    let stand = |w: &mut crate::window::desk_frames::walk::Walk, c: verdict::Committed| {
        let desk = &mut w.p.shell().desk;
        let at = crate::desk_nav::Frame::Submission(verdict::submission_key(&c));
        desk.submissions = vec![c];
        desk.go(crate::state::Page::Verdicts);
        desk.push(at);
        w.p.stand();
        w.idle(4);
    };
    stand(&mut w, sub(&manifest));
    assert!(w.shows(t(Key::KitUnopened)), "not opened yet: the key says so: {:?}", w.painted());
    let desk = &mut w.p.shell().desk;
    desk.pack.pick(place.display().to_string());
    let turn = desk.pack.ask();
    desk.pack.land(turn, (verdict::PACK_UNREADABLE, Vec::new()));
    w.idle(2);
    assert!(w.shows(&crate::window::desk::said(verdict::PACK_STAGES[0])), "the first try stopped at its first step");
    let rows = verdict::open_sealed(&d, &account, &case, &manifest, std::slice::from_ref(&id), Some(&place)).expect("opened");
    assert!(rows.iter().all(|(_, r)| r.is_ok()), "{rows:?}");
    let landed = crate::publish::Step { ok: true, says: String::new(), entry_id: String::new() };
    w.p.shell().desk.signed(crate::work::SignedKind::OpenSealed, landed, Vec::new(), b"[]".to_vec(), format!("{case}{}{manifest}", verdict::PICK_JOIN));
    w.idle(3);
    assert!(w.p.shell().desk.pack.concluded().is_none() && !w.shows(&crate::window::desk::said(verdict::PACK_STAGES[0])), "victim: a judge whose opened and checked evidence still wears the cross of the first try: {:?}", w.painted());
    assert_eq!(crate::dossier::locate(&d, &account, &case, &manifest), Ok(crate::dossier::Located::Here), "victim: a judge who must save the evidence again in the open to find the kit it holds");
    w.press(t(Key::ToastClose), 0);
    w.idle(12);
    w.press(t(Key::VerdictWhereZikaron), 0);
    let found = (0..400).any(|_| {
        w.idle(1);
        w.p.toast_now().is_some_and(|x| x == t(Key::VerdictZikaronSays))
    });
    assert!(found, "{:?} {:?}", w.p.toast_now(), w.painted());
    let plain = sealed(&files[..1]);
    verdict::open_sealed(&d, &account, &case, &plain, std::slice::from_ref(&id), Some(&place)).expect("opened");
    stand(&mut w, sub(&plain));
    assert!(w.shows(t(Key::KitNone)), "a pack with no kit says so: {:?}", w.painted());
    let more: Vec<(String, Vec<u8>)> = files.iter().cloned().chain([("late.txt".to_string(), b"x".to_vec())]).collect();
    let short = sealed(&more);
    std::fs::remove_file(place.join(format!("{prefix}record.json{}", crate::reports::CIPHER_SUFFIX))).expect("one kit file held back");
    verdict::open_sealed(&d, &account, &case, &short, std::slice::from_ref(&id), Some(&place)).expect("opened in part");
    stand(&mut w, sub(&short));
    assert!(w.shows(t(Key::KitShort)), "a kit file not delivered: {:?}", w.painted());
}

#[test]
fn every_seat_reads_back_the_zikaron_folder_it_saved() {
    for (seat, name) in [(crate::roles::Role::Judge, "judge"), (crate::roles::Role::Guild, "guild"), (crate::roles::Role::Verifier, "verifier")] {
        let (_turn, d, _me) = crate::desk_port::bench::vault(&[0x88; 16], name);
        crate::lang::set(crate::lang::Lang::Zh);
        let mut w = crate::window::desk_frames::walk::Walk::new(seat);
        let account = w.p.shell().desk.account().expect("an account");
        let at = d.join("zk-of").join(name).display().to_string();
        crate::window::desk::settings::go(&mut w.p.shell().desk, crate::window::desk::settings::named("zikaron").expect("the page"));
        w.p.stand();
        w.idle(4);
        assert!(w.shows(t(Key::PickNone)), "{name}: nothing saved yet: {:?}", w.painted());
        crate::desk_action::set_kit_dir(&mut w.p.shell().desk, account.clone(), at.clone()).expect("saved");
        w.idle(3);
        assert_eq!(w.p.shell().desk.zikaron_saved().as_deref(), Some(at.as_str()), "victim: a {name} told 'saved' whose page still says none is chosen");
        assert!(!w.shows(t(Key::PickNone)), "{name}: {:?}", w.painted());
        assert_eq!(crate::state::Shell::new(d.clone()).zikaron_saved_of(&account), Some(at), "{name}: read back by a window opened again");
    }
}
