use super::{ScrollState, SCROLL_SIZES};

#[test]
fn the_text_size_keys_stop_at_their_ends() {
    let mut st = ScrollState::default();
    assert!(st.at_smallest() && !st.at_largest());
    st.smaller();
    assert_eq!(st.font_size(), SCROLL_SIZES[0].size(), "at the smallest it stays");
    for _ in 0..SCROLL_SIZES.len() + 2 {
        st.larger();
    }
    assert!(st.at_largest() && !st.at_smallest());
    assert_eq!(st.font_size(), SCROLL_SIZES[SCROLL_SIZES.len() - 1].size(), "at the largest it stays");
    st.smaller();
    assert_eq!(st.font_size(), SCROLL_SIZES[SCROLL_SIZES.len() - 2].size());
}

const SINKS: [&str; 10] = ["foot_leave(", "foot_cancel(", "sheet_keys(", "sheet_keys_sides(", "::two(", "Confirm {", "cancel: ", "ScrollWords {", "sheet::leave(", "LEAVING"];

const OFF_A_DIALOG: [(&str, &str, &str); 11] = [
    ("about.rs", "Act::Close =>", "the update row's word"),
    ("desk_chat.rs", "keys::key(ui, t(Key::OldDataBack)", "a page's back key"),
    ("desk_doorcheck.rs", "keys::key(ui, t(Key::OldDataBack)", "a page's back key"),
    ("desk_referral.rs", "clear: t(", "the calendar's own key"),
    ("drive.rs", ".find(|d| d.text ==", "read off a frame"),
    ("gate.rs", "!locked_out && key::key(", "the lock page's own key"),
    ("mod.rs", "toasts.set_labels(", "a toast's words"),
    ("probes.rs", "at(&o,", "read off a frame"),
    ("update.rs", "key: Some((", "a row's key"),
    ("watch.rs", "states::banner(", "a banner's key"),
    ("wizard.rs", "Key::Wiz", "the wizard page's key row"),
];

