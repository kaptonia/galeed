use super::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Locked {
    #[default]
    Unproven,
    Own,
    Apart,
    NoQuote,
}

impl Locked {
    pub fn taken(self, form: Option<&str>) -> bool {
        self == Locked::Own || (self == Locked::NoQuote && form == Some(""))
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Terms<'a> {
    pub quote_hash: &'a str,
    pub token: &'a str,
    pub chain: u64,
    pub contract: &'a str,
    pub code_hash: &'a str,
}

impl Terms<'_> {
    pub fn priced(&self) -> bool {
        self.quote_hash.trim().trim_start_matches("0x").bytes().any(|b| b != b'0')
    }

    pub fn quoted_by(&self, copy: &Version, covenant: &Value) -> bool {
        locked_on(&under(copy, covenant.clone()), self) == Locked::Own
    }
}

fn under(copy: &Version, quotes: Value) -> Version {
    Version { quotes, ..copy.clone() }
}

pub fn quotes_by_code(v: &Version, chain: u64) -> bool {
    let of_chain = format!("{chain}:");
    v.quotes.as_obj().into_iter().flatten().any(|(k, _)| k.strip_prefix(&of_chain).is_some_and(|rest| hexform::is_hex32(rest.split(':').next().unwrap_or_default())))
}

pub fn quote_digest(v: &Version, x: &Terms<'_>) -> Option<String> {
    let zero = hexform::encode(&[0u8; 32]);
    let code = Some(x.code_hash).filter(|c| !c.trim().is_empty()).unwrap_or(&zero);
    quote_bytes(v, x.chain, x.contract, code, Some(x.token)).map(|b| keccak_hex(&b))
}

pub fn locked_on(v: &Version, x: &Terms<'_>) -> Locked {
    if x.quote_hash.trim().is_empty() {
        return Locked::Unproven;
    }
    if !x.priced() {
        return Locked::NoQuote;
    }
    if quote_digest(v, x).is_some_and(|got| got == lower(x.quote_hash.trim())) {
        return Locked::Own;
    }
    if x.code_hash.trim().is_empty() && quotes_by_code(v, x.chain) { Locked::Unproven } else { Locked::Apart }
}

fn placed<'a>(frozen: Frozen<'a>, versions: &'a [Version], quoted: impl Fn(&Version) -> bool) -> Result<Frozen<'a>, ()> {
    let Frozen::Pool(v) = frozen else { return Ok(frozen) };
    let same: Vec<&Version> = versions.iter().filter(|x| x.track != n::TRACK_PERSONAL && x.text_sha256 == v.text_sha256).collect();
    if same.len() < 2 {
        return Ok(frozen);
    }
    same.into_iter().rev().find(|x| quoted(x)).map(Frozen::Pool).ok_or(())
}


#[derive(Clone, Copy, Debug)]
pub struct Rests<'a> {
    pub on: Frozen<'a>,
    pub unplaced: bool,
    pub apart: bool,
    pub copy: Locked,
}

impl<'a> Rests<'a> {
    pub fn unweighed(on: Frozen<'a>) -> Rests<'a> {
        Rests { on, unplaced: false, apart: false, copy: Locked::Unproven }
    }

    pub fn own(&self) -> bool {
        self.copy == Locked::Own
    }

    pub fn locked(&self, terms: &Terms, covenant: &dyn Fn(&str) -> Option<Value>) -> Locked {
        match self.on {
            Frozen::Pool(p) if self.apart => covenant(&p.track).map_or(Locked::Unproven, |quotes| locked_on(&under(p, quotes), terms)),
            _ => self.copy,
        }
    }
}

pub fn rests<'a>(word: &str, versions: &'a [Version], offered: &std::collections::BTreeSet<String>, terms: &Terms) -> Rests<'a> {
    let first = resolve(word, versions, offered);
    let copy = |on: &Frozen| on.version().map_or(if terms.priced() || terms.quote_hash.trim().is_empty() { Locked::Unproven } else { Locked::NoQuote }, |v| locked_on(v, terms));
    if !terms.priced() {
        return Rests { copy: copy(&first), ..Rests::unweighed(first) };
    }
    match placed(first, versions, |v| locked_on(v, terms) == Locked::Own) {
        Ok(on) => {
            let copy = copy(&on);
            Rests { on, unplaced: false, apart: copy != Locked::Own && matches!(on, Frozen::Pool(_)), copy }
        }
        Err(()) => Rests { on: first, unplaced: true, apart: true, copy: Locked::Apart },
    }
}

pub fn locked(word: &str, versions: &[Version], covenant: &dyn Fn(&str) -> Option<Value>, terms: &Terms) -> Locked {
    rests(word, versions, &Default::default(), terms).locked(terms, covenant)
}

#[cfg(test)]
mod tests {
    use super::*;

    const GUILD: &str = "galeed:guild:1:0x00000000000000000000000000000000000000b2";

