#[allow(unused_imports)]
use crate::zikaron::Says as _;
use crate::actions;
use crate::lang::{t, Key};
use crate::state::{Modal, Shell, SEATS};
use galeed_ui::palette::{c, C};
use crate::ledger::Lamp;

use super::field;

pub use crate::deskcore::settings::SECTIONS;

const MACHINE_SEATS: [&str; 2] = [SEATS[0], SEATS[2]];

pub use crate::deskcore::settings::SECTION_KEYS;
pub use crate::deskcore::settings::SECTION_DATA;

pub use crate::deskcore::settings::seat_has;

pub fn page(ui: &mut egui::Ui, s: &mut Shell, at: crate::nav::Section) {
    use crate::nav::Section as S;
    match at {
        S::Token => go(s, S::Tokens),
        S::OldData => match s.settings_aside.clone() {
            Some(id) => aside_view(ui, s, &id),
            None => go(s, S::Data),
        },
        other => section(ui, s, other.as_str()),
    }
}

pub fn rows(ui: &mut egui::Ui, s: &mut Shell, at: crate::nav::Section) {
    use crate::nav::Section as S;
    if s.key().is_none() {
        return;
    }
    match at {
        S::Keys => keys_rows(ui, s),
        S::Data => data_rows(ui, s),
        S::Network => split_rows(ui, s),
        _ => {}
    }
}

pub fn standard_words(x: Option<&crate::publish::payout::Standard>) -> &'static str {
    use crate::publish::payout::Standard;
    t(match x {
        None => Key::PeekReading,
        Some(Standard::Here) => Key::NetSplitHere,
        Some(Standard::Absent) => Key::NetSplitAbsent,
        Some(Standard::Other(_)) => Key::NetSplitOther,
        Some(Standard::Unread(_)) => Key::NetSplitUnread,
    })
}

fn split_rows(ui: &mut egui::Ui, s: &mut Shell) {
    let account = s.account().unwrap_or_default();
    let all = crate::window::desk::referral::standards(ui.ctx(), s, "network");
    crate::window::desk::common::section(ui, t(Key::RefSplitWord), "", |ui| {
        galeed_ui::card::form(ui, |ui, fm| {
            for (chain, x) in &all {
                let _ = fm.info(ui, &crate::own::chain_word(&s.data, &account, *chain), galeed_ui::card::Show::Text(standard_words(x.as_ref())));
            }
        });
    });
}

pub fn go(s: &mut Shell, at: crate::nav::Section) {
    s.refusal = None;
    s.go_wanted = Some(crate::state::Go::Settings(at));
}

pub fn named(name: &str) -> Option<crate::nav::Section> {
    crate::nav::Section::ALL.into_iter().find(|x| x.as_str() == name)
}

const KEYED: [&str; 4] = ["company", SECTION_DATA, "network", "zikaron"];

fn section(ui: &mut egui::Ui, s: &mut Shell, name: &str) {
    if KEYED.contains(&name) && s.key().is_none() {
        galeed_ui::card::card(ui, |ui| {
            galeed_ui::paint::text(ui, &t(Key::SettingsKeysNone), galeed_ui::tokens::Type::Body, c(C::Ink2));
        });
        return;
    }
    match name {
        "tokens" => tokens_card(ui, s),
        "zikaron" => crate::window::desk::desk::zikaron_row(ui, s),
        "company" => super::company::settings_card(ui, s),
        _ => {}
    }
}

fn guild_card(ui: &mut egui::Ui, s: &mut Shell) {
    let Some(guild) = s.account() else { return };
    let o = match crate::guildaudit::options(&s.data, &guild) {
        Ok(o) => o,
        Err(why) => return super::fault(ui, super::Unread::said(&crate::actions::Refusal::named(why.to_string()))),
    };
    let mut set: Option<crate::guildaudit::Options> = None;
    galeed_ui::card::form(ui, |ui, f| {
        let sub = t(if o.auto { Key::GuildAuditOn } else { Key::GuildAuditOff });
        if f.switch(ui, t(Key::GuildAuditAuto), sub, o.auto, true) {
            set = Some(crate::guildaudit::Options { auto: !o.auto, ..o.clone() });
        }
    });
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    galeed_ui::card::card(ui, |ui| {
        let kits = o.kits.clone().unwrap_or_default();
        let unread = (!kits.is_empty() && crate::doorcheck::kits_unread(&kits)).then(|| super::said(super::R_UNREADABLE));
        crate::window::desk::common::field_said(ui, t(Key::DoorKits), None, unread.as_deref().map(|w| (w, true)), |ui| {
            let (hit, who) = super::path_row(ui, "", &kits, t(Key::PickFolder), t(Key::PickNone));
            if hit == Some(super::PathHit::Clear) {
                set = Some(crate::guildaudit::Options { kits: None, ..o.clone() });
            }
            if let Some(got) = crate::window::desk::common::pick_at(ui.ctx(), who, (hit == Some(super::PathHit::Pick)).then_some(crate::platform::Pick::Folder)) {
                set = Some(crate::guildaudit::Options { kits: Some(got), ..o.clone() });
            }
        });
    });
    if let Some(options) = set {
        if let Err(why) = crate::desk_action::set_audit_options(s, guild, options) {
            s.fail(crate::actions::Refusal::named(why));
        }
    }
}

