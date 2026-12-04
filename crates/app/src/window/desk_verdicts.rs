#[allow(unused_imports)]
use galeed_ui::palette::{c, C};
use galeed_ui::own::table::{Cell, Col};
use crate::lang::{t, fill1, Key};
use crate::state::{Shell, VerdictAt};
use crate::verdict;

pub const TABS: [Key; 5] = [Key::VerdictTabEvidence, Key::GuildTabTerms, Key::StudioTabText, Key::VerdictTabDecision, Key::VerdictTabCheckout];

pub fn show(ui: &mut egui::Ui, s: &mut Shell) {
    match s.verdict_at {
        VerdictAt::Tables => tables(ui, s),
        VerdictAt::Submission => submission(ui, s),
        VerdictAt::Verdict => verdict_page(ui, s),
    }
}

fn tables(ui: &mut egui::Ui, s: &mut Shell) {
    let read = super::head(ui, s, &[t(Key::GuildRefresh)]) == Some(0);
    if read {
        crate::window::desk::cases::read_chain_then(s, Some(ui.ctx()), true, Some(read_submissions));
    }
    crate::window::desk::cases::say_chain(ui, s);
    let labels = crate::window::desk::cases::party_labels(s).unwrap_or_default();
    let waiting: Vec<(usize, &crate::watch::Seat)> = s.seats.iter().enumerate().filter(|(i, seat)| to_rule(s, *i, seat)).collect();
    let cols = [Col::new(t(Key::ColCase)), Col::new(t(Key::VerdictSubmissions))];
    let row_of = |k: usize| {
        let (i, seat) = waiting[k];
        let n = s.submissions.iter().filter(|c| c.case_id == seat.case_id && s.seat_items.get(i).is_some_and(|it| c.at.eq_ignore_ascii_case(seat.venue_at(it))) && c.produced).count();
        vec![Cell::Text(crate::window::desk::cases::parties_line(&labels, seat)), Cell::Note(fill1(Key::VerdictSubmissionsCount, &(n).to_string())), Cell::Empty]
    };
    let waiting_ix: Vec<usize> = waiting.iter().map(|(i, _)| *i).collect();
    let generation = crate::window::desk::common::gen_of(s, ());
    let open = crate::window::desk::common::section(ui, t(Key::VerdictToRule), "", |ui| crate::window::desk::common::rows(ui, "verdict.to-rule", &cols, true, true, if s.cases_read { t(Key::VerdictToRuleNone) } else { t(Key::U4ChainUnread) }, generation, waiting.len(), row_of).row).map(|k| waiting_ix[k]);
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    let search_id = egui::Id::new(Key::VerdictSubmissionsSearch as usize);
    let mut needle: String = ui.ctx().data(|d| d.get_temp(search_id)).unwrap_or_default();
    let zone = s.zone();
    let subs = s.submissions.clone();
    let scols = [Col::new(t(Key::VerdictColClass)), Col::new(t(Key::VerdictColBy)), Col::new(t(Key::ColCase)), Col::new(t(Key::ColOnChain)), Col::new(t(Key::VerdictColCheck))];
    let pick = crate::window::desk::common::section(ui, t(Key::VerdictSubmissions), "", |ui| {
        let (from, to) = super::search_row(ui, zone, "verdict.submissions", &mut needle, t(Key::VerdictSubmissionsSearch));
        let at: Vec<super::OnChain> = subs.iter().map(|c| super::block_at(s, s.case_chain(&c.case_id, &c.at), Some(c.block))).collect();
        let shown: Vec<usize> = (0..subs.len())
            .filter(|i| {
                let c = &subs[*i];
                crate::sift::keep(zone, &[&crate::window::desk::cases::party_name(&labels, &c.by), &c.by, &c.case_id], at[*i].secs(), &needle, &from, &to)
            })
            .collect();
        let row_of = |k: usize| {
            let i = shown[k];
            let c = &subs[i];
            let case = s.seats.iter().find(|x| x.case_id == c.case_id).map_or_else(|| crate::window::desk::rail::short(&c.case_id), |x| crate::window::desk::cases::parties_line(&labels, x));
            let (mark, word) = if c.produced { (galeed_ui::mark::Mark::Ok, t(Key::VerdictCheckedYes)) } else { (galeed_ui::mark::Mark::Todo, t(Key::U3AuditChipNever)) };
            vec![Cell::Text(t(class_key(c)).to_string()), crate::window::desk::cases::party_cell(&labels, &c.by), Cell::Note(case), Cell::Mono(super::chain_at(zone, at[i])), crate::window::desk::common::pill(mark, word.to_string()), Cell::Empty]
        };
        ui.add_space(galeed_ui::tokens::S2);
        let generation = crate::window::desk::common::gen_of(s, (&needle, &from, &to));
        crate::window::desk::common::past_table(ui, "verdict.submissions", &scols, generation, shown.len(), row_of, true, t(Key::VerdictSubmissionsNone), &[]).0.map(|k| shown[k])
    });
    ui.ctx().data_mut(|d| d.insert_temp(search_id, needle));
    if let Some(i) = open {
        let key = s.seats.get(i).map(|x| verdict::Pick::of(x, s.seat_items.get(i)).key()).unwrap_or_default();
        s.verdict_tab = 0;
        s.push(crate::desk_nav::Frame::Verdict(key));
        crate::desk_trace::mark(galeed::marks::Feature::J8);
    }
    if let Some(i) = pick {
        if let Some(k) = s.submissions.get(i).map(verdict::submission_key) {
            s.push(crate::desk_nav::Frame::Submission(k));
        }
        crate::desk_trace::mark(galeed::marks::Feature::J8);
    }
}

pub(crate) fn to_rule(s: &Shell, i: usize, seat: &crate::watch::Seat) -> bool {
    seat.accepted != 0 && !galeed_venue::seat::is_final(&seat.state_name) && s.resolved.get(i).is_some_and(crate::resolve::Resolved::ready_to_rule)
}

fn class_key(c: &verdict::Committed) -> crate::lang::Key {
    if c.verifier.is_some() {
        crate::lang::Key::VerdictClassReport
    } else {
        crate::lang::Key::VerdictClassVenue
    }
}

