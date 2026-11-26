use super::*;

pub const ACTION_FUNCTION: &str = "function";
pub const ACTION_INPUTS: &str = "inputs";
pub const ACTION_TARGET: &str = "target";
pub const DECL_SHAPE: &str = "shape";
pub const QUOTE_BYTES: &str = "studio.quotes.bytes";
pub const QUOTE_CLOCK: &str = "studio.quotes.clock-unset";

pub fn action_fault(function: &str, inputs: &str, target: &str) -> Option<&'static str> {
    if function.trim().is_empty() {
        return Some(ACTION_FUNCTION);
    }
    if galeed_venue::abi::tuple_types(inputs).is_none() {
        return Some(ACTION_INPUTS);
    }
    (!n::S_TARGETS.contains(&target)).then_some(ACTION_TARGET)
}

pub fn submitter_fault(address: &str) -> bool {
    !galeed::hexform::is_hex20(&address.to_ascii_lowercase())
}

pub fn quote_faults(type_string: &str, cells: &[String]) -> Vec<(usize, &'static str)> {
    let Some(fields) = galeed_venue::abi::tuple_types(type_string) else { return vec![(0, QUOTE_BYTES)] };
    let zero = |c: &str| {
        let t = c.trim();
        t.is_empty() || t.bytes().all(|b| b == b'0')
    };
    let unset: Vec<usize> = (0..fields.len()).filter(|i| galeed_venue::quote::field::CLOCKS.contains(&fields[*i].1.as_str()) && cells.get(*i).is_some_and(|c| zero(c))).collect();
    let mut bad = Vec::new();
    if fields.len() != cells.len() {
        bad.push((fields.len().min(cells.len()), QUOTE_BYTES));
    } else if let Some(i) = fields.iter().zip(cells).enumerate().find_map(|(i, ((ty, _), c))| {
        let c = if unset.contains(&i) { "0" } else { c.as_str() };
        galeed_venue::abi::encode_word(ty, c).is_none().then_some(i)
    }) {
        bad.push((i, QUOTE_BYTES));
    }
    bad.extend(unset.into_iter().map(|i| (i, QUOTE_CLOCK)));
    bad
}

pub const R_VENUE_CODE: &str = "venue-code-mismatch";
pub const R_VENUE_NO_CODE: &str = "venue-no-code";

pub fn code_refusal(at: &str, got: galeed_venue::deployment::Recognised) -> Option<(String, Option<String>)> {
    use galeed_venue::deployment::Recognised;
    match got {
        Recognised::Yes { .. } => None,
        Recognised::RedLine { want, got, .. } => Some((R_VENUE_CODE.to_string(), Some(format!("{at} · {want} → {got}")))),
        Recognised::NoCode { .. } => Some((R_VENUE_NO_CODE.to_string(), Some(at.to_string()))),
        Recognised::Unavailable { reading, .. } => Some((reading, None)),
    }
}

pub fn reads_at(item: &Value) -> Option<String> {
    [n::S_CONTRACT, n::S_REFERENCE].iter().find_map(|k| item.get(k).and_then(Value::as_str)).map(|a| a.trim().to_ascii_lowercase()).filter(|a| !a.is_empty())
}

pub fn venue_decl_faults(items: &[Value]) -> Vec<(usize, usize, &'static str)> {
    let mut bad = Vec::new();
    let s = |v: &Value, k: &str| match v.get(k) {
        None => Ok(String::new()),
        Some(Value::Str(x)) => Ok(x.clone()),
        Some(_) => Err(DECL_SHAPE),
    };
    for (k, item) in items.iter().enumerate() {
        match item.get(n::S_ACTIONS) {
            None => {}
            Some(Value::Arr(rows)) => {
                for (i, r) in rows.iter().enumerate() {
                    let fault = match (r, s(r, galeed_venue::read::view_key::FUNCTION), s(r, galeed_venue::read::view_key::INPUT), s(r, n::S_TARGET)) {
                        (Value::Obj(_), Ok(f), Ok(inputs), Ok(t)) => action_fault(&f, &inputs, &t),
                        _ => Some(DECL_SHAPE),
                    };
                    if let Some(f) = fault {
                        bad.push((k, i, f));
                    }
                }
            }
            Some(_) => bad.push((k, 0, DECL_SHAPE)),
        }
        match item.get(n::S_SUBMITTERS) {
            None => {}
            Some(Value::Arr(rows)) => {
                for (i, r) in rows.iter().enumerate() {
                    match r.as_str() {
                        Some(a) if !submitter_fault(a) => {}
                        _ => bad.push((k, i, DECL_SHAPE)),
                    }
                }
            }
            Some(_) => bad.push((k, 0, DECL_SHAPE)),
        }
    }
    bad
}