fn rest_of_function<'a>(lines: &'a [&'a str], at: usize) -> &'a [&'a str] {
    let head = |l: &str| l.trim_start().trim_start_matches("pub").trim_start_matches("(super)").trim_start_matches("(crate)").trim_start().starts_with("fn ");
    let to = (at + 1..lines.len()).find(|i| head(lines[*i])).unwrap_or(lines.len());
    &lines[at + 1..to]
}

fn held_as(line: &str, word: &str) -> Option<String> {
    let line = line.trim();
    if let Some((name, _)) = line.split_once(".push(") {
        return Some(name.to_string());
    }
    let (names, values) = line.strip_prefix("let ")?.split_once('=')?;
    let names: Vec<&str> = names.trim().trim_start_matches('(').trim_end_matches(')').split(',').map(|n| n.trim().trim_start_matches("mut ")).collect();
    if names.len() == 1 {
        return Some(names[0].to_string());
    }
    let at = values.split(word).next()?.matches("t(").count().saturating_sub(1);
    names.get(at).map(|n| n.to_string())
}

fn names(line: &str, name: &str) -> bool {
    has(&line.replace(&format!("{name}::"), ""), name)
}

fn has(text: &str, name: &str) -> bool {
    text.split(|c: char| !c.is_alphanumeric() && c != '_').any(|w| w == name)
}

fn strays(file: &str, src: &str, leaving: &[String]) -> Vec<String> {
    let src = src.split("#[cfg(test)]\nmod tests {").next().unwrap_or_default();
    let lines: Vec<&str> = src.lines().collect();
    let taken = |l: &str| SINKS.iter().any(|s| l.contains(s));
    let mut out = Vec::new();
    for (i, l) in lines.iter().enumerate() {
        let Some(word) = leaving.iter().find(|k| has(l, k.trim_start_matches("Key::")) && l.contains(k.as_str())) else { continue };
        if taken(l) || OFF_A_DIALOG.iter().any(|(f, at, _)| *f == file && l.contains(at)) {
            continue;
        }
        let Some(name) = held_as(l, word) else {
            out.push(format!("{file}:{}: {}", i + 1, l.trim()));
            continue;
        };
        let uses: Vec<&&str> = rest_of_function(&lines, i).iter().filter(|u| names(u, &name) && ![".push(", ".len()", ".get("].iter().any(|x| u.contains(x))).collect();
        if uses.is_empty() || uses.iter().any(|u| !taken(u)) {
            out.push(format!("{file}:{}: {name} goes to {uses:?}", i + 1));
        }
    }
    out
}

fn leaving_words() -> Vec<String> {
    let said = |k: &crate::lang::Key| crate::lang::TABLE.iter().find(|(x, _, _)| x == k).map(|(_, zh, en)| (*zh, *en)).expect("a word");
    let own: Vec<(&str, &str)> = crate::window::own_parts::LEAVING.iter().map(said).collect();
    crate::lang::TABLE.iter().filter(|(_, zh, en)| own.iter().any(|(z, e)| z == zh || e == en)).map(|(k, _, _)| format!("Key::{k:?}")).collect()
}

#[test]
fn a_word_that_leaves_a_dialog_goes_nowhere_but_to_what_lays_it_at_the_left() {
    let leaving = leaving_words();
    let mut out = Vec::new();
    let mut seen = 0;
    for e in std::fs::read_dir(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/window")).expect("the window's sources").flatten() {
        let src = std::fs::read_to_string(e.path()).expect("read");
        seen += leaving.iter().map(|k| src.matches(k.as_str()).count()).sum::<usize>();
        out.extend(strays(&e.file_name().to_string_lossy(), &src, &leaving));
    }
    assert!(seen > 60, "the sources are read: {seen}");
    assert!(out.is_empty(), "victim: whoever looks for the way out of a dialog at its lower left: {out:#?}");
    for bad in ["fn a() {\n    key::key(ui, t(Key::CfBack), r, true);\n}", "fn a() {\n    let cancel = t(Key::CfBack);\n    key::key(ui, cancel, r, true);\n}", "fn a() {\n    let (go, back) = (t(Key::ReadNetSave), t(Key::ToastClose));\n    mine(ui, back);\n}"] {
        assert_eq!(strays("new.rs", bad, &leaving).len(), 1, "one more way to lay it by hand is found: {bad}");
    }
}

#[test]
fn whatever_takes_a_leaving_word_lays_it_apart_at_the_left() {
    use super::{confirm, scroll_preview, sheet_area, sheet_keys, Confirm, Role, ScrollState, ScrollWords};
    use crate::lang::{set, t, Key, Lang};
    use crate::window::{desk_frames::rules, Win};
    let _turn = crate::desk_port::bench::empty();
    type Lay<'a> = &'a dyn Fn(&egui::Context);
    for lang in [Lang::Zh, Lang::En] {
        set(lang);
        let (cancel, go) = (t(Key::CfBack), t(Key::ReadNetSave));
        let picked = |given: &str, right: &[(&str, Role, bool)], left: &[(&str, Role, bool)], ctx: &egui::Context| {
            let _ = Win::sheet_pick(ctx, "t83.pick", galeed_ui::tokens::SHEET_W, |ui, keys| {
                Win::sheet_head(ui, "t83", "");
                Win::sheet_keys_sides(keys, given, right, left);
            });
        };
        let ways: [(&str, Lay<'_>); 7] = [
            ("a confirm", &|ctx| { let _ = confirm(ctx, &Confirm { id: "t83.confirm", title: "t83", cancel, go, enabled: true, ..Default::default() }); }),
            ("a row of keys", &|ctx| { let _ = sheet_area(ctx, "t83.keys", 480.0, |ui| sheet_keys(ui, &[(Role::Primary, go, true), (Role::Secondary, cancel, true)])); }),
            ("two keys", &|ctx| { let _ = sheet_area(ctx, "t83.two", 480.0, |ui| crate::window::desk::two(ui, cancel, go, true)); }),
            ("a preview", &|ctx| scroll_preview(ctx, "t83.scroll", &mut ScrollState { open: true, ..Default::default() }, "t83", &ScrollWords { close: t(Key::ToastClose), smaller: "-", larger: "+" }, |_, _| {})),
            ("the cancel of a picked sheet", &|ctx| picked(cancel, &[(go, Role::Primary, true)], &[], ctx)),
            ("the left keys of a picked sheet", &|ctx| picked("", &[(go, Role::Primary, true)], &[(cancel, Role::Secondary, true)], ctx)),
            ("the right keys of a picked sheet", &|ctx| picked("", &[(go, Role::Primary, true), (cancel, Role::Secondary, true)], &[], ctx)),
        ];
        for (name, lay) in ways {
            let ctx = egui::Context::default();
            let _ = galeed_ui::skin::dress(&ctx);
            let mut out = None;
            for i in 0..40 {
                let raw = egui::RawInput { time: Some(f64::from(i) * 0.1), screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1080.0, 720.0))), ..Default::default() };
                out = Some(ctx.run_ui(raw, |ui| lay(&ui.ctx().clone())));
            }
            assert!(rules::leaving_keys_stand_apart_at_the_left(&ctx, &out.expect("painted")), "{name} {lang:?}: the rule reads this sheet");
        }
    }
    set(Lang::Zh);
}

