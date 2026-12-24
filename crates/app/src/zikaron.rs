#[allow(unused_imports)]
use std::path::{Path, PathBuf};

pub use galeed_cli::zikaron::{default_at, default_dir, index_form, index_path, kits_at, kits_dir_of, pointer_at, pointer_file, Found, Layer, KEY_FORM, KEY_KITS};

pub trait Says {
    fn key(&self) -> &'static str;
    fn sentence(&self) -> crate::lang::Key;
}

impl Says for Found {
    fn key(&self) -> &'static str {
        match self {
            Found::At { kits: 0, .. } => SAYS_NO_KITS,
            Found::At { .. } => SAYS_AT,
            Found::PointerStale { .. } => SAYS_STALE,
            Found::NotConnected => SAYS_NONE,
        }
    }

    fn sentence(&self) -> crate::lang::Key {
        match self {
            Found::At { kits: 0, .. } => crate::lang::Key::ZikaronNoKits,
            Found::At { .. } => crate::lang::Key::ZikaronAt,
            Found::PointerStale { .. } => crate::lang::Key::ZikaronStale,
            Found::NotConnected => crate::lang::Key::ZikaronNone,
        }
    }
}

impl Says for Layer {
    fn key(&self) -> &'static str {
        match self {
            Layer::Settings => "zikaron.layer.settings",
            Layer::Pointer => "zikaron.layer.pointer",
            Layer::Default => "zikaron.layer.default",
        }
    }

    fn sentence(&self) -> crate::lang::Key {
        match self {
            Layer::Settings => crate::lang::Key::ZikaronLayerSettings,
            Layer::Pointer => crate::lang::Key::ZikaronLayerPointer,
            Layer::Default => crate::lang::Key::ZikaronLayerDefault,
        }
    }
}

pub fn settings_dir(data: &Path, addr: &str) -> Option<String> {
    galeed_store::settings::read(data, addr).ok().and_then(|s| s.zikaron_dir)
}

pub fn found_for(data: &Path, addr: &str) -> Found {
    find(&crate::platform::desk::app_data_place(), settings_dir(data, addr).as_deref())
}

pub fn set_settings_dir(data: &Path, addr: &str, dir: Option<&str>) -> Result<(), String> {
    let _turn = crate::kept::changing();
    let mut cur = galeed_store::settings::read(data, addr).map_err(|e| e.kind().to_string())?;
    cur.zikaron_dir = dir.map(str::trim).filter(|d| !d.is_empty()).map(str::to_string);
    galeed_store::settings::write(data, addr, &galeed_store::settings::face(&cur)).map(|_| ()).map_err(|e| e.kind().to_string())
}

pub fn link_says(found: &Found) -> &'static str {
    match found {
        Found::At { .. } => SAYS_AT,
        other => other.key(),
    }
}

pub const SAYS_AT: &str = "zikaron.at";
pub const SAYS_NO_KITS: &str = "zikaron.no-kits";
pub const SAYS_STALE: &str = "zikaron.stale";
pub const SAYS_NONE: &str = "zikaron.none";

pub fn find(home: &Path, settings_dir: Option<&str>) -> Found {
    galeed_cli::zikaron::find(home, settings_dir)
}


pub use galeed_cli::zikaron::{Landing, Mark, Read, Verification};

pub const NAMED_CHAINS: [u64; 7] = [1, 8453, 42161, 10, 11155111, 11155420, 84532];

pub fn chain_name(chain: u64) -> Option<&'static str> {
    crate::lang::Key::of_chain_name(&chain.to_string()).map(crate::lang::t)
}


fn caip(chain: u64) -> String {
    format!("eip155:{chain}")
}

pub fn chain_label(chain: u64) -> String {
    chain_name(chain).map_or_else(|| caip(chain), |n| format!("{n}({})", caip(chain)))
}

