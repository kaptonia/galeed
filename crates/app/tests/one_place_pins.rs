use galeed::json::Value;

const KEY: [u8; 32] = [0x3c; 32];

fn entry(typ: &str, seq: u64, prev: Option<&[u8]>, body: Value) -> Vec<u8> {
    let key = galeed::cryptox::Privkey::from_bytes(&KEY).expect("a key");
    let author = galeed::hexform::encode(&key.address());
    let prev = prev.map(|p| galeed::hexform::encode(&galeed::cryptox::sha256(p)));
    galeed::envelope::assemble(&author, typ, seq, prev.as_deref(), body, |unsigned| galeed::sign::sign_as(&key, unsigned, galeed::literals::SEAT_JUDGE, galeed::LAW).map(|s| galeed::hexform::encode(&s.sig)))
        .expect("signed")
        .expect("canonical")
}

fn note(n: u8) -> Value {
    Value::Obj(vec![("note_md".into(), Value::Str(format!("note {n}")))])
}

#[test]
fn an_offline_reconciliation_says_its_own_conclusion_never_an_empty_label() {
    let g = entry(galeed::body::GENESIS, 0, None, Value::Obj(vec![("statement_md".into(), Value::Str("works".into()))]));
    let a = entry(galeed::body::ANNOTATION, 1, Some(&g), note(1));
    let clean = app::auditx::offline_items(&[g.clone(), a.clone()]).expect("walked");
    assert!(clean.complete);
    assert_eq!(clean.label, galeed::audit::LABEL_COMPLETE, "a clean walk says it passed");
    let later = entry(galeed::body::ANNOTATION, 2, Some(&a), note(3));
    let gapped = app::auditx::offline_items(&[g.clone(), later]).expect("walked");
    assert!(!gapped.complete);
    assert_eq!(gapped.label, galeed::audit::LABEL_GAPS, "a walk with a soft finding alone says it has gaps, never a broken chain");
    let stray = entry(galeed::body::ANNOTATION, 1, Some(&a), note(2));
    let found = app::auditx::offline_items(&[g, a, stray]).expect("walked");
    assert!(!found.complete);
    assert_eq!(found.label, galeed::audit::LABEL_BROKEN_CHAIN, "a walk with a hard finding says the chain is broken");
}

#[test]
fn a_quotes_auto_accept_follows_the_venues_acceptance_mode_by_the_part_its_key_is_written_with() {
    use app::amanah::{field::AUTO_ACCEPT, quote_key, Draft, Item, Quote};
    let (venue, code) = ("0x00000000000000000000000000000000000000aa", format!("0x{}", "5e".repeat(32)));
    for standard in [false, true] {
        let part = if standard { code.as_str() } else { venue };
        let mut q = Quote::blank(&quote_key(1, part, Some("0xtok")), "(address token,bool autoAccept)");
        q.cells = vec!["0x1111111111111111111111111111111111111111".into(), "false".into()];
        let upper = |x: &str| x.to_ascii_uppercase().replace("0X", "0x");
        let mut item = Item { chain_id: 1, contract: upper(venue), code_hash: upper(&code), standard, ..Item::default() };
        item.acceptance.mode = galeed_cli::names::MODE_VENUE.to_string();
        let mut d = Draft { items: vec![item], quotes: vec![q], ..Draft::default() }.by_acceptance();
        assert_eq!(d.quotes[0].cell(&[AUTO_ACCEPT]), Some("true"), "standard {standard}: the venue accepts by itself");
        assert_eq!(d.clone().by_acceptance(), d, "nothing to write twice");
        d.items[0].acceptance.mode = galeed_cli::names::MODE_DESK.to_string();
        assert_eq!(d.by_acceptance().quotes[0].cell(&[AUTO_ACCEPT]), Some("false"));
    }
}

#[test]
fn a_withdrawals_payout_is_judged_in_one_place_before_any_chain_is_read() {
    use app::publish::payout_to;
    let kept = "0x00000000000000000000000000000000000000Ab";
    let declared = "0x00000000000000000000000000000000000000cd";
    assert_eq!(payout_to(true, Some(declared), kept), Ok(None), "registered: nothing to register");
    assert_eq!(payout_to(false, Some(declared), kept), Ok(Some(declared.to_string())), "a declaration's address first");
    assert_eq!(payout_to(false, None, kept), Ok(Some(kept.to_ascii_lowercase())));
    assert_eq!(payout_to(false, None, ""), Err(galeed_cli::names::R_NO_PAYOUT.to_string()), "neither: refused by name, no read needed");
    assert_eq!(payout_to(false, None, "0xnot"), Err(galeed_cli::names::R_NO_PAYOUT.to_string()));
}

#[test]
fn a_verifications_issuer_reads_a_guild_pointer_or_an_address_as_the_command_line_reads_it() {
    use app::publish::referral::{issuer_given, IssuerFault, IssuerGiven};
    let a = "0x00000000000000000000000000000000000000b2";
    assert!(matches!(issuer_given(&format!("galeed:guild:31337:{a}"), 31337), Ok(IssuerGiven::Pointer(x)) if x == a));
    assert!(matches!(issuer_given(a, 31337), Ok(IssuerGiven::Address(x)) if x == a));
    assert!(matches!(issuer_given(&format!("galeed:guild:1:{a}"), 31337), Err(IssuerFault::OtherChain)));
    assert!(matches!(issuer_given("not one", 31337), Err(IssuerFault::Address(_))));
}

#[test]
fn a_key_moves_sheet_closes_only_on_a_landing_with_no_refusal_since_it_was_sent() {
    use app::moves::{sheet_after, SheetAfter};
    assert_eq!(sheet_after(Some(4), 4), SheetAfter::Close, "landed, nothing refused: closed");
    assert_eq!(sheet_after(Some(4), 5), SheetAfter::Stay, "refused on its way: the sheet stays to be pressed again");
    assert_eq!(sheet_after(None, 9), SheetAfter::Close);
}
