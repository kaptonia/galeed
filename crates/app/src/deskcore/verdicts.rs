use crate::state::Shell;
use crate::verdict;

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
    let (seats, items) = crate::deskcore::cases::seats_read(s);
    let data = s.data.clone();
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
            let read: Vec<(String, String)> = committed.iter().filter(|c| c.says.is_none()).map(case_of).collect();
            let here: Vec<(String, String)> = s.seats.iter().zip(&s.seat_items).map(|(x, it)| (x.venue_at(it).to_ascii_lowercase(), x.case_id.to_ascii_lowercase())).collect();
            let kept = |at: &str, case: &str| {
                let k = (at.to_ascii_lowercase(), case.to_ascii_lowercase());
                here.contains(&k) && !read.contains(&k)
            };
            submissions.extend(s.submissions.iter().filter(|c| kept(&c.at, &c.case_id)).cloned());
            let told: Vec<(String, String)> = committed.iter().map(case_of).collect();
            committed.extend(s.committed.iter().filter(|c| kept(&c.at, &c.case_id) && !told.contains(&case_of(c))).cloned());
            s.submissions_whole = Some(said.is_none() && s.cases_read && s.chains_unread.is_empty() && s.cases_unqueried == 0 && here.iter().filter(|(_, case)| !case.is_empty()).all(|k| read.contains(k)));
            let named = |all: &[verdict::Committed]| all.iter().map(|c| (c.case_id.clone(), c.manifest.clone(), c.by.clone())).collect::<Vec<_>>();
            if named(&s.submissions) != named(&submissions) {
                s.post.local += 1;
            }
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
                c.chain = wire.chain_id;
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

pub(crate) const READ_OTHERS: crate::desk_task::Read = crate::desk_task::Read::CommittedAll;

pub(crate) fn submissions_on(data: &std::path::Path, addr: &str, rows: &[crate::ledger::Row], on: &[(crate::watch::Seat, crate::watch::Item)], wire: crate::publish::Wire) -> OnChainSubmissions {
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
            let mut cc = verdict::CaseCommitted { chain: wire.chain_id, at: at.clone(), case_id: seat.case_id.clone(), set: set.clone(), ..verdict::CaseCommitted::default() };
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
                        c.chain = wire.chain_id;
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

fn case_of(c: &verdict::CaseCommitted) -> (String, String) {
    (c.at.to_ascii_lowercase(), c.case_id.to_ascii_lowercase())
}

pub const READ_SUBMISSIONS: crate::desk_task::Read = crate::desk_task::Read::Submissions;

pub(crate) type OnChainSubmissions = (Vec<verdict::Committed>, Vec<verdict::CaseCommitted>, Option<String>, crate::blocktime::Known);
