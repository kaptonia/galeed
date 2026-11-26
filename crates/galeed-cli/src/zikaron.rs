use galeed::json::{self, Value};
use std::path::{Path, PathBuf};

pub const KEY_FORM: &str = "form";
pub const KEY_KITS: &str = "kits";
pub const KEY_PATH: &str = "path";
pub const KEY_ID: &str = "id";
pub const KEY_NOTE_MD: &str = "note_md";
pub const KEY_ANCHORED_ON: &str = "anchoredOn";
pub const KEY_ONE_TIME: &str = "oneTimeKey";

pub const ADDRESSED: &str = "kit-addressed";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Found {
    At { dir: PathBuf, layer: Layer, kits: usize },
    PointerStale { pointer: PathBuf },
    NotConnected,
}

impl Found {
    pub fn connected(&self) -> bool {
        matches!(self, Found::At { .. })
    }

    pub fn absent(&self) -> Option<&'static str> {
        match self {
            Found::At { kits: 0, .. } => Some(ABSENT_NO_KITS),
            Found::At { .. } => None,
            Found::PointerStale { .. } => Some(ABSENT_POINTER_STALE),
            Found::NotConnected => Some(ABSENT_NOT_CONNECTED),
        }
    }
}

pub const ABSENT_NOT_CONNECTED: &str = "not-connected";
pub const ABSENT_POINTER_STALE: &str = "pointer-stale";
pub const ABSENT_NO_KITS: &str = "no-kits";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layer {
    Settings,
    Pointer,
    Default,
}

impl Layer {
    pub const ALL: [Layer; 3] = [Layer::Settings, Layer::Pointer, Layer::Default];

    pub fn name(self) -> &'static str {
        match self {
            Layer::Settings => "settings",
            Layer::Pointer => "pointer",
            Layer::Default => "default",
        }
    }
}

pub fn pointer_file() -> String {
    galeed::literals::by_use(galeed::literals::USE_ZIKARON_POINTER).unwrap_or_default()
}
pub fn default_dir() -> String {
    galeed::literals::by_use(galeed::literals::USE_ZIKARON_DEFAULT_DIR).unwrap_or_default()
}
pub fn index_path() -> String {
    galeed::literals::by_use(galeed::literals::USE_ZIKARON_INDEX).unwrap_or_default()
}
pub fn index_form() -> String {
    galeed::literals::by_use(galeed::literals::USE_ZIKARON_INDEX_FORM).unwrap_or_default()
}
pub fn verified_dir() -> String {
    galeed::literals::by_use(galeed::literals::USE_ZIKARON_VERIFIED_DIR).unwrap_or_default()
}
pub fn verification_form() -> String {
    galeed::literals::by_use(galeed::literals::USE_ZIKARON_VERIFICATION_FORM).unwrap_or_default()
}

pub fn places_under(root: &Path, layout: galeed_os::Layout) -> (PathBuf, PathBuf) {
    let dir = galeed_os::app_data_dir_under(root, layout);
    (dir.join(pointer_file()), dir.join(default_dir()))
}

pub fn pointer_at(app_data: &Path) -> PathBuf {
    places_under(app_data, galeed_os::LAYOUT).0
}

pub fn default_at(app_data: &Path) -> PathBuf {
    places_under(app_data, galeed_os::LAYOUT).1
}

pub fn pointed(pointer: &Path, bytes: &[u8]) -> Option<PathBuf> {
    galeed_os::machine::read_pointer(bytes, pointer.parent()?)
}

pub fn find(home: &Path, settings_dir: Option<&str>) -> Found {
    galeed::marks::mark(galeed::marks::Feature::V5);
    if let Some(dir) = settings_dir.map(str::trim).filter(|d| !d.is_empty()) {
        if let Some(kits) = kits_at(Path::new(dir)) {
            return Found::At { dir: PathBuf::from(dir), layer: Layer::Settings, kits };
        }
    }
    let pointer = pointer_at(home);
    if let Ok(bytes) = std::fs::read(&pointer) {
        return match pointed(&pointer, &bytes).and_then(|at| kits_at(&at).map(|kits| (at, kits))) {
            Some((dir, kits)) => Found::At { dir, layer: Layer::Pointer, kits },
            None => Found::PointerStale { pointer },
        };
    }
    let at = default_at(home);
    match kits_at(&at) {
        Some(kits) => Found::At { dir: at, layer: Layer::Default, kits },
        None => Found::NotConnected,
    }
}



