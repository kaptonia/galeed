use crate::amanah::{self, Quote};
use crate::state::reads::quote_bytes;
use crate::lang::{fill1, t, Key};
use crate::state::Shell;
use galeed::json::Value;
use galeed_ui::palette::{c, C};

const CASE_QUOTE: &str = "case";
const JOIN: char = '~';

pub fn version_quote(entry: &str, key: &str) -> String {
    format!("{entry}{JOIN}{key}")
}

pub fn case_quote(case_key: &str) -> String {
    format!("{CASE_QUOTE}{JOIN}{case_key}")
}

pub fn quote_venue(key: &str) -> Option<(u64, String)> {
    let mut parts = key.split(amanah::KEY_SEP);
    let chain = parts.next()?.trim().parse::<u64>().ok()?;
    let venue = parts.next()?.trim().to_ascii_lowercase();
    galeed::hexform::is_hex20(&venue).then_some((chain, venue))
}

pub fn type_read<'a>(s: &'a Shell, key: &str) -> Option<&'a Result<String, String>> {
    let at = quote_venue(key)?;
    s.quote_types.iter().find(|(x, _)| *x == at).map(|(_, r)| r)
}

pub fn quote_list(ui: &mut egui::Ui, s: &Shell, rows: &[(String, Option<Vec<u8>>)], entry: &str) -> Option<String> {
    let mut open = None;
    crate::window::desk::common::section(ui, t(Key::StudioVenuesQuotes), "", |ui| {
        open = quote_rows(ui, s, "guild.quotes", rows, entry, true);
    });
    open
}

pub fn quote_rows(ui: &mut egui::Ui, s: &Shell, id: &str, rows: &[(String, Option<Vec<u8>>)], entry: &str, clickable: bool) -> Option<String> {
    let (quotes, unread) = read_quotes(s, rows);
    let sets = sets_of(s, &quotes);
    let sized = |k: &String| {
        let size = rows.iter().find(|(x, _)| x == k).and_then(|(_, b)| b.as_ref()).map_or_else(|| "—".to_string(), |b| fill1(Key::SizeBytes, &b.len().to_string()));
        if matches!(type_read(s, k), Some(Err(_))) { format!("{} · {size}", t(Key::StudioQuoteNoType)) } else { size }
    };
    let each: Vec<(String, String, String)> = (0..sets.len()).map(|i| (set_title(s, &quotes, &sets, i), coins_say(s, &quotes, &sets[i]), quotes[sets[i][0]].key.clone())).chain(unread.iter().map(|k| (key_words(s, k), sized(k), k.clone()))).collect();
    let mut open = None;
    galeed_ui::card::form(ui, |ui, fm| {
        if each.is_empty() {
            fm.note(ui, t(Key::StudioQuoteNone));
        }
        for (title, coins, key) in &each {
            fm.key((id, entry, key));
            let value = if clickable { galeed_ui::card::Value::Nav } else { galeed_ui::card::Value::None };
            if fm.row(ui, title, coins, value).clicked() && clickable {
                open = Some(key.clone());
            }
        }
    });
    open
}

fn coin_named(s: &Shell) -> impl Fn(u64, &str) -> Option<(String, u8)> + '_ {
    move |chain, at| s.coin_named(chain, at)
}

pub fn sets_of(s: &Shell, quotes: &[Quote]) -> Vec<Vec<usize>> {
    crate::quoteset::sets(quotes, &coin_named(s))
}

fn read_quotes(s: &Shell, rows: &[(String, Option<Vec<u8>>)]) -> (Vec<Quote>, Vec<String>) {
    let (mut read, mut unread) = (Vec::new(), Vec::new());
    for (key, bytes) in rows {
        match s.quote_type_of(key).zip(bytes.as_ref()).and_then(|(ty, b)| galeed_venue::quote::cells_of(&ty, b).map(|cells| Quote { key: key.clone(), type_string: ty, cells })) {
            Some(q) => read.push(q),
            None => unread.push(key.clone()),
        }
    }
    (read, unread)
}

fn chains_said(s: &Shell, on: &[u64]) -> String {
    on.iter().map(|c| crate::window::desk::cases::chain_named(s, *c)).collect::<Vec<_>>().join(t(Key::ListJoin))
}

fn many_chains(s: &Shell, on: &[u64]) -> bool {
    s.chains_now().len() > 1 || on.len() > 1
}

fn chains_in(quotes: &[Quote], line: &[usize]) -> Vec<u64> {
    line.iter().filter_map(|i| quotes.get(*i)).map(Quote::chain).fold(Vec::new(), |mut v, c| {
        if !v.contains(&c) {
            v.push(c);
        }
        v
    })
}

