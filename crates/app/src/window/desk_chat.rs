use crate::casepost as cp;
use crate::lang::{fill1, t, Key};
use crate::state::Shell;
use crate::window::chatcard as cc;
use galeed::json::Value;
use galeed_casepost::host::Said;

pub struct Here {
    pub key: String,
    pub chain: u64,
    pub venue: String,
    pub case: String,
    pub seat: u64,
}

fn txt(v: &Value, k: &str) -> String {
    v.get(k).and_then(Value::as_str).unwrap_or_default().to_string()
}

fn num(v: &Value, k: &str) -> u64 {
    v.get(k).and_then(Value::as_int).unwrap_or(0)
}

fn flag(v: &Value, k: &str) -> bool {
    matches!(v.get(k), Some(Value::Bool(true)))
}

fn arr<'a>(v: &'a Value, k: &str) -> &'a [Value] {
    v.get(k).and_then(Value::as_arr).map(Vec::as_slice).unwrap_or(&[])
}

pub fn role_word(role: &str) -> String {
    match role {
        cp::SEAT_WORD => t(Key::IdSeatAuthor).to_string(),
        party => crate::standards::role_words(party),
    }
}

fn side_of(role: &str) -> cc::Seat {
    match crate::standards::role(role) {
        Some(r) if r.sells => cc::Seat::Seller,
        Some(_) => cc::Seat::Buyer,
        None => cc::Seat::of(role),
    }
}

fn at_seat<'a>(s: &'a Shell, h: &Here) -> (Option<&'a crate::watch::Seat>, u64) {
    (s.seats.iter().find(|x| x.seat == h.seat && x.case_id.eq_ignore_ascii_case(&h.case) && x.at.eq_ignore_ascii_case(&h.venue)), h.seat)
}

pub fn joined_word((x, seat): (Option<&crate::watch::Seat>, u64)) -> Key {
    let claims = x.and_then(|x| crate::standards::of(&x.code)).is_some_and(|k| k.claims);
    if seat == 0 || claims { Key::MsgJudgeOn } else { Key::MsgJudgeSwap }
}

pub fn line_words(seat: Option<&crate::watch::Seat>, line: &str) -> String {
    let named = seat.and_then(|x| crate::standards::sides(&x.code, &x.parties)).and_then(|sides| sides.into_iter().find(|(_, a)| a.eq_ignore_ascii_case(line)));
    named.map_or_else(|| short(line), |(r, _)| t(r.name).to_string())
}

pub fn short(a: &str) -> String {
    crate::window::desk::rail::short(a)
}

fn size_text(bytes: u64) -> String {
    match bytes {
        b if b >= 1 << 20 => format!("{:.1} MB", b as f64 / (1u64 << 20) as f64),
        b if b >= 1 << 10 => format!("{:.1} KB", b as f64 / 1024.0),
        b => format!("{b} B"),
    }
}

pub fn owner(s: &mut Shell) -> Option<String> {
    let root = s.account()?;
    if let Some((r, o)) = &s.post.owner {
        if *r == root {
            return o.clone();
        }
    }
    let o = cp::owner_of(&root).ok();
    s.post.owner = Some((root, o.clone()));
    o
}

pub fn settings(s: &mut Shell) -> cp::Post {
    if s.post.set.is_none() {
        s.post.set = Some(cp::settings(&s.data));
    }
    s.post.set.clone().unwrap_or_default()
}

fn case_of(h: &Here) -> Option<galeed_casepost::post::CaseRef> {
    cp::case_ref(h.chain, &h.venue, &h.case).ok()
}

pub fn busy(s: &Shell) -> bool {
    s.reading_now(cp::SEND)
}

pub fn spawn(s: &mut Shell, run: impl FnOnce() -> Result<Value, Said> + Send + 'static, then: fn(&mut Shell, &Value)) {
    spawn_as(s, true, run, then);
}

fn left_out(v: &Value) -> Option<String> {
    let left: Vec<String> = arr(v, "published").iter().filter(|x| x.get("ok") == Some(&Value::Bool(false))).map(|x| txt(x, "url")).collect();
    (!left.is_empty()).then(|| fill1(Key::MsgNotTaken, &left.join(", ")))
}

fn left_said(s: &mut Shell, v: &Value) {
    if let Some(l) = left_out(v) {
        s.toast.say_alert(l, "");
    }
}

fn receiving_said(s: &mut Shell, v: &Value) {
    if v.get("told") == Some(&Value::Bool(false)) {
        let on = v.get("receiving") == Some(&Value::Bool(true));
        s.toast.say(t(if on { Key::MsgReceivingOnUntold } else { Key::MsgReceivingOffUntold }));
    }
}

fn spawn_as(s: &mut Shell, pressed: bool, run: impl FnOnce() -> Result<Value, Said> + Send + 'static, then: fn(&mut Shell, &Value)) -> bool {
    let key = if pressed { cp::SEND } else { cp::READ };
    crate::desk_action::read(s, None, pressed, key, move || {
        let got = run();
        Box::new(move |s: &mut Shell| {
            s.post.local += 1;
            s.post.set = None;
            match got {
                Ok(v) => then(s, &v),
                Err(e) => {
                    if e.0 == galeed_casepost::post::E_UNSENT {
                        s.post.unsent = None;
                    }
                    s.fail(crate::actions::Refusal::named(cp::said_text(&e)))
                }
            }
        })
    })
}

fn load(s: &mut Shell, h: &Here, me: &str, line: &str, stamp: u64) {
    let want = (h.key.clone(), line.to_string(), stamp);
    if s.post.loading.as_ref() == Some(&want) {
        return;
    }
    s.post.loading = Some(want.clone());
    let Some(c) = case_of(h) else { return };
    let (data, me, line) = (s.data.clone(), me.to_string(), line.to_string());
    let started = crate::desk_action::read(s, None, false, cp::READ, move || {
        let a = cp::Ask { data: &data, me: &me, now: crate::deskcore::now(), pulled: cp::pulled_at() };
        let lines = a.lines(&c, true);
        let list = a.list(&c, &line, 0, 500, false, None);
        let said = lines.as_ref().ok().and_then(|v| v.get("membersSaid")).and_then(Value::as_str).map(str::to_string).or_else(|| lines.as_ref().err().map(|e| e.0.clone()));
        Box::new(move |s: &mut Shell| {
            if s.post.loading.as_ref() == Some(&want) {
                s.post.loading = None;
            }
            s.post.shown = Some(cp::Shown0 { key: want.0, line: want.1, generation: want.2, lines: lines.ok(), list: list.ok(), said });
        })
    });
    if !started {
        s.post.loading = None;
    }
}