const READ_TOKEN_ADD: crate::desk_task::Read = crate::desk_task::Read::TokenAdd;
const READ_TOKEN_FILL: crate::desk_task::Read = crate::desk_task::Read::TokenFill;

pub fn decimals_words(r: &galeed_store::global::TokenRow) -> String {
    let source = Key::of_token_decimals(&r.decimals_source).map_or_else(|| r.decimals_source.clone(), |k| t(k).to_string());
    let source = if r.single_source { format!("{source} · {}", t(Key::ChainAtSingle)) } else { source.to_string() };
    match r.decimals {
        Some(d) => format!("{d} · {source}"),
        None => source,
    }
}

const READ_TOKEN_LIST: crate::desk_task::Read = crate::desk_task::Read::TokenList;

pub use crate::deskcore::settings::TokenSeen;

fn chain_wire(s: &Shell, chain: u64) -> crate::publish::Wire {
    let acct = s.account().unwrap_or_default();
    match s.seat_chain() {
        Some(c) if c == chain => crate::endpoints::seat_line(&s.data, &acct),
        _ => crate::endpoints::chain_line(&s.data, &acct, chain).unwrap_or_else(|| crate::endpoints::unset(chain)),
    }
}

fn token_line(s: &Shell) -> crate::publish::Wire {
    chain_wire(s, s.tokens_page_chain())
}

pub fn token_set(s: &Shell) -> Vec<u64> {
    let acct = s.account().unwrap_or_default();
    let set = crate::kept::held(crate::endpoints::CHAINS_HELD[1], &acct, || crate::endpoints::home_chains(&s.data, &acct).unwrap_or_default());
    if set.len() > 1 { set } else { vec![s.tokens_page_chain()] }
}

use crate::window::desk::cases::chain_named;

fn fill_pending(ui: &egui::Ui, s: &mut Shell, set: &[u64]) {
    let now = super::now();
    let pending: Vec<u64> = set.iter().copied().filter(|c| s.tokens_on(*c).iter().any(|r| r.decimals_source == galeed_store::global::DECIMALS_PENDING)).collect();
    if pending.is_empty() || now.saturating_sub(s.tokens_filled_at) < 60 {
        return;
    }
    s.tokens_filled_at = now;
    let (data, lines) = (s.data.clone(), pending.iter().map(|c| chain_wire(s, *c)).collect::<Vec<_>>());
    crate::desk_action::read(s, Some(ui.ctx()), false, READ_TOKEN_FILL, move || {
        let n = crate::tokens::fill_each(&data, &lines).map(|(n, _)| n);
        Box::new(move |s: &mut Shell| match n {
            Ok(0) => {}
            Ok(_) => s.refresh(),
            Err(why) => s.fail(crate::actions::Refusal::named(why)),
        })
    });
}