fn coin_said(s: &Shell, q: &Quote) -> Option<String> {
    let at = q.cell(&[amanah::field::TOKEN]).or_else(|| q.key.split(amanah::KEY_SEP).nth(2)).filter(|a| !amanah::is_zero_address(a))?;
    Some(crate::tokens::label_in(&s.tokens_on(q.chain()), at.trim()).unwrap_or_else(|| crate::window::desk::rail::short(at.trim())))
}

pub fn coins_say(s: &Shell, quotes: &[Quote], set: &[usize]) -> String {
    let mut by_chains: Vec<(Vec<u64>, Vec<String>)> = Vec::new();
    for line in crate::quoteset::lines(quotes, set, &coin_named(s)) {
        let on = chains_in(quotes, &line);
        let coin = line.first().and_then(|i| coin_said(s, &quotes[*i]));
        match by_chains.iter_mut().find(|(x, _)| *x == on) {
            Some((_, coins)) => coins.extend(coin),
            None => by_chains.push((on, coin.into_iter().collect())),
        }
    }
    let many = many_chains(s, &chains_in(quotes, set));
    let said = |(on, coins): &(Vec<u64>, Vec<String>)| [coins.join(t(Key::ListJoin)), if many { chains_said(s, on) } else { String::new() }].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" \u{b7} ");
    by_chains.iter().map(said).collect::<Vec<_>>().join("; ")
}

pub fn coins_only(s: &Shell, quotes: &[Quote]) -> String {
    let coins = quotes.iter().filter_map(|q| coin_said(s, q)).fold(Vec::<String>::new(), |mut v, c| {
        if !v.contains(&c) {
            v.push(c);
        }
        v
    });
    let mut coins = coins;
    coins.sort_by_key(|c| (c.starts_with("0x"), c.clone()));
    coins.join(t(Key::ListJoin))
}

pub fn quotes_say(n: usize) -> String {
    if n == 1 { t(Key::StudioVenueQuoteOne).to_string() } else { fill1(Key::StudioVenueQuotes, &n.to_string()) }
}

pub fn quotes_and_coins(s: &Shell, quotes: &[Quote]) -> String {
    [quotes_say(sets_of(s, quotes).len()), coins_only(s, quotes)].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" \u{b7} ")
}

fn set_title(s: &Shell, quotes: &[Quote], sets: &[Vec<usize>], at: usize) -> String {
    let venue = sets.get(at).and_then(|set| set.first()).and_then(|i| crate::venues::key_parts(&quotes[*i].key)).map(|(chain, v)| crate::window::desk::cases::venue_word(s, chain, v)).unwrap_or_default();
    match crate::quoteset::nth(quotes, sets, at) {
        Some((n, _)) => format!("{venue} \u{b7} {}", fill1(Key::QuoteNth, &n.to_string())),
        None => venue,
    }
}

fn apart_said(quotes: &[Quote], sets: &[Vec<usize>], at: usize, s: &Shell) -> Option<String> {
    let (_, first) = crate::quoteset::nth(quotes, sets, at).filter(|(n, _)| *n > 1)?;
    let q = quotes.get(*sets.get(at)?.first()?)?;
    let words: Vec<String> = crate::quoteset::apart(quotes, &sets[first], &sets[at], &coin_named(s)).iter().map(|name| if name.is_empty() { t(Key::StudioQuoteType).to_string() } else { q.words(name).map_or_else(|| name.clone(), |k| t(k).to_string()) }).collect();
    Some(fill1(Key::QuoteApart, &words.join(t(Key::ListJoin))))
}

