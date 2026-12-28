use galeed::json::Value;

pub use zikaron_anchor::wire::*;

pub fn value_of(w: &W) -> Option<Value> {
    to_core(w).map(crate::form::own)
}

pub fn written(v: &Value) -> W {
    from_core(&crate::form::core(v))
}