fn tokens_card(ui: &mut egui::Ui, s: &mut Shell) {
    let set = token_set(s);
    fill_pending(ui, s, &set);
    if let Some(why) = s.tokens_unread.clone() {
        super::fault(ui, super::Unread::said(&crate::actions::Refusal::named(why.to_string())));
    }
    let mut open: Option<(u64, String)> = None;
    let mut adding: Option<u64> = None;
    for (k, chain) in set.iter().enumerate() {
        if k > 0 {
            ui.add_space(galeed_ui::tokens::CARD_GAP);
        }
        let rows = s.tokens_on(*chain);
        crate::window::desk::common::section(ui, &chain_named(s, *chain), "", |ui| {
            galeed_ui::card::form(ui, |ui, fm| {
                if rows.is_empty() {
                    let _ = fm.info(ui, t(Key::SettingsHomeTokens), galeed_ui::card::Show::Empty(t(Key::SettingsTokensNone)));
                }
                for r in rows.iter() {
                    fm.key(("settings.token", *chain, r.address.clone()));
                    let kind = t(if crate::tokens::builtin(r) { Key::SettingsTokensBuiltin } else { Key::U3Custom });
                    if fm.row(ui, &r.label, "", galeed_ui::card::Value::NavWith(kind)).clicked() {
                        open = Some((*chain, r.address.clone()));
                    }
                }
                fm.key(("settings.token.add", *chain));
                if fm.go(ui, t(Key::SettingsTokensAdd), "", true, "").clicked() {
                    adding = Some(*chain);
                }
            });
        });
    }
    if let Some(chain) = adding {
        s.tokens_chain = Some(chain);
        s.refusal = None;
        s.token_sheet = true;
    }
    if let Some((chain, address)) = open {
        s.tokens_chain = Some(chain);
        s.settings_token = Some(address);
        s.token_seen = None;
        s.token_decimals_open = false;
        s.token_remove = false;
        s.refusal = None;
    }
    let mut add = false;
    if s.token_sheet {
        let id = "settings.tokens.add";
        let mut hit = None;
        crate::window::desk::sheet(ui.ctx(), id, crate::window::desk::dims::SHEET_WIDTHS[0], |ui| {
            crate::window::desk::sheet_title(ui, t(Key::SettingsTokensAdd));
            crate::window::desk::common::field(ui, t(Key::StudioItemContract), None, |ui| field(ui, &mut s.token_address, "0x…"));
            crate::window::desk::common::field(ui, t(Key::ReadNetName), None, |ui| field(ui, &mut s.token_label, ""));
            if typed_decimals(s) {
                crate::window::desk::common::field(ui, t(Key::SettingsTokensDecimals), None, |ui| field(ui, &mut s.token_decimals, "18"));
                galeed_ui::paint::text(ui, t(Key::SettingsTokensDecimalsTypedHint), galeed_ui::tokens::Type::Small, c(C::Ink2));
            }
            hit = crate::window::desk::sheets::sheet_keys(ui, &[(galeed_ui::button::Role::Secondary, t(Key::CfBack), true), (galeed_ui::button::Role::Primary, t(Key::ReadNetAdd), !s.token_address.trim().is_empty() && !s.worker.busy())]);
        });
        if crate::window::desk::sheets::sheet_esc(ui.ctx(), id) {
            hit = Some(0);
        }
        match hit {
            Some(0) => s.token_sheet = false,
            Some(_) => add = true,
            None => {}
        }
    }
    if add {
        if typed_decimals(s) {
            let (address, label, decimals) = (s.token_address.clone(), s.token_label.clone(), s.token_decimals.clone());
            match crate::desk_action::add_token(s, address, label, decimals) {
                Ok(()) => token_added(s),
                Err(e) => s.fail(actions::Refusal::named(e)),
            }
            return;
        }
        let (data, w, address, label) = (s.data.clone(), token_line(s), s.token_address.clone(), s.token_label.clone());
        let asked = address.trim().to_ascii_lowercase();
        crate::desk_action::read(s, Some(ui.ctx()), true, READ_TOKEN_ADD, move || {
            let got = crate::tokens::add(&data, w.chain_id, &address, &label, &|a| crate::tokens::read_chain(&w, a));
            Box::new(move |s: &mut Shell| match got {
                Ok(crate::tokens::Added::NeedsDecimals) => {
                    s.token_needs_decimals = Some(asked);
                    let w = crate::lang::fill1(Key::SettingsTokensDecimalsTypedAsk, &reading_words(&crate::tokens::Reading::NoDecimals));
                    s.toast.say(w);
                }
                Ok(crate::tokens::Added::Pending) => {
                    token_added(s);
                    let w = t(Key::SettingsTokensDecimalsPendingSaid).to_string();
                    s.toast.say(w);
                }
                Ok(crate::tokens::Added::Read) => token_added(s),
                Err(e) => s.fail(actions::Refusal::named(e)),
            })
        });
    }
    token_sheet(ui, s);
}

fn token_added(s: &mut Shell) {
    s.refusal = None;
    s.token_sheet = false;
    s.token_address.clear();
    s.token_label.clear();
    s.token_decimals.clear();
    s.token_needs_decimals = None;
    s.refresh();
}

fn typed_decimals(s: &Shell) -> bool {
    s.token_needs_decimals.as_ref().is_some_and(|a| *a == s.token_address.trim().to_ascii_lowercase())
}

pub fn used_words(s: &Shell, keys: &[String]) -> String {
    if keys.is_empty() {
        return t(Key::StudioRoleNone).to_string();
    }
    let named = |q: &&crate::amanah::Quote| keys.contains(&q.key);
    let mut quotes: Vec<crate::amanah::Quote> = s.draft.iter().map(|d| &d.quotes).chain(s.roster.draft.iter().map(|d| &d.terms_draft.quotes)).flatten().filter(named).cloned().collect();
    if let Some(v) = s.all_versions().into_iter().max_by_key(|v| v.seq) {
        let sent = crate::quoteset::typed(v.body.get(crate::amanah::member::QUOTES).unwrap_or(&galeed::json::Value::Null), &|k| s.quote_type_of(k)).0;
        let more: Vec<_> = sent.iter().filter(named).filter(|q| !quotes.iter().any(|x| x.key == q.key)).cloned().collect();
        quotes.extend(more);
    }
    let unread: Vec<String> = keys.iter().filter(|k| !quotes.iter().any(|q| q.key == **k)).cloned().collect();
    super::covpages::quotes_say(crate::quoteset::count(&quotes, &unread, &|c, a| s.coin_named(c, a)))
}

pub fn reading_words(read: &crate::tokens::Reading) -> String {
    match read {
        crate::tokens::Reading::Decimals(d, single) => {
            let d = crate::lang::fill1(Key::NeedTokenOk, &d.to_string());
            if *single { format!("{d} \u{b7} {}", t(Key::ChainAtSingle)) } else { d }
        }
        crate::tokens::Reading::NoCode => t(Key::CheckNoContract).to_string(),
        crate::tokens::Reading::NoDecimals => t(Key::SettingsTokensNoDecimals).to_string(),
        crate::tokens::Reading::OneNode => super::said(crate::publish::SINGLE_SOURCE),
        crate::tokens::Reading::Unreachable => super::said(galeed_cli::names::R_TOKEN_DECIMALS_UNREAD),
    }
}

