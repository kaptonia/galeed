use crate::state::Shell;

pub fn mine(s: &Shell) -> Vec<String> {
    let mut out: Vec<String> = [s.account(), s.key().map(str::to_string), s.company_mode().map(|m| m.company)].into_iter().flatten().map(|a| a.to_ascii_lowercase()).collect();
    out.dedup();
    out
}
