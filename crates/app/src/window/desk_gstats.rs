use crate::gstats::{self, Fact, Period, Tally};
use crate::lang::{fill1, fill3, t, Key};
use crate::money::Raw;
use crate::state::Shell;
use galeed_ui::own::table::{Cell, Col};
use galeed_ui::palette::{c, C};

pub fn period_labels() -> [&'static str; 4] {
    [t(Key::GstatsMonth), t(Key::GstatsQuarter), t(Key::GstatsYear), t(Key::U3FilterAll)]
}

pub fn money_cell(s: &Shell, sums: &[(u64, String, Raw)]) -> Cell {
    if sums.is_empty() {
        return Cell::Note("—".to_string());
    }
    let a = sums_amount(s, sums);
    Cell::Money(a.shown, a.whole)
}

fn sums_amount(s: &Shell, sums: &[(u64, String, Raw)]) -> galeed_ui::layer::Amount {
    let each: Vec<galeed_ui::layer::Amount> = sums.iter().map(|(chain, token, n)| crate::money::amount(&s.tokens_on(*chain), token, n)).collect();
    galeed_ui::layer::Amount::new(each.iter().map(|a| a.shown.as_str()).collect::<Vec<_>>().join(" · "), each.iter().map(|a| a.whole.as_str()).collect::<Vec<_>>().join(" · "))
}

fn tile_money(s: &Shell, sums: &[(u64, String, Raw)]) -> (galeed_ui::layer::Amount, String) {
    match sums {
        [] => (galeed_ui::layer::Amount::new("0", "0"), String::new()),
        [(chain, token, n)] => {
            let coins = s.tokens_on(*chain);
            (crate::money::figure_amount(crate::money::decimals(&coins, token), n), crate::money::name(&coins, token))
        }
        _ => (sums_amount(s, sums), String::new()),
    }
}

pub fn member_name(s: &Shell, addr: &str) -> String {
    let labels = s.account().and_then(|g| crate::roster::labels(&s.data, &g).ok()).unwrap_or_default();
    let a = crate::roster::written_address(addr);
    labels.iter().find(|(k, _)| k.eq_ignore_ascii_case(&a)).map_or_else(|| crate::window::desk::rail::short(&a), |(_, l)| l.clone())
}

pub fn tiles(ui: &mut egui::Ui, s: &Shell, id: &str, tally: &Tally) {
    let cases = fill1(Key::GstatsCasesSub, &tally.cases.all.to_string());
    let (standby, standby_sub) = tile_money(s, &tally.standby());
    let (litigation, litigation_sub) = tile_money(s, &tally.litigation());
    galeed_ui::card::grid3(ui, id, 3, |ui, i| {
        let ruled = galeed_ui::layer::Amount::new(tally.cases.ruled.to_string(), tally.cases.ruled.to_string());
        let (title, figure, sub) = match i {
            0 => (t(Key::VerdictRuled), &ruled, cases.as_str()),
            1 => (t(Key::WalletExpectedStandby), &standby, standby_sub.as_str()),
            _ => (t(Key::WalletExpectedLitigation), &litigation, litigation_sub.as_str()),
        };
        let r = galeed_ui::card::tile(ui, &galeed_ui::card::Tile { title, figure: &figure.shown, mark: None, figure_colour: None, sub, mono_figure: false, clickable: false });
        let _ = galeed_ui::layer::amount_tip(r, figure);
    });
    ui.add_space(galeed_ui::tokens::S1);
    let counts = fill3(Key::GstatsCounts, &tally.cases.in_flight.to_string(), &tally.cases.disputed.to_string(), &tally.cases.ended.to_string());
    let counts = if tally.cases.offered > 0 { format!("{} {} \u{b7} {counts}", t(Key::WatchGroupOffers), tally.cases.offered) } else { counts };
    galeed_ui::paint::text(ui, &counts, galeed_ui::tokens::Type::Small, c(C::Ink3));
    if tally.fees_unread > 0 {
        galeed_ui::paint::text(ui, &fill1(Key::GstatsFeesUnread, &tally.fees_unread.to_string()), galeed_ui::tokens::Type::Small, c(C::Warn));
    }
    ui.add_space(galeed_ui::tokens::CARD_GAP);
}

