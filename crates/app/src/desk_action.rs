use crate::lang::Key;
use crate::actions::Refusal;
use crate::exit::{Act, Exit};
use crate::state::Shell;
#[cfg(test)]
use crate::state::Gate;
use crate::desk_task::{Kind, Read};
use crate::work::{DeskJob, Job, Reading, Signing};

pub const R_UNREADABLE: &str = "picked-unreadable";

pub fn read_picked(path: &str) -> Result<Vec<u8>, Refusal> {
    std::fs::read(path.trim()).map_err(|_| Refusal::named(R_UNREADABLE.into()))
}

pub type ReadBody = Box<dyn FnOnce() -> crate::work::Apply + Send + 'static>;


crate::cover::named! {
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Run {
    Stamps,
    Wallet,
}
}

pub enum RunItems {
    Stamps(Vec<crate::seat_desk::Stampable>),
    Wallet(Vec<(String, bool)>),
}

pub enum RunItem {
    Stamp(crate::seat_desk::Stampable),
    Wallet(String, bool),
}

crate::cover::named! {
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportHow {
    Archive,
}
}


crate::cover::named! {
pub enum Action {
    RotateVerifier { to: String, steps: Option<crate::work::Steps> },

    Sign { what: Signing, key: Option<crate::work::KeyId>, batched: bool },
    Desk { what: DeskJob },

    LongRead(Reading),
    Read { key: Read, pressed: bool, run: ReadBody },
    ReadAgain { key: Read, run: ReadBody },
    Export { how: ExportHow, run: ReadBody },
    HandOver { run: ReadBody },

    StartRun(RunItems),
    TakeNext(Run),
    MissItem,
    CheckRuns,

    Retrieve { from: String, replace: bool },
    SaveRegistry,
    WriteEndpoints(galeed::json::Value),

    Record(Record),

    Rescan,
    ForgetChecked,
    AuditTick,
    ReloadNotices,
}
}

pub enum Applied {
    Started(Kind),
    NotStarted,
    Refused(Refusal),
    Done,
    Next(RunItem),
    Recorded(Recorded),
    Idle,
}

impl Applied {
    pub fn started(&self) -> bool {
        matches!(self, Applied::Started(_))
    }
}

impl Action {
    pub fn act(&self) -> Option<Act> {
        match self {
            Action::Record(r) => r.act(),
            Action::RotateVerifier { .. } => Some(Act::Succeed),
            Action::Sign { what, .. } => Some(what.act()),
            Action::Desk { what } => Some(what.act()),
            Action::LongRead(Reading::Profiles { .. }) => Some(Act::ReadProfiles),
            Action::LongRead(Reading::Door(_)) => Some(Act::DoorCheck),
            Action::Export { how: ExportHow::Archive, .. } => Some(Act::Archive),
            Action::HandOver { .. } => Some(Act::HandOver),
            | Action::Read { .. }
            | Action::ReadAgain { .. }
            | Action::StartRun(_)
            | Action::TakeNext(_)
            | Action::MissItem
            | Action::CheckRuns
            | Action::Rescan
            | Action::ReloadNotices
            | Action::ForgetChecked
            | Action::AuditTick
            | Action::Retrieve { .. }
            | Action::SaveRegistry
            | Action::WriteEndpoints(_) => None,
        }
    }

    pub fn exit(&self) -> Option<Exit> {
        self.act().and_then(Act::exit)
    }

    pub fn needs_key(&self) -> bool {
        match self {
            Action::Record(_) => false,
            Action::Sign { .. } | Action::Desk { .. } | Action::RotateVerifier { .. } => true,
            Action::Read { key, .. } => key.signs(),
            | Action::LongRead(_)
            | Action::ReadAgain { .. }
            | Action::Export { .. }
            | Action::HandOver { .. }
            | Action::StartRun(_)
            | Action::TakeNext(_)
            | Action::MissItem
            | Action::CheckRuns
            | Action::Rescan
            | Action::ReloadNotices
            | Action::ForgetChecked
            | Action::AuditTick
            | Action::Retrieve { .. }
            | Action::SaveRegistry
            | Action::WriteEndpoints(_) => false,
        }
    }

    pub fn pin_asked(&self) -> bool {
        match self {
            Action::Record(_) => false,
            | Action::RotateVerifier { .. }
            | Action::Sign { .. }
            | Action::Desk { .. }
            | Action::LongRead(_)
            | Action::Read { .. }
            | Action::ReadAgain { .. }
            | Action::Export { .. }
            | Action::HandOver { .. }
            | Action::StartRun(_)
            | Action::TakeNext(_)
            | Action::MissItem
            | Action::CheckRuns
            | Action::Rescan
            | Action::ReloadNotices
            | Action::ForgetChecked
            | Action::AuditTick
            | Action::Retrieve { .. }
            | Action::SaveRegistry
            | Action::WriteEndpoints(_) => false,
        }
    }

    pub fn halts_when_locked(&self) -> bool {
        match self {
            Action::Record(_) => false,
            Action::Rescan | Action::StartRun(_) => true,
            | Action::RotateVerifier { .. }
            | Action::Sign { .. }
            | Action::Desk { .. }
            | Action::LongRead(_)
            | Action::Read { .. }
            | Action::ReadAgain { .. }
            | Action::Export { .. }
            | Action::HandOver { .. }
            | Action::TakeNext(_)
            | Action::MissItem
            | Action::CheckRuns
            | Action::ReloadNotices
            | Action::ForgetChecked
            | Action::AuditTick
            | Action::Retrieve { .. }
            | Action::SaveRegistry
            | Action::WriteEndpoints(_) => false,
        }
    }

    pub fn reads_only(&self) -> bool {
        match self {
            Action::Record(_) => false,
            Action::Read { key, .. } => !key.lands_ledger() && !key.signs(),
            Action::LongRead(_) | Action::ReadAgain { .. } | Action::ReloadNotices | Action::CheckRuns | Action::AuditTick => true,
            | Action::RotateVerifier { .. }
            | Action::Sign { .. }
            | Action::Desk { .. }
            | Action::Export { .. }
            | Action::HandOver { .. }
            | Action::StartRun(_)
            | Action::TakeNext(_)
            | Action::MissItem
            | Action::Rescan
            | Action::ForgetChecked
            | Action::Retrieve { .. }
            | Action::SaveRegistry
            | Action::WriteEndpoints(_) => false,
        }
    }

    pub fn reads_old_data(&self) -> bool {
        match self {
            Action::Record(_) => false,
            Action::Read { key, .. } => !key.lands_ledger() && !key.signs(),
            Action::ReadAgain { .. } | Action::ReloadNotices | Action::CheckRuns | Action::AuditTick => true,
            | Action::RotateVerifier { .. }
            | Action::Sign { .. }
            | Action::Desk { .. }
            | Action::LongRead(_)
            | Action::Export { .. }
            | Action::HandOver { .. }
            | Action::StartRun(_)
            | Action::TakeNext(_)
            | Action::MissItem
            | Action::Rescan
            | Action::ForgetChecked
            | Action::Retrieve { .. }
            | Action::SaveRegistry
            | Action::WriteEndpoints(_) => false,
        }
    }

    pub fn writes_home(&self) -> bool {
        self.writes_ledger() || matches!(self, Action::SaveRegistry | Action::WriteEndpoints(_) | Action::HandOver { .. }) || matches!(self, Action::Read { key, .. } if key.signs())
    }

    fn signs_out(&self) -> bool {
        matches!(self, Action::Sign { what, .. } if what.effect().writes()) || matches!(self, Action::Read { key, .. } if key.signs())
    }

    pub fn takes_pen(&self) -> bool {
        matches!(self, Action::Record(Record::TakeOver { .. } | Record::ReceiveAccount { .. })) || matches!(self, Action::Read { key, .. } if key.lands_ledger())
    }