fn token_closed(s: &mut Shell) {
    s.settings_token = None;
    s.token_seen = None;
    s.token_decimals_open = false;
    s.token_remove = false;
    s.decimals_edit.land();
}

fn token_sheet(ui: &mut egui::Ui, s: &mut Shell) {
    let Some(addr) = s.settings_token.clone() else { return };
    let chain = s.tokens_page_chain();
    let Some(row) = s.tokens_on(chain).iter().find(|r| r.address.eq_ignore_ascii_case(&addr)).cloned() else {
        token_closed(s);
        return;
    };
    let seen = s.token_seen.clone().filter(|x| x.chain == chain && x.address.eq_ignore_ascii_case(&addr));
    if seen.is_none() && !s.reading_now(READ_TOKEN_LIST) {
        let (data, acct, w, at) = (s.data.clone(), s.account().unwrap_or_default(), token_line(s), row.address.clone());
        crate::desk_action::read(s, Some(ui.ctx()), false, READ_TOKEN_LIST, move || {
            let quotes = crate::tokens::quoted_by(&data, &acct, chain, &at);
            let read = crate::tokens::read_chain(&w, &at);
            Box::new(move |s: &mut Shell| s.token_seen = Some(TokenSeen { chain, address: at, quotes, read }))
        });
    }
    if s.token_remove {
        token_remove(ui, s, &row);
        return;
    }
    let kind = t(if crate::tokens::builtin(&row) { Key::SettingsTokensBuiltin } else { Key::U3Custom });
    let typed = [galeed_store::global::DECIMALS_MANUAL, galeed_store::global::DECIMALS_PENDING].contains(&row.decimals_source.as_str());
    let decimals = decimals_words(&row);
    let stored = row.decimals.map(|d| d.to_string()).unwrap_or_default();
    let chain_id = chain.to_string();
    let editing = typed && s.token_decimals_open;
    let mut keys: Vec<(galeed_ui::button::Role, &str, bool)> = vec![(galeed_ui::button::Role::Secondary, t(Key::TokenRemoveAsk), true)];
    if typed {
        keys.push((galeed_ui::button::Role::Secondary, t(Key::TokenDecimalsEdit), !editing));
    }
    keys.push((galeed_ui::button::Role::Secondary, t(Key::ToastClose), true));
    let id = "settings.token.detail";
    let (mut got, mut hit) = (None, None);
    crate::window::desk::sheet(ui.ctx(), id, crate::window::desk::dims::SHEET_WIDTHS[0], |ui| {
        crate::window::desk::sheet_title(ui, &row.label);
        galeed_ui::card::form(ui, |ui, fm| {
            let _ = fm.info(ui, t(Key::ReadNetName), galeed_ui::card::Show::Text(&row.label));
            let _ = fm.info(ui, t(Key::U3RawType), galeed_ui::card::Show::Text(kind));
            let used = seen.as_ref().map(|x| used_words(s, &x.quotes));
            let _ = fm.info(ui, t(Key::SettingsTokensUsed), used.as_deref().map_or(galeed_ui::card::Show::Mark(galeed_ui::mark::Mark::Busy, ""), galeed_ui::card::Show::Text));
            if editing {
                got = crate::window::desk::common::setting(ui, fm, t(Key::SettingsTokensDecimals), &mut s.decimals_edit, &stored, decimals_typed);
            } else {
                let _ = fm.info(ui, t(Key::SettingsTokensDecimals), galeed_ui::card::Show::Text(&decimals));
            }
            let read = seen.as_ref().map(|x| reading_words(&x.read));
            let _ = fm.info(ui, t(Key::TokenOnChain), read.as_deref().map_or(galeed_ui::card::Show::Mark(galeed_ui::mark::Mark::Busy, ""), galeed_ui::card::Show::Text));
            crate::window::common::details_row(ui, fm, "settings.token.details", &[(t(Key::StudioItemContract), galeed_ui::kv::Val::mono(&row.address)), (t(Key::BasisChain), galeed_ui::kv::Val::mono(&chain_id))]);
        });
        hit = crate::window::desk::sheets::sheet_keys(ui, &keys);
    });
    if crate::window::desk::sheets::sheet_esc(ui.ctx(), id) {
        hit = Some(keys.len() - 1);
    }
    if let Some(decimals) = got {
        match crate::desk_action::set_token_decimals(s, row.address.clone(), decimals) {
            Ok(()) => {
                s.decimals_edit.land();
                s.token_decimals_open = false;
                s.refusal = None;
                s.refresh();
            }
            Err(e) => s.fail(actions::Refusal::named(e)),
        }
    }
    match hit.and_then(|i| keys.get(i)).map(|k| k.1) {
        Some(w) if w == t(Key::TokenRemoveAsk) => {
            s.refusal = None;
            s.token_remove = true;
        }
        Some(w) if w == t(Key::TokenDecimalsEdit) => s.token_decimals_open = true,
        Some(_) => token_closed(s),
        None => {}
    }
}

