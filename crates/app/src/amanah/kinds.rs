use super::draft::view_of;
use super::ViewDecl;
use galeed::json::{self, Value};

pub const TEXT: &str = include_str!("kinds.json");
const KINDS: &str = "kinds";
const NAME: &str = "name";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kind {
    pub name: String,
    pub views: Vec<ViewDecl>,
}

pub fn all() -> Vec<Kind> {
    let Some(v) = json::read_open(TEXT.as_bytes()) else { return Vec::new() };
    v.get(KINDS)
        .and_then(Value::as_arr)
        .map_or(&[][..], |a| a.as_slice())
        .iter()
        .map(|k| Kind {
            name: k.get(NAME).and_then(Value::as_str).unwrap_or_default().to_string(),
            views: k.get(super::member::VIEWS).and_then(Value::as_arr).map_or(&[][..], |a| a.as_slice()).iter().map(view_of).collect(),
        })
        .collect()
}

pub fn which(views: &[ViewDecl]) -> Option<usize> {
    all().iter().position(|k| k.views == views)
}

const PRESETS: &str = "presets";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Preset {
    pub name: String,
    pub name_en: String,
    pub standard: bool,
    pub earlier: bool,
    pub kind: String,
    pub quote_type: String,
    pub code_hash: String,
    pub logic: String,
    pub panel: String,
    pub chains: Vec<(u64, String, u64)>,
    pub panels: Vec<(u64, String)>,
}

impl Preset {
    pub fn name(&self) -> &str {
        match crate::lang::lang() {
            crate::lang::Lang::En if !self.name_en.is_empty() => &self.name_en,
            _ => &self.name,
        }
    }

    pub fn views(&self) -> Vec<ViewDecl> {
        all().into_iter().find(|k| k.name == self.kind).map(|k| k.views).unwrap_or_default()
    }

    pub fn on(&self, chain: u64) -> Option<(&str, u64)> {
        self.chains.iter().find(|(c, _, _)| *c == chain).map(|(_, h, b)| (h.as_str(), *b))
    }

    pub fn panel_on(&self, chain: u64) -> Option<&str> {
        self.panels.iter().find(|(c, _)| *c == chain).map(|(_, p)| p.as_str())
    }

    pub fn codes(&self) -> impl Iterator<Item = &str> {
        self.chains.iter().map(|(_, c, _)| c.as_str()).chain(Some(self.code_hash.as_str()).filter(|c| !c.is_empty()))
    }

    pub fn is_code(&self, code_hash: &str) -> bool {
        let h = code_hash.trim().to_ascii_lowercase();
        self.codes().any(|c| c == h)
    }

    pub fn offered(&self, chain: u64, in_use: &[(u64, String)]) -> bool {
        !self.earlier || in_use.iter().any(|(c, code)| *c == chain && self.is_code(code))
    }


    pub fn deployed(&self) -> bool {
        !self.chains.is_empty()
    }

    pub fn deployed_at(&self, code_hash: &str, chain: u64) -> Option<u64> {
        let h = code_hash.trim().to_ascii_lowercase();
        self.on(chain).filter(|(c, _)| *c == h).map(|(_, b)| b)
    }
}

