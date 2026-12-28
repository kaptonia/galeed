use crate::rpc::Trouble;
use crate::wire::W;
use crate::json::Value;
use crate::judge_own::beside;

pub use zikaron_anchor::judge::*;

pub fn compare_by(tables: FactTables) -> bool {
    crate::here();
    zikaron_anchor::judge::compare_by(tables)
}

fn cut(method: &str, w: W) -> W {
    match beside(method) {
        Some(facts) => crate::judge_own::project(&w, facts),
        None => w,
    }
}

fn each_cut<E>(method: &str, answers: Vec<(String, Result<W, E>)>) -> Vec<(String, Result<W, E>)> {
    answers.into_iter().map(|(n, a)| (n, a.map(|w| cut(method, w)))).collect()
}

pub fn rule_of(method: &str, params: &Value) -> Rule {
    crate::here();
    beside(method).map_or_else(|| zikaron_anchor::judge::rule_of(method, params), Rule::Facts)
}


pub fn facts_of(method: &str, params: &Value) -> Option<&'static [&'static str]> {
    crate::here();
    beside(method).or_else(|| zikaron_anchor::judge::facts_of(method, params))
}

pub fn maybe_of(method: &str) -> &'static [&'static str] {
    crate::here();
    zikaron_anchor::judge::maybe_of(method)
}

pub fn read_as_decided(method: &str, params: &Value, w: &W) -> Option<Value> {
    crate::here();
    zikaron_anchor::judge::read_as_decided(method, params, &cut(method, w.clone()))
}

pub fn unreadable(method: &str, params: &Value, w: &W) -> Option<Missing> {
    crate::here();
    zikaron_anchor::judge::unreadable(method, params, &cut(method, w.clone()))
}

pub fn judge(method: &str, params: &Value, answers: Vec<(String, Result<W, Trouble>)>) -> Result<Judged, NoReading> {
    crate::here();
    galeed::marks::mark(galeed::marks::Feature::A5);
    zikaron_anchor::judge::judge(method, params, each_cut(method, answers))
}

pub fn judge_read(method: &str, params: &Value, answers: Vec<(String, Result<W, Missing>)>) -> Result<Judged, NoReading> {
    crate::here();
    galeed::marks::mark(galeed::marks::Feature::A5);
    zikaron_anchor::judge::judge_read(method, params, each_cut(method, answers))
}

pub fn judge_settled(method: &str, params: &Value, answers: Vec<(String, Result<W, Missing>)>) -> Result<Judged, NoReading> {
    crate::here();
    galeed::marks::mark(galeed::marks::Feature::A5);
    zikaron_anchor::judge::judge_settled(method, params, each_cut(method, answers))
}

pub fn enough_of(method: &str, params: &Value) -> Enough {
    crate::here();
    zikaron_anchor::judge::enough_of(method, params)
}

pub fn enough(method: &str, params: &Value, arrived: &[(String, Result<W, Missing>)], floor: Option<u64>) -> bool {
    crate::here();
    zikaron_anchor::judge::enough(method, params, &each_cut(method, arrived.to_vec()), floor)
}
