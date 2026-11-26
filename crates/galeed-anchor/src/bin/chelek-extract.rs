#![forbid(unsafe_code)]

use galeed::json::{self, Value};
use std::path::Path;

const VIEWS: [&str; 4] = ["calendarBound", "holds", "managerOf", "ledger"];
const EVENTS: [&str; 4] = ["Proposed", "Objected", "Executed", "Dismissed"];
const WRITES: [&str; 3] = ["propose", "executeProposal", "rescue"];
const STRUCTURAL: [&str; 8] = ["setSchedule", "setSuccessor", "appoint", "setRetention", "affirm", "transferSeats", "bindWallet", "allow"];
const ARTIFACTS: [&str; 3] = ["Chelek.sol/Chelek.json", "ChelekWallet.sol/ChelekWallet.json", "ChelekLedger.sol/ChelekLedger.json"];

fn die(msg: &str) -> ! {
    eprintln!("chelek-extract: {msg}");
    std::process::exit(2)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [dir, out] = args.as_slice() else { die("usage: chelek-extract <standard-dir> <out.rs>") };
    let dir = Path::new(dir);
    let table = std::fs::read_to_string(dir.join("CODEHASH.md")).unwrap_or_else(|_| die("CODEHASH.md unreadable"));
    let logic = row(&table, "logic");
    let proxy = row(&table, "proxyCodeHash");
    let deployer = after(&table, "public deployer `").unwrap_or_else(|| die("CODEHASH.md names no public deployer"));
    let abis: Vec<Vec<Value>> = ARTIFACTS.iter().map(|a| abi_of(&dir.join("out").join(a))).collect();
    let company = &abis[0];
    let mut body = String::new();
    for name in VIEWS.iter().chain(WRITES.iter()) {
        body.push_str(&format!("        {}\n", function_line(one(company, "function", name))));
    }
    for name in EVENTS {
        body.push_str(&format!("        {}\n", event_line(one(company, "event", name))));
    }
    let mut structs: Vec<(String, String)> = Vec::new();
    for name in VIEWS.iter().chain(WRITES.iter()) {
        for p in arr(one(company, "function", name), "inputs") {
            collect_struct(p, &mut structs);
        }
    }
    let structs_text: String = structs.iter().map(|(_, s)| format!("        {s}\n")).collect();
    let structural: Vec<String> = STRUCTURAL
        .iter()
        .map(|name| {
            let hits: Vec<&Value> = abis.iter().flat_map(|a| a.iter()).filter(|e| str_of(e, "type") == "function" && str_of(e, "name") == *name).collect();
            match hits.as_slice() {
                [e] => signature(e),
                _ => die(&format!("structural function {name} found {} times", hits.len())),
            }
        })
        .collect();
    let text = format!(
        "use alloy_sol_types::sol;\n\
         \n\
         pub const PROXY_CODE_HASH: &str = \"{proxy}\";\n\
         pub const LOGIC: &str = \"{logic}\";\n\
         pub const DEPLOYER: &str = \"{deployer}\";\n\
         \n\
         pub const STRUCTURAL: [&str; {n}] = [{structural}];\n\
         \n\
         sol! {{\n    \
             interface Chelek {{\n{structs_text}{body}    }}\n\
         }}\n",
        n = structural.len(),
        structural = structural.iter().map(|s| format!("\"{s}\"")).collect::<Vec<_>>().join(", "),
    );
    std::fs::write(out, text).unwrap_or_else(|_| die("output unwritable"));
}

fn row(table: &str, key: &str) -> String {
    let lead = format!("| 1 | `{key}` | `");
    table.lines().find_map(|l| l.strip_prefix(&lead).and_then(|r| r.split('`').next()).map(str::to_string)).unwrap_or_else(|| die(&format!("CODEHASH.md has no mainnet row for {key}")))
}

fn after(text: &str, lead: &str) -> Option<String> {
    let i = text.find(lead)? + lead.len();
    text[i..].split('`').next().map(str::to_string)
}