pub fn set_section(ui: &mut egui::Ui, s: &Shell, title: &str, quotes: &[Quote], sets: &[Vec<usize>], at: usize) {
    let Some(set) = sets.get(at) else { return };
    let Some(lead) = set.first().and_then(|i| quotes.get(*i)) else { return };
    let apart = apart_said(quotes, sets, at, s);
    cells_section(ui, s, title, lead, true, apart.as_deref());
    let every = chains_in(quotes, set);
    let many = many_chains(s, &every);
    let lines = crate::quoteset::lines(quotes, set, &coin_named(s));
    crate::window::desk::common::section(ui, t(Key::QuoteCoins), "", |ui| {
        for (n, line) in lines.iter().enumerate() {
            let Some(q) = line.first().and_then(|i| quotes.get(*i)) else { continue };
            if n > 0 {
                ui.add_space(galeed_ui::tokens::S2);
            }
            galeed_ui::card::form(ui, |ui, fm| {
                let on = chains_in(quotes, line);
                let networks = if many { chains_said(s, &on) } else { String::new() };
                fm.row(ui, &coin_said(s, q).unwrap_or_else(|| t(Key::StudioCurrencyThese).to_string()), "", if networks.is_empty() { galeed_ui::card::Value::None } else { galeed_ui::card::Value::Text(&networks) });
                let fields = q.fields();
                for family in ORDER.iter().filter(|f| !f.contains(&amanah::field::TOKEN)) {
                    let Some(name) = fields.iter().map(|(_, n)| n.as_str()).find(|n| amanah::field::is(n, family) && coin_cell(n)) else { continue };
                    let Some(label) = q.words(name) else { continue };
                    if amanah::field::is(name, &amanah::field::FEED_TOKEN) || amanah::field::is(name, &amanah::field::FEED_UNIT) {
                        for i in line {
                            let q = &quotes[*i];
                            let Some(at) = q.cell(family).filter(|a| !amanah::is_zero_address(a)) else { continue };
                            let chain = if many { crate::window::desk::cases::chain_named(s, q.chain()) } else { String::new() };
                            fm.row(ui, t(label), &chain, galeed_ui::card::Value::Mono(&crate::window::desk::rail::short(at)));
                        }
                        continue;
                    }
                    if amanah::field::is(name, &amanah::field::FEE_UNIT) && q.cell(family).is_none_or(amanah::is_zero_address) {
                        continue;
                    }
                    fm.row(ui, t(label), "", galeed_ui::card::Value::Text(&cell_said(s, q, name)));
                }
            });
        }
    });
    ui.add_space(galeed_ui::tokens::CARD_GAP);
}

fn coin_cell(name: &str) -> bool {
    name == amanah::field::TOKEN || [&amanah::field::FEE_UNIT, &amanah::field::FEED_TOKEN, &amanah::field::FEED_UNIT].iter().any(|f| amanah::field::is(name, *f)) || amanah::field::ABSOLUTE.iter().any(|f| amanah::field::is(name, f))
}

fn version_of(s: &Shell, entry: &str) -> Option<amanah::Version> {
    s.all_versions().into_iter().find(|v| v.entry_id.eq_ignore_ascii_case(entry))
}

fn text_section(ui: &mut egui::Ui, body: &Value) {
    text_card(ui, body.get(amanah::member::TEXT_MD).and_then(Value::as_str).unwrap_or_default(), galeed_ui::tokens::Type::Body.size());
}

pub fn text_card(ui: &mut egui::Ui, text: &str, size: f32) {
    galeed_ui::card::card(ui, |ui| {
        ui.set_width(ui.available_width());
        for line in text.lines() {
            ui.add(egui::Label::new(egui::RichText::new(line).font(galeed_ui::own::type_::sized(size, false)).color(c(C::Ink))).wrap());
        }
    });
    ui.add_space(galeed_ui::tokens::S1);
    galeed_ui::paint::text(ui, &fill1(Key::StudioTextChars, &amanah::char_count(text).to_string()), galeed_ui::tokens::Type::Small, c(C::Ink3));
    ui.add_space(galeed_ui::tokens::CARD_GAP);
}

pub fn lines_section(ui: &mut egui::Ui, title: Key, none: Key, lines: &[(String, String)]) {
    crate::window::desk::common::section(ui, t(title), "", |ui| {
        galeed_ui::card::form(ui, |ui, fm| {
            if lines.is_empty() {
                fm.row(ui, t(none), "", galeed_ui::card::Value::None);
            }
            for (name, line) in lines {
                let _ = fm.info(ui, name, galeed_ui::card::Show::Text(line));
            }
        });
    });
    ui.add_space(galeed_ui::tokens::CARD_GAP);
}

fn venues_section(ui: &mut egui::Ui, labels: &[(String, String)], body: &Value, track: &str, only: Option<&crate::watch::Item>) {
    lines_section(ui, Key::StudioScrollVenues, Key::GuildFeesNone, &venue_lines(labels, body, track, only, &|_| None));
}

type OnChains<'a> = &'a dyn Fn(&[u64]) -> Option<String>;

fn venues_joined(lines: Vec<(String, u64, String, String)>, chains: OnChains) -> Vec<(String, String)> {
    let mut out: Vec<(String, Vec<u64>, String, String)> = Vec::new();
    for (part, chain, name, words) in lines {
        match out.iter_mut().find(|x| x.0.eq_ignore_ascii_case(&part) && x.2 == name && x.3 == words) {
            Some(x) => x.1.push(chain),
            None => out.push((part, vec![chain], name, words)),
        }
    }
    out.into_iter().map(|(_, on, name, words)| (name, match chains(&on) {
        Some(said) => format!("{words} \u{b7} {said}"),
        None => words,
    })).collect()
}