#[test]
fn the_address_books_own_sheets_open_with_their_way_out_at_the_left() {
    use crate::addrbook::{Form, Mode};
    use crate::window::desk_frames::{rules, Painter};
    let (_turn, _data, _me) = crate::desk_port::bench::vault(&[0x65; 16], "judge");
    let ctx = egui::Context::default();
    let mut p = Painter::new(crate::shell::Shell::boot(galeed_ui::skin::dress(&ctx)));
    let at = "0x1111111111111111111111111111111111111111".to_string();
    let mut now = 0.0;
    for mode in [Mode::Add, Mode::Edit(at.clone()), Mode::Readdress(at.clone()), Mode::Delete(at.clone()), Mode::Party(at.clone())] {
        p.shell().desk.page = crate::state::Page::Tools;
        p.stand();
        p.shell().desk.book_form = Some(Form::of(mode.clone(), "a name"));
        let mut out = None;
        for _ in 0..30 {
            now += 0.1;
            out = Some(p.frame(&ctx, egui::RawInput { time: Some(now), screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 820.0))), ..Default::default() }));
        }
        assert!(rules::leaving_keys_stand_apart_at_the_left(&ctx, &out.expect("painted")), "{mode:?}: the sheet is open and read");
        p.shell().desk.book_form = None;
        for _ in 0..20 {
            now += 0.1;
            let _ = p.frame(&ctx, egui::RawInput { time: Some(now), screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 820.0))), ..Default::default() });
        }
    }
}

