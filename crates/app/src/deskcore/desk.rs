use crate::state::Shell;
use crate::work::DeskDone;

pub fn leave_failed_scans(s: &mut Shell, on: Option<&str>) {
    let gone: Vec<String> = s.desk.scan_failed.iter().filter(|h| on != Some(h.as_str())).cloned().collect();
    for h in gone {
        s.desk.scan_failed.remove(&h);
        s.desk.scanned.remove(&h);
    }
}

pub const KIT_GONE: &str = "report.kit-gone";

#[derive(Clone, Debug, Default)]
pub struct Desk {
    pub tasks_tab: usize,
    pub report_tab: usize,
    pub import_note: String,
    pub import_audit: String,
    pub refusal_doc: crate::deskcore::picked::Picked<crate::dispatching::PaperCheck>,
    pub report_doc: crate::deskcore::picked::Picked<crate::dispatching::PaperCheck>,
    pub referral: crate::deskcore::referral::Page,
    pub reason: String,
    pub abandon_open: bool,
    pub refusal_pass: String,
    pub refusal_photos: String,
    pub refusal_place: String,
    pub refusal_order: String,
    pub refusal_at: String,
    pub pass_note: Option<String>,
    pub pass_until: String,
    pub pass_order: String,
    pub pass_two: bool,
    pub pass_order2: String,
    pub pass_dir: String,
    pub report_note: Option<String>,
    pub body: String,
    pub note_md: String,
    pub kit_pick: KitPick,
    pub kit_dir: String,
    pub kits_shown: Option<crate::zikaron::Shown>,
    pub items: Vec<(String, String)>,
    pub recipient: String,
    pub report_dir: String,
    pub editing: Option<String>,
    pub proto_name: String,
    pub proto_scene: String,
    pub proto_text: String,
    pub proto_items: String,
    pub request_file: String,
    pub request_to: String,
    pub last: Option<DeskDone>,
    pub task_q: String,
    pub blocked_note: Option<String>,
    pub blocked_confirm: bool,
    pub pass_q: String,
    pub mirror_q: String,
    pub pass_confirm: bool,
    pub pass_done: bool,
    pub sign_confirm: bool,
    pub flow_q: String,
    pub subs_remove: Option<String>,
    pub scanned: std::collections::BTreeSet<String>,
    pub scan_failed: std::collections::BTreeSet<String>,
    pub reading_only: bool,
}

pub const DISPATCH_UNPICKED: &str = "dispatch-unpicked";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum KitPick {
    #[default]
    None,
    Listed(String),
    Dir,
}

impl Desk {
    pub fn took(&mut self, d: &DeskDone) {
        if d.what == crate::work::DeskWhat::Abandon && d.ok {
            self.abandon_open = false;
            self.reason.clear();
        }
        if d.what == crate::work::DeskWhat::Pass && d.ok {
            self.pass_confirm = false;
            self.pass_done = true;
        }
        if d.what == crate::work::DeskWhat::Refusal && d.ok {
            self.blocked_confirm = false;
            self.refusal_place.clear();
            self.refusal_order.clear();
            self.refusal_photos.clear();
            self.refusal_at.clear();
        }
        self.last = Some(d.clone());
    }
}
