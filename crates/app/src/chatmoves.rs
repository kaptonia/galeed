use galeed::json::Value;

const KEPT: usize = 8;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Motion {
    stamp: u64,
    place: String,
    rows: Vec<Row>,
    pub entered: Option<(String, u64)>,
    pub ticked: Vec<(String, u64)>,
    pub stepped: Vec<(String, u64)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Row {
    id: String,
    sending: bool,
    landed: bool,
    step: String,
}

fn text(v: &Value, k: &str) -> String {
    v.get(k).and_then(Value::as_str).unwrap_or_default().to_string()
}

fn rows_of(list: &Value) -> Vec<Row> {
    let Some(Value::Arr(ms)) = list.get("messages") else { return Vec::new() };
    ms.iter()
        .filter(|m| m.get("system").is_none() && !text(m, "id").is_empty())
        .map(|m| {
            let d = m.get("delivery").cloned().unwrap_or(Value::Null);
            let to = match d.get("to") {
                Some(Value::Arr(a)) => a.clone(),
                _ => Vec::new(),
            };
            Row {
                id: text(m, "id"),
                sending: d.get("sending") == Some(&Value::Bool(true)),
                landed: to.iter().any(|r| matches!(text(r, "state").as_str(), "delivered" | "received")),
                step: m.get("evidence").map(|e| text(e, "state")).unwrap_or_default(),
            }
        })
        .collect()
}

impl Motion {
    pub fn after(&mut self, place: &str, list: Option<&Value>) {
        let Some(list) = list else { return };
        let after = rows_of(list);
        if after == self.rows && place == self.place {
            return;
        }
        if !moves() || place != self.place {
            self.entered = None;
            self.ticked.clear();
            self.stepped.clear();
            self.place = place.to_string();
            self.rows = after;
            return;
        }
        let before = std::mem::take(&mut self.rows);
        if let Some(r) = after.iter().rev().find(|r| !before.iter().any(|b| b.id == r.id)) {
            self.stamp += 1;
            self.entered = Some((r.id.clone(), self.stamp));
        }
        for r in &after {
            let Some(b) = before.iter().find(|b| b.id == r.id) else { continue };
            if b.sending && !r.sending && r.landed {
                self.stamp += 1;
                self.ticked.push((r.id.clone(), self.stamp));
            }
            if !r.step.is_empty() && !b.step.is_empty() && r.step != b.step {
                self.stamp += 1;
                self.stepped.push((r.id.clone(), self.stamp));
            }
        }
        let keep = |v: &mut Vec<(String, u64)>| {
            v.retain(|(id, _)| after.iter().any(|r| r.id == *id));
            let over = v.len().saturating_sub(KEPT);
            v.drain(..over);
        };
        keep(&mut self.ticked);
        keep(&mut self.stepped);
        self.rows = after;
    }
}

fn moves() -> bool {
    true
}


#[cfg(test)]
mod tests {
    use super::*;

    fn msg(id: &str, sending: bool, state: &str) -> Value {
        Value::Obj(vec![
            ("delivery".into(), Value::Obj(vec![("sending".into(), Value::Bool(sending)), ("to".into(), Value::Arr(vec![Value::Obj(vec![("state".into(), Value::Str(state.into()))])]))])),
            ("id".into(), Value::Str(id.into())),
        ])
    }

    fn page(rows: Vec<Value>) -> Value {
        Value::Obj(vec![("messages".into(), Value::Arr(rows))])
    }

    #[test]
    fn a_letter_entered_moves_once_and_its_landing_only_turns_its_mark() {
        let mut m = Motion::default();
        m.after("c:all", Some(&page(vec![msg("a", false, "")])));
        assert_eq!(m.entered, None, "victim: one who opens an order and sees every old letter bounce in");
        m.after("c:all", Some(&page(vec![msg("a", false, ""), msg("b", true, "sending")])));
        let e = m.entered.clone().expect("the letter just sent enters");
        assert_eq!(e.0, "b");
        m.after("c:all", Some(&page(vec![msg("a", false, ""), msg("b", false, "delivered")])));
        assert_eq!(m.entered.as_ref().map(|x| x.1), Some(e.1), "victim: one whose own letter bounces a second time when it lands");
        assert_eq!(m.ticked.iter().map(|(id, _)| id.as_str()).collect::<Vec<_>>(), vec!["b"], "the landing turns the mark");
        m.after("c:all", Some(&page(vec![msg("a", false, ""), msg("b", false, "delivered"), msg("c", false, ""), msg("d", false, "")])));
        assert_eq!(m.entered.as_ref().map(|x| x.0.as_str()), Some("d"), "several at once move only the last");
        m.after("other:all", Some(&page(vec![msg("x", false, "")])));
        assert_eq!(m.entered, None, "another order opened moves nothing");
    }
}
