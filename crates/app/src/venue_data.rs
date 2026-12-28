use crate::lang::{fill1, t, Key};
use crate::publish::Line;
use crate::standards::{Kind, Standard};
use crate::state::Shell;
use galeed::json::Value;
use galeed_venue::read::{self, view_key, ReadError, ViewArgs, ViewDecl, ViewInput};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Miss {
    Unread,
    Refused,
    Apart,
    Unfit,
}

impl Miss {
    fn of(e: &ReadError) -> Miss {
        match e {
            ReadError::Refused { .. } => Miss::Refused,
            ReadError::Shape { .. } => Miss::Apart,
            ReadError::Unread { .. } | ReadError::Undeployed { .. } => Miss::Unread,
        }
    }

    pub fn word(self) -> &'static str {
        t(match self {
            Miss::Unread => Key::WalletUnread,
            Miss::Refused => Key::VenueDataRefused,
            Miss::Apart => Key::VenueDataApart,
            Miss::Unfit => Key::VenueDataUnfit,
        })
    }
}

pub type Cells = Result<Vec<Value>, Miss>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Declared {
    pub function: String,
    pub decl: Option<ViewDecl>,
}

impl Declared {
    fn fields(&self) -> Vec<(String, String)> {
        self.decl.as_ref().and_then(|d| galeed_venue::abi::tuple_types(&d.returns)).unwrap_or_default()
    }

    fn askable(&self) -> bool {
        self.decl.as_ref().is_some_and(|d| d.input != ViewInput::Guild)
    }