pub fn on_chain_faults(net: &Net, items: &[Value], quotes: Option<&Value>) -> Result<Option<Value>, Misuse> {
    let chain_of = |v: &Value| match v.get(KEY_CHAIN_ID) {
        Some(Value::Int(c)) => Some(*c),
        _ => None,
    };
    let places: Vec<(u64, String)> = items.iter().filter_map(|item| Some((chain_of(item)?, reads_at(item)?))).collect();
    let mut chains: Vec<u64> = places.iter().map(|(c, _)| *c).collect();
    chains.sort_unstable();
    chains.dedup();
    for chain in chains {
        let eps = net.endpoints(&[chain])?;
        let ats: Vec<String> = places.iter().filter(|(c, _)| *c == chain).map(|(_, a)| a.clone()).collect();
        deployment::codes_ahead(&net.wire, &eps, chain, &ats);
    }
    for item in items {
        let (Some(at), Some(chain)) = (reads_at(item), chain_of(item)) else { continue };
        let code = item.get(n::S_CODE_HASH).and_then(Value::as_str).unwrap_or_default().trim().to_ascii_lowercase();
        let eps = net.endpoints(&[chain])?;
        if let Some((name, detail)) = code_refusal(&at, deployment::recognise(&net.wire, &eps, chain, &at, &code)) {
            let mut more = vec![(n::K_CONTRACT, cmd::s(&at))];
            more.extend(detail.map(|d| (n::K_DETAIL, cmd::s(&d))));
            return Ok(Some(cmd::refused_by(crate::codes::Reason::DeskRule, &name, more)));
        }
    }
    let Some(Value::Obj(quotes)) = quotes else { return Ok(None) };
    for (key, hex) in quotes {
        let mut parts = key.split(':');
        let (Some(chain), Some(subject)) = (parts.next().and_then(|c| c.parse::<u64>().ok()), parts.next().map(str::to_ascii_lowercase)) else { continue };
        let at = if hexform::is_hex20(&subject) {
            Some(subject)
        } else {
            items.iter().find(|i| chain_of(i) == Some(chain) && i.get(n::S_CODE_HASH).and_then(Value::as_str).is_some_and(|c| c.eq_ignore_ascii_case(&subject))).and_then(reads_at)
        };
        let unread = |more: Vec<(&str, Value)>| cmd::refused(crate::codes::Reason::VenueRead, [vec![(n::K_QUOTE_KEY, cmd::s(key))], more].concat());
        let Some(at) = at else { return Ok(Some(unread(vec![]))) };
        let eps = net.endpoints(&[chain])?;
        read::types_together(&net.wire, &eps, chain, std::slice::from_ref(&at));
        let type_string = match read::type_strings(&net.wire, &eps, chain, &at) {
            Ok(t) => t.value.0,
            Err(e) => return Ok(Some(cmd::read_refused(crate::codes::Reason::VenueRead, &e, vec![(n::K_QUOTE_KEY, cmd::s(key))]))),
        };
        let bytes = hex.as_str().map(hexform::decode_form).unwrap_or_default();
        let faults = match galeed_venue::quote::cells_of(&type_string, &bytes) {
            Some(cells) => quote_faults(&type_string, &cells),
            None => vec![(0, QUOTE_BYTES)],
        };
        if let Some((cell, why)) = faults.first() {
            return Ok(Some(cmd::refused_by(crate::codes::Reason::DeskRule, why, vec![(n::K_QUOTE_KEY, cmd::s(key)), (n::K_QUOTE_TYPE, cmd::s(&type_string)), (n::K_CELL, Value::Int(*cell as u64))])));
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_declarations_beside_the_views_are_judged_once() {
        assert_eq!(action_fault("", "(uint256 a)", "venue"), Some(ACTION_FUNCTION));
        assert_eq!(action_fault("rule", "(uint256", "venue"), Some(ACTION_INPUTS));
        assert_eq!(action_fault("rule", "(uint256 a)", "elsewhere"), Some(ACTION_TARGET));
        assert_eq!(action_fault("rule", "(uint256 a)", n::S_TARGETS[0]), None);
        assert!(submitter_fault("0x12"));
        assert!(submitter_fault(" "), "a blank entry is no address");
        assert!(!submitter_fault("0x00000000000000000000000000000000000000AA"));
        let ty = "(uint64 rulingWindow,uint64 offerWindow,uint16 feeBps)";
        let cells = |r: &str, o: &str, f: &str| vec![r.to_string(), o.to_string(), f.to_string()];
        assert_eq!(quote_faults(ty, &cells("86400", "3600", "25")), vec![]);
        assert_eq!(quote_faults(ty, &cells("0", "3600", "25")), vec![(0, QUOTE_CLOCK)], "a clock at zero is not set");
        assert_eq!(quote_faults(ty, &cells("86400", "", "25")), vec![(1, QUOTE_CLOCK)], "an empty clock is not set, never a cell that does not encode");
        assert_eq!(quote_faults(ty, &cells("86400", "3600", "seventy")), vec![(2, QUOTE_BYTES)]);
        assert_eq!(quote_faults("(uint64", &cells("1", "1", "1")), vec![(0, QUOTE_BYTES)]);
        let item = |actions: Value, subs: Value| Value::Obj(vec![(n::S_ACTIONS.to_string(), actions), (n::S_SUBMITTERS.to_string(), subs)]);
        let call = |f: &str| Value::Obj(vec![(galeed_venue::read::view_key::FUNCTION.to_string(), Value::Str(f.into())), (galeed_venue::read::view_key::INPUT.to_string(), Value::Str("(uint256 a)".into())), (n::S_TARGET.to_string(), Value::Str(n::S_TARGETS[0].into()))]);
        assert_eq!(venue_decl_faults(&[item(Value::Arr(vec![call("rule"), call(" ")]), Value::Arr(vec![Value::Str("0x12".into())]))]), vec![(0, 1, ACTION_FUNCTION), (0, 0, DECL_SHAPE)]);
        assert_eq!(venue_decl_faults(&[item(Value::Str("x".into()), Value::Arr(vec![]))]), vec![(0, 0, DECL_SHAPE)], "actions other than an array is out of shape");
    }

    #[test]
    fn an_extra_submitter_is_an_address_as_it_stands() {
        let a = "0x1111111111111111111111111111111111111111";
        assert!(!submitter_fault(a));
        assert!(!submitter_fault("0xABCDEF1111111111111111111111111111111111"), "大小写不论");
        for bad in ["", " ", &format!(" {a}"), &format!("{a} "), "0x12"] {
            assert!(submitter_fault(bad), "{bad:?}");
        }
    }
}