#[test]
fn the_cancel_of_a_confirm_and_of_a_sheet_of_four_keys_stands_alone_at_the_left() {
    use super::{confirm, sheet_area, sheet_keys, Confirm, Role};
    use crate::lang::{t, Key};
    use crate::window::desk_frames::rules;
    let _turn = crate::desk_port::bench::empty();
    crate::lang::set(crate::lang::Lang::Zh);
    let four = |ctx: &egui::Context| {
        sheet_area(ctx, "t65.four", 480.0, |ui| {
            let _ = sheet_keys(ui, &[(Role::Secondary, t(Key::MoveEntryOnly), true), (Role::Secondary, t(Key::CfBack), true), (Role::Commit, t(Key::SettingsRotateGo), true)]);
        });
    };
    let asked = |ctx: &egui::Context| {
        let _ = confirm(ctx, &Confirm { id: "t65.confirm", title: "上链", cancel: t(Key::CfBack), go: t(Key::U3SendGo), enabled: true, ..Default::default() });
    };
    let sheets: [(&str, &dyn Fn(&egui::Context), &[&str]); 2] = [("four", &four, &[t(Key::MoveEntryOnly), t(Key::SettingsRotateGo)]), ("confirm", &asked, &[t(Key::U3SendGo)])];
    for (name, paint, others) in sheets {
        let ctx = egui::Context::default();
        let _ = galeed_ui::skin::dress(&ctx);
        let mut out = None;
        for i in 0..40 {
            let raw = egui::RawInput { time: Some(f64::from(i) * 0.1), screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1080.0, 720.0))), ..Default::default() };
            out = Some(ctx.run_ui(raw, |ui| paint(&ui.ctx().clone())));
        }
        let out = out.expect("painted");
        assert!(rules::leaving_keys_stand_apart_at_the_left(&ctx, &out), "{name}: the rule reads this sheet");
        let (_, texts) = rules::read(&out);
        let at = |words: &str| texts.iter().rev().find(|(x, _)| x == words).map(|(_, r)| *r).unwrap_or_else(|| panic!("{name}: {words} is painted: {:?}", texts.iter().map(|x| &x.0).collect::<Vec<_>>()));
        let cancel = at(t(Key::CfBack));
        for o in others {
            assert!(at(o).min.x - cancel.max.x > 60.0, "{name}: {o} stands apart, at the right: {:?} from {cancel:?}", at(o));
        }
        assert!(cancel.min.x < 540.0 - 100.0, "{name}: the cancel key is at the left of the sheet: {cancel:?}");
    }
}

struct Foot {
    id: &'static str,
    width: f32,
    rest: &'static [&'static [crate::lang::Key]],
    leaving: &'static [crate::lang::Key],
    note: Option<crate::lang::Key>,
}

