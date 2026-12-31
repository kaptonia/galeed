use super::*;
use crate::exhibits::{Attached, Handed, Row, Seen, Unverified, CLASS_PARTY, CLASS_SEAT, ROW_LANDED};
use galeed_casepost::letter::Type;

const AT: u64 = 1_800_000_000;

fn message(n: u8, role: Option<(&'static str, &str)>, kind: Type, words: &str, seen: Option<Seen>, attached: Option<Attached>) -> Handed {
    Handed { file: "talk.html".into(), id: format!("{n:02x}").repeat(32), line: "all".into(), from: format!("0x{}", "b7".repeat(20)), role: role.map(|(c, r)| (c, r.to_string())), at: AT, kind, words: words.into(), seen, attached }
}

#[test]
fn an_item_with_a_message_record_says_of_each_message_what_was_checked_and_never_that_it_is_void() {
    let (_turn, d, me) = crate::desk_port::bench::vault(&[0x8e; 16], "judge");
    crate::lang::set(crate::lang::Lang::Zh);
    let mut w = crate::window::desk_frames::walk::Walk::new(crate::roles::Role::Judge);
    let account = w.p.shell().desk.account().expect("an account");
    let (case, venue) = (format!("0x{}", "c7".repeat(32)), format!("0x{}", "ee".repeat(20)));
    let subject = galeed::json::read_open(format!(r#"{{"chainId":1,"codeHash":"{case}","contract":"{venue}","id":"{case}","kind":"{}"}}"#, galeed::body::KIND_EVM).as_bytes()).expect("a case");
    let laid = |bytes: &[u8]| {
        let item = galeed_evidence::FileItem::listed("talk.html", bytes, "text/html").expect("listed");
        let raw = galeed_evidence::build(&galeed_evidence::Manifest { subject_ref: subject.clone(), party: account.clone(), files: vec![item], note_md: None }).expect("a manifest");
        let manifest = galeed::hexform::encode(&galeed::cryptox::sha256(&raw));
        let dir = verdict::pack_dir(&d, &account, &case, &manifest).expect("a pack folder");
        galeed_store::local::create_dir_all(&dir).expect("made");
        galeed_store::local::write(&dir.join(verdict::MANIFEST_FILE), &raw).expect("written");
        galeed_store::local::write(&dir.join(crate::dossier::dossier_name("talk.html").expect("a name")), bytes).expect("written");
        manifest
    };
    let marked = laid(format!("<html>{}", galeed_casepost::transcript::BLOCK_OPEN).as_bytes());
    let plain = laid(b"<html>nothing of the kind");
    let sub = |manifest: &str| verdict::Committed { chain: 1, case_id: case.clone(), at: venue.clone(), manifest: manifest.to_string(), by: format!("0x{}", "b2".repeat(20)), block: 7, log_index: 0, verifier: None, note_hash: None, produced: true };
    let (item, seat) = (crate::watch::Item { chain_id: 1, contract: venue.clone(), ..Default::default() }, crate::watch::Seat { case_id: case.clone(), at: venue.clone(), accepted: 9, state_name: galeed_venue::seat::STATES[1].to_string(), ..Default::default() });
    let key = verdict::Pick::of(&seat, Some(&item)).key();
    let stand = |w: &mut crate::window::desk_frames::walk::Walk, manifest: &str, got: Option<Result<Vec<Row>, String>>| {
        let desk = &mut w.p.shell().desk;
        (desk.seats, desk.seat_items, desk.cases_read) = (vec![seat.clone()], vec![item.clone()], true);
        let c = sub(manifest);
        let at = crate::desk_nav::Frame::Submission(verdict::submission_key(&c));
        desk.submissions = vec![c];
        desk.go(crate::state::Page::Verdicts);
        desk.push(at);
        let stamp = crate::window::desk::store::stamp(desk);
        desk.post.store_loading = Some((key.clone(), stamp));
        desk.post.store = got.map(|g| (key.clone(), stamp, g));
        w.p.stand();
        w.idle(4);
    };
    let _ = me;
    let (buyer, seller) = (Some((CLASS_PARTY, "buyer")), Some((CLASS_PARTY, "seller")));
    let got = AT + 1_200;
    let row = Row {
        manifest: marked.clone(),
        state: ROW_LANDED,
        letters: vec![
            message(1, buyer, Type::Note, "收货地址:文一西路 12 号", Some(Seen::Hidden(got)), None),
            message(2, seller, Type::File, "slip.pdf", Some(Seen::Hidden(got + 200_000)), Some(Attached::Missing)),
            message(3, buyer, Type::File, "photo.png", Some(Seen::Same(got)), Some(Attached::Matched)),
            message(4, seller, Type::File, "late.pdf", Some(Seen::Unread), Some(Attached::NotReceived)),
            message(5, buyer, Type::Note, "运输造成的", Some(Seen::None), None),
            message(6, seller, Type::Note, "另一单", None, None),
            message(7, None, Type::Note, "外人", Some(Seen::None), None),
            message(8, Some((CLASS_SEAT, "")), Type::Note, "判官的话", Some(Seen::Same(got)), None),
        ],
        unverified: vec![Unverified { file: "talk-edited.html".into(), why: galeed_casepost::refuse::TRANSCRIPT_CHANGED }, Unverified { file: "talk-unbound.html".into(), why: galeed_casepost::refuse::TRANSCRIPT_UNBOUND }],
        ..Row::default()
    };
    for (at, lang) in [crate::lang::Lang::Zh, crate::lang::Lang::En].into_iter().enumerate() {
        crate::lang::set(lang);
        stand(&mut w, &marked, Some(Ok(vec![row.clone()])));
        let desk = &w.p.shell().desk;
        let (whole, day) = (desk.time_text(got), desk.time_text(got + 200_000));
        let time = whole.split(' ').next_back().unwrap_or_default().to_string();
        let stranger = crate::window::desk::chat::short(&format!("0x{}", "b7".repeat(20)));
        let words = w.painted();
        for (zh, en) in [
            ("签名有效 · 买家".to_string(), "Valid signature · Buyer".to_string()),
            ("签名有效 · 判官".into(), "Valid signature · Judge".into()),
            ("签名有效 · 非本案成员".into(), "Valid signature · Not a member of this case".into()),
            (format!("与 {time} 收到的隐藏消息一致"), format!("Matches the hidden message received {time}")),
            (format!("与 {day} 收到的隐藏消息一致"), format!("Matches the hidden message received {day}")),
            (format!("已在 {time} 收到过"), format!("Already received {time}")),
            ("此前未收到 · 能确认由买家签名，无法确认发送时间".into(), "Not received before · Signed by the buyer; the time it was sent cannot be confirmed".into()),
            (format!("此前未收到 · 能确认由{stranger}签名，无法确认发送时间"), format!("Not received before · Signed by {stranger}; the time it was sent cannot be confirmed")),
            ("暂时无法核对".into(), "Cannot be checked yet".into()),
            ("文件与消息所记一致".into(), "The file matches the message".into()),
            ("此份证据中没有该文件".into(), "The file is not in this evidence".into()),
            ("未收到".into(), "Not received".into()),
            ("不是本案的消息".into(), "Message from another case".into()),
            ("消息记录校验未通过".into(), "Message record failed verification".into()),
            ("收货地址:文一西路 12 号".into(), "收货地址:文一西路 12 号".into()),
            ("talk-edited.html".into(), "talk-edited.html".into()),
            ("talk-unbound.html".into(), "talk-unbound.html".into()),
            ("缺发信钥的绑定，无法核对".into(), "The binding of a sending key is missing; cannot be checked".into()),
        ] {
            let want = [zh, en][at].clone();
            assert!(words.iter().any(|x| x.replace('\n', " ") == want), "victim: a judge left to guess what stands behind a message: {want:?} in {words:?}");
        }
        let same = [format!("已在 {time} 收到过"), format!("Already received {time}")][at].clone();
        assert_eq!(words.iter().filter(|x| **x == same).count(), 1, "the judge's own message is not something it received");
        let bad = ["消息记录校验未通过", "Message record failed verification"][at];
        assert_eq!(words.iter().filter(|x| x.as_str() == bad).count(), 1, "victim: a party whose untouched record, short of a binding, is read as a changed one: {words:?}");
        assert!(!words.iter().any(|x| ["无效", "伪造", "nvalid", "orged"].iter().any(|bad| x.contains(bad))), "{words:?}");
        for (got, says) in [(None, Key::PeekReading), (Some(Err("chain-read".to_string())), Key::EvUnread)] {
            stand(&mut w, &marked, got);
            assert!(w.shows(t(says)) && !w.shows(t(Key::EvPaperBad)), "{:?}", w.painted());
        }
        stand(&mut w, &marked, Some(Ok(Vec::new())));
        assert!(w.shows(t(Key::EvNotInStore)), "victim: a judge who waits for a check that only comes once the item is added: {:?}", w.painted());
        stand(&mut w, &plain, Some(Ok(vec![Row { manifest: plain.clone(), ..row.clone() }])));
        assert!(!w.shows(t(Key::EvPaperBad)) && !w.shows(t(Key::MsgTab)), "an item with no message record has no such part: {:?}", w.painted());
    }
    crate::lang::set(crate::lang::Lang::Zh);
}