pub fn chains_words(s: &Shell) -> impl Fn(&[u64]) -> Option<String> + '_ {
    move |on| many_chains(s, on).then(|| chains_said(s, on))
}

pub fn venue_lines(labels: &[(String, String)], body: &Value, track: &str, only: Option<&crate::watch::Item>, chains: OnChains) -> Vec<(String, String)> {
    let items: Vec<crate::watch::Item> = crate::watch::declared(body, track).into_iter().filter(|it| only.is_none_or(|o| o.standard == it.standard && o.contract.eq_ignore_ascii_case(&it.contract) && o.code_hash.eq_ignore_ascii_case(&it.code_hash))).collect();
    let line = |it: &crate::watch::Item| {
        let who = if it.standard { &it.code_hash } else { &it.contract };
        let kind = t(if it.standard { Key::StudioItemStandard } else { Key::StudioItemAddress });
        if track != galeed_cli::names::TRACK_PERSONAL {
            return (who.clone(), it.chain_id, crate::venues::name_of(labels, it.chain_id, who), kind.to_string());
        }
        let mode = crate::resolve::mode_of(body, it.chain_id, &it.contract, &it.code_hash, it.standard);
        let mode_word = crate::window::desk::said_in(Key::of_studio_mode(&mode), &mode);
        let cap = crate::resolve::cap_of(body, it.chain_id, &it.contract, &it.code_hash, it.standard).map_or_else(|| t(Key::StudioAcceptanceUnlimited).to_string(), |n| n.to_string());
        (who.clone(), it.chain_id, crate::venues::name_of(labels, it.chain_id, who), format!("{kind} · {mode_word} · {} {cap}", t(Key::StudioAcceptanceMaxOpen)))
    };
    venues_joined(items.iter().map(line).collect(), chains)
}

pub fn guild_venue_lines(s: &Shell, items: &[amanah::Item]) -> Vec<(String, String)> {
    let kind = |i: &amanah::Item| t(if i.standard { Key::StudioItemStandard } else { Key::StudioItemAddress }).to_string();
    let lines = items.iter().filter(|i| !i.key_part().trim().is_empty()).map(|i| (i.key_part().trim().to_string(), i.chain_id, crate::window::desk::cases::venue_word(s, i.chain_id, i.key_part()), kind(i))).collect::<Vec<_>>();
    venues_joined(lines, &chains_words(s))
}

pub struct Preview {
    pub text: String,
    pub venues: Vec<(String, String)>,
    pub quotes: Vec<(String, Option<Quote>)>,
    pub verifiers: Vec<(String, String)>,
    pub raw: Vec<(String, String)>,
}

pub fn preview(ctx: &egui::Context, s: &mut Shell, id: &str, title: &str, p: &Preview) {
    let words = crate::window::desk::sheets::ScrollWords { close: t(Key::ToastClose), smaller: t(Key::StudioScrollSmaller), larger: t(Key::StudioScrollLarger) };
    let mut st = s.scroll;
    crate::window::desk::sheets::scroll_preview(ctx, id, &mut st, title, &words, |ui, size| {
        text_card(ui, &p.text, size);
        lines_section(ui, Key::StudioScrollVenues, Key::GuildFeesNone, &p.venues);
        if p.quotes.is_empty() {
            lines_section(ui, Key::StudioVenuesQuotes, Key::StudioQuoteNone, &[]);
        }
        let quotes: Vec<Quote> = p.quotes.iter().filter_map(|(_, q)| q.clone()).filter(|q| !q.fields().is_empty()).collect();
        let sets = sets_of(s, &quotes);
        for at in 0..sets.len() {
            set_section(ui, s, &format!("{} · {}", t(Key::CovQuoteDetail), set_title(s, &quotes, &sets, at)), &quotes, &sets, at);
        }
        let unread: Vec<(String, String)> = p.quotes.iter().filter(|(_, q)| q.as_ref().is_none_or(|q| q.fields().is_empty())).map(|(key, _)| (key_words(s, key), t(Key::StudioQuoteNoType).to_string())).collect();
        if !unread.is_empty() {
            lines_section(ui, Key::StudioVenuesQuotes, Key::StudioQuoteNone, &unread);
        }
        if !p.verifiers.is_empty() {
            lines_section(ui, Key::IdSeatVerifier, Key::RosterVerifiersNone, &p.verifiers);
        }
        let raw: Vec<(&str, galeed_ui::kv::Val)> = p.raw.iter().filter(|(_, v)| !v.trim().is_empty()).map(|(k, v)| (k.as_str(), galeed_ui::kv::Val::mono(v.clone()))).collect();
        crate::window::common::details_card(ui, id, &raw);
    });
    s.scroll = st;
}

