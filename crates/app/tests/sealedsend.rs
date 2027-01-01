use galeed::json::Value;

fn pile(notes: &[&str]) -> Vec<Vec<u8>> {
    let mut k = [0u8; 32];
    k[31] = 7;
    let secret = app::key::Secret::take(k).expect("a key");
    let g = app::entryx::genesis(&secret, "s").ok().expect("genesis");
    let mut out = vec![g.bytes.clone()];
    for n in notes {
        let body = Value::Obj(vec![("note_md".to_string(), Value::Str(n.to_string())), ("subject".to_string(), Value::Str(g.id.clone()))]);
        out.push(app::entryx::seal(&secret, galeed::tokens::EntryType::Annotation.as_str(), 1, Some(&g.id), body).ok().expect("annotation").bytes);
    }
    out
}

#[test]
fn a_ledger_breaks_by_its_own_hard_findings() {
    assert_eq!(galeed_send::shut::breaks(&pile(&["a"])), Vec::<String>::new(), "one line");
    assert_eq!(galeed_send::shut::breaks(&pile(&["a", "b"])), vec!["EQUIVOCATION".to_string()], "two at one place");
    let headless: Vec<Vec<u8>> = pile(&["a"]).into_iter().skip(1).collect();
    assert_eq!(galeed_send::shut::breaks(&headless), Vec::<String>::new(), "no genesis");
    assert_eq!(galeed_send::shut::breaks(&[]), Vec::<String>::new(), "empty");
}

#[test]
fn the_senders_evidence_is_said_in_the_command_lines_words() {
    use galeed_send::Why;
    let said = galeed_cli::sealedsend::said;
    assert_eq!(said(&Why::NonceUnread { node: "http://n:1".into() }), "http://n:1: nonce unreadable");
    assert_eq!(said(&Why::Funds { need: 10, have: 9 }), "need 10 wei, have 9 wei");
    assert_eq!(said(&Why::Each(vec![Why::Text("a".into()), Why::NoNodes])), "a; no nodes");
    assert_eq!(said(&Why::OnChain { names: vec!["h1".into(), "h2".into()], agreed: Vec::new(), tx: "t".into(), block: 7 }), "h1 h2 t 7");
}

fn landed(receipt: galeed_send::batch::Receipt, offer: Option<galeed_send::batch::Offer>, voided: bool) -> galeed_send::batch::Landed {
    
    let stuck = offer.map(|offer| galeed_send::batch::Stuck {
        txs: vec!["0xaa".into()],
        chain: 31337,
        from: [1; 20],
        nonce: 4,
        to: [2; 20],
        input: vec![3],
        sent: galeed_chain::send::fallback(),
        unpriced: (offer == galeed_send::batch::Offer::PriceUnread).then_some(galeed_send::batch::Unpriced::Unread),
        need: None,
        replay: None,
        offer,
        left: Vec::new(),
    });
    galeed_send::batch::Landed {
        tx: "0xaa".into(),
        chain: 31337,
        confirmed: false,
        receipt,
        sent: 1,
        dropped: 0,
        queue: Vec::new(),
        gas: None,
        calldata: String::new(),
        stuck,
        voided,
        waited: 0,
    }
}

#[test]
fn a_batch_no_node_holds_is_signed_again_only_unused_and_only_on_send() {
    use galeed_chain::send::Fees;
    use galeed_seal::machine::CliAnchor;
    use galeed_send::batch::{Offer, Receipt};
    let fees = Fees { max_fee: 9, priority: 1, gas_limit: 50_000, from_chain: true, data: 0 };
    let unheld = || Some(Offer::Unheld { fees, base_now: 4 });
    let at = galeed_send::batch::again_at;
    let got = at(&landed(Receipt::Unused, unheld(), false), CliAnchor::Send).expect("signed again");
    assert_eq!((got.0.nonce, got.1), (4, fees), "at its own nonce, at the fees offered");
    assert!(at(&landed(Receipt::Unused, unheld(), false), CliAnchor::Queue).is_none(), "queue only sends nothing");
    assert!(at(&landed(Receipt::Unused, Some(Offer::Spent), false), CliAnchor::Send).is_none(), "resent the most times");
    assert!(at(&landed(Receipt::Unused, Some(Offer::PriceUnread), false), CliAnchor::Send).is_none(), "price unread");
    assert!(at(&landed(Receipt::Void, None, true), CliAnchor::Send).is_none(), "void");
    assert!(at(&landed(Receipt::NotYet, Some(Offer::Resend { fees, base_now: 20 }), false), CliAnchor::Send).is_none(), "held by a node: a fee bump, the desktop's");
    assert!(at(&landed(Receipt::Included { status: 1, block: 3 }, None, false), CliAnchor::Send).is_none(), "included");
}

