//! Every kit widget on one page, with an Appearance sheet that switches theme, OS style, text size and motion live.
//!
//! `cargo run -p bevy-ui-app --example gallery`
//!
//! Put a theme file in the folder the header names and pick it in Appearance; edit the file and the page follows within a second.

use bevy::prelude::*;
use bevy_ui_app::kit::button::{Button, Kind};
use bevy_ui_app::kit::pane::rgb;
use bevy_ui_app::kit::sheet::{Outcome as SheetOutcome, Sheet};
use bevy_ui_app::{
    BevyUiPlugin, BevyUiSet, UiContext, UiPass, UiSettings, UserThemes, appearance, egui,
};

#[derive(Resource, Default)]
struct Page {
    appearance_open: bool,
}

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(bevy_ui_app::window_plugin("Gallery")))
        .add_plugins(BevyUiPlugin::new("bevy-ui-gallery").persist(true))
        .init_resource::<Page>()
        .add_systems(UiPass, ui.after(BevyUiSet))
        .run();
}

fn ui(
    mut ui: UiContext,
    mut page: ResMut<Page>,
    mut settings: ResMut<UiSettings>,
    themes: Res<UserThemes>,
) {
    let Some(cx) = ui.get() else { return };
    let (t, m, look) = (cx.tokens, cx.motion, cx.look);

    egui::TopBottomPanel::top("gallery-toolbar")
        .frame(
            egui::Frame::NONE
                .fill(rgb(t.panel_top))
                .inner_margin(egui::Margin::symmetric(12, 8)),
        )
        .show(cx.ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(format!(
                        "{} skin, {} theme{}",
                        look.skin.label(),
                        look.theme.label(),
                        if look.reduced_motion {
                            ", reduced motion"
                        } else {
                            ""
                        }
                    ))
                    .color(rgb(t.text_dim)),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if Button::new(Kind::Secondary, "Appearance")
                        .show(ui, t, m)
                        .clicked()
                    {
                        page.appearance_open = true;
                    }
                    if let Some(dir) = &themes.dir {
                        ui.label(
                            egui::RichText::new(format!("Themes: {}", dir.display()))
                                .color(rgb(t.text_dim))
                                .size(bevy_ui_app::kit::theme::sizes(ui.ctx()).caption),
                        );
                    }
                });
            });
        });

    egui::CentralPanel::default()
        .frame(egui::Frame::NONE.fill(rgb(t.app_bg)))
        .show(cx.ctx, |ui| {
            egui::ScrollArea::both()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.add_space(12.0);
                        ui.vertical(|ui| bevy_ui_app::kit::board::board(ui, t, m));
                    });
                });
        });

    if page.appearance_open {
        let mut s = settings.0.clone();
        let out = Sheet::new("gallery-appearance", "Appearance").show(cx.ctx, t, |ui, _ring| {
            if appearance::panel(ui, t, m, &mut s, &themes.set) {
                settings.0 = s.clone();
            }
            if let Some(why) = &look.fallback_reason {
                ui.add_space(8.0);
                ui.label(egui::RichText::new(why).color(rgb(t.blocked)));
            }
            for (file, warning) in &themes.warnings {
                ui.label(egui::RichText::new(format!("{file}: {warning}")).color(rgb(t.working)));
            }
        });
        if out == SheetOutcome::Closed {
            page.appearance_open = false;
        }
    }
}