fn abi_of(path: &Path) -> Vec<Value> {
    let text = std::fs::read_to_string(path).unwrap_or_else(|_| die(&format!("{} unreadable (run forge build in the copy)", path.display())));
    let start = text.find("\"abi\":").map(|i| i + 6).unwrap_or_else(|| die("artifact has no abi"));
    let body = &text[start..];
    let (mut depth, mut in_str, mut esc, mut end) = (0i32, false, false, 0usize);
    for (i, c) in body.char_indices() {
        if in_str {
            match (esc, c) {
                (true, _) => esc = false,
                (false, '\\') => esc = true,
                (false, '"') => in_str = false,
                _ => {}
            }
            continue;
        }
        match c {
            '"' => in_str = true,
            '[' => depth += 1,
            ']' => {
                depth -= 1;
                if depth == 0 {
                    end = i + 1;
                    break;
                }
            }
            _ => {}
        }
    }
    match json::read_open(body[..end].trim().as_bytes()) {
        Some(Value::Arr(a)) => a,
        _ => die("abi unreadable"),
    }
}

fn str_of<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(Value::as_str).unwrap_or_default()
}

fn arr<'a>(v: &'a Value, k: &str) -> &'a [Value] {
    match v.get(k) {
        Some(Value::Arr(a)) => a,
        _ => &[],
    }
}

fn one<'a>(abi: &'a [Value], kind: &str, name: &str) -> &'a Value {
    let hits: Vec<&Value> = abi.iter().filter(|e| str_of(e, "type") == kind && str_of(e, "name") == name).collect();
    match hits.as_slice() {
        [e] => e,
        _ => die(&format!("{kind} {name} found {} times", hits.len())),
    }
}

fn sol_type(p: &Value) -> String {
    let t = str_of(p, "type");
    match t.strip_prefix("tuple") {
        Some(suffix) => {
            let internal = str_of(p, "internalType");
            let name = internal.trim_start_matches("struct ").split('[').next().unwrap_or_default();
            format!("{}{suffix}", name.rsplit('.').next().unwrap_or(name))
        }
        None => t.to_string(),
    }
}

fn canonical_type(p: &Value) -> String {
    let t = str_of(p, "type");
    match t.strip_prefix("tuple") {
        Some(suffix) => format!("({}){suffix}", arr(p, "components").iter().map(canonical_type).collect::<Vec<_>>().join(",")),
        None => t.to_string(),
    }
}

fn signature(e: &Value) -> String {
    let args = arr(e, "inputs").iter().map(canonical_type).collect::<Vec<_>>().join(",");
    [str_of(e, "name"), "(", &args, ")"].concat()
}

fn param(p: &Value, location: bool) -> String {
    let t = sol_type(p);
    let dynamic = t.ends_with(']') || t == "bytes" || t == "string" || str_of(p, "type").starts_with("tuple");
    let loc = if location && dynamic { " memory" } else { "" };
    let name = str_of(p, "name");
    if name.is_empty() { format!("{t}{loc}") } else { format!("{t}{loc} {name}") }
}

fn function_line(e: &Value) -> String {
    let inputs: Vec<String> = arr(e, "inputs").iter().map(|p| param(p, true)).collect();
    let outputs: Vec<String> = arr(e, "outputs").iter().map(|p| param(p, true)).collect();
    let view = if str_of(e, "stateMutability") == "view" { " view" } else { "" };
    let returns = if outputs.is_empty() { String::new() } else { format!(" returns ({})", outputs.join(", ")) };
    format!("function {}({}) external{view}{returns};", str_of(e, "name"), inputs.join(", "))
}

fn event_line(e: &Value) -> String {
    let inputs: Vec<String> = arr(e, "inputs")
        .iter()
        .map(|p| {
            let indexed = if p.get("indexed") == Some(&Value::Bool(true)) { " indexed" } else { "" };
            format!("{}{indexed} {}", sol_type(p), str_of(p, "name"))
        })
        .collect();
    format!("event {}({});", str_of(e, "name"), inputs.join(", "))
}

fn collect_struct(p: &Value, out: &mut Vec<(String, String)>) {
    if !str_of(p, "type").starts_with("tuple") {
        return;
    }
    for c in arr(p, "components") {
        collect_struct(c, out);
    }
    let name = sol_type(p).split('[').next().unwrap_or_default().to_string();
    if out.iter().any(|(n, _)| *n == name) {
        return;
    }
    let fields: Vec<String> = arr(p, "components").iter().map(|c| format!("{} {};", sol_type(c), str_of(c, "name"))).collect();
    out.push((name.clone(), format!("struct {name} {{ {} }}", fields.join(" "))));
}
