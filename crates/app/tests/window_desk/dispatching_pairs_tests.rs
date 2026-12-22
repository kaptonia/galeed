use super::*;
use galeed_cli::names as n;
use galeed_papers::current::Current;

fn note_for(judge: &galeed::cryptox::Privkey, verifier: &str, case_byte: &str) -> Vec<u8> {
    note_with(judge, verifier, case_byte, &format!("0x{}", "22".repeat(32)))
}

fn note_with(judge: &galeed::cryptox::Privkey, verifier: &str, case_byte: &str, protocol: &str) -> Vec<u8> {
    let case = galeed::json::read_open(format!("{{\"chainId\":1,\"codeHash\":\"0x{}\",\"contract\":\"0x{}\",\"id\":\"0x{}\",\"kind\":\"evm\",\"seat\":0}}", "33".repeat(32), "44".repeat(20), case_byte.repeat(32)).as_bytes()).unwrap();
    let members = vec![
        (n::D_CASE, case),
        (n::D_DEADLINE, Value::Int(1_900_000_000)),
        (n::D_ISSUED, Value::Int(1_700_000_000)),
        (n::D_JUDGE, Value::Str(galeed::hexform::encode(&judge.address()))),
        (n::D_PROTOCOL, Value::Str(protocol.to_string())),
        (n::D_SCOPE_MD, Value::Str(String::new())),
        (n::D_VERIFIER, Value::Str(verifier.to_string())),
    ];
    galeed_cli::papers::checked(galeed_papers::doc::Kind::Note, judge, galeed::literals::SEAT_JUDGE, members, true).unwrap()
}

fn rows_of(c: &PaperCheck) -> Vec<(String, String)> {
    crate::window::desk::desk::paper_rows(c)
}

#[test]
fn a_returned_report_is_checked_and_paired_with_the_judges_note() {
    let (_turn, d, me) = crate::desk_port::bench::vault(&[0x31u8; 16], galeed::literals::SEAT_JUDGE);
    let judge = galeed::cryptox::Privkey::from_bytes(&[0x74u8; 32]).unwrap();
    let vkey = galeed::cryptox::Privkey::from_bytes(&[0x52u8; 32]).unwrap();
    let verifier = galeed::hexform::encode(&vkey.address());
    let note = note_for(&judge, &verifier, "01");
    let hash = galeed_cli::papers::keep_note(&d, &me, &note).unwrap();
    let report = galeed_cli::papers::report_doc(&vkey, &verifier, &note, &format!("0x{}", "22".repeat(32)), &format!("0x{}", "55".repeat(32)), 1_800_000_000, "").unwrap();
    let held = |c: &str| Current::Key(c.to_string());
    let got = report_check(&d, &me, report.clone(), |_| held(&verifier));
    assert_eq!((got.note.as_deref(), got.pair.as_str()), (Some(hash.as_str()), "PAIRED"), "{got:?}");
    assert_eq!(rows_of(&got)[2], ("配对".to_string(), "配对成立".to_string()));
    let hex = |b: &[u8]| galeed::hexform::encode(b);
    let bundle = format!("{{\"note\":\"{}\",\"report\":\"{}\",\"statement\":\"{}\"}}", hex(&note), hex(&report), hex(b"withdrawn"));
    assert_eq!(report_check(&d, &me, bundle.into_bytes(), |_| held(&verifier)).pair, "PAIRED", "a withdrawal bundle's report pairs as it came");
    let moved = report_check(&d, &me, report.clone(), |_| held("0x00000000000000000000000000000000000000c7"));
    assert_eq!(rows_of(&moved)[2], ("配对".to_string(), "报告不是验证人现行的钥签的".to_string()));
    let other = note_for(&judge, &verifier, "02");
    let foreign = galeed_cli::papers::report_doc(&vkey, &verifier, &other, &format!("0x{}", "22".repeat(32)), &format!("0x{}", "55".repeat(32)), 1_800_000_000, "").unwrap();
    let none = report_check(&d, &me, foreign, |_| held(&verifier));
    assert_eq!(rows_of(&none)[1..], [("派遣书".to_string(), "本席没有这张派遣书".to_string()), ("配对".to_string(), "本席没有这张派遣书".to_string())]);
    let junk = report_check(&d, &me, b"{\"not\":\"a report\"}".to_vec(), |_| held(&verifier));
    assert!(junk.paper.is_err(), "{junk:?}");
    assert_eq!(rows_of(&junk)[0], ("纸面核验".to_string(), "通不过:不是这一种文书".to_string()), "{junk:?}");
    let loose = report_check(&d, &me, b"{ \"kind\": \"galeed.report/1\" }".to_vec(), |_| held(&verifier));
    assert_eq!(rows_of(&loose)[0].1, "通不过:不是规范的文书字节", "{loose:?}");
}

pub(crate) struct Blocked {
    pub note: Vec<u8>,
    pub hash: String,
    pub pass: String,
    pub record: Vec<u8>,
    pub bundle: Vec<u8>,
}

