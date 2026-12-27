use crate::state::Page;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Frame {
    LedgerRow(String),
    Guild(String),
    Member(String),
    Submission(String),
    Verdict(String),
    Task(String),
    PassNew(String),
    Blocked(String),
    Procedure(String),
    Key(String),
    Case(String),
    DispatchDraft(String),
    Venue(String),
    Deployment(String),
    RosterMember(String),
    Covenant(String),
    CaseLocked(String),
    QuoteOf(String),
    Figures(String),
    GuildCase(String),
    Report,
    Judgment(String),
    GuildCovenant(String),
    MemberCovenant(String),
    CardEdit,
    Referral(String),
    ReferralClient(String),
    RosterVersion(String),
    Engaged(String),
    CaseReader(String),
}

impl Frame {
    pub fn parse(name: &str) -> Option<Frame> {
        let (kind, rest) = name.split_once(':').map_or((name, ""), |(k, r)| (k, r));
        let s = rest.to_string();
        Some(match kind {
            "ledger-row" => Frame::LedgerRow(s),
            "guild" => Frame::Guild(s),
            "member" => Frame::Member(s),
            "submission" => Frame::Submission(s),
            "verdict" => Frame::Verdict(s),
            "task" => Frame::Task(s),
            "pass-new" => Frame::PassNew(s),
            "blocked" => Frame::Blocked(s),
            "procedure" => Frame::Procedure(s),
            "key" => Frame::Key(s),
            "case" => Frame::Case(s),
            "dispatch-draft" => Frame::DispatchDraft(s),
            "venue" => Frame::Venue(s),
            "deployment" => Frame::Deployment(s),
            "roster-member" => Frame::RosterMember(s),
            "covenant" => Frame::Covenant(s),
            "case-locked" => Frame::CaseLocked(s),
            "quote" => Frame::QuoteOf(s),
            "figures" => Frame::Figures(s),
            "guild-case" => Frame::GuildCase(s),
            "report" => Frame::Report,
            "judgment" => Frame::Judgment(s),
            "guild-covenant" => Frame::GuildCovenant(s),
            "member-covenant" => Frame::MemberCovenant(s),
            "card-edit" => Frame::CardEdit,
            "referral" => Frame::Referral(s),
            "referral-client" => Frame::ReferralClient(s),
            "roster-version" => Frame::RosterVersion(s),
            "engaged" => Frame::Engaged(s),
            "case-reader" => Frame::CaseReader(s),
            _ => return None,
        })
    }