fn ensure(s: &mut Shell, ctx: &egui::Context) {
    let Some(acct) = s.account() else { return };
    if s.figures.of(&acct).is_none() && s.figures.says.is_none() && !s.reading_now(crate::desk_task::Read::GuildFigures) {
        gstats::read_guild(s, Some(ctx), false);
    }
}

pub fn show(ui: &mut egui::Ui, s: &mut Shell) {
    s.sync_guild();
    if let Some(crate::desk_nav::Frame::Figures(who)) = s.nav.top(crate::state::Page::Stats).cloned() {
        return member_page(ui, s, &who);
    }
    let reading = s.reading_now(crate::desk_task::Read::GuildFigures);
    let (audit, _) = super::quality::audit_face(s);
    match super::head_as(ui, s, &[(t(Key::GuildRefresh), galeed_ui::button::Role::Secondary), (t(audit), galeed_ui::button::Role::Secondary)]) {
        Some(0) if !reading => gstats::read_guild(s, Some(ui.ctx()), true),
        Some(1) => {
            if let Some(g) = s.account() {
                super::quality::ask_audits(s, ui.ctx(), &g);
            }
        }
        _ => {}
    }
    if !super::roster_draft_line(ui, s) {
        return;
    }
    let Some(acct) = s.account() else { return };
    ensure(s, ui.ctx());
    if let Some(why) = s.figures.says.clone() {
        super::fault(ui, super::Unread::of(&crate::actions::Refusal::named(why.clone())));
    }
    let mut period = s.figures.period.min(Period::ALL.len() - 1);
    crate::window::desk::common::segmented(ui, "gstats.period", &period_labels(), &[], &[], &mut period);
    s.figures.period = period;
    ui.add_space(galeed_ui::tokens::S2);
    let Some(facts) = s.figures.of(&acct).map(<[Fact]>::to_vec) else {
        galeed_ui::card::card(ui, |ui| galeed_ui::states::hint(ui, t(if reading { Key::PeekReading } else { Key::SetNotRead })));
        return;
    };
    let members: Vec<String> = s.roster.draft.as_ref().map(|d| d.judges.iter().map(|j| crate::roster::written_address(&j.addr)).collect()).unwrap_or_default();
    let wire = s.reader_line();
    let states: Vec<crate::guildaudit::Open> = members
        .iter()
        .map(|m| {
            let fin = s.quality.profiles.iter().find(|p| p.listed.eq_ignore_ascii_case(m)).map(|p| p.final_addr()).unwrap_or_else(|| m.clone());
            crate::guildaudit::state(&wire, &fin)
        })
        .collect();
    let audited: Vec<&String> = members.iter().zip(&states).filter(|(_, st)| crate::guildaudit::done(st)).map(|(m, _)| m).collect();
    let kept: Vec<&Fact> = gstats::of_period(s, &facts, period).into_iter().filter(|f| audited.iter().any(|m| f.member.eq_ignore_ascii_case(m))).collect();
    tiles(ui, s, "gstats.tiles", &gstats::tally(kept.iter().copied()));
    let waiting = members.len() - audited.len();
    if waiting > 0 {
        galeed_ui::paint::text(ui, &fill1(Key::GstatsUnaudited, &waiting.to_string()), galeed_ui::tokens::Type::Small, c(C::Warn));
    }
    for who in s.figures.unread.clone() {
        galeed_ui::paint::text(ui, &fill1(Key::GstatsMemberUnread, &member_name(s, &who)), galeed_ui::tokens::Type::Small, c(C::Warn));
    }
    let fits = crate::guildaudit::cell_states();
    let cols = [Col::new(t(Key::GhomeColMember)), Col::new(t(Key::AuditDo)).fitting(&fits), Col::new(t(Key::ColCase)), Col::new(t(Key::VerdictRuled)), Col::new(t(Key::WalletExpectedStandby)), Col::new(t(Key::WalletExpectedLitigation))];
    let rows: Vec<Vec<Cell>> = members
        .iter()
        .zip(&states)
        .map(|(m, st)| {
            let audit = Cell::Text(crate::guildaudit::cell(st));
            if !crate::guildaudit::done(st) {
                return vec![Cell::Text(member_name(s, m)), audit, Cell::Note("—".to_string()), Cell::Note("—".to_string()), Cell::Note("—".to_string()), Cell::Note("—".to_string())];
            }
            let tl = gstats::tally(gstats::of_member(&kept, m));
            vec![Cell::Text(member_name(s, m)), audit, Cell::Mono(tl.cases.all.to_string()), Cell::Mono(tl.cases.ruled.to_string()), money_cell(s, &tl.standby()), money_cell(s, &tl.litigation())]
        })
        .collect();
    if let Some(i) = crate::window::desk::common::section(ui, t(Key::GstatsByMember), "", |ui| galeed_ui::own::table::stacked(ui, "gstats.members", &cols, &rows, true, true, t(Key::RosterJudgesNone))) {
        s.push(crate::desk_nav::Frame::Figures(members[i].clone()));
    }
}