fn feet() -> Vec<Foot> {
    use crate::lang::Key::*;
    use galeed_ui::tokens::{SHEET_NARROW, SHEET_W, SHEET_WIDE};
    let f = |id, width, rest, leaving, note| Foot { id, width, rest, leaving, note };
    const CANCEL: &[crate::lang::Key] = &[CfBack];
    vec![
        f("bk-export", SHEET_NARROW, &[&[IdExportGroup, PickFolder]], CANCEL, Some(VaultBusy)),
        f("bk-restore", SHEET_NARROW, &[&[PinRecoverTitle, PickFile]], CANCEL, Some(PrimaryResealing)),
        f("bk-confirm", SHEET_W, &[&[DoReplace]], CANCEL, None),
        f("bk-new-pin", SHEET_NARROW, &[&[]], CANCEL, Some(PrimaryResealing)),
        f("bk-peek", SHEET_W, &[&[BackupPeekGo, PickFile], &[]], &[ToastClose], None),
        f("cli-pass-drop", SHEET_NARROW, &[&[V2DeleteGo]], CANCEL, None),
        f("chain-bridge", SHEET_WIDE, &[&[WalletWithdraw], &[BridgeDepositKey]], CANCEL, None),
        f("eth-send", SHEET_WIDE, &[&[SweepSend]], CANCEL, None),
        f("chain-add", SHEET_WIDE, &[&[WizardNext]], CANCEL, None),
        f("store-save", SHEET_W, &[&[ReadNetSave]], CANCEL, None),
        f("store-add", SHEET_W, &[&[StoreAddKey]], CANCEL, None),
        f("venue-carry", SHEET_WIDE, &[&[NeedToDraft]], CANCEL, None),
        f("gate-aside", SHEET_W, &[&[GateAsideGo]], CANCEL, None),
        f("id-new", SHEET_WIDE, &[&[IdDoGenerate], &[IdDoCopied, IdHideNewWords]], CANCEL, Some(VaultBusy)),
        f("id-new", SHEET_WIDE, &[&[IdDoConfirm]], &[CfBack, WizPrev], None),
        f("id-words", SHEET_NARROW, &[&[]], &[IdDoClose], None),
        f("id-switch", SHEET_W, &[&[]], &[ToastClose], None),
        f("id-delete-primary", SHEET_W, &[&[PrimaryGoSet], &[IdNewTitle]], &[IdDoClose], None),
        f("id-primary", SHEET_NARROW, &[&[PrimaryTitle, IdDoBackupGo]], CANCEL, Some(PrimaryResealing)),
        f("id-delete", SHEET_NARROW, &[&[IdDoDeleteGo]], CANCEL, Some(VaultBusy)),
        f("id-backup", SHEET_NARROW, &[&[IdDoBackupGo, PickFolder]], CANCEL, Some(VaultBusy)),
        f("id-name", SHEET_W, &[&[IdDoRenameGo]], CANCEL, None),
        f("id-pin", SHEET_NARROW, &[&[WizardNext], &[ChangePinTitle]], CANCEL, Some(VaultBusy)),
        f("pick-which", SHEET_W, &[&[PickFile, PickFolder]], CANCEL, None),
        f("send", SHEET_W, &[&[U3SendGo], &[U3Retry], &[U3Estimating]], CANCEL, Some(StageBroadcast)),
        f("bump", SHEET_W, &[&[U3ResendKey], &[U3BumpKey], &[U3BumpWaiting]], CANCEL, None),
        f("annotate", SHEET_W, &[&[U3AnnotateGo]], CANCEL, None),
        f("own-consent", SHEET_NARROW, &[&[ConsentGo]], CANCEL, None),
        f("chain-carry", SHEET_WIDE, &[&[WizardNext]], CANCEL, None),
        f("chain-carry", SHEET_WIDE, &[&[TenureContinue], &[]], &[ToastClose], None),
        f("chain-carry", SHEET_WIDE, &[&[WizardNext], &[CarryGo]], &[OldDataBack], None),
        f("audit-every", SHEET_W, &[&[DoSetAuditEvery]], CANCEL, None),
        f("cli-pass", SHEET_NARROW, &[&[CliPassAddGo], &[CliPassAddCopy]], CANCEL, None),
        f("cli-alone", SHEET_NARROW, &[&[DoCliAloneOn]], CANCEL, Some(VaultBusy)),
        f("data-folder", SHEET_W, &[&[DoOpenHome, PickFolder], &[DoMigrate, PickFolder], &[DoAdopt, PickFolder]], CANCEL, None),
        f("wiz-exit", SHEET_W, &[&[WizExitKeep]], &[WizExitGo], None),
        f("create-ledger", SHEET_W, &[&[WizGenesisTitle], &[WizGenesisGuild], &[WizGenesisVerifier]], CANCEL, None),
        f("book-form", SHEET_W, &[&[ReadNetSave, SetCoChange, V2DeleteGo], &[V2DeleteGo]], CANCEL, None),
        f("rotate.hand", super::NARROW, &[&[SettingsRotateGo, MoveEntryOnly]], CANCEL, Some(SettingsRotateNeedKey)),
        f("rotate.take", super::NARROW, &[&[MoveAccede, MoveRequestExport, MoveCertificateImport]], CANCEL, None),
        f("leave", super::NARROW, &[&[ReadNetSave, LeaveDiscard]], CANCEL, None),
        f("token.detail", super::NARROW, &[&[TokenDecimalsEdit, TokenRemoveAsk]], &[ToastClose], None),
        f("archive", super::NARROW, &[&[SettingsArchiveExport], &[SettingsArchiveRestore], &[SettingsArchiveAdopt], &[SettingsHandOver], &[SettingsTakeOver]], CANCEL, None),
        f("guild.join", super::NARROW, &[&[GuildConfirm]], &[OldDataBack], None),
        f("send.seats", super::NARROW, &[&[ResignSend], &[ExitNoteSend], &[SubsInviteGo], &[WizardNext], &[WizFinish], &[ReadNetAdd]], CANCEL, None),
        f("confirm", super::NARROW, &[&[StudioPublishGo], &[DeskBlockedConfirmGo], &[CompanyTimeAnyway], &[RouterDeploy], &[StampBatchGo], &[RosterAdoptGo], &[ArchiveDestroyGo], &[RetrieveClashGo]], CANCEL, None),
    ]
}