pub fn read_submissions(s: &mut Shell, ctx: Option<&dyn crate::work::Window>, pressed: bool) {
    let Some(addr) = s.account() else {
        s.submissions.clear();
        s.committed.clear();
        s.chain_says = Some(crate::endpoints::NO_SECTION.to_string());
        return;
    };
    let rows = match s.ledger.as_ref().map(crate::ledger::Read::rows) {
        Some(Ok(r)) => r.to_vec(),
        Some(Err(_)) => {
            s.submissions.clear();
            s.committed.clear();
            s.chain_says = Some(crate::ledger::REFUSED_KEY.to_string());
            return;
        }
        None => Vec::new(),
    };
    let (data, seats, items) = (s.data.clone(), s.seats.clone(), s.seat_items.clone());
    let mut chains: Vec<u64> = items.iter().map(|it| it.chain_id).collect();
    chains.dedup();
    let mut seen = Vec::new();
    chains.retain(|c| if seen.contains(c) { false } else { seen.push(*c); true });
    if chains.is_empty() {
        chains.push(s.first_chain());
    }
    crate::desk_action::read(s, ctx, pressed, READ_SUBMISSIONS, move || {
        let parts: Vec<(u64, ())> = chains.iter().map(|c| (*c, ())).collect();
        let (d, a) = (data.clone(), addr.clone());
        let got = crate::endpoints::together(parts, move |chain, _| {
            let on: Vec<(crate::watch::Seat, crate::watch::Item)> = seats.iter().zip(items.iter()).filter(|(_, it)| it.chain_id == chain).map(|(x, it)| (x.clone(), it.clone())).collect();
            Ok(submissions_on(&d, &a, &rows, &on, crate::endpoints::read_line(&d, &a, chain)))
        });
        let mut submissions: Vec<verdict::Committed> = Vec::new();
        let mut committed: Vec<verdict::CaseCommitted> = Vec::new();
        let mut said: Option<String> = None;
        let mut known = crate::blocktime::known(&data, &addr);
        for (_, g) in got {
            match g {
                crate::endpoints::Got::Read((list, cc, why, k)) => {
                    submissions.extend(list);
                    committed.extend(cc);
                    said = said.or(why);
                    known.merge(k);
                }
                other => said = said.or(crate::endpoints::said_of(&other)),
            }
        }
        Box::new(move |s: &mut Shell| {
            s.submissions = submissions;
            s.committed = committed;
            s.moments.merge(known);
            if said.is_some() {
                s.chain_says = said;
            }
            crate::desk_trace::mark(galeed::marks::Feature::J8);
        })
    });
}


type OnChainSubmissions = (Vec<verdict::Committed>, Vec<verdict::CaseCommitted>, Option<String>, crate::blocktime::Known);

fn submissions_on(data: &std::path::Path, addr: &str, rows: &[crate::ledger::Row], on: &[(crate::watch::Seat, crate::watch::Item)], wire: crate::publish::Wire) -> OnChainSubmissions {
    let (data, addr) = (data.to_path_buf(), addr.to_string());
        let line = crate::publish::Line::Wire(&wire).open(wire.chain_id).ok();
        let unread: std::cell::RefCell<Option<String>> = std::cell::RefCell::new(None);
        let record_keys = |v: &str| match line.as_ref().map(|(net, eps)| galeed_cli::v4::chain_record_keys(net, eps, wire.chain_id, v)) {
            Some(Ok(keys)) => keys,
            Some(Err(face)) => {
                unread.borrow_mut().get_or_insert_with(|| crate::publish::says_of(&face));
                Vec::new()
            }
            None => {
                unread.borrow_mut().get_or_insert_with(|| galeed_cli::names::R_READ.to_string());
                Vec::new()
            }
        };
        let mut submissions: Vec<verdict::Committed> = Vec::new();
        let mut committed: Vec<verdict::CaseCommitted> = Vec::new();
        let mut said: Option<String> = None;
        let mut down: Option<crate::publish::CommittedRefused> = None;
        let mut plan: Vec<(&crate::watch::Seat, crate::publish::CommittedAsk, String, verdict::Submitters, Option<String>)> = Vec::new();
        for (seat, item) in on.iter().map(|(x, it)| (x, it)) {
            if seat.case_id.is_empty() {
                continue;
            }
            let ask = crate::publish::CommittedAsk::of(seat, item);
            let at = ask.contract.to_ascii_lowercase();
            if plan.iter().any(|(s, _, a, _, _)| *a == at && s.case_id == seat.case_id) {
                continue;
            }
            let set = verdict::submitters_for(&data, &addr, rows, seat, item, &record_keys);
            let why = unread.take();
            plan.push((seat, ask, at, set, why));
        }
        let ready: Vec<(crate::publish::CommittedAsk, verdict::Submitters)> = plan.iter().filter(|p| p.4.is_none()).map(|(_, ask, _, set, _)| (ask.clone(), set.clone())).collect();
        crate::publish::submissions_ahead(&wire, &ready);
        for (seat, ask, at, set, why) in plan {
            let mut cc = verdict::CaseCommitted { at: at.clone(), case_id: seat.case_id.clone(), set: set.clone(), ..verdict::CaseCommitted::default() };
            if let Some(why) = why {
                said = Some(why);
                cc.says = Some(galeed_cli::names::R_READ.into());
                committed.push(cc);
                continue;
            }
            if let Some(why) = down.clone() {
                cc.says = Some(why);
                committed.push(cc);
                continue;
            }
            match crate::publish::submissions(&wire, &ask, &set) {
                Ok(got) => {
                    let mut list = got.rows;
                    for c in &mut list {
                        crate::verdict::backfill(&data, &addr, c);
                    }
                    submissions.extend(list);
                    cc.sourcing = got.sourcing;
                    cc.strays = got.strays;
                }
                Err(why) => {
                    said = Some(why.says());
                    down = Some(why.clone());
                    cc.says = Some(why);
                }
            }
            committed.push(cc);
        }
        let blocks: Vec<u64> = submissions.iter().map(|c| c.block).collect();
        let known = if down.is_some() { crate::blocktime::known(&data, &addr) } else { crate::blocktime::settle_wire(&data, &addr, &wire, &blocks) };
        (submissions, committed, said, known)
}

pub const READ_SUBMISSIONS: crate::desk_task::Read = crate::desk_task::Read::Submissions;

pub fn load_others(s: &mut Shell, at: &str, case: &str, pressed: bool) {
    let found = s.seats.iter().zip(s.seat_items.iter()).find(|(x, i)| x.case_id == case && x.venue_at(i).eq_ignore_ascii_case(at)).map(|(x, i)| (x.clone(), i.clone()));
    let k = match s.committed.iter().position(|c| c.at == at && c.case_id == case) {
        Some(k) => k,
        None => {
            let addr = s.account().unwrap_or_default();
            let rows = match s.ledger.as_ref().map(crate::ledger::Read::rows) {
                Some(Err(_)) => {
                    s.committed.push(verdict::CaseCommitted { at: at.to_string(), case_id: case.to_string(), all: Some(Err(crate::ledger::REFUSED_KEY.into())), ..verdict::CaseCommitted::default() });
                    return;
                }
                Some(Ok(r)) => r.to_vec(),
                None => Vec::new(),
            };
            let set = found.as_ref().map(|(seat, item)| verdict::submitters_for(&s.data, &addr, &rows, seat, item, &|_| Vec::new())).unwrap_or_default();
            s.committed.push(verdict::CaseCommitted { at: at.to_string(), case_id: case.to_string(), set, ..verdict::CaseCommitted::default() });
            s.committed.len() - 1
        }
    };
    let Some(addr) = s.account() else {
        s.committed[k].all = Some(Err(crate::endpoints::NO_SECTION.into()));
        return;
    };
    let Some((seat, item)) = found else {
        s.committed[k].all = Some(Err(crate::publish::COMMITTED_NO_SEAT.into()));
        return;
    };
    let wire = crate::endpoints::read_line(&s.data, &addr, item.chain_id);
    let (data, at, case) = (s.data.clone(), at.to_string(), case.to_string());
    crate::desk_action::read(s, None, pressed, READ_OTHERS, move || {
        let got = crate::publish::submissions_all(&wire, &crate::publish::CommittedAsk::of(&seat, &item)).map(|read| {
            let mut list = read.rows;
            for c in &mut list {
                crate::verdict::backfill(&data, &addr, c);
            }
            let blocks: Vec<u64> = list.iter().map(|c| c.block).collect();
            (list, read.sourcing, crate::blocktime::settle_wire(&data, &addr, &wire, &blocks))
        });
        Box::new(move |s: &mut Shell| {
            let Some(k) = s.committed.iter().position(|c| c.at == at && c.case_id == case) else { return };
            match got {
                Ok((list, sourcing, known)) => {
                    s.moments.merge(known);
                    let others = list.iter().filter(|c| s.committed[k].set.group_of(&c.by) == verdict::ByGroup::Others).count();
                    s.submissions.retain(|c| !(c.case_id == case && c.at == at));
                    s.submissions.extend(list);
                    s.committed[k].all = Some(Ok(others));
                    s.committed[k].all_sourcing = sourcing;
                }
                Err(why) => s.committed[k].all = Some(Err(why)),
            }
            crate::desk_trace::mark(galeed::marks::Feature::J8);
        })
    });
}