fn ask_carries(s: &mut Shell, h: &Here, me: &str) {
    if s.post.carries.as_ref().is_some_and(|(k, _)| *k == h.key) || s.post.carries_loading.as_ref() == Some(&h.key) {
        return;
    }
    let Some(c) = case_of(h) else { return };
    let (data, me, key) = (s.data.clone(), me.to_string(), h.key.clone());
    s.post.carries_loading = Some(key.clone());
    let started = crate::desk_action::read(s, None, false, cp::READ, move || {
        let got = cp::Ask { data: &data, me: &me, now: crate::deskcore::now(), pulled: cp::pulled_at() }.members(&c).map(|_| ()).map_err(|e| e.0);
        Box::new(move |s: &mut Shell| {
            s.post.carries_loading = None;
            s.post.carries = Some((key, got));
        })
    });
    if !started {
        s.post.carries_loading = None;
    }
}

fn carries(s: &Shell, key: &str) -> Option<Result<(), String>> {
    s.post.carries.as_ref().filter(|(k, _)| k == key).map(|(_, got)| got.clone())
}

pub fn stamp(s: &Shell) -> u64 {
    cp::generation() + s.post.local + s.account().map_or(0, |a| crate::dossier::writes(&s.data, &a))
}

pub fn unread_of(s: &Shell, key: &str) -> (usize, bool) {
    match &s.post.shown {
        Some(x) if x.key == key => x.lines.as_ref().map_or((0, false), |l| (num(l, "unread") as usize, flag(l, "muted"))),
        _ => (0, false),
    }
}

fn member_state(state: &str) -> (cc::MemberState, String) {
    match state {
        "none" => (cc::MemberState::None, t(Key::MsgStateNone).to_string()),
        "closed" => (cc::MemberState::Closed, t(Key::MsgStateClosed).to_string()),
        "unreachable" | "conflict" => (cc::MemberState::Down, t(Key::NetSaidUnreachable).to_string()),
        _ => (cc::MemberState::Ok, t(Key::MsgCanReceive).to_string()),
    }
}

fn delivery_said(d: &Value) -> Option<cc::Said> {
    let who = role_word(&txt(d, "role"));
    let (words, bad, opens) = match txt(d, "state").as_str() {
        "failed" if txt(d, "why") == galeed_casepost::outbox::WHY_FILES_TOO_LARGE => (fill1(Key::MsgDFilesTooLarge, &who), true, true),
        "failed" if txt(d, "why") == galeed_casepost::outbox::WHY_NOT_MEMBER => (fill1(Key::MsgDNotMember, &who), true, false),
        "failed" => {
            let station = match txt(d, "why").as_str() {
                cp::WHY_DIRECTORY_DOWN => Key::MsgDDirectory,
                galeed_casepost::outbox::WHY_FILES_DOWN => Key::MsgDFiles,
                _ => Key::MsgDRelay,
            };
            (fill1(Key::MsgFailed, &fill1(station, &who)), true, true)
        }
        galeed_casepost::post::NOT_CURRENT => (fill1(Key::MsgDNotCurrent, &who), true, false),
        "none" => (fill1(Key::MsgDNone, &who), false, false),
        "off" => (fill1(Key::MsgDOff, &who), false, false),
        "closed" => (fill1(Key::MsgMemberClosed, &who), false, false),
        "conflict" => (fill1(Key::MsgDConflict, &who), true, false),
        "stopped" => (fill1(Key::MsgDStopped, &who), false, false),
        _ => return None,
    };
    Some(cc::Said { words, bad, opens })
}

fn delivered_to(m: &Value) -> Vec<Value> {
    m.get("delivery").map(|d| arr(d, "to").to_vec()).unwrap_or_default()
}

fn item_of(s: &Shell, m: &Value) -> Option<cc::Item> {
    let from = m.get("from")?;
    let mine = flag(from, "me");
    let role = if mine { cp::SEAT_WORD.to_string() } else { txt(from, "role") };
    let at = s.time_text(num(m, "at"));
    let hm = at.get(11..).unwrap_or_default().to_string();
    let text = txt(m, "text");
    let seq = num(m, "seq");
    let unread = flag(m, "unread");
    if txt(m, "kind") == "system" {
        let sys = m.get("system")?;
        let who = role_word(&role);
        let words = match txt(sys, "event").as_str() {
            "memberClosed" => fill1(Key::MsgMemberClosed, &who),
            "memberReopened" => fill1(Key::MsgMemberReopened, &who),
            "selfClosed" => t(Key::MsgSelfClosed).to_string(),
            "selfReopened" => t(Key::MsgSelfReopened).to_string(),
            "judgeAdded" if txt(sys, "class") == crate::exhibits::CLASS_VERIFIER => t(Key::MsgJudgeAddedVerifier).to_string(),
            "judgeAdded" => t(Key::MsgJudgeAddedOwn).to_string(),
            _ => return None,
        };
        let mark = if txt(sys, "event") == "judgeAdded" { cc::SysMark::Judge } else { cc::SysMark::None };
        return Some(cc::Item::System { id: txt(m, "id"), text: words, warn: txt(sys, "event") == "memberClosed", mark, seq, unread, said: delivered_to(m).iter().filter_map(delivery_said).collect() });
    }
    let body = match txt(m, "kind").as_str() {
        "file" => {
            let f = m.get("file")?;
            let state = match txt(f, "state").as_str() {
                "sent" => cc::FileState::Sent,
                "fetched" => cc::FileState::Saved,
                "bad" => cc::FileState::Bad(t(Key::MsgFileBad).to_string()),
                "gone" => cc::FileState::Bad(t(Key::RefusalMsgFileGone).to_string()),
                _ => cc::FileState::Fetch,
            };
            cc::Body::File { name: txt(f, "name"), size: size_text(num(f, "bytes")), state, caption: text }
        }
        "evidence" => evidence_body(m.get("evidence")?),
        _ => match cp::hidden_said(m) {
            Some(says) => cc::Body::Hidden { says: says.to_string(), missing: None },
            None => cc::Body::Text(text),
        },
    };
    let to = delivered_to(m);
    let ticks = if to.iter().any(|d| txt(d, "state") == "received") { 2 } else if to.iter().any(|d| txt(d, "state") == "delivered") { 1 } else { 0 };
    let former = flag(from, "former") && !mine;
    Some(cc::Item::Msg(cc::Msg {
        id: txt(m, "id"),
        seq,
        unread,
        mine,
        seat: side_of(&role),
        role: role_word(&role),
        who: short(&txt(from, "address")),
        named: false,
        flag: former.then(|| t(Key::MsgFormerJudge).to_string()),
        at: hm,
        body,
        ticks,
        sending: m.get("delivery").is_some_and(|d| flag(d, "sending")),
        said: to.iter().filter_map(delivery_said).collect(),
        pickable: false,
        picked: false,
        unseen: None,
    }))
}

