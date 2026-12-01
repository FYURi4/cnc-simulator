pub(super) fn apply(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.override_text_color = Some(egui::Color32::from_rgb(225, 233, 241));
    visuals.panel_fill = egui::Color32::from_rgb(23, 30, 39);
    visuals.window_fill = egui::Color32::from_rgb(27, 35, 46);
    visuals.faint_bg_color = egui::Color32::from_rgb(37, 47, 60);
    visuals.extreme_bg_color = egui::Color32::from_rgb(14, 19, 26);
    visuals.code_bg_color = egui::Color32::from_rgb(18, 25, 33);
    visuals.hyperlink_color = egui::Color32::from_rgb(111, 190, 235);
    visuals.selection.bg_fill = egui::Color32::from_rgb(38, 101, 143);
    visuals.selection.stroke = egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(110, 190, 235));

    visuals.widgets.noninteractive.bg_fill = egui::Color32::from_rgb(28, 36, 47);
    visuals.widgets.noninteractive.fg_stroke.color = egui::Color32::from_rgb(215, 225, 235);
    visuals.widgets.inactive.bg_fill = egui::Color32::from_rgb(38, 49, 63);
    visuals.widgets.inactive.fg_stroke.color = egui::Color32::from_rgb(220, 230, 239);
    visuals.widgets.hovered.bg_fill = egui::Color32::from_rgb(48, 79, 103);
    visuals.widgets.hovered.fg_stroke.color = egui::Color32::WHITE;
    visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(91, 157, 198));
    visuals.widgets.active.bg_fill = egui::Color32::from_rgb(35, 103, 151);
    visuals.widgets.active.fg_stroke.color = egui::Color32::WHITE;
    visuals.widgets.open.bg_fill = egui::Color32::from_rgb(42, 68, 89);
    visuals.widgets.open.fg_stroke.color = egui::Color32::WHITE;

    ctx.set_visuals(visuals);
}