#[test]
fn every_dialogs_leaving_keys_stand_apart_at_the_left_in_both_languages() {
    use crate::lang::{set, t, Lang};
    use crate::window::desk_frames::rules;
    use galeed_ui::sheet;
    let _turn = crate::desk_port::bench::empty();
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/window");
    let mut named: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    for e in std::fs::read_dir(&dir).expect("the window's sources").flatten() {
        let src = std::fs::read_to_string(e.path()).expect("read");
        named.extend(src.split("sheet::Spec::new(\"").skip(1).filter_map(|x| x.split_once('"').map(|(id, _)| id.to_string())));
    }
    let feet = feet();
    let missed: Vec<&String> = named.iter().filter(|id| !feet.iter().any(|f| f.id == id.as_str())).collect();
    assert!(named.len() >= 30 && missed.is_empty(), "every dialog is passed through: {missed:?} of {}", named.len());
    let mut wide = Vec::new();
    for lang in [Lang::Zh, Lang::En] {
        set(lang);
        for f in &feet {
            for (n, rest) in f.rest.iter().enumerate() {
                for note in [None, f.note].into_iter().take(1 + usize::from(f.note.is_some())) {
                    let ctx = egui::Context::default();
                    let _ = galeed_ui::skin::dress(&ctx);
                    let id = format!("{}.{n}", f.id);
                    let leaving: Vec<(crate::lang::Key, bool)> = f.leaving.iter().map(|k| (*k, true)).collect();
                    let mut out = None;
                    for i in 0..14 {
                        let raw = egui::RawInput { time: Some(f64::from(i) * 0.2), screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1080.0, 720.0))), ..Default::default() };
                        out = Some(ctx.run_ui(raw, |ui| {
                            let _ = sheet::show(
                                &ui.ctx().clone(),
                                sheet::Spec::new(&id, f.width),
                                &mut (),
                                |ui, _| sheet::title(ui, f.id, ""),
                                |ui, _| {
                                    for k in *rest {
                                        let _ = super::keys::key(ui, t(*k), super::Role::Secondary, true);
                                    }
                                    for (k, on) in &leaving {
                                        let _ = sheet::leave(ui, t(*k), *on);
                                    }
                                    if let Some(w) = note {
                                        sheet::foot_note(ui, t(w));
                                    }
                                },
                            );
                        }));
                    }
                    let out = out.expect("painted");
                    assert!(rules::leaving_keys_stand_apart_at_the_left(&ctx, &out) || f.leaving.is_empty(), "{} {lang:?}: the rule reads this sheet", f.id);
                    let (_, texts) = rules::read(&out);
                    for k in rest.iter().chain(f.leaving) {
                        assert!(texts.iter().any(|(x, _)| x == t(*k)), "{} {lang:?}: {} is painted whole: {:?}", f.id, t(*k), texts.iter().map(|x| &x.0).collect::<Vec<_>>());
                    }
                    let card = galeed_ui::probe::sheets(&ctx).into_iter().last().map(|x| x.card).expect("the sheet is drawn");
                    let past: Vec<_> = texts.iter().filter(|(_, r)| r.max.x > card.max.x - galeed_ui::tokens::SHEET_SIDE + 1.0 || r.min.x < card.min.x + galeed_ui::tokens::SHEET_SIDE - 1.0).collect();
                    assert!(past.is_empty(), "{} {lang:?}: inside the card {card:?}: {past:?}", f.id);
                    if card.width() > f.width + 0.5 {
                        wide.push(format!("{} {lang:?} {n}: {} -> {}", f.id, f.width, card.width()));
                    }
                }
            }
        }
    }
    set(Lang::Zh);
    println!("widened: {wide:#?}");
}