const COV_TABS: [Key; 5] = [Key::StudioTabText, Key::StudioScrollVenues, Key::StudioVenuesQuotes, Key::IdSeatVerifier, Key::StudioScrollDigest];

pub fn covenant(ui: &mut egui::Ui, s: &mut Shell, entry: &str) {
    let Some(v) = version_of(s, entry) else { return crate::window::desk::gone(ui) };
    let latest = s.all_versions().into_iter().filter(|x| x.track == v.track).max_by_key(|x| x.seq);
    let who = if s.card.name.trim().is_empty() { s.key().map(crate::window::desk::rail::short).unwrap_or_default() } else { s.card.name.trim().to_string() };
    version_page(ui, s, &v, latest, &who, true);
}

pub fn member_covenant(ui: &mut egui::Ui, s: &mut Shell, which: &str) {
    let Some((who, entry)) = which.split_once(JOIN) else { return crate::window::desk::gone(ui) };
    let bytes: Option<Vec<Vec<u8>>> = s.quality.profiles.iter().find(|p| p.listed.eq_ignore_ascii_case(who)).and_then(|p| p.case.ledger.as_ref().map(|(b, _)| b.clone())).or_else(|| (s.admission.candidate.trim().eq_ignore_ascii_case(who) || crate::roster::written_address(s.admission.candidate.trim()) == who.to_ascii_lowercase()).then(|| s.admission.ledger.as_ref().map(|(b, _)| b.clone())).flatten());
    let versions = bytes.map(|b| crate::gcases::versions_of_ledger(&b)).unwrap_or_default();
    let Some(v) = versions.iter().find(|x| x.entry_id.eq_ignore_ascii_case(entry)).cloned() else { return crate::window::desk::gone(ui) };
    let latest = versions.iter().filter(|x| x.track == v.track).max_by_key(|x| x.seq).cloned();
    let name = super::gstats::member_name(s, who);
    version_page(ui, s, &v, latest, &name, false);
}

fn version_page(ui: &mut egui::Ui, s: &mut Shell, v: &amanah::Version, latest: Option<amanah::Version>, who: &str, own: bool) {
    let older = latest.as_ref().is_some_and(|x| x.entry_id != v.entry_id);
    let title = if who.is_empty() { t(Key::GuildTabTerms).to_string() } else { format!("{who} · {}", t(Key::GuildTabTerms)) };
    galeed_ui::card::hero(ui, &title, &fill1(Key::GuildVersion, &(v.version as usize).to_string()), false, &(if older { vec![galeed_ui::card::HeroPill { words: t(Key::StudioBoundOld).to_string(), tone: galeed_ui::palette::Tone::Grey, live: false }] } else { Vec::new() }));
    let mut at = s.cov_tab.min(COV_TABS.len() - 1);
    crate::window::desk::studio::tab_row(ui, &COV_TABS, &mut at);
    s.cov_tab = at;
    let mut open = None;
    let rows = quote_bytes(v.body.get(amanah::member::QUOTES).unwrap_or(&Value::Null));
    match at {
        0 => text_section(ui, &v.body),
        1 => lines_section(ui, Key::StudioScrollVenues, Key::GuildFeesNone, &venue_lines(&crate::window::desk::cases::party_labels(s).unwrap_or_default(), &v.body, &v.track, None, &chains_words(s))),
        2 => {
            open = quote_rows(ui, s, "covenant.quotes", &rows, &v.entry_id, own);
            ui.add_space(galeed_ui::tokens::CARD_GAP);
        }
        3 => {
            let bench = v.body.get(amanah::member::BENCH).map(amanah::preview_text).unwrap_or_else(|| "—".to_string());
            galeed_ui::card::form(ui, |ui, fm| fm.row(ui, t(Key::IdSeatVerifier), "", galeed_ui::card::Value::Text(&bench)));
            ui.add_space(galeed_ui::tokens::CARD_GAP);
        }
        _ => digest_section(ui, &v.body),
    }
    if let Some(cur) = latest.filter(|x| x.entry_id != v.entry_id) {
        let head = format!("{} → {}", fill1(Key::GuildVersion, &(v.version as usize).to_string()), fill1(Key::GuildVersion, &(cur.version as usize).to_string()));
        let changed = amanah::diff(&v.body, &cur.body);
        let count = fill1(Key::StudioVersionsChanged, &changed.len().to_string());
        let words: Vec<(String, String)> = changed.iter().map(|(k, l, r)| (k.clone(), format!("{l} → {r}"))).collect();
        galeed_ui::card::form(ui, |ui, fm| {
            let _ = fm.fold(ui, "covenant.diff", &crate::lang::with_detail(t(Key::StudioDiff), &head), &count, |ui, f| {
                for (k, d) in &words {
                    let _ = f.info(ui, k, galeed_ui::card::Show::Copy(d));
                }
            });
        });
    }
    if let Some(key) = open {
        s.push(crate::desk_nav::Frame::QuoteOf(version_quote(&v.entry_id, &key)));
    }
}

