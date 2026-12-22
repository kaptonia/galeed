use crate::lang::{t, Key};
use crate::state::{Page, Shell};
use galeed_ui::icons::Glyph;

pub type Item = (Glyph, Key, Page);

pub fn items(seat: &str) -> Vec<Item> {
    of_role(role_of(seat))
}


fn of_role(role: crate::roles::Role) -> Vec<Item> {
    crate::nav::rail(role).iter().flat_map(|g| g.items.iter()).filter_map(|i| crate::window::desk_window::page_at(i.place).map(|p| (i.glyph, i.name, p))).collect()
}

fn role_of(seat: &str) -> crate::roles::Role {
    let [judge, guild, _verifier] = galeed::literals::SEATS;
    if seat == judge {
        crate::roles::Role::Judge
    } else if seat == guild {
        crate::roles::Role::Guild
    } else {
        crate::roles::Role::Verifier
    }
}

pub(crate) fn identity_name(s: &Shell, address: Option<&str>) -> String {
    let Some(a) = address else { return t(Key::RailIdentityNone).to_string() };
    let label = s.seat_keys().into_iter().find(|k| k.address.eq_ignore_ascii_case(a)).map(|k| k.label).unwrap_or_default();
    if label.trim().is_empty() { short(a) } else { label }
}

pub use crate::deskcore::rail::short;


pub fn status_lines(ui: &mut egui::Ui, seen: &crate::roster::Seen) {
    use galeed_ui::palette::{c, C};
    let line = |ui: &mut egui::Ui, s: String, colour| {
        galeed_ui::paint::text(ui, &s, galeed_ui::tokens::Type::Small, c(colour));
    };
    if let Some(fin) = Some(&seen.final_addr).filter(|f| !f.eq_ignore_ascii_case(&seen.listed)) {
        line(ui, crate::lang::fill1(Key::SeenMoved, fin), C::WarnInk);
        if !seen.trail.is_empty() {
            line(ui, crate::lang::fill1(Key::SeenTrail, &seen.trail.join(" → ")), C::Ink3);
        }
    }
    if let Some(p) = &seen.pending {
        line(ui, crate::lang::fill1(Key::SeenPending, p), C::WarnInk);
    }
    if seen.attempts > 0 {
        line(ui, crate::lang::fill1(Key::SeenAttempts, &seen.attempts.to_string()), C::Ink3);
    }
    if seen.keys.len() > 1 {
        line(ui, crate::lang::fill1(Key::SeenRecord, &seen.keys.join(" → ")), C::Ink3);
    }
    match seen.code {
        galeed_cli::v4::CodeState::Code => line(ui, t(Key::SeenHasCode).to_string(), C::WarnInk),
        galeed_cli::v4::CodeState::Unread => line(ui, t(Key::SeenCodeUnread).to_string(), C::Ink3),
        galeed_cli::v4::CodeState::NoCode | galeed_cli::v4::CodeState::NotRead => {}
    }
}


pub fn status_words(seen: &crate::roster::Seen) -> String {
    let mut out: Vec<&str> = Vec::new();
    if !seen.final_addr.eq_ignore_ascii_case(&seen.listed) {
        out.push(t(Key::SeenMovedShort));
    }
    if seen.pending.is_some() {
        out.push(t(Key::SeenPendingShort));
    }
    match seen.code {
        galeed_cli::v4::CodeState::Code => out.push(t(Key::ReviewCodeHas)),
        galeed_cli::v4::CodeState::Unread => out.push(t(Key::SeenCodeUnread)),
        galeed_cli::v4::CodeState::NoCode | galeed_cli::v4::CodeState::NotRead => {}
    }
    out.join(" · ")
}

pub fn name_card(ui: &mut egui::Ui, s: &mut Shell, judge: &str) {
    let got = s.name_card(judge).cloned();
    let busy = s.worker.busy();
    let when = card_moment(s, &got);
    let read = super::common::section(ui, t(Key::NameCardTitle), "", |ui| {
        galeed_ui::card::form(ui, |ui, fm| {
            card_rows(ui, fm, &got, &when, judge, &CardWords::JUDGE);
            fm.keys(ui, |ui| super::keys::key(ui, t(Key::NameCardRead), galeed_ui::button::Role::Secondary, !busy).clicked())
        })
    });
    if read {
        s.read_name_card(judge);
    }
}

pub struct CardWords {
    pub none: Key,
    pub unread: Key,
    pub mismatch: Key,
    pub mismatch_token: &'static str,
}

impl CardWords {
    pub const JUDGE: CardWords = CardWords { none: Key::NameCardNone, unread: Key::NameCardUnread, mismatch: Key::NameCardUnread, mismatch_token: galeed_roster::JUDGE_MISMATCH };
    pub const GUILD: CardWords = CardWords { none: Key::GuildCardNone, unread: Key::GuildCardUnread, mismatch: Key::GuildCardMismatch, mismatch_token: galeed_roster::CARD_MISMATCH };
}