    pub fn writes_ledger(&self) -> bool {
        match self {
            Action::Record(r) => r.writes_ledger(),
            Action::Sign { what, .. } => signing_writes_ledger(what),
            Action::RotateVerifier { .. } | Action::Retrieve { .. } => true,
            Action::Read { key, .. } => key.lands_ledger(),
            | Action::Desk { .. }
            | Action::LongRead(_)
            | Action::ReadAgain { .. }
            | Action::Export { .. }
            | Action::HandOver { .. }
            | Action::StartRun(_)
            | Action::TakeNext(_)
            | Action::MissItem
            | Action::CheckRuns
            | Action::Rescan
            | Action::ReloadNotices
            | Action::ForgetChecked
            | Action::AuditTick
            | Action::SaveRegistry
            | Action::WriteEndpoints(_) => false,
        }
    }

    pub fn verb(&self) -> crate::cover::Verb {
        let name = match self {
            Action::Sign { what, .. } => format!("Sign.{}", what.name()),
            Action::Desk { what } => format!("Desk.{}", what.name()),
            Action::LongRead(r) => format!("LongRead.{}", r.name()),
            Action::Read { key, .. } | Action::ReadAgain { key, .. } => format!("Read.{key:?}"),
            Action::Export { how, .. } => format!("Export.{}", how.name()),
            Action::StartRun(items) => format!(
                "StartRun.{}",
                match items {
                    RunItems::Stamps(_) => Run::Stamps.name(),
                    RunItems::Wallet(_) => Run::Wallet.name(),
                }
            ),
            Action::Record(r) => format!("Record.{}", r.name()),
            other => other.name().to_string(),
        };
        crate::cover::of_desk(&name)
    }
}

fn signing_writes_ledger(s: &Signing) -> bool {
    match s {
        Signing::Annotate { .. }
        | Signing::MintAmanah { .. }
        | Signing::ExitNote { .. }
        | Signing::ResignSeat { .. }
        | Signing::RuleSeat { .. }
        | Signing::RotateKey { .. }
        | Signing::WriteSuccession { .. }
        | Signing::DispatchEntry { .. }
        | Signing::JoinGuild { .. }
        | Signing::LeaveGuild { .. }
        | Signing::ReferralDeclare { .. }
        | Signing::ReferralClient { .. } => true,
        Signing::Anchor { .. }
        | Signing::Doc { .. }
        | Signing::Register { .. }
        | Signing::DocRepublish { .. }
        | Signing::AcceptSeat { .. }
        | Signing::SetStatus { .. }
        | Signing::AdvanceSeat { .. }
        | Signing::SetPayout { .. }
        | Signing::Withdraw { .. }
        | Signing::SplitRelease { .. }
        | Signing::SignNote { .. }
        | Signing::RosterPublish { .. }
        | Signing::RosterStatus { .. }
        | Signing::CovenantPublish { .. }
        | Signing::CardPublish { .. }
        | Signing::ReferralPublish { .. }
        | Signing::ReferralClientPublish { .. }
        | Signing::DuesPublish { .. }
        | Signing::BindKey { .. }
        | Signing::OpenSealed { .. }
        | Signing::ClearDelegation { .. }
        | Signing::RouterDeploy { .. }
        | Signing::Sweep { .. }
        | Signing::Succeed { .. }
        | Signing::Accede { .. }
        | Signing::Request { .. }
        | Signing::Engage { .. }
        | Signing::CompanyExecute { .. }
        | Signing::ComplaintAnchor { .. }
        | Signing::ReportSend { .. }
        | Signing::Resend { .. }
        | Signing::Bridge { .. }
        | Signing::BridgeNext { .. }
        | Signing::EthSend { .. } => false,
    }
}



pub fn held_back(s: &Shell, a: &Action) -> Option<Refusal> {
    if !a.reads_only() && s.rekeying {
        return Some(Refusal::Busy);
    }
    if !a.reads_old_data() && s.reading_old {
        return Some(Refusal::named(R_READING_OLD_DATA.to_string()));
    }
    if a.signs_out() {
        if let Some(r) = crate::audit::write_blocked(s.audit.report.as_ref()) {
            return Some(r);
        }
    }
    if (a.needs_key() || a.halts_when_locked()) && s.locked() {
        return Some(Refusal::ScreenLocked);
    }
    if a.writes_home() {
        if s.mark_moved() {
            return pen_held(crate::state::GREY_NO_PEN, a);
        }
        if let Some(why) = s.pen_grey() {
            let holder = holder_said(match &s.pen_elsewhere {
                Some(crate::state::Writer::Window(h)) if why == crate::state::GREY_OTHER_WINDOW && !h.trim().is_empty() => Some(h.trim().to_string()),
                _ => None,
            });
            return pen_held(why, a).map(|r| holder.map_or(r, |h| Refusal::named(crate::lang::with_detail(why, h))));
        }
    }
    None
}

fn holder_said(holder: Option<String>) -> Option<String> {
    holder
}


pub fn pen_held(why: &'static str, a: &Action) -> Option<Refusal> {
    if !a.writes_home() || (a.takes_pen() && ![crate::state::GREY_OTHER_WINDOW, crate::state::GREY_PEN_LOOKING].contains(&why)) {
        return None;
    }
    Some(Refusal::named(why.to_string()))
}

pub const R_READING_OLD_DATA: &str = "reading-old-data";

pub fn apply(s: &mut Shell, ctx: Option<&dyn crate::work::Window>, a: Action) -> Applied {
    let batched = matches!(a, Action::Sign { batched: true, .. });
    let got = apply_one(s, ctx, a);
    if batched && !got.started() {
        s.batch.failed = true;
        s.batch.unsent += 1;
    }
    got
}

