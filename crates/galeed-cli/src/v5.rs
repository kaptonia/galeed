use crate::cmd::{self, Misuse, Opts, Spec, Verb};
use crate::names as n;
use crate::zikaron::{self, Found};
use galeed::json::Value;

pub(crate) const SPEC: Spec = Spec { single: &[n::O_DATA, n::O_ROOT, n::O_VAULT], multi: &[], dirs: &[], switches: &[] };

pub(crate) fn find(o: &Opts) -> Verb {
    Ok(find_face(&discover(o)?))
}

pub(crate) fn kits(o: &Opts) -> Verb {
    Ok(kits_face(&discover(o)?))
}

fn settings_dir(o: &Opts) -> Result<Option<String>, Misuse> {
    let (Some(data), Some(root)) = (o.get(n::O_DATA), o.get(n::O_ROOT)) else { return Ok(None) };
    let data = cmd::path(data)?;
    let root = cmd::address(root)?;
    Ok(galeed_store::identity::read_settings(&data, &root).ok().and_then(|v| v.get(n::SET_ZIKARON_DIR).and_then(Value::as_str).map(str::to_string)))
}

fn discover(o: &Opts) -> Result<Found, Misuse> {
    let home = galeed_os::app_data_root().map_err(|_| Misuse::new(crate::codes::Reason::Unreadable, crate::out::Subject::Program, crate::out::Said::NoHome))?;
    let typed = settings_dir(o)?;
    Ok(zikaron::find(&home, typed.as_deref()))
}

fn head(found: &Found) -> Vec<(&'static str, Value)> {
    let (dir, layer, count) = match found {
        Found::At { dir, layer, kits } => (Value::Str(dir.display().to_string()), Value::Str(layer.name().to_string()), Value::Int(*kits as u64)),
        _ => (Value::Null, Value::Null, Value::Int(0)),
    };
    let pointer = match found {
        Found::PointerStale { pointer } => Value::Str(pointer.display().to_string()),
        _ => Value::Null,
    };
    vec![
        (n::K_ABSENT, found.absent().map_or(Value::Null, |a| Value::Str(a.to_string()))),
        (n::K_CONNECTED, Value::Bool(found.connected())),
        (n::K_DIR, dir),
        (n::K_KIT_COUNT, count),
        (n::K_LAYER, layer),
        (n::K_OK, Value::Bool(true)),
        (n::K_POINTER, pointer),
    ]
}

fn silent_absence(found: &Found) -> bool {
    !found.connected()
}


fn find_face(found: &Found) -> Value {
    cmd::obj(head(found))
}

fn kits_face(found: &Found) -> Value {
    if silent_absence(found) {
        let mut m = vec![(n::K_OK, Value::Bool(false)), (n::K_REASON, cmd::s(crate::codes::Reason::KitAbsent.as_str()))];
        m.extend(head(found).into_iter().filter(|(k, _)| *k != n::K_OK));
        return cmd::obj(m);
    }
    let mut m = head(found);
    m.push((n::K_KITS, Value::Arr(zikaron::kits(found))));
    m.push((n::K_READ, Value::Arr(zikaron::read_listed(found))));
    cmd::obj(m)
}