pub(crate) fn blocked(d: &std::path::Path, me: &str, case_byte: &str) -> Blocked {
    let judge = galeed::cryptox::Privkey::from_bytes(&[0x74u8; 32]).unwrap();
    let k = galeed_cli::vault_own::port().own_key(me).expect("the seat's key");
    let key = galeed::cryptox::Privkey::from_bytes(&k.0).unwrap();
    let protocol = crate::protocols::save(d, me, &crate::protocols::Protocol { name: "查验".into(), scene: String::new(), text_md: String::new(), items: Vec::new() }).unwrap().hash;
    let note = note_with(&judge, me, case_byte, &protocol);
    let hash = galeed::hexform::encode(&galeed_papers::doc::doc_id(&note));
    crate::inbox::import(d, me, &note, None, 1_750_000_000).unwrap();
    let issued = crate::passes::issue(d, me, &key, &hash, 1_800_000_000, 1_800_086_400, "R-1").unwrap();
    let pass = galeed::hexform::encode(&galeed_papers::doc::doc_id(&issued.pass));
    let record = crate::inbox::refusal(d, me, &key, &hash, &pass, 1_800_000_600, "北门", "R-1", Vec::new()).unwrap();
    let kept = crate::inbox::refusals(d, me).unwrap().into_iter().find(|k| k.bytes == record).expect("the record is kept");
    let bundle = crate::inbox::refusal_bundle(d, me, &kept).expect("the bundle as the window exports it");
    Blocked { note, hash, pass, record, bundle }
}

#[test]
fn a_refusal_record_is_checked_and_paired_on_the_verifiers_window() {
    let (_turn, d, me) = crate::desk_port::bench::vault(&[0x32u8; 16], galeed::literals::SEAT_VERIFIER);
    let Blocked { hash, pass, record, .. } = blocked(&d, &me, "03");
    let refusal_check = |d: &std::path::Path, me: &str, raw: &[u8], c: &Current| super::refusal_check(d, me, raw, |_| c.clone()).unwrap();
    let got = refusal_check(&d, &me, &record, &Current::Key(me.clone()));
    assert_eq!((got.note.as_deref(), got.pass.clone(), got.pair.as_str()), (Some(hash.as_str()), Some(Some(pass.clone())), "REFUSAL_PAIRED"), "{got:?}");
    assert_eq!(rows_of(&got), vec![
        ("纸面核验".to_string(), format!("通过 · {}", crate::window::desk::desk::short_id(got.paper.as_ref().unwrap()))),
        ("派遣书".to_string(), crate::window::desk::desk::short_id(&hash)),
        ("通行单".to_string(), crate::window::desk::desk::short_id(&pass)),
        ("配对".to_string(), "拦阻记录配对成立".to_string()),
    ]);
    let moved = refusal_check(&d, &me, &record, &Current::Key("0x00000000000000000000000000000000000000c7".into()));
    assert_eq!(rows_of(&moved)[3].1, "拦阻记录不是验证人现行的钥签的");
    let elsewhere = refusal_check(&d, "0x00000000000000000000000000000000000000d8", &record, &Current::Key(me.clone()));
    assert_eq!(rows_of(&elsewhere)[1].1, "本席没有这张派遣书");
}

#[test]
fn a_refusal_bundle_as_exported_is_checked_with_the_note_and_pass_it_carries() {
    let (_turn, d, me) = crate::desk_port::bench::vault(&[0x36u8; 16], galeed::literals::SEAT_VERIFIER);
    let b = blocked(&d, &me, "06");
    let held = |_: &[u8]| Current::Key(me.clone());
    let alone = refusal_check(&d, &me, &b.record, held).unwrap();
    let bundled = refusal_check(&d, &me, &b.bundle, held).unwrap();
    assert_eq!((bundled.note.as_deref(), bundled.pass.clone(), bundled.pair.as_str()), (Some(b.hash.as_str()), Some(Some(b.pass.clone())), "REFUSAL_PAIRED"), "victim: a verifier or judge holding the only file the window exports: {bundled:?}");
    assert_eq!(rows_of(&bundled), rows_of(&alone), "the bundle and the bare record read the same");
    let elsewhere = refusal_check(&d, "0x00000000000000000000000000000000000000d8", &b.bundle, held).unwrap();
    assert_eq!(rows_of(&elsewhere), rows_of(&alone), "one whose own store holds neither paper pairs it from the bundle");
    let (_, note, pass, refusal) = crate::doorcheck::refusal_papers(&b.bundle).expect("the pass check page takes the same file");
    assert_eq!((&note, galeed::hexform::encode(&galeed_papers::doc::doc_id(&pass)), &refusal), (&b.note, b.pass.clone(), &b.record));
}