pub fn card_moment(s: &Shell, got: &Option<Result<crate::namecard::Reading, String>>) -> String {
    match got {
        Some(Ok(crate::namecard::Reading::Card { block, .. })) => super::chain_at(s.zone(), super::block_at(s, s.wire.chain_id, Some(*block))),
        _ => String::new(),
    }
}

pub fn card_rows(ui: &mut egui::Ui, fm: &mut galeed_ui::card::Form, got: &Option<Result<crate::namecard::Reading, String>>, when: &str, asked: &str, words: &CardWords) {
    match got {
        None => {
            fm.note(ui, t(Key::SetNotRead));
        }
        Some(Ok(crate::namecard::Reading::Card { at, name, home, note_md, word, .. })) => {
            let cell = |v: &Option<String>| v.clone().unwrap_or_else(|| "—".to_string());
            let _ = fm.info(ui, t(Key::ReadNetName), galeed_ui::card::Show::Text(&cell(name)));
            let _ = fm.info(ui, t(Key::StudioCardHome), galeed_ui::card::Show::Mono(&cell(home)));
            fm.panel(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.label(egui::RichText::new(t(Key::StudioCardNote)).font(galeed_ui::own::type_::body_medium()).color(galeed_ui::palette::c(galeed_ui::palette::C::Ink)));
                ui.add_space(galeed_ui::tokens::S2 - ui.spacing().item_spacing.y);
                for line in note_md.as_deref().unwrap_or("—").lines() {
                    ui.add(egui::Label::new(egui::RichText::new(line).font(galeed_ui::tokens::Type::Note.font()).color(galeed_ui::palette::c(galeed_ui::palette::C::Ink2))).wrap());
                }
            });
            let _ = fm.info(ui, t(Key::NameCardAt), galeed_ui::card::Show::Mono(when));
            let mut raw: Vec<(&str, galeed_ui::kv::Val)> = vec![(t(Key::NameCardWord), galeed_ui::kv::Val::mono(word.clone()))];
            if !at.eq_ignore_ascii_case(asked) {
                raw.push((t(Key::Address), galeed_ui::kv::Val::mono(at.clone())));
            }
            crate::window::common::details_row(ui, fm, "namecard.raw", &raw);
        }
        Some(Ok(crate::namecard::Reading::None)) => {
            let _ = fm.row_with(ui, Some(galeed_ui::mark::Mark::Warn), t(words.none), "", galeed_ui::card::Value::None, |_| {});
        }
        Some(Ok(crate::namecard::Reading::Unread(token))) if token == words.mismatch_token && words.mismatch != words.unread => {
            let _ = fm.row_with(ui, Some(galeed_ui::mark::Mark::Warn), t(words.mismatch), "", galeed_ui::card::Value::None, |_| {});
        }
        Some(Ok(crate::namecard::Reading::Unread(token))) => {
            let _ = fm.row_with(ui, Some(galeed_ui::mark::Mark::Warn), &crate::lang::fill1(words.unread, token), "", galeed_ui::card::Value::None, |_| {});
        }
        Some(Err(why)) => {
            let _ = fm.row_with(ui, Some(galeed_ui::mark::Mark::Warn), &super::said(why), "", galeed_ui::card::Value::None, |_| {});
        }
    }
}

#[cfg(test)]
#[path = "../../tests/window_desk/desk_rail.rs"]
mod tests;

#[cfg(test)]
mod status_tests {
    use crate::lang::{t, Key};
    use crate::roster::Seen;
    use galeed_cli::v4::CodeState;

    #[test]
    fn the_status_column_says_moved_pending_and_code() {
        let a = "0x1111111111111111111111111111111111111111";
        let b = "0x2222222222222222222222222222222222222222";
        let seen = |final_addr: &str, pending: Option<&str>, code| Seen { listed: a.into(), final_addr: final_addr.to_string(), trail: Vec::new(), pending: pending.map(str::to_string), attempts: 0, keys: Vec::new(), code };
        assert_eq!(super::status_words(&seen(a, None, CodeState::NoCode)), "");
        let moved = super::status_words(&seen(b, None, CodeState::Code));
        assert!(moved.contains(t(Key::SeenMovedShort)) && moved.contains(t(Key::ReviewCodeHas)), "{moved}");
        assert!(super::status_words(&seen(a, Some(b), CodeState::NoCode)).contains(t(Key::SeenPendingShort)), "pending is said in the column");
        assert_eq!(super::status_words(&seen(a, None, CodeState::Unread)), t(Key::SeenCodeUnread));
    }
}