    fn version(entry_id: &str, track: &str, text: &str) -> Version {
        Version { entry_id: entry_id.into(), text_sha256: hexform::encode(&cryptox::sha256(text.as_bytes())), version: Value::Int(1), track: track.into(), quotes: Value::Null, standards: Vec::new() }
    }

    #[test]
    fn a_seat_is_on_the_judges_own_quote_only_when_the_version_it_names_published_it() {
        let (venue, token, code) = (format!("0x{}", "ee".repeat(20)), format!("0x{}", "aa".repeat(20)), format!("0x{}", "cc".repeat(32)));
        let (old, now, pool, zero) = ([1u8; 64], [2u8; 64], [3u8; 64], hexform::encode(&[0u8; 32]));
        let by = |key: String, q: &[u8]| Value::Obj(vec![(key, cmd::s(&hexform::encode(q)))]);
        let at = |q: &[u8]| by(format!("1:{venue}:{token}"), q);
        let sha = |t: &str| hexform::encode(&cryptox::sha256(t.as_bytes()));
        let version = |id: &str, track: &str, text: &str, quotes: Value| Version { entry_id: id.into(), text_sha256: sha(text), version: Value::Int(1), track: track.into(), quotes, standards: Vec::new() };
        let personal = n::TRACK_PERSONAL;
        let versions = vec![version("0xe1", personal, "a", at(&old)), version("0xe2", personal, "a", at(&now)), version("0xe3", GUILD, "g", at(&pool)), version("0xe4", personal, "c", by(format!("1:{code}:{token}"), &now))];
        let none = |_: &str| None;
        let on = |word: &str, code_hash: Option<&str>, token: &str, hash: &str| locked(word, &versions, &none, &Terms { chain: 1, contract: &venue, code_hash: code_hash.unwrap_or_default(), token, quote_hash: hash });
        assert_eq!(on("0xe2", None, &token, &keccak_hex(&now)), Locked::Own);
        assert_eq!(on("0xe1", None, &token, &keccak_hex(&old)), Locked::Own, "an older version on its own quote");
        assert_eq!(on("0xe2", None, &token, &keccak_hex(&[9u8; 64])), Locked::Apart, "victim: a judge bound to terms he never offered");
        assert_eq!(on("0xe2", None, &token, &keccak_hex(&old)), Locked::Apart, "the version before's quote under this one");
        assert_eq!(on("0xe2", None, "0xother", &keccak_hex(&now)), Locked::Apart, "a token he quotes nothing for");
        assert_eq!((on("0xe2", None, &token, &zero), on("0xe9", None, &token, &zero)), (Locked::NoQuote, Locked::NoQuote));
        assert_eq!((on("0xe2", None, &token, ""), on("0xe9", None, &token, &keccak_hex(&now))), (Locked::Unproven, Locked::Unproven), "nothing said, or a version not in hand");
        assert_eq!((on("0xe4", Some(&code), &token, &keccak_hex(&now)), on("0xe4", None, &token, &keccak_hex(&now))), (Locked::Own, Locked::Unproven), "quoted by the venue's code: without the code it is not said to differ");
        assert_eq!((on(&sha("g"), None, &token, &keccak_hex(&pool)), on(&sha("g"), None, &token, &keccak_hex(&now))), (Locked::Own, Locked::Unproven), "no copy fits and the guild's covenant did not read");
        let guilds = |q: [u8; 64]| locked(&sha("g"), &versions, &|_: &str| Some(at(&q)), &Terms { chain: 1, contract: &venue, code_hash: "", token: &token, quote_hash: &keccak_hex(&now) });
        assert_eq!((guilds(now), guilds(old)), (Locked::Own, Locked::Apart), "the guild quotes it anew, or it does not");
        let taken = |l: Locked| [Some(""), Some("(bool autoAccept)"), None].map(|f| l.taken(f));
        assert_eq!((taken(Locked::Own), taken(Locked::NoQuote), taken(Locked::Apart), taken(Locked::Unproven)), ([true; 3], [true, false, false], [false; 3], [false; 3]), "no quote frozen is taken only where the venue is read to have none");
    }

    #[test]
    fn of_guild_versions_with_one_text_the_frozen_quote_says_which() {
        let g = "galeed:guild:31337:0x00000000000000000000000000000000000000b2";
        let versions = vec![version("0xe1", g, "a"), version("0xe2", g, "a"), version("0xe3", g, "b")];
        let word = versions[0].text_sha256.clone();
        let at = |quoted: &str| placed(resolve(&word, &versions, &Default::default()), &versions, |v| v.entry_id == quoted).map(|f| f.version().map(|v| v.entry_id.clone()));
        assert_eq!((at("0xe1"), at("0xe2")), (Ok(Some("0xe1".into())), Ok(Some("0xe2".into()))), "victim: a judge told a case fixed to the second version rests on the first");
        assert_eq!(at("0xe3"), Err(()), "neither fits: said so");
        assert!(matches!(placed(resolve(&versions[2].text_sha256, &versions, &Default::default()), &versions, |_| false), Ok(Frozen::Pool(_))), "one version with that text is the one, whatever its quotes");
    }
}
