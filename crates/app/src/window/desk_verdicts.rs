#[allow(unused_imports)]
use crate::window::desk::store::Held;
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
    let waiting: Vec<(usize, &crate::watch::Seat)> = s.seats.iter().enumerate().filter(|(i, seat)| awaits_ruling(s, *i, seat)).collect();
    let cols = [Col::new(t(Key::ColCase)), Col::new(t(Key::VerdictSubmissions))];
    let names = crate::window::desk::cases::CaseNames::of(s, &labels);
    let row_of = |k: usize| {
        let (i, seat) = waiting[k];
        let n = s.submissions.iter().filter(|c| c.case_id == seat.case_id && s.seat_items.get(i).is_some_and(|it| c.at.eq_ignore_ascii_case(seat.venue_at(it))) && c.produced).count();
        vec![names.cell(i), Cell::Note(fill1(Key::VerdictSubmissionsCount, &(n).to_string())), Cell::Empty]
    };
    let waiting_ix: Vec<usize> = waiting.iter().map(|(i, _)| *i).collect();
    let generation = crate::window::desk::common::gen_of(s, ());
    if !waiting.is_empty() {
        galeed_ui::states::hint(ui, crate::deskcore::cases::short_said(s));
    }
    let open = crate::window::desk::common::section(ui, t(Key::VerdictToRule), "", |ui| crate::window::desk::common::rows(ui, "verdict.to-rule", &cols, true, true, t(crate::deskcore::cases::none_said(s, Key::VerdictToRuleNone)), generation, waiting.len(), row_of).row).map(|k| waiting_ix[k]);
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
                let seat = s.seats.iter().position(|x| x.case_id == c.case_id);
                let hay = || {
                    let hay = seat.map_or_else(|| crate::sift::Hay::of(&labels).full(&c.case_id), |k| crate::window::desk::cases::hay_of(&labels, &s.seats[k], s.seat_items.get(k)));
                    hay.full(&c.by).shown([t(class_key(c))])
                };
                crate::sift::held(zone, hay, at[*i].secs(), &needle, &from, &to)
            })
            .collect();
        let row_of = |k: usize| {
            let i = shown[k];
            let c = &subs[i];
            let case = seat_at(s, c).map_or_else(|| crate::window::desk::rail::short(&c.case_id), |i| names.at(i));
            let (mark, word) = if c.produced { (galeed_ui::mark::Mark::Ok, t(Key::VerdictCheckedYes)) } else { (galeed_ui::mark::Mark::Todo, t(Key::U3AuditChipNever)) };
            vec![Cell::Text(t(class_key(c)).to_string()), crate::window::desk::cases::party_cell(&labels, &c.by), Cell::Note(case), Cell::Mono(super::chain_at(zone, at[i])), crate::window::desk::common::pill(mark, word.to_string()), Cell::Empty]
        };
        ui.add_space(galeed_ui::tokens::S2);
        if s.submissions_whole == Some(false) && !subs.is_empty() {
            galeed_ui::states::hint(ui, t(Key::VerdictSubmissionsPart));
        }
        let none = match s.submissions_whole {
            Some(true) => Key::VerdictSubmissionsNone,
            Some(false) if subs.is_empty() => Key::MsgUnreadTitle,
            Some(false) => Key::VerdictSubmissionsNone,
            None => Key::SetNotRead,
        };
        let generation = crate::window::desk::common::gen_of(s, (&needle, &from, &to));
        crate::window::desk::common::past_table(ui, "verdict.submissions", &scols, generation, shown.len(), row_of, true, t(none), &[]).0.map(|k| shown[k])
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

pub fn awaits_ruling(s: &Shell, i: usize, seat: &crate::watch::Seat) -> bool {
    stage_of(s, i, seat).disputed() && to_rule(s, i, seat)
}

fn stage_of(s: &Shell, i: usize, seat: &crate::watch::Seat) -> crate::stage::Stage {
    crate::stage::Stage::of(seat, s.now_on(s.seat_items.get(i).map_or(0, |it| it.chain_id)))
}

pub fn to_rule(s: &Shell, i: usize, seat: &crate::watch::Seat) -> bool {
    not_to_rule(s, i, seat).is_none()
}

pub fn not_to_rule(s: &Shell, i: usize, seat: &crate::watch::Seat) -> Option<crate::lang::Key> {
    crate::resolve::not_to_rule(stage_of(s, i, seat), s.resolved.get(i))
}

fn class_key(c: &verdict::Committed) -> crate::lang::Key {
    if c.verifier.is_some() {
        crate::lang::Key::VerdictClassReport
    } else {
        crate::lang::Key::VerdictClassVenue
    }
}

pub use crate::deskcore::verdicts::read_submissions;




pub use crate::deskcore::verdicts::READ_SUBMISSIONS;

pub use crate::deskcore::verdicts::load_others;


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

fn signer_words(h: &crate::exhibits::Handed) -> String {
    match &h.role {
        Some((class, role)) => crate::exhibits::role_text(class, role),
        None => crate::window::desk::chat::short(&h.from),
    }
}