fn token_remove(ui: &mut egui::Ui, s: &mut Shell, row: &galeed_store::global::TokenRow) {
    let rows = vec![(t(Key::SettingsHomeTokens).to_string(), row.label.clone()), (t(Key::IdDeleteEffect).to_string(), t(Key::SettingsTokensRemoveEffectSays).to_string())];
    let raw = vec![(t(Key::StudioItemContract).to_string(), row.address.clone())];
    let title = crate::lang::with_detail(t(Key::SettingsTokensRemoveTitle), &row.label);
    let c = crate::window::desk::sheets::Confirm {
        id: "settings.tokens.remove",
        title: &title,
        rows: &rows,
        raw: &raw,
        details: t(Key::ToastDetail),
        cancel: t(Key::CfBack),
        go: t(Key::KitRemove),
        enabled: true,
        ..Default::default()
    };
    match crate::window::desk::sheets::confirm(ui.ctx(), &c) {
        Some(true) => {
            s.token_remove = false;
            match crate::desk_action::remove_token(s, row.address.clone()) {
                Ok(()) => {
                    s.refusal = None;
                    token_closed(s);
                    s.refresh();
                }
                Err(e) => s.fail(actions::Refusal::named(e)),
            }
        }
        Some(false) => s.token_remove = false,
        None => {}
    }
}

fn data_rows(ui: &mut egui::Ui, s: &mut Shell) {
    use galeed_ui::card::{self, Value};
    use galeed_ui::mark::Mark;
    if s.seat == SEATS[1] {
        ui.add_space(galeed_ui::tokens::CARD_GAP);
        guild_card(ui, s);
        return;
    }
    if !MACHINE_SEATS.contains(&s.seat) {
        return;
    }
    let mut retrieve = false;
    let mut view: Option<String> = None;
    let asides: Vec<crate::exit::Aside> = s.account().map(|a| crate::exit::asides(&s.data).into_iter().filter(|x| x.address == a).collect()).unwrap_or_default();
    let behind = s.account().is_some_and(|a| crate::exit::behind(&s.data, &a));
    let due = behind || s.unfetched;
    if due || s.retrieved.is_some() {
        ui.add_space(galeed_ui::tokens::CARD_GAP);
        crate::window::desk::common::section(ui, t(Key::DoFetchLedger), "", |ui| {
            card::form(ui, |ui, f| {
                if due {
                    let say = s.lacking.map_or_else(|| t(if behind { Key::GreyBehindChain } else { Key::RetrieveDueUnfetched }).to_string(), |n| crate::lang::fill1(Key::FetchNewerTitle, &n.to_string()));
                    f.row_with(ui, Some(Mark::Warn), &say, "", Value::None, |_| ());
                    f.free(ui, |ui| {
                        crate::window::desk::common::field(ui, t(Key::CommonDirPath), None, |ui| super::pick_any(ui, &mut s.pen_path));
                        if s.pen_path.trim().ends_with(&format!(".{}", crate::backup::EXT)) {
                            crate::window::desk::common::field(ui, t(Key::BackupPassword), None, |ui| {
                                super::secret_field(ui, &mut s.retrieve_pw, "");
                            });
                        }
                    });
                    let has_path = !s.pen_path.trim().is_empty();
                    f.keys(ui, |ui| {
                        retrieve = crate::window::desk::keys::key(ui, t(Key::DoFetchLedger), galeed_ui::button::Role::Secondary, has_path).clicked();
                    });
                }
                if let Some((taken, anchored, aside)) = s.retrieved.clone() {
                    let line = format!("{},{}", crate::lang::fill1(Key::RetrieveTakenN, &(taken).to_string()), crate::lang::fill1(Key::RetrieveAnchoredN, &(anchored).to_string()));
                    let go = aside.is_some();
                    if f.row_with(ui, Some(Mark::Ok), &line, if go { t(Key::KeptAsOld) } else { "" }, if go { Value::NavWith(t(Key::RetrieveView)) } else { Value::None }, |_| ()).clicked() {
                        view = aside;
                    }
                }
            });
        });
    }
    if !asides.is_empty() {
        ui.add_space(galeed_ui::tokens::CARD_GAP);
        let cols = [galeed_ui::own::table::Col::new(t(Key::SettingsMachineAsideAt)), galeed_ui::own::table::Col::new(t(Key::ExitNoteSend)), galeed_ui::own::table::Col::new(t(Key::V2StateLanded))];
        let generation = crate::window::desk::common::gen_of(s, asides.len());
        if let Some(i) = crate::window::desk::common::section(ui, t(Key::OldDataTitle), "", |ui| crate::window::desk::common::rows(ui, "settings.asides", &cols, true, true, "", generation, asides.len(), |k| { let a = &asides[k]; vec![galeed_ui::own::table::Cell::Mono(s.time_text(a.at)), galeed_ui::own::table::Cell::Text(crate::lang::fill1(Key::U3EntriesCount, &(a.entries).to_string())), galeed_ui::own::table::Cell::Note(a.unanchored.map_or_else(|| t(Key::SetNotRead).to_string(), |n| crate::lang::fill1(Key::HomeJudgeRecentUnanchored, &n.to_string()))), galeed_ui::own::table::Cell::Empty] }).row) {
            view = asides.get(i).map(|a| a.id.clone());
        }
    }
    if let Some(id) = view {
        s.settings_aside = Some(id);
        go(s, crate::nav::Section::OldData);
        return;
    }
    if retrieve {
        let from = s.pen_path.clone();
        crate::desk_action::apply(s, Some(ui.ctx()), crate::desk_action::Action::Retrieve { from, replace: false });
    }
}

