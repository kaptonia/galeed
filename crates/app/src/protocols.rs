use galeed::hexform;
use galeed::json::{self, Value};
use std::path::{Path, PathBuf};

const BOOK_FILE: &str = galeed_store::places::fixed::PROTOCOLS;
pub const TABLE_FILE: &str = "protocol-table";

pub fn table_file_name(bytes: &[u8]) -> String {
    format!("{TABLE_FILE}-{}{}", &galeed::hexform::encode(&galeed::cryptox::sha256(bytes)).trim_start_matches("0x")[..12], json::FILE_EXT)
}

pub mod key {
    pub const ITEMS: &str = "items";
    pub const ITEMS_MD: &str = "items_md";
    pub const NAME_MD: &str = "name_md";
    pub const SCENE_MD: &str = "scene_md";
    pub const KIND: &str = "kind";
    pub const NAME: &str = "name";
    pub const SCENE: &str = "scene";
    pub const TEXT_MD: &str = "text_md";
    pub const ROWS: &str = "rows";
    pub const BYTES: &str = "bytes";
    pub const HASH: &str = "hash";
    pub const IN_USE: &str = "inUse";
}

pub const R_NAME_EMPTY: &str = "protocol-name-empty";
pub const R_ITEM_EMPTY: &str = "protocol-item-empty";
pub const R_NOT_A_PROTOCOL: &str = "protocol-not-a-protocol";
pub const R_IN_USE: &str = "protocol-in-use";
pub const R_UNKNOWN: &str = "protocol-unknown";

pub fn kind_literal() -> String {
    galeed::literals::by_use(galeed::literals::USE_PROTOCOL_KIND).unwrap_or_default()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Protocol {
    pub name: String,
    pub scene: String,
    pub text_md: String,
    pub items: Vec<String>,
}

impl Protocol {
    pub fn of_draft(v: &Value) -> Result<Protocol, &'static str> {
        let text = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
        let name = text(key::NAME).trim().to_string();
        if name.is_empty() {
            return Err(R_NAME_EMPTY);
        }
        let items: Vec<String> = match v.get(key::ITEMS) {
            Some(Value::Arr(a)) => a.iter().map(|x| x.as_str().map(|s| s.trim().to_string()).unwrap_or_default()).collect(),
            _ => Vec::new(),
        };
        if items.iter().any(String::is_empty) {
            return Err(R_ITEM_EMPTY);
        }
        Ok(Protocol { name, scene: text(key::SCENE).trim().to_string(), text_md: text(key::TEXT_MD), items })
    }

    pub fn bytes(&self) -> Vec<u8> {
        json::canonical(&self.doc()).expect("协议文档只有串,在 §3.1 值域内")
    }

    fn doc(&self) -> Value {
        Value::Obj(vec![
            (key::ITEMS_MD.to_string(), Value::Arr(self.items.iter().map(|i| Value::Str(i.clone())).collect())),
            (key::KIND.to_string(), Value::Str(kind_literal())),
            (key::NAME_MD.to_string(), Value::Str(self.name.clone())),
            (key::SCENE_MD.to_string(), Value::Str(self.scene.clone())),
            (key::TEXT_MD.to_string(), Value::Str(self.text_md.clone())),
        ])
    }


    pub fn doc_bytes(&self) -> Result<Vec<u8>, &'static str> {
        let b = self.bytes();
        galeed::json::accept(&b).map(|_| b).map_err(|t| t.name())
    }

    pub fn of_bytes(b: &[u8]) -> Option<Protocol> {
        let v = galeed::json::accept(b).ok()?;
        if v.get(key::KIND).and_then(Value::as_str) != Some(kind_literal().as_str()) {
            return None;
        }
        let member = |k: &str| v.get(k).cloned().unwrap_or(Value::Null);
        let draft = Value::Obj(vec![
            (key::ITEMS.to_string(), member(key::ITEMS_MD)),
            (key::NAME.to_string(), member(key::NAME_MD)),
            (key::SCENE.to_string(), member(key::SCENE_MD)),
            (key::TEXT_MD.to_string(), member(key::TEXT_MD)),
        ]);
        Protocol::of_draft(&draft).ok()
    }
}

pub fn hash_of(p: &Protocol) -> String {
    hexform::encode(&galeed_papers::doc::doc_id(&p.bytes()))
}


