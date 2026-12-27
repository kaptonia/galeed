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
    pub kind: String,
    pub quote_type: String,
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

    pub fn on(&self, chain: u64) -> Option<(&str, u64)> {
        self.chains.iter().find(|(c, _, _)| *c == chain).map(|(_, h, b)| (h.as_str(), *b))
    }

    pub fn panel_on(&self, chain: u64) -> Option<&str> {
        self.panels.iter().find(|(c, _)| *c == chain).map(|(_, p)| p.as_str())
    }

    pub fn is_code(&self, code_hash: &str) -> bool {
        let h = code_hash.trim().to_ascii_lowercase();
        self.chains.iter().any(|(_, c, _)| *c == h)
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
                kind: s(p, "kind"),
                quote_type: s(p, "quote_type"),
                chains: p.get("chains").and_then(Value::as_arr).map_or(&[][..], |a| a.as_slice()).iter().map(|c| (int(c, "chain"), s(c, "code_hash").to_ascii_lowercase(), int(c, "first_block"))).collect(),
                panels: p.get("chains").and_then(Value::as_arr).map_or(&[][..], |a| a.as_slice()).iter().filter(|c| !s(c, "panel").is_empty()).map(|c| (int(c, "chain"), s(c, "panel").to_ascii_lowercase())).collect(),
            })
            .collect()
    })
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
        assert_eq!(k[0].views.iter().map(|v| (v.function.as_str(), v.role.as_str(), v.at)).collect::<Vec<_>>(), vec![("feeQuoted", galeed_cli::names::ROLE_AMOUNT_CAP, 1)]);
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
        assert_eq!(p.len(), 2);
        let (new, e) = (&p[0], &p[1]);
        let code = "0x231091139f91a9d0914d6e477cb7b93aaac3dc3bbffd0cf452fe6f1fd0cf5519";
        assert_eq!(new.chains, [(1, 26717660), (11155111, 12419355), (10, 161363659), (8453, 75678669), (11155420, 53261611), (84532, 77019497)].map(|(c, b)| (c, code.to_string(), b)), "the blocks each deployment stands in");
        assert_eq!(new.panels, new.chains.iter().map(|(c, ..)| (*c, "0x4ed1d231cd27a84517f183f1455188713dbd06d1".to_string())).collect::<Vec<_>>());
        assert_eq!((&new.quote_type, &new.kind, new.standard), (&e.quote_type, &e.kind, true), "both ask the same quote and read the same way");
        assert_eq!((by_code(code), by_code(&e.chains[0].1)), (Some(new), Some(e)), "each code names its own");
        let named = |p: &Preset| (p.name.as_str() == "ERAVON - 担保交易", p.name_en.as_str() == "ERAVON - Escrow");
        assert_eq!((named(new), named(e)), ((true, true), (false, false)));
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
