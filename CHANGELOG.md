# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added
- **Cross-OS portable AppKit-grade macOS & multi-OS desktop parity** (100% pure Bevy 0.18 ECS with zero platform-native FFI — macOS, GNOME 48, Windows 11, and KDE Plasma 6 skins render with identical fidelity on Linux, Windows, and macOS):
  - **Portable window chrome & live skin swapping**: `ChromeMode::Auto` (`Custom`) and `ChromeMode::Unified` draw skin-driven ECS window controls on every OS — including macOS traffic lights with simultaneous `×`/`−`/`+` group-hover glyphs, Windows 11 caption buttons, GNOME round discs, and KDE Breeze slots — live-swapping whenever the active skin changes at runtime.
  - **AppKit interaction feel**: `UiWindowActive` key/inactive window dimming (primary buttons, traffic lights, checkboxes, select badges, sidebar rows, and cards dim authentically on focus loss), `CursorIcon` switching (`Text` over inputs, `ColResize` over sashes, `Default` arrow elsewhere), rich `UiTextField` editing (`selection_anchor`, `Shift+Arrow`, word jump, line jump, select-all replace, kill-to-end, 530 ms blinking caret respecting `reduced_motion`), and floating macOS overlay scrollbars that fade in only during scrolling.
  - **AppKit visual fidelity**: raised white Light / elevated graphite Dark `NSButton` bevels (`26 px` height, `6 px` corners solid / capsule Liquid Glass), `NSPopUpButton` with iconic accent trailing chevron badge, `NSMenu` / `SelectPopup` left checkmark column with full-bleed accent hover pill & white ink, `NSSwitch` press-elongation, `16 px` checkboxes/radios, `4 px` slider track, `NSTableView` alternating row tint without horizontal gridlines, solid-accent active sidebar selections with white title + high-contrast subtitle, and colorful `22×22` System Settings icon badges (`UiNavRow::icon_badge`).
  - Unified control metrics table (`controls::control_metrics`), spring-animated switches (`UiTransition` + `MotionTickSet`), and grouped `UiClusterBar`.
  - Floating `UiPopover` overlay with click-outside backdrop, `UiScale`-aware viewport clamping, and topmost-z `FocusTrap` Escape routing.
  - `UiStatusStrip` 5-cell interactive fleet status bar with collapsible summary mode and Windows 11 accent pill indicator.
  - `UiSettingsGroup`, `UiSettingsRow`, and live OS `spawn_skin_swatch` miniatures for native Preferences surfaces.
  - Searchable `UiKeySheet` keyboard shortcuts overlay with styled `Kbd` keycap badges and two-stage Escape (clear query first, then dismiss and restore focus).
  - Flagship `UiDataView` widget backed by `bevy_ui_core::datalist` (search syntax, facet pills, sortable columns, page-scoped bulk selection, pagination, density tiers, `Ready`/`Loading`/`Empty`/`Error` states, and keyboard focus preservation across rebuilds).
  - `PreviewState` support on `UiButton` for visual state-board inspection.
- **New & upgraded showcase examples**: `settings` (unified System Settings layout with colorful icon badges, sidebar search, and live skin swatches), `dataview` (unified toolbar + 1,000-row table), `changes` (unified toolbar + syntax-highlighted diffs), plus overhauled `gallery` and `shell`.
- **Deterministic ECS scheduling & accessibility**:
  - `UiStyleSet` (`PostUpdate`) with `ThemeSyncSet` ordering on `menu`, `select`, `sidebar`, `tabs`, and `segmented`, plus `sync_focus_rings.after(UiStyleSet)` preserving two-tone WCAG 1.4.11 focus halos alongside widget elevation shadows.
  - Root-level portal `UiSelect` popups escaping ancestor `Overflow::clip()` containers with `UiScale`-aware viewport clamping and flip-up positioning.
  - `DiffOptions::wrap` line-break and horizontal scroll support (`Overflow { x: Scroll, y: Clip }`) in `diff::spawn_diff`.
  - Live AccessKit state syncing (`Toggled`, `Selected`, `Expanded`, `NumericValue`), stepper `Increment`/`Decrement`/`SetValue` bridging, 24 px WCAG 2.5.8 hit targets on clear/close buttons, and WCAG AA >= 4.5:1 verified Primary & Destructive buttons across all 4 skins × Dark/Light.
  - Change-detection guards across `PostUpdate` widget sync systems and `CaretBlink` to eliminate idle per-frame layout/allocation churn.

## [0.2.0] - 2026-12-16

### Changed
- **Breaking**: Replaced `bevy_egui` with a pure native Bevy 0.18 ECS UI kit (`bevy_ui`, `bevy_ui_widgets`, `bevy_picking`, `bevy_input_focus`, `bevy_a11y`).
