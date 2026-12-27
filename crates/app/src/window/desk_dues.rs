use crate::lang::{t, Key};
use crate::publish::referral::{Draft, DuesAsk};
use crate::state::Shell;
use crate::window::desk::referral as page;
use galeed_ui::button::Role;
use galeed_ui::palette::{c, C};

pub fn show(ui: &mut egui::Ui, s: &mut Shell) {
    page::enter_reads(s);
    let _ = page::standards(ui.ctx(), s, "dues");
    let now = page::page_now(s);
    let mine = s.desk.referral.mine.clone();
    let current = page::current_dues(s);
    let sent = s.desk.referral.sent.iter().any(|(_, d, _)| matches!(d, Draft::Dues(_)));
    let code = current.as_ref().filter(|d| !d.split).map(|d| page::code_words(s, d.chain, &d.payout)).unwrap_or_default();
    let stopped = current.as_ref().is_some_and(|d| d.until.saturating_sub(d.from) <= crate::publish::referral::STOP_MARGIN);
    let live = current.as_ref().is_some_and(|d| d.status == "live") && !stopped && !sent && page::company_line(s).is_none();
    let stop = crate::window::desk::common::section(ui, t(Key::DuesCurrent), "", |ui| {
        let Some(d) = &current else {
            galeed_ui::card::card(ui, |ui| galeed_ui::states::empty(ui, galeed_ui::icons::Glyph::Others, &page::empty_words(mine.as_ref(), Key::RefNoDecls)));
            return false;
        };
        let word = if sent {
            t(Key::RefSending).to_string()
        } else if stopped {
            t(Key::RefStopped).to_string()
        } else {
            page::status_words(&d.status, now, s.zone()).1
        };
        use galeed_ui::own::formrow::KvVal;
        let mut rows: Vec<(String, KvVal)> = vec![
            (t(Key::RefId).to_string(), KvVal::mono(d.id.clone())),
            (t(Key::ColState).to_string(), KvVal::text(word)),
            (t(Key::RefMethod).to_string(), KvVal::text(t(if d.split { Key::RefSplitWord } else { Key::RefOwn }))),
            (t(if d.split { Key::RefGuildPayee } else { Key::RefPayout }).to_string(), KvVal::mono(page::shown(&d.payout)).under(code)),
            (t(Key::DuesRate).to_string(), KvVal::text(page::pct(d.bps))),
            (t(Key::DuesTerm).to_string(), KvVal::text(format!("{} {} {}", crate::clock::day_text(s.zone(), d.from), t(Key::RefTo), crate::clock::day_text(s.zone(), d.until)))),
        ];
        if let Some(at) = d.at {
            rows.push((t(Key::RosterColIssued).to_string(), KvVal::text(s.time_text(at))));
        }
        if let Some(tx) = &d.tx {
            rows.push((t(Key::SendTx).to_string(), KvVal::mono(tx.clone())));
        }
        if !d.note.is_empty() {
            rows.push((t(Key::RefNote).to_string(), KvVal::text(d.note.clone())));
        }
        galeed_ui::own::formrow::kv_card(ui, &rows);
        let hidden: Vec<usize> = if live { vec![] } else { vec![0] };
        page::keys_with(ui, "", &[(Role::Secondary, t(Key::DuesStop))], &hidden).is_some()
    });
    if stop {
        page::open_card(s, Draft::Dues(DuesAsk { stop: true, ..DuesAsk::default() }));
    }
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    if let Some(company) = page::company_line(s) {
        crate::window::desk::common::section(ui, t(Key::RefNew), "", |ui| galeed_ui::paint::text(ui, &company, galeed_ui::tokens::Type::Body, c(C::Ink2)));
    } else if page::dues_form(ui, s) {
        let ask = page::dues_ask(&s.desk.referral.dues, s.zone());
        page::open_card(s, Draft::Dues(ask));
    }
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    let got = s.desk.referral.cases.clone();
    let rows: Vec<page::CaseRow> = got.as_ref().and_then(|c| c.as_ref().ok()).map(|cs| cs.iter().filter(|c| c.dues || c.verdict.is_empty()).cloned().collect()).unwrap_or_default();
    crate::window::desk::common::section(ui, &format!("{} {}", t(Key::DuesMembers), if rows.is_empty() { String::new() } else { rows.len().to_string() }), "", |ui| {
        page::cases_unread(ui, s);
        page::cases_table(ui, s, "dues.members", &rows, true, true, &page::empty_words(got.as_ref(), Key::CasesTableNone));
    });
    page::card(ui.ctx(), s);
}