fn received_at(s: &Shell, h: &crate::exhibits::Handed, got: u64) -> String {
    let (sent, got) = (s.time_text(h.at), s.time_text(got));
    match got.split_once(' ') {
        Some((day, time)) if sent.starts_with(day) => time.to_string(),
        _ => got,
    }
}

fn checks_of(s: &Shell, h: &crate::exhibits::Handed) -> Vec<(galeed_ui::mark::Mark, String)> {
    use crate::exhibits::{Attached, Seen, CLASS_SEAT};
    use galeed_ui::mark::Mark;
    let who = signer_words(h);
    let mut out = vec![match &h.role {
        Some(_) => (Mark::Ok, fill1(Key::EvSigned, &who)),
        None => (Mark::Warn, fill1(Key::EvSigned, t(Key::EvNotMember))),
    }];
    let own = h.role.as_ref().is_some_and(|(class, _)| *class == CLASS_SEAT);
    match h.seen {
        None => out.push((Mark::Warn, t(Key::EvOtherCase).to_string())),
        Some(_) if own => {}
        Some(Seen::Hidden(at)) => out.push((Mark::Ok, fill1(Key::EvHidSame, &received_at(s, h, at)))),
        Some(Seen::Same(at)) => out.push((Mark::Ok, fill1(Key::EvSeen, &received_at(s, h, at)))),
        Some(Seen::None) => {
            let by = if h.role.is_some() && crate::lang::lang() == crate::lang::Lang::En { format!("the {}", who.to_lowercase()) } else { who };
            out.push((Mark::Todo, fill1(Key::EvNotSeen, &by)));
        }
        Some(Seen::Unread) => out.push((Mark::Todo, t(Key::EvUnread).to_string())),
    }
    out.extend(h.attached.map(|a| match a {
        Attached::Matched => (Mark::Ok, t(Key::EvFileSame).to_string()),
        Attached::Missing => (Mark::Warn, t(Key::EvFileLeft).to_string()),
        Attached::NotReceived => (Mark::Todo, t(Key::GovNotReceived).to_string()),
    }));
    out
}

fn messages(ui: &mut egui::Ui, s: &mut Shell, c: &verdict::Committed) {
    let Some(root) = s.account().filter(|a| crate::exhibits::has_records(&s.data, a, &c.case_id, &c.manifest)) else { return };
    let here = {
        let i = seat_at(s, c);
        let pick = i.map(|i| verdict::Pick::of(&s.seats[i], s.seat_items.get(i))).unwrap_or_else(|| verdict::Pick { at: c.at.clone(), case_id: c.case_id.clone(), seat: 0, chain: s.case_chain(&c.case_id, &c.at) });
        crate::window::desk::chat::Here { key: pick.key(), chain: pick.chain, venue: pick.at.to_ascii_lowercase(), case: pick.case_id.clone(), seat: pick.seat }
    };
    let me = crate::window::desk::chat::owner(s).unwrap_or(root);
    crate::window::desk::store::load(s, &here, &me);
    let held = crate::window::desk::store::held(s, &here.key);
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    crate::window::desk::common::section(ui, t(Key::MsgTab), "", |ui| {
        let unread = matches!(held, Held::Unread(_));
        let rows = match held {
            Held::Rows(rows) => rows,
            Held::Reading => return galeed_ui::card::form(ui, |ui, fm| fm.note(ui, t(Key::PeekReading))),
            Held::Unread(why) => {
                super::fault(ui, super::Unread::headed(Key::EvUnread, &crate::actions::Refusal::named(why)));
                Vec::new()
            }
        };
        let Some(r) = rows.into_iter().find(|r| r.manifest.eq_ignore_ascii_case(&c.manifest)) else {
            return galeed_ui::card::form(ui, |ui, fm| fm.note(ui, t(if unread { Key::EvUnread } else { Key::EvNotInStore })));
        };
        galeed_ui::card::card(ui, |ui| {
            let mut first = true;
            let mut gap = |ui: &mut egui::Ui| {
                if !std::mem::take(&mut first) {
                    galeed_ui::paint::rule(ui, galeed_ui::tokens::S2);
                }
            };
            for h in &r.letters {
                gap(ui);
                ui.horizontal(|ui| {
                    galeed_ui::paint::text(ui, &signer_words(h), galeed_ui::tokens::Type::Strong, c_ink());
                    galeed_ui::paint::text(ui, &s.time_text(h.at), galeed_ui::tokens::Type::MonoSmall, galeed_ui::palette::c(C::Ink3));
                });
                galeed_ui::paint::text(ui, &h.words, galeed_ui::tokens::Type::Body, c_ink());
                for (mark, words) in checks_of(s, h) {
                    galeed_ui::states::okline(ui, mark, &words);
                }
            }
            for u in &r.unverified {
                gap(ui);
                galeed_ui::paint::text(ui, &u.file, galeed_ui::tokens::Type::Strong, c_ink());
                let (mark, words) = if u.why == galeed_casepost::refuse::TRANSCRIPT_UNBOUND { (galeed_ui::mark::Mark::Todo, Key::EvPaperUnbound) } else { (galeed_ui::mark::Mark::Bad, Key::EvPaperBad) };
                galeed_ui::states::okline(ui, mark, t(words));
            }
        });
    });
}