    pub fn name(&self) -> String {
        match self {
            Frame::LedgerRow(id) => format!("ledger-row:{id}"),
            Frame::Guild(p) => format!("guild:{p}"),
            Frame::Member(i) => format!("member:{i}"),
            Frame::Submission(i) => format!("submission:{i}"),
            Frame::Verdict(k) => format!("verdict:{k}"),
            Frame::Task(h) => format!("task:{h}"),
            Frame::PassNew(h) => format!("pass-new:{h}"),
            Frame::Blocked(i) => format!("blocked:{i}"),
            Frame::Procedure(h) => format!("procedure:{h}"),
            Frame::Key(a) => format!("key:{a}"),
            Frame::Case(k) => format!("case:{k}"),
            Frame::DispatchDraft(k) => format!("dispatch-draft:{k}"),
            Frame::Venue(i) => format!("venue:{i}"),
            Frame::Deployment(i) => format!("deployment:{i}"),
            Frame::RosterMember(i) => format!("roster-member:{i}"),
            Frame::Covenant(i) => format!("covenant:{i}"),
            Frame::CaseLocked(k) => format!("case-locked:{k}"),
            Frame::QuoteOf(q) => format!("quote:{q}"),
            Frame::Figures(a) => format!("figures:{a}"),
            Frame::GuildCase(k) => format!("guild-case:{k}"),
            Frame::Report => "report".to_string(),
            Frame::Judgment(e) => format!("judgment:{e}"),
            Frame::GuildCovenant(k) => format!("guild-covenant:{k}"),
            Frame::MemberCovenant(k) => format!("member-covenant:{k}"),
            Frame::CardEdit => "card-edit".to_string(),
            Frame::Referral(i) => format!("referral:{i}"),
            Frame::ReferralClient(i) => format!("referral-client:{i}"),
            Frame::RosterVersion(i) => format!("roster-version:{i}"),
            Frame::Engaged(k) => format!("engaged:{k}"),
            Frame::CaseReader(k) => format!("case-reader:{k}"),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Move {
    #[default]
    Root,
    Push,
    Pop,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Line {
    pub stack: Vec<Frame>,
    pub ahead: Vec<Frame>,
}

#[derive(Clone, Debug, Default)]
pub struct Nav {
    pub lines: Vec<(Page, Line)>,
    pub last: Move,
    pub serial: u64,
    pub synced: Option<(u64, Line)>,
}

impl Nav {
    pub fn line(&self, page: Page) -> Option<&Line> {
        self.lines.iter().find(|(p, _)| *p == page).map(|(_, l)| l)
    }
    fn line_mut(&mut self, page: Page) -> &mut Line {
        if let Some(i) = self.lines.iter().position(|(p, _)| *p == page) {
            return &mut self.lines[i].1;
        }
        self.lines.push((page, Line::default()));
        &mut self.lines.last_mut().expect("刚压进去的那一条").1
    }
    pub fn top(&self, page: Page) -> Option<&Frame> {
        self.line(page).and_then(|l| l.stack.last())
    }
    pub fn retop(&mut self, page: Page, f: Frame) {
        let l = self.line_mut(page);
        if let Some(top) = l.stack.last_mut() {
            if *top != f {
                *top = f;
                self.serial += 1;
            }
        }
    }
    pub fn can_back(&self, page: Page) -> bool {
        self.line(page).is_some_and(|l| !l.stack.is_empty())
    }
    pub fn can_forward(&self, page: Page) -> bool {
        self.line(page).is_some_and(|l| !l.ahead.is_empty())
    }
    fn moved(&mut self, m: Move) {
        self.last = m;
        self.serial += 1;
    }
    pub fn push(&mut self, page: Page, f: Frame) {
        let l = self.line_mut(page);
        if l.stack.last() == Some(&f) {
            return;
        }
        l.stack.push(f);
        l.ahead.clear();
        self.moved(Move::Push);
    }

    pub fn back(&mut self, page: Page) -> bool {
        let l = self.line_mut(page);
        let Some(f) = l.stack.pop() else { return false };
        l.ahead.push(f);
        self.moved(Move::Pop);
        true
    }
    pub fn forward(&mut self, page: Page) -> bool {
        let l = self.line_mut(page);
        let Some(f) = l.ahead.pop() else { return false };
        l.stack.push(f);
        self.moved(Move::Push);
        true
    }
    pub fn root(&mut self, page: Page) {
        let l = self.line_mut(page);
        l.stack.clear();
        l.ahead.clear();
        self.moved(Move::Root);
    }
    pub fn entered(&mut self) {
        self.moved(Move::Root);
    }

    pub fn set_line(&mut self, page: Page, line: Line) {
        *self.line_mut(page) = line;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_view_keeps_its_own_history() {
        let mut n = Nav::default();
        n.push(Page::Ledger, Frame::LedgerRow("a".into()));
        n.push(Page::Ledger, Frame::LedgerRow("b".into()));
        n.push(Page::Verdicts, Frame::Verdict(String::new()));
        assert_eq!(n.top(Page::Ledger), Some(&Frame::LedgerRow("b".into())));
        assert!(n.back(Page::Ledger));
        assert_eq!(n.top(Page::Ledger), Some(&Frame::LedgerRow("a".into())));
        assert!(n.can_forward(Page::Ledger));
        assert!(n.forward(Page::Ledger));
        assert_eq!(n.top(Page::Ledger), Some(&Frame::LedgerRow("b".into())));
        n.back(Page::Ledger);
        n.push(Page::Ledger, Frame::LedgerRow("c".into()));
        assert!(!n.can_forward(Page::Ledger));
        assert_eq!(n.top(Page::Verdicts), Some(&Frame::Verdict(String::new())));
        n.root(Page::Ledger);
        assert_eq!(n.top(Page::Ledger), None);
        assert!(!n.back(Page::Ledger), "根页没有可退的");
        assert_eq!(n.last, Move::Root);
    }
}