pub fn index_at(dir: &Path) -> Option<Value> {
    let raw = std::fs::read(dir.join(index_path())).ok()?;
    let v = json::read_open(&raw)?;
    let form = index_form();
    (!form.is_empty() && v.get(KEY_FORM).and_then(Value::as_str) == Some(form.as_str())).then_some(v)
}


pub fn kits_at(dir: &Path) -> Option<usize> {
    let v = index_at(dir)?;
    Some(match v.get(KEY_KITS) {
        Some(Value::Arr(rows)) => rows.len(),
        _ => 0,
    })
}

pub fn kits(found: &Found) -> Vec<Value> {
    match found {
        Found::At { dir, .. } => match index_at(dir).and_then(|v| v.get(KEY_KITS).cloned()) {
            Some(Value::Arr(rows)) => rows,
            _ => Vec::new(),
        },
        _ => Vec::new(),
    }
}

pub fn kits_dir_of(found: &Found) -> String {
    match found {
        Found::At { dir, .. } => dir.join(index_path()).parent().map(|p| p.display().to_string()).unwrap_or_default(),
        _ => String::new(),
    }
}

pub fn kit_row(found: &Found, id: &str) -> Option<Value> {
    kits(found).into_iter().find(|r| r.get(KEY_ID).and_then(Value::as_str) == Some(id))
}

pub fn kit_dir(row: &Value) -> Option<PathBuf> {
    let p = PathBuf::from(row.get(KEY_PATH).and_then(Value::as_str)?);
    p.is_absolute().then_some(p)
}

pub fn kit_manifest() -> String {
    galeed::literals::by_use(galeed::literals::USE_ZIKARON_KIT_MANIFEST).unwrap_or_default()
}

pub fn kit_file_magic() -> &'static str {
    static MAGIC: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    MAGIC.get_or_init(|| galeed::literals::by_use(galeed::literals::USE_ZIKARON_KIT_FILE).unwrap_or_default())
}

fn kit_manifest_held() -> &'static str {
    static NAME: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    NAME.get_or_init(kit_manifest)
}

fn kit_file_shape() -> galeed_glue::onefile::Shape {
    galeed_glue::onefile::Shape { magic: kit_file_magic(), first: Some(kit_manifest_held()), name_ok: galeed_glue::kitpath::is_kit_path }
}

pub fn addressed_magic() -> &'static str {
    static MAGIC: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    MAGIC.get_or_init(|| galeed::literals::by_use(galeed::literals::USE_ZIKARON_KIT_ADDRESSED).unwrap_or_default())
}

fn begins_with(path: &Path, magic: &str) -> bool {
    use std::io::Read;
    let mut head = vec![0u8; magic.len()];
    let Ok(mut f) = std::fs::File::open(path) else { return false };
    !magic.is_empty() && f.read_exact(&mut head).is_ok() && head == magic.as_bytes()
}

pub fn is_kit_file(path: &Path) -> bool {
    begins_with(path, kit_file_magic())
}

pub fn is_addressed(at: Option<&Path>, row: Option<&Value>) -> bool {
    at.is_some_and(|p| begins_with(p, addressed_magic())) || row.is_some_and(|r| r.get(KEY_ONE_TIME).is_some())
}


pub fn kit_manifest_bytes(at: &Path) -> Option<Vec<u8>> {
    if !is_kit_file(at) {
        return std::fs::read(at.join(kit_manifest())).ok();
    }
    let f = std::fs::File::open(at).ok()?;
    match galeed_glue::onefile::first(&mut std::io::BufReader::new(f), kit_file_shape(), galeed_glue::container::MAX_TOTAL) {
        Ok(Some((name, bytes))) if name == kit_manifest_held() => Some(bytes),
        _ => None,
    }
}

pub struct KitFolder {
    pub dir: PathBuf,
    read_out: bool,
}

