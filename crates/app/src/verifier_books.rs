use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct NoteFacts {
    pub moment: Option<u64>,
    pub keys: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct RefusalFacts {
    pub id: String,
    pub at: Option<u64>,
    pub place: String,
    pub signer: Option<String>,
    pub photos: usize,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PassFacts {
    pub id: String,
    pub terms: Option<(u64, u64, String)>,
    pub signer: Option<String>,
}

struct Checks {
    turn: u64,
    queue: Arc<Vec<crate::inbox::InRow>>,
    all: Arc<HashMap<String, galeed::json::Value>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Book {
    Inbox,
    Reports,
    Passes,
    Subscriptions,
    Protocols,
    Settings,
}

pub const ALL: &[Book] = &[Book::Inbox, Book::Reports, Book::Passes, Book::Subscriptions, Book::Protocols, Book::Settings];

pub struct Desk {
    pub for_seat: String,
    pub inbox: Arc<Result<crate::inbox::Read, String>>,
    pub reports: Arc<Result<Vec<(String, String, u64)>, String>>,
    pub passes: Arc<Result<Vec<(String, crate::passes::Issued, String)>, String>>,
    pub listed: Arc<Option<crate::served::Listed>>,
    pub rows: Arc<Result<Vec<crate::served::Row>, String>>,
    pub owed: Arc<Option<Vec<String>>>,
    pub cited: Arc<Result<(Vec<String>, Vec<crate::served::Cited>), String>>,
    pub library: Arc<Result<Vec<(crate::protocols::Row, bool)>, String>>,
    pub zikaron: Arc<Option<String>>,
    pub facts: Arc<HashMap<String, NoteFacts>>,
    pub relations: Arc<HashMap<String, crate::inbox::Relation>>,
    pub refusal_facts: Arc<Vec<RefusalFacts>>,
    pub pass_facts: Arc<Vec<PassFacts>>,
    checks: Mutex<Option<Checks>>,
    memo_facts: HashMap<String, NoteFacts>,
    memo_checks: Mutex<HashMap<(String, String, u64), galeed::json::Value>>,
    memo_refusals: HashMap<(String, String), RefusalFacts>,
    library_read: Result<Vec<crate::protocols::Row>, String>,
}

impl Default for Desk {
    fn default() -> Desk {
        let none = || String::new();
        Desk {
            for_seat: none(),
            inbox: Arc::new(Ok(crate::inbox::Read::default())),
            reports: Arc::new(Ok(Vec::new())),
            passes: Arc::new(Ok(Vec::new())),
            listed: Arc::new(None),
            rows: Arc::new(Ok(Vec::new())),
            owed: Arc::new(None),
            cited: Arc::new(Ok((Vec::new(), Vec::new()))),
            library: Arc::new(Ok(Vec::new())),
            zikaron: Arc::new(None),
            facts: Arc::new(HashMap::new()),
            relations: Arc::new(HashMap::new()),
            refusal_facts: Arc::new(Vec::new()),
            pass_facts: Arc::new(Vec::new()),
            checks: Mutex::new(None),
            memo_facts: HashMap::new(),
            memo_checks: Mutex::new(HashMap::new()),
            memo_refusals: HashMap::new(),
            library_read: Ok(Vec::new()),
        }
    }
}

pub struct Fetched {
    pub for_seat: String,
    pub books: Vec<Book>,
    inbox: Option<Result<crate::inbox::Read, String>>,
    reports: Option<Result<Vec<(String, String, u64)>, String>>,
    passes: Option<Result<Vec<(String, crate::passes::Issued, String)>, String>>,
    served: Option<(Option<crate::served::Listed>, Result<Vec<crate::served::Row>, String>, Option<Vec<String>>)>,
    library: Option<Result<Vec<crate::protocols::Row>, String>>,
    zikaron: Option<Option<String>>,
}

impl Desk {
    pub fn asks<'b>(&self, me: &str, books: &'b [Book]) -> &'b [Book] {
        if self.for_seat.eq_ignore_ascii_case(me) { books } else { ALL }
    }

    pub fn holds(&self, me: &str) -> bool {
        self.for_seat.eq_ignore_ascii_case(me)
    }

    pub fn fetch(data: &Path, me: &str, books: &[Book]) -> Fetched {
        let has = |b: Book| books.contains(&b);
        Fetched {
            for_seat: me.to_ascii_lowercase(),
            books: books.to_vec(),
            inbox: has(Book::Inbox).then(|| crate::inbox::read(data, me)),
            reports: has(Book::Reports).then(|| crate::reports::signed(data, me)),
            passes: has(Book::Passes).then(|| crate::passes::all(data, me)),
            served: has(Book::Subscriptions).then(|| (crate::served::listed(data, me), crate::served::rows(data, me), crate::served::owed(data, me))),
            library: has(Book::Protocols).then(|| crate::protocols::library(data, me)),
            zikaron: has(Book::Settings).then(|| crate::zikaron::settings_dir(data, me)),
        }
    }

    pub fn read(&mut self, data: &Path, me: &str, books: &[Book]) {
        let f = Desk::fetch(data, me, self.asks(me, books));
        self.take(f);
    }

    pub fn take(&mut self, f: Fetched) {
        let same = self.for_seat.eq_ignore_ascii_case(&f.for_seat);
        if !same {
            self.memo_facts.clear();
            self.memo_checks.lock().unwrap_or_else(|e| e.into_inner()).clear();
            self.memo_refusals.clear();
        }
        self.for_seat = f.for_seat;
        let books = f.books;
        if let Some(x) = f.inbox {
            self.inbox = Arc::new(x);
        }
        if let Some(x) = f.reports {
            self.reports = Arc::new(x);
        }
        if let Some(x) = f.passes {
            self.passes = Arc::new(x);
        }
        if let Some((listed, rows, owed)) = f.served {
            self.listed = Arc::new(listed);
            self.rows = Arc::new(rows);
            self.owed = Arc::new(owed);
        }
        if let Some(x) = f.library {
            self.library_read = x;
        }
        if let Some(x) = f.zikaron {
            self.zikaron = Arc::new(x);
        }
        let books: &[Book] = &books;
        let read_inbox = books.contains(&Book::Inbox);
        if read_inbox {
            let held = self.inbox.as_ref().as_ref().ok();
            let notes: &[crate::inbox::Note] = held.map(|i| i.notes.as_slice()).unwrap_or(&[]);
            let keys: HashMap<String, String> = notes.iter().map(|n| (n.hash.to_ascii_lowercase(), content_key(n))).collect();
            let mut memo = std::mem::take(&mut self.memo_facts);
            memo.retain(|k, _| keys.values().any(|x| x == k));
            let facts: HashMap<String, NoteFacts> = notes
                .iter()
                .map(|n| {
                    let key = keys[&n.hash.to_ascii_lowercase()].clone();
                    let f = memo.entry(key).or_insert_with(|| NoteFacts { moment: n.moment(), keys: crate::inbox::seat_keys(n) }).clone();
                    (n.hash.to_ascii_lowercase(), f)
                })
                .collect();
            self.memo_facts = memo;
            self.facts = Arc::new(facts);
            let mut memo = std::mem::take(&mut self.memo_refusals);
            let mut kept: HashMap<(String, String), RefusalFacts> = HashMap::new();
            let refusals: Vec<RefusalFacts> = held
                .map(|i| {
                    i.refusals
                        .iter()
                        .map(|k| {
                            let note = i.find(&k.note_hash);
                            let key = (crate::passes::digest(&k.bytes), note.map(|n| keys[&n.hash.to_ascii_lowercase()].clone()).unwrap_or_default());
                            let f = memo.remove(&key).unwrap_or_else(|| {
                                let (signer, photos) = crate::inbox::refusal_fields(k);
                                RefusalFacts { id: k.id(), at: note.and_then(|n| crate::inbox::refusal_at_of(n, k)), place: crate::inbox::refusal_place_of(k), signer, photos }
                            });
                            kept.insert(key, f.clone());
                            f
                        })
                        .collect()
                })
                .unwrap_or_default();
            self.memo_refusals = kept;
            self.refusal_facts = Arc::new(refusals);
        }
        if books.contains(&Book::Passes) {
            self.pass_facts = Arc::new(match self.passes.as_ref() {
                Ok(all) => all.iter().map(|(_, i, _)| PassFacts { id: i.hash(), terms: crate::passes::terms(&i.pass), signer: crate::passes::signer(&i.pass) }).collect(),
                Err(_) => Vec::new(),
            });
        }
        let notes: &[crate::inbox::Note] = self.inbox.as_ref().as_ref().map(|i| i.notes.as_slice()).unwrap_or(&[]);
        if books.iter().any(|b| matches!(b, Book::Inbox | Book::Subscriptions)) {
            self.cited = Arc::new(match self.inbox.as_ref() {
                Ok(i) => Ok(crate::served::cited_of(self.listed.as_ref().as_ref(), &i.notes, |h| self.facts.get(&h.to_ascii_lowercase()).map(|f| f.moment))),
                Err(e) => Err(e.clone()),
            });
            let tracks = self.inbox.as_ref().as_ref().map(|i| i.tracks.as_slice()).unwrap_or(&[]);
            let none = Vec::new();
            self.relations = Arc::new(
                notes
                    .iter()
                    .map(|n| {
                        let keys = self.facts.get(&n.hash.to_ascii_lowercase()).map_or(&none, |f| &f.keys);
                        (n.hash.to_ascii_lowercase(), crate::inbox::relation_by(self.listed.as_ref().as_ref(), tracks, n, keys))
                    })
                    .collect(),
            );
        }
        if books.iter().any(|b| matches!(b, Book::Inbox | Book::Protocols)) {
            let named: Vec<String> = notes.iter().map(|n| n.protocol.clone()).collect();
            self.library = Arc::new(self.library_read.clone().map(|l| crate::protocols::table_of(l, &named)));
        }
        if read_inbox {
            *self.checks.lock().unwrap_or_else(|e| e.into_inner()) = None;
        }
    }

    fn checks(&self, data: &Path, now: u64) -> (Arc<Vec<crate::inbox::InRow>>, Arc<HashMap<String, galeed::json::Value>>) {
        let notes: &[crate::inbox::Note] = self.inbox.as_ref().as_ref().map(|i| i.notes.as_slice()).unwrap_or(&[]);
        let turn = crate::inbox::checks_turn(notes, now);
        let mut held = self.checks.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(c) = held.as_ref().filter(|c| c.turn == turn) {
            return (c.queue.clone(), c.all.clone());
        }
        let mut memo = self.memo_checks.lock().unwrap_or_else(|e| e.into_inner());
        let mut kept: HashMap<(String, String, u64), galeed::json::Value> = HashMap::new();
        let all: HashMap<String, galeed::json::Value> = notes
            .iter()
            .map(|n| {
                let key = (content_key(n), n.current.clone().unwrap_or_default(), crate::inbox::checks_turn(std::slice::from_ref(n), now));
                let v = memo.remove(&key).unwrap_or_else(|| crate::inbox::six_checks(data, &self.for_seat, n, now));
                kept.insert(key, v.clone());
                (n.hash.to_ascii_lowercase(), v)
            })
            .collect();
        *memo = kept;
        drop(memo);
        let queue = Arc::new(crate::inbox::ordered_of(notes.iter().filter(|n| !n.abandoned).map(|n| crate::inbox::InRow { result: all.get(&n.hash.to_ascii_lowercase()).cloned().unwrap_or(galeed::json::Value::Null), note: n.clone() }).collect()));
        let all = Arc::new(all);
        *held = Some(Checks { turn, queue: queue.clone(), all: all.clone() });
        (queue, all)
    }

    pub fn queue(&self, data: &Path, now: u64) -> Arc<Vec<crate::inbox::InRow>> {
        self.checks(data, now).0
    }

    pub fn checks_of(&self, data: &Path, now: u64, hash: &str) -> Option<galeed::json::Value> {
        self.checks(data, now).1.get(&hash.to_ascii_lowercase()).cloned()
    }

    pub fn facts_of(&self, hash: &str) -> Option<&NoteFacts> {
        self.facts.get(&hash.to_ascii_lowercase())
    }

    pub fn relation_of(&self, hash: &str) -> crate::inbox::Relation {
        self.relations.get(&hash.to_ascii_lowercase()).cloned().unwrap_or(crate::inbox::Relation::ListUnread)
    }
}

fn content_key(n: &crate::inbox::Note) -> String {
    let audit = n.audit.as_ref().and_then(|a| galeed::json::canonical(a).ok()).map(|b| crate::passes::digest(&b)).unwrap_or_default();
    format!("{}:{audit}", n.hash.to_ascii_lowercase())
}

pub fn after_desk(what: crate::work::DeskWhat) -> &'static [Book] {
    use crate::work::DeskWhat;
    match what {
        DeskWhat::Pass => &[Book::Passes],
        DeskWhat::Abandon | DeskWhat::Refusal => &[Book::Inbox],
        DeskWhat::Gate => &[Book::Inbox, Book::Reports],
        DeskWhat::Sign | DeskWhat::Commit => &[Book::Reports, Book::Inbox],
        DeskWhat::Service => &[Book::Subscriptions],
        DeskWhat::Migrate => ALL,
        DeskWhat::Align | DeskWhat::Carry => &[Book::Subscriptions],
    }
}

pub fn after_record(name: &str) -> &'static [Book] {
    match name {
        "ImportDispatch" => &[Book::Inbox],
        "SaveProtocol" => &[Book::Protocols],
        "ShelveInvitation" | "ReceiveRequest" => &[Book::Subscriptions],
        "SetKitDir" => &[Book::Settings],
        _ => &[],
    }
}

pub const AFTER_READ_OR_DOOR: &[Book] = ALL;
