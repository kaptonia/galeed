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

pub fn preset_for(chain: u64, code_hash: &str) -> Option<&'static Preset> {
    let h = code_hash.trim().to_ascii_lowercase();
    presets().iter().find(|p| p.on(chain).is_some_and(|(c, _)| c == h))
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
        assert_eq!(p.len(), 1);
        let e = &p[0];
        assert!(e.standard && e.name.starts_with("ERAVON") && all().iter().any(|k| k.name == e.kind));
        assert_eq!(e.on(1), Some(("0x9fcd87aa6d3f7b07234d4eba0cd8277506802498b41c377764ef05b3afb5583f", 26108679)));
        assert_eq!(e.on(11155111).map(|x| x.1), Some(12010682));
        assert!(galeed_venue::abi::tuple_types(&e.quote_type).is_some_and(|t| t.len() == 15));
        assert!(preset_for(1, "0x9FCD87AA6D3F7B07234D4EBA0CD8277506802498B41C377764EF05B3AFB5583F").is_some());
        assert!(preset_for(5, &e.chains[0].1).is_none());
        assert_eq!(e.panel_on(1), Some("0x4ed1d231cd27a84517f183f1455188713dbd06d1"));
        assert_eq!(e.panel_on(11155111), e.panel_on(1));
        assert_eq!(e.panel_on(5), None);
        assert_eq!(e.on(10), Some(("0x9fcd87aa6d3f7b07234d4eba0cd8277506802498b41c377764ef05b3afb5583f", 160086565)), "OP Mainnet:实例码哈希与主网同,标准合约头一个有码的块(2026-11-29 现核)");
        assert_eq!(e.panel_on(10), e.panel_on(1), "陪审合约 OP 同址");
        assert!(preset_for(10, "0x9fcd87aa6d3f7b07234d4eba0cd8277506802498b41c377764ef05b3afb5583f").is_some(), "OP 上的 ERAVON 场所认得出");
    }
}
