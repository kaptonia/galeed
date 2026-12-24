use super::*;
use crate::state::Page;
use crate::window::desk_frames::walk::Walk;
use galeed::json::Value;
use galeed_venue::quote::field;

const SEPOLIA: u64 = galeed_cli::names::SEPOLIA;
const VENUE: &str = "0x00000000000000000000000000000000000000aa";
const TOKENS: [&str; 2] = ["0x00000000000000000000000000000000000000e1", "0x00000000000000000000000000000000000000e2"];

fn eravon() -> (String, String) {
    let p = amanah::kinds::presets().first().expect("the shipped preset");
    (p.on(SEPOLIA).expect("Sepolia").0.to_ascii_lowercase(), p.quote_type.to_string())
}

fn quote(part: &str, token: &str, ty: &str) -> Quote {
    let mut q = Quote::blank(&amanah::quote_key(SEPOLIA, part, Some(token)), ty);
    q.set(&[field::TOKEN], token);
    q.set(&[field::RULING_WINDOW], "604800");
    q.set(&[field::OFFER_WINDOW], "259200");
    q
}

fn draft(standard: bool, mode: &str) -> Draft {
    let (code, ty) = eravon();
    let part = if standard { code.clone() } else { VENUE.to_string() };
    let contract = if standard { String::new() } else { VENUE.to_string() };
    let mut item = amanah::Item { chain_id: SEPOLIA, contract, code_hash: code, from_block: 9, standard, ..Default::default() };
    item.acceptance.mode = mode.to_string();
    Draft { version: 1, text_md: "terms".into(), items: vec![item], quotes: TOKENS.iter().map(|x| quote(&part, x, &ty)).collect(), ..Default::default() }
}

fn accepts(body: &Value) -> Vec<bool> {
    let Some(Value::Obj(rows)) = body.get(amanah::member::QUOTES) else { panic!("quotes: {body:?}") };
    let (_, ty) = eravon();
    rows.iter().map(|(_, v)| galeed_venue::quote::cell_of(&ty, &galeed::hexform::decode_form(v.as_str().unwrap()), &[field::AUTO_ACCEPT]).as_deref() == Some("true")).collect()
}

fn mint(d: &std::path::Path, me: &str, draft: &Draft) {
    let key = crate::publish::signing_key(d, &crate::account::Signer::of(d, me)).expect("the seat's key");
    let step = crate::publish::mint_amanah(d, me, key, draft, None);
    assert!(step.ok, "{}", step.says);
}

fn newest(d: &std::path::Path, me: &str) -> amanah::Version {
    let read = crate::ledger::read(d, me);
    amanah::personal(&amanah::versions(read.rows().expect("the ledger"))).last().cloned().expect("a version")
}

#[test]
fn the_way_a_standard_venue_takes_cases_is_written_into_every_quote_previewed_saved_and_signed() {
    let (_turn, d, me) = crate::desk_port::bench::vault(&[0x68; 16], "judge");
    draft(true, galeed_cli::names::MODE_MANUAL).write(&d, &me).expect("a draft");
    let mut w = Walk::new(crate::roles::Role::Judge);
    w.genesis();
    w.go(Page::Studio);
    let fees = |w: &mut Walk| {
        w.p.shell().desk.studio_tab = 2;
        w.idle(5);
        let got = (w.shows(t(Key::GstudioAcceptAuto)), w.shows(t(Key::GstudioAcceptOffer)));
        w.p.shell().desk.studio_tab = 0;
        w.idle(5);
        got
    };
    let in_hand = |w: &mut Walk| accepts(&w.p.shell().desk.draft.clone().expect("a draft").body());
    assert_eq!(fees(&mut w), (false, true), "taken by hand: the fees page says so");
    for _ in 0..2 {
        w.press(t(Key::StudioModeVenue), 0);
        assert_eq!(in_hand(&mut w), [true, true], "both currencies' quotes say the venue takes the case");
        assert_eq!(fees(&mut w), (true, false), "the fees page says the same");
        w.press(t(Key::of_studio_mode(galeed_cli::names::MODE_MANUAL).expect("a word")), 0);
        assert_eq!(in_hand(&mut w), [false, false], "and back");
        assert_eq!(fees(&mut w), (false, true));
    }
    w.press(t(Key::StudioModeVenue), 0);
    let added = "0x00000000000000000000000000000000000000e3";
    w.p.shell().desk.save_draft_here().expect("saved");
    let mut kept = Draft::read(&d, &me).expect("read");
    kept.quotes.push(quote(&eravon().0, added, &eravon().1));
    kept.write(&d, &me).expect("a currency added after the choice");
    let kept = Draft::read(&d, &me).expect("read");
    assert!(kept.quotes.iter().all(|q| q.cell(&[field::AUTO_ACCEPT]) == Some("true")), "{:?}", kept.quotes);
    assert!(!w.p.shell().desk.draft_disk_moved);
    mint(&d, &me, &kept);
    assert_eq!(accepts(&newest(&d, &me).body), [true, true, true], "the bytes signed");
}

