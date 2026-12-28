use galeed::json::Value;
use zikaron_core::json::Value as Core;

pub fn core(v: &Value) -> Core {
    match v {
        Value::Null => Core::Null,
        Value::Bool(b) => Core::Bool(*b),
        Value::Int(n) => Core::Int(*n),
        Value::Str(s) => Core::Str(s.clone()),
        Value::Arr(a) => Core::Arr(a.iter().map(core).collect()),
        Value::Obj(m) => Core::Obj(m.iter().map(|(k, x)| (k.clone(), core(x))).collect()),
    }
}

pub fn own(v: Core) -> Value {
    match v {
        Core::Null => Value::Null,
        Core::Bool(b) => Value::Bool(b),
        Core::Int(n) => Value::Int(n),
        Core::Str(s) => Value::Str(s),
        Core::Arr(a) => Value::Arr(a.into_iter().map(own).collect()),
        Core::Obj(m) => Value::Obj(m.into_iter().map(|(k, x)| (k, own(x))).collect()),
    }
}