const READ_OTHERS: crate::desk_task::Read = crate::desk_task::Read::CommittedAll;

fn case_committed(s: &Shell, at: &str, case: &str) -> verdict::CaseCommitted {
    s.committed.iter().find(|c| c.at == at && c.case_id == case).cloned().unwrap_or_default()
}

fn committed_to_cite(s: &Shell, at: &str, case: &str) -> Vec<verdict::Committed> {
    let cc = case_committed(s, at, case);
    let mine = committed_for(s, at, case);
    let default: Vec<verdict::Committed> = mine.iter().filter(|c| cc.set.group_of(&c.by) != verdict::ByGroup::Others).cloned().collect();
    let cites = verdict::cites_in(&s.verdict_md);
    let loaded = matches!(cc.all, Some(Ok(_)));
    verdict::cite_set(&cites, &default, || if loaded { Ok(mine.clone()) } else { Err(crate::publish::COMMITTED_UNAVAILABLE) }).unwrap_or(default)
}

fn load_if_cited(s: &mut Shell) {
    let Some(i) = picked(s) else { return };
    let (at, case) = (s.verdict_pick.at.clone(), s.seats[i].case_id.clone());
    let cc = case_committed(s, &at, &case);
    if cc.all.is_some() || cc.case_id.is_empty() {
        return;
    }
    let default: Vec<verdict::Committed> = committed_for(s, &at, &case).into_iter().filter(|c| cc.set.group_of(&c.by) != verdict::ByGroup::Others).collect();
    let mut wanted = false;
    let _ = verdict::cite_set(&verdict::cites_in(&s.verdict_md), &default, || {
        wanted = true;
        Err(crate::publish::COMMITTED_UNAVAILABLE)
    });
    if wanted {
        load_others(s, &at, &case, false);
    }
}

fn picked(s: &Shell) -> Option<usize> {
    verdict::pick_seat(&s.seats, &s.seat_items, &s.verdict_pick)
}

fn committed_for(s: &Shell, at: &str, case: &str) -> Vec<verdict::Committed> {
    s.submissions.iter().filter(|c| c.case_id == case && c.at == at).cloned().collect()
}