impl Drop for KitFolder {
    fn drop(&mut self) {
        if self.read_out {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }
}

pub fn kit_folder(at: &Path) -> Result<KitFolder, String> {
    if is_addressed(Some(at), None) {
        return Err(ADDRESSED.to_string());
    }
    if !read_out_as_file(at) {
        return Ok(KitFolder { dir: at.to_path_buf(), read_out: false });
    }
    let mut n = [0u8; 8];
    galeed_os::fill_random(&mut n).map_err(|e| format!("{}: {e}", galeed_os::ENTROPY_SOURCE))?;
    let dir = std::env::temp_dir().join(format!("galeed-zkit-{}", galeed::hexform::encode(&n).trim_start_matches("0x")));
    let land = |t: galeed_glue::landing::Trouble| galeed_glue::onefile::Bad::Io(t.said().unwrap_or(t.subject()).to_string());
    let f = std::fs::File::open(at).map_err(|e| format!("{}: {e}", at.display()))?;
    let folder = KitFolder { dir: dir.clone(), read_out: true };
    galeed_glue::landing::mkdir(&dir).map_err(|t| format!("{:?}", land(t)))?;
    galeed_glue::onefile::each(&mut std::io::BufReader::new(f), kit_file_shape(), galeed_glue::onefile::Caps::default(), |name, _, body| {
        let to = dir.join(name);
        if let Some(p) = to.parent() {
            galeed_glue::landing::mkdir(p).map_err(land)?;
        }
        galeed_glue::landing::put_from(&to, body).map_err(land)
    })
    .map_err(|b| format!("{}: {b:?}", at.display()))?;
    Ok(folder)
}

fn read_out_as_file(at: &Path) -> bool {
    is_kit_file(at)
}


pub fn manifest_sha256(bytes: &[u8]) -> String {
    galeed::hexform::encode(&galeed::cryptox::sha256(bytes))
}

pub fn note_of_manifest(bytes: &[u8]) -> Option<String> {
    json::read_open(bytes)?.get(KEY_NOTE_MD).and_then(Value::as_str).map(str::to_string)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Claim {
    pub chain_id: u64,
    pub registry: String,
    pub from_block: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Landing {
    pub claim: Option<Claim>,
    pub differs: bool,
}

const LINE_HEAD: &str = "anchored-on: eip155:";
const LINE_REGISTRY: &str = " \u{b7} registry ";
const LINE_FROM: &str = " \u{b7} from ";

fn decimal(s: &str) -> Option<u64> {
    let ok = !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()) && (s == "0" || !s.starts_with('0'));
    ok.then(|| s.parse::<u64>().ok()).flatten().filter(|n| *n <= galeed::json::INT_MAX)
}

fn lower_address(s: &str) -> bool {
    s.len() == 42 && s.starts_with("0x") && s[2..].bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

pub fn claim_of_note(note_md: &str) -> Option<Claim> {
    let line = note_md.lines().rev().find(|l| !l.trim().is_empty())?;
    let rest = line.strip_prefix(LINE_HEAD)?;
    let (chain, rest) = rest.split_once(LINE_REGISTRY)?;
    let (registry, from) = rest.split_once(LINE_FROM)?;
    (lower_address(registry)).then_some(())?;
    Some(Claim { chain_id: decimal(chain)?, registry: registry.to_string(), from_block: decimal(from)? })
}


pub fn claim_of_row(row: &Value) -> Option<Claim> {
    let a = row.get(KEY_ANCHORED_ON)?;
    let int = |k: &str| match a.get(k) {
        Some(Value::Int(n)) => Some(*n),
        _ => None,
    };
    let registry = a.get("registry").and_then(Value::as_str).filter(|r| lower_address(r))?;
    Some(Claim { chain_id: int("chainId")?, registry: registry.to_string(), from_block: int("fromBlock")? })
}

pub fn claim_of_manifest(manifest: &[u8]) -> Option<Claim> {
    claim_of_row(&json::read_open(manifest)?)
}

pub fn landing(manifest: Option<&[u8]>, note_md: Option<&str>, row: Option<&Value>) -> Landing {
    let claims: Vec<Claim> = [manifest.and_then(claim_of_manifest), note_md.and_then(claim_of_note), row.and_then(claim_of_row)].into_iter().flatten().collect();
    let differs = claims.iter().any(|c| *c != claims[0]);
    Landing { claim: claims.into_iter().next(), differs }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Anchor {
    pub chain_id: u64,
    pub registry: String,
    pub block_number: u64,
    pub block_timestamp: u64,
    pub tx: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Record {
    pub content: String,
    pub anchor: Option<Anchor>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Basis {
    pub chain_id: u64,
    pub from_block: u64,
    pub to_block: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Verification {
    pub manifest_sha256: String,
    pub at: u64,
    pub kit_verdict: String,
    pub kit_stands: bool,
    pub records: Vec<Record>,
    pub basis: Vec<Basis>,
}

fn int_of(v: &Value, k: &str) -> Option<u64> {
    match v.get(k) {
        Some(Value::Int(n)) => Some(*n),
        _ => None,
    }
}

fn anchor_of(v: &Value) -> Option<Anchor> {
    Some(Anchor {
        chain_id: int_of(v, "chainId")?,
        registry: v.get("registry")?.as_str()?.to_ascii_lowercase(),
        block_number: int_of(v, "blockNumber")?,
        block_timestamp: int_of(v, "blockTimestamp")?,
        tx: v.get("tx")?.as_str()?.to_ascii_lowercase(),
    })
}

pub fn verification(machine: &Path, manifest_sha256: &str) -> Option<Verification> {
    let sha = manifest_sha256.to_ascii_lowercase();
    if !galeed::hexform::is_hex32(&sha) {
        return None;
    }
    let raw = std::fs::read(machine.join(verified_dir()).join(format!("{sha}.json"))).ok()?;
    parse_verification(&raw, Some(&sha))
}


fn parse_verification(raw: &[u8], sha: Option<&str>) -> Option<Verification> {
    let v = json::read_open(raw)?;
    let form = verification_form();
    let inside = v.get("manifestSha256").and_then(Value::as_str).map(str::to_ascii_lowercase)?;
    if form.is_empty() || v.get(KEY_FORM).and_then(Value::as_str) != Some(form.as_str()) || sha.is_some_and(|s| s != inside) {
        return None;
    }
    let arr = |k: &str| match v.get(k) {
        Some(Value::Arr(a)) => Some(a.clone()),
        None => Some(Vec::new()),
        _ => None,
    };
    let records = arr("records")?
        .iter()
        .map(|r| {
            let content = r.get("content")?.as_str()?.to_ascii_lowercase();
            let anchor = match r.get("anchor") {
                Some(Value::Null) => None,
                Some(a) => Some(anchor_of(a)?),
                None => return None,
            };
            Some(Record { content, anchor })
        })
        .collect::<Option<Vec<_>>>()?;
    let basis = match v.get("basis") {
        None | Some(Value::Null) => Vec::new(),
        Some(b) => match b.get("chains") {
            Some(Value::Arr(c)) => c.iter().map(|x| Some(Basis { chain_id: int_of(x, "chainId")?, from_block: int_of(x, "fromBlock")?, to_block: int_of(x, "toBlock")? })).collect::<Option<Vec<_>>>()?,
            _ => return None,
        },
    };
    Some(Verification {
        manifest_sha256: inside,
        at: int_of(&v, "at").unwrap_or(0),
        kit_verdict: v.get("kitVerdict").and_then(|o| o.get("verdict")).and_then(Value::as_str).unwrap_or_default().to_string(),
        kit_stands: v.get("kit").is_some_and(|k| !matches!(k, Value::Null)),
        records,
        basis,
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Mark {
    Verified { chains: Vec<u64>, differs: bool },
    Claimed { chain: u64 },
    Unread { basis: Vec<u64>, claimed: Option<u64> },
    Undeclared,
    KitFails { verdict: String },
    Addressed,
}

impl Mark {
    pub fn name(&self) -> &'static str {
        match self {
            Mark::Verified { .. } => "verified",
            Mark::Claimed { .. } => "claimed",
            Mark::Unread { .. } => "unread",
            Mark::Undeclared => "undeclared",
            Mark::KitFails { .. } => "kit-fails",
            Mark::Addressed => "addressed",
        }
    }
}

pub fn mark(landing: &Landing, v: Option<&Verification>) -> Mark {
    let claimed = landing.claim.as_ref().map(|c| c.chain_id);
    match v {
        Some(v) if !v.kit_stands => Mark::KitFails { verdict: v.kit_verdict.clone() },
        Some(v) if !v.records.is_empty() && v.records.iter().all(|r| r.anchor.is_some()) => {
            let mut chains: Vec<u64> = v.records.iter().filter_map(|r| r.anchor.as_ref().map(|a| a.chain_id)).collect();
            chains.sort_unstable();
            chains.dedup();
            let differs = claimed.is_some_and(|c| !chains.contains(&c));
            Mark::Verified { chains, differs }
        }
        Some(v) => Mark::Unread { basis: v.basis.iter().map(|b| b.chain_id).collect(), claimed },
        None => claimed.map_or(Mark::Undeclared, |chain| Mark::Claimed { chain }),
    }
}


#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Read {
    pub manifest_sha256: Option<String>,
    pub landing: Landing,
    pub verification: Option<Verification>,
    pub mark: Mark,
}

pub fn read_kit(manifest: Option<&[u8]>, row: Option<&Value>, machine: Option<&Path>) -> Read {
    if is_addressed(None, row) {
        return addressed_read(row);
    }
    let sha = manifest.map(manifest_sha256);
    let note = manifest.and_then(note_of_manifest).or_else(|| row.and_then(|r| r.get(KEY_NOTE_MD)).and_then(Value::as_str).map(str::to_string));
    let landing = landing(manifest, note.as_deref(), row);
    let v = match (machine, sha.as_deref()) {
        (Some(m), Some(s)) => verification(m, s),
        _ => None,
    };
    let mark = mark(&landing, v.as_ref());
    Read { manifest_sha256: sha, landing, verification: v, mark }
}

pub fn read_at(at: &Path, row: Option<&Value>, machine: Option<&Path>) -> Read {
    if is_addressed(Some(at), row) {
        return addressed_read(row);
    }
    read_kit(kit_manifest_bytes(at).as_deref(), row, machine)
}

fn addressed_read(row: Option<&Value>) -> Read {
    Read { manifest_sha256: None, landing: landing(None, None, row), verification: None, mark: Mark::Addressed }
}

pub fn read_face(id: &str, r: &Read) -> Value {
    let claim = |c: &Claim| Value::Obj(vec![("chainId".into(), Value::Int(c.chain_id)), ("fromBlock".into(), Value::Int(c.from_block)), ("registry".into(), Value::Str(c.registry.clone()))]);
    let chains = |v: &[u64]| Value::Arr(v.iter().map(|c| Value::Int(*c)).collect());
    let mark_chains = match &r.mark {
        Mark::Verified { chains: c, .. } => chains(c),
        Mark::Claimed { chain } => chains(&[*chain]),
        Mark::Unread { basis, .. } => chains(basis),
        _ => Value::Arr(Vec::new()),
    };
    Value::Obj(vec![
        ("claim".into(), r.landing.claim.as_ref().map_or(Value::Null, claim)),
        ("claimDiffers".into(), Value::Bool(r.landing.differs)),
        ("id".into(), Value::Str(id.to_string())),
        ("kitVerdict".into(), r.verification.as_ref().map_or(Value::Null, |v| Value::Str(v.kit_verdict.clone()))),
        ("manifestSha256".into(), r.manifest_sha256.clone().map_or(Value::Null, Value::Str)),
        ("mark".into(), Value::Str(r.mark.name().to_string())),
        ("markChains".into(), mark_chains),
        ("verified".into(), Value::Bool(r.verification.is_some())),
    ])
}

pub fn read_listed(found: &Found) -> Vec<Value> {
    let Found::At { dir, .. } = found else { return Vec::new() };
    kits(found)
        .iter()
        .map(|row| {
            let id = row.get(KEY_ID).and_then(Value::as_str).unwrap_or_default();
            let read = match kit_dir(row) {
                Some(d) => read_at(&d, Some(row), Some(dir)),
                None => read_kit(None, Some(row), Some(dir)),
            };
            read_face(id, &read)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bed(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("galeed-cli-zk-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn machine(at: &Path, kits: usize) {
        let index = at.join(index_path());
        std::fs::create_dir_all(index.parent().unwrap()).unwrap();
        let rows: Vec<String> = (0..kits).map(|i| format!(r#"{{"id":"k{i}"}}"#)).collect();
        std::fs::write(&index, format!(r#"{{"form":"{}","kits":[{}]}}"#, index_form(), rows.join(","))).unwrap();
    }

    #[test]
    fn the_pointer_and_the_default_directory_are_where_zikaron_puts_them() {
        let (home, root) = (Path::new("/stand-in/home"), Path::new(r"C:\stand-in\local"));
        assert_eq!(places_under(home, galeed_os::Layout::Itself), (home.join(".zikaron-desk"), home.join(".zikaron-desk.d")));
        let zk = root.join("ZIKARON");
        assert_eq!(places_under(root, galeed_os::Layout::AppFolder), (zk.join(".zikaron-desk"), zk.join(".zikaron-desk.d")));
        assert_eq!((pointer_at(home), default_at(home)), places_under(home, galeed_os::LAYOUT), "this system's own layout");
    }

    #[test]
    fn a_missing_root_or_a_missing_pointer_is_not_connected() {
        let gone = std::env::temp_dir().join(format!("galeed-cli-zk-no-root-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&gone);
        assert_eq!(find(&gone, None).absent(), Some(ABSENT_NOT_CONNECTED));
        let bare = bed("bare-root");
        assert!(!pointer_at(&bare).exists() && !default_at(&bare).exists());
        assert_eq!(find(&bare, None).absent(), Some(ABSENT_NOT_CONNECTED));
        let _ = std::fs::remove_dir_all(&bare);
    }

    #[test]
    fn three_layers_three_absences() {
        let home = bed("layers");
        assert_eq!(find(&home, None).absent(), Some(ABSENT_NOT_CONNECTED));
        let default_at = default_at(&home);
        machine(&default_at, 0);
        assert_eq!(find(&home, None).absent(), Some(ABSENT_NO_KITS));
        machine(&default_at, 2);
        assert_eq!(find(&home, None), Found::At { dir: default_at.clone(), layer: Layer::Default, kits: 2 });
        assert_eq!(kits(&find(&home, None)).len(), 2);
        std::fs::write({ let p = pointer_at(&home); std::fs::create_dir_all(p.parent().unwrap()).unwrap(); p }, galeed_os::machine::pointer_bytes(&std::env::temp_dir().join(format!("这一处不存在-{}", std::process::id())), pointer_at(&home).parent().unwrap())).unwrap();
        assert_eq!(find(&home, None).absent(), Some(ABSENT_POINTER_STALE), "不退缺省");
        let typed = bed("typed");
        machine(&typed, 3);
        assert_eq!(find(&home, Some(&typed.display().to_string())), Found::At { dir: typed, layer: Layer::Settings, kits: 3 });
        let _ = std::fs::remove_dir_all(&home);
    }

    const REG: &str = "0x1234567890abcdef1234567890abcdef12345678";

    #[test]
    fn only_a_whole_last_line_is_a_claim() {
        let line = format!("anchored-on: eip155:8453 \u{b7} registry {REG} \u{b7} from 12345678");
        let want = Claim { chain_id: 8453, registry: REG.into(), from_block: 12345678 };
        assert_eq!(claim_of_note(&format!("现场照片。\n\n{line}\n\n")), Some(want.clone()), "末尾空行不算");
        assert_eq!(claim_of_note(&line.replace("abcdef", "ABCDEF")), None, "大写十六进制");
        assert_eq!(claim_of_note(&line.replace(" \u{b7} from 12345678", "")), None, "缺段");
        assert_eq!(claim_of_note(&format!("{line}\n作者又写了一行")), None, "不在最后一个非空行");
        assert_eq!(claim_of_note(&line.replace("eip155:8453", "eip155:08453")), None, "前导零");
        assert_eq!(claim_of_note(&format!("{line} ")), None, "行尾多一格");
        assert_eq!(claim_of_note("site visit"), None, "老包");
    }

    #[test]
    fn the_manifest_wins_over_the_index_and_says_so() {
        let row = |chain: u64| json::read_open(format!(r#"{{"id":"k","anchoredOn":{{"chainId":{chain},"fromBlock":1,"registry":"{REG}"}},"extra":true}}"#).as_bytes()).unwrap();
        let note = format!("x\nanchored-on: eip155:8453 \u{b7} registry {REG} \u{b7} from 1");
        let l = landing(None, Some(&note), Some(&row(1)));
        assert_eq!((l.claim.map(|c| c.chain_id), l.differs), (Some(8453), true));
        let l = landing(None, Some(&note), Some(&row(8453)));
        assert_eq!((l.claim.map(|c| c.chain_id), l.differs), (Some(8453), false));
        assert_eq!(landing(None, Some("old note"), Some(&row(10))).claim.map(|c| c.chain_id), Some(10), "包说明没有即取索引行");
        let old = json::read_open(br#"{"id":"k","note_md":"old"}"#).unwrap();
        assert_eq!(landing(None, Some("old"), Some(&old)), Landing::default(), "老行没有 anchoredOn 照读");
    }

    #[test]
    fn a_kit2_manifest_says_its_point_by_its_own_member_first() {
        let point = |chain: u64| format!(r#"{{"chainId":{chain},"fromBlock":7,"registry":"{REG}"}}"#);
        let manifest = format!(r#"{{"anchoredOn":{},"note_md":"site visit","spec":"zikaron.kit/2"}}"#, point(8453));
        let l = landing(Some(manifest.as_bytes()), Some("site visit"), None);
        assert_eq!((l.claim.as_ref().map(|c| (c.chain_id, c.from_block)), l.differs), (Some((8453, 7)), false), "清单成员即落点自述");
        let line = format!("x\nanchored-on: eip155:1 \u{b7} registry {REG} \u{b7} from 1");
        let l = landing(Some(manifest.as_bytes()), Some(&line), None);
        assert_eq!((l.claim.map(|c| c.chain_id), l.differs), (Some(8453), true), "两处都在而不一即不一");
        let row = json::read_open(format!(r#"{{"id":"k","anchoredOn":{}}}"#, point(10)).as_bytes()).unwrap();
        let l = landing(Some(manifest.as_bytes()), None, Some(&row));
        assert_eq!((l.claim.map(|c| c.chain_id), l.differs), (Some(8453), true), "清单与索引行不一亦然");
        let bad = format!(r#"{{"anchoredOn":{{"chainId":"x"}},"note_md":"n"}}"#);
        assert_eq!(landing(Some(bad.as_bytes()), None, None), Landing::default(), "成员形不对即无自述,不猜");
    }

    fn result(machine: &Path, sha: &str, body: &str) {
        let d = machine.join(verified_dir());
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join(format!("{sha}.json")), format!(r#"{{"form":"{}","manifestSha256":"{sha}","at":1,{body}}}"#, verification_form())).unwrap();
    }

    fn anchor(chain: u64, t: u64) -> String {
        format!(r#"{{"chainId":{chain},"registry":"{REG}","blockNumber":{t},"blockTimestamp":{t},"tx":"0x{:064x}"}}"#, t)
    }

    #[test]
    fn a_result_is_found_by_the_manifest_digest_and_judged_into_four_marks() {
        let m = bed("verified");
        let manifest = br#"{"note_md":"site visit"}"#;
        let sha = manifest_sha256(manifest);
        result(&m, &sha, &format!(r#""kitVerdict":{{"verdict":"ok"}},"kit":{{}},"records":[{{"content":"0x{a}","anchor":{}}}],"anchors":[],"basis":{{"chains":[{{"chainId":8453,"fromBlock":1,"toBlock":9}}]}}"#, anchor(8453, 5), a = "aa".repeat(32)));
        let r = read_kit(Some(manifest), None, Some(&m));
        assert_eq!(r.mark, Mark::Verified { chains: vec![8453], differs: false });
        let mut altered = manifest.to_vec();
        altered[3] ^= 1;
        assert_eq!(read_kit(Some(&altered), None, Some(&m)).verification, None, "改一字节即读不到那一档");
        result(&m, &sha, &format!(r#""kitVerdict":{{"verdict":"ok"}},"kit":{{}},"records":[{{"content":"0x{a}","anchor":{}}},{{"content":"0x{b}","anchor":null}}],"anchors":[],"basis":{{"chains":[{{"chainId":1,"fromBlock":1,"toBlock":9}},{{"chainId":8453,"fromBlock":1,"toBlock":9}}]}}"#, anchor(8453, 5), a = "aa".repeat(32), b = "bb".repeat(32)));
        assert_eq!(read_kit(Some(manifest), None, Some(&m)).mark, Mark::Unread { basis: vec![1, 8453], claimed: None });
        result(&m, &sha, r#""kitVerdict":{"verdict":"E_KIT_MANIFEST"},"records":[],"anchors":[]"#);
        assert_eq!(read_kit(Some(manifest), None, Some(&m)).mark, Mark::KitFails { verdict: "E_KIT_MANIFEST".into() });
        result(&m, &sha, &format!(r#""kitVerdict":{{"verdict":"ok"}},"kit":{{}},"records":[],"anchors":[],"manifestSha256x":"{sha}""#));
        let other = m.join(verified_dir()).join(format!("{sha}.json"));
        std::fs::write(&other, format!(r#"{{"form":"zikaron.kit-verification/2","manifestSha256":"{sha}","kitVerdict":{{"verdict":"ok"}},"kit":{{}},"records":[],"anchors":[]}}"#)).unwrap();
        assert_eq!(verification(&m, &sha), None, "字面不对即当作没有");
        std::fs::remove_file(&other).unwrap();
        let claimed = format!("x\nanchored-on: eip155:8453 \u{b7} registry {REG} \u{b7} from 1");
        let claimed_manifest = format!(r#"{{"note_md":{}}}"#, json::canonical_text(&Value::Str(claimed)));
        assert_eq!(read_kit(Some(claimed_manifest.as_bytes()), None, Some(&m)).mark, Mark::Claimed { chain: 8453 });
        assert_eq!(read_kit(Some(manifest), None, Some(&m)).mark, Mark::Undeclared, "老包:未声明链");
        let _ = std::fs::remove_dir_all(&m);
    }

    #[test]
    fn the_index_form_is_the_literal_and_a_kit_lives_at_its_path() {
        let home = bed("literal");
        let at = default_at(&home);
        std::fs::create_dir_all(at.join("kits")).unwrap();
        std::fs::write(at.join(index_path()), r#"{"form":1,"kits":[{"id":"k"}]}"#).unwrap();
        assert_eq!(find(&home, None), Found::NotConnected, "整数形不认");
        let kit = home.join("家里/kits/k");
        std::fs::write(at.join(index_path()), format!(r#"{{"form":"{}","kits":[{{"id":"k","path":"{}","created":1,"unknown":[1]}}]}}"#, index_form(), kit.display().to_string().replace('\\', "\\\\"))).unwrap();
        let found = find(&home, None);
        assert!(found.connected());
        assert_eq!(kit_row(&found, "k").and_then(|r| kit_dir(&r)), Some(kit));
        let _ = std::fs::remove_dir_all(&home);
    }


    #[test]
    fn a_kit_reads_alike_as_one_file_and_as_a_folder() {
        let at = bed("one-file-and-folder");
        let manifest = br#"{"note_md":"x"}"#.to_vec();
        let folder = at.join("kit");
        std::fs::create_dir_all(folder.join("files")).unwrap();
        std::fs::write(folder.join(kit_manifest()), &manifest).unwrap();
        std::fs::write(folder.join("files").join("a.txt"), b"a").unwrap();
        let file = at.join("kit.zkit");
        std::fs::write(&file, galeed_glue::onefile::lay(kit_file_shape(), &[(kit_manifest(), manifest.clone()), ("files/a.txt".to_string(), b"a".to_vec())])).unwrap();
        assert!(is_kit_file(&file) && !is_kit_file(&folder), "the header tells the two forms apart");
        let (one, two) = (read_at(&file, None, None), read_at(&folder, None, None));
        assert_eq!(one, two, "both forms read alike");
        assert_eq!(one.manifest_sha256, Some(manifest_sha256(&manifest)));
        let out = kit_folder(&file).expect("read out");
        assert_eq!(std::fs::read(out.dir.join("files").join("a.txt")).unwrap(), b"a");
        assert_eq!(std::fs::read(out.dir.join(kit_manifest())).unwrap(), manifest);
        drop(out);
        let _ = std::fs::remove_dir_all(&at);
    }

    #[test]
    fn a_package_sealed_to_one_key_is_named_and_never_opened() {
        let at = bed("addressed");
        assert!(!addressed_magic().is_empty(), "the header is taken from the family registry");
        let sealed = at.join("sealed.zkit");
        let mut bytes = addressed_magic().as_bytes().to_vec();
        bytes.extend_from_slice(b"\x00\x01 sealed segments");
        std::fs::write(&sealed, &bytes).unwrap();
        assert!(is_addressed(Some(&sealed), None) && !is_kit_file(&sealed));
        assert_eq!(read_at(&sealed, None, None).mark, Mark::Addressed);
        assert_eq!(kit_folder(&sealed).err().as_deref(), Some(ADDRESSED), "refused as evidence by name");
        let row = json::read_open(br#"{"id":"k","oneTimeKey":"0x02"}"#).unwrap();
        let read = read_kit(None, Some(&row), None);
        assert_eq!(read.mark, Mark::Addressed, "the index row's one-time key names it too");
        assert_eq!(read_face("k", &read).get("mark").and_then(Value::as_str), Some("addressed"));
        let plain = json::read_open(br#"{"id":"k"}"#).unwrap();
        assert_ne!(read_kit(None, Some(&plain), None).mark, Mark::Addressed, "a row without the one-time key is not one");
        let folder = at.join("folder");
        std::fs::create_dir_all(&folder).unwrap();
        assert!(!is_addressed(Some(&folder), None), "a folder is never one");
        let _ = std::fs::remove_dir_all(&at);
    }

}