fn digest_section(ui: &mut egui::Ui, body: &Value) {
    let digest = body.get(amanah::member::TEXT_SHA256).and_then(Value::as_str).unwrap_or_default().to_string();
    crate::window::desk::common::section(ui, t(Key::StudioScrollDigest), "", |ui| {
        galeed_ui::card::form(ui, |ui, fm| {
            let _ = fm.info(ui, t(Key::StudioScrollDigest), if digest.is_empty() { galeed_ui::card::Show::Empty("—") } else { galeed_ui::card::Show::Short(&digest) });
        })
    });
    ui.add_space(galeed_ui::tokens::CARD_GAP);
}

fn key_words(s: &Shell, key: &str) -> String {
    let venue = crate::window::desk::cases::venue_of_quote_key(s, key);
    let mut parts = key.split(amanah::KEY_SEP).skip(2);
    match parts.next() {
        Some(tok) => format!("{venue} · {}", crate::tokens::label_in(&s.tokens_on(key.split(amanah::KEY_SEP).next().and_then(|c| c.parse().ok()).unwrap_or(0)), tok).unwrap_or_else(|| crate::window::desk::rail::short(tok))),
        None => venue,
    }
}

fn case_at(s: &Shell, case_key: &str) -> Option<usize> {
    (0..s.seats.len()).find(|i| crate::verdict::Pick::of(&s.seats[*i], s.seat_items.get(*i)).key() == case_key)
}

fn case_quote_of(s: &Shell, i: usize) -> (Option<Quote>, Option<Vec<u8>>) {
    let Some((body, quotes)) = crate::window::desk::cases::material_of(s, i) else { return (None, None) };
    let (Some(seat), Some(item)) = (s.seats.get(i), s.seat_items.get(i)) else { return (None, None) };
    let contract = seat.venue_at(item).to_string();
    let keys = crate::resolve::quote_keys_of(&body, item.chain_id, &item.code_hash, item.standard);
    let pool = s.resolved.get(i).and_then(|r| r.hit.as_ref()).is_some_and(|h| h.track != galeed_cli::names::TRACK_PERSONAL);
    let raw = if pool { s.resolved.get(i).and_then(|r| r.covenant.clone()).unwrap_or(Value::Null) } else { body.get(amanah::member::QUOTES).cloned().unwrap_or(Value::Null) };
    let want = amanah::want_keys(item.chain_id, &contract, &item.code_hash, &seat.token, &keys).unwrap_or_default();
    let bytes = quote_bytes(&raw).into_iter().find(|(k, _)| want.contains(k)).and_then(|(_, b)| b);
    let q = quotes.and_then(|qs| amanah::pick(&qs, item.chain_id, &contract, &item.code_hash, &seat.token, &keys).cloned());
    (q, bytes)
}

pub fn case_locked(ui: &mut egui::Ui, s: &mut Shell, case_key: &str) {
    let Some(i) = case_at(s, case_key) else { return crate::window::desk::gone(ui) };
    let Some((hit, version)) = s.resolved.get(i).and_then(|r| r.hit.clone().zip(r.version_words())) else { return crate::window::desk::gone(ui) };
    let Some(v) = version_of(s, &hit.entry_id) else { return crate::window::desk::gone(ui) };
    galeed_ui::card::hero(ui, t(Key::VerdictFrozenVersion), &version, false, &[]);
    text_section(ui, &v.body);
    if hit.version != crate::resolve::UNPLACED {
        venues_section(ui, &crate::window::desk::cases::party_labels(s).unwrap_or_default(), &v.body, &v.track, s.seat_items.get(i));
    }
    let (_, bytes) = case_quote_of(s, i);
    let agrees = s.resolved.get(i).map(|r| &r.quote);
    let state = match agrees {
        Some(crate::resolve::Quote::Agrees) => t(Key::CovQuoteAgrees).to_string(),
        Some(crate::resolve::Quote::Differs { .. }) => t(Key::CovQuoteDiffers).to_string(),
        Some(crate::resolve::Quote::Unproven) | None => t(Key::SetNotRead).to_string(),
        Some(q) => crate::window::desk::said(q.name()),
    };
    let size = bytes.as_ref().map_or_else(|| "—".to_string(), |b| fill1(Key::SizeBytes, &b.len().to_string()));
    let mut open = false;
    crate::window::desk::common::section(ui, t(Key::CovCaseQuote), "", |ui| {
        galeed_ui::card::form(ui, |ui, fm| {
            let line = format!("{} {size} · {state}", t(Key::StudioQuoteBytes));
            open = fm.row(ui, t(Key::CovCaseQuote), "", galeed_ui::card::Value::NavWith(&line)).clicked();
        });
    });
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    digest_section(ui, &v.body);
    if open {
        s.push(crate::desk_nav::Frame::QuoteOf(case_quote(case_key)));
    }
}