fn aside_view(ui: &mut egui::Ui, s: &mut Shell, id: &str) {
    let Some(a) = crate::exit::asides(&s.data).into_iter().find(|a| a.id == id) else {
        go(s, crate::nav::Section::Data);
        return;
    };
    s.reading_old = true;
    let rows = crate::exit::aside_rows(&s.data, &a);
    let cols = [galeed_ui::own::table::Col::new(t(Key::ColSeq)), galeed_ui::own::table::Col::new(t(Key::U3RawType)), galeed_ui::own::table::Col::new(t(Key::DataContent))];
    let generation = crate::window::desk::common::gen_of(s, (id, rows.len()));
    crate::window::desk::common::rows(ui, "aside.rows", &cols, true, false, t(Key::AsideEmpty), generation, rows.len(), |i| { let r = &rows[i]; vec![galeed_ui::own::table::Cell::Seq(r.seq), galeed_ui::own::table::Cell::Tag(super::ledger::kind_line(&r.entry_type)), galeed_ui::own::table::Cell::Text(if r.title.is_empty() { "—".to_string() } else { r.title.clone() })] });
}

pub const ARCHIVE_KEYS: [Key; 5] = [Key::SettingsArchiveExport, Key::SettingsArchiveRestore, Key::SettingsArchiveAdopt, Key::SettingsHandOver, Key::SettingsTakeOver];

pub fn backup_rows(ui: &mut egui::Ui, f: &mut galeed_ui::card::Form, s: &mut Shell) {
    if !MACHINE_SEATS.contains(&s.seat) || s.key().is_none() {
        return;
    }
    for (i, key) in ARCHIVE_KEYS.into_iter().enumerate() {
        let sub = if i == 0 { t(Key::SettingsArchiveOnlyRecords) } else { "" };
        if f.go_sub(ui, &t(key), sub).clicked() {
            s.refusal = None;
            s.archive_sheet = Some(i);
            s.archive_path.clear();
            s.archive_found = None;
        }
    }
}

pub fn backup_after(ui: &mut egui::Ui, s: &mut Shell) {
    if !MACHINE_SEATS.contains(&s.seat) || s.key().is_none() {
        return;
    }
    if let Some(r) = s.restored.clone() {
        ui.add_space(galeed_ui::tokens::CARD_GAP);
        crate::window::desk::common::section(ui, &t(Key::SettingsArchiveRestore), "", |ui| galeed_ui::card::card(ui, |ui| restore_lines(ui, &r)));
    }
    archive_sheet(ui.ctx(), s);
    handover_confirm(ui.ctx(), s);
}

fn handover_confirm(ctx: &egui::Context, s: &mut Shell) {
    if !s.handover_asked {
        return;
    }
    let rows = vec![(super::member(Key::of_said(WHERE_ROWS[0])).to_string(), s.archive_path.trim().to_string())];
    let body = vec![t(Key::HandOverSays).to_string()];
    let go = t(Key::SettingsHandOver);
    let cf = crate::window::desk::sheets::Confirm { id: "handover.confirm", title: go, body: &body, rows: &rows, raw: &[], details: t(Key::ToastDetail), cancel: t(Key::CfBack), go, enabled: !s.worker.busy(), ..Default::default() };
    match crate::window::desk::sheets::confirm(ctx, &cf) {
        Some(true) => {
            s.handover_asked = false;
            archive_go(ctx, s, 3);
        }
        Some(false) => s.handover_asked = false,
        None => {}
    }
}

