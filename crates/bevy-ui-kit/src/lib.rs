//! Native Bevy 0.18 ECS UI component kit driven by `bevy-ui-core` design tokens.
//!
//! Every widget reads [`theme::UiTheme`] reactively, covers default/hover/focus-visible/pressed/disabled/busy/empty/error
//! states, meets WCAG contrast and 24 px hit-target rules, and bridges AccessKit `ActionRequest`s to native ECS events.

use bevy::prelude::*;

pub mod a11y;
pub mod button;
pub mod card;
pub mod chip;
pub mod controls;
pub mod data_view;
pub mod dialog;
pub mod diff;
pub mod disclosure;
pub mod divider;
pub mod empty;
pub mod field;
pub mod focus;
pub mod highlight;
pub mod icons;
pub mod keysheet;
pub mod list;
pub mod markdown;
pub mod menu;
pub mod meter;
pub mod motion;
pub mod palette;
pub mod popover;
pub mod scroll;
pub mod select;
pub mod settings;
pub mod sheet;
pub mod sidebar;
pub mod slider;
pub mod split;
pub mod stat;
pub mod status_strip;
pub mod tabs;
pub mod testing;
pub mod theme;
pub mod toast;
pub mod toggle;
pub mod toolbar;
pub mod virtual_list;

pub mod sysfonts;

/// System set in [`PostUpdate`] containing all widget visual synchronization systems.
/// [`focus::FocusPlugin`] runs its two-tone focus ring pass `.after(UiStyleSet)` so widget
/// shadow updates never overwrite accessible focus halos.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct UiStyleSet;

/// Registers all native `bevy-ui-kit` styling, interaction, focus, accessibility, and overlay systems.
pub struct BevyUiKitPlugin;

impl Plugin for BevyUiKitPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            theme::ThemePlugin,
            motion::MotionPlugin,
            a11y::A11yBridgePlugin,
            focus::FocusPlugin,
            button::ButtonStylePlugin,
            toggle::TogglePlugin,
            slider::SliderStylePlugin,
            field::TextFieldPlugin,
            select::SelectPlugin,
            chip::ChipPlugin,
            meter::MeterPlugin,
            disclosure::DisclosurePlugin,
        ))
        .add_plugins((
            card::CardPlugin,
            scroll::ScrollPlugin,
            toolbar::ToolbarPlugin,
            sidebar::SidebarPlugin,
            tabs::TabsPlugin,
            split::SplitPlugin,
            dialog::DialogPlugin,
            sheet::SheetPlugin,
            toast::ToastPlugin,
            palette::PalettePlugin,
            menu::MenuPlugin,
            list::ListPlugin,
        ))
        .add_plugins((
            controls::ControlsPlugin,
            popover::PopoverPlugin,
            status_strip::StatusStripPlugin,
            settings::SettingsPlugin,
            keysheet::KeySheetPlugin,
            data_view::DataViewPlugin,
        ));
    }
}