fn apply_one(s: &mut Shell, ctx: Option<&dyn crate::work::Window>, a: Action) -> Applied {
    if let Action::TakeNext(run) = &a {
        let queued = match run {
            Run::Stamps => !s.stamp_queue.is_empty(),
            Run::Wallet => !s.wallet_queue.is_empty(),
        };
        if !queued || s.worker.busy() {
            return Applied::Idle;
        }
    }
    if !a.reads_only() {
        crate::kept::forget();
    }
    if let Some(r) = held_back(s, &a) {
        let broken = matches!(&a, Action::Sign { what, .. } if what.effect().writes()) && crate::audit::write_blocked(s.audit.report.as_ref()).is_some();
        crate::desk_trace::mark(if broken { galeed::marks::Feature::J13 } else { galeed::marks::Feature::H1 });
        if matches!(a, Action::Record(_)) {
        } else if s.locked() && a.act().is_some() && !a.needs_key() {
            s.gate_fail(r.clone());
        } else {
            s.fail(r.clone());
        }
        return Applied::Refused(r);
    }
    let signer = if a.needs_key() && matches!(a, Action::Sign { .. } | Action::Desk { .. }) {
        match s.signer() {
            Some(w) => Some(w),
            None => {
                s.fail(Refusal::ScreenLocked);
                return Applied::Refused(Refusal::ScreenLocked);
            }
        }
    } else {
        None
    };
    let now = crate::deskcore::now();
    let data = s.data.clone();
    match a {
        Action::Record(r) => {
            let (wrote, tokens) = (crate::verifier_books::after_record(r.name()), matches!(r.name(), "AddToken" | "SetTokenDecimals" | "RemoveToken"));
            let got = Applied::Recorded(r.run(s, now));
            crate::kept::forget();
            s.probe_now.set(true);
            s.read_verifier(wrote);
            if tokens {
                s.reread_tokens();
                s.tokens_unread = crate::tokens::table_unread(&s.data);
            }
            got
        }
        Action::RotateVerifier { to, steps } => match s.rotate_verifier(&to, steps) {
            Ok(job) => start(s, ctx, job, None),
            Err(r) => refuse(s, r),
        },
        Action::Sign { what, key, batched } => {
            let Some(signer) = signer else { return refuse(s, Refusal::ScreenLocked) };
            s.refusal = None;
            let key = if batched { s.batch.key.or(key) } else { key };
            let got = start(s, ctx, Job::Signed { data, signer, what }, Some(key));
            if batched && got.started() {
                s.batch.key = key;
                s.batch.own = true;
            }
            got
        }
        Action::Desk { what } => {
            let Some(signer) = signer else { return refuse(s, Refusal::ScreenLocked) };
            s.refusal = None;
            start(s, ctx, Job::Desk { data, signer, what }, None)
        }
        Action::LongRead(r) => start(s, ctx, Job::Read(r), None),
        Action::Read { key, pressed, run } => {
            if !key.starts_now(pressed, s.seat == crate::state::SEATS[1], || s.account().is_some_and(|g| crate::guildaudit::auto(&s.data, &g))) {
                return Applied::NotStarted;
            }
            if s.read_async(ctx, pressed, key, run) {
                Applied::Started(Kind::Read(key))
            } else {
                Applied::NotStarted
            }
        }
        Action::ReadAgain { key, run } => {
            let run = s.as_seat(run);
            if s.reader.spawn(ctx, key, false, true, run) {
                Applied::Started(Kind::Read(key))
            } else {
                Applied::NotStarted
            }
        }
        Action::Export { how, run } => {
            let key = Read::ArchiveExport;
            let _ = how;
            s.read_async(ctx, true, key, run);
            Applied::Started(Kind::Read(key))
        }
        Action::HandOver { run } => {
            s.read_async(ctx, true, Read::HandOver, run);
            Applied::Started(Kind::Read(Read::HandOver))
        }
        Action::StartRun(items) => {
            s.batch = crate::state::Batch::default();
            match items {
                RunItems::Stamps(x) => s.stamp_queue = x,
                RunItems::Wallet(x) => s.wallet_queue = x,
            }
            Applied::Done
        }
        Action::TakeNext(run) => {
            let item = match run {
                Run::Stamps => (!s.stamp_queue.is_empty()).then(|| RunItem::Stamp(s.stamp_queue.remove(0))),
                Run::Wallet => (!s.wallet_queue.is_empty()).then(|| {
                    let (k, w) = s.wallet_queue.remove(0);
                    RunItem::Wallet(k, w)
                }),
            };
            item.map_or(Applied::Idle, Applied::Next)
        }
        Action::MissItem => {
            s.batch.failed = true;
            s.batch.unsent += 1;
            Applied::Done
        }
        Action::CheckRuns => check_runs(s),
        Action::Rescan => {
            s.audit.last = 0;
            s.audit_tick(now, ctx.map(|c| c.handle()));
            Applied::Done
        }
        Action::ForgetChecked => {
            let Some(addr) = s.account() else { return refuse(s, Refusal::named(R_NO_MATERIAL.to_string())) };
            match crate::checked::forget(&s.data, &addr) {
                Ok(()) => {
                    s.audit.checked = Some((s.audit.last, 0));
                    Applied::Done
                }
                Err(why) => refuse(s, Refusal::named(why)),
            }
        }
        Action::AuditTick => {
            s.audit_tick(now, ctx.map(|c| c.handle()));
            Applied::Done
        }
        Action::Retrieve { from, replace } => {
            s.retrieve(&from, replace, now);
            Applied::Done
        }
        Action::SaveRegistry => {
            s.save_registry();
            Applied::Done
        }
        Action::WriteEndpoints(table) => {
            let got = s.write_endpoints(&table).map_err(Refusal::named);
            done_or(s, got)
        }
        Action::ReloadNotices => {
            reload_notices(s);
            Applied::Done
        }
    }
}

pub const R_NO_MATERIAL: &str = "no-key";

fn refuse(s: &mut Shell, r: Refusal) -> Applied {
    s.fail(r.clone());
    Applied::Refused(r)
}

fn done_or(s: &mut Shell, got: Result<(), Refusal>) -> Applied {
    match got {
        Ok(()) => Applied::Done,
        Err(r) => refuse(s, r),
    }
}

fn start(s: &mut Shell, ctx: Option<&dyn crate::work::Window>, job: Job, press: Option<Option<crate::work::KeyId>>) -> Applied {
    let kind = job.kind();
    let none = crate::work::NoWindow;
    let held = crate::work::of(&s.reader.ctx);
    let ctx: &dyn crate::work::Window = ctx.or(held).unwrap_or(&none);
    let key = press.unwrap_or_else(|| ctx.claim_press());
    if s.worker.start_for(ctx, job, key) {
        Applied::Started(kind)
    } else {
        Applied::NotStarted
    }
}

fn check_runs(s: &mut Shell) -> Applied {
    if s.worker.busy() {
        return Applied::Idle;
    }
    let left = s.stamp_queue.len() + s.wallet_queue.len();
    if !(s.batch.failed || (s.locked() && left > 0)) {
        return Applied::Idle;
    }
    let unsent = left + s.batch.unsent;
    if s.wallet_run == crate::state::WalletRun::Running {
        s.wallet_run = crate::state::WalletRun::Ended;
    }
    s.stamp_queue.clear();
    s.wallet_queue.clear();
    s.batch = crate::state::Batch::default();
    if unsent > 0 {
        s.toast.say(crate::lang::fill1(Key::BatchStopped, &(unsent).to_string()));
    }
    Applied::Done
}

fn reload_notices(s: &mut Shell) {
    let Some(addr) = s.account() else {
        s.notified = None;
        return;
    };
    match crate::notify::Book::read(&s.data, &addr) {
        Some(b) => {
            s.notified = Some(b);
            s.notify_status.clear();
            s.send_failed.clear();
            s.book_unread = false;
        }
        None => {
            s.notified = Some(crate::notify::Book::default());
            s.notify_status = crate::lang::t(Key::AlertsBookUnreadable).to_string();
            s.send_failed.clear();
            s.book_unread = true;
        }
    }
}

pub fn read(s: &mut Shell, ctx: Option<&dyn crate::work::Window>, pressed: bool, key: Read, run: impl FnOnce() -> crate::work::Apply + Send + 'static) -> bool {
    apply(s, ctx, Action::Read { key, pressed, run: Box::new(run) }).started()
}

pub fn read_again(s: &mut Shell, ctx: Option<&dyn crate::work::Window>, key: Read, run: impl FnOnce() -> crate::work::Apply + Send + 'static) {
    apply(s, ctx, Action::ReadAgain { key, run: Box::new(run) });
}

pub fn hand_over(s: &mut Shell, ctx: Option<&dyn crate::work::Window>, run: impl FnOnce() -> crate::work::Apply + Send + 'static) {
    apply(s, ctx, Action::HandOver { run: Box::new(run) });
}

pub fn export(s: &mut Shell, ctx: Option<&dyn crate::work::Window>, how: ExportHow, run: impl FnOnce() -> crate::work::Apply + Send + 'static) {
    apply(s, ctx, Action::Export { how, run: Box::new(run) });
}

pub fn signing(ctx: &dyn crate::work::Window, s: &mut Shell, what: Signing) -> bool {
    let key = ctx.claim_press();
    apply(s, Some(ctx), Action::Sign { what, key, batched: false }).started()
}

pub fn signing_in_run(ctx: &dyn crate::work::Window, s: &mut Shell, what: Signing) -> bool {
    let key = s.batch.key.or_else(|| ctx.claim_press());
    apply(s, Some(ctx), Action::Sign { what, key, batched: true }).started()
}