fn submission(ui: &mut egui::Ui, s: &mut Shell) {
    let Some(c) = s.submission_at.and_then(|i| s.submissions.get(i)).cloned() else {
        return crate::window::desk::gone(ui);
    };
    let this_pack = format!("{}{}{}", c.case_id, verdict::PICK_JOIN, c.manifest);
    if s.pack_for != this_pack {
        s.pack_rows.clear();
        s.pack_says = None;
        s.pack_for = this_pack.clone();
        s.pack_sealed = s.account().and_then(|a| crate::dossier::unpacked_at(&s.data, &a, &c.case_id, &c.manifest)).and_then(|d| verdict::sealed_place(&d)).map(|_| None);
    }
    let labels = crate::window::desk::cases::party_labels(s).unwrap_or_default();
    let who = crate::window::desk::cases::party_name(&labels, &c.by);
    let case = s.seats.iter().find(|x| x.case_id == c.case_id).map_or_else(|| crate::window::desk::rail::short(&c.case_id), |x| crate::window::desk::cases::parties_line(&labels, x));
    let mismatch = s.pack_says.is_some_and(|x| x != verdict::PACK_OK) && !c.produced;
    let (tone, word) = if c.produced {
        (galeed_ui::palette::Tone::Ok, t(Key::VerdictCheckedYes))
    } else if mismatch {
        (galeed_ui::palette::Tone::Bad, t(Key::StudioCasesDiffers))
    } else {
        (galeed_ui::palette::Tone::Grey, t(Key::U3AuditChipNever))
    };
    let title = format!("{} · {who}", t(class_key(&c)));
    galeed_ui::card::hero(ui, &title, &case, false, &[galeed_ui::card::HeroPill { words: word.to_string(), tone, live: false }]);
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    if mismatch {
        if let Some(why) = s.pack_says {
            super::fault(ui, &super::said(why), "", why);
        }
    }
    let signer = s.account().map_or(verdict::PackSigner::Unpacked, |a| verdict::pack_signer(&s.data, &a, &c.case_id, &c.manifest, false));
    let (signer_says, signer_mark) = match &signer {
        verdict::PackSigner::Signed(v) => (crate::window::desk::cases::party_name(&labels, v), galeed_ui::mark::Mark::Ok),
        verdict::PackSigner::NoReport => (t(Key::VerdictSignerNone).to_string(), galeed_ui::mark::Mark::Todo),
        verdict::PackSigner::Unpacked => (t(Key::VerdictSignerUnpacked).to_string(), galeed_ui::mark::Mark::Todo),
        verdict::PackSigner::Refused(why) => {
            super::fault(ui, t(Key::VerdictSignerRefused), "", why);
            (t(Key::VerdictSignerRefused).to_string(), galeed_ui::mark::Mark::Bad)
        }
    };
    let in_case = s.account().map(|a| crate::dossier::case_files(&s.data, &a, &c.case_id, &c.manifest)).unwrap_or_default();
    let file_rows = if in_case.is_empty() { s.pack_rows.clone() } else { in_case };
    let checked = !file_rows.is_empty();
    let files_ok = checked && file_rows.iter().all(|r| r.produced);
    let (hash_words, hash_mark) = pack_hash_row(c.produced, s.pack_says);
    let recon = vec![
        (t(Key::VerdictOnchainHash).to_string(), String::new(), galeed_ui::mark::Mark::Ok),
        (t(Key::VerdictPackHash).to_string(), hash_words, hash_mark),
        (t(Key::VerdictFilesCheck).to_string(), if checked { fill1(Key::VerdictFilesN, &(file_rows.len()).to_string()) } else { "—".to_string() }, if files_ok { galeed_ui::mark::Mark::Ok } else if checked { galeed_ui::mark::Mark::Bad } else { galeed_ui::mark::Mark::Todo }),
        (t(Key::VerdictUnpacked).to_string(), t(if c.produced { Key::CommonYes } else { Key::CommonNo }).to_string(), if c.produced { galeed_ui::mark::Mark::Ok } else { galeed_ui::mark::Mark::Todo }),
        (t(Key::VerdictSigner).to_string(), signer_says, signer_mark),
    ];
    crate::window::desk::common::section(ui, t(Key::StudioTabReconcile), "", |ui| crate::window::desk::common::results(ui, &recon));
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    crate::window::desk::common::section(ui, t(Key::VerdictThisSubmission), "", |ui| {
        galeed_ui::card::card(ui, |ui| {
            galeed_ui::kv::kv(ui, &[(t(Key::VerdictColClass), galeed_ui::kv::Val::text(t(class_key(&c))))]);
            galeed_ui::kv::kv(ui, &[(t(Key::VerdictColBy), galeed_ui::kv::Val::text(&who))]);
            galeed_ui::kv::kv(ui, &[(t(Key::ColCase), galeed_ui::kv::Val::text(&case))]);
            if let Some(v) = &c.verifier {
                galeed_ui::kv::kv(ui, &[(t(Key::IdSeatVerifier), galeed_ui::kv::Val::text(&crate::window::desk::cases::party_name(&labels, v)))]);
            }
        });
    });
    let zk_found = crate::zikaron::found_for(&s.data, &s.account().unwrap_or_default());
    if checked {
        ui.add_space(galeed_ui::tokens::CARD_GAP);
        let cols = [Col::new(t(Key::U3File)), Col::new("")];
        let row_of = |i: usize| {
            let r = &file_rows[i];
            vec![if r.produced { Cell::Text(r.name.clone()) } else { Cell::Gone(r.name.clone()) }, if r.kit { Cell::Tag(t(Key::VerdictKit).to_string()) } else { Cell::Empty }]
        };
        let generation = crate::window::desk::common::gen_of(s, (&this_pack, file_rows.len()));
        crate::window::desk::common::section(ui, t(Key::VerdictFiles), "", |ui| {
            crate::window::desk::common::rows(ui, "verdict.files", &cols, true, false, t(Key::U3AuditChipNever), generation, file_rows.len(), row_of);
            if let Some(r) = s.account().and_then(|a| crate::zikaron::read_pack(&s.data, &a, &c.case_id, &c.manifest, &zk_found)) {
                ui.add_space(galeed_ui::tokens::S2);
                crate::window::desk::kit_mark(ui, &r, Some(t(Key::VerdictKit)));
            }
        });
    }
    let sealed_for = format!("{}{}{}", c.case_id, verdict::PICK_JOIN, c.manifest);
    if s.pack_sealed.is_some() {
        ui.add_space(galeed_ui::tokens::CARD_GAP);
        let mut open = false;
        crate::window::desk::common::section(ui, t(Key::SealedTitle), "", |ui| galeed_ui::card::card(ui, |ui| {
            crate::window::desk::note_row(ui, t(if c.produced { Key::SealedAllOpen } else { Key::SealedSays }));
            if let Some((_, rows)) = s.sealed_rows.as_ref().filter(|(k, _)| *k == sealed_for) {
                let cells: Vec<(String, String, galeed_ui::mark::Mark)> = rows
                    .iter()
                    .map(|(n, why)| match why {
                        None => (n.clone(), t(Key::SealedDelivered).to_string(), galeed_ui::mark::Mark::Ok),
                        Some(w) => (n.clone(), crate::lang::with_detail(t(Key::SealedUndelivered), super::said(w)), galeed_ui::mark::Mark::Bad),
                    })
                    .collect();
                crate::window::desk::common::results(ui, &cells);
            }
            crate::window::desk::common::field(ui, t(Key::SealedFrom), Some(t(Key::CommonOptional)), |ui| crate::window::desk::pick_any(ui, &mut s.sealed_path));
            crate::window::desk::common::keys_row(ui, |ui| {
                if crate::window::desk::keys::write_key(ui, t(Key::SealedOpen), galeed_ui::button::Role::Secondary, !c.produced && !s.worker.busy()).clicked() {
                    open = true;
                }
            });
        }));
        if open {
            let from = (!s.sealed_path.trim().is_empty()).then(|| std::path::PathBuf::from(s.sealed_path.trim())).or_else(|| s.pack_sealed.clone().flatten());
            let what = crate::work::Signing::OpenSealed { case_id: c.case_id.clone(), manifest: c.manifest.clone(), from };
            crate::desk_action::apply(s, Some(ui.ctx()), crate::desk_action::Action::Sign { what, key: None, batched: false });
        }
    }
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    galeed_ui::card::card(ui, |ui| {
        galeed_ui::fold::fold(ui, "verdict.submission.details", t(Key::ToastDetail), |ui| {
            galeed_ui::kv::kv(ui, &[(t(Key::VerdictOnchainHash), galeed_ui::kv::Val::mono(&c.manifest))]);
            galeed_ui::kv::kv(ui, &[(t(Key::VerdictColBy), galeed_ui::kv::Val::mono(&c.by))]);
            galeed_ui::kv::kv(ui, &[(t(Key::ResignCaseId), galeed_ui::kv::Val::mono(&c.case_id))]);
            galeed_ui::kv::kv(ui, &[(t(Key::CasesDetailVenue), galeed_ui::kv::Val::mono(&c.at))]);
            galeed_ui::kv::kv(ui, &[(t(Key::VerdictBlock), galeed_ui::kv::Val::mono(&c.block.to_string()))]);
            if let Some(v) = &c.verifier {
                galeed_ui::kv::kv(ui, &[(t(Key::IdSeatVerifier), galeed_ui::kv::Val::mono(v))]);
            }
            if let Some(n) = &c.note_hash {
                galeed_ui::kv::kv(ui, &[(t(Key::VerdictNote), galeed_ui::kv::Val::mono(n))]);
            }
        });
    });
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    let mut pick_pack = false;
    let mut write = false;
    crate::window::desk::common::section(ui, t(Key::VerdictPickPack), "", |ui| galeed_ui::card::card(ui, |ui| {
        crate::window::desk::pick_field(ui, t(Key::VerdictPackPath), &mut s.pack_path, crate::platform::Pick::Folder);
        let (reached, failed) = s.pack_says.map_or((0, false), |x| verdict::pack_reached(x, !s.pack_rows.is_empty(), x == verdict::PACK_OK));
        let state = match s.pack_says {
            None => crate::window::desk::keys::Long::Idle,
            Some(_) if failed => crate::window::desk::keys::Long::Failed,
            Some(_) => crate::window::desk::keys::Long::Done,
        };
        let pressed = crate::window::desk::keys::long_white_key(ui, t(Key::VerdictPickPack), state);
        let pack_pick = egui::Id::new("verdict.pack.pick");
        if pressed && !s.pack_path.trim().is_empty() {
            pick_pack = true;
        }
        if let Some(got) = crate::window::desk::common::pick_at(ui.ctx(), pack_pick, (pressed && s.pack_path.trim().is_empty()).then_some(crate::platform::Pick::Folder)) {
            s.pack_path = got;
            pick_pack = true;
        }
        if s.pack_says.is_some() {
            let stages: Vec<crate::window::desk::sheets::Stage> = verdict::PACK_STAGES
                .iter()
                .enumerate()
                .map(|(i, k)| crate::window::desk::sheets::Stage {
                    name: super::said(k),
                    state: if i < reached { crate::window::desk::sheets::StageState::Done } else if i == reached && failed { crate::window::desk::sheets::StageState::Failed } else { crate::window::desk::sheets::StageState::Waiting },
                    count: String::new(),
                })
                .collect();
            crate::window::desk::sheets::stage_line(ui, &stages);
        }
    }));
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    crate::window::desk::common::row_at(ui, galeed_ui::tokens::KEY_H, |ui| {
        if crate::window::desk::keys::key(ui, t(Key::VerdictWrite), galeed_ui::button::Role::Secondary, c.produced).clicked() {
            write = true;
        }
        let found = zk_found.clone();
        let source = s.account().and_then(|a| crate::dossier::locate(&s.data, &a, &c.case_id, &c.manifest));
        if crate::window::desk::keys::key(ui, t(Key::VerdictWhereZikaron), galeed_ui::button::Role::Secondary, source.is_some()).clicked() {
            match &source {
                Some(Ok(_)) => s.toast.say(t(Key::VerdictZikaronSays)),
                Some(Err(_)) => s.toast.say(t(Key::VerdictZikaronGone)),
                None => {}
            }
        }
        galeed_ui::paint::text(ui, &(super::said(crate::zikaron::link_says(&found))), galeed_ui::tokens::Type::Small, if found.connected() { galeed_ui::palette::c(C::Ink3) } else { galeed_ui::palette::c(C::Warn) });
    });
    if pick_pack {
        let case = c.case_id.clone();
        let addr = s.account().unwrap_or_default();
        let at = std::path::PathBuf::from(s.pack_path.trim());
        if let Some(place) = verdict::sealed_place(&at) {
            s.pack_sealed = Some(Some(place));
        }
        let w = crate::endpoints::read_line(&s.data, &addr, s.case_chain(&case, &c.at));
        let manifest = c.manifest.clone();
        let (data, me) = (s.data.clone(), addr.clone());
        crate::desk_action::read(s, Some(ui.ctx()), true, crate::desk_task::Read::PackArrival, move || {
            let current = verdict::pack_current(&data, &me, &crate::publish::Line::Wire(&w), w.chain_id, &at);
            Box::new(move |s: &mut Shell| {
                match crate::desk_action::take_pack(s, addr.clone(), case.clone(), manifest.clone(), at) {
                    Ok(got) => {
                        if got.unpacked && !current.is_empty() {
                            if let Err(e) = crate::dossier::keep_current(&s.data, &addr, &case, &manifest, &current) {
                                s.fail(crate::actions::Refusal::named(e));
                            }
                        }
                        s.pack_rows = got.rows;
                        s.pack_says = Some(got.says);
                        if got.unpacked {
                            read_submissions(s, None, false);
                        }
                    }
                    Err(r) => s.fail(r),
                }
            })
        });
        crate::desk_trace::mark(galeed::marks::Feature::J8);
    }
    if write {
        let key = (0..s.seats.len()).find(|i| s.seats[*i].case_id == c.case_id && s.seat_items.get(*i).is_some_and(|it| s.seats[*i].venue_at(it).eq_ignore_ascii_case(&c.at))).map(|i| verdict::Pick::of(&s.seats[i], s.seat_items.get(i)).key());
        match key {
            Some(k) => {
                s.verdict_tab = 0;
                s.push(crate::desk_nav::Frame::Verdict(k));
            }
            None => s.fail(crate::actions::Refusal::named(crate::resolve::SAYS_NO_HIT.to_string())),
        }
    }
}