fn set_page(ui: &mut egui::Ui, s: &Shell, rows: &[(String, Option<Vec<u8>>)], key: &str) -> bool {
    let (quotes, _) = read_quotes(s, rows);
    let sets = sets_of(s, &quotes);
    let Some(at) = sets.iter().position(|set| set.iter().any(|i| quotes[*i].key == key)) else { return false };
    galeed_ui::card::hero(ui, &set_title(s, &quotes, &sets, at), t(Key::CovQuoteDetail), false, &[]);
    set_section(ui, s, "", &quotes, &sets, at);
    let mut raw: Vec<(&str, galeed_ui::kv::Val)> = Vec::new();
    for (n, i) in sets[at].iter().enumerate() {
        let q = &quotes[*i];
        if n == 0 {
            raw.push((t(Key::StudioQuoteType), galeed_ui::kv::Val::mono(q.type_string.clone())));
            if let Some(cell) = q.lapse() {
                raw.push((amanah::field::LAPSE_DEFAULT, galeed_ui::kv::Val::mono(cell.to_string())));
            }
        }
        raw.push((t(Key::StudioQuoteKey), galeed_ui::kv::Val::mono(q.key.clone())));
        if let Some(b) = rows.iter().find(|(k, _)| *k == q.key).and_then(|(_, b)| b.as_ref()) {
            raw.push((t(Key::StudioQuoteBytes), galeed_ui::kv::Val::mono(galeed::hexform::encode(b))));
        }
    }
    crate::window::common::details_card(ui, "quote.detail.raw", &raw);
    true
}

pub fn quote(ui: &mut egui::Ui, s: &mut Shell, which: &str) {
    let Some((head, tail)) = which.split_once(JOIN) else { return crate::window::desk::gone(ui) };
    let whole = if head == super::gstudio::QUOTE_OF {
        super::gstudio::quotes_beside(s, tail)
    } else if head == CASE_QUOTE {
        None
    } else {
        version_of(s, head).map(|v| (quote_bytes(v.body.get(amanah::member::QUOTES).unwrap_or(&Value::Null)), tail.to_string()))
    };
    if whole.is_some_and(|(rows, key)| set_page(ui, s, &rows, &key)) {
        return;
    }
    let (q, bytes, key) = if head == super::gstudio::QUOTE_OF {
        let Some((b, ty, key)) = super::gstudio::quote_source(s, tail) else { return crate::window::desk::gone(ui) };
        let q = ty.zip(b.as_ref()).and_then(|(ty, b)| galeed_venue::quote::cells_of(&ty, b).map(|cells| Quote { key: key.clone(), type_string: ty, cells }));
        (q, b, key)
    } else if head == CASE_QUOTE {
        let Some(i) = case_at(s, tail) else { return crate::window::desk::gone(ui) };
        let (q, b) = case_quote_of(s, i);
        let key = q.as_ref().map(|q| q.key.clone()).unwrap_or_default();
        (q, b, key)
    } else {
        let Some(v) = version_of(s, head) else { return crate::window::desk::gone(ui) };
        let b = quote_bytes(v.body.get(amanah::member::QUOTES).unwrap_or(&Value::Null)).into_iter().find(|(k, _)| k == tail).and_then(|(_, b)| b);
        let ty = s.quote_type_of(tail);
        let q = ty.zip(b.as_ref()).and_then(|(ty, b)| galeed_venue::quote::cells_of(&ty, b).map(|cells| Quote { key: tail.to_string(), type_string: ty, cells }));
        (q, b, tail.to_string())
    };
    galeed_ui::card::hero(ui, &key_words(s, &key), t(Key::CovQuoteDetail), false, &[]);
    match &q {
        Some(q) => cells_section(ui, s, "", q, false, None),
        None => {
            galeed_ui::states::hint(ui, t(Key::StudioQuoteNoType));
            ui.add_space(galeed_ui::tokens::CARD_GAP);
        }
    }
    let mut raw: Vec<(&str, galeed_ui::kv::Val)> = vec![(t(Key::StudioQuoteKey), galeed_ui::kv::Val::mono(key.clone()))];
    if let Some(q) = &q {
        raw.push((t(Key::StudioQuoteType), galeed_ui::kv::Val::mono(q.type_string.clone())));
        if let Some(cell) = q.lapse() {
            raw.push((amanah::field::LAPSE_DEFAULT, galeed_ui::kv::Val::mono(cell.to_string())));
        }
    }
    if let Some(b) = &bytes {
        raw.push((t(Key::StudioQuoteBytes), galeed_ui::kv::Val::mono(galeed::hexform::encode(b))));
    }
    crate::window::common::details_card(ui, "quote.detail.raw", &raw);
}