#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub hash: String,
    pub protocol: Protocol,
}

fn book_path(data: &Path, verifier: &str) -> Option<PathBuf> {
    galeed_store::places::papers_dir(data, verifier).map(|p| p.join(BOOK_FILE))
}

pub fn library(data: &Path, verifier: &str) -> Result<Vec<Row>, String> {
    let Some(v) = crate::kept::load(book_path(data, verifier).as_deref())? else { return Ok(Vec::new()) };
    let rows = match v.get(key::ROWS) {
        Some(Value::Arr(a)) => a.clone(),
        _ => Vec::new(),
    };
    Ok(rows
        .iter()
        .filter_map(|r| {
            let hash = r.get(key::HASH).and_then(Value::as_str)?.to_string();
            let bytes = hexform::decode_form(r.get(key::BYTES).and_then(Value::as_str)?);
            Some(Row { hash, protocol: Protocol::of_bytes(&bytes)? })
        })
        .collect())
}

fn write_library(data: &Path, verifier: &str, rows: &[Row]) -> Result<(), String> {
    let turn = crate::kept::changing();
    let path = book_path(data, verifier).ok_or_else(|| verifier.to_string())?;
    let face = |r: &Row| Value::Obj(vec![(key::BYTES.to_string(), Value::Str(hexform::encode(&r.protocol.bytes()))), (key::HASH.to_string(), Value::Str(r.hash.clone()))]);
    crate::kept::rewrite(&turn, &path, &Value::Obj(vec![(key::ROWS.to_string(), Value::Arr(rows.iter().map(face).collect()))]))
}

pub fn save(data: &Path, verifier: &str, p: &Protocol) -> Result<Row, String> {
    let _turn = crate::kept::changing();
    p.doc_bytes().map_err(str::to_string)?;
    let mut rows = library(data, verifier)?;
    let row = Row { hash: hash_of(p), protocol: p.clone() };
    if !rows.iter().any(|r| r.hash == row.hash) {
        rows.push(row.clone());
        write_library(data, verifier, &rows)?;
    }
    galeed::marks::mark(galeed::marks::Feature::R1);
    Ok(row)
}

pub fn edit(data: &Path, verifier: &str, hash: &str, p: &Protocol) -> Result<Row, String> {
    let _turn = crate::kept::changing();
    p.doc_bytes().map_err(str::to_string)?;
    let rows = library(data, verifier)?;
    if !rows.iter().any(|r| r.hash.eq_ignore_ascii_case(hash)) {
        return Err(R_UNKNOWN.to_string());
    }
    if in_use(data, verifier, hash)? {
        return Err(R_IN_USE.to_string());
    }
    let row = Row { hash: hash_of(p), protocol: p.clone() };
    let mut next: Vec<Row> = rows.into_iter().filter(|r| !r.hash.eq_ignore_ascii_case(hash) && r.hash != row.hash).collect();
    next.push(row.clone());
    write_library(data, verifier, &next)?;
    galeed::marks::mark(galeed::marks::Feature::R1);
    Ok(row)
}

pub fn in_use(data: &Path, verifier: &str, hash: &str) -> Result<bool, String> {
    Ok(in_use_by(&crate::inbox::named_protocols(data, verifier)?, hash))
}

pub fn in_use_by(named: &[String], hash: &str) -> bool {
    let Some(of) = hexform::decode_form(hash).try_into().ok() else { return false };
    named.iter().any(|said| galeed_papers::doc::names(said, &of))
}



pub fn table(data: &Path, verifier: &str) -> Result<Vec<(Row, bool)>, String> {
    library(data, verifier)?.into_iter().map(|r| in_use(data, verifier, &r.hash).map(|u| (r, u))).collect()
}

pub fn table_of(library: Vec<Row>, named: &[String]) -> Vec<(Row, bool)> {
    library.into_iter().map(|r| {
        let used = in_use_by(named, &r.hash);
        (r, used)
    }).collect()
}

