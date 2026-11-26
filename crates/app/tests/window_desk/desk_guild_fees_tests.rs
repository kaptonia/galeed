use super::*;
use galeed::json::Value;

fn version(entry: &str, track: &str, venue: &str) -> crate::amanah::Version {
    let body = Value::Obj(vec![(crate::amanah::member::QUOTES.to_string(), Value::Obj(vec![(format!("31337:{venue}"), Value::Str("0x".into()))]))]);
    crate::amanah::Version { entry_id: entry.into(), seq: 1, version: 1, text_sha256: String::new(), track: track.into(), body }
}

#[test]
fn a_guilds_fees_are_the_venues_of_the_version_this_seat_follows_on_that_guild() {
    let (a, b) = ("0xaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", "0xbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb");
    let versions = vec![version("e1", "galeed:guild:1:0x01", a), version("e2", "galeed:guild:1:0x02", b)];
    let m = |entry: &str, pointer: &str| Membership { pointer: pointer.into(), my_version: 1, my_sha256: String::new(), entry_id: entry.into() };
    let one: Vec<String> = guild_fees(Some(&m("e1", "galeed:guild:1:0x01")), &versions).into_iter().map(|i| i.contract).collect();
    let two: Vec<String> = guild_fees(Some(&m("e2", "galeed:guild:1:0x02")), &versions).into_iter().map(|i| i.contract).collect();
    assert_eq!((one, two), (vec![a.to_string()], vec![b.to_string()]), "两个行会各报各的场所");
    assert!(guild_fees(None, &versions).is_empty(), "不在轨上即无");
}