pub fn evidence_body(e: &Value) -> cc::Body {
    use crate::exhibits as ex;
    let files = num(e, "files");
    let sub = match e.get("messages").and_then(Value::as_int) {
        Some(n) if files > 0 => crate::lang::fill2(Key::EvMsgsFiles, &n.to_string(), &files.to_string()),
        Some(n) => fill1(Key::EvMsgs, &n.to_string()),
        None => fill1(Key::VerdictFilesN, &files.to_string()),
    };
    let (pill, tone, live) = evidence_pill(&txt(e, "state"), &txt(e, "why"));
    let checked = txt(e, "state") == ex::CHECKED;
    let save = checked && e.get("opened") != Some(&Value::Bool(false));
    cc::Body::Evidence { title: t(Key::VerdictTabEvidence).to_string(), sub, pill: pill.to_string(), tone, live, save: save.then(|| t(Key::ReadNetSave).to_string()), opens: checked }
}

pub fn evidence_pill(state: &str, why: &str) -> (&'static str, galeed_ui::palette::Tone, bool) {
    use crate::exhibits as ex;
    use galeed_ui::palette::Tone;
    match state {
        ex::CHECKED => (t(Key::VerdictCheckedYes), Tone::Ok, false),
        ex::UNMATCHED if why == ex::OF_FILES => (t(Key::EvUnmatchedFiles), Tone::Bad, false),
        ex::UNMATCHED if why == ex::OF_MANIFEST => (t(Key::EvUnmatchedManifest), Tone::Bad, false),
        ex::UNMATCHED if why == ex::OF_LINE => (t(Key::EvGroupLine), Tone::Grey, false),
        ex::UNMATCHED => (t(Key::EvUnmatchedChain), Tone::Bad, false),
        ex::UNREAD => (t(Key::EvUnread), Tone::Grey, false),
        _ => (t(Key::EvChecking), Tone::Blue, true),
    }
}

fn rows_of(s: &Shell, h: &Here, list: &Value) -> Vec<cc::Item> {
    let messages = arr(list, "messages");
    let mut rows: Vec<cc::Dated> = Vec::new();
    let joined = joined_word(at_seat(s, h));
    let first_day = messages.first().map(|m| crate::clock::day_text(s.zone(), num(m, "at"))).unwrap_or_default();
    if txt(list, "line") == cp::LINE_ALL || !messages.is_empty() {
        rows.push(cc::Dated { day: first_day.clone(), item: cc::Item::System { id: "joined".into(), text: t(joined).to_string(), warn: false, mark: cc::SysMark::Judge, seq: 0, unread: false, said: Vec::new() } });
    }
    let (locked, back) = (cp::locked_at(), cp::unlocked_at());
    let caught = |m: &Value| matches!((locked, back), (Some(l), Some(b)) if num(m, "at") >= l && num(m, "at") <= b && !flag(m.get("from").unwrap_or(&Value::Null), "me"));
    let n = messages.iter().filter(|m| caught(m)).count();
    let mut said_lock = false;
    for m in messages {
        let day = crate::clock::day_text(s.zone(), num(m, "at"));
        if n > 0 && !said_lock && caught(m) {
            said_lock = true;
            rows.push(cc::Dated { day: day.clone(), item: cc::Item::System { id: "caught".into(), text: fill1(Key::MsgLockCatch, &n.to_string()), warn: false, mark: cc::SysMark::Lock, seq: 0, unread: false, said: Vec::new() } });
        }
        if let Some(item) = item_of(s, m) {
            rows.push(cc::Dated { day, item });
        }
    }
    let first = cc::first_unread(&rows);
    cc::arrange(rows, first.as_deref(), t(Key::MsgNew))
}


