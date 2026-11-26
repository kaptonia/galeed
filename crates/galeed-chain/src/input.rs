use galeed::json::Value;

pub fn assemble(fragment: &Value, root: &str) -> Option<Value> {
    let input = Value::Obj(vec![
        ("anchors".to_string(), fragment.get("anchors").cloned().unwrap_or(Value::Arr(Vec::new()))),
        ("basis".to_string(), fragment.get("basis").cloned()?),
        ("root".to_string(), Value::Str(root.to_string())),
    ]);
    galeed::audit::read_input(&input).map(|_| input)
}