fn member_page(ui: &mut egui::Ui, s: &mut Shell, who: &str) {
    let Some(acct) = s.account() else { return };
    let period = s.figures.period.min(Period::ALL.len() - 1);
    galeed_ui::card::hero(ui, &member_name(s, who), &format!("{} · {}", t(Key::QualityNumbers), period_labels()[period]), false, &[]);
    let Some(facts) = s.figures.of(&acct).map(<[Fact]>::to_vec) else { return crate::window::desk::gone(ui) };
    let mine: Vec<Fact> = gstats::of_member(&gstats::of_period(s, &facts, period), who).cloned().collect();
    let tl = gstats::tally(mine.iter());
    let ruled = format!("{} / {}", tl.cases.ruled, tl.cases.all);
    let standby = money_text(s, &tl.standby());
    let litigation = money_text(s, &tl.litigation());
    galeed_ui::card::form(ui, |ui, fm| {
        let _ = fm.info(ui, t(Key::VerdictRuled), galeed_ui::card::Show::Text(&ruled));
        let _ = fm.info(ui, t(Key::WalletExpectedStandby), galeed_ui::card::Show::Text(&standby));
        let _ = fm.info(ui, t(Key::WalletExpectedLitigation), galeed_ui::card::Show::Text(&litigation));
    });
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    let amounts = super::gcases::amounts_of(&mine);
    let cols = [Col::new(t(Key::ColCase)), Col::new(amounts.head()), Col::new(t(Key::WalletExpectedStandby)), Col::new(t(Key::WalletExpectedLitigation)), Col::new(t(Key::ColState))];
    let rows: Vec<Vec<Cell>> = mine
        .iter()
        .map(|f| {
            let fee = |x: Option<u128>| x.map_or_else(|| Cell::Note("—".to_string()), |v| crate::money::cell(&s.tokens_on(f.chain), &f.token, &Raw::units(v)));
            let (standby, litigation) = match f.fees {
                Some(fees) if !fees.unread => (fee(fees.standby), fee(fees.litigation)),
                Some(_) => (Cell::Note(t(Key::VerdictRefundUnread).to_string()), Cell::Note(t(Key::VerdictRefundUnread).to_string())),
                None => (Cell::Note("—".to_string()), Cell::Note("—".to_string())),
            };
            vec![super::gcases::case_cell(s, f), super::gcases::amount_cell(s, amounts, f), standby, litigation, super::gcases::state_cell(s, f)]
        })
        .collect();
    let open = crate::window::desk::common::section(ui, t(Key::GstatsByCase), "", |ui| galeed_ui::own::table::stacked(ui, "gstats.cases", &cols, &rows, true, true, t(Key::GuildIncomeNone)));
    let raw: Vec<(&str, galeed_ui::kv::Val)> = mine.iter().map(|f| (t(Key::ColCase), galeed_ui::kv::Val::mono(format!("{} · {} · {}", f.case_id, f.venue, f.seat)))).collect();
    if !raw.is_empty() {
        crate::window::common::details_card(ui, "gstats.member.raw", &raw);
    }
    if let Some(i) = open {
        let key = super::gcases::case_key(mine[i].chain, &mine[i].venue, &mine[i].case_id, mine[i].seat);
        s.go(crate::state::Page::Cases);
        s.push(crate::desk_nav::Frame::GuildCase(key));
    }
}

fn money_text(s: &Shell, sums: &[(u64, String, Raw)]) -> String {
    if sums.is_empty() {
        return "0".to_string();
    }
    sums.iter().map(|(chain, token, n)| crate::money::show(&s.tokens_on(*chain), token, n)).collect::<Vec<_>>().join(" · ")
}