fn archive_sheet(ctx: &egui::Context, s: &mut Shell) {
    let Some(which) = s.archive_sheet else { return };
    let id = "settings.archive";
    let mut hit: Option<usize> = None;
    let mut pick_bundle: Option<String> = None;
    crate::window::desk::sheet(ctx, id, crate::window::desk::dims::SHEET_WIDTHS[0], |ui| {
        crate::window::desk::sheet_title(ui, &t(ARCHIVE_KEYS[which]));
        if which == 0 {
            galeed_ui::paint::text(ui, &t(Key::SettingsArchiveOnlyRecords), galeed_ui::tokens::Type::Note, c(C::Ink2));
        }
        if which == 4 {
            crate::window::desk::common::field(ui, super::member(Key::of_said(WHERE_ROWS[0])), None, |ui| super::pick_any(ui, &mut s.archive_path));
        } else {
            super::pick_field(ui, super::member(Key::of_said(WHERE_ROWS[0])), &mut s.archive_path, crate::platform::Pick::Folder);
        }
        if which == 1 && !s.archive_path.trim().is_empty() {
            let place = s.archive_path.trim().to_string();
            if s.archive_found.as_ref().is_none_or(|(at, _)| *at != place) {
                s.archive_found = Some((place.clone(), crate::archive::bundles_for(std::path::Path::new(&place), s.vault.as_ref())));
            }
            let found = s.archive_found.as_ref().map(|(_, f)| f.clone()).unwrap_or_default();
            ui.label(egui::RichText::new(t(Key::RestoreBundles)).font(galeed_ui::own::type_::body_medium()).color(c(C::Ink)));
            if found.is_empty() {
                galeed_ui::paint::text(ui, &t(Key::Nothing), galeed_ui::tokens::Type::Note, c(C::Ink3));
            }
            for (i, b) in found.iter().enumerate() {
                let cells = vec![(Key::of_seat(&b.seat).map_or_else(|| b.seat.clone(), |k| t(k).to_string()), false), (crate::window::desk::rail::short(&b.address), true), (crate::lang::fill1(Key::U3EntriesCount, &(b.entries).to_string()), true)];
                let at = b.at.display().to_string();
                let chosen = s.restore_from.as_deref() == Some(at.as_str());
                let shown = cells.iter().map(|(x, _)| x.as_str()).collect::<Vec<_>>().join(" · ");
                let rect = galeed_ui::card::choice(ui, chosen, |ui| ui.horizontal(|ui| galeed_ui::paint::text(ui, &shown, galeed_ui::tokens::Type::Body, c(C::Ink))).response.rect);
                if ui.interact(rect, ui.id().with(("restore.bundle", i)), egui::Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    pick_bundle = Some(at);
                }
                ui.add_space(galeed_ui::tokens::S2);
            }
        }
        let ready = !s.archive_path.trim().is_empty() && (which != 1 || s.restore_from.is_some()) && match which {
            0 | 4 => true,
            3 => s.pen_grey().is_none() || s.pen_grey() == Some(crate::state::GREY_HANDED),
            _ => s.pen_grey().is_none(),
        };
        let role = galeed_ui::button::Role::Primary;
        hit = crate::window::desk::sheets::sheet_keys(ui, &[(galeed_ui::button::Role::Secondary, &t(Key::CfBack), true), (role, &t(ARCHIVE_KEYS[which]), ready)]);
    });
    if crate::window::desk::sheets::sheet_esc(ctx, id) {
        hit = Some(0);
    }
    if let Some(at) = pick_bundle {
        s.restore_from = Some(at);
        s.refusal = None;
        crate::desk_trace::mark(galeed::marks::Feature::H4);
    }
    if s.restore_from.as_ref().is_some_and(|b| !std::path::Path::new(b).starts_with(s.archive_path.trim()) || s.archive_path.trim().is_empty()) {
        s.restore_from = None;
    }
    match hit {
        Some(0) => s.archive_sheet = None,
        Some(_) if which == 3 => {
            s.archive_sheet = None;
            s.handover_asked = true;
        }
        Some(_) => {
            s.archive_sheet = None;
            archive_go(ctx, s, which);
        }
        None => {}
    }
}

fn archive_go(ctx: &egui::Context, s: &mut Shell, which: usize) {
    let Some(addr) = s.account() else { return };
    let dest = std::path::PathBuf::from(if which == 1 { s.restore_from.clone().unwrap_or_else(|| s.archive_path.trim().to_string()) } else { s.archive_path.trim().to_string() });
    let (data, registry) = (s.data.clone(), s.wire.registry.clone());
    match which {
        0 => {
            let dest = dest.join(crate::archive::bundle_name(&addr, super::now()));
            let (addr, dest) = (addr.clone(), dest.clone());
            crate::desk_action::export(s, Some(ctx), crate::desk_action::ExportHow::Archive, move || {
                let home = crate::exit::home_wire(&data, &addr, &registry);
                let w = home.as_ref().map(crate::exit::of).unwrap_or_else(|| crate::exit::nowhere());
                let got = crate::archive::archive(&data, &addr, &dest, &w);
                Box::new(move |s: &mut Shell| match got {
                    Ok(_) => {
                        s.toast.say_landed(t(Key::DoneArchived), &[dest]);
                        crate::desk_trace::mark(galeed::marks::Feature::H4);
                    }
                    Err(r) => s.fail(r),
                })
            });
        }
        3 => {
            let out = crate::archive::handoff_at(std::path::Path::new(s.archive_path.trim()), &addr, crate::window::desk::now());
            match crate::archive::hand_over(&data, &addr, s.pen_writer(), &s.machine, &out) {
                Ok(_) => {
                    s.toast.say_landed(t(Key::DoneHandedOver), &[out]);
                    s.refresh();
                }
                Err(r) => s.fail(r),
            }
        }
        4 => {
            let at = std::path::PathBuf::from(s.archive_path.trim());
            let got = if crate::archive::is_handoff(&at) { crate::desk_action::take_over(s, String::new(), at) } else { crate::desk_action::receive_account(s, String::new(), at) };
            match got {
                Ok(r) => {
                    s.toast.say(crate::lang::fill1(Key::DoneTakenOver, &r.entries.to_string()));
                    s.follow_register();
                    s.refresh();
                }
                Err(r) => s.fail(r),
            }
        }
        2 => match crate::desk_action::adopt(s, addr, std::path::PathBuf::from(s.archive_path.trim())) {
            Ok(got) => {
                let not = got.refused.len() + got.foreign.len();
                s.toast.say(if not == 0 { t(Key::DoneAdopted).to_string() } else { crate::lang::fill1(Key::DoneAdoptedSome, &not.to_string()) });
                s.refresh();
            }
            Err(r) => s.fail(r),
        },
        _ => {
            let data = s.data.clone();
            if let Err(r) = crate::archive::restore_own(&addr, &dest) {
                s.fail(r);
                return;
            }
            crate::desk_action::read(s, Some(ctx), true, READ_RESTORE, move || {
                let got = crate::archive::restore(&data, &addr, &dest, |d, a| crate::audit::wire_of(d, a).and_then(|w| crate::audit::scan_input(d, a, &w).ok()));
                Box::new(move |s: &mut Shell| {
                    s.toast.say(t(if got.complete() { Key::RestoreComplete } else { Key::RestoreIncomplete }));
                    s.restored = Some(got);
                    crate::desk_trace::mark(galeed::marks::Feature::H4);
                })
            });
        }
    }
}