pub fn messages(ui: &mut egui::Ui, s: &mut Shell, h: &Here) {
    let Some(me) = owner(s) else {
        super::fault(ui, super::Unread::of(&crate::actions::Refusal::named(cp::NOT_JUDGE.to_string())));
        return;
    };
    let post = settings(s);
    let line = s.post.line(&h.key);
    let stamp = stamp(s);
    let fresh = s.post.shown.as_ref().is_some_and(|x| x.key == h.key && x.line == line && x.generation == stamp);
    if post.set_up && post.on && !fresh {
        load(s, h, &me, &line, stamp);
    }
    let live = post.set_up && post.on;
    if !live {
        ask_carries(s, h, &me);
    }
    let carried = carries(s, &h.key);
    if post.set_up && post.on && cp::last_round().is_some_and(|r| cp::all_down(&r)) {
        super::fault(ui, super::Unread::headed(Key::MsgRelaysDown, &crate::actions::Refusal::named(galeed_casepost::refuse::RELAY_DOWN.to_string())));
    }
    let id = egui::Id::new(("galeed-case-chat", h.key.as_str()));
    let shown = s.post.shown.clone().filter(|x| x.key == h.key);
    let lines_v = shown.as_ref().and_then(|x| x.lines.clone());
    let shown = shown.filter(|x| x.line == line);
    let list_v = shown.as_ref().and_then(|x| x.list.clone());
    s.post.motion.after(&format!("{}:{}", h.key, line), list_v.as_ref());
    let said = shown.as_ref().and_then(|x| x.said.clone());
    let unheld = |said: &str| {
        let (title, sub) = unheld_words(said);
        let sub = sub.map_or_else(|| super::refusal_sentence(&crate::actions::Refusal::named(said.to_string())), |k| t(k).to_string());
        cc::Block { title: t(title).to_string(), sub, key: None, blue: false, busy: false }
    };
    let block = if let (false, Some(Err(said))) = (live, carried.as_ref().filter(|c| c.as_ref().is_err_and(|e| e == cp::NOT_STANDARD))) {
        Some(unheld(said))
    } else if !post.set_up && carried.is_none() {
        Some(cc::Block { title: t(Key::PeekReading).to_string(), sub: String::new(), key: None, blue: false, busy: true })
    } else if !post.set_up {
        Some(cc::Block { title: t(Key::MsgSetUpTitle).to_string(), sub: t(Key::MsgSetUpSub).to_string(), key: Some(t(if busy(s) { Key::MsgSettingUp } else { Key::MsgSetUpKey }).to_string()), blue: true, busy: busy(s) })
    } else if !post.on {
        Some(cc::Block { title: t(Key::MsgOffTitle).to_string(), sub: String::new(), key: Some(t(Key::MsgToSettings).to_string()), blue: false, busy: false })
    } else if let Some(said) = said.as_deref() {
        Some(unheld(said))
    } else {
        None
    };
    let mut cells = Vec::new();
    let mut words: Vec<String> = Vec::new();
    let mut members = vec![cc::Member { seat: cc::Seat::Judge, role: role_word(cp::SEAT_WORD), me: true, who: String::new(), named: false, state: if post.on { cc::MemberState::Ok } else { cc::MemberState::Closed }, state_says: String::new() }];
    let mut addrs: Vec<String> = vec![String::new()];
    let mut at_line = 0;
    let (mut muted, mut receiving) = (false, true);
    if let Some(l) = &lines_v {
        for (i, x) in arr(l, "lines").iter().enumerate() {
            let w = txt(x, "line");
            if w == line {
                at_line = i;
            }
            let label = if w == cp::LINE_ALL { t(Key::MsgLineAll).to_string() } else { role_word(&txt(x, "role")) };
            cells.push(cc::LineCell { label, unread: num(x, "unread") as usize });
            words.push(w);
        }
        muted = flag(l, "muted");
        receiving = flag(l, "receiving");
        let line_role = arr(l, "lines").iter().find(|x| txt(x, "line") == line).map(|x| txt(x, "role")).unwrap_or_default();
        for m in arr(l, "members").iter().filter(|m| !flag(m, "me")) {
            let role = txt(m, "role");
            if line != cp::LINE_ALL && role != line_role && role != cp::SEAT_WORD {
                continue;
            }
            let (state, state_says) = member_state(&txt(m, "state"));
            members.push(cc::Member { seat: side_of(&role), role: role_word(&role), me: false, who: short(&txt(m, "address")), named: false, state, state_says });
            addrs.push(txt(m, "address"));
        }
    }
    let items = list_v.as_ref().map(|l| rows_of(s, h, l)).unwrap_or_default();
    let attached = s.post.attached_shown.clone().map(|(name, bytes)| (name, size_text(bytes)));
    let (hint, attach_tip, send_tip) = (t(Key::MsgHint), t(Key::MsgAttach), t(Key::StampConfirm));
    let mut draft = std::mem::take(&mut s.post.draft);
    let gone = lines_v.as_ref().is_some_and(|l| l.get(cp::K_IN_CASE) == Some(&Value::Bool(false)));
    let foot = if gone {
        Some(cc::Foot::Bar { says: t(Key::MsgNotInCase).to_string(), warn: true, keys: Vec::new() })
    } else if !receiving {
        Some(cc::Foot::Bar { says: t(Key::MsgStateClosed).to_string(), warn: true, keys: vec![(t(Key::MsgReopen).to_string(), galeed_ui::button::Role::Secondary, !busy(s))] })
    } else {
        Some(cc::Foot::Compose { draft: &mut draft, hint, attach_tip, send_tip, attached, locate: None, hide: None })
    };
    let height = cc::room(ui, galeed_ui::tokens::PAGE_PAD + s.page_scrolled);
    let hits = cc::card(
        ui,
        cc::View {
            id,
            lines: cells,
            line: at_line,
            members,
            muted: (block.is_none()).then(|| (muted, t(if muted { Key::MsgUnmute } else { Key::MsgMute }).to_string())),
            more_tip: (block.is_none() && receiving).then(|| t(Key::NavMore).to_string()),
            items,
            picking: false,
            block,
            foot,
            empty: t(if list_v.is_none() && post.set_up && post.on { Key::PeekReading } else { Key::MsgEmpty }).to_string(),
            below: fill1(Key::MsgBelow, "{0}"),
            height,
            moves: cc::Moves { entered: s.post.motion.entered.clone(), ticked: s.post.motion.ticked.clone(), stepped: s.post.motion.stepped.clone() },
        },
    );
    s.post.draft = draft;
    let c = case_of(h);
    let file_path = |id: &str| list_v.as_ref().and_then(|l| arr(l, "messages").iter().find(|m| txt(m, "id") == id).and_then(|m| m.get("file")).map(|f| txt(f, "path")));
    for hit in hits {
        let (data, me2, now) = (s.data.clone(), me.clone(), crate::deskcore::now());
        match (hit, c.clone()) {
            (cc::Hit::Line(i), _) => {
                if let Some(w) = words.get(i) {
                    s.post.set_line(&h.key, w);
                }
            }
            (cc::Hit::Member(i), _) => {
                if let Some(a) = addrs.get(i).filter(|a| !a.is_empty()) {
                    s.book_party = Some((a.clone(), String::new()));
                }
            }
            (cc::Hit::BlockKey, _) if !post.set_up => spawn(s, move || cp::switch(&data, now, true)?.told(), |s, v| match left_out(v) {
                Some(l) => s.toast.say_alert(format!("{} \u{b7} {l}", t(Key::MsgSetUpDone)), ""),
                None => s.toast.say(t(Key::MsgSetUpDone)),
            }),
            (cc::Hit::BlockKey, _) => s.go_wanted = Some(crate::state::Go::Settings(crate::nav::Section::Notify)),
            (cc::Hit::Mute, Some(c)) => spawn(s, move || cp::mute(&data, now, &me2, &c, !muted), |_, _| {}),
            (cc::Hit::More(_), _) => s.post.closing = Some(h.key.clone()),
            (cc::Hit::BarKey(0), Some(c)) => spawn(s, move || cp::receiving(&data, now, &me2, &c, true), receiving_said),
            (cc::Hit::Fetch(mid), Some(c)) => {
                let dir = cp::download_dir(&s.data);
                spawn(s, move || cp::fetch(&data, now, &me2, &c, &mid, &dir), |s, v| s.toast.say(fill1(Key::MsgSaved, &txt(v, "file"))));
            }
            (cc::Hit::Open(mid), _) => {
                if let Some(p) = file_path(&mid).filter(|p| !p.is_empty()) {
                    if !galeed_os::reveal(std::path::Path::new(&p)) {
                        s.fail(crate::actions::Refusal::named(galeed_casepost::refuse::FILE_GONE.to_string()));
                    }
                }
            }
            (cc::Hit::Said(mid), Some(c)) => spawn(s, move || cp::resend(&data, now, &me2, &c, &mid), |s, _| s.toast.say(t(Key::MsgResent))),
            (cc::Hit::EvidenceSave(mid), _) => {
                let manifest = list_v.as_ref().and_then(|l| arr(l, "messages").iter().find(|m| txt(m, "id") == mid).and_then(|m| m.get("evidence")).map(|e| txt(e, "manifest")));
                if let Some(m) = manifest {
                    let _parties = crate::window::desk::store::parties_of(s, h);
                    crate::window::desk::store::open_save(s, &h.key, Some(&m));
                }
            }
            (cc::Hit::EvidenceOpen(_), _) => s.post.set_tab(&h.key, crate::window::desk::store::tab_at(Key::VerdictTabEvidence)),
            (cc::Hit::Attach, _) => s.post.picking = true,
            (cc::Hit::Unattach, _) => {
                s.post.attached = None;
                s.post.attached_shown = None;
            }
            (cc::Hit::Send, Some(c)) => {
                let (text, file) = (s.post.draft.clone(), s.post.attached.clone());
                let (l, sent) = (line.clone(), text.clone());
                if spawn_as(s, true, move || cp::send_with(&data, now, &me2, &c, &l, &sent, file.as_deref()), |s, _| s.post.unsent = None) {
                    s.post.draft.clear();
                    s.post.attached = None;
                    s.post.attached_shown = None;
                    s.post.unsent = Some(text);
                }
            }
            (cc::Hit::Seen(seq), Some(c)) => {
                let through = lines_v.as_ref().and_then(|l| arr(l, "lines").iter().find(|x| txt(x, "line") == line).map(|x| num(x, "readThrough"))).unwrap_or(0);
                if seq > through && seq > 0 && !busy(s) {
                    let l = if line == cp::LINE_ALL { galeed_casepost::letter::Line::Group } else { galeed_casepost::letter::Line::Party(line.clone()) };
                    let _ = spawn_as(s, false, move || cp::mark_read(&data, now, &me2, &c, &l, Some(seq)), |_, _| {});
                }
            }
            _ => {}
        }
    }
    if s.post.draft.is_empty() && !busy(s) {
        if let Some(back) = s.post.unsent.take() {
            s.post.draft = back;
        }
    }
    if let Some(picked) = crate::window::desk::common::pick_at(ui.ctx(), id.with("attach"), std::mem::take(&mut s.post.picking).then_some(crate::platform::Pick::File)).filter(|p| !p.is_empty()) {
        s.post.attach_pending = Some(std::path::PathBuf::from(picked));
    }
    if let Some(at) = s.post.attach_pending.take() {
        let keep = at.clone();
        if !crate::desk_action::read(s, None, false, cp::READ, move || {
            let shown = cp::attachment(&at);
            Box::new(move |s: &mut Shell| {
                s.post.attached_shown = shown;
                s.post.attached = Some(at);
            })
        }) {
            s.post.attach_pending = Some(keep);
        }
    }
    if s.post.closing.as_deref() == Some(h.key.as_str()) {
        let body = [t(Key::MsgCloseSub).to_string()];
        let cf = crate::window::desk::sheets::Confirm { id: "case-post-close", title: t(Key::MsgCloseQ), body: &body, rows: &[], raw: &[], details: "", note: None, cancel: t(Key::CfBack), go: t(Key::MsgCloseKey), enabled: true, stages: &[], ack: None, stacked: false, input: None, aligned: false, whole: None };
        match crate::window::desk::sheets::confirm(ui.ctx(), &cf) {
            Some(true) => {
                s.post.closing = None;
                if let Some(c) = c {
                    let (data, me2, now) = (s.data.clone(), me.clone(), crate::deskcore::now());
                    spawn(s, move || cp::receiving(&data, now, &me2, &c, false), receiving_said);
                }
            }
            Some(false) => s.post.closing = None,
            None => {}
        }
    }
}