#[test]
fn entries_an_agreed_reading_holds_leave_unless_a_transaction_of_theirs_is_out() {
    use galeed_seal::queue::{Queue, Queued, Step};
    let id = |n: u8| format!("0x{}", format!("{n:02x}").repeat(32));
    let q = Queue {
        items: vec![
            Queued { id: id(0xa1), at: 1, step: Step::Queued, chain: 31337 },
            Queued { id: id(0xb2), at: 2, step: Step::Refused { said: "ON_CHAIN".into() }, chain: 31337 },
            Queued { id: id(0xc3), at: 3, step: Step::Submitted { tx: "0xdd".into(), chain: 31337, nonce: Some(0) }, chain: 31337 },
            Queued { id: id(0xe4), at: 4, step: Step::Queued, chain: 31337 },
            Queued { id: id(0xa1), at: 5, step: Step::Queued, chain: 1 },
        ],
        chain: 31337,
        ..Queue::default()
    };
    let bare = |n: u8| format!("{n:02x}").repeat(32);
    let reading = vec![bare(0xa1), bare(0xb2), bare(0xc3)];
    assert_eq!(galeed_cli::sealedsend::leaving(&q, &reading, 31337), vec![(id(0xa1), 31337), (id(0xb2), 31337)], "the chain read, and no other chain's row");
    assert_eq!(galeed_cli::sealedsend::leaving(&q, &[], 31337), Vec::<(String, u64)>::new(), "a reading that holds none takes none");
}

#[test]
fn names_the_refusal_gives_with_0x_match_the_queue_either_way() {
    use galeed_seal::queue::{Queue, Queued, Step};
    let hex = |n: u8| format!("{n:02x}").repeat(32);
    let q = Queue {
        items: vec![
            Queued { id: format!("0x{}", hex(0xa1)), at: 1, step: Step::Queued, chain: 31337 },
            Queued { id: hex(0xb2).to_ascii_uppercase(), at: 2, step: Step::Queued, chain: 31337 },
        ],
        chain: 31337,
        ..Queue::default()
    };
    let named = vec![format!("0x{}", hex(0xa1)), format!("0x{}", hex(0xb2).to_ascii_uppercase())];
    assert_eq!(galeed_cli::sealedsend::leaving(&q, &named, 31337), vec![(format!("0x{}", hex(0xa1)), 31337), (hex(0xb2).to_ascii_uppercase(), 31337)], "a name with 0x, as the refusal gives it, matches the queue's row with or without 0x");
}

#[test]
fn an_entry_leaves_only_when_every_node_that_answered_says_the_chain_holds_it() {
    use galeed_send::batch::held_by_the_answered;
    let (h, other) = ([0x11u8; 32], [0x22u8; 32]);
    let at = |p: &str, found: &[[u8; 32]]| (p.to_string(), found.to_vec());
    assert!(held_by_the_answered(&[at("a", &[h]), at("b", &[h])], &h), "both places say so");
    assert!(held_by_the_answered(&[at("a", &[h])], &h), "the one place that answered: its word");
    assert!(!held_by_the_answered(&[at("a", &[h]), at("b", &[other])], &h), "one says so, one does not: not agreed");
    assert!(!held_by_the_answered(&[at("a", &[h]), at("a", &[])], &h), "two nodes of one place split: not agreed");
    assert!(held_by_the_answered(&[at("a", &[h]), at("b", &[h]), at("c", &[])], &h), "two places of three alike: theirs");
    assert!(!held_by_the_answered(&[], &h), "no node answered: none");
}

