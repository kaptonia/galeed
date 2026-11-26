use crate::fonts::Role;


pub fn unbound(ctx: &egui::Context, missing: &[Role]) -> Option<Role> {
    let held: Vec<String> = ctx.fonts(|f| f.definitions().font_data.keys().cloned().collect());
    Role::ALL.into_iter().find(|r| !missing.contains(r) && !held.iter().any(|h| h == r.as_str()))
}