const READ_RESTORE: crate::desk_task::Read = crate::desk_task::Read::ArchiveRestore;
const NOT_RUN: &str = "not-run";

fn restore_lines(ui: &mut egui::Ui, r: &crate::archive::Restored) {
    use crate::archive::Step;
    let rows = [
        (Key::RestoreStepVersion, &r.version),
        (Key::RestoreStepVerified, &r.verified),
        (Key::RestoreStepAnchors, &r.anchors),
        (Key::RestoreStepAudit, &r.audit),
    ];
    for (key, step) in rows {
        ui.horizontal(|ui| {
            let lamp = match step {
                Step::Ok => Lamp::Ok,
                Step::No(_) => Lamp::Bad,
                Step::Unread(_) => Lamp::Off,
            };
            galeed_ui::mark::mark(ui, crate::window::desk::common::mark_of(lamp));
            ui.add_space(6.0);
            galeed_ui::paint::text(ui, &t(key), galeed_ui::tokens::Type::Body, c(C::Ink));
            match step {
                Step::Unread(_) => {
                    galeed_ui::paint::text(ui, &t(Key::RestoreUnread), galeed_ui::tokens::Type::Small, c(C::Ink3));
                }
                Step::No(why) if why != NOT_RUN => {
                    let why = actions::Refusal::named(why.clone());
                    super::fault(ui, super::Unread::detailed(key, super::refusal_sentence(&why), &why));
                }
                Step::No(_) => {}
                Step::Ok => {}
            }
        });
    }
    if !r.missing.is_empty() {
        super::fault(ui, super::Unread::headed(Key::RestoreMissing, &actions::Refusal::named(r.missing.join(" "))));
    }
    galeed_ui::paint::text(ui, &(t(if r.complete() { Key::RestoreComplete } else { Key::RestoreIncomplete })), galeed_ui::tokens::Type::Body, if r.complete() { c(C::Ok) } else { c(C::Ink2) });
}

fn keys_rows(ui: &mut egui::Ui, s: &mut Shell) {
    if s.seat != SEATS[0] {
        return;
    }
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    crate::window::desk::seats::status_card(ui, s);
    let mut payout = None;
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    galeed_ui::card::form(ui, |ui, fm| payout = payout_row(ui, fm, s));
    if let Some(p) = payout {
        crate::window::desk::wallet::save_payout(s, p);
        s.refresh();
    }
}

fn payout_row(ui: &mut egui::Ui, fm: &mut galeed_ui::card::Form, s: &mut Shell) -> Option<String> {
    let stored = s.stored_payout();
    crate::window::desk::common::setting(ui, fm, t(Key::WalletPayoutWallet), &mut s.payout_edit, &stored, crate::window::desk::wallet::payout_ok)
}

fn decimals_typed(typed: &str) -> Result<(), &'static str> {
    match typed.parse::<u8>() {
        _ if typed.is_empty() => Err(""),
        Ok(d) if d <= galeed_store::global::DECIMALS_MAX => Ok(()),
        _ => Err(t(Key::RefusalTokenDecimalsBad)),
    }
}

pub(crate) fn rotate_key(s: &mut Shell) {
    s.refusal = None;
    s.rotate_to.clear();
    s.rotate_request = None;
    s.rotate_statement.clear();
    s.rotate_reason = 0;
    s.rotate_face = 0;
    s.rotate_steps = None;
    s.modal = Some(Modal::RotateKey);
    crate::desk_trace::mark(galeed::marks::Feature::H2);
}


pub const START_BLOCK_BAD: &str = "start-block-bad";

pub use crate::deskcore::settings::ROTATE_KEY;

pub use crate::deskcore::settings::ADD_PATHS;

pub use crate::deskcore::settings::WHERE_ROWS;



#[cfg(test)]
#[path = "../../tests/window_desk/desk_settings.rs"]
mod tests;

#[cfg(test)]
#[path = "../../tests/window_desk/desk_settings_retrieve_tests.rs"]
mod desk_settings_retrieve_tests;

#[cfg(test)]
#[path = "../../tests/window_desk/desk_settings_tokens_tests.rs"]
mod tokens_tests;
