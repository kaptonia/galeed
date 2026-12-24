use super::*;
use crate::served::{Listed, Owed, Said};

const ELSEWHERE: &str = "0x5a0b54d5dc17e0aadc383d2db43b0a0d3e029c4d";
const J: &str = "0x00000000000000000000000000000000000000a1";
const G: &str = "0x00000000000000000000000000000000000000a2";

fn read(current: &str, owed: Owed, at: u64) -> Listed {
    Listed { said: Said::None, current: current.into(), owed, read_at: at, sourcing: "agreed".into(), elements: Vec::new(), since: Vec::new() }
}

fn two() -> Owed {
    Owed::List(vec![J.into(), G.into()])
}

fn desk(entropy: u8) -> (impl Sized, Shell, String) {
    let (turn, d, me) = crate::desk_port::bench::vault(&[entropy; 16], "verifier");
    crate::lang::set(crate::lang::Lang::Zh);
    let mut s = Shell::new(d);
    s.seat = crate::state::SEATS[2];
    s.seat_key = Some(me.clone());
    (turn, s, me)
}

fn page(s: &mut Shell) -> Vec<String> {
    s.read_verifier(crate::verifier_books::ALL);
    painted(|ui| {
        crate::window::desk_shell::body(ui, s, Page::Subs);
        crate::window::desk_shell::overlays(&ui.ctx().clone(), s);
    })
}

fn painted(mut paint: impl FnMut(&mut egui::Ui)) -> Vec<String> {
    let ctx = egui::Context::default();
    let _ = galeed_ui::skin::dress(&ctx);
    let mut words = Vec::new();
    for i in 0..3 {
        let raw = egui::RawInput { time: Some(f64::from(i) * 0.1), screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 1800.0))), ..Default::default() };
        let out = ctx.run_ui(raw, |ui| paint(ui));
        words = crate::window::faces::texts_of(&out).into_iter().map(|d| d.text).collect();
    }
    words
}

fn owed_rows(s: &Shell) -> Vec<crate::duty::Row> {
    crate::duty::rows(s, None, 0).into_iter().filter(|r| r.item == crate::duty::Item::Owed).collect()
}

#[test]
fn the_home_that_holds_the_key_in_office_is_given_the_key_that_publishes_and_a_to_do() {
    let (_turn, mut s, me) = desk(0x61);
    crate::served::keep_listed(&s.data, &me, &read(&me, two(), 5)).unwrap();
    let words = page(&mut s);
    assert!(words.contains(&fill1(Key::DeskSubsMigrated, "2")) && words.iter().any(|w| w == t(Key::DeskSubsMigratedGo)), "{words:?}");
    let rows = owed_rows(&s);
    assert_eq!((rows.len(), rows[0].item.page()), (1, Page::Subs), "said on the home page and in the notices as the verifier's other to-dos are");
    assert_eq!(crate::duty::notes(&rows, None, &[], &|_| Default::default())[0].title, t(Key::DutyItemServedOwed));
}

#[test]
fn the_home_whose_key_retired_is_told_where_to_publish_and_given_no_key_that_cannot() {
    let (_turn, mut s, me) = desk(0x62);
    crate::moves::settle_landed(&s.data, &me, &me, ELSEWHERE).unwrap();
    crate::served::keep_listed(&s.data, &me, &read(ELSEWHERE, two(), 5)).unwrap();
    let words = page(&mut s);
    assert!(words.contains(&fill1(Key::DeskSubsMigrated, "2")), "{words:?}");
    assert!(words.contains(&fill1(Key::DeskSubsMigratedElsewhere, &short(ELSEWHERE))), "{words:?}");
    assert!(!words.iter().any(|w| w == t(Key::DeskSubsMigratedGo)), "victim: a verifier pressing a key that answers only that the key retired: {words:?}");
    assert!(owed_rows(&s).is_empty(), "not a thing to do on this computer");
}

#[test]
fn an_owed_list_that_could_not_be_read_is_said_and_never_taken_for_nothing_owed() {
    let (_turn, mut s, me) = desk(0x63);
    crate::served::keep_listed(&s.data, &me, &read(&me, Owed::Unread(crate::served::R_LIST_UNREAD.into()), 5)).unwrap();
    let words = page(&mut s);
    assert!(words.iter().any(|w| w.contains(t(Key::DeskSubsMigratedUnread))), "{words:?}");
    assert!(!words.iter().any(|w| w == t(Key::DeskSubsMigratedGo)), "{words:?}");
}