#[test]
fn what_left_and_what_is_still_owed_go_with_the_answer_on_every_road() {
    use galeed_cli::sealedsend::left_and_owed;
    use galeed_seal::queue::{Queue, Queued, Step};
    let id = |b: u8| format!("0x{}", format!("{b:02x}").repeat(32));
    let row = |b: u8, chain: u64| Queued { id: id(b), at: 1, step: Step::Queued, chain };
    let q = Queue { items: vec![row(2, 31337), row(3, 31337), row(2, 10)], chain: 31337, ..Queue::default() };
    let both = vec![id(2), id(3)];
    assert_eq!(left_and_owed(vec![id(1)], None), (vec![id(1)], Vec::new()), "the rest went: what left is named");
    assert_eq!(left_and_owed(vec![id(1), id(4), id(1), id(4)], None).0, vec![id(1), id(4)], "m74 · one that left on two networks of the home is named once; victim: one who counts four gone where two were");
    assert_eq!(left_and_owed(vec![id(1)], Some((None, &q))), (vec![id(1)], both.clone()), "victim: a script told only why the rest did not go, and not that they are still owed");
    assert_eq!(left_and_owed(Vec::new(), Some((Some(&[]), &q))), (Vec::new(), both), "said by one node alone: nothing left, all still to send");
    assert_eq!(left_and_owed(Vec::new(), Some((None, &q))), (Vec::new(), Vec::new()), "a refusal of another kind with nothing cleared is answered as before");
    assert_eq!(left_and_owed(Vec::new(), Some((Some(&[id(2), id(3)]), &q))), (Vec::new(), Vec::new()), "all of them there: as before");
}

#[test]
fn an_entry_queued_before_a_network_was_set_leaves_like_the_others() {
    use galeed_seal::queue::{Queue, Queued, Step};
    let id = format!("0x{}", "a1".repeat(32));
    let q = Queue { items: vec![Queued { id: id.clone(), at: 1, step: Step::Queued, chain: 0 }], chain: 31337, ..Queue::default() };
    assert_eq!(galeed_cli::sealedsend::leaving(&q, std::slice::from_ref(&id), 31337), vec![(id, 31337)], "victim: one who recorded before a network was set, whose row names no chain and never leaves");
}

#[test]
fn a_succession_that_leaves_one_network_after_another_is_named_once() {
    use galeed_cli::sealedsend::{leaving, left_and_owed};
    use galeed_seal::queue::{Place, Queue};
    let id = |b: u8| format!("0x{}", format!("{b:02x}").repeat(32));
    let mut q = Queue { chain: 1, ..Queue::default() };
    for (b, alone) in [(1, true), (2, true), (3, false)] {
        let _ = q.push_entry(&id(b), alone, &[10], 1);
    }
    let all = q.clone();
    let place = |x: &str| (1..=3u8).find(|b| id(*b) == x).map(|b| Place { seq: u64::from(b), alone: b < 3, carried_on: None });
    let (there, mut gone, mut turns) = (vec![id(1), id(2)], Vec::new(), 0);
    while let Some((chain, ids)) = q.next_batch(usize::MAX, place) {
        let on: Vec<String> = leaving(&q, &there, chain).into_iter().map(|(x, _)| x).filter(|x| ids.contains(x)).collect();
        if on.is_empty() {
            break;
        }
        q.seen_out_on(&on, chain);
        gone.extend(on);
        turns += 1;
    }
    assert_eq!((turns, gone.len()), (4, 4), "each leaves the queue of each network in a turn of its own");
    assert_eq!(left_and_owed(gone, None), (there, Vec::new()), "victim: one who counts four gone where two were");
    assert_eq!(left_and_owed(Vec::new(), Some((Some(&[]), &all))).1, vec![id(1), id(2), id(3)], "victim: one who counts what is still owed by it");
}