    fn known(&self, standard: Option<&'static Standard>) -> bool {
        let plain = self.decl.as_ref().is_some_and(|d| d.input == ViewInput::None);
        plain && standard.is_some_and(|s| s.view(&self.function, self.fields().len()).is_some())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct At {
    pub chain: u64,
    pub contract: String,
    pub case_id: String,
    pub seat: u64,
}

#[derive(Clone, Debug)]
pub struct Kept {
    who: String,
    at: At,
    views: Vec<Declared>,
    got: Vec<Cells>,
    fresh: bool,
}

pub fn read_on(line: &Line, at: &At, views: &[Declared]) -> Vec<Cells> {
    let all = |m: Miss| views.iter().map(|_| Err(m)).collect();
    let Some(case) = galeed::hexform::decode(&at.case_id).and_then(|b| <[u8; 32]>::try_from(b).ok()) else { return all(Miss::Unfit) };
    let Ok((net, eps)) = line.open(at.chain) else { return all(Miss::Unread) };
    let args = ViewArgs { case_id: &case, seat: at.seat, guild: None };
    let calls: Vec<(String, Vec<u8>)> = views.iter().filter_map(|v| Some((at.contract.clone(), read::declared_call(v.decl.as_ref()?, &args)?))).collect();
    if calls.len() > 1 {
        read::types_and_views_together(&net.wire, &eps, at.chain, &[], &calls);
    }
    let one = |v: &Declared| -> Cells {
        let decl = v.decl.as_ref().filter(|_| v.askable()).ok_or(Miss::Unfit)?;
        let face = read::declared_view(&net.wire, &eps, at.chain, &at.contract, decl, &case, at.seat).map_err(|e| Miss::of(&e))?.value;
        let cells = face.get(view_key::VALUES).and_then(Value::as_arr).ok_or(Miss::Apart)?;
        cells.iter().map(|c| c.get(view_key::VALUE).cloned().ok_or(Miss::Apart)).collect()
    };
    views.iter().map(one).collect()
}

pub(crate) fn declared(s: &Shell, i: usize) -> Option<(At, Vec<Declared>)> {
    let (seat, it) = (s.seats.get(i)?, s.seat_items.get(i)?);
    let (body, _) = crate::deskcore::accept::material_raw(s, i)?;
    let contract = seat.venue_at(it).to_string();
    let views = crate::resolve::views_of(&body, it.chain_id, &contract, &it.code_hash, it.standard);
    Some((At { chain: it.chain_id, contract, case_id: seat.case_id.clone(), seat: seat.seat }, views))
}

fn want(s: &mut Shell, ctx: Option<&dyn crate::work::Window>, at: &At, views: &[Declared]) -> Option<(bool, Vec<Cells>)> {
    let who = s.account()?;
    let same = |k: &Kept| k.who == who && k.at == *at && k.views == views;
    let kept = s.venue_data.iter().find(|k| same(k)).map(|k| (k.fresh, k.got.clone()));
    if kept.as_ref().is_some_and(|(fresh, _)| *fresh) {
        return kept;
    }
    let w = crate::endpoints::read_line(&s.data, &who, at.chain);
    let (at, views) = (at.clone(), views.to_vec());
    crate::desk_action::read(s, ctx, false, crate::desk_task::Read::Outcome, move || {
        let got = read_on(&Line::Wire(&w), &at, &views);
        Box::new(move |s: &mut Shell| keep_for(s, who, at, views, got))
    });
    kept
}

fn keep_for(s: &mut Shell, who: String, at: At, views: Vec<Declared>, got: Vec<Cells>) {
    s.venue_data.retain(|k| !(k.who == who && k.at == at && k.views == views));
    s.venue_data.push(Kept { who, at, views, got, fresh: true });
}

#[cfg(test)]
pub(crate) fn keep(s: &mut Shell, at: At, views: Vec<Declared>, got: Vec<Cells>) {
    let who = s.account().unwrap_or_default();
    keep_for(s, who, at, views, got);
}

#[cfg(test)]
pub(crate) fn is_fresh(s: &Shell) -> bool {
    s.venue_data.iter().all(|k| k.fresh)
}

pub fn stale(s: &mut Shell) {
    s.venue_data.iter_mut().for_each(|k| k.fresh = false);
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub name: String,
    pub value: Option<Result<String, Miss>>,
}

fn plain(v: &Value) -> String {
    match v {
        Value::Str(x) => x.clone(),
        other => galeed::json::canonical_text(other),
    }
}

const LAST_SECOND: u64 = 253_402_300_799;

pub(crate) fn shown(s: &Shell, chain: u64, token: &str, kind: Kind, v: &Value) -> String {
    let raw = plain(v);
    match (kind, v) {
        (Kind::Amount, Value::Str(n)) => crate::money::show(&s.tokens_on(chain), token, &crate::money::Raw::of(n)),
        (Kind::Periods, Value::Str(n)) => fill1(Key::VenuePeriodsN, n),
        (Kind::Time, Value::Str(n)) => match n.parse::<u64>() {
            Ok(0) => "\u{2014}".to_string(),
            Ok(secs) if secs <= LAST_SECOND => s.time_text(secs),
            _ => raw,
        },
        (Kind::Flag, Value::Bool(on)) => t(if *on { Key::CommonYes } else { Key::CommonNo }).to_string(),
        (Kind::Word(words), Value::Str(n)) => n.parse::<usize>().ok().and_then(|n| words.get(n)).map_or(raw, |k| t(*k).to_string()),
        _ => raw,
    }
}

fn plain_name(function: &str, field: &str, ty: &str) -> String {
    [function, field, ty].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(crate::verdict::LABEL_SEP)
}

pub fn rows(s: &mut Shell, ctx: Option<&dyn crate::work::Window>, i: usize) -> Vec<Row> {
    let Some((at, all)) = declared(s, i) else { return Vec::new() };
    let (code, token) = (s.seats[i].code.clone(), s.seats[i].token.clone());
    let standard = crate::standards::of(&code);
    let named: Vec<(&crate::standards::Datum, Kind)> = standard
        .into_iter()
        .flat_map(|k| k.shown.iter().map(move |d| (k, d)))
        .filter_map(|(k, d)| {
            let v = all.iter().find(|v| v.function == d.function && v.known(standard))?;
            Some((d, *k.view(d.function, v.fields().len())?.cells.get(d.at)?))
        })
        .collect();
    let views: Vec<Declared> = all.iter().filter(|v| !v.known(standard) || named.iter().any(|(d, _)| d.function == v.function)).cloned().collect();
    if views.is_empty() {
        return Vec::new();
    }
    let got = want(s, ctx, &at, &views).map(|(_, got)| got);
    let cells = |of: &dyn Fn(&Declared) -> bool| views.iter().position(of).and_then(|n| got.as_ref().map(|g: &Vec<Cells>| g[n].clone()));
    let mut out: Vec<Row> = named
        .iter()
        .map(|(d, kind)| {
            let read = cells(&|v| v.function == d.function && v.known(standard));
            Row { name: t(d.name).to_string(), value: read.map(|r| r.and_then(|c| c.get(d.at).map(|v| shown(s, at.chain, &token, *kind, v)).ok_or(Miss::Apart))) }
        })
        .collect();
    for v in views.iter().filter(|v| !v.known(standard)) {
        match cells(&|x| x == v) {
            Some(Err(miss)) => out.push(Row { name: v.function.clone(), value: Some(Err(miss)) }),
            read => {
                let read = read.and_then(Result::ok);
                let fields = v.fields();
                if fields.is_empty() {
                    out.push(Row { name: v.function.clone(), value: None });
                }
                out.extend(fields.iter().enumerate().map(|(n, (ty, name))| Row { name: plain_name(&v.function, name, ty), value: read.as_ref().and_then(|c| c.get(n)).map(|x| Ok(plain(x))) }));
            }
        }
    }
    out
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Reading,
    Is(Option<u64>),
}

fn phase_view(s: &Shell, i: usize) -> Option<(At, Declared, usize)> {
    let standard = crate::standards::of(&s.seats.get(i)?.code);
    let (function, cell) = standard?.phase?;
    let (at, all) = declared(s, i)?;
    Some((at, all.into_iter().find(|v| v.function == function && v.known(standard))?, cell))
}


pub fn phase(s: &mut Shell, ctx: Option<&dyn crate::work::Window>, i: usize) -> Phase {
    let Some((at, view, cell)) = phase_view(s, i) else { return Phase::Is(None) };
    match want(s, ctx, &at, std::slice::from_ref(&view)) {
        Some((true, got)) => Phase::Is(phase_in(&got, cell)),
        _ => Phase::Reading,
    }
}

pub fn phase_in(got: &[Cells], cell: usize) -> Option<u64> {
    got.first()?.as_ref().ok()?.get(cell)?.as_str()?.parse().ok()
}