#[test]
fn a_move_to_a_key_on_another_computer_closes_its_sheet_and_keeps_this_seat() {
    use crate::work::{DeskDone, DeskWhat, Outcome};
    let (_turn, mut s, me) = desk(0x64);
    let gate = galeed::json::read_open(br#"{"after":{"republish":["galeed.verifier/1"]},"move":{"landed":true,"ok":true}}"#);
    let o = Outcome::Desk(DeskDone { what: DeskWhat::Migrate, ok: true, says: ELSEWHERE.into(), gate, files: Vec::new(), note: None, reread: None });
    s.after(&o);
    assert_eq!((crate::moves::ended(&crate::work::Done::Ok(o)), &s.refusal), (crate::moves::Ended::Moved, &None), "victim: a key change that landed, said as a key not found");
    assert_eq!((s.key(), s.toast.text.as_str(), s.toast.bad), (Some(me.as_str()), t(Key::SettingsRotateDone), false));
    assert!(s.identity_asked.is_none(), "no other identity asked for");
}

#[test]
fn a_seat_taken_over_in_another_home_shows_the_book_its_reads_write() {
    let (_turn, mut s, me) = desk(0x65);
    crate::served::keep_listed(&s.data, &me, &read(&me, Owed::Nothing, 5)).unwrap();
    crate::moves::take_seat(&s.data, &[ELSEWHERE.to_string(), me.clone()]).expect("the seat comes over");
    let account = s.account().expect("an account");
    assert_eq!(account, ELSEWHERE, "the household is the old key's");
    crate::served::keep_listed(&s.data, &account, &read(&me, two(), 9)).unwrap();
    s.read_verifier(crate::verifier_books::ALL);
    let l = (*s.served_listed()).clone().expect("read");
    assert_eq!((l.read_at, l.owed), (9, two()), "victim: a page that keeps saying the moment before the key change, however often the chain is read");
}

#[test]
fn a_judge_and_a_guild_moved_to_a_key_on_another_computer_close_their_sheets_too() {
    use crate::work::SignedKind;
    let said = |s: &str| galeed::json::read_open(s.as_bytes()).unwrap();
    let judge = said(&format!(r#"{{"after":{{"bound":"rotate.new-key-elsewhere","republished":"rotate.new-key-elsewhere","retired":true,"status":"rotate.new-key-elsewhere"}},"holder":"{J}","landed":true,"ok":true,"to":"{ELSEWHERE}"}}"#));
    let guild = said(&format!(r#"{{"after":{{"republish":["galeed.roster/1"],"retired":true,"status":null}},"holder":"{J}","landed":true,"ok":true,"to":"{ELSEWHERE}"}}"#));
    for (seat, kind, face) in [(0, SignedKind::RotateKey, &judge), (1, SignedKind::Succeed, &guild)] {
        let (_turn, d, me) = crate::desk_port::bench::vault(&[0x66 + seat as u8; 16], crate::state::SEATS[seat]);
        crate::lang::set(crate::lang::Lang::Zh);
        let mut s = Shell::new(d);
        s.seat = crate::state::SEATS[seat];
        s.seat_key = Some(me.clone());
        let (doc, hash) = match kind {
            SignedKind::RotateKey => (galeed::json::canonical(face).unwrap(), ELSEWHERE.to_string()),
            _ => (Vec::new(), crate::roster::sent_line(&crate::roster::Sent { face: face.clone(), calls: None })),
        };
        let step = crate::publish::Step { ok: true, says: String::new(), entry_id: String::new() };
        s.signed(kind, step.clone(), Vec::new(), doc.clone(), hash.clone());
        let o = crate::work::Outcome::Signed { what: kind, step, anchors: Vec::new(), doc, hash, reread: None, followed: Vec::new() };
        assert_eq!((crate::moves::ended(&crate::work::Done::Ok(o)), &s.refusal), (crate::moves::Ended::Moved, &None), "{kind:?}");
        assert_eq!((s.key(), s.toast.bad), (Some(me.as_str()), false), "{kind:?}: the seat stays with its own key");
    }
}

#[test]
fn a_guild_whose_key_moved_to_another_computer_is_told_where_to_publish_with_no_key_here() {
    let history = t(Key::RosterSectionHistory);
    for here in [false, true] {
        let (_turn, d, me) = crate::desk_port::bench::vault(&[0x6c; 16], "guild");
        crate::lang::set(crate::lang::Lang::Zh);
        let now = if here { me.as_str() } else { ELSEWHERE };
        let mut logs = crate::roster::tests::moved_record(1);
        logs.declarations[0].to = now.to_string();
        logs.accessions[0].emitter = now.to_string();
        let household = if here { ELSEWHERE.to_string() } else { me.clone() };
        if here {
            crate::moves::take_seat(&d, &[ELSEWHERE.to_string(), me.clone()]).unwrap();
        } else {
            crate::moves::settle_landed(&d, &household, &me, ELSEWHERE).unwrap();
        }
        let mut s = Shell::new(d);
        s.seat = crate::state::SEATS[1];
        s.seat_key = Some(me);
        (s.key_moved, s.opened_seats, s.roster.logs) = (true, [true; 3], Some(logs));
        let words = painted(|ui| crate::window::desk::banners(ui, &mut s));
        let owed = [Key::GuildRoster, Key::GuildCardTitle, Key::GuildTabTerms].map(t).join(t(Key::ListJoin));
        let told = crate::lang::with_detail(&fill1(Key::TenureRepublish, &owed), fill1(Key::DeskSubsMigratedElsewhere, &crate::window::desk::rail::short(ELSEWHERE)));
        assert_eq!((words.contains(&told), words.iter().any(|w| w == history)), (!here, here), "victim: a guild sent to a page whose keys answer only that its key retired: {words:?}");
    }
}

#[test]
fn each_paper_the_old_address_put_out_is_asked_for_until_that_one_is_out_again() {
    let (_turn, d, me) = crate::desk_port::bench::vault(&[0x6e; 16], "guild");
    crate::lang::set(crate::lang::Lang::Zh);
    crate::moves::take_seat(&d, &[ELSEWHERE.to_string(), me.clone()]).unwrap();
    let mut logs = crate::roster::tests::moved_record(1);
    logs.declarations[0].to = me.clone();
    logs.accessions[0].emitter = me.clone();
    let mut s = Shell::new(d);
    s.seat = crate::state::SEATS[1];
    s.seat_key = Some(me.clone());
    (s.key_moved, s.opened_seats) = (true, [true; 3]);
    let again = |block: u64, kind: galeed_roster::Kind, logs: &mut galeed_roster::Logs| {
        let old = crate::roster::record_standing(logs, &me, kind).expect("one stands").clone();
        let doc = galeed::json::canonical_text(&crate::roster::tests::said_by(&old, &me));
        logs.publications.push(galeed_roster::Publication::of(&me, block, 0, doc.as_bytes()));
    };
    let asked = |s: &mut Shell, logs: &galeed_roster::Logs| {
        s.roster.logs = Some(logs.clone());
        let words = painted(|ui| crate::window::desk::banners(ui, s));
        let head = t(Key::TenureRepublish).replace("{0}", "");
        words.into_iter().find_map(|w| w.strip_prefix(&head).map(str::to_string))
    };
    let join = |k: &[Key]| Some(k.iter().map(|k| t(*k)).collect::<Vec<_>>().join(t(Key::ListJoin)));
    assert_eq!(asked(&mut s, &logs), join(&[Key::GuildRoster, Key::GuildCardTitle, Key::GuildTabTerms]));
    again(60, galeed_roster::Kind::Roster, &mut logs);
    assert_eq!(asked(&mut s, &logs), join(&[Key::GuildCardTitle, Key::GuildTabTerms]), "victim: a guild told nothing is left once the roster is out, with its card and covenant still under the old address");
    again(61, galeed_roster::Kind::Guildcard, &mut logs);
    again(62, galeed_roster::Kind::Guildamanah, &mut logs);
    assert_eq!(asked(&mut s, &logs), None);
    let mut never = crate::roster::tests::moved_record(1);
    never.publications.truncate(2);
    never.declarations[0].to = me.clone();
    never.accessions[0].emitter = me.clone();
    assert_eq!(asked(&mut s, &never), join(&[Key::GuildRoster]), "a paper never published is not owed");
}