pub fn inbox_rows(s: &mut Shell) -> Option<(u64, Vec<Value>)> {
    let me = owner(s)?;
    let at = stamp(s);
    let stale = s.post.inbox.as_ref().is_none_or(|(g, _, _)| *g != at);
    if stale && s.post.inbox_loading != Some(at) {
        s.post.inbox_loading = Some(at);
        let data = s.data.clone();
        if !crate::desk_action::read(s, None, false, cp::READ, move || {
            let got = cp::Ask { data: &data, me: &me, now: crate::deskcore::now(), pulled: cp::pulled_at() }.inbox();
            Box::new(move |s: &mut Shell| {
                s.post.inbox_loading = None;
                if let Ok((count, v)) = got {
                    s.post.inbox = Some((at, count, v));
                }
            })
        }) {
            s.post.inbox_loading = None;
        }
    }
    s.post.inbox.as_ref().map(|(_, n, v)| (*n, arr(v, "conversations").to_vec()))
}

pub fn messages_count(s: &mut Shell) -> u64 {
    if !settings(s).set_up {
        return 0;
    }
    inbox_rows(s).map_or(0, |(n, _)| n)
}

fn status(s: &mut Shell) -> Option<Value> {
    let me = owner(s)?;
    let at = stamp(s);
    let stale = s.post.status.as_ref().is_none_or(|(g, _)| *g != at);
    if stale && s.post.status_loading != Some(at) {
        s.post.status_loading = Some(at);
        let data = s.data.clone();
        if !crate::desk_action::read(s, None, false, cp::READ, move || {
            let got = cp::Ask { data: &data, me: &me, now: crate::deskcore::now(), pulled: cp::pulled_at() }.status(true);
            Box::new(move |s: &mut Shell| {
                s.post.status_loading = None;
                if let Ok(v) = got {
                    s.post.status = Some((at, v));
                }
            })
        }) {
            s.post.status_loading = None;
        }
    }
    s.post.status.as_ref().map(|(_, v)| v.clone())
}