fn verdict_page(ui: &mut egui::Ui, s: &mut Shell) {
    if picked(s).is_none() {
        return crate::window::desk::gone(ui);
    }
    load_if_cited(s);
    let got = checkout_now(s);
    let mut hit = None;
    if let Some(i) = picked(s) {
        let seat = s.seats[i].clone();
        let labels = crate::window::desk::cases::party_labels(s).unwrap_or_default();
        let sub = format!("{} · {}", t(Key::VerdictPaper), crate::lang::fill1(Key::CasesDetailSeatN, &(seat.seat as usize).to_string()));
        let pill = if got.ok() { (galeed_ui::palette::Tone::Ok, t(Key::VerdictReady)) } else { (galeed_ui::palette::Tone::Warn, t(Key::RailStatusNotReady)) };
        let busy = s.worker.busy();
        galeed_ui::card::hero(ui, &crate::window::desk::cases::parties_line(&labels, &seat), &sub, false, &[galeed_ui::card::HeroPill { words: pill.1.to_string(), tone: pill.0, live: false }]);
        crate::window::desk::common::keys_row(ui, |ui| {
            if crate::window::desk::keys::key(ui, t(Key::StudioSave), galeed_ui::button::Role::Secondary, true).clicked() {
                hit = Some(0);
            }
            if crate::window::desk::keys::write_key(ui, t(Key::VerdictSignOutAsk), galeed_ui::button::Role::Guide, got.ok() && !busy).clicked() {
                hit = Some(1);
            }
        });
        ui.add_space(galeed_ui::tokens::CARD_GAP);
    }
    let mut vt = s.verdict_tab;
    super::studio::tab_row(ui, &TABS, &mut vt);
    s.verdict_tab = vt;
    match s.verdict_tab {
        0 => evidence_tab(ui, s),
        1 => amanah_tab(ui, s),
        2 => body_tab(ui, s),
        3 => decision_tab(ui, s),
        _ => checkout_tab(ui, s),
    }
    if hit == Some(0) {
        let (addr, case, md) = (s.account().unwrap_or_default(), crate::verdict::Pick::case_in(&s.verdict_for).to_string(), s.verdict_md.clone());
        match crate::desk_action::save_verdict_draft(s, addr, case, md) {
            Ok(None) => s.toast.say(t(Key::DoneDraftSaved)),
            Ok(Some(_)) => s.toast.say(t(Key::DoneDraftSavedAside)),
            Err(e) => s.fail(crate::actions::Refusal::named(e)),
        }
    }
    if hit == Some(1) && got.ok() {
        s.verdict_tab = TABS.len() - 1;
        s.case_confirm = Some(SIGN_OUT);
    }
}