#[test]
fn a_draft_kept_with_the_old_value_is_read_and_signed_by_its_acceptance_on_a_standard_and_on_a_typed_venue() {
    let (_turn, d, me) = crate::desk_port::bench::vault(&[0x69; 16], "judge");
    for standard in [true, false] {
        for (mode, want) in [(galeed_cli::names::MODE_VENUE, true), (galeed_cli::names::MODE_DESK, false), (galeed_cli::names::MODE_MANUAL, false)] {
            let mut old = draft(standard, mode);
            for q in &mut old.quotes {
                q.set(&[field::AUTO_ACCEPT], if want { "false" } else { "true" });
            }
            assert_eq!(accepts(&old.body()), [want, want], "{standard} {mode}: as published from a file");
            let at = Draft::path(&d, &me).expect("a path");
            galeed_store::local::create_dir_all(at.parent().unwrap()).unwrap();
            galeed_store::local::write(&at, &galeed::json::canonical(&old.value()).unwrap()).unwrap();
            let read = Draft::read(&d, &me).expect("read");
            assert!(read.quotes.iter().all(|q| q.cell(&[field::AUTO_ACCEPT]) == Some(if want { "true" } else { "false" })), "{standard} {mode}: as read");
        }
    }
    let mut two = draft(true, galeed_cli::names::MODE_VENUE);
    two.items.push(amanah::Item { chain_id: 1, acceptance: Default::default(), ..two.items[0].clone() });
    two.quotes.truncate(1);
    two.quotes.push(Quote { key: amanah::quote_key(1, &eravon().0, Some(TOKENS[0])), ..two.quotes[0].clone() });
    assert_eq!(accepts(&two.body()), [true, false], "each chain by its own item: Sepolia by the venue, 1 by hand");
}

#[test]
fn a_published_covenant_whose_quotes_do_not_follow_its_acceptance_is_asked_to_be_published_again() {
    let (_turn, d, me) = crate::desk_port::bench::vault(&[0x6a; 16], "judge");
    let good = draft(true, galeed_cli::names::MODE_VENUE);
    good.write(&d, &me).expect("a draft");
    let mut w = Walk::new(crate::roles::Role::Judge);
    w.genesis();
    let Value::Obj(mut body) = good.body() else { panic!("a body") };
    for (k, v) in &mut body {
        if let (true, Value::Obj(rows)) = (k == amanah::member::QUOTES, v) {
            for (_, q) in rows {
                let hex = q.as_str().unwrap().to_string();
                *q = Value::Str(format!("{}0", &hex[..hex.len() - 1]));
            }
        }
    }
    let (root, dir) = crate::publish::ledger_at(&d, &me).expect("its ledger");
    let key = crate::publish::signing_key(&d, &crate::account::Signer::of(&d, &me)).expect("the seat's key");
    let minted = galeed_cli::v1::mint(galeed_cli::v1::Mint { key, root, dir, entry_type: galeed::body::AMANAH, body: Value::Obj(body) });
    assert_eq!(minted.get(galeed_cli::names::K_OK), Some(&Value::Bool(true)), "{minted:?}");
    let offer = || {
        let entry = newest(&d, &me).entry_id;
        let basis = galeed_cli::basisgen::merge(&[galeed_cli::basisgen::reader_window(1, &me, std::slice::from_ref(&me), 0)], &std::collections::BTreeMap::from([(1u64, 100u64)]));
        let doc = amanah::judge_doc(&me, 9, &entry, &me, basis, &amanah::Card::default()).expect("a document");
        amanah::keep_doc(&d, &me, &entry, &doc).expect("kept");
    };
    offer();
    assert_eq!(accepts(&newest(&d, &me).body), [false, false], "as 0.1.4 published it");
    let read = |w: &mut Walk| {
        w.p.shell().desk.read_ledger();
        w.p.shell().desk.read_studio();
        w.idle(3);
        w.p.shell().desk.cross_said()
    };
    w.go(Page::Studio);
    assert_eq!(read(&mut w), Some("studio.cross.accept"));
    let words = crate::window::desk::said("studio.cross.accept");
    let painted = w.painted().concat().replace(['\n', ' '], "");
    assert!(painted.contains(&words.replace(' ', "")), "{words}: {painted}");
    let due = crate::duty::rows(&w.p.shell().desk, None, 0);
    assert!(due.iter().any(|r| r.item == crate::duty::Item::DualPublish), "it is among what is to be done");
    mint(&d, &me, &Draft { version: 2, ..Draft::read(&d, &me).expect("read") });
    offer();
    assert_eq!(accepts(&newest(&d, &me).body), [true, true]);
    assert_eq!(read(&mut w), None, "published again: not said any more");
}

#[test]
fn a_row_with_no_price_is_still_blank_when_the_venue_takes_the_case() {
    let (code, ty) = eravon();
    let mut d = draft(true, galeed_cli::names::MODE_VENUE);
    d.quotes.push(Quote::blank(&amanah::quote_key(SEPOLIA, &code, None), &ty));
    let by = d.by_acceptance();
    assert_eq!(by.set.len(), 3, "victim: one whose draft is changed and not told which quote: {:?}", by.set);
    let mut d = by.draft;
    assert!(d.clone().by_acceptance().set.is_empty(), "alike already: nothing to tell");
    assert_eq!(d.quotes[2].cell(&[field::AUTO_ACCEPT]), Some("true"));
    assert_eq!((blanks_dropped(&mut d), d.quotes.len()), (1, 2), "it goes as soon as a priced row stands, and does not stop the publication");
}