fn station_said(status: Option<&Value>, which: &str, url: &str) -> (Option<galeed_ui::mark::Mark>, String) {
    let row = status.map(|v| arr(v, which).to_vec()).unwrap_or_default().into_iter().find(|x| txt(x, "url") == url);
    match row.map(|x| txt(&x, "state")).as_deref() {
        Some("ok") => (Some(galeed_ui::mark::Mark::Ok), String::new()),
        Some("mediaOnly") => (Some(galeed_ui::mark::Mark::Warn), t(Key::MsgStationMedia).to_string()),
        Some("unreachable") | Some("refused") => (Some(galeed_ui::mark::Mark::Bad), t(Key::NetSaidUnreachable).to_string()),
        _ => (None, String::new()),
    }
}

fn stations(ui: &mut egui::Ui, s: &mut Shell, which: cp::Station, list: &[String], status: Option<&Value>) {
    let (title, add, hint, member) = match which {
        cp::Station::Inbox => (Key::MsgRelays, Key::MsgAddRelay, "wss://…", "inbox"),
        cp::Station::Files => (Key::MsgFilesTitle, Key::MsgAddFiles, "https://…", "files"),
    };
    let mut remove: Option<String> = None;
    let mut added = false;
    let busy = busy(s);
    let mut typed = match which {
        cp::Station::Inbox => std::mem::take(&mut s.post.typed_inbox),
        cp::Station::Files => std::mem::take(&mut s.post.typed_files),
    };
    crate::window::desk::common::section(ui, t(title), "", |ui| {
        galeed_ui::card::form(ui, |ui, fm| {
            for url in list {
                let (mark, sub) = station_said(status, member, url);
                let resp = fm.row_with(ui, mark, url, &sub, galeed_ui::card::Value::None, |ui| {
                    if crate::window::desk::keys::key(ui, t(Key::KitRemove), galeed_ui::button::Role::Plain, !busy).clicked() {
                        remove = Some(url.clone());
                    }
                });
                let _ = resp;
            }
            fm.field(ui, t(add), None, None, |ui, w| {
                let (_, hit) = galeed_ui::fields::joined(ui, &mut typed, hint, w, galeed_ui::fields::Look { mono: true, ..Default::default() }, Some(|ui: &mut egui::Ui| crate::window::desk::keys::key(ui, t(Key::ReadNetAdd), galeed_ui::button::Role::Secondary, !busy).clicked()));
                added = hit.unwrap_or(false);
            });
        });
    });
    let (data, now) = (s.data.clone(), crate::deskcore::now());
    if let Some(url) = remove {
        spawn(s, move || cp::station(&data, now, which, &url, false)?.told(), left_said);
    } else if added && !typed.trim().is_empty() {
        let url = std::mem::take(&mut typed);
        spawn(s, move || cp::station(&data, now, which, url.trim(), true)?.told(), left_said);
    }
    match which {
        cp::Station::Inbox => s.post.typed_inbox = typed,
        cp::Station::Files => s.post.typed_files = typed,
    }
}

pub fn settings_rows(ui: &mut egui::Ui, s: &mut Shell) {
    if owner(s).is_none() {
        return;
    }
    let post = settings(s);
    let status = if post.set_up && post.on { status(s) } else { None };
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    let mut flip = false;
    let busy = busy(s);
    crate::window::desk::common::section(ui, t(Key::MsgNet), "", |ui| {
        galeed_ui::card::form(ui, |ui, fm| {
            flip = fm.switch(ui, t(Key::MsgMaster), t(Key::MsgMasterSub), post.set_up && post.on, !busy);
        });
    });
    if flip {
        let (data, now, on) = (s.data.clone(), crate::deskcore::now(), !(post.set_up && post.on));
        spawn(s, move || cp::switch(&data, now, on)?.told(), left_said);
    }
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    stations(ui, s, cp::Station::Inbox, &post.inbox, status.as_ref());
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    stations(ui, s, cp::Station::Files, &post.files, status.as_ref());
}

pub fn cached_count(s: &Shell) -> usize {
    s.post.inbox.as_ref().map_or(0, |(_, n, _)| usize::from(*n > 0))
}

fn seat_on(s: &Shell, chain: u64, venue: &str, case: &str) -> Option<usize> {
    (0..s.seats.len()).find(|i| {
        let x = &s.seats[*i];
        let p = crate::verdict::Pick::of(x, s.seat_items.get(*i));
        x.case_id.eq_ignore_ascii_case(case) && p.at.eq_ignore_ascii_case(venue) && s.seat_items.get(*i).is_none_or(|it| it.chain_id == chain)
    })
}