fn evidence_tab(ui: &mut egui::Ui, s: &mut Shell) {
    let mut insert: Option<verdict::Cite> = None;
    let mut load = false;
    let (at, case) = (s.verdict_pick.at.clone(), s.verdict_pick.case_id.clone());
    let cc = case_committed(s, &at, &case);
    let mine = committed_for(s, &at, &case);
    let labels = crate::window::desk::cases::party_labels(s).unwrap_or_default();
    let loaded = matches!(cc.all, Some(Ok(_)));
    let (reading, says, strays) = if loaded { (cc.all_sourcing, None, 0) } else { (cc.sourcing, cc.says.clone(), cc.strays) };
    if reading == galeed_chain::consensus::SOURCING_SINGLE {
        galeed_ui::paint::text(ui, &t(Key::VerdictCommittedSingle), galeed_ui::tokens::Type::Small, c(C::Warn));
    }
    if let Some(why) = &says {
        super::fault(ui, &committed_words(why), "", why.name);
    }
    if strays > 0 {
        galeed_ui::paint::text(ui, &(fill1(Key::VerdictCommittedStrays, &(strays).to_string())), galeed_ui::tokens::Type::Small, c(C::Warn));
    }
    if reading == crate::publish::SOURCING_EMPTY_SET {
        galeed_ui::paint::text(ui, &t(Key::VerdictCommittedEmpty), galeed_ui::tokens::Type::Small, c(C::Warn));
    }
    let groups = verdict::grouped(&cc.set, &mine);
    let none_yet = says.is_none() && reading != crate::publish::SOURCING_EMPTY_SET;
    for g in [verdict::ByGroup::Parties, verdict::ByGroup::Verifiers, verdict::ByGroup::Declared] {
        let addrs = groups.iter().find(|(x, _)| *x == g).map(|(_, a)| a.clone()).unwrap_or_default();
        crate::window::desk::common::section(ui, t(g.sentence()), "", |ui| galeed_ui::card::form(ui, |ui, fm| {
            if addrs.is_empty() {
                if none_yet {
                    fm.note(ui, t(Key::VerdictSubmissionsNone));
                }
                return;
            }
            for a in &addrs {
                let who = crate::window::desk::cases::party_name(&labels, &a.by);
                for c in &a.rows {
                    if evidence_row(ui, fm, c, &who) {
                        insert = Some(verdict::cite_of(c, &short(&c.by)));
                    }
                }
            }
        }));
        ui.add_space(galeed_ui::tokens::CARD_GAP);
    }
    let others = groups.iter().find(|(x, _)| *x == verdict::ByGroup::Others).map(|(_, a)| a.clone()).unwrap_or_default();
    galeed_ui::card::form(ui, |ui, fm| match &cc.all {
        None | Some(Err(_)) => {
            if let Some(Err(why)) = &cc.all {
                super::fault(ui, &committed_words(why), "", why.name);
            }
            fm.row_with(ui, None, t(Key::VerdictByOthersUnloaded), "", galeed_ui::card::Value::None, |ui| {
                if crate::window::desk::keys::key(ui, t(Key::VerdictByOthersLoad), galeed_ui::button::Role::Secondary, !case.is_empty()).clicked() {
                    load = true;
                }
            });
        }
        Some(Ok(n)) => {
            let head = fill1(Key::VerdictByOthersCount, &(*n).to_string());
            let _ = fm.fold(ui, &format!("verdict.others.{case}"), &head, "", |ui, f| {
                for a in &others {
                    let who = crate::window::desk::cases::party_name(&labels, &a.by);
                    for c in &a.rows {
                        if evidence_row(ui, f, c, &who) {
                            insert = Some(verdict::cite_of(c, &short(&c.by)));
                        }
                    }
                }
            });
        }
    });
    if !mine.is_empty() {
        ui.add_space(galeed_ui::tokens::CARD_GAP);
        let blocks: Vec<String> = mine.iter().map(|c| fill1(Key::VerdictAtBlock, &(c.block as usize).to_string())).collect();
        let raw: Vec<(&str, galeed_ui::kv::Val)> = mine.iter().zip(&blocks).map(|(c, b)| (b.as_str(), galeed_ui::kv::Val::mono(c.manifest.clone()))).collect();
        crate::window::common::details_card(ui, "verdict.evidence.raw", &raw);
    }
    if load {
        load_others(s, &at, &case, true);
    }
    if let Some(c) = insert {
        s.verdict_md.push_str(&c.render());
        s.verdict_tab = 2;
        crate::desk_trace::mark(galeed::marks::Feature::J8);
    }
}

fn evidence_row(ui: &mut egui::Ui, fm: &mut galeed_ui::card::Form, c: &verdict::Committed, who: &str) -> bool {
    let mut cite = false;
    fm.row_with(ui, None, t(class_key(c)), who, galeed_ui::card::Value::None, |ui| {
        if c.produced && crate::window::desk::keys::key(ui, t(Key::VerdictInsertCite), galeed_ui::button::Role::Secondary, true).clicked() {
            cite = true;
        }
        let (tone, word) = if c.produced { (galeed_ui::palette::Tone::Ok, Key::VerdictCheckedYes) } else { (galeed_ui::palette::Tone::Grey, Key::U3AuditChipNever) };
        let _ = galeed_ui::mark::pill(ui, t(word), tone);
    });
    cite
}

fn amanah_tab(ui: &mut egui::Ui, s: &mut Shell) {
    crate::window::desk::common::section(ui, t(Key::GuildTabTerms), "", |ui| galeed_ui::card::card(ui, |ui| {
        let hit = picked(s).and_then(|i| s.resolved.get(i)).and_then(|r| r.hit.clone());
        match hit {
            Some(h) => {
                galeed_ui::kv::kv(ui, &[(t(Key::VerdictFrozenVersion), galeed_ui::kv::Val::text(&fill1(Key::GuildVersion, &(h.version as usize).to_string())))]);
                let text = s.my_versions().unwrap_or_default().into_iter().find(|v| v.entry_id == h.entry_id).map(|v| v.body.get(crate::amanah::member::TEXT_MD).and_then(galeed::json::Value::as_str).unwrap_or_default().to_string());
                match text {
                    Some(md) => {
                        galeed_ui::paint::text(ui, &md, galeed_ui::tokens::Type::Body, c(C::Ink2));
                    }
                    None => super::fault(ui, t(Key::VerdictFrozenUnread), "", "verdict.frozen.unread"),
                }
                galeed_ui::fold::fold(ui, "verdict.amanah.raw", t(Key::ToastDetail), |ui| {
                    kv(ui, t(Key::DetailPick), &h.entry_id);
                    kv(ui, t(Key::VerdictFrozenKey), t(match h.key {
                        crate::resolve::Key::Entry => Key::DetailPick,
                        crate::resolve::Key::Text => Key::VerdictFrozenKeyText,
                    }));
                });
            }
            None => super::fault(ui, t(Key::ResolveNoHit), "", crate::resolve::SAYS_NO_HIT),
        }
    }));
}


fn cite_pick_id() -> egui::Id {
    egui::Id::new("verdict.cite.pick")
}

fn cite_picker(ctx: &egui::Context, s: &Shell, anchor: egui::Rect, bounds: egui::Rect, mine: &[verdict::Committed]) -> Option<usize> {
    let id = cite_pick_id();
    if !galeed_ui::menu::is_open(ctx, id) {
        return None;
    }
    let zone = s.zone();
    let labels = crate::window::desk::cases::party_labels(s).unwrap_or_default();
    let shown: Vec<(String, String, String, Option<u64>)> = mine
        .iter()
        .map(|c| {
            let at = super::block_at(s, s.case_chain(&c.case_id, &c.at), Some(c.block));
            (format!("{} · {}", t(class_key(c)), crate::window::desk::cases::party_name(&labels, &c.by)), crate::window::desk::rail::short(&c.case_id), super::chain_at(zone, at), at.secs())
        })
        .collect();
    let items: Vec<galeed_ui::menu::Item> = shown.iter().map(|(label, sub, trail, _)| galeed_ui::menu::Item::Row(galeed_ui::menu::Row { label, sub, trail, ..Default::default() })).collect();
    let keep = |i: usize, q: &str, from: &str, to: &str| shown.get(i).zip(mine.get(i)).is_some_and(|(row, c)| crate::sift::keep(zone, &[row.0.as_str(), c.by.as_str(), c.case_id.as_str()], row.3, q, from, to));
    super::with_dates(zone, |dates| {
        let spec = galeed_ui::pick::Spec { hint: t(Key::VerdictCiteSearch), empty: t(Key::VerdictCiteEmpty), w: crate::window::desk::dims::PICK_WIDE_W, dates: Some(dates) };
        galeed_ui::pick::show_from(ctx, None, id, anchor, bounds, crate::window::desk::common::opens_left(ctx, anchor), &spec, &items, &keep)
    })
}

pub const BULLET: &str = "·";

