use crate::codes::{Exit, Key, Reason};
use std::io::Write;
use galeed::json::{self, Value};

pub struct Answer {
    pub exit: Exit,
    pub value: Value,
    pub told: Option<String>,
}

impl Answer {
    pub fn telling(self, line: String) -> Answer {
        Answer { told: Some(line), ..self }
    }

    pub fn with(self, members: Vec<(Key, Value)>) -> Answer {
        let value = match self.value {
            Value::Obj(mut ms) => {
                ms.extend(members.into_iter().map(|(k, v)| (k.as_str().to_string(), v)));
                Value::Obj(ms)
            }
            other => other,
        };
        Answer { value, ..self }
    }
}

pub(crate) fn obj(members: Vec<(Key, Value)>) -> Value {
    Value::Obj(
        members
            .into_iter()
            .map(|(k, v)| (k.as_str().to_string(), v))
            .collect(),
    )
}

pub fn s(x: &str) -> Value {
    Value::Str(x.to_string())
}

pub fn affirmed(members: Vec<(Key, Value)>) -> Answer {
    let mut ms = vec![(Key::Ok, Value::Bool(true))];
    ms.extend(members);
    Answer {
        exit: Exit::Affirmed,
        value: obj(ms),
        told: None,
    }
}

pub fn denied(reason: Reason, members: Vec<(Key, Value)>) -> Answer {
    at(Exit::Denied, reason, members)
}

pub fn partial(reason: Reason, members: Vec<(Key, Value)>) -> Answer {
    at(Exit::Partial, reason, members)
}

pub fn unanswered(reason: Reason, members: Vec<(Key, Value)>) -> Answer {
    let detail = members.iter().find_map(|(k, v)| match (k, v) {
        (Key::Detail, Value::Str(d)) => Some(d.clone()),
        _ => None,
    });
    let token = members.iter().any(|(k, _)| *k == Key::Token);
    way_out(at(Exit::Unanswered, reason, members), reason, detail.as_deref(), token)
}

pub fn unanswered_as_is(value: Value) -> Answer {
    let reason = value.get(Key::Reason.as_str()).and_then(Value::as_str).and_then(crate::codes::reason_of);
    let detail = value.get(Key::Detail.as_str()).and_then(Value::as_str).map(str::to_string);
    let token = value.get(Key::Token.as_str()).is_some();
    let a = verbatim(Exit::Unanswered, value);
    match reason {
        Some(r) => way_out(a, r, detail.as_deref(), token),
        None => a,
    }
}

fn way_out(a: Answer, reason: Reason, detail: Option<&str>, token: bool) -> Answer {
    let asked = detail.and_then(galeed_chain::rpc::proxy_credentials_of).or_else(|| galeed_chain::rpc::proxy_asked_last().filter(|_| reason == Reason::Read));
    match asked {
        Some(given) => {
            let (t, said) = if given { ("PROXY_CREDENTIALS_REFUSED", Said::ProxyCredentialsRefused) } else { ("PROXY_CREDENTIALS_MISSING", Said::ProxyCredentialsMissing) };
            let a = if reason == Reason::Read && !token { a.with(vec![(Key::Token, s(t))]) } else { a };
            a.telling(said.text().to_string())
        }
        None => match galeed_chain::rpc::script_trouble_last().filter(|_| reason == Reason::Read) {
            Some(x) => a.telling(script_line(x)),
            None => a,
        },
    }
}

pub fn over_asks_line() -> String {
    let (what, next) = (galeed_glue::book::OVER_ASKS_WORDS, galeed_glue::book::OVER_ASKS_NEXT_WORDS);
    format!("{} {}", say(what.0, what.1), say(next.0, next.1))
}

fn script_line(x: galeed_chain::rpc::PacTrouble) -> String {
    match x {
        galeed_chain::rpc::PacTrouble::RemoteHttp => Said::PacRemoteHttp.text().to_string(),
        galeed_chain::rpc::PacTrouble::Unfetched => Said::PacUnfetched.text().to_string(),
        other => Said::PacFailed.text().replace("{0}", other.code()),
    }
}