fn open_case(s: &mut Shell, chain: u64, venue: &str, case: &str, line: &str) {
    let Some(i) = seat_on(s, chain, venue, case) else {
        s.fail(crate::actions::Refusal::named(cp::E_NO_CASE.to_string()));
        return;
    };
    let key = crate::verdict::Pick::of(&s.seats[i], s.seat_items.get(i)).key();
    s.post.set_tab(&key, crate::window::desk::store::tab_at(Key::MsgTab));
    s.post.set_line(&key, line);
    s.post.inbox_open = false;
    s.go(crate::state::Page::Cases);
    s.push(crate::desk_nav::Frame::Case(key));
}

pub fn alerts_group(ui: &mut egui::Ui, s: &mut Shell) -> bool {
    if s.seat != crate::state::SEATS[0] || owner(s).is_none() || !settings(s).set_up {
        return false;
    }
    let rows = inbox_rows(s);
    if s.post.inbox_open {
        if crate::window::desk::keys::key(ui, t(Key::OldDataBack), galeed_ui::button::Role::Secondary, true).clicked() {
            s.post.inbox_open = false;
        }
        ui.add_space(galeed_ui::tokens::CARD_GAP);
        let list = rows.map(|(_, r)| r).unwrap_or_default();
        let mut go: Option<(u64, String, String, String)> = None;
        let names = crate::window::desk::cases::CaseNames::of(s, &crate::window::desk::cases::party_labels(s).unwrap_or_default());
        crate::window::desk::common::section(ui, t(Key::MsgTab), "", |ui| {
            if list.is_empty() {
                galeed_ui::states::note_box(ui, t(Key::NoteMsgsNone));
                return;
            }
            galeed_ui::card::form(ui, |ui, fm| {
                for c in &list {
                    let (chain, venue, case, line) = (num(c, "chain"), txt(c, "contract"), txt(c, "case"), txt(c, "line"));
                    let at = seat_on(s, chain, &venue, &case);
                    let party_line = at.map_or_else(|| short(&case), |i| names.at(i));
                    let line_name = if line == cp::LINE_ALL { t(Key::MsgLineAll).to_string() } else { line_words(at.map(|i| &s.seats[i]), &line) };
                    let last = c.get("last").cloned().unwrap_or(Value::Null);
                    let words = if txt(&last, "kind") == "file" { txt(&last, "name") } else { cp::hidden_said(&last).map_or_else(|| txt(&last, "text"), str::to_string) };
                    let unread = num(c, "unread");
                    let title = if unread > 0 { format!("{party_line} · {line_name} · {unread}") } else { format!("{party_line} · {line_name}") };
                    if fm.go_sub(ui, &title, &words).clicked() {
                        go = Some((chain, venue, case, line));
                    }
                }
            });
        });
        if let Some((chain, venue, case, line)) = go {
            open_case(s, chain, &venue, &case, &line);
        }
        return true;
    }
    let n = rows.as_ref().map_or(0, |(n, _)| *n);
    let words = if n > 0 { fill1(Key::NoteMsgs, &n.to_string()) } else { t(Key::NoteMsgsNone).to_string() };
    let mut open = false;
    crate::window::desk::common::section(ui, t(Key::MsgTab), "", |ui| {
        galeed_ui::card::form(ui, |ui, fm| {
            open = fm.go(ui, &words, "", true, "").clicked();
        });
    });
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    if open {
        s.post.inbox_open = true;
    }
    false
}