fn body_tab(ui: &mut egui::Ui, s: &mut Shell) {
    let mut import = false;
    let mine = committed_to_cite(s, &s.verdict_pick.at, &s.verdict_pick.case_id);
    let mut cite: Option<usize> = None;
    let mut cite_anchor: Option<egui::Rect> = None;
    galeed_ui::card::card_pad(ui, egui::vec2(0.0, 0.0), |ui| {
        let tools = super::studio::TOOL_KEYS.map(|k| t(k));
        let has_items = !mine.is_empty();
        let text_id = format!("verdict.body.{}.{}.{}", s.verdict_pick.at, s.verdict_pick.case_id, s.verdict_pick.seat);
        galeed_ui::own::mdedit::md_editor(ui, &text_id, &mut s.verdict_md, tools, 420.0, |ui| {
            if has_items {
                let key = crate::window::desk::common::menu_key(ui, t(Key::VerdictCiteMenu), true);
                if key.clicked() {
                    galeed_ui::menu::toggle(ui.ctx(), cite_pick_id());
                }
                cite_anchor = Some(key.rect);
            }
            if crate::window::desk::keys::key(ui, t(Key::StudioTextImport), galeed_ui::button::Role::Plain, true).clicked() {
                import = true;
            }
        });
        galeed_ui::paint::rule(ui, 0.0);
        egui::Frame::new().inner_margin(egui::Margin::symmetric(16, 8)).show(ui, |ui| {
            ui.set_width(ui.available_width());
        let cites = verdict::cites_in(&s.verdict_md);
        galeed_ui::paint::text(ui, &(fill1(Key::VerdictCitesCount, &(cites.len()).to_string())), galeed_ui::tokens::Type::Small, c(C::Ink3));
        let unresolved = verdict::unresolved(&cites, &mine);
        if !unresolved.is_empty() {
            crate::window::desk::common::fault_line(ui, t(Key::VerdictUnresolved));
            galeed_ui::fold::fold(ui, "verdict.unresolved.raw", t(Key::ToastDetail), |ui| {
                for m in &unresolved {
                    kv(ui, t(Key::VerdictUnresolved), m);
                }
            });
        }
        });
    });
    if let Some(anchor) = cite_anchor {
        cite = cite_picker(ui.ctx(), s, anchor, ui.clip_rect(), &mine);
        crate::window::desk::common::stay(ui, cite_pick_id(), anchor);
    }
    if let Some(c) = cite.and_then(|i| mine.get(i)) {
        s.verdict_md.push_str(&verdict::cite_of(c, &short(&c.by)).render());
        let found = crate::zikaron::found_for(&s.data, &s.account().unwrap_or_default());
        if let Some(r) = s.account().and_then(|a| crate::zikaron::read_pack(&s.data, &a, &c.case_id, &c.manifest, &found)) {
            for line in crate::zikaron::anchor_lines_in(&r) {
                s.verdict_md.push('\n');
                s.verdict_md.push_str(&line);
            }
        }
        crate::desk_trace::mark(galeed::marks::Feature::J8);
    }
    if let Some(path) = crate::window::desk::common::pick_at(ui.ctx(), egui::Id::new("verdict.text.pick"), import.then_some(crate::platform::Pick::File)) {
        {
            match verdict::import_text(std::path::Path::new(&path)) {
                Ok(text) => {
                    s.verdict_md = text;
                    s.toast.say(t(Key::VerdictImported));
                    crate::desk_trace::mark(galeed::marks::Feature::J8);
                }
                Err(e) => s.fail(crate::actions::Refusal::named(e)),
            }
        }
    }
}

fn decision_tab(ui: &mut egui::Ui, s: &mut Shell) {
    let r = rungs_of(s);
    crate::window::desk::common::section(ui, t(Key::VerdictTabDecision), "", |ui| galeed_ui::card::form(ui, |ui, fm| {
        if r.has_ladder() {
            let why = crate::lang::filln(Key::VerdictRungOutside, &[&(r.min as usize).to_string(), &(r.max as usize).to_string()]);
            for n in 0..r.rungs {
                let inside = verdict::rung_ok(r, n);
                let title = fill1(Key::VerdictRungN, &(n as usize).to_string());
                if crate::window::desk::common::choice(ui, fm, &title, if inside { "" } else { why.as_str() }, s.verdict_rung == n, inside) {
                    s.verdict_rung = n;
                }
            }
        } else {
            fm.note(ui, t(Key::VerdictRungNone));
        }
    }));
    split_card(ui, s);
}

fn split_card(ui: &mut egui::Ui, s: &mut Shell) {
    let Some(i) = picked(s) else { return };
    let (Some(seat), Some(item)) = (s.seats.get(i).cloned(), s.seat_items.get(i).cloned()) else { return };
    let r = rungs_of(s);
    let title = fill1(Key::VerdictSplitTitle, &(s.verdict_rung as usize).to_string());
    let read = r.has_ladder().then(|| crate::outcome::want(s, Some(ui.ctx()), seat.venue_at(&item), &seat.case_id, seat.seat, crate::outcome::Ask::Rungs { min: r.min, max: r.max }, false));
    let money = |raw: &crate::money::Raw| crate::money::show(&s.token_rows, &seat.token, raw);
    let rows: Vec<(String, String)> = match read {
        None => vec![(title.clone(), t(Key::OutcomeUndetermined).to_string())],
        Some(None) => vec![(title.clone(), t(Key::OutcomeReading).to_string())],
        Some(Some(Err(e))) => vec![(e.word().to_string(), super::said(e.reason()))],
        Some(Some(Ok(got))) => match got.at(Some(s.verdict_rung)) {
            Some(Ok(o)) => crate::outcome::lines(&got.roles, o, &money),
            Some(Err(e)) => vec![(e.word().to_string(), super::said(e.reason()))],
            None => vec![(title.clone(), t(Key::OutcomeUnread).to_string())],
        },
    };
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    crate::window::desk::common::section(ui, &title, "", |ui| {
        galeed_ui::card::form(ui, |ui, fm| {
            for (k, v) in &rows {
                fm.row(ui, k, "", galeed_ui::card::Value::Text(v));
            }
        });
    });
}

fn chosen_split(ui: &egui::Ui, s: &mut Shell) -> Option<(String, bool)> {
    let i = picked(s)?;
    let (seat, item) = (s.seats.get(i).cloned()?, s.seat_items.get(i).cloned()?);
    if !rungs_of(s).has_ladder() {
        return Some((fill1(Key::VerdictSplitChosen, t(Key::OutcomeUndetermined)), true));
    }
    let rung = s.verdict_rung;
    let got = crate::outcome::want(s, Some(ui.ctx()), seat.venue_at(&item), &seat.case_id, seat.seat, crate::outcome::Ask::Rung(rung), false);
    let money = |raw: &crate::money::Raw| crate::money::show(&s.token_rows, &seat.token, raw);
    let settled = got.is_some();
    let said = match got {
        None => t(Key::OutcomeReading).to_string(),
        Some(Ok(read)) => match read.at(Some(rung)) {
            Some(Ok(o)) => crate::outcome::one_line(&read.roles, o, &money),
            Some(Err(e)) => e.word().to_string(),
            None => t(Key::OutcomeUnread).to_string(),
        },
        Some(Err(e)) => e.word().to_string(),
    };
    Some((fill1(Key::VerdictSplitChosen, &said), settled))
}