macro_rules! records {
    ($(
        $(#[$doc:meta])*
        $name:ident fn $short:ident ( $($f:ident : $t:ty),* ) -> $out:ty
            = |$s:ident, $now:ident| $call:expr ;
            held |$r:ident| $held:expr ;
            ledger $wl:expr ;
            act $act:expr ;
    )*) => {
        pub enum Record {
            $( $(#[$doc])* $name { $($f: $t),* }, )*
        }

        pub enum Recorded {
            $( $name($out), )*
        }

        impl Record {
            pub const NAMES: &'static [&'static str] = &[$(stringify!($name)),*];

            pub fn name(&self) -> &'static str {
                match self {
                    $( Record::$name { .. } => stringify!($name), )*
                }
            }

            pub fn writes_ledger(&self) -> bool {
                match self {
                    $( Record::$name { .. } => $wl, )*
                }
            }

            pub fn act(&self) -> Option<Act> {
                match self {
                    $( Record::$name { .. } => $act, )*
                }
            }

            fn run(self, s: &mut Shell, now: u64) -> Recorded {
                match self {
                    $( Record::$name { $($f),* } => Recorded::$name((|$s: &mut Shell, $now: u64| $call)(s, now)), )*
                }
            }
        }

        $(
            $(#[$doc])*
            pub fn $short(s: &mut Shell, $($f: $t),*) -> $out {
                match apply(s, None, Action::Record(Record::$name { $($f),* })) {
                    Applied::Recorded(Recorded::$name(got)) => got,
                    Applied::Refused($r) => $held,
                    _ => {
                        let $r = Refusal::named(R_NOT_DONE.to_string());
                        $held
                    }
                }
            }
        )*
    };
}

pub const R_NOT_DONE: &str = "other";

use std::path::PathBuf;

records! {
    SaveJudgeDraft fn save_judge_draft(addr: String, draft: crate::amanah::Draft) -> Result<(), String>
        = |s, now| { let _ = now; drafts::keep_judge(&s.data, &addr, &draft) };
        held |r| Err(r.name()); ledger false; act None;
    SaveJudgeCard fn save_judge_card(addr: String, card: crate::amanah::Card, before: crate::amanah::Card) -> Result<(), String>
        = |s, now| { let _ = now; drafts::keep_judge_card(&s.data, &addr, &card, &before) };
        held |r| Err(r.name()); ledger false; act None;
    SaveRoster fn save_roster(guild: String, draft: crate::roster::Draft) -> Result<crate::roster::Draft, String>
        = |s, now| { let _ = now; let mut d = draft; drafts::keep_roster(&s.data, &guild, &mut d).map(|()| d) };
        held |r| Err(r.name()); ledger false; act None;
    SaveGuildCard fn save_guild_card(guild: String, card: crate::amanah::Card) -> Result<(), String>
        = |s, now| { let _ = now; drafts::keep_guild_card(&s.data, &guild, &card) };
        held |r| Err(r.name()); ledger false; act None;
    WriteBench fn write_bench(me: String, rows: Vec<crate::panel::Sub>, guild: bool) -> Result<(usize, usize), String>
        = |s, now| { let _ = now; drafts::bench_write(&s.data, &me, &rows, guild) };
        held |r| Err(r.name()); ledger false; act None;
    SetRouter fn set_router_here(addr: String, router: String) -> Result<(), String>
        = |s, now| { let _ = now; crate::actions::set_router(&s.data, &addr, &router).map_err(|r| r.name()) };
        held |r| Err(r.name()); ledger false; act None;
    SetDrawer fn set_drawer_here(guild: String, drawer: String) -> Result<(), String>
        = |s, now| { let _ = now; crate::panel::set_drawer(&s.data, &guild, &drawer) };
        held |r| Err(r.name()); ledger false; act None;
    LabelParty fn label_party(owner: String, addr: String, label: String) -> Result<Vec<(String, String)>, String>
        = |s, now| { let _ = now; crate::addrbook::pinned(&s.data, &owner, &addr, &label) };
        held |r| Err(r.name()); ledger false; act None;
    LabelMember fn label_member(guild: String, addr: String, label: String) -> Result<(), String>
        = |s, now| { let _ = now; crate::addrbook::pin(&s.data, &guild, &addr, &label) };
        held |r| Err(r.name()); ledger false; act None;
    BookAdd fn book_add(owner: String, to: String, label: String) -> Result<Vec<(String, String)>, String>
        = |s, now| { let _ = now; crate::addrbook::change(&s.data, &owner, &crate::addrbook::book(s, &owner), &crate::addrbook::Change::Add { to, label }) };
        held |r| Err(r.name()); ledger false; act None;
    BookRename fn book_rename(owner: String, to: String, label: String) -> Result<Vec<(String, String)>, String>
        = |s, now| { let _ = now; crate::addrbook::change(&s.data, &owner, &crate::addrbook::book(s, &owner), &crate::addrbook::Change::Rename { to, label }) };
        held |r| Err(r.name()); ledger false; act None;
    BookReaddress fn book_readdress(owner: String, was: String, to: String) -> Result<Vec<(String, String)>, String>
        = |s, now| { let _ = now; crate::addrbook::change(&s.data, &owner, &crate::addrbook::book(s, &owner), &crate::addrbook::Change::Readdress { was, to }) };
        held |r| Err(r.name()); ledger false; act None;
    BookRemove fn book_remove(owner: String, to: String) -> Result<Vec<(String, String)>, String>
        = |s, now| { let _ = now; crate::addrbook::change(&s.data, &owner, &crate::addrbook::book(s, &owner), &crate::addrbook::Change::Remove { to }) };
        held |r| Err(r.name()); ledger false; act None;
    DisposeComplaint fn dispose_complaint(guild: String, id: String, disposition: String, note: String) -> Result<crate::complaints::Complaint, String>
        = |s, now| crate::complaints::dispose(&s.data, &guild, &id, &disposition, &note, now);
        held |r| Err(r.name()); ledger false; act None;
    ImportDispatch fn import_dispatch(verifier: String, bytes: Vec<u8>, audit: Option<galeed::json::Value>, current: galeed_papers::current::Current) -> Result<crate::inbox::InRow, String>
        = |s, now| crate::inbox::import_under(&s.data, &verifier, &bytes, audit, &current, now);
        held |r| Err(r.name()); ledger false; act None;
    ExportProtocolTable fn export_protocol_table(verifier: String) -> Result<PathBuf, String>
        = |s, now| { let _ = now; crate::protocols::export_table(&s.data, &verifier, None) };
        held |r| Err(r.name()); ledger false; act Some(Act::ProtocolTable);
    SaveProtocol fn save_protocol(verifier: String, over: Option<String>, protocol: crate::protocols::Protocol) -> Result<crate::protocols::Row, String>
        = |s, now| { let _ = now; match over { Some(h) => crate::protocols::edit(&s.data, &verifier, &h, &protocol), None => crate::protocols::save(&s.data, &verifier, &protocol) } };
        held |r| Err(r.name()); ledger false; act None;
    ShelveInvitation fn shelve_invitation(verifier: String, from: String) -> Result<crate::served::Row, String>
        = |s, now| { let _ = now; crate::served::shelve(&s.data, &verifier, &from) };
        held |r| Err(r.name()); ledger false; act None;
    ReceiveRequest fn receive_request(verifier: String, bytes: Vec<u8>) -> Result<crate::served::Row, String>
        = |s, now| { let _ = now; crate::served::receive(&s.data, &verifier, &bytes) };
        held |r| Err(r.name()); ledger false; act None;
    SetKitDir fn set_kit_dir(addr: String, dir: String) -> Result<(), String>
        = |s, now| { let _ = now; crate::zikaron::set_settings_dir(&s.data, &addr, Some(&dir)) };
        held |r| Err(r.name()); ledger false; act None;
    SetSilenceOptions fn set_silence_options(guild: String, options: crate::silence::Options) -> Result<(), String>
        = |s, now| { let _ = now; crate::silence::set_options(&s.data, &guild, options) };
        held |r| Err(r.name()); ledger false; act None;
    SetAuditOptions fn set_audit_options(guild: String, options: crate::guildaudit::Options) -> Result<(), String>
        = |s, now| { let _ = now; crate::guildaudit::set_options(&s.data, &guild, options) };
        held |r| Err(r.name()); ledger false; act None;
    SaveSeatReport fn save_seat_report(guild: String, text: String) -> Result<(String, String), String>
        = |s, now| { let _ = now; crate::seatreport::save(&s.data, &guild, &text) };
        held |r| Err(r.name()); ledger false; act None;
    KeepPrecedentIndex fn keep_precedent_index(addr: String, index: crate::precedent::Index) -> Result<(), String>
        = |s, now| { let _ = now; crate::precedent::write(&s.data, &addr, &index) };
        held |r| Err(r.name()); ledger false; act None;
    ImportPanelPaper fn import_panel_paper(guild: String, report: bool, from: PathBuf, read: Option<crate::panel::ReportRead>) -> Result<String, String>
        = |s, now| { let _ = now; crate::panel::import_paper(&s.data, &guild, report, &from, read) };
        held |r| Err(r.name()); ledger false; act None;
    ClaimEngagement fn claim_engagement(guild: String, verifier: String, note: String, memo: String, close: bool) -> Result<(), String>
        = |s, now| crate::panel::claim(&s.data, &guild, &verifier, &note, &memo, now, close);
        held |r| Err(r.name()); ledger false; act None;
    FileAdmission fn file_admission(guild: String) -> Result<(), String>
        = |s, now| { let mut c = std::mem::take(&mut s.admission); let got = crate::admission::step_file(&mut c, &s.data, &guild, now); s.admission = c; got };
        held |r| Err(r.name()); ledger false; act None;
    SetPayout fn set_payout(address: String, payout: String) -> Result<(), Refusal>
        = |s, now| { let _ = now; crate::actions::set_payout(&s.data, &address, &payout) };
        held |r| Err(r); ledger false; act None;
    AddToken fn add_token(address: String, label: String, decimals: String) -> Result<(), String>
        = |s, now| { let _ = now; crate::tokens::chain_here(&s.data, s.account().as_deref(), s.tokens_chain).and_then(|c| crate::tokens::add_manual(&s.data, c, &address, &label, &decimals)) };
        held |r| Err(r.name()); ledger false; act None;
    SetTokenDecimals fn set_token_decimals(address: String, decimals: String) -> Result<(), String>
        = |s, now| { let _ = now; crate::tokens::chain_here(&s.data, s.account().as_deref(), s.tokens_chain).and_then(|c| crate::tokens::set_manual(&s.data, c, &address, &decimals)) };
        held |r| Err(r.name()); ledger false; act None;
    RemoveToken fn remove_token(address: String) -> Result<(), String>
        = |s, now| { let _ = now; crate::tokens::chain_here(&s.data, s.account().as_deref(), s.tokens_chain).and_then(|c| crate::tokens::remove(&s.data, c, &address)) };
        held |r| Err(r.name()); ledger false; act None;
    ReceiveAccount fn receive_account(addr: String, from: PathBuf) -> Result<crate::archive::Received, Refusal>
        = |s, now| { let _ = now; let (writer, machine) = (s.pen_writer(), s.machine.clone()); crate::archive::receive(&s.data, &addr, writer, &machine, &from) };
        held |r| Err(r); ledger true; act Some(Act::Receive);
    TakeOver fn take_over(addr: String, file: PathBuf) -> Result<crate::archive::Received, Refusal>
        = |s, now| { let _ = now; let (writer, machine) = (s.pen_writer(), s.machine.clone()); crate::archive::take_over(&s.data, &addr, writer, &machine, &file) };
        held |r| Err(r); ledger true; act Some(Act::Receive);
    SaveTemplates fn save_templates(addr: String, rows: Vec<crate::amanah::Clause>) -> Result<(), String>
        = |s, now| { let _ = now; crate::amanah::templates_write(&s.data, &addr, &rows) };
        held |r| Err(r.name()); ledger false; act None;
    ReleaseSubscription fn release_subscription(guild: String, verifier: String) -> Result<(), String>
        = |s, now| crate::panel::release(&s.data, &guild, &verifier, now);
        held |r| Err(r.name()); ledger false; act None;
    MakeInvitation fn make_invitation(me: String, seat: String, verifier: String, dir: PathBuf) -> Result<PathBuf, String>
        = |s, now| crate::panel::invite(&s.data, &me, &seat, &verifier, &dir, now);
        held |r| Err(r.name()); ledger false; act None;
    KeepListed fn keep_listed(guild: String, draft: crate::roster::Draft, listed: String, fin: String, mark: String) -> Result<(crate::roster::Draft, bool), String>
        = |s, now| { let _ = now; let mut d = draft; crate::tenure::update_listed(&s.data, &guild, &mut d, &listed, &fin, &mark).map(|moved| (d, moved)) };
        held |r| Err(r.name()); ledger false; act None;
    VouchListed fn vouch_listed(guild: String, listed: String, mark: String) -> Result<(), String>
        = |s, now| { let _ = now; crate::tenure::keep_listed(&s.data, &guild, &listed, &mark) };
        held |r| Err(r.name()); ledger false; act None;
    RemoveListed fn remove_listed(guild: String, draft: crate::roster::Draft, listed: String) -> Result<(crate::roster::Draft, bool), String>
        = |s, now| { let _ = now; let mut d = draft; crate::tenure::remove_listed(&s.data, &guild, &mut d, &listed, &|l: &str| Ok(crate::complaints::keys_here(s, l)), &|| crate::complaints::published_here(s, &guild)).map(|gone| (d, gone)) };
        held |r| Err(r.name()); ledger false; act None;
    DestroyHeld fn destroy_held(addr: String, items: Vec<crate::dossier::Held>) -> Result<(Vec<crate::dossier::Destroyed>, Vec<String>), String>
        = |s, now| crate::dossier::destroy_and_record(&s.data, &addr, &items, now);
        held |r| Err(r.name()); ledger false; act None;
    TakePack fn take_pack(addr: String, case_id: String, onchain: String, at: PathBuf) -> Result<crate::verdict::Pack, Refusal>
        = |s, now| Ok(crate::verdict::take_pack(&s.data, &addr, &case_id, &onchain, &at, now));
        held |r| Err(r); ledger false; act None;
    SaveVerdictDraft fn save_verdict_draft(addr: String, case_id: String, seat: Option<u64>, md: String) -> Result<Option<PathBuf>, String>
        = |s, now| { let _ = now; crate::verdict::save_draft(&s.data, &addr, &case_id, seat, &md) };
        held |r| Err(r.name()); ledger false; act None;
    SaveWalletPrefs fn save_wallet_prefs(addr: String, set: crate::wallet::Set) -> Result<crate::wallet::Prefs, String>
        = |s, now| { let _ = now; let (prefs, wrote) = crate::wallet::change(&s.data, &addr, |p| set.apply(p)); wrote.map(|()| prefs) };
        held |r| Err(r.name()); ledger false; act None;
    Adopt fn adopt(addr: String, from: PathBuf) -> Result<crate::archive::Adopted, Refusal>
        = |s, now| { let _ = now; crate::archive::adopt(&s.data, &addr, &from) };
        held |r| Err(r); ledger true; act Some(Act::Adopt);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dropped_path_is_told_by_its_content_per_seat() {
        use crate::roles::Role;
        let dir = std::env::temp_dir().join(format!("galeed-drop-kind-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("pack")).unwrap();
        std::fs::write(dir.join("pack").join(crate::verdict::MANIFEST_FILE), b"{}").unwrap();
        std::fs::write(dir.join(format!("machine.{}", crate::backup::EXT)), b"x").unwrap();
        std::fs::write(dir.join("note.txt"), b"plain words, no code").unwrap();
        let pass = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/pass.png");
        assert_eq!(drop_kind(&dir.join("pack"), Role::Judge), Some(DropKind::Pack));
        assert_eq!(drop_kind(&dir.join("pack"), Role::Verifier), None, "a pack is the judge's");
        for seat in Role::ALL {
            assert_eq!(drop_kind(&dir.join(format!("machine.{}", crate::backup::EXT)), seat), Some(DropKind::Backup));
            assert_eq!(drop_kind(&pass, seat), Some(DropKind::Pass), "{seat:?}");
        }
        assert_eq!(drop_kind(&dir.join("note.txt"), Role::Verifier), Some(DropKind::Report));
        assert_eq!(drop_kind(&dir.join("note.txt"), Role::Judge), None);
        assert_eq!(drop_kind(&dir.join("missing.txt"), Role::Verifier), None, "a path that does not read is no kind");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_frame_tells_a_large_drop_by_its_head_alone() {
        use crate::roles::Role;
        let dir = std::env::temp_dir().join(format!("galeed-drop-now-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let big = |name: &str, head: &[u8]| {
            let mut b = head.to_vec();
            b.resize((DROP_FRAME_CAP + 1) as usize, 0);
            std::fs::write(dir.join(name), b).unwrap();
            dir.join(name)
        };
        let png = big("big.png", b"\x89PNG\r\n\x1a\n");
        let pdf = big("big.pdf", b"%PDF-1.7\n");
        let txt = big("big.txt", b"plain words");
        for seat in Role::ALL {
            assert_eq!(drop_kind_now(&png, seat), None, "{seat:?}");
            assert_eq!(drop_kind_now(&pdf, seat), None, "{seat:?}");
        }
        assert_eq!(drop_kind_now(&txt, Role::Verifier), Some(Some(DropKind::Report)));
        assert_eq!(drop_kind_now(&txt, Role::Judge), Some(None));
        let pass = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/pass.png");
        assert_eq!(drop_kind_now(&pass, Role::Guild), Some(Some(DropKind::Pass)), "a small pass is told on the frame");
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn shell() -> (std::sync::MutexGuard<'static, ()>, Shell) {
        let (turn, d) = crate::desk_port::bench::empty();
        (turn, Shell::new(d))
    }

    fn a_signing(s: &Shell) -> Action {
        Action::Sign { what: Signing::SetStatus { wire: s.line_first(), open: true }, key: None, batched: false }
    }

    fn a_reading() -> Action {
        Action::Read { key: Read::Stuck, pressed: false, run: Box::new(|| -> crate::work::Apply { Box::new(|_: &mut Shell| {}) }) }
    }

    #[test]
    fn the_writer_gate_holds_every_home_write_and_leaves_the_way_back_open() {
        use crate::state::{GREY_NO_PEN, GREY_OTHER_WINDOW, GREY_PENDING};
        let file = std::path::PathBuf::from("h.glhand");
        let take = Action::Record(Record::TakeOver { addr: "0x1".into(), file: file.clone() });
        let receive = Action::Record(Record::ReceiveAccount { addr: "0x1".into(), from: file.clone() });
        let adopt = Action::Record(Record::Adopt { addr: "0x1".into(), from: file });
        let hand = Action::HandOver { run: Box::new(|| -> crate::work::Apply { Box::new(|_: &mut Shell| {}) }) };
        for why in [GREY_PENDING, GREY_NO_PEN, GREY_OTHER_WINDOW] {
            for a in [&adopt, &hand, &Action::SaveRegistry] {
                assert_eq!(pen_held(why, a).map(|r| r.name()), Some(why.to_string()), "写本家者非写者即拒({why})");
            }
            assert_eq!(pen_held(why, &a_reading()), None, "读不归写者门管({why})");
        }
        for why in [GREY_PENDING, GREY_NO_PEN] {
            assert_eq!(pen_held(why, &take).map(|r| r.name()), None, "交出后接回交接档是出路({why})");
            assert_eq!(pen_held(why, &receive).map(|r| r.name()), None, "收整束是出路({why})");
        }
        for a in [&take, &receive] {
            assert_eq!(pen_held(GREY_OTHER_WINDOW, a).map(|r| r.name()), Some(GREY_OTHER_WINDOW.to_string()), "本机另一窗在写,接什么都越过它");
        }
    }

    #[test]
    fn a_reading_that_lands_in_the_ledger_stops_at_the_ledgers_gates() {
        use crate::state::{GREY_NO_PEN, GREY_OTHER_WINDOW, GREY_PENDING};
        let landing = |key: Read| Action::Read { key, pressed: true, run: Box::new(|| -> crate::work::Apply { Box::new(|_: &mut Shell| {}) }) };
        for key in [Read::ArchiveRestore, Read::ExitRetrieve] {
            let (_turn, mut s) = shell();
            s.gate = Gate::Open;
            s.page = crate::state::Page::Settings;
            s.rekeying = true;
            assert_eq!(held_back(&s, &landing(key)).map(|r| r.name()), Some(Refusal::Busy.name()), "{key:?} 改钥中不落");
            s.rekeying = false;
            s.reading_old = true;
            assert_eq!(held_back(&s, &landing(key)).map(|r| r.name()), Some(R_READING_OLD_DATA.to_string()), "{key:?} 读旧数据时不落");
            assert_eq!(pen_held(GREY_OTHER_WINDOW, &landing(key)).map(|r| r.name()), Some(GREY_OTHER_WINDOW.to_string()), "{key:?} 他窗持笔不落");
            for why in [GREY_PENDING, GREY_NO_PEN] {
                assert_eq!(pen_held(why, &landing(key)).map(|r| r.name()), None, "{key:?} 恢复与取回是出路({why})");
            }
        }
        for key in [Read::CompanySave, Read::RegistrySave] {
            assert_eq!(pen_held(GREY_OTHER_WINDOW, &landing(key)).map(|r| r.name()), None, "{key:?} 只落设置");
        }
    }

    #[test]
    fn a_window_case_post_write_stops_at_the_gates_every_signing_step_stops_at() {
        use crate::state::GREY_OTHER_WINDOW;
        let send = || Action::Read { key: Read::CasePostSend, pressed: true, run: Box::new(|| -> crate::work::Apply { Box::new(|_: &mut Shell| {}) }) };
        let (_turn, mut s) = shell();
        s.gate = Gate::Open;
        s.page = crate::state::Page::Settings;
        s.rekeying = true;
        assert_eq!(held_back(&s, &send()).map(|r| r.name()), Some(Refusal::Busy.name()), "victim: a judge whose letter goes out in this seat's name while the key is being changed");
        s.rekeying = false;
        s.reading_old = true;
        assert_eq!(held_back(&s, &send()).map(|r| r.name()), held_back(&s, &a_signing(&s)).map(|r| r.name()), "reading old data: refused as a signing step is");
        s.reading_old = false;
        assert_eq!(pen_held(GREY_OTHER_WINDOW, &send()).map(|r| r.name()), Some(GREY_OTHER_WINDOW.to_string()), "another window holds the pen: not written twice");
        s.audit.report = Some(galeed::json::Value::Obj(vec![("label".into(), galeed::json::Value::Str(galeed::audit::LABEL_BROKEN_CHAIN.into()))]));
        assert_eq!(held_back(&s, &send()).map(|r| r.name()), Some(crate::state::GREY_BROKEN_CHAIN.to_string()));
        assert_eq!(held_back(&s, &Action::Read { key: Read::CasePost, pressed: false, run: Box::new(|| -> crate::work::Apply { Box::new(|_: &mut Shell| {}) }) }), None, "reading the messages goes on");
    }

    #[test]
    fn locked_a_key_using_press_is_refused_at_the_entry_and_nothing_starts() {
        let (_turn, mut s) = shell();
        assert!(s.locked());
        let a = a_signing(&s);
        assert!(matches!(apply(&mut s, None, a), Applied::Refused(Refusal::ScreenLocked)));
        assert!(!s.worker.busy(), "锁着不起作业");
        assert_eq!(held_back(&s, &a_reading()), None, "读照走");
    }

    #[test]
    fn with_old_data_open_only_what_reads_it_goes_on() {
        let (_turn, mut s) = shell();
        s.gate = Gate::Open;
        s.page = crate::state::Page::Settings;
        s.reading_old = true;
        assert_eq!(held_back(&s, &a_signing(&s)).map(|r| r.name()), Some(R_READING_OLD_DATA.to_string()));
        assert_eq!(held_back(&s, &a_reading()), None);
    }

    #[test]
    fn a_broken_ledger_holds_back_every_signing_step_and_nothing_else() {
        let (_turn, mut s) = shell();
        s.gate = Gate::Open;
        s.audit.report = Some(galeed::json::Value::Obj(vec![("label".into(), galeed::json::Value::Str(galeed::audit::LABEL_BROKEN_CHAIN.into()))]));
        assert_eq!(held_back(&s, &a_signing(&s)).map(|r| r.name()), Some(crate::state::GREY_BROKEN_CHAIN.to_string()));
        assert_eq!(held_back(&s, &a_reading()), None, "读不归账本只读管");
    }

    #[test]
    fn a_run_item_refused_before_it_starts_is_counted_as_not_sent() {
        let (_turn, mut s) = shell();
        s.gate = Gate::Open;
        s.audit.report = Some(galeed::json::Value::Obj(vec![("label".into(), galeed::json::Value::Str(galeed::audit::LABEL_BROKEN_CHAIN.into()))]));
        let item = Action::Sign { what: Signing::SetStatus { wire: s.line_first(), open: true }, key: None, batched: true };
        assert!(matches!(apply(&mut s, None, item), Applied::Refused(_)));
        assert!(s.batch.failed && s.batch.unsent == 1, "入口被拒也计数:{:?}", (s.batch.failed, s.batch.unsent));
        let one = a_signing(&s);
        let _ = apply(&mut s, None, one);
        assert_eq!(s.batch.unsent, 1);
    }

    #[test]
    fn a_run_takes_its_items_one_at_a_time_and_an_empty_run_asks_nothing() {
        let (_turn, d, _) = crate::desk_port::bench::vault(&[0u8; 16], "judge");
        let mut s = Shell::new(d);
        assert!(matches!(apply(&mut s, None, Action::TakeNext(Run::Wallet)), Applied::Idle));
        s.gate = Gate::Open;
        apply(&mut s, None, Action::StartRun(RunItems::Wallet(vec![("a".into(), true), ("b".into(), true)])));
        assert!(matches!(apply(&mut s, None, Action::TakeNext(Run::Wallet)), Applied::Next(RunItem::Wallet(x, true)) if x == "a"));
        assert_eq!(s.wallet_queue, vec![("b".to_string(), true)]);
        apply(&mut s, None, Action::MissItem);
        assert!(matches!(apply(&mut s, None, Action::CheckRuns), Applied::Done), "失败的一趟停下并说");
        assert!(s.wallet_queue.is_empty());
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DropKind {
    Dispatch,
    Report,
    Invitation,
    Pack,
    Pass,
    Backup,
}

impl DropKind {
    pub fn key(self) -> crate::lang::Key {
        use crate::lang::Key;
        match self {
            DropKind::Dispatch => Key::VerdictNote,
            DropKind::Report => Key::DeskReportBody,
            DropKind::Invitation => Key::DropKindInvitation,
            DropKind::Pack => Key::VerdictPackPath,
            DropKind::Pass => Key::DropKindPass,
            DropKind::Backup => Key::WizBackupTitle,
        }
    }
}

pub const DROP_READ_CAP: u64 = 32 << 20;

pub const DROP_FRAME_CAP: u64 = 1 << 20;

pub fn drop_kinds(seat: crate::roles::Role) -> &'static [DropKind] {
    use crate::roles::Role;
    match seat {
        Role::Judge => &[DropKind::Pack, DropKind::Pass, DropKind::Backup],
        Role::Guild => &[DropKind::Pass, DropKind::Backup],
        Role::Verifier => &[DropKind::Dispatch, DropKind::Report, DropKind::Invitation, DropKind::Pass, DropKind::Backup],
    }
}

pub fn drop_kind_now(path: &std::path::Path, seat: crate::roles::Role) -> Option<Option<DropKind>> {
    let backup = path.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case(crate::backup::EXT));
    if path.is_dir() || backup {
        return Some(drop_kind(path, seat));
    }
    let Ok(meta) = std::fs::metadata(path) else { return Some(None) };
    if meta.len() <= DROP_FRAME_CAP || meta.len() > DROP_READ_CAP {
        return Some(drop_kind(path, seat));
    }
    let mut head = [0u8; 16];
    let read = std::fs::File::open(path).and_then(|mut f| std::io::Read::read(&mut f, &mut head)).unwrap_or(0);
    let head = &head[..read];
    if head.starts_with(b"%PDF") || image::guess_format(head).is_ok() {
        return None;
    }
    Some(drop_kinds(seat).contains(&DropKind::Report).then_some(DropKind::Report))
}

pub fn drop_kind(path: &std::path::Path, seat: crate::roles::Role) -> Option<DropKind> {
    let takes = drop_kinds(seat);
    let report = || takes.contains(&DropKind::Report).then_some(DropKind::Report);
    let kind = if path.is_dir() {
        path.join(crate::verdict::MANIFEST_FILE).is_file().then_some(DropKind::Pack)
    } else if path.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case(crate::backup::EXT)) {
        Some(DropKind::Backup)
    } else if std::fs::metadata(path).ok()?.len() > DROP_READ_CAP {
        report()
    } else {
        let bytes = read_picked(&path.display().to_string()).ok()?;
        let pass = || crate::passscan::from_file(&bytes).is_ok_and(|payload| galeed_papers::payload::decode(&payload).is_ok());
        if takes.contains(&DropKind::Dispatch) && crate::inbox::Note::of(&bytes, None).is_some() {
            Some(DropKind::Dispatch)
        } else if takes.contains(&DropKind::Invitation) && crate::served::Invitation::of_bytes(&bytes).is_some() {
            Some(DropKind::Invitation)
        } else if pass() {
            Some(DropKind::Pass)
        } else {
            report()
        }
    };
    kind.filter(|k| takes.contains(k))
}

pub mod drafts {
    use crate::amanah::{Card, Draft as Terms};
    use crate::roster::Draft as Roster;
    use galeed::json::{self, Value};
    use std::path::Path;

    pub const R_DRAFT_FORM: &str = "draft-form";
    pub const R_DRAFT_UNREAD: &str = "draft-unread";
    pub const R_COVENANT_MOVED: &str = "covenant.draft-moved";
    pub const R_JUDGE_LISTED: &str = "roster.judge-listed";

    fn form(v: &Value) -> Result<(), String> {
        match v.get(galeed_store::places::KEY_FORMAT_VERSION) {
            Some(Value::Int(1)) => Ok(()),
            _ => Err(R_DRAFT_FORM.to_string()),
        }
    }

    pub fn of_file(path: &Path) -> Result<Value, String> {
        let bytes = crate::desk_action::read_picked(&path.display().to_string()).map_err(|_| crate::lang::with_detail(crate::desk_action::R_UNREADABLE, path.display()))?;
        let v = json::read_open(&bytes).ok_or_else(|| R_DRAFT_FORM.to_string())?;
        form(&v)?;
        Ok(v)
    }

    pub fn judge_read(data: &Path, addr: &str) -> Result<Value, String> {
        Terms::look(data, addr).map(|d| d.value()).map_err(|_| R_DRAFT_UNREAD.to_string())
    }

    pub fn keep_judge(data: &Path, addr: &str, draft: &Terms) -> Result<(), String> {
        draft.write(data, addr)?;
        crate::desk_trace::mark(galeed::marks::Feature::J2);
        Ok(())
    }

    pub fn judge_save(data: &Path, addr: &str, v: &Value) -> Result<Vec<(String, bool)>, String> {
        form(v)?;
        let by = Terms::of(v).by_acceptance();
        keep_judge(data, addr, &by.draft).map(|()| by.set)
    }

    pub fn judge_card_read(data: &Path, addr: &str) -> Card {
        Card::read(data, addr)
    }

    pub fn keep_judge_card(data: &Path, addr: &str, card: &Card, before: &Card) -> Result<(), String> {
        card.write(data, addr, before)
    }

    fn roster_now(data: &Path, guild: &str) -> Result<Roster, String> {
        Roster::read(data, guild).ok_or_else(|| R_DRAFT_UNREAD.to_string())
    }

    pub fn keep_roster(data: &Path, guild: &str, draft: &mut Roster) -> Result<(), String> {
        draft.write(data, guild)?;
        crate::desk_trace::mark(galeed::marks::Feature::G1);
        Ok(())
    }

    pub fn roster_read(data: &Path, guild: &str) -> Result<Value, String> {
        let mut v = roster_now(data, guild)?.value();
        if let Value::Obj(m) = &mut v {
            m.retain(|(k, _)| k != crate::roster::TERMS_DRAFT_KEY);
        }
        Ok(v)
    }

    pub fn roster_save(data: &Path, guild: &str, v: &Value) -> Result<(), String> {
        let _turn = crate::kept::changing();
        form(v)?;
        let terms = roster_now(data, guild)?.terms_draft;
        let mut draft = Roster::of(v);
        draft.terms_draft = terms;
        keep_roster(data, guild, &mut draft)
    }

    pub fn covenant_read(data: &Path, guild: &str) -> Result<Value, String> {
        Ok(roster_now(data, guild)?.terms_draft.value())
    }

    pub fn covenant_save(data: &Path, guild: &str, v: &Value) -> Result<(), String> {
        let _turn = crate::kept::changing();
        form(v)?;
        let mut draft = roster_now(data, guild)?;
        draft.terms_draft = Terms::of(v);
        keep_roster(data, guild, &mut draft)
    }

    pub fn guild_card_read(data: &Path, guild: &str) -> Result<Card, String> {
        Ok(crate::roster::card_kept(data, guild)?.unwrap_or_default())
    }

    pub fn keep_guild_card(data: &Path, guild: &str, card: &Card) -> Result<(), String> {
        crate::roster::keep_card(data, guild, card)
    }

    pub fn add_judge(draft: &mut Roster, address: &str) -> Result<(), &'static str> {
        let a = address.trim().to_ascii_lowercase();
        if !galeed::hexform::is_hex20(&crate::amanah::canon_addr(&a)) {
            return Err(crate::publish::SHAPE);
        }
        if draft.judges.iter().any(|j| j.addr.eq_ignore_ascii_case(&a)) {
            return Err(R_JUDGE_LISTED);
        }
        draft.judges.push(crate::roster::Judge { addr: a, since: String::new(), carried: Vec::new() });
        Ok(())
    }

    pub fn roster_judge_add(data: &Path, guild: &str, address: &str) -> Result<(), String> {
        let _turn = crate::kept::changing();
        let mut draft = roster_now(data, guild)?;
        add_judge(&mut draft, address).map_err(str::to_string)?;
        keep_roster(data, guild, &mut draft)
    }

    pub fn admission_carry(data: &Path, guild: &str, c: &crate::admission::Case) -> Result<(), String> {
        let _turn = crate::kept::changing();
        let mut draft = roster_now(data, guild)?;
        crate::admission::carry(&mut draft, c)?;
        keep_roster(data, guild, &mut draft)
    }

    pub fn bench_write(data: &Path, me: &str, rows: &[crate::panel::Sub], guild: bool) -> Result<(usize, usize), String> {
        let _turn = crate::kept::changing();
        if guild {
            let mut draft = roster_now(data, me)?;
            let n = crate::panel::bench_into(&mut draft, rows);
            keep_roster(data, me, &mut draft)?;
            return Ok(n);
        }
        let mut draft = Terms::read(data, me).ok_or_else(|| crate::amanah::DRAFT_UNREADABLE.to_string())?;
        let n = crate::panel::bench_list_into(&mut draft.verifiers, rows);
        keep_judge(data, me, &draft)?;
        Ok(n)
    }

    pub fn card_face(c: &Card) -> Vec<(&'static str, Value)> {
        vec![(galeed_cli::names::K_NAME, Value::Str(c.name.clone())), (galeed_cli::names::O_HOME_PAGE, Value::Str(c.home.clone())), (galeed_cli::names::O_NOTE_MD, Value::Str(c.note_md.clone()))]
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn what_the_command_line_saves_the_window_reads_and_back_and_the_two_guild_drafts_stay_apart() {
            let dir = std::env::temp_dir().join(format!("gl-drafts-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            let a = "0x7e5f4552091a69125d5dfcb7b8c2659029395bdf";
            std::fs::create_dir_all(galeed_store::places::papers_dir(&dir, a).expect("a papers folder")).expect("made");
            let mut v = judge_read(&dir, a).expect("an empty draft reads");
            if let Value::Obj(m) = &mut v {
                m.iter_mut().filter(|(k, _)| k == "text_md").for_each(|(_, x)| *x = Value::Str("命令行".into()));
            }
            judge_save(&dir, a, &v).expect("saved");
            assert_eq!(Terms::look(&dir, a).expect("the window reads it").text_md, "命令行");
            let mut w = Terms::look(&dir, a).expect("draft");
            w.text_md = "窗口".into();
            keep_judge(&dir, a, &w).expect("kept");
            assert!(json::canonical_text(&judge_read(&dir, a).expect("read")).contains("窗口"));
            assert_eq!(judge_save(&dir, a, &Value::Obj(Vec::new())), Err(R_DRAFT_FORM.to_string()));
            let mut c = covenant_read(&dir, a).expect("covenant draft");
            if let Value::Obj(m) = &mut c {
                m.iter_mut().filter(|(k, _)| k == "text_md").for_each(|(_, x)| *x = Value::Str("行会约法".into()));
            }
            covenant_save(&dir, a, &c).expect("saved");
            let r = roster_read(&dir, a).expect("roster draft");
            roster_save(&dir, a, &r).expect("the roster saved back");
            assert_eq!(Roster::read(&dir, a).expect("read").terms_draft.text_md, "行会约法", "saving the roster keeps the covenant draft");
            let card = Card { name: "名".into(), home: "https://x".into(), note_md: "注".into() };
            keep_guild_card(&dir, a, &card).expect("kept");
            assert_eq!(guild_card_read(&dir, a).expect("read"), card);
            let _ = std::fs::remove_dir_all(&dir);
        }
    }

}