fn at(exit: Exit, reason: Reason, members: Vec<(Key, Value)>) -> Answer {
    let mut ms = vec![
        (Key::Ok, Value::Bool(false)),
        (Key::Reason, s(reason.as_str())),
    ];
    ms.extend(members);
    Answer {
        exit,
        value: obj(ms),
        told: None,
    }
}

pub fn verbatim(exit: Exit, value: Value) -> Answer {
    Answer { exit, value, told: None }
}

pub fn emit(a: Answer) -> ! {
    if let Some(line) = &a.told {
        eprintln!("{line}");
    }
    let code = a.exit.code();
    let bytes = match json::canonical(&a.value) {
        Ok(b) => b,
        Err(_) => misuse(Reason::Args, Subject::Program, Said::NotInt),
    };
    let mut out = std::io::stdout().lock();
    let _ = out.write_all(&bytes);
    let _ = out.flush();
    drop(out);
    std::process::exit(code as i32)
}

pub fn frame(v: &Value) {
    let mut bytes = json::canon_bytes(v);
    const ERROR_CODE: &[u8] = b"{\"error\":{\"code\":";
    if v.member("error").and_then(|e| e.member("code")).is_some() && bytes.starts_with(ERROR_CODE) {
        bytes.insert(ERROR_CODE.len(), b'-');
    }
    bytes.push(b'\n');
    let mut out = std::io::stdout().lock();
    let _ = out.write_all(&bytes);
    let _ = out.flush();
}

pub fn finish() -> ! {
    let _ = std::io::stdout().lock().flush();
    std::process::exit(Exit::Affirmed.code() as i32)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang {
    Zh,
    En,
}

pub fn lang_of(var: impl Fn(&str) -> Option<String>) -> Lang {
    let set = ["LC_ALL", "LC_MESSAGES", "LANG", "LANGUAGE"].iter().find_map(|k| var(k).map(|v| v.trim().to_string()).filter(|v| !v.is_empty()));
    match set {
        Some(v) if v.split(':').next().unwrap_or("").to_ascii_lowercase().starts_with("zh") => Lang::Zh,
        _ => Lang::En,
    }
}

pub fn lang() -> Lang {
    static L: std::sync::OnceLock<Lang> = std::sync::OnceLock::new();
    *L.get_or_init(|| lang_of(|k| std::env::var(k).ok()))
}

pub fn pick(zh: String, en: String) -> String {
    match lang() {
        Lang::Zh => zh,
        Lang::En => en,
    }
}

pub fn say(zh: &'static str, en: &'static str) -> &'static str {
    match lang() {
        Lang::Zh => zh,
        Lang::En => en,
    }
}

