use super::*;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ViewRow {
    pub label: String,
    pub function: String,
    pub input: String,
    pub returns: String,
    pub role: String,
    pub at: usize,
    pub target: String,
}

pub const VIEW_CHARSET: &str = "charset";
pub const VIEW_ROLE: &str = "role";
pub const VIEW_TARGET: &str = "target";
pub const VIEW_ROLE_TWICE: &str = "role-twice";
pub const VIEW_ROLE_TYPE: &str = "role-type";
pub const VIEW_AT: &str = "at";
pub const VIEW_SHAPE: &str = "shape";

pub fn view_row(v: &Value) -> Result<ViewRow, &'static str> {
    let Value::Obj(_) = v else { return Err(VIEW_SHAPE) };
    let s = |k: &str| match v.get(k) {
        None => Ok(String::new()),
        Some(Value::Str(x)) => Ok(x.clone()),
        Some(_) => Err(VIEW_SHAPE),
    };
    Ok(ViewRow {
        label: s(galeed_venue::read::view_key::LABEL)?,
        function: s(galeed_venue::read::view_key::FUNCTION)?,
        input: s(galeed_venue::read::view_key::INPUT)?,
        returns: s(galeed_venue::read::view_key::RETURNS)?,
        role: s(n::S_ROLE)?,
        at: match v.get(n::S_AT) {
            None => 0,
            Some(Value::Int(i)) => usize::try_from(*i).map_err(|_| VIEW_SHAPE)?,
            Some(_) => return Err(VIEW_SHAPE),
        },
        target: s(n::S_TARGET)?,
    })
}

pub fn view_faults(views: &[ViewRow]) -> Vec<(usize, &'static str)> {
    let mut bad = Vec::new();
    for (i, v) in views.iter().enumerate() {
        if ![&v.label, &v.function, &v.input, &v.returns].iter().all(|x| galeed::json::is_skeleton(x)) {
            bad.push((i, VIEW_CHARSET));
            continue;
        }
        if !n::VIEW_ROLES.contains(&v.role.as_str()) {
            bad.push((i, VIEW_ROLE));
            continue;
        }
        if !n::S_TARGETS.contains(&v.target.as_str()) {
            bad.push((i, VIEW_TARGET));
            continue;
        }
        if !n::ROLE_MANY.contains(&v.role.as_str()) && views.iter().take(i).any(|w| w.role == v.role) {
            bad.push((i, VIEW_ROLE_TWICE));
            continue;
        }
        match galeed_venue::abi::tuple_types(&v.returns) {
            Some(t) if v.at < t.len() => {
                if !role_fits(&v.role, &t[v.at].0) {
                    bad.push((i, VIEW_ROLE_TYPE));
                }
            }
            _ => bad.push((i, VIEW_AT)),
        }
    }
    bad
}

fn role_fits(role: &str, ty: &str) -> bool {
    let num = ty.starts_with("uint") || ty.starts_with("int");
    match role {
        r if r == n::ROLE_AMOUNT_CAP || r == n::ROLE_RATE_AT => num,
        _ => true,
    }
}

pub fn venue_view_faults(items: &[Value]) -> Vec<(usize, usize, &'static str)> {
    let mut bad = Vec::new();
    for (k, item) in items.iter().enumerate() {
        let rows = match item.get(n::S_VIEWS) {
            None => continue,
            Some(Value::Arr(a)) => a,
            Some(_) => {
                bad.push((k, 0, VIEW_SHAPE));
                continue;
            }
        };
        let read: Vec<Result<ViewRow, &'static str>> = rows.iter().map(view_row).collect();
        let shaped: Vec<(usize, &'static str)> = read.iter().enumerate().filter_map(|(i, r)| r.as_ref().err().map(|e| (i, *e))).collect();
        if !shaped.is_empty() {
            bad.extend(shaped.into_iter().map(|(i, why)| (k, i, why)));
            continue;
        }
        let ok: Vec<ViewRow> = read.into_iter().flatten().collect();
        bad.extend(view_faults(&ok).into_iter().map(|(i, why)| (k, i, why)));
    }
    bad
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(role: &str, returns: &str, at: usize) -> ViewRow {
        ViewRow { label: "l".into(), function: "f".into(), input: "none".into(), returns: returns.into(), role: role.into(), at, target: "venue".into() }
    }

    #[test]
    fn a_view_declaration_is_judged_once_for_every_door() {
        assert!(view_faults(&[row("rateAt", "(uint256 a)", 0)]).is_empty());
        assert_eq!(view_faults(&[row("litigationFee", "(uint256 a)", 0)]), vec![(0, VIEW_ROLE)], "退役角色具名拒");
        assert_eq!(view_faults(&[row("amountCap", "(uint256 a)", 0), row("amountCap", "(uint256 b)", 0)]), vec![(1, VIEW_ROLE_TWICE)]);
        assert_eq!(view_faults(&[row("rateAt", "(bool a)", 0)]), vec![(0, VIEW_ROLE_TYPE)]);
        assert_eq!(view_faults(&[row("none", "(uint256 a)", 3)]), vec![(0, VIEW_AT)]);
        let item = galeed::json::read_open(br#"{"views":[{"at":0,"function":"feeQuoted","input":"none","label":"x","returns":"(uint256 lf)","role":"litigationFee","target":"venue"}]}"#).unwrap();
        assert_eq!(venue_view_faults(&[item]), vec![(0, 0, VIEW_ROLE)]);
    }

    #[test]
    fn a_view_declaration_is_judged_as_it_mints() {
        let item = |views: &str| galeed::json::read_open(format!(r#"{{"views":{views}}}"#).as_bytes()).unwrap();
        let good = r#"{"at":0,"function":"capOf","input":"none","label":"x","returns":"(uint256 c)","role":"amountCap","target":"venue"}"#;
        assert!(venue_view_faults(&[item(&format!("[{good}]"))]).is_empty(), "合形照收");
        assert_eq!(venue_view_faults(&[item(&format!("[{}]", good.replace(r#""at":0"#, r#""at":"1""#)))]), vec![(0, 0, VIEW_SHAPE)], "字串的位");
        assert_eq!(venue_view_faults(&[item(good)]), vec![(0, 0, VIEW_SHAPE)], "views 不是数组");
        assert_eq!(venue_view_faults(&[item("[1]")]), vec![(0, 0, VIEW_SHAPE)], "行不是对象");
        assert_eq!(venue_view_faults(&[item(&format!("[{}]", good.replace(r#""label":"x""#, r#""label":7"#)))]), vec![(0, 0, VIEW_SHAPE)], "格不是字串");
        let absent = galeed::json::read_open(br#"{"contract":"0x00"}"#).unwrap();
        assert!(venue_view_faults(&[absent]).is_empty(), "不带 views 即无声明");
    }
}