fn c_ink() -> egui::Color32 {
    galeed_ui::palette::c(C::Ink)
}

fn submission(ui: &mut egui::Ui, s: &mut Shell) {
    let Some(c) = s.submission_at.and_then(|i| s.submissions.get(i)).cloned() else {
        return crate::window::desk::gone(ui);
    };
    let this_pack = format!("{}{}{}", c.case_id, verdict::PICK_JOIN, c.manifest);
    if s.pack_for != this_pack {
        s.pack.ask();
        s.pack_for = this_pack.clone();
        s.pack_sealed = s.account().and_then(|a| crate::dossier::unpacked_at(&s.data, &a, &c.case_id, &c.manifest)).and_then(|d| verdict::sealed_place(&d)).map(|_| None);
    }
    let labels = crate::window::desk::cases::party_labels(s).unwrap_or_default();
    let who = crate::window::desk::cases::party_name(&labels, &c.by);
    let case = seat_at(s, &c).map_or_else(|| crate::window::desk::rail::short(&c.case_id), |i| crate::window::desk::cases::case_name(s, &labels, i));
    let (pack_says, pack_rows) = s.pack.concluded().cloned().unzip();
    let pack_rows = pack_rows.unwrap_or_default();
    let mismatch = pack_says.is_some_and(|x| x != verdict::PACK_OK) && !c.produced;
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
        if let Some(why) = pack_says {
            super::fault(ui, super::Unread::said(&crate::actions::Refusal::named(why.to_string())));
        }
    }
    let signer = s.account().map_or(verdict::PackSigner::Unpacked, |a| verdict::pack_signer(&s.data, &a, &c.case_id, &c.manifest, false));
    let (signer_says, signer_mark) = match &signer {
        verdict::PackSigner::Signed(v) => (crate::window::desk::cases::party_name(&labels, v), galeed_ui::mark::Mark::Ok),
        verdict::PackSigner::NoReport => (t(Key::VerdictSignerNone).to_string(), galeed_ui::mark::Mark::Todo),
        verdict::PackSigner::Unpacked => (t(Key::VerdictSignerUnpacked).to_string(), galeed_ui::mark::Mark::Todo),
        verdict::PackSigner::Refused(why) => {
            super::fault(ui, super::Unread::headed(Key::VerdictSignerRefused, &crate::actions::Refusal::named(why.to_string())));
            (t(Key::VerdictSignerRefused).to_string(), galeed_ui::mark::Mark::Bad)
        }
    };
    let in_case = s.account().map(|a| crate::dossier::case_files(&s.data, &a, &c.case_id, &c.manifest)).unwrap_or_default();
    let file_rows = if in_case.is_empty() { pack_rows.clone() } else { in_case };
    let checked = !file_rows.is_empty();
    let files_ok = checked && file_rows.iter().all(|r| r.produced);
    let (hash_words, hash_mark) = pack_hash_row(c.produced, pack_says);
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
        galeed_ui::card::form(ui, |ui, fm| {
            let _ = fm.info(ui, t(Key::VerdictColClass), galeed_ui::card::Show::Text(t(class_key(&c))));
            let _ = fm.info(ui, t(Key::VerdictColBy), galeed_ui::card::Show::Text(&who));
            let _ = fm.info(ui, t(Key::ColCase), galeed_ui::card::Show::Text(&case));
            if let Some(v) = &c.verifier {
                crate::window::addrbook_own::party_line(ui, fm, s, t(Key::IdSeatVerifier), v);
            }
            if let Some(n) = s.account().and_then(|a| crate::exhibits::note_of(&s.data, &a, &c.case_id, &c.manifest)) {
                fm.note(ui, &crate::lang::with_detail(t(Key::StudioCardNote), &n));
            }
        });
    });
    messages(ui, s, &c);
    let zk_found = crate::zikaron::found_for(&s.data, &s.account().unwrap_or_default());
    if checked {
        ui.add_space(galeed_ui::tokens::CARD_GAP);
        let fits = crate::window::desk::reader::tag_fits();
        let cols = crate::window::desk::reader::file_cols(&fits);
        let governed = crate::window::desk::reader::governing_of(s, &c.at, &c.case_id);
        let row_of = |i: usize| crate::window::desk::reader::file_cells(&file_rows[i], &governed, &c.manifest);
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
            crate::window::desk::kv(ui, &[(t(Key::VerdictOnchainHash), galeed_ui::kv::Val::mono(&c.manifest))]);
            crate::window::desk::kv(ui, &[(t(Key::VerdictColBy), galeed_ui::kv::Val::mono(&c.by))]);
            crate::window::desk::kv(ui, &[(t(Key::ResignCaseId), galeed_ui::kv::Val::mono(&c.case_id))]);
            crate::window::desk::kv(ui, &[(t(Key::CasesDetailVenue), galeed_ui::kv::Val::mono(&c.at))]);
            crate::window::desk::kv(ui, &[(t(Key::VerdictBlock), galeed_ui::kv::Val::mono(&c.block.to_string()))]);
            if let Some(v) = &c.verifier {
                crate::window::desk::kv(ui, &[(t(Key::IdSeatVerifier), galeed_ui::kv::Val::mono(v))]);
            }
            if let Some(n) = &c.note_hash {
                crate::window::desk::kv(ui, &[(t(Key::VerdictNote), galeed_ui::kv::Val::mono(n))]);
            }
        });
    });
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    let mut pick_pack = false;
    let mut write = false;
    crate::window::desk::common::section(ui, t(Key::VerdictPickPack), "", |ui| galeed_ui::card::card(ui, |ui| {
        crate::window::desk::pick_said(ui, &mut s.pack, |ui, slot| crate::window::desk::pick_field(ui, t(Key::VerdictPackPath), slot, crate::platform::Pick::Folder));
        let (reached, failed) = pack_says.map_or((0, false), |x| verdict::pack_reached(x, !pack_rows.is_empty(), x == verdict::PACK_OK));
        let state = match pack_says {
            None => crate::window::desk::keys::Long::Idle,
            Some(_) if failed => crate::window::desk::keys::Long::Failed,
            Some(_) => crate::window::desk::keys::Long::Done,
        };
        let pressed = crate::window::desk::keys::long_white_key(ui, t(Key::VerdictPickPack), state);
        let pack_pick = egui::Id::new("verdict.pack.pick");
        if pressed && s.pack.chosen() {
            pick_pack = true;
        }
        if let Some(got) = crate::window::desk::common::pick_at(ui.ctx(), pack_pick, (pressed && !s.pack.chosen()).then_some(crate::platform::Pick::Folder)) {
            s.pack.pick(got);
            pick_pack = true;
        }
        if pack_says.is_some() {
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
        let source = s.account().map_or(Err(crate::dossier::Unlocated::Unopened), |a| crate::dossier::locate(&s.data, &a, &c.case_id, &c.manifest));
        if crate::window::desk::keys::key(ui, t(Key::VerdictWhereZikaron), galeed_ui::button::Role::Secondary, source.is_ok()).clicked() {
            match source {
                Ok(crate::dossier::Located::Here) => s.toast.say(t(Key::VerdictZikaronSays)),
                Ok(crate::dossier::Located::Gone) => s.toast.say(t(Key::VerdictZikaronGone)),
                Err(_) => {}
            }
        }
        if let Err(why) = source {
            galeed_ui::paint::text(ui, t(why.sentence()), galeed_ui::tokens::Type::Small, galeed_ui::palette::c(C::Ink3));
            return;
        }
        galeed_ui::paint::text(ui, &(super::said(crate::zikaron::link_says(&found))), galeed_ui::tokens::Type::Small, if found.connected() { galeed_ui::palette::c(C::Ink3) } else { galeed_ui::palette::c(C::Warn) });
    });
    if pick_pack {
        let case = c.case_id.clone();
        let addr = s.account().unwrap_or_default();
        let turn = s.pack.ask();
        let at = std::path::PathBuf::from(s.pack.path().trim());
        if let Some(place) = verdict::sealed_place(&at) {
            s.pack_sealed = Some(Some(place));
        }
        if verdict::only_sealed(&at).is_some() {
            return;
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
                        s.pack.land(turn, (got.says, got.rows));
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
        let key = crate::case_seats::to_rule(s, &c.at, &c.case_id).map(|i| verdict::Pick::of(&s.seats[i], s.seat_items.get(i)).key());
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
    if let Some(me) = crate::window::desk::chat::owner(s) {
        let here = store_here(s);
        crate::window::desk::store::load(s, &here, &me);
    }
    let got = checkout_now(s);
    let mut hit = None;
    if let Some(i) = picked(s) {
        let seat = s.seats[i].clone();
        let labels = crate::window::desk::cases::party_labels(s).unwrap_or_default();
        let sub = format!("{} · {}", t(Key::VerdictPaper), crate::lang::fill1(Key::CasesDetailSeatN, &(seat.seat as usize).to_string()));
        let pill = if got.ok() { (galeed_ui::palette::Tone::Ok, t(Key::VerdictReady)) } else { (galeed_ui::palette::Tone::Warn, t(Key::RailStatusNotReady)) };
        galeed_ui::card::hero(ui, &crate::window::desk::cases::seat_name(s, &labels, i), &sub, false, &[galeed_ui::card::HeroPill { words: pill.1.to_string(), tone: pill.0, live: false }]);
        hit = super::head_as(ui, s, &[(t(Key::StudioSave), galeed_ui::button::Role::Secondary), (t(Key::VerdictSignOutAsk), galeed_ui::button::Role::Guide)]);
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
        let (addr, case, seat, md) = (s.account().unwrap_or_default(), crate::verdict::Pick::case_in(&s.verdict_for).to_string(), crate::verdict::Pick::of_key(&s.verdict_for).map(|p| p.seat), s.verdict_md.clone());
        match crate::desk_action::save_verdict_draft(s, addr, case, seat, md) {
            Ok(None) => s.toast.say(t(Key::DoneDraftSaved)),
            Ok(Some(_)) => s.toast.say(t(Key::DoneDraftSavedAside)),
            Err(e) => s.fail(crate::actions::Refusal::named(e)),
        }
    }
    if hit == Some(1) {
        s.verdict_tab = TABS.len() - 1;
        if got.ok() && !s.worker.busy() {
            s.case_confirm = Some(SIGN_OUT);
        }
    }
}

fn evidence_tab(ui: &mut egui::Ui, s: &mut Shell) {
    let mut load = false;
    let (at, case) = (s.verdict_pick.at.clone(), s.verdict_pick.case_id.clone());
    let cc = case_committed(s, &at, &case);
    let mine = committed_for(s, &at, &case);
    let labels = crate::window::desk::cases::party_labels(s).unwrap_or_default();
    let loaded = matches!(cc.all, Some(Ok(_)));
    let (reading, says, strays) = if loaded { (cc.all_sourcing, None, 0) } else { (cc.sourcing, cc.says.clone(), cc.strays) };
    if let Some(k) = crate::lang_own::sourcing_said(reading, Key::VerdictCommittedSingle) {
        galeed_ui::paint::text(ui, &t(k), galeed_ui::tokens::Type::Small, c(C::Warn));
    }
    if let Some(why) = &says {
        super::fault(ui, committed_unread(why));
    }
    if strays > 0 {
        galeed_ui::paint::text(ui, &(fill1(Key::VerdictCommittedStrays, &(strays).to_string())), galeed_ui::tokens::Type::Small, c(C::Warn));
    }
    if reading == crate::publish::SOURCING_EMPTY_SET {
        galeed_ui::paint::text(ui, &t(Key::VerdictCommittedEmpty), galeed_ui::tokens::Type::Small, c(C::Warn));
    }
    let groups = verdict::grouped(&cc.set, &mine);
    let held = crate::window::desk::store::shown(s, &store_here(s).key);
    if let Some(unheld) = store_unheld(s) {
        galeed_ui::card::form(ui, |ui, fm| fm.note(ui, &unheld));
        ui.add_space(galeed_ui::tokens::CARD_GAP);
    }
    let mut cite_row: Option<crate::exhibits::Row> = None;
    for ((class, head), rows) in held.iter().flat_map(|rows| crate::window::desk::store::GROUPS.map(|g| (g, rows))) {
        let mine_rows: Vec<&crate::exhibits::Row> = rows.iter().filter(|r| r.class == class && r.state != crate::exhibits::ROW_WAITING).collect();
        crate::window::desk::common::section(ui, t(head), "", |ui| galeed_ui::card::form(ui, |ui, fm| {
            if mine_rows.is_empty() {
                fm.note(ui, t(Key::StoreNone));
            }
            for r in &mine_rows {
                fm.key(("verdict-store", r.manifest.clone()));
                let landed = r.state == crate::exhibits::ROW_LANDED;
                let (lead, said) = crate::window::desk::store::standing(r);
                let title = crate::window::desk::store::title_of(r);
                let sub = crate::window::desk::store::sub_of(s, &labels, r);
                let (_, hit) = fm.line(ui, Some(galeed_ui::card::Lead::Mark(lead)), &title, &sub, true, false, c(C::Ink), |ui| {
                    if landed {
                        crate::window::desk::keys::key(ui, t(Key::VerdictInsertCite), galeed_ui::button::Role::Secondary, true).clicked()
                    } else {
                        if let Some(said) = said {
                            crate::window::desk::store::pill(ui, said);
                        }
                        false
                    }
                });
                if hit {
                    cite_row = Some((*r).clone());
                }
            }
        }));
        ui.add_space(galeed_ui::tokens::CARD_GAP);
    }
    if let Some(r) = cite_row {
        insert_cite(ui.ctx(), s, &r);
        s.verdict_tab = 2;
    }
    crate::window::desk::reader::governing_section(ui, s, &at, &case);
    let none_yet = says.is_none() && reading != crate::publish::SOURCING_EMPTY_SET;
    let _ = none_yet;
    for g in [verdict::ByGroup::Declared] {
        let addrs = groups.iter().find(|(x, _)| *x == g).map(|(_, a)| a.clone()).unwrap_or_default();
        if addrs.is_empty() {
            continue;
        }
        crate::window::desk::common::section(ui, t(g.sentence()), "", |ui| galeed_ui::card::form(ui, |ui, fm| {
            for a in &addrs {
                let who = crate::window::desk::cases::party_name(&labels, &a.by);
                for c in &a.rows {
                    evidence_row(ui, fm, c, &who);
                }
            }
        }));
        ui.add_space(galeed_ui::tokens::CARD_GAP);
    }
    let others = groups.iter().find(|(x, _)| *x == verdict::ByGroup::Others).map(|(_, a)| a.clone()).unwrap_or_default();
    galeed_ui::card::form(ui, |ui, fm| match &cc.all {
        None | Some(Err(_)) => {
            if let Some(Err(why)) = &cc.all {
                super::fault(ui, committed_unread(why));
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
                        evidence_row(ui, f, c, &who);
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
}

pub fn store_here(s: &Shell) -> crate::window::desk::chat::Here {
    let p = &s.verdict_pick;
    crate::window::desk::chat::Here { key: p.key(), chain: p.chain, venue: p.at.to_ascii_lowercase(), case: p.case_id.clone(), seat: p.seat }
}

fn body_id(s: &Shell) -> String {
    format!("verdict.body.{}.{}.{}", s.verdict_pick.at, s.verdict_pick.case_id, s.verdict_pick.seat)
}

pub fn insert_cite(ctx: &egui::Context, s: &mut Shell, r: &crate::exhibits::Row) {
    let text = verdict::cite_text(&crate::exhibits::code_of(r), &r.manifest);
    let found = crate::zikaron::found_for(&s.data, &s.account().unwrap_or_default());
    let anchors = s.account().and_then(|a| crate::zikaron::read_pack(&s.data, &a, &s.verdict_pick.case_id, &r.manifest, &found)).map(|z| crate::zikaron::anchor_lines_in(&z)).unwrap_or_default();
    let at = galeed_ui::own::mdedit::last_cursor(ctx, &body_id(s)).unwrap_or_else(|| s.verdict_md.chars().count());
    let end = galeed_ui::own::mdedit::insert_at(&mut s.verdict_md, at, &text);
    verdict::lines_after(&mut s.verdict_md, end, &anchors);
    s.toast.say(t(Key::VerdictCited));
    crate::desk_trace::mark(galeed::marks::Feature::J8);
}

fn evidence_row(ui: &mut egui::Ui, fm: &mut galeed_ui::card::Form, c: &verdict::Committed, who: &str) {
    fm.row_with(ui, None, t(class_key(c)), who, galeed_ui::card::Value::None, |ui| {
        let (tone, word) = if c.produced { (galeed_ui::palette::Tone::Ok, Key::VerdictCheckedYes) } else { (galeed_ui::palette::Tone::Grey, Key::U3AuditChipNever) };
        let _ = galeed_ui::mark::pill(ui, t(word), tone);
    });
}

fn amanah_tab(ui: &mut egui::Ui, s: &mut Shell) {
    let open_id = egui::Id::new("verdict.amanah.text");
    let got = picked(s).and_then(|i| s.resolved.get(i));
    let Some((h, version)) = got.and_then(|r| r.hit.clone().zip(r.version_words())) else {
        let says = got.and_then(|r| r.says()).unwrap_or(crate::resolve::SAYS_NO_HIT);
        super::fault(ui, super::Unread::headed(Key::of_said(says).unwrap_or(Key::ResolveNoHit), &crate::actions::Refusal::named(says.to_string())));
        return;
    };
    let mut open: bool = ui.ctx().data(|d| d.get_temp(open_id)).unwrap_or(false);
    galeed_ui::card::form(ui, |ui, fm| {
        if fm.go(ui, t(Key::VerdictFrozenVersion), &version, true, "").clicked() {
            open = !open;
        }
        let _ = fm.info(ui, t(Key::DetailPick), galeed_ui::card::Show::Copy(&h.entry_id));
    });
    ui.ctx().data_mut(|d| d.insert_temp(open_id, open));
    if open {
        ui.add_space(galeed_ui::tokens::CARD_GAP);
        let text = s.my_versions().unwrap_or_default().into_iter().find(|v| v.entry_id == h.entry_id).map(|v| v.body.get(crate::amanah::member::TEXT_MD).and_then(galeed::json::Value::as_str).unwrap_or_default().to_string());
        crate::window::desk::common::section(ui, t(Key::GuildTabTerms), "", |ui| galeed_ui::card::card(ui, |ui| match text {
            Some(md) => {
                galeed_ui::paint::text(ui, &md, galeed_ui::tokens::Type::Body, c(C::Ink2));
            }
            None => super::fault(ui, super::Unread::headed(Key::VerdictFrozenUnread, &crate::actions::Refusal::named("verdict.frozen.unread".to_string()))),
        }));
    }
}

fn cite_pick_id() -> egui::Id {
    egui::Id::new("verdict.cite.pick")
}

fn cite_menu(ctx: &egui::Context, anchor: egui::Rect, rows: &[crate::exhibits::Row]) -> Option<usize> {
    let id = cite_pick_id();
    if !galeed_ui::menu::is_open(ctx, id) {
        return None;
    }
    let mut order: Vec<usize> = Vec::new();
    let heads: Vec<(&str, Vec<usize>)> = crate::window::desk::store::GROUPS.iter().map(|(class, head)| (t(*head), rows.iter().enumerate().filter(|(_, r)| r.class == *class).map(|(i, _)| i).collect::<Vec<_>>())).filter(|(_, v)| !v.is_empty()).collect();
    let words: Vec<(String, String)> = rows.iter().map(|r| (crate::exhibits::code_of(r), crate::window::desk::store::what(r).unwrap_or_default())).collect();
    let mut items: Vec<galeed_ui::menu::Item> = Vec::new();
    for (head, at) in &heads {
        items.push(galeed_ui::menu::Item::Head(head));
        order.push(usize::MAX);
        for i in at {
            items.push(galeed_ui::menu::Item::Row(galeed_ui::menu::Row { label: &words[*i].0, sub: &words[*i].1, ..Default::default() }));
            order.push(*i);
        }
    }
    galeed_ui::menu::show(ctx, id, anchor, crate::window::desk::common::opens_left(ctx, anchor), 240.0, &items).and_then(|k| order.get(k).copied()).filter(|i| *i != usize::MAX)
}

pub const BULLET: &str = "·";

fn store_unheld(s: &Shell) -> Option<String> {
    match crate::window::desk::store::held(s, &store_here(s).key) {
        Held::Rows(_) => None,
        Held::Reading => Some(t(Key::PeekReading).to_string()),
        Held::Unread(why) => Some(super::refusal_sentence(&crate::actions::Refusal::named(why))),
    }
}

fn body_tab(ui: &mut egui::Ui, s: &mut Shell) {
    let mut import = false;
    let here = store_here(s);
    let landed: Vec<crate::exhibits::Row> = crate::window::desk::store::shown(s, &here.key).unwrap_or_default().into_iter().filter(|r| r.state == crate::exhibits::ROW_LANDED).collect();
    let mut cite: Option<usize> = None;
    let mut cite_anchor: Option<egui::Rect> = None;
    galeed_ui::card::card_pad(ui, egui::vec2(0.0, 0.0), |ui| {
        let tools = super::studio::TOOL_KEYS.map(|k| t(k));
        let has_items = !landed.is_empty();
        let text_id = body_id(s);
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
        let stored: Vec<String> = landed.iter().map(|r| r.manifest.clone()).collect();
        let unresolved = verdict::unresolved(&cites, &stored);
        let unheld = store_unheld(s).filter(|_| !cites.is_empty());
        if let Some(unheld) = &unheld {
            galeed_ui::paint::text(ui, unheld, galeed_ui::tokens::Type::Small, c(C::Ink3));
        }
        if unheld.is_none() && !unresolved.is_empty() {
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
        cite = cite_menu(ui.ctx(), anchor, &landed);
        crate::window::desk::common::stay(ui, cite_pick_id(), anchor);
    }
    if let Some(r) = cite.and_then(|i| landed.get(i)).cloned() {
        insert_cite(ui.ctx(), s, &r);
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
            let goes = rung_lines(ui, s, r);
            for n in 0..r.rungs {
                let inside = verdict::rung_ok(r, n);
                let rung = fill1(Key::VerdictRungN, &(n as usize).to_string());
                let title = goes.get(n as usize).cloned().flatten().map_or(rung.clone(), |g| format!("{rung}{}{g}", verdict::LABEL_SEP));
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

fn rung_lines(ui: &egui::Ui, s: &mut Shell, r: verdict::Rungs) -> Vec<Option<String>> {
    let Some(i) = picked(s) else { return Vec::new() };
    let (Some(seat), Some(item)) = (s.seats.get(i).cloned(), s.seat_items.get(i).cloned()) else { return Vec::new() };
    let read = crate::outcome::want(s, Some(ui.ctx()), seat.venue_at(&item), &seat.case_id, seat.seat, crate::outcome::Ask::Rungs { min: r.min, max: r.max }, false);
    match read {
        Some(Ok(got)) => (0..r.rungs).map(|n| match got.at(Some(n)) {
            Some(Ok(o)) => crate::outcome::heading(&got.roles, o, seat.amount.value()),
            _ => None,
        }).collect(),
        _ => Vec::new(),
    }
}

fn split_card(ui: &mut egui::Ui, s: &mut Shell) {
    let Some(i) = picked(s) else { return };
    let (Some(seat), Some(item)) = (s.seats.get(i).cloned(), s.seat_items.get(i).cloned()) else { return };
    let r = rungs_of(s);
    let title = fill1(Key::VerdictSplitTitle, &(s.verdict_rung as usize).to_string());
    let read = r.has_ladder().then(|| crate::outcome::want(s, Some(ui.ctx()), seat.venue_at(&item), &seat.case_id, seat.seat, crate::outcome::Ask::Rungs { min: r.min, max: r.max }, false));
    let coins = s.tokens_on(item.chain_id);
    let money = |raw: &crate::money::Raw| crate::money::show(&coins, &seat.token, raw);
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
                let _ = fm.info(ui, k, galeed_ui::card::Show::Text(v));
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
    let coins = s.tokens_on(item.chain_id);
    let money = |raw: &crate::money::Raw| crate::money::show(&coins, &seat.token, raw);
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
    let cited = verdict::cites_in(&s.verdict_md).len();
    let order: [usize; 9] = [0, 1, 2, 3, 4, 5, 6, 7, 8];
    let rows: Vec<(galeed_ui::mark::Mark, String, Option<String>)> = order
        .iter()
        .map(|&i| {
            let key = verdict::CHECKS[i];
            let mark = if got.passed[i] { galeed_ui::mark::Mark::Ok } else if got.warnings.contains(&key) { galeed_ui::mark::Mark::Warn } else { galeed_ui::mark::Mark::Todo };
            let tail = match i {
                0 if cited > 0 => Some(fill1(Key::VerdictCitesN, &cited.to_string())),
                1 if cited > 0 => store_unheld(s),
                _ => None,
            };
            (mark, super::said(key), tail)
        })
        .collect();
    let foot = if got.ok() { "" } else { t(Key::VerdictCheckoutBlocked) };
    crate::window::desk::common::section(ui, "", foot, |ui| galeed_ui::card::card(ui, |ui| galeed_ui::states::checks(ui, &rows, false)));
    if s.case_confirm == Some(SIGN_OUT) {
        let text = to_publish(s);
        let mut body = vec![t(Key::VerdictSignOutSays).to_string()];
        let mut settled = true;
        if let Some((line, done)) = chosen_split(ui, s) {
            body.push(line);
            settled = done;
        }
        if !got.warnings.is_empty() {
            body.push(fill1(Key::VerdictWarnings, &got.warnings.iter().map(|w| verdict::unmet(w).map_or_else(|| super::said(w), |k| t(k).to_string())).collect::<Vec<_>>().join(" · ")));
        }
        let labels = crate::window::desk::cases::party_labels(s).unwrap_or_default();
        let seat = picked(s).and_then(|i| Some((i, s.seats.get(i)?)));
        let rows: Vec<(String, String)> = seat.map(|(i, _)| (t(Key::ColCase).to_string(), crate::window::desk::cases::seat_name(s, &labels, i))).into_iter().collect();
        let raw: Vec<(String, String)> = seat.map(|(_, x)| (t(Key::ColCase).to_string(), x.case_id.clone())).into_iter().collect();
        let c = crate::window::desk::sheets::Confirm { id: "verdict.sign-out", title: t(Key::VerdictTabCheckout), body: &body, rows: &rows, raw: &raw, details: t(Key::ToastDetail), whole: Some((t(Key::VerdictToPublish), &text)), cancel: t(Key::CfBack), go: t(Key::VerdictTabCheckout), enabled: got.ok() && settled && !s.worker.busy(), ..Default::default() };
        match crate::window::desk::sheets::confirm(ui.ctx(), &c) {
            Some(true) => {
                s.case_confirm = None;
                sign_out(ui.ctx(), s, text);
            }
            Some(false) => s.case_confirm = None,
            None => {}
        }
    }
}

const SIGN_OUT: &str = "sign-out";

fn checkout_now(s: &Shell) -> verdict::Checkout {
    let Some(i) = picked(s) else {
        return verdict::Checkout::of([false; 9]);
    };
    let seat = &s.seats[i];
    let Some(item) = s.seat_items.get(i).cloned() else {
        return verdict::Checkout::of([false; 9]);
    };
    let committed = committed_to_cite(s, &seat.venue_at(&item).to_ascii_lowercase(), &seat.case_id);
    let amanah = s.resolved.get(i).and_then(|r| r.hit.as_ref()).map(|h| h.entry_id.clone()).unwrap_or_default();
    let stored: Vec<String> = crate::window::desk::store::shown(s, &store_here(s).key).unwrap_or_default().into_iter().filter(|r| r.state == crate::exhibits::ROW_LANDED).map(|r| r.manifest).collect();
    verdict::checkout(&verdict::Draft {
        verdict_md: &s.verdict_md,
        committed: &committed,
        stored: &stored,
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
        governed: crate::governing::received(&crate::window::desk::reader::governing_of(s, &seat.venue_at(&item).to_ascii_lowercase(), &seat.case_id), seat.seat),
    })
}

fn rungs_of(s: &Shell) -> verdict::Rungs {
    picked(s).and_then(|i| s.seats.get(i)).map_or(verdict::Rungs::default(), |x| verdict::Rungs { rungs: x.rungs, min: x.rung_min, max: x.rung_max })
}

fn seat_at(s: &Shell, c: &verdict::Committed) -> Option<usize> {
    let here = |x: &crate::watch::Seat| x.case_id == c.case_id;
    let at = (0..s.seats.len()).find(|i| here(&s.seats[*i]) && s.seat_items.get(*i).is_some_and(|it| c.at.eq_ignore_ascii_case(s.seats[*i].venue_at(it))));
    at.or_else(|| s.seats.iter().position(here))
}

fn to_publish(s: &Shell) -> String {
    let rows = crate::window::desk::store::shown(s, &store_here(s).key).unwrap_or_default();
    verdict::named(&s.verdict_md, &crate::exhibits::names_in(&rows))
}

fn sign_out(ctx: &egui::Context, s: &mut Shell, text: String) {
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
    let ruling = crate::publish::Ruling { rung: s.verdict_rung, verdict_md: text, settled: true, extra: Vec::new(), at: std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()) };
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

fn kv(ui: &mut egui::Ui, k: &str, v: &str) {
    crate::window::desk::kv(ui, &[(k, galeed_ui::kv::Val::mono(v))]);
}

fn committed_unread(why: &crate::publish::CommittedRefused) -> super::Unread {
    let name = if why.who.is_empty() { why.name.to_string() } else { crate::lang::with_detail(why.name, crate::lang::who_detail(&why.who)) };
    super::Unread::headed(Key::of_said(why.name).unwrap_or(Key::RefusalOther), &crate::actions::Refusal::named(name))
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
#[path = "../../tests/window_desk/desk_verdicts_sealed_tests.rs"]
mod sealed_tests;

#[cfg(test)]
#[path = "../../tests/window_desk/desk_handed_tests.rs"]
mod handed_tests;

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