#[test]
fn a_bundle_handed_out_before_keeps_reading_and_one_missing_a_paper_is_said_so() {
    let (_turn, d, me) = crate::desk_port::bench::vault(&[0x37u8; 16], galeed::literals::SEAT_VERIFIER);
    let b = blocked(&d, &me, "07");
    let hex = |x: &[u8]| galeed::hexform::encode(x);
    let (_, _, pass, _) = crate::doorcheck::refusal_papers(&b.bundle).unwrap();
    let handed = format!("{{\"note\":\"{}\",\"pass\":\"{}\",\"refusal\":\"{}\"}}", hex(&b.note), hex(&pass), hex(&b.record));
    assert_eq!(handed.as_bytes(), b.bundle.as_slice(), "the three members a file already handed out carries");
    let held = |_: &[u8]| Current::Key(me.clone());
    for broken in [
        format!("{{\"note\":\"{}\",\"pass\":\"{}\"}}", hex(&b.note), hex(&pass)),
        format!("{{\"note\":\"{}\",\"refusal\":\"{}\"}}", hex(&b.note), hex(&b.record)),
        format!("{{\"note\":\"zz\",\"pass\":\"{}\",\"refusal\":\"{}\"}}", hex(&pass), hex(&b.record)),
        format!("{{\"note\":\"{}\",\"pass\":\"{}\",\"refusal\":\"0x\"}}", hex(&b.note), hex(&pass)),
    ] {
        assert_eq!(refusal_check(&d, &me, broken.as_bytes(), held).unwrap_err(), crate::doorcheck::R_BUNDLE, "{broken}");
    }
    let withdrawn = format!("{{\"note\":\"{}\",\"report\":\"0x11\",\"statement\":\"0x22\"}}", hex(&b.note));
    assert_eq!(rows_of(&refusal_check(&d, &me, withdrawn.as_bytes(), held).unwrap())[0].1, "通不过:不是这一种文书", "a withdrawal bundle is another kind of file");
}

#[test]
fn a_bundle_of_another_verifier_is_judged_by_that_verifiers_key_and_never_by_this_seats() {
    let (_turn, d, me) = crate::desk_port::bench::vault(&[0x38u8; 16], galeed::literals::SEAT_VERIFIER);
    let b = blocked(&d, &me, "08");
    let wire = |endpoint: &str| crate::endpoints::door(&crate::endpoints::Typed { endpoint: endpoint.into(), chain_id: 1, registry: format!("0x{}", "11".repeat(20)) }, None);
    let other = "0x00000000000000000000000000000000000000d8";
    let judged = |me: &str, w: &crate::publish::Wire| refusal_check(&d, me, &b.bundle, |note| verifier_current(&d, me, me, w, note)).unwrap().pair;
    assert_eq!(judged(&me, &wire("http://127.0.0.1:1")), "REFUSAL_PAIRED", "its own record, its chain unread: this seat's key, as the bare record is judged");
    assert_eq!(judged(other, &wire("http://127.0.0.1:1")), "REFUSAL_VERIFIER_UNRESOLVED", "victim: a verifier shown another's sound record as signed by the wrong key; the note's verifier could not be read, and that is what is said");
}

#[test]
fn the_notes_signed_for_a_case_are_listed_off_the_disk() {
    let (_turn, d, me) = crate::desk_port::bench::vault(&[0x33u8; 16], galeed::literals::SEAT_JUDGE);
    let judge = galeed::cryptox::Privkey::from_bytes(&[0x74u8; 32]).unwrap();
    let v = "0x00000000000000000000000000000000000000e9";
    let (a, b, c) = (note_for(&judge, v, "04"), note_for(&judge, "0x00000000000000000000000000000000000000ea", "04"), note_for(&judge, v, "05"));
    let ha = galeed_cli::papers::keep_note(&d, &me, &a).unwrap();
    let hb = galeed_cli::papers::keep_note(&d, &me, &b).unwrap();
    galeed_cli::papers::keep_note(&d, &me, &c).unwrap();
    let entry = galeed::json::canonical(&Value::Obj(vec![("body".into(), galeed_cli::papers::dispatch_body_of(&ha, None))])).unwrap();
    let row = crate::ledger::Row { entry_id: "0xe1".into(), kind: galeed_papers::literals::DISPATCH.into(), seq: 1, prev: None, summary: String::new(), lamp: crate::ledger::Lamp::Warn, bytes: entry, anchor_tx: None, anchor_chain: None, proven: false, at: None };
    let case = format!("0x{}", "04".repeat(32));
    let got = signed_for(&d, &me, &case, &[row]);
    let mut want = vec![(ha.clone(), Some("0xe1".to_string()), false), (hb.clone(), None, false)];
    want.sort();
    let mut seen: Vec<(String, Option<String>, bool)> = got.iter().map(|s| (s.hash.clone(), s.entry.clone(), s.anchored)).collect();
    seen.sort();
    assert_eq!(seen, want, "the case's two notes, the minted one with its entry: {got:?}");
}