pub fn unheld_words(said: &str) -> (Key, Option<Key>) {
    match said {
        cp::NOT_STANDARD => (Key::MsgNotSupportedTitle, Some(Key::RefusalMsgNotStandard)),
        galeed_casepost::post::E_CHAIN_UNREAD => (Key::MsgUnreadTitle, Some(Key::MsgChainWait)),
        _ => (Key::MsgUnreadableTitle, None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hidden_message_is_the_cards_own_line_and_a_notice_not_delivered_says_so_and_can_go_again() {
        let (_turn, d) = crate::desk_port::bench::empty();
        let s = Shell::new(d);
        let read = |text: &str| galeed::json::read_open(text.as_bytes()).expect("json");
        let from = r#"{"address":"0xb1","former":false,"me":false,"role":"buyer"}"#;
        let two = "Hidden from the judge: address\\nFingerprint: d9";
        for lang in [crate::lang::Lang::Zh, crate::lang::Lang::En] {
            crate::lang::set(lang);
            let says = t(Key::MsgHidAddress);
            let msg = |hidden: &str| item_of(&s, &read(&format!(r#"{{"at":9,"from":{from},{hidden}"id":"0a","kind":"text","seq":1,"text":"{two}","unread":true}}"#)));
            let Some(cc::Item::Msg(m)) = msg(r#""hidden":{"fingerprint":"d9","what":"address"},"#) else { panic!("a message") };
            assert_eq!((m.body, m.pickable, m.unseen), (cc::Body::Hidden { says: says.into(), missing: None }, false, None));
            let Some(cc::Item::Msg(m)) = msg("") else { panic!("a message") };
            assert!(matches!(m.body, cc::Body::Text(t) if t.starts_with("Hidden from the judge")), "without the mark they are words");
        }
        crate::lang::set(crate::lang::Lang::Zh);
        let me = r#"{"address":"0xd1","former":false,"me":true,"role":"judge"}"#;
        let notice = |state: &str| item_of(&s, &read(&format!(r#"{{"at":9,"delivery":{{"sending":false,"to":[{{"address":"0xb1","role":"buyer","state":"{state}","why":null}}]}},"from":{me},"id":"0c","kind":"system","seq":2,"system":{{"class":null,"event":"selfClosed","manifest":null}},"text":"","unread":false}}"#)));
        let Some(cc::Item::System { id, said, .. }) = notice("failed") else { panic!("a notice") };
        assert_eq!((id.as_str(), said.len(), said[0].opens), ("0c", 1, true), "victim: a judge who closed receiving and is never told that the buyer does not know");
        let Some(cc::Item::System { said, .. }) = notice("delivered") else { panic!("a notice") };
        assert!(said.is_empty());
    }

    #[test]
    fn a_letter_not_delivered_names_the_kind_of_station_that_was_down() {
        let (_turn, _) = crate::desk_port::bench::empty();
        let read = |why: &str| galeed::json::read_open(format!(r#"{{"address":"0xb1","role":"buyer","state":"failed","why":"{why}"}}"#).as_bytes()).expect("json");
        for lang in [crate::lang::Lang::Zh, crate::lang::Lang::En] {
            crate::lang::set(lang);
            for (why, key) in [(cp::WHY_DIRECTORY_DOWN, Key::MsgDDirectory), (galeed_casepost::outbox::WHY_FILES_DOWN, Key::MsgDFiles), (galeed_casepost::outbox::WHY_RELAY_DOWN, Key::MsgDRelay)] {
                let said = delivery_said(&read(why)).expect("said");
                assert_eq!((said.words.as_str(), said.opens), (fill1(Key::MsgFailed, &fill1(key, &role_word("buyer"))).as_str(), true), "victim: one sent to look at the buyer's relay while the directory is down");
            }
        }
        crate::lang::set(crate::lang::Lang::Zh);
    }

    #[test]
    fn a_letter_just_sent_is_scrolled_into_sight_with_the_line_under_it() {
        let ctx = egui::Context::default();
        let _ = galeed_ui::skin::dress(&ctx);
        let mut at = 0.0;
        let mut seen = |n: usize, entered: Option<u64>, events: Vec<egui::Event>, frames: usize| {
            let mut out = Vec::new();
            for k in 0..frames {
                at += 0.05;
                let mut draft = String::new();
                let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(820.0, 480.0))), time: Some(at), predicted_dt: 0.05, events: if k == 0 { events.clone() } else { Vec::new() }, ..Default::default() };
                let msg = |i: usize| cc::Item::Msg(cc::Msg { id: format!("m{i}"), seq: i as u64, unread: false, mine: true, seat: cc::Seat::Judge, role: String::new(), who: String::new(), named: false, flag: None, at: format!("09:{i:02}"), body: cc::Body::Text(format!("line {i}")), ticks: 1, sending: false, said: Vec::new(), pickable: false, picked: false, unseen: None });
                let shown = ctx.run_ui(input, |ui| {
                    let foot = Some(cc::Foot::Compose { draft: &mut draft, hint: "", attach_tip: "", send_tip: "", attached: None, locate: None, hide: None });
                    let view = cc::View { id: egui::Id::new("chat-sent"), lines: Vec::new(), line: 0, members: Vec::new(), muted: None, more_tip: None, items: (0..n).map(msg).collect(), picking: false, block: None, foot, empty: String::new(), below: "{0}".into(), height: 480.0, moves: cc::Moves { entered: entered.map(|s| (format!("m{}", n - 1), s)), ..Default::default() } };
                    let _ = cc::card(ui, view);
                });
                out = shown.shapes.iter().filter_map(|c| match &c.shape { egui::Shape::Text(t) => Some((t.galley.text().to_string(), t.visual_bounding_rect(), c.clip_rect)), _ => None }).collect::<Vec<_>>();
            }
            out
        };
        let _ = seen(12, None, Vec::new(), 10);
        let wheel = egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: egui::vec2(0.0, 300.0), phase: egui::TouchPhase::Move, modifiers: egui::Modifiers::NONE };
        let up = seen(12, None, vec![egui::Event::PointerMoved(egui::pos2(400.0, 200.0)), wheel], 20);
        assert!(!up.iter().any(|(w, r, clip)| w == "09:11" && clip.contains_rect(*r)), "the one reading further up has left the end");
        for (n, stamp) in [(13, 1), (14, 2), (15, 3)] {
            let now = seen(n, Some(stamp), Vec::new(), 40);
            for words in [format!("line {}", n - 1), format!("09:{:02}", n - 1)] {
                let (_, r, clip) = now.iter().find(|(w, _, _)| *w == words).expect("drawn");
                assert!(clip.contains_rect(*r), "victim: one who sends a letter and sees neither it nor whether it was delivered: {words} at {r:?} in {clip:?}");
            }
        }
    }

    #[test]
    fn a_press_goes_on_beside_a_round_in_flight_and_a_press_turned_away_takes_nothing() {
        let (_turn, d) = crate::desk_port::bench::empty();
        let mut s = Shell::new(d);
        s.vault_open = Some(true);
        s.gate = crate::state::Gate::Open;
        let (go, wait) = std::sync::mpsc::channel::<()>();
        crate::desk_action::read(&mut s, None, false, cp::READ, move || {
            let _ = wait.recv();
            Box::new(|_: &mut Shell| {})
        });
        assert!(!busy(&s), "a background read does not grey the keys");
        let (go2, wait2) = std::sync::mpsc::channel::<()>();
        assert!(spawn_as(&mut s, true, move || { let _ = wait2.recv(); Ok(Value::Null) }, |_, _| {}), "victim: a judge whose send is turned away because the round happens to be reading");
        assert!(busy(&s), "the press in flight greys the keys");
        assert!(!spawn_as(&mut s, true, || Ok(Value::Null), |_, _| {}), "a second press while the first is out is turned away");
        go.send(()).unwrap();
        go2.send(()).unwrap();
        for _ in 0..500 {
            s.settle_reads();
            if !busy(&s) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(!busy(&s), "the keys come back once the press is done");
    }

    #[test]
    fn a_set_up_judge_whose_case_has_no_messages_is_told_why_not_that_messages_are_not_set_up() {
        let (venue, _) = unheld_words(cp::NOT_STANDARD);
        let (chain, _) = unheld_words(galeed_casepost::post::E_CHAIN_UNREAD);
        for pick in [|k: Key| crate::lang::both(k).0, |k: Key| crate::lang::both(k).1] {
            assert_ne!(pick(venue), pick(Key::MsgStateNone), "venue not standard: victim, a judge already set up, read the block as 'not set up'");
            assert_ne!(pick(chain), pick(Key::MsgStateNone), "chain unread: same victim");
            assert_ne!(pick(venue), pick(chain), "the two reasons say two things");
        }
        let (other, sub) = unheld_words(cp::E_NO_CASE);
        assert!(other != Key::MsgUnreadTitle && sub.is_none(), "victim: a judge whose book is broken or whose case is gone, told to wait for a retry that never comes; the block says the refusal itself");
    }
}
