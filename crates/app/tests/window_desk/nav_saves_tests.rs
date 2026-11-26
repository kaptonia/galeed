use crate::roster::{Draft, Judge};
use crate::state::{Shell, SEATS};

fn judge(addr: &str) -> Judge {
    Judge { addr: addr.to_string(), since: String::new(), carried: Vec::new() }
}

fn addrs(d: &Option<Draft>) -> Vec<String> {
    d.as_ref().map(|d| d.judges.iter().map(|j| j.addr.clone()).collect()).unwrap_or_default()
}

const A: &str = "0x00000000000000000000000000000000000000a1";
const B: &str = "0x00000000000000000000000000000000000000b2";
const C: &str = "0x00000000000000000000000000000000000000c3";

fn guild() -> (std::sync::MutexGuard<'static, ()>, Shell, String) {
    let (turn, d, me) = crate::desk_port::bench::vault(&[0x41u8; 16], galeed::literals::SEAT_GUILD);
    let mut base = Draft::default();
    base.judges.push(judge(A));
    base.write(&d, &me).expect("the draft is saved");
    let mut s = Shell::new(d);
    s.seat = SEATS[1];
    s.seat_key = Some(me.clone());
    s.roster.draft = Draft::read(&s.data, &me);
    s.roster_kept = s.roster.draft.clone();
    (turn, s, me)
}

fn elsewhere(s: &Shell, me: &str, judges: &[&str]) {
    let mut d = Draft::default();
    d.judges = judges.iter().map(|a| judge(a)).collect();
    d.write(&s.data, me).expect("the other writer saves");
}

#[test]
fn n4_neither_changed_saves_as_it_was() {
    let (_turn, mut s, me) = guild();
    assert!(s.save_draft_here().is_ok());
    assert_eq!(addrs(&Draft::read(&s.data, &me)), vec![A.to_string()]);
}

#[test]
fn n4_changed_in_hand_saves_the_hand() {
    let (_turn, mut s, me) = guild();
    s.roster.draft.as_mut().unwrap().judges.push(judge(B));
    assert!(s.save_draft_here().is_ok());
    assert_eq!(addrs(&Draft::read(&s.data, &me)), vec![A.to_string(), B.to_string()]);
}

#[test]
fn n4_changed_on_disk_alone_is_followed() {
    let (_turn, mut s, me) = guild();
    elsewhere(&s, &me, &[A, C]);
    s.follow_roster_disk();
    assert_eq!(addrs(&s.roster.draft), vec![A.to_string(), C.to_string()], "the page takes the disk's");
    assert!(!s.roster.disk_moved);
    assert!(s.save_draft_here().is_ok());
    assert_eq!(addrs(&Draft::read(&s.data, &me)), vec![A.to_string(), C.to_string()], "the door's change stays");
}

#[test]
fn n4_changed_in_both_is_refused_and_kept_apart() {
    let (_turn, mut s, me) = guild();
    s.roster.draft.as_mut().unwrap().judges.push(judge(B));
    elsewhere(&s, &me, &[A, C]);
    let refused = s.save_draft_here().expect_err("refused");
    assert_eq!(refused.name(), crate::roster::R_DRAFT_MOVED);
    assert_eq!(refused.name(), "roster.draft-moved");
    assert_eq!(crate::desk_fault::Fault::of(refused.name()).human(), "名册草稿已在别处改过,未保存;手里的改动还在,可重读盘上那份");
    assert_eq!(addrs(&s.roster.draft), vec![A.to_string(), B.to_string()], "the hand's change stays");
    assert_eq!(addrs(&Draft::read(&s.data, &me)), vec![A.to_string(), C.to_string()], "the disk is not written over");
    assert!(s.roster.disk_moved, "said on the page");
    s.reread_roster_draft();
    assert_eq!(addrs(&s.roster.draft), addrs(&Draft::read(&s.data, &me)), "reread: the hand is the disk's");
    assert!(!s.roster.disk_moved);
}

#[test]
fn a_hand_left_empty_takes_the_disk_whatever_copy_was_kept() {
    let (mut hand, mut kept) = (None::<u8>, Some(1));
    assert!(!super::follow_disk(&mut hand, &mut kept, Some(1)));
    assert_eq!((hand, kept), (Some(1), Some(1)));
    let (mut hand, mut kept) = (Some(2), Some(1));
    assert!(!super::follow_disk(&mut hand, &mut kept, Some(1)), "changes in hand, the disk unmoved: kept");
    assert_eq!(hand, Some(2));
    assert!(super::follow_disk(&mut hand, &mut kept, Some(3)), "changes in hand, the disk moved: said");
    assert_eq!(hand, Some(2));
    let (_turn, mut s, _me) = guild();
    s.roster.draft = None;
    s.follow_roster_disk();
    assert_eq!(addrs(&s.roster.draft), vec![A.to_string()], "a draft dropped from the hand alone is read back from the disk");
    assert!(!s.roster.disk_moved);
}