pub fn mark_words(r: &Read) -> (String, Vec<String>) {
    use crate::lang::{t, filln, Key};
    let join = |v: &[u64], f: &dyn Fn(u64) -> String| v.iter().map(|c| f(*c)).collect::<Vec<_>>().join(t(Key::ListJoin));
    let mut notes = Vec::new();
    let line = match &r.mark {
        Mark::Verified { chains, differs } => {
            if *differs {
                notes.push(t(Key::ZikaronMarkDiffersClaim).to_string());
            }
            crate::lang_own::fill_chain(Key::ZikaronMarkVerified, &join(chains, &|c| chain_label(c)))
        }
        Mark::Claimed { chain } => {
            notes.push(t(Key::ZikaronMarkHint).to_string());
            filln(Key::ZikaronMarkClaimed, &[&caip(*chain)])
        }
        Mark::Unread { basis, claimed } => {
            if let Some(c) = claimed {
                notes.push(filln(Key::ZikaronMarkClaimed, &[&caip(*c)]));
            }
            filln(Key::ZikaronMarkUnread, &[&join(basis, &caip)])
        }
        Mark::Undeclared => t(Key::ZikaronMarkUndeclared).to_string(),
        Mark::KitFails { verdict } => filln(Key::ZikaronMarkKitFails, &[verdict]),
        Mark::Addressed => t(Key::ZikaronMarkAddressed).to_string(),
    };
    if r.landing.differs {
        notes.push(t(Key::ZikaronMarkDiffersIndex).to_string());
    }
    (line, notes)
}

pub fn read_dir(dir: &Path, row: Option<&galeed::json::Value>, found: &Found) -> Read {
    let machine = match found {
        Found::At { dir, .. } => Some(dir.as_path()),
        _ => None,
    };
    galeed_cli::zikaron::read_at(dir, row, machine)
}

#[derive(Clone, Debug)]
pub struct Shown {
    pub settings_dir: Option<String>,
    pub found: Found,
    pub kits: Vec<galeed::json::Value>,
    pub marks: Vec<Option<Read>>,
    pub manual: Option<Read>,
    key: (std::path::PathBuf, String, String),
    at: u64,
}

pub const SHOWN_FOR: u64 = 2;

pub fn shown(data: &Path, addr: &str, manual: &str, now: u64) -> Shown {
    let zk = settings_dir(data, addr);
    let found = found_for(data, addr);
    let kits = galeed_cli::zikaron::kits(&found);
    let marks = kits.iter().map(|k| galeed_cli::zikaron::kit_dir(k).map(|d| read_dir(&d, Some(k), &found))).collect();
    let dir = std::path::PathBuf::from(manual.trim());
    let manual_read = (!manual.trim().is_empty() && dir.exists()).then(|| read_dir(&dir, None, &found));
    Shown { settings_dir: zk, found, kits, marks, manual: manual_read, key: (data.to_path_buf(), addr.to_string(), manual.trim().to_string()), at: now }
}

impl Shown {
    pub fn stale(&self, data: &Path, addr: &str, manual: &str, now: u64) -> bool {
        self.key != (data.to_path_buf(), addr.to_string(), manual.trim().to_string()) || now.saturating_sub(self.at) >= SHOWN_FOR
    }
}

pub fn read_pack(data: &Path, addr: &str, case_id: &str, manifest: &str, found: &Found) -> Option<Read> {
    let prefix = crate::dossier::kit_prefix()?;
    let at = crate::verdict::pack_dir(data, addr, case_id, manifest)?.join(crate::dossier::dossier_name(&format!("{prefix}{}", galeed_cli::zikaron::kit_manifest()))?);
    let bytes = galeed_store::local::read(&at).ok()?;
    let machine = match found {
        Found::At { dir, .. } => Some(dir.as_path()),
        _ => None,
    };
    Some(galeed_cli::zikaron::read_kit(Some(&bytes), None, machine))
}


pub struct SentenceWords<'a> {
    pub anchored: &'a str,
    pub registry: &'a str,
    pub block: &'a str,
    pub block_time: &'a str,
    pub tx: &'a str,
    pub basis: &'a str,
    pub not_found: &'a str,
    pub claimed: &'a str,
    pub sep: &'a str,
    pub and: &'a str,
}