const ORDER: [&[&str]; 15] = [
    &[amanah::field::TOKEN],
    &amanah::field::PREMIUM,
    &amanah::field::FEE_FIXED,
    &amanah::field::FEE_BPS,
    &amanah::field::FEE_MIN,
    &amanah::field::FEE_MAX,
    &amanah::field::AMOUNT_CAP,
    &amanah::field::FEE_UNIT,
    &amanah::field::FEED_TOKEN,
    &amanah::field::FEED_UNIT,
    &amanah::field::MAX_STALE,
    &[amanah::field::AUTO_ACCEPT],
    &[amanah::field::RULING_WINDOW],
    &[amanah::field::OFFER_WINDOW],
    &[amanah::field::LAPSE_DEFAULT],
];

fn cell_said(s: &Shell, q: &Quote, name: &str) -> String {
    use amanah::field;
    let coins = s.tokens_on(q.chain());
    let cell = q.fields().iter().position(|(_, n)| n == name).and_then(|i| q.cells.get(i)).map(String::as_str).unwrap_or_default();
    if cell.trim().is_empty() {
        "—".to_string()
    } else if name == field::TOKEN || [&field::FEE_UNIT, &field::FEED_TOKEN, &field::FEED_UNIT].iter().any(|f| field::is(name, *f)) {
        if amanah::is_zero_address(cell) { "—".to_string() } else { crate::tokens::label_in(&coins, cell).unwrap_or_else(|| crate::window::desk::rail::short(cell)) }
    } else if field::ABSOLUTE.iter().any(|f| field::is(name, f)) {
        crate::money::show(&coins, q.amount_token().unwrap_or_default(), &crate::money::Raw::of(cell))
    } else if name == field::RULING_WINDOW || name == field::OFFER_WINDOW {
        cell.trim().parse::<u64>().map_or_else(|_| cell.to_string(), |n| s.duration_text(n))
    } else if name == field::LAPSE_DEFAULT {
        let w = amanah::lapse_words(cell);
        w.split_once(':').map_or(w.clone(), |(_, b)| b.trim().to_string())
    } else if name == field::AUTO_ACCEPT {
        t(if matches!(cell.trim(), "true" | "1") { Key::CommonYes } else { Key::CommonNo }).to_string()
    } else {
        cell.to_string()
    }
}

fn cells_section(ui: &mut egui::Ui, s: &Shell, title: &str, q: &Quote, terms_only: bool, apart: Option<&str>) {
    let fields = q.fields();
    crate::window::desk::common::section(ui, title, "", |ui| {
        if let Some(words) = apart {
            galeed_ui::states::hint(ui, words);
        }
        galeed_ui::card::form(ui, |ui, fm| {
            let mut shown = Vec::new();
            for family in ORDER {
                let Some(i) = fields.iter().position(|(_, n)| amanah::field::is(n, family)) else { continue };
                shown.push(i);
                let name = fields[i].1.as_str();
                if terms_only && coin_cell(name) {
                    continue;
                }
                let Some(label) = q.words(name) else { continue };
                let sub = if name == amanah::field::RULING_WINDOW { t(Key::StudioFieldRulingWindowSub) } else if name == amanah::field::OFFER_WINDOW { t(Key::StudioFieldOfferWindowSub) } else { "" };
                fm.row(ui, t(label), sub, galeed_ui::card::Value::Text(&cell_said(s, q, name)));
            }
            for (i, (_, name)) in fields.iter().enumerate().filter(|(i, _)| !shown.contains(i)) {
                fm.row(ui, name, "", galeed_ui::card::Value::Mono(q.cells.get(i).map(String::as_str).unwrap_or_default()));
            }
        });
    });
    ui.add_space(galeed_ui::tokens::CARD_GAP);
}
