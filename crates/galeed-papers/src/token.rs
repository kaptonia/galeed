use galeed::token::Token as Core;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Token {
    Core(Core),
    Doc,
    DocMissing,
    DocClosed,
    Kind,
    NoteJudge,
    NoteCase,
    NoteVerifier,
    NoteProtocol,
    NoteScope,
    NoteIssued,
    NoteDeadline,
    NoteWindow,
    PassVerifier,
    PassNote,
    PassWindow,
    PassWindowOrder,
    PassOrder,
    ReportVerifier,
    ReportNote,
    ReportProtocol,
    ReportManifest,
    ReportAt,
    ReportText,
    RefusalVerifier,
    RefusalNote,
    RefusalPass,
    RefusalAt,
    RefusalPlace,
    RefusalOrder,
    RefusalPhotos,
    RefusalPhoto,
    RefusalDupPhoto,
    RefusalPhotoOrder,
    ServiceVerifier,
    ServiceServes,
    ServiceAddress,
    ServiceDup,
    ServiceOrder,
    ServiceAt,
    Hash,
    PayloadPrefix,
    PayloadCap,
    PayloadSegments,
    PayloadB64,
    PayloadPass,
    PayloadNote,
}

impl Token {
    pub const fn name(self) -> &'static str {
        match self {
            Token::Core(c) => c.name(),
            Token::Doc => "E_DOC",
            Token::DocMissing => "E_DOC_MISSING",
            Token::DocClosed => "E_DOC_CLOSED",
            Token::Kind => "E_KIND",
            Token::NoteJudge => "E_NOTE_JUDGE",
            Token::NoteCase => "E_NOTE_CASE",
            Token::NoteVerifier => "E_NOTE_VERIFIER",
            Token::NoteProtocol => "E_NOTE_PROTOCOL",
            Token::NoteScope => "E_NOTE_SCOPE",
            Token::NoteIssued => "E_NOTE_ISSUED",
            Token::NoteDeadline => "E_NOTE_DEADLINE",
            Token::NoteWindow => "E_NOTE_WINDOW",
            Token::PassVerifier => "E_PASS_VERIFIER",
            Token::PassNote => "E_PASS_NOTE",
            Token::PassWindow => "E_PASS_WINDOW",
            Token::PassWindowOrder => "E_PASS_WINDOW_ORDER",
            Token::PassOrder => "E_PASS_ORDER",
            Token::ReportVerifier => "E_REPORT_VERIFIER",
            Token::ReportNote => "E_REPORT_NOTE",
            Token::ReportProtocol => "E_REPORT_PROTOCOL",
            Token::ReportManifest => "E_REPORT_MANIFEST",
            Token::ReportAt => "E_REPORT_AT",
            Token::ReportText => "E_REPORT_TEXT",
            Token::RefusalVerifier => "E_REFUSAL_VERIFIER",
            Token::RefusalNote => "E_REFUSAL_NOTE",
            Token::RefusalPass => "E_REFUSAL_PASS",
            Token::RefusalAt => "E_REFUSAL_AT",
            Token::RefusalPlace => "E_REFUSAL_PLACE",
            Token::RefusalOrder => "E_REFUSAL_ORDER",
            Token::RefusalPhotos => "E_REFUSAL_PHOTOS",
            Token::RefusalPhoto => "E_REFUSAL_PHOTO",
            Token::RefusalDupPhoto => "E_REFUSAL_DUP_PHOTO",
            Token::RefusalPhotoOrder => "E_REFUSAL_PHOTO_ORDER",
            Token::ServiceVerifier => "E_SERVICE_VERIFIER",
            Token::ServiceServes => "E_SERVICE_SERVES",
            Token::ServiceAddress => "E_SERVICE_ADDRESS",
            Token::ServiceDup => "E_SERVICE_DUP",
            Token::ServiceOrder => "E_SERVICE_ORDER",
            Token::ServiceAt => "E_SERVICE_AT",
            Token::Hash => "E_HASH",
            Token::PayloadPrefix => "E_PAYLOAD_PREFIX",
            Token::PayloadCap => "E_PAYLOAD_CAP",
            Token::PayloadSegments => "E_PAYLOAD_SEGMENTS",
            Token::PayloadB64 => "E_PAYLOAD_B64",
            Token::PayloadPass => "E_PAYLOAD_PASS",
            Token::PayloadNote => "E_PAYLOAD_NOTE",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reject {
    pub token: Token,
    pub index: Option<u64>,
}

impl Reject {
    pub const fn of(token: Token) -> Reject {
        Reject { token, index: None }
    }
    pub const fn at(token: Token, index: u64) -> Reject {
        Reject { token, index: Some(index) }
    }
}

impl From<Core> for Reject {
    fn from(c: Core) -> Reject {
        Reject::of(Token::Core(c))
    }
}
