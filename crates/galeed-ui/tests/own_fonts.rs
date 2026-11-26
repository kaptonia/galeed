use galeed_ui::egui;

#[test]
fn every_role_is_installed_or_said() {
    let ctx = egui::Context::default();
    let dressed = galeed_ui::skin::dress(&ctx);
    let _ = ctx.run_ui(egui::RawInput::default(), |_| {});
    assert_eq!(galeed_ui::fonts_own::unbound(&ctx, &dressed.missing), None);
    for r in galeed_ui::fonts::Role::ALL {
        assert!(dressed.found.face(r).is_some() || dressed.missing.contains(&r), "{r:?}");
    }
}

#[test]
fn a_bare_context_has_every_role_unbound() {
    let ctx = egui::Context::default();
    let _ = ctx.run_ui(egui::RawInput::default(), |_| {});
    assert_eq!(galeed_ui::fonts_own::unbound(&ctx, &[]), Some(galeed_ui::fonts::Role::Latin));
    assert_eq!(galeed_ui::fonts_own::unbound(&ctx, &galeed_ui::fonts::Role::ALL), None, "缺的全报了即不算无声");
}