fn checkout_tab(ui: &mut egui::Ui, s: &mut Shell) {
    let got = checkout_now(s);
    let rows: Vec<(String, String, galeed_ui::mark::Mark)> = verdict::CHECKS
        .iter()
        .enumerate()
        .map(|(i, key)| (super::said(key), String::new(), if got.passed[i] { galeed_ui::mark::Mark::Ok } else if got.warnings.contains(key) { galeed_ui::mark::Mark::Warn } else { galeed_ui::mark::Mark::Bad }))
        .collect();
    let foot = if got.ok() { None } else { Some(t(Key::VerdictCheckoutBlocked)) };
    crate::window::desk::common::section(ui, "", foot.unwrap_or(""), |ui| galeed_ui::card::form(ui, |ui, fm| {
        for (words, _, mark) in &rows {
            fm.row_with(ui, Some(*mark), words, "", galeed_ui::card::Value::None, |_| {});
        }
    }));
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    let busy = s.worker.busy();
    if crate::window::desk::common::keys_row(ui, |ui| crate::window::desk::keys::write_key(ui, t(Key::VerdictSignOutAsk), galeed_ui::button::Role::Guide, got.ok() && !busy).clicked()) {
        s.case_confirm = Some(SIGN_OUT);
        if let Some((seat, item)) = picked(s).and_then(|i| Some((s.seats.get(i).cloned()?, s.seat_items.get(i).cloned()?))) {
            let rung = s.verdict_rung;
            let _ = crate::outcome::want(s, Some(ui.ctx()), seat.venue_at(&item), &seat.case_id, seat.seat, crate::outcome::Ask::Rung(rung), true);
        }
    }
    if s.case_confirm == Some(SIGN_OUT) {
        let mut body = vec![t(Key::VerdictSignOutSays).to_string()];
        let mut settled = true;
        if let Some((line, done)) = chosen_split(ui, s) {
            body.push(line);
            settled = done;
        }
        if !got.warnings.is_empty() {
            body.push(crate::lang::with_detail(t(Key::VerdictWarnings), got.warnings.iter().map(|w| super::said(w)).collect::<Vec<_>>().join(" · ")));
        }
        let c = crate::window::desk::sheets::Confirm { id: "verdict.sign-out", title: t(Key::VerdictTabCheckout), body: &body, note: None, cancel: t(Key::CfBack), go: t(Key::VerdictTabCheckout), enabled: got.ok() && settled && !s.worker.busy(), ..Default::default() };
        match crate::window::desk::sheets::confirm(ui.ctx(), &c) {
            Some(true) => {
                s.case_confirm = None;
                sign_out(ui.ctx(), s);
            }
            Some(false) => s.case_confirm = None,
            None => {}
        }
    }
}

const SIGN_OUT: &str = "sign-out";

fn checkout_now(s: &Shell) -> verdict::Checkout {
    let Some(i) = picked(s) else {
        return verdict::Checkout::of([false; 8]);
    };
    let seat = &s.seats[i];
    let Some(item) = s.seat_items.get(i).cloned() else {
        return verdict::Checkout::of([false; 8]);
    };
    let committed = committed_to_cite(s, &seat.venue_at(&item).to_ascii_lowercase(), &seat.case_id);
    let amanah = s.resolved.get(i).and_then(|r| r.hit.as_ref()).map(|h| h.entry_id.clone()).unwrap_or_default();
    verdict::checkout(&verdict::Draft {
        verdict_md: &s.verdict_md,
        committed: &committed,
        rungs: rungs_of(s),
        rung: s.verdict_rung,
        amanah: &amanah,
        signers_checked: s.account().is_some_and(|a| verdict::cited_signers(&s.data, &a, &seat.case_id, &s.verdict_md)),
        subject_id: &seat.case_id,
        subject_seat: seat.seat,
        case_id: &seat.case_id,
        seat: seat.seat,
        chain_id: item.chain_id,
        contract: seat.venue_at(&item),
        code_hash: &item.code_hash,
    })
}

fn rungs_of(s: &Shell) -> verdict::Rungs {
    picked(s).and_then(|i| s.seats.get(i)).map_or(verdict::Rungs::default(), |x| verdict::Rungs { rungs: x.rungs, min: x.rung_min, max: x.rung_max })
}

fn sign_out(ctx: &egui::Context, s: &mut Shell) {
    let got = checkout_now(s);
    if !got.ok() {
        s.fail(crate::actions::Refusal::named(got.missing.first().unwrap_or(&"checkout").to_string()));
        return;
    }
    let Some(who) = s.signer() else {
        s.fail(crate::actions::Refusal::ScreenLocked);
        return;
    };
    let addr = who.account().to_string();
    let Some(i) = picked(s) else { return };
    let Some(item) = s.seat_items.get(i).cloned() else { return };
    if s.resolved.get(i).and_then(|r| r.extra_type.as_deref()).is_some_and(|ty| !ty.trim().is_empty()) {
        s.fail(crate::actions::Refusal::named(verdict::EXTRA_WANTED.to_string()));
        return;
    }
    let case = s.seats[i].case_id.clone();
    let seat = s.seats[i].seat;
    let contract = s.seats[i].venue_at(&item).to_string();
    let ruling = crate::publish::Ruling { rung: s.verdict_rung, verdict_md: s.verdict_md.clone(), extra: Vec::new(), at: std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()) };
    let wire = match crate::endpoints::press_line(&s.data, &addr, item.chain_id, "") {
        Ok(w) => w,
        Err(why) => {
            s.fail(crate::actions::Refusal::named(why));
            return;
        }
    };
    s.refusal = None;
    crate::window::desk::studio::sign_job(ctx, s, crate::work::Signing::RuleSeat { wire, contract, case_id: case, seat, ruling });
    crate::desk_trace::mark(galeed::marks::Feature::J8);
}

fn short(addr: &str) -> String {
    let a = addr.trim_start_matches("0x");
    if a.chars().count() < 10 {
        return addr.to_string();
    }
    galeed::hexform::prefixed(&super::elide(a, 0, 4, 2))
}

fn kv(ui: &mut egui::Ui, k: &str, v: &str) {
    galeed_ui::kv::kv(ui, &[(k, galeed_ui::kv::Val::mono(v))]);
}

fn committed_words(why: &crate::publish::CommittedRefused) -> String {
    let head = super::said(why.name);
    if why.who.is_empty() { head } else { crate::lang::two_lines(head, super::detail_words(&crate::lang::who_detail(&why.who))) }
}

pub fn pack_hash_row(produced: bool, says: Option<&'static str>) -> (String, galeed_ui::mark::Mark) {
    use galeed_ui::mark::Mark;
    match (produced, says) {
        (true, _) => (super::said(verdict::PACK_OK), Mark::Ok),
        (false, Some(x)) if x == verdict::PACK_OK => (super::said(x), Mark::Ok),
        (false, Some(x)) => (super::said(x), Mark::Bad),
        (false, None) => (t(Key::VerdictPackHashNone).to_string(), Mark::Todo),
    }
}

#[cfg(test)]
mod pack_tests {
    use super::*;

    #[test]
    fn the_pack_row_says_and_marks_from_one_reading() {
        use galeed_ui::mark::Mark;
        let other = verdict::PACK_UNREADABLE;
        assert_eq!(pack_hash_row(true, Some(other)), (super::super::said(verdict::PACK_OK), Mark::Ok), "unpacked: the words of the reading that matched, never a stale pick's");
        assert_eq!(pack_hash_row(false, Some(other)).1, Mark::Bad);
        assert_eq!(pack_hash_row(false, Some(other)).0, super::super::said(other));
        assert_eq!(pack_hash_row(false, None), (t(Key::VerdictPackHashNone).to_string(), Mark::Todo));
    }
}