pub fn presets() -> &'static [Preset] {
    static READ: std::sync::OnceLock<Vec<Preset>> = std::sync::OnceLock::new();
    READ.get_or_init(|| {
        let Some(v) = json::read_open(TEXT.as_bytes()) else { return Vec::new() };
        let s = |p: &Value, k: &str| p.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
        let int = |p: &Value, k: &str| match p.get(k) {
            Some(Value::Int(n)) => *n,
            _ => 0,
        };
        v.get(PRESETS)
            .and_then(Value::as_arr)
            .map_or(&[][..], |a| a.as_slice())
            .iter()
            .map(|p| Preset {
                name: s(p, NAME),
                name_en: s(p, "name_en"),
                standard: p.get("standard") == Some(&Value::Bool(true)),
                earlier: p.get("earlier") == Some(&Value::Bool(true)),
                kind: s(p, "kind"),
                quote_type: s(p, "quote_type"),
                code_hash: s(p, "code_hash").to_ascii_lowercase(),
                logic: s(p, "logic").to_ascii_lowercase(),
                panel: s(p, "panel").to_ascii_lowercase(),
                chains: p.get("chains").and_then(Value::as_arr).map_or(&[][..], |a| a.as_slice()).iter().map(|c| (int(c, "chain"), s(c, "code_hash").to_ascii_lowercase(), int(c, "first_block"))).collect(),
                panels: p.get("chains").and_then(Value::as_arr).map_or(&[][..], |a| a.as_slice()).iter().filter(|c| !s(c, "panel").is_empty()).map(|c| (int(c, "chain"), s(c, "panel").to_ascii_lowercase())).collect(),
            })
            .collect()
    })
}

pub fn declared_in(body: &Value) -> Vec<(u64, String)> {
    let items = body.get(super::member::STANDARDS).and_then(Value::as_arr).map_or(&[][..], |a| a.as_slice());
    items
        .iter()
        .filter_map(|it| match it.get(super::member::CHAIN_ID) {
            Some(Value::Int(c)) => Some((*c, it.get(super::member::CODE_HASH)?.as_str()?.to_ascii_lowercase())),
            _ => None,
        })
        .collect()
}