pub fn address_said(url: &str) -> Said {
    match galeed_chain::rpc::read_address(url) {
        Err(galeed_chain::rpc::NotAnAddress::Port) => Said::EndpointPort,
        Err(galeed_chain::rpc::NotAnAddress::Scheme) | Ok(_) => Said::EndpointScheme,
        Err(_) => Said::EndpointAddress,
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Subject {
    Program,
    Variable(&'static str),
    Flags(Vec<&'static str>),
    Placed { at: usize, bytes: usize },
    Endpoint { at: usize, chain: u64, bytes: usize },
    Unplaced { bytes: usize },
}

impl Subject {
    pub fn flag(name: &'static str) -> Subject {
        Subject::Flags(vec![name])
    }

    pub fn spelled(&self) -> String {
        match self {
            Subject::Program => crate::names::BINARY.to_string(),
            Subject::Variable(name) => (*name).to_string(),
            Subject::Flags(names) => names.iter().map(|n| format!("--{n}")).collect::<Vec<_>>().join(" "),
            Subject::Placed { at, bytes } => format!("#{at} ({bytes} bytes)"),
            Subject::Endpoint { at, chain, bytes } => format!("#{at} ({chain}= + {bytes} bytes)"),
            Subject::Unplaced { bytes } => format!("({bytes} bytes)"),
        }
    }
}

static ARGUMENTS: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

pub fn keep_arguments(args: Vec<String>) {
    *ARGUMENTS.lock().unwrap_or_else(|e| e.into_inner()) = args;
}

pub fn typed(word: &str) -> Subject {
    let kept = ARGUMENTS.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let args = kept.as_slice();
    if let Some(i) = args.iter().position(|a| a == word || a.split('=').any(|piece| piece == word)) {
        return Subject::Placed { at: i + 1, bytes: args[i].len() };
    }
    let sep = |b: u8| b == b'/' || b == b'\\';
    let under = |a: &String| {
        !a.is_empty() && word.len() > a.len() && word.starts_with(a.as_str()) && (a.bytes().last().is_some_and(sep) || sep(word.as_bytes()[a.len()]))
    };
    match args.iter().enumerate().filter(|(_, a)| under(a)).max_by_key(|(_, a)| a.len()) {
        Some((i, a)) => Subject::Placed { at: i + 1, bytes: a.len() },
        None => Subject::Unplaced { bytes: word.len() },
    }
}

pub fn unechoed_endpoint(at: usize, spec: &str) -> Subject {
    use galeed_chain::rpc::{endpoint_spec, NotAnEndpoint};
    let chain = match endpoint_spec(spec) {
        Ok((c, _)) => Some(c),
        Err(NotAnEndpoint::NoAddress) => spec.split_once('=').and_then(|(c, _)| c.trim().parse::<u64>().ok()),
        Err(_) => None,
    };
    match (chain, spec.split_once('=')) {
        (Some(chain), Some((_, address))) => Subject::Endpoint { at, chain, bytes: address.len() },
        _ => Subject::Placed { at, bytes: spec.len() },
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Said {
    Usage,
    NotAVerb,
    NotAFlag,
    NeedsValue,
    NotThisVerbsFlag,
    Repeated,
    Missing,
    OneOf,
    NotInt,
    KeyNotHex,
    KeyOutOfRange,
    Unreadable,
    NotJson,
    NotLawJson,
    NotUtf8,
    EndpointScheme,
    ProxyShape,
    NotHex,
    EndpointPort,
    EndpointAddress,
    PastIntCeiling,
    KeyFileOpen,
    NotWithHome,
    DesktopLocked,
    DoorAlone,
    DesktopClosed,
    DoorPathLong,
    DoorNotYou,
    DoorBroken,
    NoMachine,
    DataNotAbsolute,
    OnDesktop,
    Queued,
    AtMostOne,
    AtLeastOne,
    Together,
    OnlyWith,
    ChainNotListed,
    NotWei,
    NotHex32,
    NotHex20,
    NotKey,
    TooLong,
    KeyFileGone,
    Unwritable,
    NotShape,
    NotDoc,
    NotOnOff,
    NotWord,
    Exists,
    NoHome,
    NotRoot,
    NoParent,
    NotSeat,
    SameEndpoint,
    RecordRealOnly,
    ReplayShape,
    EndpointTable,
    NeedsMoment,
    TargetMismatch,
    CodeMismatch,
    NoLineage,
    Answer,
    Stdout,
    SealedNoKey,
    CredentialExpired,
    CredentialMissing,
    CredentialShape,
    CredentialPassMissing,
    CredentialPassUnknown,
    HomeHeld,
    LedgerHeld,
    HomeOtherMachine,
    Adopted,
    AsWord,
    NotAHome,
    HandedOff,
    HandoffFile,
    HandoffNotBack,
    HandoffAhead,
    HandoffNotOneLine,
    HandoffOtherHome,
    NoHousehold,
    CheckedUnsaved,
    RecordsNotAll,
    NotARecord,
    OnChain,
    ProxyCredentialsMissing,
    ProxyCredentialsRefused,
    PacRemoteHttp,
    PacUnfetched,
    PacFailed,
    AnchorFolderSays,
    HomeSettingsSay,
    SendRefused,
    ReadOnly,
    McpAbsolute,
    McpNotAParameter,
    McpNotText,
    McpNotTexts,
    McpNoProgram,
    McpNotThroughDesktop,
    SubjectNotHeld,
}

impl Said {
    pub const ALL: [Said; 103] = [
        Said::Usage,
        Said::NotAVerb,
        Said::NotAFlag,
        Said::NeedsValue,
        Said::NotThisVerbsFlag,
        Said::Repeated,
        Said::Missing,
        Said::OneOf,
        Said::NotInt,
        Said::KeyNotHex,
        Said::KeyOutOfRange,
        Said::Unreadable,
        Said::NotJson,
        Said::NotLawJson,
        Said::NotUtf8,
        Said::EndpointScheme,
        Said::ProxyShape,
        Said::NotHex,
        Said::EndpointPort,
        Said::EndpointAddress,
        Said::PastIntCeiling,
        Said::KeyFileOpen,
        Said::NotWithHome,
        Said::DesktopLocked,
        Said::DoorAlone,
        Said::DesktopClosed,
        Said::DoorPathLong,
        Said::DoorNotYou,
        Said::DoorBroken,
        Said::NoMachine,
        Said::DataNotAbsolute,
        Said::OnDesktop,
        Said::Queued,
        Said::AtMostOne,
        Said::AtLeastOne,
        Said::Together,
        Said::OnlyWith,
        Said::ChainNotListed,
        Said::NotWei,
        Said::NotHex32,
        Said::NotHex20,
        Said::NotKey,
        Said::TooLong,
        Said::KeyFileGone,
        Said::Unwritable,
        Said::NotShape,
        Said::NotDoc,
        Said::NotOnOff,
        Said::NotWord,
        Said::Exists,
        Said::NoHome,
        Said::NotRoot,
        Said::NoParent,
        Said::NotSeat,
        Said::SameEndpoint,
        Said::RecordRealOnly,
        Said::ReplayShape,
        Said::EndpointTable,
        Said::NeedsMoment,
        Said::TargetMismatch,
        Said::CodeMismatch,
        Said::NoLineage,
        Said::Answer,
        Said::Stdout,
        Said::SealedNoKey,
        Said::CredentialExpired,
        Said::CredentialMissing,
        Said::CredentialShape,
        Said::CredentialPassMissing,
        Said::CredentialPassUnknown,
        Said::HomeHeld,
        Said::LedgerHeld,
        Said::HomeOtherMachine,
        Said::Adopted,
        Said::AsWord,
        Said::NotAHome,
        Said::HandedOff,
        Said::HandoffFile,
        Said::HandoffNotBack,
        Said::HandoffAhead,
        Said::HandoffNotOneLine,
        Said::HandoffOtherHome,
        Said::NoHousehold,
        Said::CheckedUnsaved,
        Said::RecordsNotAll,
        Said::NotARecord,
        Said::OnChain,
        Said::ProxyCredentialsMissing,
        Said::ProxyCredentialsRefused,
        Said::PacRemoteHttp,
        Said::PacUnfetched,
        Said::PacFailed,
        Said::AnchorFolderSays,
        Said::HomeSettingsSay,
        Said::SendRefused,
        Said::ReadOnly,
        Said::McpAbsolute,
        Said::McpNotAParameter,
        Said::McpNotText,
        Said::McpNotTexts,
        Said::McpNoProgram,
        Said::McpNotThroughDesktop,
        Said::SubjectNotHeld,
    ];

    pub fn words(self) -> (&'static str, &'static str) {
        match self {
            Said::Usage => (crate::args::usage(), crate::args::usage()),
            Said::NotAVerb => ("不是这个程序的动词", "not a verb of this program"),
            Said::NotAFlag => ("不是 --名字 的形", "not in the form --name"),
            Said::NeedsValue => ("这一旗要一个值", "this flag needs a value"),
            Said::NotThisVerbsFlag => ("不在这个动词的旗单里", "not among this verb's flags"),
            Said::Repeated => ("给了不止一次", "given more than once"),
            Said::Missing => ("缺这一旗", "this flag is missing"),
            Said::OneOf => ("这几旗之中恰要一面", "exactly one of these flags is wanted"),
            Said::NotInt => ("不是一个整数(十进制、无前导零、不超过 9007199254740991)", "not a whole number (decimal, no leading zeros, at most 9007199254740991)"),
            Said::KeyNotHex => ("不是六十四位十六进制", "not 64 hex digits"),
            Said::KeyOutOfRange => ("不在曲线的范围里", "not within the curve's range"),
            Said::Unreadable => ("读不出", "cannot be read"),
            Said::NotJson => ("不是可读的 JSON", "not readable JSON"),
            Said::NotLawJson => ("不是法 §3.5 收的 JSON", "not JSON the law takes (§3.5)"),
            Said::NotUtf8 => ("不是合法 UTF-8", "not valid UTF-8"),
            Said::EndpointScheme => ("端点只认 http:// 或 https:// 地址", "an endpoint is an http:// or https:// address"),
            Said::ProxyShape => ("--proxy 取 system、none 或代理地址", "--proxy takes system, none or a proxy address"),
            Said::NotHex => ("不是十六进制串", "not a hex string"),
            Said::EndpointPort => ("端点地址的端口要是 0 到 65535 之间的整数", "an endpoint's port must be a whole number from 0 to 65535"),
            Said::EndpointAddress => ("不是一处端点地址", "not an endpoint address"),
            Said::PastIntCeiling => ("过了整数上界 9007199254740991", "past the whole-number ceiling 9007199254740991"),
            Said::KeyFileOpen => ("这份密钥档别的账户也读得到(只许本人可读)", "other accounts can read this file (it must be readable by its owner only)"),
            Said::NotWithHome => ("这一旗不随 --home 用(经桌面做时只收那一行的旗)", "not taken with --home (through the desktop the verb takes its row's flags only)"),
            Said::DesktopLocked => ("桌面锁着或没有打开", "The desktop is locked or not open"),
            Said::DoorAlone => ("纯命令行写入开着,桌面不收 --home;去掉 --home 直写", "Writing alone is on, so the desktop takes no --home; write without --home"),
            Said::DesktopClosed => ("桌面在答之前锁上、关了这处数据或退出了", "The desktop locked, closed this data folder or quit before it answered"),
            Said::DoorPathLong => ("本机数据所在文件夹的路径太长,连不到桌面", "The path of this machine's data folder is too long to reach the desktop"),
            Said::DoorNotYou => ("桌面那一端不是本机这位用户", "The desktop at the other end is another user's"),
            Said::DoorBroken => ("桌面答到一半断了,或答的形这一版读不出", "The desktop broke off, or answered in a form this version cannot read"),
            Said::NoMachine => ("找不到本机数据所在的文件夹", "This machine's data folder cannot be found"),
            Said::DataNotAbsolute => ("这个环境变量要写成完整的文件夹路径,这一次什么也没做", "this environment variable must be a full folder path; nothing was done"),
            Said::OnDesktop => ("此动作须在桌面上做", "This action must be done on the desktop"),
            Said::Queued => ("已在队列,待用户在桌面上发", "Queued; waiting for the user to send it from the desktop"),
            Said::AtMostOne => ("这几旗至多给一面", "at most one of these flags is taken"),
            Said::AtLeastOne => ("这几旗至少要一面", "at least one of these flags is wanted"),
            Said::Together => ("这几旗要么都给,要么都不给", "these flags go together or not at all"),
            Said::OnlyWith => ("这一旗只配另一路用", "this flag goes with the other way only"),
            Said::ChainNotListed => ("本版的链表里没有这条链", "a chain this version's table does not list"),
            Said::NotWei => ("不是一个十进制的 wei 数", "not a decimal number of wei"),
            Said::NotHex32 => ("不是 0x 加 64 位十六进制", "not 0x and 64 hex digits"),
            Said::NotHex20 => ("不是 0x 加 40 位十六进制", "not 0x and 40 hex digits"),
            Said::NotKey => ("不是一把钥(64 位十六进制,标量在曲线的范围里)", "not a key (64 hex digits, a scalar within the curve's range)"),
            Said::TooLong => ("超过上限,不读", "over the cap; not read"),
            Said::KeyFileGone => ("--key 已退役,改用 --key-file <只本人可读的档>", "--key is retired; use --key-file <a file only its owner can read>"),
            Said::Unwritable => ("写不进", "cannot be written"),
            Said::NotShape => ("档的形不对", "the file is not of the shape wanted"),
            Said::NotDoc => ("不是判官文档", "not a judge document"),
            Said::NotOnOff => ("只收 on 或 off", "takes on or off"),
            Said::NotWord => ("不在这一旗收的词里", "not among the words this flag takes"),
            Said::Exists => ("已有同名的档,不覆盖", "a file is already there; it is not written over"),
            Said::NoHome => ("路径以 ~/ 开头,而家目录读不出", "the path starts with ~/ and the home directory cannot be read"),
            Said::NotRoot => ("落不成身份目录(要小写 hex20)", "does not make an identity folder (lowercase hex20 wanted)"),
            Said::NoParent => ("这一处没有上一级目录可落", "this place has no parent folder to land in"),
            Said::NotSeat => ("不在三席闭集里", "not one of the three seats"),
            Said::SameEndpoint => ("同一个端点给了两次", "the same endpoint is given twice"),
            Said::RecordRealOnly => ("录档只录真端点那一趟", "a recording is made over real endpoints only"),
            Said::ReplayShape => ("录放档的形不合", "the recording is not of the recording shape"),
            Said::EndpointTable => ("端点表读不成", "the endpoint table does not read"),
            Said::NeedsMoment => ("缺时刻:时刻只从参数注入", "a moment is missing: moments come only from the arguments"),
            Said::TargetMismatch => ("给的那一支与声明的目标对不上", "the way given does not match the declared target"),
            Said::CodeMismatch => ("与参照合约答的不等", "differs from what the reference contract answers"),
            Said::NoLineage => ("立不起世系(没有创世那一条)", "no lineage stands (no genesis entry)"),
            Said::Answer => ("这一答出不了门(形不成)", "this answer cannot leave (it is not of the answer shape)"),
            Said::Stdout => ("标准输出写不出", "standard output cannot be written"),
            Said::SealedNoKey => ("封存数据不收 --key 或 --key-file", "sealed data does not take --key or --key-file"),
            Said::CredentialExpired => ("命令行凭据已过期;到桌面重新打开纯命令行写入", "The command-line credential has expired; turn writing alone on again on the desktop"),
            Said::CredentialMissing => ("本机没有命令行凭据;到桌面打开纯命令行写入", "This machine has no command-line credential; turn writing alone on in the desktop"),
            Said::CredentialShape => ("命令行凭据无效;到桌面重新打开纯命令行写入并添程序钥", "The command-line credential is not valid; turn writing alone on again on the desktop and add a program key"),
            Said::CredentialPassMissing => ("没有带程序钥:把钥放进 GALEED_DESK_CLI_PASS", "No program key brought: put it in GALEED_DESK_CLI_PASS"),
            Said::CredentialPassUnknown => ("这把程序钥开不了凭据:到桌面添一把新钥", "This program key opens nothing: add a new one on the desktop"),
            Said::HomeHeld => ("桌面正在写入,未写;稍后再试", "The desktop is writing; nothing was written. Try again shortly"),
            Said::LedgerHeld => ("这本账另一条写入还在进行,未写;稍后再试", "Another write of this ledger is still going; nothing was written. Try again shortly"),
            Said::HomeOtherMachine => ("这份数据由另一台机器写入,未写", "Another machine writes this data; nothing was written"),
            Said::Adopted => ("这本账已被 Galeed 采用,原目录不再写", "Galeed has adopted this ledger; its folder is no longer written"),
            Said::AsWord => ("--as 只认 file 或 folder", "--as takes file or folder"),
            Said::NotAHome => ("这不是桌面所管之家的账本,没有底账设置;给 --basis", "this is not the ledger of a home the desktop keeps and has no basis settings; give --basis"),
            Said::HandedOff => ("这本账已交接到另一处;收下交回的交接件之前不在这里写", "This ledger was handed off to another place; it is not written here until its handoff comes back"),
            Said::HandoffFile => ("这份文件读不出交接件,未写", "This file does not read as a handoff; nothing was written"),
            Said::HandoffNotBack => ("这一处已交出这本账,这份交接件不是交回来的那一份,未写", "This place handed the ledger off, and this handoff is not the one coming back; nothing was written"),
            Said::HandoffAhead => ("这一处有交接件里没有的条目,收下会丢掉或分叉它,未写", "This place holds an entry the handoff lacks; taking it would lose or fork that entry; nothing was written"),
            Said::HandoffNotOneLine => ("交接件里的账不是一条线,未写", "The handoff's ledger is not one line; nothing was written"),
            Said::HandoffOtherHome => ("这一处是桌面上另一户的家,交接档不收进去;照答里的命令以 account-take-over 收下", "This place is another account's home on the desktop; the handoff is not taken into it. Take it over with account-take-over, as the answer's command says"),
            Said::CheckedUnsaved => ("本席已核的事实没存成,下一趟照问节点", "the facts this seat checked were not saved; the next reading asks the nodes again"),
            Said::NoHousehold => ("本机没有这一户;前任交来的账本以 account-receive 或 account-take-over 收下", "This machine keeps no household of this account; a ledger handed over is taken in with account-receive or account-take-over"),
            Said::ProxyCredentialsMissing => (
                "代理要用户名与密码:在 --proxy 写成 协议://用户名:密码@主机:端口(其中的 @、: 写成 %40、%3A)",
                "The proxy asks for a user name and password: write them in --proxy as scheme://user:password@host:port (an @ or : in them as %40, %3A)",
            ),
            Said::ProxyCredentialsRefused => (
                "代理不收所给的用户名与密码:请核对 --proxy 里写的(其中的 @、: 写成 %40、%3A)",
                "The proxy refused the user name and password given: check the ones written in --proxy (an @ or : in them as %40, %3A)",
            ),
            Said::PacRemoteHttp => ("代理脚本在远程 http 上,未用:请用 --proxy 指定代理", "Proxy script is on remote http, not used: give a proxy with --proxy"),
            Said::PacUnfetched => ("取不到代理脚本:请开启代理软件,或用 --proxy 指定代理", "Can't fetch the proxy script: start your proxy app, or give a proxy with --proxy"),
            Said::PacFailed => ("代理脚本出错({0}):请用 --proxy 指定代理", "Proxy script failed ({0}): give a proxy with --proxy"),
            Said::OnChain => ("链上已有这一条(别处已上链),没有再发", "The chain already holds this anchor (put on chain elsewhere); nothing was sent"),
            Said::RecordsNotAll => ("不是每一条记录都成立:看各条的 original 与 anchored", "Not every record holds: see each one's original and anchored"),
            Said::NotARecord => ("这不是记录包或记录文件", "This is not a record kit or a record file"),
            Said::AnchorFolderSays => ("明文账本文件夹发什么、经哪本合约,由它的条目与已知部署表定,不收这一旗", "a plain ledger folder's entries and the known deployments table say what it sends and through which contract; this flag is not taken"),
            Said::HomeSettingsSay => ("这处数据的链、合约、节点与代理由设置给,不收这一旗", "this home's chain, registry, nodes and proxy come from its settings; this flag is not taken"),
            Said::SendRefused => ("什么也没发出:看 token 与 detail", "Nothing was sent: see token and detail"),
            Said::ReadOnly => ("这一处数据只读,未写:看 token 与 detail", "This home is read-only; nothing was written: see token and detail"),
            Said::McpAbsolute => ("要一条完整路径(从根起)", "a full path is needed (from the root)"),
            Said::McpNotAParameter => ("不是这个工具的参数", "not a parameter of this tool"),
            Said::McpNotText => ("要一段文字", "text is needed"),
            Said::McpNotTexts => ("要一列文字", "a list of texts is needed"),
            Said::McpNoProgram => ("起不了命令行程序", "the command line program could not be started"),
            Said::McpNotThroughDesktop => ("经桌面这一路不收这一参", "the way through the desktop does not take this parameter"),
            Said::SubjectNotHeld => ("--subject 给的不是这本账里的条目:看 detail", "--subject names no entry of this ledger: see detail"),
        }
    }

    pub fn text(self) -> &'static str {
        let (zh, en) = self.words();
        match lang() {
            Lang::Zh => zh,
            Lang::En => en,
        }
    }
}

pub fn body_line(member: &str, (zh, en): (&str, &str)) -> String {
    match lang() {
        Lang::Zh => format!("{member}: 缺或不成形,由 {zh} 给"),
        Lang::En => format!("{member}: missing or malformed; given by {en}"),
    }
}

pub fn tell(line: &str) {
    eprintln!("{line}");
}

pub fn misuse(reason: Reason, subject: Subject, said: Said) -> ! {
    eprintln!("{} {}", reason.as_str(), subject.spelled());
    eprintln!("{}", said.text());
    std::process::exit(Exit::Misuse.code() as i32)
}
