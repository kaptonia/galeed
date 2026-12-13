use galeed::json::Value;

pub fn call_params(to: &[u8; 20], data: &[u8], at: &str) -> Value {
    Value::Arr(vec![
        Value::Obj(vec![("data".into(), Value::Str(galeed::hexform::encode(data))), ("to".into(), Value::Str(galeed::hexform::encode(to)))]),
        Value::Str(at.to_string()),
    ])
}