pub fn by_code(code_hash: &str) -> Option<&'static Preset> {
    presets().iter().find(|p| p.is_code(code_hash))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shipped_templates_read_and_pass_the_view_check() {
        let k = all();
        assert!(k.len() >= 2, "范本表读不动");
        assert_eq!(k[0].name, "ERAVON");
        assert_eq!(k[0].views.iter().map(|v| (v.function.as_str(), v.role.as_str(), v.at)).collect::<Vec<_>>(), vec![("feeQuoted", galeed_cli::names::ROLE_AMOUNT_CAP, 1), ("status", galeed_cli::names::ROLE_NONE, 0)]);
        assert_eq!((k[1].name.as_str(), k[1].views.iter().map(|v| v.function.as_str()).collect::<Vec<_>>()), ("MIKNAH", vec!["status", "escrow", "head"]));
        for kind in &k {
            assert!(super::super::check_views(&kind.views).is_empty(), "范本 {} 过不了视图检查", kind.name);
        }
        assert!(k.last().is_some_and(|e| e.name.is_empty() && e.views.is_empty()), "末一项是空范本");
        assert_eq!(which(&k[0].views), Some(0));
        assert_eq!(which(&[]), Some(k.len() - 1));
    }

    #[test]
    fn the_shipped_presets_read() {
        let p = presets();
        assert_eq!(p.len(), 3);
        let (new, e) = (&p[0], &p[1]);
        let code = "0x231091139f91a9d0914d6e477cb7b93aaac3dc3bbffd0cf452fe6f1fd0cf5519";
        assert_eq!(new.chains, [(1, 26717660), (11155111, 12419355), (10, 161363659), (8453, 75678669), (11155420, 53261611), (84532, 77019497)].map(|(c, b)| (c, code.to_string(), b)), "the blocks each deployment stands in");
        assert_eq!(new.panels, new.chains.iter().map(|(c, ..)| (*c, "0x4ed1d231cd27a84517f183f1455188713dbd06d1".to_string())).collect::<Vec<_>>());
        assert_eq!((&new.quote_type, &new.kind, new.standard), (&e.quote_type, &e.kind, true), "both ask the same quote and read the same way");
        assert_eq!((by_code(code), by_code(&e.chains[0].1)), (Some(new), Some(e)), "each code names its own");
        let named = |p: &Preset| (p.name.as_str() == "ERAVON - 担保交易", p.name_en.as_str() == "ERAVON - Escrow");
        assert_eq!((named(new), named(e)), ((true, true), (false, false)));
        assert_eq!(p.iter().map(|p| p.earlier).collect::<Vec<_>>(), [false, true, false], "a contract that another took the place of says so itself");
        assert!(e.standard && e.name.starts_with("ERAVON") && all().iter().any(|k| k.name == e.kind));
        assert_eq!(e.on(1), Some(("0x9fcd87aa6d3f7b07234d4eba0cd8277506802498b41c377764ef05b3afb5583f", 26108679)));
        assert_eq!(e.on(11155111).map(|x| x.1), Some(12010682));
        assert!(galeed_venue::abi::tuple_types(&e.quote_type).is_some_and(|t| t.len() == 15));
        assert!(by_code("0x9FCD87AA6D3F7B07234D4EBA0CD8277506802498B41C377764EF05B3AFB5583F").is_some());
        assert_eq!(by_code(&e.chains[0].1), Some(e), "the code is known whatever chain it is asked on");
        assert_eq!(e.panel_on(1), Some("0x4ed1d231cd27a84517f183f1455188713dbd06d1"));
        assert_eq!(e.panel_on(11155111), e.panel_on(1));
        assert_eq!(e.panel_on(5), None);
        assert_eq!(e.on(10), Some(("0x9fcd87aa6d3f7b07234d4eba0cd8277506802498b41c377764ef05b3afb5583f", 160086565)), "OP Mainnet:实例码哈希与主网同,标准合约头一个有码的块(2026-11-29 现核)");
        assert_eq!((e.on(8_453).map(|x| x.1), e.panel_on(8_453)), (Some(70_877_549), e.panel_on(1)), "Base: read on the chain by three nodes, 2026-12-27");
        assert_eq!(e.panel_on(10), e.panel_on(1), "陪审合约 OP 同址");
        assert!(by_code("0x9fcd87aa6d3f7b07234d4eba0cd8277506802498b41c377764ef05b3afb5583f").is_some(), "OP 上的 ERAVON 场所认得出");
    }

    #[test]
    fn a_standard_on_the_test_networks_alone_is_known_by_its_code_and_offered_there_and_nowhere_else() {
        let p = &presets()[2];
        let code = "0xda5d2dea137975e82a70010ac0f469e3ab7d075e7f9e06d6c8ed26c9e8b59281";
        assert_eq!((p.name.as_str(), p.name_en.as_str(), p.kind.as_str(), p.standard), ("MIKNAH - 服务合同", "MIKNAH - Service contract", "MIKNAH", true));
        assert_eq!((by_code(code), p.panel.as_str()), (Some(p), "0xc8b495e85131520d795e9779b47fc71addca22d9"));
        assert_eq!(p.chains, [(11155111, 12435348), (11155420, 53364225), (84532, 78045705)].map(|(c, b)| (c, code.to_string(), b)), "the block the standard's own contract stands from, read on each chain by two nodes, 2026-12-29");
        assert!(presets().iter().all(Preset::deployed) && p.chains.iter().all(|(c, ..)| p.panel_on(*c) == Some(p.panel.as_str())));
        for c in [1, 10, 8_453] {
            assert_eq!((p.deployed_at(code, c), p.on(c), p.panel_on(c)), (None, None, None), "victim: a judge offered a venue on a chain it is not listed for");
        }
        let names = |ty: &str| galeed_venue::abi::tuple_types(ty).unwrap().into_iter().map(|(t, n)| format!("{t} {n}")).collect::<Vec<_>>();
        let less: Vec<String> = names(&presets()[0].quote_type).into_iter().filter(|c| !c.ends_with("lapseDefault")).collect();
        assert_eq!((names(&p.quote_type), less.len()), (less, 14), "the escrow standard's quote without what a lapse does");
    }

    #[test]
    fn every_declaration_shipped_is_in_the_standards_table_cell_by_cell_and_each_kind_fits_the_type_answered() {
        use crate::standards::{of, Kind};
        let fits = |k: Kind, ty: &str| match k {
            Kind::Flag => ty == "bool",
            Kind::Hash => ty == "bytes32",
            Kind::Address => ty == "address",
            Kind::Amount => ty == "uint256",
            Kind::Word(_) => ty == "uint8",
            Kind::Time | Kind::Block | Kind::Period => ty == "uint64",
            Kind::Periods => ["uint32", "uint64"].contains(&ty),
            Kind::Count | Kind::Index => ty.starts_with("uint"),
        };
        for p in presets() {
            let standard = p.codes().next().and_then(of).expect("in the table");
            let mut seen = 0;
            for v in p.views() {
                let types = galeed_venue::abi::tuple_types(&v.returns).expect("a tuple");
                let view = standard.view(&v.function, types.len()).unwrap_or_else(|| panic!("{} {}: victim: a judge shown a figure whose kind nobody said", p.name_en, v.function));
                assert!(types.iter().zip(view.cells).all(|((ty, _), k)| fits(*k, ty)), "{} {}", p.name_en, v.function);
                seen += 1;
            }
            assert_eq!(seen, standard.views.len(), "{}: nothing in the table that is not declared", p.name_en);
            assert!(standard.shown.iter().all(|d| standard.views.iter().any(|v| v.function == d.function && d.at < v.cells.len())));
        }
        let miknah = presets()[2].views();
        let named: Vec<(String, String)> = of(&presets()[2].code_hash).unwrap().shown.iter().map(|d| (d.function.to_string(), galeed_venue::abi::tuple_types(&miknah.iter().find(|v| v.function == d.function).unwrap().returns).unwrap()[d.at].1.clone())).collect();
        assert_eq!(named.iter().map(|(f, n)| format!("{f}.{n}")).collect::<Vec<_>>(), ["status.settled", "head.counted", "escrow.reserve", "escrow.standbyHeld"]);
    }

    #[test]
    fn a_cases_code_is_the_proxy_of_the_logic_its_standard_names_and_the_panel_book_is_another_contract() {
        for p in presets() {
            let logic = galeed::hexform::decode(&p.logic).filter(|b| b.len() == 20).unwrap_or_else(|| panic!("{} names no logic", p.name_en));
            let proxy: Vec<u8> = [&galeed_venue::deployment::PROXY_RUNS[..], &logic, &galeed_venue::deployment::PROXY_ENDS].concat();
            let code = galeed::hexform::encode(&galeed::cryptox::keccak256(&proxy));
            assert!(p.codes().count() > 0 && p.codes().all(|c| c == code), "{}: victim: a judge whose venue is looked for at a contract that is not its own", p.name_en);
            assert!(std::iter::once(&p.panel).chain(p.panels.iter().map(|(_, a)| a)).all(|a| *a != p.logic), "{}", p.name_en);
        }
    }

    #[test]
    fn a_code_is_known_on_any_chain_and_a_deployment_only_on_the_chains_listed_with_that_same_code() {
        let e = &presets()[1];
        let code = e.chains[0].1.clone();
        assert_eq!(by_code(&code.to_ascii_uppercase()).map(|p| p.quote_type.as_str()), Some(e.quote_type.as_str()), "name, kind and quote type by the code alone");
        assert!(by_code(&format!("0x{}", "00".repeat(32))).is_none(), "a code no preset lists is no preset");
        assert_eq!(e.deployed_at(&code, 11155111), Some(12010682), "listed chain, same code: its first block");
        assert_eq!(e.deployed_at(&code, 11155420), None, "a chain outside the table has no deployment");
        assert_eq!(e.panel_on(11155420), None, "nor a panel");
        let other = Preset { chains: vec![(1, code.clone(), 7), (10, format!("0x{}", "ab".repeat(32)), 9)], ..e.clone() };
        assert_eq!(other.deployed_at(&code, 1), Some(7));
        assert_eq!(other.deployed_at(&code, 10), None, "the chain lists another code: not this venue's deployment");
        assert!(other.is_code(&format!("0x{}", "AB".repeat(32))), "either listed code names the preset");
    }
}