pub fn anchor_lines(r: &Read, name: &dyn Fn(u64) -> Option<String>, w: &SentenceWords) -> Vec<String> {
    let caip_named = |c: u64| name(c).map_or_else(|| caip(c), |n| format!("{}({n})", caip(c)));
    let basis_of = |v: &Verification| v.basis.iter().map(|b| format!("{} {} {}–{}", caip(b.chain_id), w.block, b.from_block, b.to_block)).collect::<Vec<_>>();
    match &r.verification {
        Some(v) if !v.kit_stands => Vec::new(),
        Some(v) if !v.records.is_empty() && v.records.iter().all(|x| x.anchor.is_some()) => {
            let anchors = distinct_in_time(v.records.iter().filter_map(|x| x.anchor.as_ref()).collect());
            let mut out: Vec<String> = anchors
                .iter()
                .map(|a| {
                    let parts = [
                        caip_named(a.chain_id),
                        format!("{} {}", w.registry, a.registry),
                        format!("{} {}", w.block, a.block_number),
                        format!("{} {}", w.block_time, crate::clock::iso_utc(a.block_timestamp)),
                        format!("{} {}", w.tx, a.tx),
                    ];
                    format!("{}{}", w.anchored, parts.join(w.sep))
                })
                .collect();
            out.extend(basis_of(v).into_iter().map(|b| format!("{}{b}", w.basis)));
            out
        }
        v => {
            let mut inside: Vec<String> = Vec::new();
            if let Some(v) = v {
                let b = basis_of(v);
                if !b.is_empty() {
                    inside.push(format!("{}{}", w.basis, b.join(w.and)));
                }
            }
            if let Some(c) = &r.landing.claim {
                inside.push(format!("{} {}", w.claimed, caip(c.chain_id)));
            }
            let tail = if inside.is_empty() { String::new() } else { format!("({})", inside.join(";")) };
            vec![format!("{}{}{tail}", w.anchored, w.not_found)]
        }
    }
}

fn distinct_in_time(mut anchors: Vec<&galeed_cli::zikaron::Anchor>) -> Vec<&galeed_cli::zikaron::Anchor> {
    anchors.sort_by(|a, b| (a.block_timestamp, a.block_number, &a.tx).cmp(&(b.block_timestamp, b.block_number, &b.tx)));
    anchors.dedup_by(|a, b| a.chain_id == b.chain_id && a.tx == b.tx && a.block_number == b.block_number);
    anchors
}