pub fn table_bytes(rows: &[(Row, bool)]) -> Vec<u8> {
    json::canonical(&Value::Obj(vec![(
        key::ROWS.to_string(),
        Value::Arr(
            rows.iter()
                .map(|(r, _)| Value::Obj(vec![(key::HASH.to_string(), Value::Str(r.hash.clone())), (key::NAME.to_string(), Value::Str(r.protocol.name.clone())), (key::SCENE.to_string(), Value::Str(r.protocol.scene.clone()))]))
                .collect(),
        ),
    )]))
    .expect("目录只有串,在 §3.1 值域内")
}

pub fn export_table(data: &Path, verifier: &str, dir: Option<&Path>) -> Result<PathBuf, String> {
    let rows = table(data, verifier)?;
    let bytes = table_bytes(&rows);
    let at = crate::actions::export_dir(data, dir).join(table_file_name(&bytes));
    crate::actions::land_export(&at, &bytes)?;
    galeed::marks::mark(galeed::marks::Feature::R1);
    Ok(at)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TableRow {
    pub hash: String,
    pub name: String,
    pub scene: String,
}

pub const R_TABLE_SHAPE: &str = "protocol-table-shape";

pub fn read_table(bytes: &[u8]) -> Result<Vec<TableRow>, String> {
    let v = json::read_open(bytes).ok_or_else(|| R_TABLE_SHAPE.to_string())?;
    let Some(Value::Arr(rows)) = v.get(key::ROWS) else { return Err(R_TABLE_SHAPE.to_string()) };
    rows.iter()
        .map(|r| {
            let text = |k: &str| r.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
            let hash = text(key::HASH);
            if !hexform::is_hex32(&hash) {
                return Err(R_TABLE_SHAPE.to_string());
            }
            Ok(TableRow { hash: hash.to_ascii_lowercase(), name: text(key::NAME), scene: text(key::SCENE) })
        })
        .collect()
}

pub fn find(data: &Path, verifier: &str, hash: &str) -> Result<Protocol, String> {
    library(data, verifier)?.into_iter().find(|r| r.hash.eq_ignore_ascii_case(hash)).map(|r| r.protocol).ok_or_else(|| R_UNKNOWN.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hash_is_the_doc_id_of_the_canonical_bytes() {
        let p = Protocol { name: "封样".into(), scene: "仓库".into(), text_md: "照做".into(), items: vec!["拍铭牌".into()] };
        assert_eq!(hash_of(&p), hexform::encode(&galeed::cryptox::sha256(&p.bytes())));
        assert_eq!(Protocol::of_bytes(&p.bytes()), Some(p));
    }
}

#[cfg(test)]
mod export_tests {
    use super::*;

    #[test]
    fn a_changed_table_lands_beside_the_last_and_the_same_one_is_already_there() {
        let (_turn, d, me) = crate::desk_port::bench::vault(&[11u8; 16], "verifier");
        let out = d.join("out");
        let p = |name: &str| Protocol { name: name.into(), scene: "仓库".into(), text_md: "照做".into(), items: vec!["拍铭牌".into()] };
        save(&d, &me, &p("封样")).expect("saved");
        let first = export_table(&d, &me, Some(&out)).expect("exported");
        assert_eq!(export_table(&d, &me, Some(&out)).expect("again"), first, "同一张表再导出即那一份");
        save(&d, &me, &p("拆箱")).expect("saved");
        let second = export_table(&d, &me, Some(&out)).expect("a changed table exports");
        assert_ne!(second, first, "改过的表另落一份");
        assert!(first.is_file() && second.is_file());
        assert_eq!(read_table(&std::fs::read(&second).unwrap()).expect("reads").len(), 2);
    }
}

#[cfg(test)]
mod md_tests {
    use super::*;

    #[test]
    fn a_protocol_written_in_chinese_is_a_galeed_document() {
        let p = Protocol { name: "封样".into(), scene: "仓库".into(), text_md: "照做".into(), items: vec!["拍铭牌".into()] };
        let b = p.doc_bytes().expect("中文规程过 galeed/1 §3");
        let v = galeed::json::accept(&b).unwrap();
        for k in [key::NAME_MD, key::SCENE_MD, key::ITEMS_MD, key::TEXT_MD] {
            assert!(v.get(k).is_some(), "人写文字住 {k}");
        }
        for k in [key::NAME, key::SCENE, key::ITEMS] {
            assert!(v.get(k).is_none(), "骨架成员 {k} 不收人写文字");
        }
        assert_eq!(Protocol::of_bytes(&b), Some(p));
    }
}