#[test]
fn the_hint_beside_the_cancel_key_stands_apart_from_the_keys_at_the_right() {
    use super::{sheet_area, sheet_foot_note, sheet_keys, Role};
    use crate::lang::{t, Key, Lang};
    let _turn = crate::desk_port::bench::empty();
    let filling = "i ".repeat(120).trim_end().to_string();
    for (lang, fills) in [(Lang::Zh, false), (Lang::En, false), (Lang::En, true)] {
        crate::lang::set(lang);
        let said = if fills { filling.clone() } else { t(Key::SettingsRotateNeedKey).to_string() };
        let ctx = egui::Context::default();
        let _ = galeed_ui::skin::dress(&ctx);
        let mut out = None;
        for i in 0..40 {
            let raw = egui::RawInput { time: Some(f64::from(i) * 0.1), screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1080.0, 720.0))), ..Default::default() };
            out = Some(ctx.run_ui(raw, |ui| {
                sheet_area(&ui.ctx().clone(), "t78", crate::window::desk::dims::PASSCODE_CARD_WIDTH, |ui| {
                    sheet_foot_note(ui, &said);
                    let _ = sheet_keys(ui, &[(Role::Secondary, t(Key::MoveEntryOnly), false), (Role::Secondary, t(Key::CfBack), true), (Role::Commit, t(Key::SettingsRotateGo), false)]);
                })
            }));
        }
        let (_, texts) = crate::window::desk_frames::rules::read(&out.expect("painted"));
        let at = |words: &str| texts.iter().rev().find(|(x, _)| x == words).map(|(_, r)| *r).unwrap_or_else(|| panic!("{lang:?}: {words} is painted: {:?}", texts.iter().map(|x| &x.0).collect::<Vec<_>>()));
        let (cancel, hint, entry) = (at(t(Key::CfBack)), at(&said), at(t(Key::MoveEntryOnly)));
        let pad = galeed_ui::tokens::KEY_PAD_X;
        let (left, right) = (hint.min.x - (cancel.max.x + pad), entry.min.x - pad - hint.max.x);
        assert!(left >= galeed_ui::sheet::LEAVE_APART && right >= galeed_ui::sheet::LEAVE_APART, "{lang:?} {fills}: {left} from the cancel key, {right} from the keys at the right");
        assert!(fills || (hint.center().y - cancel.center().y).abs() < 2.0, "{lang:?}: on one line");
    }
}

#[test]
fn a_step_done_and_a_step_failed_are_named_like_the_one_running() {
    use super::{stage_line, Stage, StageState};
    let _turn = crate::desk_port::bench::empty();
    crate::lang::set(crate::lang::Lang::En);
    for steps in [&crate::publish::ROTATE_STEPS[..], &crate::publish::GUILD_STEPS[..], &crate::publish::VERIFIER_STEPS[..]] {
        for failed in 0..steps.len() {
            let stages: Vec<Stage> = steps.iter().enumerate().map(|(i, k)| Stage { name: crate::lang::t(*k).to_string(), state: if i < failed { StageState::Done } else if i == failed { StageState::Failed } else { StageState::Waiting }, count: String::new() }).collect();
            let ctx = egui::Context::default();
            let _ = galeed_ui::skin::dress(&ctx);
            let width = crate::window::desk::dims::PASSCODE_CARD_WIDTH;
            let mut out = None;
            for i in 0..3 {
                let raw = egui::RawInput { time: Some(f64::from(i) * 0.1), screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, 400.0))), ..Default::default() };
                out = Some(ctx.run_ui(raw, |ui| stage_line(ui, &stages)));
            }
            let (_, texts) = crate::window::desk_frames::rules::read(&out.expect("painted"));
            for (i, s) in stages.iter().enumerate() {
                let here: Vec<&egui::Rect> = texts.iter().filter(|(x, _)| *x == s.name).map(|(_, r)| r).collect();
                assert_eq!(here.len(), usize::from(i <= failed), "victim: whoever's key change stopped, shown a cross and not which step: {} of {:?}", s.name, texts.iter().map(|x| &x.0).collect::<Vec<_>>());
                assert!(here.iter().all(|r| r.max.x <= width && r.height() < 30.0), "{}: whole, on its own line where it does not fit", s.name);
            }
        }
    }
}