pub fn anchor_lines_in(r: &Read) -> Vec<String> {
    use crate::lang::{t, Key};
    let w = SentenceWords {
        anchored: t(Key::ZikaronSentenceAnchored),
        registry: t(Key::SetRegistry),
        block: t(Key::VerdictBlock),
        block_time: t(Key::ZikaronSentenceBlockTime),
        tx: t(Key::SendTx),
        basis: t(Key::ZikaronSentenceBasis),
        not_found: t(Key::ZikaronSentenceNotFound),
        claimed: t(Key::ZikaronSentenceClaimed),
        sep: t(Key::ZikaronSentenceSep),
        and: t(Key::ListJoin),
    };
    anchor_lines(r, &|c| chain_name(c).map(str::to_string), &w)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bed(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("galeed-zk-{name}-{}", std::process::id()));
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
    fn the_three_layers_are_taken_in_order_and_the_first_that_stands_wins() {
        let home = bed("layers");
        assert_eq!(find(&home, None), Found::NotConnected);
        let default_at = galeed_cli::zikaron::default_at(&home);
        machine(&default_at, 2);
        assert_eq!(find(&home, None), Found::At { dir: default_at.clone(), layer: Layer::Default, kits: 2 });
        let moved = bed("moved");
        machine(&moved, 1);
        std::fs::write({ let p = galeed_cli::zikaron::pointer_at(&home); std::fs::create_dir_all(p.parent().unwrap()).unwrap(); p }, galeed_os::machine::pointer_bytes(&moved, galeed_cli::zikaron::pointer_at(&home).parent().unwrap())).unwrap();
        assert_eq!(find(&home, None), Found::At { dir: moved.clone(), layer: Layer::Pointer, kits: 1 });
        let inside = galeed_cli::zikaron::pointer_at(&home).parent().unwrap().join("zk-machine");
        machine(&inside, 4);
        std::fs::write({ let p = galeed_cli::zikaron::pointer_at(&home); std::fs::create_dir_all(p.parent().unwrap()).unwrap(); p }, b"zk-machine\n").unwrap();
        assert_eq!(find(&home, None), Found::At { dir: inside.clone(), layer: Layer::Pointer, kits: 4 }, "a relative pointer is read inside its folder");
        std::fs::write({ let p = galeed_cli::zikaron::pointer_at(&home); std::fs::create_dir_all(p.parent().unwrap()).unwrap(); p }, b"../zk-machine\n").unwrap();
        assert_eq!(find(&home, None), Found::PointerStale { pointer: { let p = galeed_cli::zikaron::pointer_at(&home); std::fs::create_dir_all(p.parent().unwrap()).unwrap(); p } }, "a relative pointer leaving its folder does not read");
        let typed = bed("typed");
        machine(&typed, 3);
        assert_eq!(find(&home, Some(&typed.display().to_string())), Found::At { dir: typed, layer: Layer::Settings, kits: 3 });
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn the_pages_read_the_directory_saved_in_settings_not_one_typed_and_unsaved() {
        let data = bed("found-for");
        let addr = "0x2222222222222222222222222222222222222222";
        galeed_store::identity::bed(&data, addr).unwrap();
        let saved = bed("found-for-saved");
        machine(&saved, 2);
        set_settings_dir(&data, addr, Some(&saved.display().to_string())).unwrap();
        assert_eq!(found_for(&data, addr), Found::At { dir: saved.clone(), layer: Layer::Settings, kits: 2 }, "存着的目录即所读");
        let _ = std::fs::remove_dir_all(&data);
        let _ = std::fs::remove_dir_all(&saved);
    }

    #[test]
    fn a_pointer_that_points_nowhere_says_so_and_never_falls_back() {
        let home = bed("stale");
        machine(&galeed_cli::zikaron::default_at(&home), 5);
        std::fs::write({ let p = galeed_cli::zikaron::pointer_at(&home); std::fs::create_dir_all(p.parent().unwrap()).unwrap(); p }, galeed_os::machine::pointer_bytes(&std::env::temp_dir().join(format!("这一处不存在-{}", std::process::id())), galeed_cli::zikaron::pointer_at(&home).parent().unwrap())).unwrap();
        assert_eq!(find(&home, None), Found::PointerStale { pointer: { let p = galeed_cli::zikaron::pointer_at(&home); std::fs::create_dir_all(p.parent().unwrap()).unwrap(); p } });
        assert_eq!(find(&home, None).key(), SAYS_STALE);
        assert!(!find(&home, None).connected());
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn an_index_with_no_kits_is_connected_but_empty_and_a_wrong_form_is_not_connected() {
        let home = bed("empty");
        let at = galeed_cli::zikaron::default_at(&home);
        machine(&at, 0);
        assert_eq!(find(&home, None).key(), SAYS_NO_KITS, "接上了而索引空:第三种缺席");
        assert!(find(&home, None).connected());
        std::fs::write(at.join(index_path()), r#"{"form":1,"kits":[]}"#).unwrap();
        assert_eq!(find(&home, None), Found::NotConnected);
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn the_three_literals_come_from_the_registry() {
        assert_eq!(pointer_file(), ".zikaron-desk");
        assert_eq!(default_dir(), ".zikaron-desk.d");
        assert_eq!(index_path(), "kits/index.json");
    }

    use galeed_cli::zikaron::{Anchor, Basis, Claim, Record};

    const REG: &str = "0x1234567890abcdef1234567890abcdef12345678";

    fn anchored(chain: u64, t: u64) -> Option<Anchor> {
        Some(Anchor { chain_id: chain, registry: REG.into(), block_number: t, block_timestamp: t, tx: format!("0x{t:064x}") })
    }

    fn read_of(records: Vec<Option<Anchor>>, basis: &[u64], claim: Option<u64>, stands: bool) -> Read {
        let v = Verification {
            manifest_sha256: String::new(),
            at: 0,
            kit_verdict: "ok".into(),
            kit_stands: stands,
            records: records.into_iter().enumerate().map(|(i, anchor)| Record { content: format!("0x{i:064x}"), anchor }).collect(),
            basis: basis.iter().map(|c| Basis { chain_id: *c, from_block: 12000000, to_block: 12400000 }).collect(),
        };
        let landing = Landing { claim: claim.map(|c| Claim { chain_id: c, registry: REG.into(), from_block: 1 }), differs: false };
        let mark = galeed_cli::zikaron::mark(&landing, Some(&v));
        Read { manifest_sha256: None, landing, verification: Some(v), mark }
    }

    #[test]
    fn the_four_marks_read_as_the_table_says() {
        let (_turn, _) = crate::desk_port::bench::empty();
        let words = |r: &Read| mark_words(r);
        assert_eq!(words(&read_of(vec![anchored(8453, 5)], &[8453], None, true)).0, "锚定于 Base(eip155:8453)");
        assert_eq!(words(&read_of(vec![anchored(11155111, 5)], &[11155111], None, true)).0, "锚定于 Sepolia(测试网)(eip155:11155111)", "测试网必带测试网");
        assert_eq!(words(&read_of(vec![anchored(77, 5)], &[77], None, true)).0, "锚定于 eip155:77", "查不到链名只显 eip155");
        assert_eq!(words(&read_of(vec![anchored(8453, 5), None], &[1], None, true)).0, "在 eip155:1 上没读到锚");
        let none = |claim: Option<u64>| {
            let landing = Landing { claim: claim.map(|c| Claim { chain_id: c, registry: REG.into(), from_block: 1 }), differs: false };
            let mark = galeed_cli::zikaron::mark(&landing, None);
            Read { manifest_sha256: None, landing, verification: None, mark }
        };
        let (line, notes) = words(&none(Some(8453)));
        assert_eq!(line, "作者自述:eip155:8453 · 未核");
        assert_eq!(notes, vec!["在 ZIKARON 里核验;网络没添加的,先在它的设置里添加".to_string()]);
        assert_eq!(words(&none(None)).0, "未声明链");
    }

    #[test]
    fn the_anchoring_sentence_comes_from_the_result_only() {
        let (_turn, _) = crate::desk_port::bench::empty();
        let lines = |r: &Read| anchor_lines_in(r);
        let one = read_of(vec![anchored(8453, 1790000000)], &[8453], Some(1), true);
        assert_eq!(
            lines(&one),
            vec![
                format!("锚定:eip155:8453(Base) · 登记合约 {REG} · 区块 1790000000 · 区块时刻 2026-09-21T14:13:20Z · 交易 0x{:064x}", 1790000000u64),
                "核验基底:eip155:8453 区块 12000000–12400000".to_string(),
            ]
        );
        assert_eq!(lines(&read_of(vec![anchored(8453, 1790000000)], &[8453], Some(42161), true)), lines(&one));
        let two = lines(&read_of(vec![anchored(8453, 30), anchored(1, 20), anchored(8453, 30)], &[1, 8453], None, true));
        assert_eq!(two.len(), 4);
        assert!(two[0].contains("eip155:1(以太坊主网)") && two[1].contains("eip155:8453(Base)"), "{two:?}");
        assert!(two[2].starts_with("核验基底:eip155:1 ") && two[3].starts_with("核验基底:eip155:8453 "));
        assert_eq!(lines(&read_of(vec![anchored(8453, 30), None], &[1], Some(8453), true)), vec!["锚定:未核得(核验基底:eip155:1 区块 12000000–12400000;包自述 eip155:8453)".to_string()]);
        assert_eq!(lines(&read_of(vec![None], &[1], None, true)), vec!["锚定:未核得(核验基底:eip155:1 区块 12000000–12400000)".to_string()], "不带落点省去后半句");
        assert!(lines(&read_of(vec![], &[], None, false)).is_empty());
        for l in lines(&read_of(vec![None], &[1], Some(8453), true)) {
            assert!(!l.contains("未上链"));
        }
    }


    #[test]
    fn a_kit_named_by_hand_reads_alike_as_a_folder_or_one_file() {
        let at = bed("by-hand");
        let name: &'static str = Box::leak(galeed_cli::zikaron::kit_manifest().into_boxed_str());
        let manifest = br#"{"note_md":"x"}"#.to_vec();
        let folder = at.join("kit");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join(name), &manifest).unwrap();
        let shape = galeed_glue::onefile::Shape { magic: galeed_cli::zikaron::kit_file_magic(), first: Some(name), name_ok: galeed_glue::kitpath::is_kit_path };
        let file = at.join("kit.zkit");
        std::fs::write(&file, galeed_glue::onefile::lay(shape, &[(name.to_string(), manifest.clone())])).unwrap();
        let (one, two) = (read_dir(&file, None, &Found::NotConnected), read_dir(&folder, None, &Found::NotConnected));
        assert_eq!(one, two);
        assert!(one.manifest_sha256.is_some(), "the one file's MANIFEST is read");
        let sealed = at.join("sealed.zkit");
        std::fs::write(&sealed, galeed_cli::zikaron::addressed_magic()).unwrap();
        assert_eq!(read_dir(&sealed, None, &Found::NotConnected).mark, Mark::Addressed);
        let _ = std::fs::remove_dir_all(&at);
    }

}
