//! Themes for egui (task K6): `apply` turns one `Tokens` (any of the five themes) into egui `Visuals`, spacing, the type scale,
//! selection colours and the widget states, and registers the semantic colours; `install_fonts` registers the bundled Lato
//! Semibold face as the family `semibold`; `Motion::from_env` reads `BEVY_UI_REDUCED_MOTION`.
//!
//! Surfaces are flat and solid: no shadows, no gradients, no default transparency. Every colour comes from the tokens, so the
//! contrast the scene crate asserts on the tokens holds for what egui draws by default too (tests below read the result back).

use std::path::PathBuf;
use std::sync::Arc;

use crate::button::{MIN_TARGET, Motion, lerp, rgb};
use crate::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin, Shadow,
    Stroke, TextStyle, Vec2,
    epaint::AlphaFromCoverage,
    style::{Selection, WidgetVisuals},
};
use bevy_ui_core::skin::{SelectionStyle, Skin, SkinMetrics};
use bevy_ui_core::tokens::{ABS_MAX_UI_TEXT_SCALE, ABS_MIN_UI_TEXT_SCALE};
use bevy_ui_core::tokens::{Rgb, Scheme, Tokens, type_scale};

/// The font family name of the semi-bold face: a real weight, not a doubled pass of the regular one.
pub const SEMIBOLD: &str = "semibold";

/// Lato Semibold (SIL OFL 1.1; the licence is beside the file in `assets/`). It is the semibold face of the macOS and GNOME
/// skins; the Windows skin uses Selawik Semibold.
const SEMIBOLD_FONT: &[u8] = include_bytes!("../assets/Lato-Semibold.ttf");

// The bundled faces (all SIL OFL 1.1; each licence sits beside its file and `docs/design/bevy/fonts.md` records the source).
const INTER_FONT: &[u8] = include_bytes!("../assets/fonts/Inter-Variable.ttf");
/// Inter SemiBold, the static face of the macOS skin in a Liquid Glass theme (`install_look_fonts`): egui draws only the default
/// instance of the variable Inter, so its semibold is this file. SIL OFL 1.1 (`LICENSE-Inter.txt`, source in `docs/design/bevy/fonts.md`).
const INTER_SEMIBOLD_FONT: &[u8] = include_bytes!("../assets/fonts/Inter-SemiBold.ttf");
const SELAWIK_FONT: &[u8] = include_bytes!("../assets/fonts/Selawik-Regular.ttf");
const SELAWIK_SEMIBOLD_FONT: &[u8] = include_bytes!("../assets/fonts/Selawik-Semibold.ttf");
const ADWAITA_FONT: &[u8] = include_bytes!("../assets/fonts/AdwaitaSans-Regular.ttf");
/// Noto Sans Regular and Bold, the static faces of the KDE skin (SIL OFL 1.1, `LICENSE-NotoSans.txt`; source and hashes in
/// `docs/design/bevy/fonts.md`). Static files, because egui cannot pick the axes of a variable font.
const NOTO_FONT: &[u8] = include_bytes!("../assets/fonts/NotoSans-Regular.ttf");
const NOTO_BOLD_FONT: &[u8] = include_bytes!("../assets/fonts/NotoSans-Bold.ttf");
const JETBRAINS_MONO_FONT: &[u8] = include_bytes!("../assets/fonts/JetBrainsMono-Regular.ttf");
const CASCADIA_CODE_FONT: &[u8] = include_bytes!("../assets/fonts/CascadiaCode-Regular.ttf");

/// The key of the skin's own regular face in `FontDefinitions`.
const SKIN_FACE: &str = "skin-face";
/// The key of Inter SemiBold in `FontDefinitions`: the semibold family of the macOS glass pair starts with it.
pub const INTER_SEMIBOLD: &str = "inter-semibold";
/// The key of Selawik Semibold in the one-family look of the Windows skin (`Tokens::windows_fluent`): the semibold family starts with
/// it, so the dump names the face (`font_face:semibold`) and no Lato entry is in the definitions.
pub const SELAWIK_SEMIBOLD: &str = "selawik-semibold";
/// The key of Noto Sans Bold in the one-family look of the KDE skin (`Tokens::kde_flat`): the semibold family starts with it, so the
/// dump names the face (`font_face:noto-bold`) and no Lato and no Inter is in the definitions.
pub const NOTO_BOLD: &str = "noto-bold";
/// The key of the host system face (SF Pro, Segoe UI), present only when it was found on its own OS.
const SYSTEM_FACE: &str = "system-face";
/// The family names of the terminal faces.
pub const JETBRAINS_MONO: &str = "jetbrains-mono";
pub const CASCADIA_CODE: &str = "cascadia-code";

/// The family of the semi-bold face, for `FontId::new`.
pub fn semibold_family() -> FontFamily {
    FontFamily::Name(SEMIBOLD.into())
}

/// The JetBrains Mono family (a terminal face, regular weight).
pub fn jetbrains_mono_family() -> FontFamily {
    FontFamily::Name(JETBRAINS_MONO.into())
}

/// The Cascadia Code family (a terminal face, regular weight).
pub fn cascadia_code_family() -> FontFamily {
    FontFamily::Name(CASCADIA_CODE.into())
}

/// The bundled regular face of a skin: Inter for macOS, Selawik for Windows, Adwaita Sans for GNOME, Noto Sans for KDE. It is the face used when
/// the host has none of the skin's own, which is every OS but the skin's own.
pub fn bundled_face(skin: Skin) -> (&'static str, &'static [u8]) {
    match skin {
        Skin::MacOs => ("Inter", INTER_FONT),
        Skin::Windows => ("Selawik", SELAWIK_FONT),
        Skin::Gnome => ("Adwaita Sans", ADWAITA_FONT),
        Skin::Kde => ("Noto Sans", NOTO_FONT),
    }
}

/// Every bundled face and its size, for the size budget in `docs/design/bevy/fonts.md`.
pub fn bundled_faces() -> [(&'static str, usize); 10] {
    [
        ("Inter SemiBold", INTER_SEMIBOLD_FONT.len()),
        ("Lato Semibold", SEMIBOLD_FONT.len()),
        ("Inter", INTER_FONT.len()),
        ("Selawik", SELAWIK_FONT.len()),
        ("Selawik Semibold", SELAWIK_SEMIBOLD_FONT.len()),
        ("Adwaita Sans", ADWAITA_FONT.len()),
        ("Noto Sans", NOTO_FONT.len()),
        ("Noto Sans Bold", NOTO_BOLD_FONT.len()),
        ("JetBrains Mono", JETBRAINS_MONO_FONT.len()),
        ("Cascadia Code", CASCADIA_CODE_FONT.len()),
    ]
}

/// Where the host system face of `skin` lives on its own OS: SF Pro on macOS, Segoe UI on Windows. Empty for the GNOME skin
/// (its face is bundled) and for a skin that is not the OS this binary runs on. The files are read at runtime and never bundled.
pub fn system_face_paths(skin: Skin) -> Vec<PathBuf> {
    match skin {
        Skin::MacOs if cfg!(target_os = "macos") => vec![
            PathBuf::from("/System/Library/Fonts/SFNS.ttf"),
            PathBuf::from("/System/Library/Fonts/SFNSText.ttf"),
        ],
        Skin::Windows if cfg!(target_os = "windows") => {
            let dir = std::env::var_os("WINDIR")
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("C:\\Windows"))
                .join("Fonts");
            vec![dir.join("segoeui.ttf")]
        }
        _ => Vec::new(),
    }
}

/// True for a single-font file (TrueType or OpenType). A collection (`ttcf`) is not read: egui takes one face per entry.
fn is_single_font(bytes: &[u8]) -> bool {
    matches!(
        bytes.get(..4),
        Some([0, 1, 0, 0]) | Some(b"OTTO") | Some(b"true")
    )
}

/// The host system face of `skin`, when this OS is the skin's own and the file is there.
pub fn read_system_face(skin: Skin) -> Option<Vec<u8>> {
    system_face_paths(skin)
        .iter()
        .filter_map(|p| std::fs::read(p).ok())
        .find(|b| is_single_font(b))
}

/// The font definitions of a skin. The proportional chain is: the host system face (own OS only), the skin's bundled face, then
/// egui's own faces as fallbacks for glyphs neither has. The semibold family is a real semibold face (Selawik Semibold for the
/// Windows skin, Lato Semibold otherwise) followed by that same proportional chain. The two terminal faces are registered as
/// their own families; the terminal grid does not read the proportional chain or `ui_text_scale`.
pub fn font_definitions(skin: Skin, system: Option<Vec<u8>>) -> FontDefinitions {
    font_definitions_in(skin, system, false)
}

/// `font_definitions` for a look: with `one_family` (`Tokens::macos_glass` for the macOS skin in a Liquid Glass theme, and
/// `Tokens::gnome_flat` for the GNOME skin in Dark and Light) the semibold family is Inter SemiBold, so the look has one family
/// (Adwaita Sans is Inter derived); with it on the KDE skin (`Tokens::kde_flat`) the semibold family is Noto Sans Bold, keyed
/// `noto-bold`; with it on the Windows skin (`Tokens::windows_fluent`) the semibold family is keyed
/// `selawik-semibold` (the same Selawik Semibold file as before, named so no Lato is in the look); for every other pair it is the
/// skin's own semibold as before.
pub fn font_definitions_in(
    skin: Skin,
    system: Option<Vec<u8>>,
    one_family: bool,
) -> FontDefinitions {
    let mut fonts = FontDefinitions::default();
    let (_, bundled) = bundled_face(skin);
    // The KDE skin outside the Breeze pair (High contrast, the glass themes) keeps the face it drew with before the overlay, Adwaita
    // Sans, so those pairs stay pixel identical (spec `g4-kde.md`, scope rule); Noto Sans is the face of the Dark and Light pair.
    let bundled = if skin == Skin::Kde && !one_family {
        ADWAITA_FONT
    } else {
        bundled
    };
    fonts.font_data.insert(
        SKIN_FACE.to_string(),
        Arc::new(FontData::from_static(bundled)),
    );
    let mut proportional = vec![SKIN_FACE.to_string()];
    if let Some(bytes) = system {
        fonts.font_data.insert(
            SYSTEM_FACE.to_string(),
            Arc::new(FontData::from_owned(bytes)),
        );
        proportional.insert(0, SYSTEM_FACE.to_string());
    }
    let defaults = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    proportional.extend(defaults);
    fonts
        .families
        .insert(FontFamily::Proportional, proportional.clone());

    let semibold: &'static [u8] = if skin == Skin::Windows {
        SELAWIK_SEMIBOLD_FONT
    } else {
        SEMIBOLD_FONT
    };
    let semibold_key = if one_family && matches!(skin, Skin::MacOs | Skin::Gnome) {
        INTER_SEMIBOLD
    } else if one_family && skin == Skin::Kde {
        NOTO_BOLD
    } else if one_family && skin == Skin::Windows {
        SELAWIK_SEMIBOLD
    } else {
        SEMIBOLD
    };
    let semibold: &'static [u8] = if semibold_key == INTER_SEMIBOLD {
        INTER_SEMIBOLD_FONT
    } else if semibold_key == NOTO_BOLD {
        NOTO_BOLD_FONT
    } else {
        semibold
    };
    fonts.font_data.insert(
        crate::icons::FONT_KEY.to_string(),
        Arc::new(FontData::from_static(crate::icons::FONT_BYTES)),
    );
    fonts.families.insert(
        crate::icons::family(),
        vec![crate::icons::FONT_KEY.to_string()],
    );
    fonts.font_data.insert(
        semibold_key.to_string(),
        Arc::new(FontData::from_static(semibold)),
    );
    let mut chain = vec![semibold_key.to_string()];
    chain.extend(proportional);
    fonts.families.insert(semibold_family(), chain);

    let mono_defaults = fonts
        .families
        .get(&FontFamily::Monospace)
        .cloned()
        .unwrap_or_default();
    for (key, bytes, family) in [
        (JETBRAINS_MONO, JETBRAINS_MONO_FONT, jetbrains_mono_family()),
        (CASCADIA_CODE, CASCADIA_CODE_FONT, cascadia_code_family()),
    ] {
        fonts
            .font_data
            .insert(key.to_string(), Arc::new(FontData::from_static(bytes)));
        let mut chain = vec![key.to_string()];
        chain.extend(mono_defaults.iter().cloned());
        fonts.families.insert(family, chain);
    }
    fonts
}

/// Register the faces of `skin` on the context (reads the host system face when `skin` is this OS's own). New fonts take effect
/// on the next pass (the caller requests a repaint); a family that is not registered yet is an error to draw with.
pub fn install_skin_fonts(ctx: &egui::Context, skin: Skin) {
    install_look_fonts(ctx, skin, false);
}

/// `install_skin_fonts` for a look: `one_family` is `Tokens::macos_glass || Tokens::gnome_flat || Tokens::windows_fluent ||
/// Tokens::kde_flat` (the macOS skin in a Liquid Glass theme, the GNOME skin in Dark and Light, the Windows skin in Dark and Light,
/// the KDE skin in Dark and Light), whose semibold face is Inter SemiBold, Selawik Semibold on Windows, or Noto Sans Bold on KDE.
pub fn install_look_fonts(ctx: &egui::Context, skin: Skin, one_family: bool) {
    ctx.set_fonts(font_definitions_in(
        skin,
        read_system_face(skin),
        one_family,
    ));
}

/// The slot of a font list in a theme's `fonts` block.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FontSlot {
    /// The proportional UI face.
    Ui,
    /// The semibold UI face.
    UiSemibold,
    /// Code blocks and the diff (monospace only).
    Mono,
    /// A serif face, registered as the family `serif`.
    Serif,
    /// The terminal grid (monospace only), registered as the family `terminal`.
    Terminal,
}

impl FontSlot {
    /// True for a slot whose faces must be fixed-pitch, so cell metrics stay valid.
    pub fn needs_monospace(self) -> bool {
        matches!(self, FontSlot::Mono | FontSlot::Terminal)
    }
    fn label(self) -> &'static str {
        match self {
            FontSlot::Ui => "UI font",
            FontSlot::UiSemibold => "UI semibold font",
            FontSlot::Mono => "Mono font",
            FontSlot::Serif => "Serif font",
            FontSlot::Terminal => "Terminal font",
        }
    }
}

/// One face a `FontResolver` found. The bytes live in process memory only.
#[derive(Debug, Clone)]
pub struct ResolvedFace {
    /// The family name the face answers to (used to skip a duplicate).
    pub name: String,
    pub bytes: Vec<u8>,
    /// The face index inside a collection (`.ttc`); 0 for a single font.
    pub index: u32,
    /// True when the face is fixed-pitch (the advance of `i` equals that of `M`, or its fixed-pitch flag).
    pub fixed_pitch: bool,
}

/// The lookup a font reference (a family name, `system-ui`, `system-mono`, `system-serif`) goes through. The real one is
/// `sysfonts.rs`; the kit only defines the seam. Called off the frame by the caller who owns the font reinstall.
pub trait FontResolver {
    /// The face for `reference` in `slot`, or `None` when it is not installed or the OS cannot answer.
    fn resolve(&self, reference: &str, slot: FontSlot) -> Option<ResolvedFace>;
}

/// The default resolver: it resolves nothing, so a plan falls through to the bundled faces and behaviour is unchanged.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoFonts;

impl FontResolver for NoFonts {
    fn resolve(&self, _reference: &str, _slot: FontSlot) -> Option<ResolvedFace> {
        None
    }
}

/// The ordered font references of a theme, per slot. Empty (the default) changes nothing. The bundled face of a slot is always
/// registered after the entries and cannot be removed. At most `MAX_FONT_ENTRIES` entries per slot are read.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FontPlan {
    pub ui: Vec<String>,
    pub ui_semibold: Vec<String>,
    pub mono: Vec<String>,
    pub serif: Vec<String>,
    pub terminal: Vec<String>,
}

/// The most entries read from one slot of a `FontPlan`.
pub const MAX_FONT_ENTRIES: usize = 6;

impl FontPlan {
    pub fn is_empty(&self) -> bool {
        *self == FontPlan::default()
    }
    fn slot(&self, slot: FontSlot) -> &[String] {
        match slot {
            FontSlot::Ui => &self.ui,
            FontSlot::UiSemibold => &self.ui_semibold,
            FontSlot::Mono => &self.mono,
            FontSlot::Serif => &self.serif,
            FontSlot::Terminal => &self.terminal,
        }
    }
}

/// An info line about one font entry that was skipped (shown in the Themes tab; never an error).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FontNote {
    pub slot: FontSlot,
    pub wanted: String,
    pub why: String,
}

impl FontNote {
    /// `UI font: "SF Pro Text" not found, using the bundled face`.
    pub fn line(&self) -> String {
        format!(
            "{}: \"{}\" {}, using the next face",
            self.slot.label(),
            self.wanted,
            self.why
        )
    }
}

/// The family name of the terminal slot of a `FontPlan` (registered only when the plan names a terminal face).
pub const TERMINAL: &str = "terminal";
/// The family name of the serif slot of a `FontPlan` (registered only when the plan names a serif face).
pub const SERIF: &str = "serif";

/// The family of a theme's terminal face, for `FontId::new`; only registered when the plan has one.
pub fn terminal_family() -> FontFamily {
    FontFamily::Name(TERMINAL.into())
}

/// The family of a theme's serif face.
pub fn serif_family() -> FontFamily {
    FontFamily::Name(SERIF.into())
}

/// Resolve the entries of one slot, in order, into registered font keys. Misses and proportional faces in a monospace slot are
/// skipped with a note; a face already taken (same name) is skipped silently.
fn plan_keys(
    fonts: &mut FontDefinitions,
    plan: &FontPlan,
    slot: FontSlot,
    resolver: &dyn FontResolver,
    notes: &mut Vec<FontNote>,
) -> Vec<String> {
    let mut keys = Vec::new();
    let mut names: Vec<String> = Vec::new();
    for want in plan.slot(slot).iter().take(MAX_FONT_ENTRIES) {
        let want = want.trim();
        if want.is_empty() {
            continue;
        }
        let Some(face) = resolver.resolve(want, slot) else {
            notes.push(FontNote {
                slot,
                wanted: want.to_string(),
                why: "not found".to_string(),
            });
            continue;
        };
        if slot.needs_monospace() && !face.fixed_pitch {
            notes.push(FontNote {
                slot,
                wanted: want.to_string(),
                why: "is not monospace".to_string(),
            });
            continue;
        }
        let lower = face.name.to_lowercase();
        if names.contains(&lower) {
            continue;
        }
        names.push(lower);
        let key = format!("user-{:?}-{}", slot, keys.len()).to_lowercase();
        let mut data = FontData::from_owned(face.bytes);
        data.index = face.index;
        fonts.font_data.insert(key.clone(), Arc::new(data));
        keys.push(key);
    }
    keys
}

/// `font_definitions_in` with a theme's `FontPlan`. The proportional chain is: the resolved `ui` entries, the host system face,
/// the skin's bundled face (always, after every entry), then egui's own faces. The semibold family is the `ui_semibold` entries then
/// its own face then the proportional chain. `mono` entries lead `Monospace` (bundled JetBrains Mono, then egui's, after them);
/// `terminal` entries (monospace only) make the family `terminal`, and `serif` entries the family `serif`. An empty plan, or a
/// resolver that finds nothing, gives exactly `font_definitions_in`. The notes name every entry that was skipped.
pub fn font_definitions_planned(
    skin: Skin,
    system: Option<Vec<u8>>,
    macos_glass: bool,
    plan: &FontPlan,
    resolver: &dyn FontResolver,
) -> (FontDefinitions, Vec<FontNote>) {
    let mut fonts = font_definitions_in(skin, system, macos_glass);
    let mut notes = Vec::new();

    let ui = plan_keys(&mut fonts, plan, FontSlot::Ui, resolver, &mut notes);
    if !ui.is_empty() {
        let chain = fonts.families.entry(FontFamily::Proportional).or_default();
        chain.splice(0..0, ui);
    }
    let proportional = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();

    let semi = plan_keys(&mut fonts, plan, FontSlot::UiSemibold, resolver, &mut notes);
    let semibold_chain = fonts.families.entry(semibold_family()).or_default();
    if !semi.is_empty() {
        // The semibold family: the user's entries, its own face, then the proportional chain (which now starts with the `ui`
        // entries, so a user regular face still backs a missing semibold glyph).
        let own = semibold_chain.first().cloned();
        let mut chain = semi;
        chain.extend(own);
        chain.extend(proportional.iter().cloned());
        *semibold_chain = chain;
    } else if !plan.ui.is_empty() {
        let own = semibold_chain.first().cloned();
        let mut chain: Vec<String> = own.into_iter().collect();
        chain.extend(proportional.iter().cloned());
        *semibold_chain = chain;
    }

    let mono = plan_keys(&mut fonts, plan, FontSlot::Mono, resolver, &mut notes);
    if !mono.is_empty() {
        let chain = fonts.families.entry(FontFamily::Monospace).or_default();
        let mut next = mono;
        next.push(JETBRAINS_MONO.to_string());
        next.append(chain);
        *chain = next;
    }

    let term = plan_keys(&mut fonts, plan, FontSlot::Terminal, resolver, &mut notes);
    if !term.is_empty() {
        let tail = fonts
            .families
            .get(&jetbrains_mono_family())
            .cloned()
            .unwrap_or_default();
        let mut chain = term;
        chain.extend(tail);
        fonts.families.insert(terminal_family(), chain);
    }

    let serif = plan_keys(&mut fonts, plan, FontSlot::Serif, resolver, &mut notes);
    if !serif.is_empty() {
        let mut chain = serif;
        chain.extend(proportional);
        fonts.families.insert(serif_family(), chain);
    }
    (fonts, notes)
}

/// `install_look_fonts` with a theme's `FontPlan` and the resolver that finds its faces. Returns the notes for entries that were
/// skipped. With an empty plan it is `install_look_fonts`.
pub fn install_look_fonts_with(
    ctx: &egui::Context,
    skin: Skin,
    macos_glass: bool,
    plan: &FontPlan,
    resolver: &dyn FontResolver,
) -> Vec<FontNote> {
    let (fonts, notes) =
        font_definitions_planned(skin, read_system_face(skin), macos_glass, plan, resolver);
    ctx.set_fonts(fonts);
    notes
}

/// The face behind the semibold family on this context: the key of its first font in the installed definitions (`semibold` is
/// Lato or Selawik Semibold, `inter-semibold` the macOS glass pair's). `None` before the first pass.
pub fn semibold_face(ctx: &egui::Context) -> Option<String> {
    ctx.fonts(|f| {
        f.definitions()
            .families
            .get(&semibold_family())?
            .first()
            .cloned()
    })
}

/// The text painted this pass, as (family, size in px) and the number of runs of each: every text shape of every layer, one run per
/// styled section. The family is `proportional`, `monospace` or the registered name (`semibold`). Read after the interface has been
/// drawn (the layout dump does), it is what a rule can check the type scale against.
pub fn painted_text_runs(ctx: &egui::Context) -> std::collections::BTreeMap<(String, String), u32> {
    use egui::{LayerId, Order, Shape};
    type Runs = std::collections::BTreeMap<(String, String), u32>;
    fn walk(shape: &Shape, out: &mut Runs) {
        match shape {
            Shape::Text(t) => {
                for section in &t.galley.job.sections {
                    let font = &section.format.font_id;
                    let family = match &font.family {
                        FontFamily::Proportional => "proportional".to_string(),
                        FontFamily::Monospace => "monospace".to_string(),
                        FontFamily::Name(n) => n.to_string(),
                    };
                    let px = format!("{:.1}", font.size);
                    let px = px.strip_suffix(".0").unwrap_or(&px).to_string();
                    *out.entry((family, px)).or_insert(0) += 1;
                }
            }
            Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
            _ => {}
        }
    }
    let mut layers: Vec<LayerId> = ctx.memory(|m| m.layer_ids().collect());
    for order in [
        Order::Background,
        Order::Middle,
        Order::Foreground,
        Order::Tooltip,
        Order::Debug,
    ] {
        layers.push(LayerId::new(order, egui::Id::NULL));
    }
    layers.push(LayerId::background());
    let mut out = Runs::new();
    ctx.graphics(|g| {
        for id in layers {
            if let Some(list) = g.get(id) {
                for clipped in list.all_entries() {
                    walk(&clipped.shape, &mut out);
                }
            }
        }
    });
    out
}

/// Register the faces of the host's own skin. The window calls `install_skin_fonts` with the chosen skin; this is the same for
/// code (and tests) that has no skin to hand.
pub fn install_fonts(ctx: &egui::Context) {
    install_skin_fonts(ctx, Skin::host());
}

impl Motion {
    /// `BEVY_UI_REDUCED_MOTION` set to anything but empty or `0` means nothing moves. Unset is full motion.
    pub fn from_env() -> Motion {
        let reduced =
            std::env::var("BEVY_UI_REDUCED_MOTION").is_ok_and(|v| !v.is_empty() && v != "0");
        Motion {
            reduced_motion: reduced,
        }
    }
}

/// The colours that carry meaning, registered on the context by `apply` (a widget reads them with `semantic`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Semantic {
    pub accent: Rgb,
    pub on_accent: Rgb,
    pub blocked: Rgb,
    pub done: Rgb,
    pub working: Rgb,
    pub idle: Rgb,
}

impl Semantic {
    pub fn of(t: &Tokens) -> Semantic {
        Semantic {
            accent: t.accent,
            on_accent: t.on_accent,
            blocked: t.blocked,
            done: t.done,
            working: t.working,
            idle: t.idle,
        }
    }
}

fn semantic_id() -> egui::Id {
    egui::Id::new("bevy_ui_kit::theme::semantic")
}

/// The semantic colours `apply` registered, or `None` before the first `apply`.
pub fn semantic(ctx: &egui::Context) -> Option<Semantic> {
    ctx.data(|d| d.get_temp::<Semantic>(semantic_id()))
}

/// The text selection background: the panel moved a third of the way to the accent. Solid, and the theme's text reads on it at
/// 4.5:1 (a test holds that for all five themes).
pub fn selection_fill(t: &Tokens) -> Rgb {
    lerp(t.panel_top, t.accent, 0.28)
}

/// The smallest text the type scale draws, at any skin and text scale.
pub const MIN_TEXT_PX: f32 = 9.0;

/// The text scale kept inside the outer limits: the configured range is the settings' job (`Settings::validated`), and a value that
/// is not a number reads as 1.
pub fn clamp_text_scale(scale: f32) -> f32 {
    if scale.is_finite() {
        scale.clamp(ABS_MIN_UI_TEXT_SCALE, ABS_MAX_UI_TEXT_SCALE)
    } else {
        1.0
    }
}

/// The sizes of the type scale for a skin, before `ui_text_scale`: caption, body and title are the skin's own
/// (`font_size_small`, `font_size_base`, `font_size_title`); micro, heading and display follow the same ratio as the body
/// against the kit's base size, and are held in order (micro no larger than the caption, heading above the title, display above
/// the heading).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TypeSizes {
    pub micro: f32,
    pub caption: f32,
    pub body: f32,
    pub title: f32,
    pub heading: f32,
    pub display: f32,
}

impl TypeSizes {
    /// The sizes of `m` at `ui_text_scale` (clamped).
    pub fn of(m: &SkinMetrics, ui_text_scale: f32) -> TypeSizes {
        let k = clamp_text_scale(ui_text_scale);
        let ratio = m.font_size_base / type_scale::BODY;
        let caption = m.font_size_small;
        let title = m.font_size_title;
        let heading = (type_scale::HEADING * ratio).max(title + 2.0);
        let display = (type_scale::DISPLAY * ratio).max(heading + 2.0);
        TypeSizes {
            micro: (type_scale::MICRO * ratio).min(caption),
            caption,
            body: m.font_size_base,
            title,
            heading,
            display,
        }
        .scaled(k)
    }

    /// `of` for the GNOME flat pair (`Tokens::gnome_flat`): the micro size is 12, the heading 20 (the Settings page title) and the
    /// display 24, all whole pixels, so the pair draws no 11 or 13 px text and no fractional size.
    pub fn of_gnome_flat(m: &SkinMetrics, ui_text_scale: f32) -> TypeSizes {
        let k = clamp_text_scale(ui_text_scale);
        let base = TypeSizes::of(m, 1.0);
        TypeSizes {
            micro: GNOME_FLAT_MICRO.min(base.caption),
            heading: 20.0_f32.max(base.title + 2.0),
            display: 24.0_f32.max(20.0 + 2.0),
            ..base
        }
        .scaled(k)
    }

    /// `of` for the Windows Fluent pair (`Tokens::windows_fluent`, spec `g3-windows.md` 3.1): micro and caption 12, body and body
    /// strong (the title) 14, the subtitle (heading) 20 and the page title (display) 28, all whole pixels, so the pair draws no
    /// 11, 13 or 15 px text.
    pub fn of_windows_fluent(m: &SkinMetrics, ui_text_scale: f32) -> TypeSizes {
        let k = clamp_text_scale(ui_text_scale);
        let base = TypeSizes::of(m, 1.0);
        TypeSizes {
            micro: WINDOWS_FLUENT_MICRO.min(base.caption),
            title: base.body,
            heading: WINDOWS_FLUENT_SUBTITLE,
            display: WINDOWS_FLUENT_TITLE,
            ..base
        }
        .scaled(k)
    }

    /// `of` for the KDE Breeze pair (`Tokens::kde_flat`, spec `g4-kde.md` 3.1): body, title and the section heading 13, secondary and
    /// micro 12, the Settings page title (heading) 18 and the display 22, all whole pixels, so the pair draws no 11, 14 or 15 px text.
    pub fn of_kde_flat(m: &SkinMetrics, ui_text_scale: f32) -> TypeSizes {
        let k = clamp_text_scale(ui_text_scale);
        let base = TypeSizes::of(m, 1.0);
        TypeSizes {
            micro: KDE_FLAT_MICRO.min(base.caption),
            title: base.body,
            heading: KDE_FLAT_PAGE_TITLE,
            display: KDE_FLAT_DISPLAY,
            ..base
        }
        .scaled(k)
    }

    /// Every size times `k`, none below `MIN_TEXT_PX`: a small range end shrinks the text, never into the unreadable.
    fn scaled(self, k: f32) -> TypeSizes {
        let px = |v: f32| (v * k).max(MIN_TEXT_PX);
        TypeSizes {
            micro: px(self.micro),
            caption: px(self.caption),
            body: px(self.body),
            title: px(self.title),
            heading: px(self.heading),
            display: px(self.display),
        }
    }
}

/// The type scale as egui text styles for a skin at `ui_text_scale`: `Small` is the caption, `Body` and `Button` the body size,
/// `Heading` the title; the micro and display sizes are the named styles `micro` and `display`. Only text style sizes change
/// with the text scale; the terminal grid has its own cell metrics and does not read these.
pub fn text_styles(
    m: &SkinMetrics,
    ui_text_scale: f32,
) -> std::collections::BTreeMap<TextStyle, FontId> {
    text_styles_for(m, ui_text_scale, false)
}

/// `text_styles`, with the GNOME flat sizes (`TypeSizes::of_gnome_flat`) when `gnome_flat`.
pub fn text_styles_for(
    m: &SkinMetrics,
    ui_text_scale: f32,
    gnome_flat: bool,
) -> std::collections::BTreeMap<TextStyle, FontId> {
    text_styles_look(m, ui_text_scale, gnome_flat, false, false)
}

/// `text_styles` for a look: the GNOME flat sizes when `gnome_flat`, the Windows Fluent sizes (`TypeSizes::of_windows_fluent`) when
/// `windows_fluent`, the KDE Breeze sizes (`TypeSizes::of_kde_flat`) when `kde_flat`, else the skin's own.
pub fn text_styles_look(
    m: &SkinMetrics,
    ui_text_scale: f32,
    gnome_flat: bool,
    windows_fluent: bool,
    kde_flat: bool,
) -> std::collections::BTreeMap<TextStyle, FontId> {
    use FontFamily::{Monospace, Proportional};
    let semibold = semibold_family();
    let z = if gnome_flat {
        TypeSizes::of_gnome_flat(m, ui_text_scale)
    } else if windows_fluent {
        TypeSizes::of_windows_fluent(m, ui_text_scale)
    } else if kde_flat {
        TypeSizes::of_kde_flat(m, ui_text_scale)
    } else {
        TypeSizes::of(m, ui_text_scale)
    };
    [
        (TextStyle::Small, FontId::new(z.caption, Proportional)),
        (TextStyle::Body, FontId::new(z.body, Proportional)),
        (TextStyle::Button, FontId::new(z.body, Proportional)),
        (TextStyle::Heading, FontId::new(z.title, Proportional)),
        (TextStyle::Monospace, FontId::new(z.body, Monospace)),
        (micro_style(), FontId::new(z.micro, Proportional)),
        (display_style(), FontId::new(z.display, Proportional)),
        // The weight tier: dialog, sheet and pane titles and markdown headings are semibold (`install_fonts` registers it).
        (title_style(), FontId::new(z.title, semibold.clone())),
        (heading_style(), FontId::new(z.heading, semibold)),
    ]
    .into_iter()
    .collect()
}

pub fn micro_style() -> TextStyle {
    TextStyle::Name("micro".into())
}

pub fn display_style() -> TextStyle {
    TextStyle::Name("display".into())
}

/// The title text style: `type_scale::TITLE`, semibold (dialog, sheet and pane titles).
pub fn title_style() -> TextStyle {
    TextStyle::Name("title".into())
}

/// The heading text style: `type_scale::HEADING`, semibold (markdown h1 to h3 map onto it and the display size).
pub fn heading_style() -> TextStyle {
    TextStyle::Name("heading".into())
}

/// The semibold face at `size`, or the regular face where `install_fonts` has not run (a bare test context), so a widget never
/// draws in a family that is not registered.
pub fn semibold_font(ctx: &egui::Context, size: f32) -> FontId {
    let family = semibold_family();
    let family = if ctx.fonts(|f| f.families().contains(&family)) {
        family
    } else {
        FontFamily::Proportional
    };
    FontId::new(size, family)
}

/// The title font (`title_style`) for this context.
pub fn title_font(ctx: &egui::Context) -> FontId {
    semibold_font(ctx, sizes(ctx).title)
}

/// The heading font (`heading_style`) for this context.
pub fn heading_font(ctx: &egui::Context) -> FontId {
    semibold_font(ctx, sizes(ctx).heading)
}

fn widget(
    fill: Rgb,
    edge: Rgb,
    edge_w: f32,
    fg: Rgb,
    corner: CornerRadius,
    expansion: f32,
) -> WidgetVisuals {
    WidgetVisuals {
        bg_fill: rgb(fill),
        weak_bg_fill: rgb(fill),
        bg_stroke: Stroke::new(edge_w, rgb(edge)),
        corner_radius: corner,
        fg_stroke: Stroke::new(1.0, rgb(fg)),
        expansion,
    }
}

/// The egui `Visuals` of a theme in the host's own skin. Colours do not depend on the skin, so this is the one contrast checks
/// read; `apply` uses `visuals_for`.
pub fn visuals(t: &Tokens) -> egui::Visuals {
    visuals_for(t, &Skin::host().metrics())
}

/// The egui `Visuals` of a theme in a skin: colours from the tokens, corner radii, the selection stroke (the focus ring width)
/// from the skin. Pure: the tests and `apply` read the same function.
pub fn visuals_for(t: &Tokens, m: &SkinMetrics) -> egui::Visuals {
    let mut v = if t.scheme == Scheme::Light {
        egui::Visuals::light()
    } else {
        egui::Visuals::dark()
    };
    let corner = CornerRadius::same(m.radius_control.round().clamp(0.0, 255.0) as u8);
    let panel_corner = CornerRadius::same(m.radius_surface.round().clamp(0.0, 255.0) as u8);

    // egui blends text in gamma space; bevy_egui blends on an sRGB target, so in linear light. Dark text on a light ground then
    // renders far lighter than its token (a stem at 88 percent coverage of (71,71,78) on (225,225,228) came out
    // (107,107,111), 4.07:1). The dark-mode curve lifts the alpha enough to land near the token again; U2 found it necessary
    // for the light themes, and it is used for every scheme so a theme switch does not change how text is blended.
    v.text_alpha_from_coverage = AlphaFromCoverage::TwoCoverageMinusCoverageSq;

    v.dark_mode = t.scheme == Scheme::Dark;
    v.override_text_color = None;
    v.weak_text_color = Some(rgb(t.text_dim));
    v.hyperlink_color = rgb(t.accent);
    v.faint_bg_color = rgb(t.card);
    v.extreme_bg_color = rgb(crate::button::input_fill(t));
    v.text_edit_bg_color = Some(rgb(crate::button::input_fill(t)));
    v.code_bg_color = rgb(t.input);
    v.warn_fg_color = rgb(t.working);
    v.error_fg_color = rgb(t.blocked);
    v.panel_fill = rgb(t.app_bg);
    v.window_fill = rgb(t.card);
    v.window_stroke = Stroke::new(1.0, rgb(t.border));
    v.window_corner_radius = panel_corner;
    v.menu_corner_radius = corner;
    // Flat: no shadows.
    v.window_shadow = Shadow::NONE;
    v.popup_shadow = Shadow::NONE;
    if t.macos_glass || t.glass_material {
        // The glass tooltip (spec `g1-macos-glass.md` 11.7): egui draws a tooltip with `Frame::popup`, so these four are its look: a
        // capsule (the one line is 26 high, radius 13), the card at 0.92 with the popover's light edge, and a soft shadow.
        let c = t.card;
        v.menu_corner_radius = CornerRadius::same(13);
        v.window_fill = Color32::from_rgba_unmultiplied(c[0], c[1], c[2], 235);
        v.window_stroke = Stroke::new(1.0, crate::menu::popover_edge(t));
        v.popup_shadow = Shadow {
            offset: [0, 4],
            blur: 12,
            spread: 0,
            color: Color32::from_black_alpha(64),
        };
    }
    v.striped = false;
    v.slider_trailing_fill = true;
    v.selection = Selection {
        bg_fill: rgb(selection_fill(t)),
        stroke: Stroke::new(m.focus_ring_width, rgb(t.accent)),
    };
    v.text_cursor.stroke = Stroke::new(2.0, rgb(t.accent));

    v.widgets.noninteractive = widget(t.panel_top, t.line, 1.0, t.text, corner, 0.0);
    v.widgets.inactive = widget(
        crate::button::control_fill(t),
        t.border,
        1.0,
        t.text,
        corner,
        0.0,
    );
    v.widgets.hovered = widget(t.hover, t.border, 1.0, t.text, corner, 0.0);
    v.widgets.active = widget(t.segment, t.accent, 1.0, t.text, corner, 0.0);
    v.widgets.open = widget(
        crate::button::control_fill(t),
        t.border,
        1.0,
        t.text,
        corner,
        0.0,
    );
    v
}

/// What `apply` registered for the skin: the metrics and the text scale (already clamped).
#[derive(Debug, Clone, Copy, PartialEq)]
struct Applied {
    metrics: SkinMetrics,
    text_scale: f32,
    /// The skin's accent for the theme's scheme; `None` for macOS, the High contrast theme and the glass themes.
    accent: Option<Rgb>,
    /// True for the macOS skin in a Liquid Glass theme (`Tokens::macos_glass`): `scaled_px` maps the 12 px caption base onto the
    /// 11 px secondary size, since the pair uses no 12 px text (spec `g1-macos-glass.md` 3.3).
    macos_glass: bool,
    /// True for the macOS skin in the Dark and Light themes once the flat overlay is on (`Tokens::macos_flat`): the geometry of
    /// `macos_glass` without its material. Read through `is_macos_flat` and `is_macos_family`.
    macos_flat: bool,
    /// True for any skin in a Liquid Glass theme (`Tokens::glass_material`): the translucent material. Read through `is_glass_material`.
    glass_material: bool,
    /// True for the GNOME skin in the Dark and Light themes (`Tokens::gnome_flat`): `scaled_px` maps the 11, 12 and 13 px bases onto
    /// 12, 14 and 15, and the micro size is 12 (spec `g2-gnome.md` 3.1).
    gnome_flat: bool,
    /// True for the Windows skin in the Dark and Light themes (`Tokens::windows_fluent`): `scaled_px` maps the 11, 13, 15, 18 and 22 px
    /// bases onto 12, 14, 14, 20 and 28, and the micro size is 12 (spec `g3-windows.md` 3.1, 3.3).
    windows_fluent: bool,
    /// True for the KDE skin in the Dark and Light themes (`Tokens::kde_flat`): `scaled_px` maps the 11, 12 and 13 px bases onto 12, 12
    /// and 13, the 15 px title onto 13, the 18 px heading onto 18 and the 22 px display onto 22 (spec `g4-kde.md` 3.1).
    kde_flat: bool,
}

fn applied_id() -> egui::Id {
    egui::Id::new("bevy_ui_kit::theme::skin")
}

/// The skin metrics `apply` registered, or `None` before the first `apply`. The chrome and the widgets read the selection style,
/// row height and ring width from here.
pub fn skin_metrics(ctx: &egui::Context) -> Option<SkinMetrics> {
    ctx.data(|d| d.get_temp::<Applied>(applied_id()))
        .map(|a| a.metrics)
}

/// True when the registered look is the macOS skin in a Liquid Glass theme (`Tokens::macos_glass`, registered by `apply`). `false`
/// before the first `apply` and for every other skin and theme.
pub fn is_macos_glass(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<Applied>(applied_id()))
        .is_some_and(|a| a.macos_glass)
}

/// True when the registered look is the macOS skin in the Dark or Light theme wearing the flat overlay (`Tokens::macos_flat`,
/// registered by `apply`). `false` before the first `apply` and for every other pair (every pair while the overlay is off).
pub fn is_macos_flat(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<Applied>(applied_id()))
        .is_some_and(|a| a.macos_flat)
}

/// True when the registered skin is macOS in any theme (glass, plain Dark and Light, High contrast): the skin whose Large buttons are
/// capsules (`button::radius_for`). `false` before the first `apply`.
pub fn is_macos_skin(ctx: &egui::Context) -> bool {
    skin_metrics(ctx).is_some_and(|m| m.is_macos())
}

/// True for the macOS GEOMETRY family: the glass look or the flat look (`Tokens::is_macos_family`). Control heights, radii, traffic
/// lights, the toolbar, the floating sidebar, rows, the caption scale and the layout read this; the translucent material reads
/// `is_macos_glass` (or `is_glass_material`).
pub fn is_macos_family(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<Applied>(applied_id()))
        .is_some_and(|a| a.macos_glass || a.macos_flat)
}

/// True when the registered look has the Liquid Glass material, on any skin (`Tokens::glass_material`, registered by `apply`).
/// `false` before the first `apply` and in every other theme.
pub fn is_glass_material(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<Applied>(applied_id()))
        .is_some_and(|a| a.glass_material)
}

/// True when the registered look is the GNOME skin in the Dark or Light theme (`Tokens::gnome_flat`, registered by `apply`). `false`
/// before the first `apply` and for every other skin and theme.
pub fn is_gnome_flat(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<Applied>(applied_id()))
        .is_some_and(|a| a.gnome_flat)
}

/// True when the registered look is the KDE skin in the Dark or Light theme (`Tokens::kde_flat`, registered by `apply`). `false`
/// before the first `apply` and for every other skin and theme.
pub fn is_kde_flat(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<Applied>(applied_id()))
        .is_some_and(|a| a.kde_flat)
}

/// True when the registered look is the Windows skin in the Dark or Light theme (`Tokens::windows_fluent`, registered by `apply`).
/// `false` before the first `apply` and for every other skin and theme.
pub fn is_windows_fluent(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<Applied>(applied_id()))
        .is_some_and(|a| a.windows_fluent)
}

/// The accent the registered skin gives its controls (Windows Fluent blue, GNOME #1C71D8), picked by the scheme of the theme `apply`
/// was given. `None` before `apply`, for the macOS skin (it keeps the theme's accent), and for the High contrast and glass
/// themes, which keep their own colours. The kit's Primary button, toggles, selected chip and focus ring read it (`skinned`).
pub fn skin_accent_in(ctx: &egui::Context) -> Option<Rgb> {
    ctx.data(|d| d.get_temp::<Applied>(applied_id()))
        .and_then(|a| a.accent)
}

/// `t` with the skin's accent in place of the theme's: `accent` is the skin accent and `on_accent` white or black, whichever reads
/// at 4.5:1 or better on it (`button::ink_on`). Borrowed unchanged when there is no skin accent (`skin_accent_in`) and for the
/// High contrast and glass themes. The kit's accent-coloured controls draw from this.
pub fn skinned<'a>(ctx: &egui::Context, t: &'a Tokens) -> std::borrow::Cow<'a, Tokens> {
    match skin_accent_in(ctx) {
        Some(a) if t.theme != bevy_ui_core::tokens::Theme::HighContrast && !t.theme.is_glass() => {
            let mut s = t.clone();
            s.accent = a;
            s.on_accent = crate::button::ink_on(a);
            std::borrow::Cow::Owned(s)
        }
        _ => std::borrow::Cow::Borrowed(t),
    }
}

/// The accent a control marks its on state with: the skin's (`skin_accent_in`) or else the theme's own.
pub fn accent_in(ctx: &egui::Context, t: &Tokens) -> Rgb {
    skinned(ctx, t).accent
}

/// The text scale `apply` registered (clamped), or 1 before the first `apply`.
pub fn text_scale(ctx: &egui::Context) -> f32 {
    ctx.data(|d| d.get_temp::<Applied>(applied_id()))
        .map_or(1.0, |a| a.text_scale)
}

/// The metrics a widget reads: the registered skin's, or the macOS set (whose sizes are the kit's base type scale) before the
/// first `apply`.
fn applied_metrics(ctx: &egui::Context) -> SkinMetrics {
    skin_metrics(ctx).unwrap_or_else(|| Skin::MacOs.metrics())
}

/// The skin's corner radius for a button, field, combo, popup or toggle segment, from the registered skin (the macOS set before
/// `apply`): 4 Windows, 6 macOS, 8 GNOME. The kit's widgets and the window's own controls read this, not `Tokens::r_control`.
pub fn control_radius(ctx: &egui::Context) -> f32 {
    applied_metrics(ctx).control_radius
}

/// The skin's corner radius for a dialog or sheet: 8 Windows and macOS, 12 GNOME.
pub fn dialog_radius(ctx: &egui::Context) -> f32 {
    applied_metrics(ctx).dialog_radius
}

/// The skin's corner radius for a filter chip (the status badge in `chip` stays a pill).
pub fn chip_radius(ctx: &egui::Context) -> f32 {
    applied_metrics(ctx).chip_radius
}

/// The type sizes in force on this context (the skin's at the registered text scale; the kit's base scale before `apply`).
/// Widgets that draw their own text read their size here, so the text scale reaches them.
pub fn sizes(ctx: &egui::Context) -> TypeSizes {
    if is_gnome_flat(ctx) {
        TypeSizes::of_gnome_flat(&applied_metrics(ctx), text_scale(ctx))
    } else if is_windows_fluent(ctx) {
        TypeSizes::of_windows_fluent(&applied_metrics(ctx), text_scale(ctx))
    } else if is_kde_flat(ctx) {
        TypeSizes::of_kde_flat(&applied_metrics(ctx), text_scale(ctx))
    } else {
        TypeSizes::of(&applied_metrics(ctx), text_scale(ctx))
    }
}

/// The smallest text of the GNOME pair (tab counts, `micro`): 12 px, the floor of spec `g2-gnome.md` 3.1.
pub const GNOME_FLAT_MICRO: f32 = 12.0;

/// The smallest text of the Windows pair (`micro`): 12 px, the Fluent caption (spec `g3-windows.md` 3.1).
pub const WINDOWS_FLUENT_MICRO: f32 = 12.0;
/// The Fluent subtitle (20 on 28, semibold) and page title (28 on 36, semibold; the Settings page header only).
pub const WINDOWS_FLUENT_SUBTITLE: f32 = 20.0;
pub const WINDOWS_FLUENT_TITLE: f32 = 28.0;

/// The smallest text of the KDE pair (`micro`, tab counts): 12 px (spec `g4-kde.md` 3.1 says an 11 px floor; the pair draws 12).
pub const KDE_FLAT_MICRO: f32 = 12.0;
/// The Settings page title of the KDE pair (18 bold, spec `g4-kde.md` 3.2) and the display size above it.
pub const KDE_FLAT_PAGE_TITLE: f32 = 18.0;
pub const KDE_FLAT_DISPLAY: f32 = 22.0;

/// The colour that marks a selection and a focused field in the registered skin: the Windows skin uses the system accent (Fluent
/// blue, `skin::windows_accent`), every other skin and the High contrast theme use the theme's own accent.
pub fn selection_accent(ctx: &egui::Context, t: &Tokens) -> Rgb {
    let windows = skin_metrics(ctx).is_some_and(|m| m.selection_style == SelectionStyle::AccentBar);
    if windows && t.theme != bevy_ui_core::tokens::Theme::HighContrast {
        bevy_ui_core::skin::windows_accent(t.scheme)
    } else {
        t.accent
    }
}

/// A step of the fixed type scale (`type_scale::MICRO` to `DISPLAY`) as the size in force on this context: the skin's size for
/// that step at the registered text scale. This is how the window's own drawing reaches the one scale; a size that is not one of
/// the six steps follows the body's ratio and the text scale. Never under `MIN_TEXT_PX`.
pub fn text_px(ctx: &egui::Context, step: f32) -> f32 {
    let z = sizes(ctx);
    let same = |a: f32| (a - step).abs() < 0.001;
    if same(type_scale::MICRO) {
        z.micro
    } else if same(type_scale::CAPTION) {
        z.caption
    } else if same(type_scale::BODY) {
        z.body
    } else if same(type_scale::TITLE) {
        z.title
    } else if same(type_scale::HEADING) {
        z.heading
    } else if same(type_scale::DISPLAY) {
        z.display
    } else {
        let ratio = applied_metrics(ctx).font_size_base / type_scale::BODY;
        (step * ratio * text_scale(ctx)).max(MIN_TEXT_PX)
    }
}

/// A proportional font at a step of the fixed type scale, in force on this context (`text_px`).
pub fn font_px(ctx: &egui::Context, step: f32) -> FontId {
    FontId::proportional(text_px(ctx, step))
}

/// The size in pixels of `base` text at the registered text scale (clamped), never under `MIN_TEXT_PX`. At scale 1 it is `base`
/// (or `MIN_TEXT_PX` for a smaller one). The window draws every line of text and every text glyph through this, so one control
/// scales them all.
pub fn scaled_px(ctx: &egui::Context, base: f32) -> f32 {
    let applied = ctx.data(|d| d.get_temp::<Applied>(applied_id()));
    let is = |a: f32| (base - a).abs() < 0.001;
    let base = if applied.is_some_and(|a| a.macos_glass || a.macos_flat) && is(type_scale::CAPTION)
    {
        applied_metrics(ctx).font_size_small
    } else if applied.is_some_and(|a| a.gnome_flat) {
        // The GNOME pair draws no 11 or 13 px text: 13 is the 15 px body, 12 the 14 px secondary, 11 the 12 px floor.
        let m = applied_metrics(ctx);
        if is(type_scale::BODY) {
            m.font_size_base
        } else if is(type_scale::CAPTION) {
            m.font_size_small
        } else if is(type_scale::MICRO) {
            GNOME_FLAT_MICRO
        } else {
            base
        }
    } else if applied.is_some_and(|a| a.kde_flat) {
        // The KDE pair draws no 11, 14 or 15 px text: 13 and 15 are the 13 px body, 12 the 12 px secondary, 11 the 12 px floor, 18
        // stays the 18 px page title and 22 the 22 px display.
        let m = applied_metrics(ctx);
        if is(type_scale::BODY) || is(type_scale::TITLE) {
            m.font_size_base
        } else if is(type_scale::CAPTION) {
            m.font_size_small
        } else if is(type_scale::MICRO) {
            KDE_FLAT_MICRO
        } else {
            base
        }
    } else if applied.is_some_and(|a| a.windows_fluent) {
        // The Windows pair draws no 11, 13, 15, 18 or 22 px text: 13 is the 14 px body, 15 the 14 px strong body, 12 the 12 px
        // caption, 11 the 12 px floor, 18 the 20 px subtitle and 22 the 28 px page title.
        let m = applied_metrics(ctx);
        if is(type_scale::BODY) || is(type_scale::TITLE) {
            m.font_size_base
        } else if is(type_scale::CAPTION) {
            m.font_size_small
        } else if is(type_scale::MICRO) {
            WINDOWS_FLUENT_MICRO
        } else if is(type_scale::HEADING) {
            WINDOWS_FLUENT_SUBTITLE
        } else if is(type_scale::DISPLAY) {
            WINDOWS_FLUENT_TITLE
        } else {
            base
        }
    } else {
        base
    };
    scaled_px_at(base, text_scale(ctx))
}

/// `scaled_px` for a given text scale (the pure part, so the range ends can be tested).
pub fn scaled_px_at(base: f32, text_scale: f32) -> f32 {
    (base * clamp_text_scale(text_scale)).max(MIN_TEXT_PX)
}

/// A proportional font of `base` px at the text scale (`scaled_px`).
pub fn scaled_font(ctx: &egui::Context, base: f32) -> FontId {
    FontId::proportional(scaled_px(ctx, base))
}

/// A monospace font of `base` px at the text scale (`scaled_px`).
pub fn scaled_mono(ctx: &egui::Context, base: f32) -> FontId {
    FontId::monospace(scaled_px(ctx, base))
}

/// The semibold face of `base` px at the text scale (`scaled_px`; the regular face where fonts are not installed).
pub fn scaled_semibold(ctx: &egui::Context, base: f32) -> FontId {
    semibold_font(ctx, scaled_px(ctx, base))
}

/// The semibold face at a step of the fixed type scale in force on this context (`text_px`: the skin's size for that step at the
/// text scale), as `font_px` is for the regular face.
pub fn semibold_px(ctx: &egui::Context, step: f32) -> FontId {
    semibold_font(ctx, text_px(ctx, step))
}

/// A length of `base` px grown with the text scale and nothing else: an icon glyph, a row or chip height, a width that holds
/// text. Unlike `text_height` it has no 24 px floor, so a 20 px row stays 20 px at scale 1 (existing layouts keep their pixels).
pub fn scaled_len(ctx: &egui::Context, base: f32) -> f32 {
    base * text_scale(ctx)
}

/// A height that holds text: `base` grown with the text scale, never under the 24 px target floor. At scale 1 it is `base`
/// (or 24 for a smaller base).
pub fn text_height(ctx: &egui::Context, base: f32) -> f32 {
    (base * text_scale(ctx)).max(MIN_TARGET)
}

/// Horizontal padding next to text: `base` at the text scale's own pace (a quarter of it, so a 1.6 scale adds 15 percent), never
/// under 8 px.
pub fn text_pad(ctx: &egui::Context, base: f32) -> f32 {
    (base * (1.0 + (text_scale(ctx) - 1.0) * 0.25)).max(8.0)
}

/// The smallest hit size egui's own widgets get in a skin at a text scale: the skin's control height grown with the text, never
/// under `MIN_TARGET` (the macOS skin's 22 px control is raised to 24).
pub fn interact_size(m: &SkinMetrics, ui_text_scale: f32) -> Vec2 {
    let h = (m.control_height * clamp_text_scale(ui_text_scale)).max(MIN_TARGET);
    Vec2::new(MIN_TARGET, h)
}

/// Set egui's look from `t`, the skin's `m` and the text scale: visuals, spacing, text styles, selection colours and widget
/// states, and register the semantic colours and the skin. `reduced_motion` turns egui's own animations off (the kit's widgets
/// read `Motion` themselves). Call it when the theme, the skin, the text scale or the motion setting changes; it is cheap to
/// call every frame but need not be. Fonts are separate (`install_skin_fonts`). Applied to both of egui's style slots and the
/// theme preference is pinned to the scheme, so the system light or dark setting cannot swap the look underneath.
///
/// The text scale changes text style sizes and the control sizes derived from them. It does not touch the context's
/// `scale_factor` or zoom (the window's interface scale owns those).
pub fn apply(
    ctx: &egui::Context,
    t: &Tokens,
    m: &SkinMetrics,
    ui_text_scale: f32,
    reduced_motion: bool,
) {
    apply_with(
        ctx,
        t,
        m,
        ui_text_scale,
        reduced_motion,
        ApplyOptions::default(),
    );
}

/// What a user theme changes about `apply`. The default changes nothing.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ApplyOptions {
    /// The caller already applied the glass or GNOME flat metric overlay (and the user's metrics on top of it): `apply_with` uses `m` as given.
    pub skip_glass_overlay: bool,
    /// The theme sets its own `accent`: it wins over the Windows and GNOME skin accents, so `Applied.accent` is cleared and the
    /// Primary fill, the selection tint and the focus ring all read the theme's accent.
    pub user_accent: bool,
}

/// `m` with the read-only floors enforced whatever a theme asked for: no text under `MIN_TEXT_PX`, a focus ring at least 2 px wide
/// and half opaque (WCAG 2.4.13). Hit targets are floored where they are used (`interact_size`, `text_height`, `MIN_TARGET`).
/// Every built-in skin is already above these, so it returns them unchanged.
pub fn floored(m: &SkinMetrics) -> SkinMetrics {
    let mut f = *m;
    for v in [
        &mut f.font_size_small,
        &mut f.font_size_base,
        &mut f.font_size_title,
        &mut f.title_font_size,
    ] {
        *v = if v.is_finite() {
            v.max(MIN_TEXT_PX)
        } else {
            MIN_TEXT_PX
        };
    }
    f.focus_ring_width = if f.focus_ring_width.is_finite() {
        f.focus_ring_width.max(MIN_RING_WIDTH)
    } else {
        MIN_RING_WIDTH
    };
    f.focus_ring_alpha = if f.focus_ring_alpha.is_finite() {
        f.focus_ring_alpha.max(MIN_RING_ALPHA)
    } else {
        MIN_RING_ALPHA
    };
    f
}

/// The narrowest focus ring a theme can ask for, in px.
pub const MIN_RING_WIDTH: f32 = 2.0;
/// The faintest focus ring a theme can ask for.
pub const MIN_RING_ALPHA: f32 = 0.5;

/// `apply` for a resolved look: `m` is the metrics the caller built (the skin's, with the user's overrides), `opts` says whether the
/// glass overlay is already in `m` and whether the theme's accent beats the skin's. Floors (`floored`) hold either way.
pub fn apply_with(
    ctx: &egui::Context,
    t: &Tokens,
    m: &SkinMetrics,
    ui_text_scale: f32,
    reduced_motion: bool,
    opts: ApplyOptions,
) {
    // The macOS skin in a Liquid Glass theme has its own radii and sizes (`SkinMetrics::macos_glass`); no other pair is touched.
    // A caller that applies user metrics after the overlay says so with `skip_glass_overlay`.
    let glass_metrics;
    let m = if t.is_macos_family() && m.is_macos() && !opts.skip_glass_overlay {
        glass_metrics = m.macos_family();
        &glass_metrics
    } else if t.gnome_flat && m.is_gnome() && !opts.skip_glass_overlay {
        // The GNOME skin in Dark and Light (`SkinMetrics::gnome_flat`): the same flag says the overlay is already in `m`.
        glass_metrics = m.gnome_flat();
        &glass_metrics
    } else if t.windows_fluent && m.is_windows() && !opts.skip_glass_overlay {
        // The Windows skin in Dark and Light (`SkinMetrics::windows_fluent`).
        glass_metrics = m.windows_fluent();
        &glass_metrics
    } else if t.kde_flat && m.is_kde() && !opts.skip_glass_overlay {
        // The KDE skin in Dark and Light (`SkinMetrics::kde_flat`).
        glass_metrics = m.kde_flat();
        &glass_metrics
    } else {
        m
    };
    let floored_metrics = floored(m);
    let m = &floored_metrics;
    let vis = visuals_for(t, m);
    let k = clamp_text_scale(ui_text_scale);
    ctx.set_theme(if t.scheme == Scheme::Light {
        egui::Theme::Light
    } else {
        egui::Theme::Dark
    });
    ctx.all_styles_mut(|s| {
        s.visuals = vis.clone();
        s.text_styles = text_styles_look(
            m,
            k,
            t.gnome_flat && m.is_gnome(),
            t.windows_fluent && m.is_windows(),
            t.kde_flat && m.is_kde(),
        );
        s.spacing.item_spacing = Vec2::new(m.gap, (m.gap / 2.0).round());
        s.spacing.button_padding = Vec2::new(m.pad_control_x, (m.gap / 2.0).round());
        s.spacing.menu_margin = Margin::same((m.gap / 2.0).round() as i8);
        s.spacing.window_margin = Margin::same(m.pad_surface.round() as i8);
        s.spacing.indent = m.pad_surface;
        // The 24 px target floor (WCAG 2.5.8) holds for egui's own widgets too.
        s.spacing.interact_size = interact_size(m, k);
        s.spacing.icon_width = (16.0 * k).round();
        s.spacing.scroll.bar_width = m.scrollbar_width;
        s.explanation_tooltips = false;
    });
    // The reduced-motion flag, and egui's own animation time: 200 ms, or none (also in a capture, `motion::set_capture`).
    crate::motion::set_reduced(ctx, reduced_motion);
    ctx.data_mut(|d| {
        d.insert_temp(semantic_id(), Semantic::of(t));
        d.insert_temp(
            applied_id(),
            Applied {
                metrics: *m,
                text_scale: k,
                macos_glass: t.macos_glass && m.is_macos(),
                macos_flat: t.macos_flat && m.is_macos(),
                glass_material: t.glass_material,
                gnome_flat: t.gnome_flat && m.is_gnome(),
                windows_fluent: t.windows_fluent && m.is_windows(),
                kde_flat: t.kde_flat && m.is_kde(),
                accent: if opts.user_accent
                    || t.theme == bevy_ui_core::tokens::Theme::HighContrast
                    || t.theme.is_glass()
                {
                    None
                } else if t.scheme == Scheme::Light {
                    m.accent_light
                } else {
                    m.accent_dark
                },
            },
        );
    });
}

/// An egui colour from a token.
pub fn color(c: Rgb) -> Color32 {
    rgb(c)
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy_ui_core::tokens::{Theme, contrast};

    #[test]
    fn apply_registers_the_family_and_material_flags_for_every_pair() {
        for skin in Skin::all() {
            for theme in Theme::all() {
                let ctx = egui::Context::default();
                let t = Tokens::for_look(theme, false, skin);
                apply(&ctx, &t, &skin.metrics(), 1.0, false);
                // The flat overlay is the macOS skin in Dark or Light; the family is that and the glass pair.
                assert_eq!(
                    is_macos_flat(&ctx),
                    Tokens::uses_macos_flat(skin, theme),
                    "{} {}",
                    skin.id(),
                    theme.id()
                );
                assert_eq!(
                    is_macos_family(&ctx),
                    Tokens::uses_macos_glass(skin, theme) || Tokens::uses_macos_flat(skin, theme),
                    "{} {}",
                    skin.id(),
                    theme.id()
                );
                // The material is any skin in a glass theme.
                assert_eq!(is_glass_material(&ctx), theme.is_glass());
            }
        }
        // Built through the constructor, the flat look has the family's metrics and no material.
        for theme in [Theme::Dark, Theme::Light] {
            let ctx = egui::Context::default();
            let t = Tokens::macos_flat(theme);
            apply(&ctx, &t, &Skin::MacOs.metrics(), 1.0, false);
            assert!(is_macos_flat(&ctx) && is_macos_family(&ctx));
            assert!(!is_macos_glass(&ctx) && !is_glass_material(&ctx));
            assert_eq!(
                skin_metrics(&ctx).unwrap(),
                floored(&Skin::MacOs.metrics().macos_family())
            );
        }
    }

    /// The family is the glass pair and the flat look (the macOS skin in Dark or Light): both get the family's metrics (radii, control
    /// heights, font and caption sizes), and no other skin does.
    #[test]
    fn the_macos_family_is_the_glass_pair_and_the_flat_look_and_gets_the_family_metrics() {
        for skin in Skin::all() {
            for theme in Theme::all() {
                let t = Tokens::for_look(theme, false, skin);
                assert_eq!(
                    t.is_macos_family(),
                    t.macos_glass || t.macos_flat,
                    "{} {}",
                    skin.id(),
                    theme.id()
                );
                // Every macOS pair is in the family but High Contrast, which keeps its own look on every skin.
                assert_eq!(
                    t.is_macos_family(),
                    skin == Skin::MacOs && theme != Theme::HighContrast,
                    "{} {}",
                    skin.id(),
                    theme.id()
                );
            }
        }
        for theme in [Theme::Dark, Theme::Light] {
            let ctx = egui::Context::default();
            let t = Tokens::for_look(theme, false, Skin::MacOs);
            assert!(t.is_macos_family() && t.macos_flat && !t.macos_glass);
            apply(&ctx, &t, &Skin::MacOs.metrics(), 1.0, false);
            let got = skin_metrics(&ctx).unwrap();
            let want = floored(&Skin::MacOs.metrics().macos_family());
            assert_eq!(got, want, "{}", theme.id());
            assert_eq!(got.control_height, 28.0);
            assert_eq!(got.font_size_small, 11.0);
            assert!(is_macos_family(&ctx) && is_macos_flat(&ctx));
        }
    }

    #[test]
    fn apply_registers_the_glass_metrics_only_for_the_macos_glass_pair() {
        for skin in Skin::all() {
            for theme in Theme::all() {
                let ctx = egui::Context::default();
                let t = Tokens::for_look(theme, false, skin);
                apply(&ctx, &t, &skin.metrics(), 1.0, false);
                let got = skin_metrics(&ctx).unwrap();
                let want = if Tokens::uses_macos_glass(skin, theme) {
                    skin.metrics().macos_glass()
                } else if Tokens::uses_gnome_flat(skin, theme) {
                    skin.metrics().gnome_flat()
                } else if Tokens::uses_windows_fluent(skin, theme) {
                    skin.metrics().windows_fluent()
                } else if Tokens::uses_kde_flat(skin, theme) {
                    skin.metrics().kde_flat()
                } else if Tokens::uses_macos_flat(skin, theme) {
                    skin.metrics().macos_family()
                } else {
                    skin.metrics()
                };
                assert_eq!(got, want, "{} {}", skin.id(), theme.id());
                assert_eq!(dialog_radius(&ctx), want.dialog_radius);
            }
        }
        // Glass tokens given Windows metrics (never built by the window) leave the Windows set alone.
        let ctx = egui::Context::default();
        apply(
            &ctx,
            &Tokens::macos_glass(Theme::LiquidGlassDark, false),
            &Skin::Windows.metrics(),
            1.0,
            false,
        );
        assert_eq!(skin_metrics(&ctx).unwrap(), Skin::Windows.metrics());
    }

    #[test]
    fn scaled_px_follows_the_scale_with_a_floor_and_a_clamp() {
        // 0.8, 1.0, 1.6 and 3.0 (the outer limit; the default range ends at 1.6).
        for (scale, base, want) in [
            (0.8, 13.0, 10.4),
            (0.8, 11.0, 9.0),
            (1.0, 13.0, 13.0),
            (1.0, 22.0, 22.0),
            (1.6, 12.0, 19.2),
            (3.0, 12.0, 36.0),
            (9.0, 12.0, 36.0),
            (f32::NAN, 12.0, 12.0),
        ] {
            assert!(
                (scaled_px_at(base, scale) - want).abs() < 1e-4,
                "{base} px at {scale}"
            );
        }
    }

    #[test]
    fn scaled_fonts_and_lengths_read_the_registered_scale() {
        for scale in [0.8_f32, 1.0, 1.6, 3.0] {
            let ctx = egui::Context::default();
            apply(
                &ctx,
                &Tokens::for_theme(Theme::Dark, false),
                &Skin::MacOs.metrics(),
                scale,
                false,
            );
            let want = scaled_px_at(13.0, scale);
            assert_eq!(scaled_px(&ctx, 13.0), want);
            assert_eq!(scaled_font(&ctx, 13.0).size, want);
            assert_eq!(scaled_font(&ctx, 13.0).family, FontFamily::Proportional);
            assert_eq!(scaled_mono(&ctx, 13.0).size, want);
            assert_eq!(scaled_mono(&ctx, 13.0).family, FontFamily::Monospace);
            let _ = ctx.run(Default::default(), |ctx| {
                assert_eq!(scaled_semibold(ctx, 13.0).size, want);
            });
            assert!((scaled_len(&ctx, 20.0) - 20.0 * scale).abs() < 1e-4);
        }
        // A bare context has scale 1: nothing changes.
        let bare = egui::Context::default();
        assert_eq!(scaled_px(&bare, 13.0), 13.0);
        assert_eq!(scaled_len(&bare, 20.0), 20.0);
    }

    fn all() -> Vec<Tokens> {
        Theme::all()
            .into_iter()
            .map(|t| Tokens::for_theme(t, false))
            .collect()
    }

    fn rgb_of(c: Color32) -> Rgb {
        [c.r(), c.g(), c.b()]
    }

    #[test]
    fn apply_registers_the_semantic_colours_and_the_scheme() {
        for t in all() {
            let ctx = egui::Context::default();
            assert!(semantic(&ctx).is_none());
            apply(&ctx, &t, &Skin::MacOs.metrics(), 1.0, false);
            assert_eq!(semantic(&ctx), Some(Semantic::of(&t)));
            let dark = ctx.style().visuals.dark_mode;
            assert_eq!(dark, t.scheme == Scheme::Dark, "{}", t.theme.id());
            assert_eq!(ctx.style().visuals.panel_fill, rgb(t.app_bg));
        }
    }

    #[test]
    fn text_reads_on_every_surface_egui_paints_by_default() {
        for t in all() {
            let v = visuals(&t);
            let id = t.theme.id();
            for (name, w) in [
                ("noninteractive", v.widgets.noninteractive),
                ("inactive", v.widgets.inactive),
                ("hovered", v.widgets.hovered),
                ("active", v.widgets.active),
                ("open", v.widgets.open),
            ] {
                let r = contrast(rgb_of(w.fg_stroke.color), rgb_of(w.bg_fill));
                assert!(r >= 4.5, "{id} {name}: {r:.2}:1");
            }
            let weak = rgb_of(v.weak_text_color.unwrap());
            for (n, g) in [
                ("panel_fill", v.panel_fill),
                ("window_fill", v.window_fill),
                ("extreme_bg", v.extreme_bg_color),
            ] {
                assert!(contrast(weak, rgb_of(g)) >= 4.5, "{id} weak text on {n}");
            }
            let sel = contrast(t.text, rgb_of(v.selection.bg_fill));
            assert!(sel >= 4.5, "{id} selected text: {sel:.2}:1");
            let link = contrast(rgb_of(v.hyperlink_color), rgb_of(v.panel_fill));
            assert!(link >= 4.5, "{id} link on the panel: {link:.2}:1");
        }
    }

    #[test]
    fn widget_edges_are_the_control_border_and_surfaces_are_flat() {
        for t in all() {
            let v = visuals(&t);
            assert_eq!(v.widgets.inactive.bg_stroke.color, rgb(t.border));
            assert_eq!(v.window_shadow, Shadow::NONE);
            let glass = t.macos_glass || t.glass_material;
            if glass {
                // Liquid Glass only: the tooltip is a translucent capsule with a light edge and a soft shadow (spec 11.7).
                assert_eq!(v.menu_corner_radius, CornerRadius::same(13));
                assert!(v.popup_shadow.blur > 0 && v.window_fill.a() < 255);
            } else {
                assert_eq!(v.popup_shadow, Shadow::NONE);
            }
            // Solid fills: no default transparency (the glass tooltip's window fill is the one exception).
            for c in [
                v.panel_fill,
                if glass { v.panel_fill } else { v.window_fill },
                v.extreme_bg_color,
                v.faint_bg_color,
            ] {
                assert_eq!(c.a(), 255);
            }
        }
    }

    #[test]
    fn the_text_alpha_curve_is_the_one_u2_needed_in_every_theme() {
        for t in all() {
            assert_eq!(
                visuals(&t).text_alpha_from_coverage,
                AlphaFromCoverage::TwoCoverageMinusCoverageSq
            );
        }
    }

    #[test]
    fn the_type_scale_and_target_floor_are_applied() {
        let ctx = egui::Context::default();
        apply(
            &ctx,
            &Tokens::for_theme(Theme::Dark, false),
            &Skin::MacOs.metrics(),
            1.0,
            true,
        );
        let s = ctx.style();
        assert_eq!(s.text_styles[&TextStyle::Body].size, type_scale::BODY);
        assert_eq!(s.text_styles[&TextStyle::Heading].size, type_scale::TITLE);
        assert_eq!(s.text_styles[&micro_style()].size, type_scale::MICRO);
        assert_eq!(s.text_styles[&display_style()].size, type_scale::DISPLAY);
        assert_eq!(s.text_styles[&title_style()].size, type_scale::TITLE);
        assert_eq!(s.text_styles[&heading_style()].size, type_scale::HEADING);
        assert_eq!(s.spacing.interact_size, Vec2::splat(MIN_TARGET));
        assert_eq!(s.animation_time, 0.0);
        apply(
            &ctx,
            &Tokens::for_theme(Theme::Dark, false),
            &Skin::MacOs.metrics(),
            1.0,
            false,
        );
        assert!(ctx.style().animation_time > 0.0);
    }

    #[test]
    fn the_semibold_family_draws_after_install() {
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        // Fonts take effect on the next pass.
        let _ = ctx.run(Default::default(), |_| {});
        let ok = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let g = ui.painter().layout_no_wrap(
                    "Agents".into(),
                    FontId::new(type_scale::BODY, semibold_family()),
                    Color32::WHITE,
                );
                assert!(g.size().x > 10.0);
            });
        });
        drop(ok);
        assert!(ctx.fonts(|f| f.families().contains(&semibold_family())));
    }

    // The weight tier: the title and heading styles use the semibold family, and the fonts the widgets ask for follow them.
    #[test]
    fn the_title_and_heading_styles_are_semibold() {
        let ctx = egui::Context::default();
        apply(
            &ctx,
            &Tokens::for_theme(Theme::Dark, false),
            &Skin::MacOs.metrics(),
            1.0,
            true,
        );
        let s = ctx.style();
        assert_eq!(s.text_styles[&title_style()].family, semibold_family());
        assert_eq!(s.text_styles[&heading_style()].family, semibold_family());
        assert_eq!(
            s.text_styles[&TextStyle::Body].family,
            FontFamily::Proportional
        );
        // Before `install_fonts` a widget falls back to the regular face; after it, the helpers return the semibold one.
        let _ = ctx.run(Default::default(), |_| {});
        assert_eq!(title_font(&ctx).family, FontFamily::Proportional);
        install_fonts(&ctx);
        let _ = ctx.run(Default::default(), |_| {});
        assert_eq!(title_font(&ctx).family, semibold_family());
        assert_eq!(title_font(&ctx).size, type_scale::TITLE);
        assert_eq!(heading_font(&ctx).family, semibold_family());
        assert_eq!(heading_font(&ctx).size, type_scale::HEADING);
    }

    #[test]
    fn reduced_motion_reads_the_environment() {
        // The variable is process-wide, so one test sets and unsets it in order.
        // SAFETY: no other test in this crate reads or writes this variable.
        unsafe {
            std::env::remove_var("BEVY_UI_REDUCED_MOTION");
            assert_eq!(Motion::from_env(), Motion::FULL);
            std::env::set_var("BEVY_UI_REDUCED_MOTION", "1");
            assert_eq!(Motion::from_env(), Motion::REDUCED);
            std::env::set_var("BEVY_UI_REDUCED_MOTION", "0");
            assert_eq!(Motion::from_env(), Motion::FULL);
            std::env::set_var("BEVY_UI_REDUCED_MOTION", "");
            assert_eq!(Motion::from_env(), Motion::FULL);
            std::env::remove_var("BEVY_UI_REDUCED_MOTION");
        }
    }

    // ---- skin by theme (U8 S2) ----

    fn widget_fills(v: &egui::Visuals) -> Vec<Color32> {
        let w = &v.widgets;
        let mut c = vec![
            v.panel_fill,
            v.window_fill,
            v.extreme_bg_color,
            v.faint_bg_color,
            v.code_bg_color,
            v.selection.bg_fill,
        ];
        c.extend(v.text_edit_bg_color);
        for s in [
            &w.noninteractive,
            &w.inactive,
            &w.hovered,
            &w.active,
            &w.open,
        ] {
            c.extend([s.bg_fill, s.weak_bg_fill, s.bg_stroke.color]);
        }
        c
    }

    #[test]
    fn every_skin_by_theme_keeps_the_target_floor_at_every_text_scale() {
        for skin in Skin::all() {
            for t in all() {
                for k in [ABS_MIN_UI_TEXT_SCALE, 1.0, 1.25, ABS_MAX_UI_TEXT_SCALE] {
                    let ctx = egui::Context::default();
                    apply(&ctx, &t, &skin.metrics(), k, false);
                    let s = ctx.style();
                    let id = format!("{} {} x{k}", skin.id(), t.theme.id());
                    assert!(s.spacing.interact_size.x >= MIN_TARGET, "{id}");
                    assert!(s.spacing.interact_size.y >= MIN_TARGET, "{id}");
                    // The control grows with the text, from the skin's own height.
                    let want = (skin.metrics().control_height * k).max(MIN_TARGET);
                    assert_eq!(s.spacing.interact_size.y, want, "{id}");
                }
            }
        }
    }

    #[test]
    fn every_skin_by_theme_has_readable_text_sizes_in_order() {
        for skin in Skin::all() {
            for t in all() {
                for k in [ABS_MIN_UI_TEXT_SCALE, 1.0, ABS_MAX_UI_TEXT_SCALE] {
                    let ctx = egui::Context::default();
                    apply(&ctx, &t, &skin.metrics(), k, false);
                    let s = ctx.style();
                    let id = format!("{} {} x{k}", skin.id(), t.theme.id());
                    let z = TypeSizes::of(&skin.metrics(), k);
                    for (name, px) in [
                        ("micro", z.micro),
                        ("caption", z.caption),
                        ("body", z.body),
                        ("title", z.title),
                        ("heading", z.heading),
                        ("display", z.display),
                    ] {
                        assert!((MIN_TEXT_PX..=96.0).contains(&px), "{id} {name}: {px}");
                    }
                    assert!(z.micro <= z.caption && z.caption <= z.body, "{id}");
                    assert!(z.body <= z.title && z.title <= z.heading, "{id}");
                    assert!(z.heading <= z.display, "{id}");
                    // What egui holds is what the pure function says.
                    assert_eq!(s.text_styles[&TextStyle::Body].size, z.body, "{id}");
                    assert_eq!(s.text_styles[&TextStyle::Small].size, z.caption, "{id}");
                    assert_eq!(s.text_styles[&heading_style()].size, z.heading, "{id}");
                    assert_eq!(s.text_styles[&display_style()].size, z.display, "{id}");
                }
            }
        }
    }

    #[test]
    fn non_glass_themes_have_no_alpha_gradient_or_shadow_in_any_skin() {
        for skin in Skin::all() {
            for theme in Theme::all() {
                if theme.is_glass() {
                    continue;
                }
                let t = Tokens::for_theme(theme, true);
                let ctx = egui::Context::default();
                apply(&ctx, &t, &skin.metrics(), 1.0, false);
                let v = ctx.style().visuals.clone();
                let id = format!("{} {}", skin.id(), theme.id());
                for c in widget_fills(&v) {
                    assert_eq!(c.a(), 255, "{id}: a fill is translucent");
                }
                assert_eq!(v.window_shadow, Shadow::NONE, "{id}");
                assert_eq!(v.popup_shadow, Shadow::NONE, "{id}");
                assert!(!v.striped, "{id}");
            }
        }
    }

    #[test]
    fn colours_do_not_depend_on_the_skin() {
        for t in all() {
            let base = visuals_for(&t, &Skin::MacOs.metrics());
            for skin in Skin::all() {
                let v = visuals_for(&t, &skin.metrics());
                assert_eq!(widget_fills(&v), widget_fills(&base), "{}", skin.id());
                assert_eq!(v.selection.bg_fill, base.selection.bg_fill);
                assert_eq!(v.hyperlink_color, base.hyperlink_color);
                assert_eq!(v.weak_text_color, base.weak_text_color);
            }
        }
    }

    #[test]
    fn the_skin_sets_radii_spacing_ring_and_scrollbar() {
        let t = Tokens::for_theme(Theme::Dark, false);
        for skin in Skin::all() {
            let m = skin.metrics();
            let ctx = egui::Context::default();
            apply(&ctx, &t, &m, 1.0, false);
            let s = ctx.style();
            let id = skin.id();
            let c = CornerRadius::same(m.radius_control as u8);
            assert_eq!(s.visuals.widgets.inactive.corner_radius, c, "{id}");
            assert_eq!(s.visuals.menu_corner_radius, c, "{id}");
            assert_eq!(
                s.visuals.window_corner_radius,
                CornerRadius::same(m.radius_surface as u8),
                "{id}"
            );
            assert_eq!(s.visuals.selection.stroke.width, m.focus_ring_width, "{id}");
            assert_eq!(s.spacing.scroll.bar_width, m.scrollbar_width, "{id}");
            assert_eq!(s.spacing.item_spacing.x, m.gap, "{id}");
            assert_eq!(s.spacing.button_padding.x, m.pad_control_x, "{id}");
            assert_eq!(s.spacing.window_margin, Margin::same(m.pad_surface as i8));
            assert_eq!(skin_metrics(&ctx), Some(m), "{id}");
            assert_eq!(text_scale(&ctx), 1.0);
        }
        // Three skins, three different looks.
        let radii: Vec<u8> = Skin::all()
            .iter()
            .map(|s| {
                visuals_for(&t, &s.metrics())
                    .widgets
                    .inactive
                    .corner_radius
                    .nw
            })
            .collect();
        assert!(radii[0] != radii[1] && radii[1] != radii[2], "{radii:?}");
    }

    #[test]
    fn the_text_scale_scales_text_and_nothing_else_about_the_window() {
        let t = Tokens::for_theme(Theme::Dark, false);
        let m = Skin::Windows.metrics();
        let ctx = egui::Context::default();
        let _ = ctx.run(Default::default(), |_| {});
        let zoom = ctx.zoom_factor();
        apply(&ctx, &t, &m, 1.5, false);
        let s = ctx.style();
        assert_eq!(s.text_styles[&TextStyle::Body].size, m.font_size_base * 1.5);
        assert_eq!(
            s.text_styles[&TextStyle::Small].size,
            m.font_size_small * 1.5
        );
        assert_eq!(text_scale(&ctx), 1.5);
        // The window's interface scale is the zoom factor's business; the text scale leaves it alone.
        assert_eq!(ctx.zoom_factor(), zoom);
        // Out of range and not-a-number scales are held to the settings range.
        apply(&ctx, &t, &m, 9.0, false);
        assert_eq!(text_scale(&ctx), ABS_MAX_UI_TEXT_SCALE);
        apply(&ctx, &t, &m, f32::NAN, false);
        assert_eq!(text_scale(&ctx), 1.0);
        // The widgets read the same sizes through `sizes`.
        apply(&ctx, &t, &m, 1.25, false);
        assert_eq!(sizes(&ctx).body, m.font_size_base * 1.25);
        assert_eq!(title_font(&ctx).size, sizes(&ctx).title);
    }

    #[test]
    fn the_standard_focus_ring_takes_the_skin_width_and_the_small_one_does_not() {
        use crate::button::ring_metrics_in;
        let t = Tokens::for_theme(Theme::Dark, false);
        let ctx = egui::Context::default();
        // Before `apply` the kit's own ring.
        assert_eq!(ring_metrics_in(&ctx, Vec2::new(80.0, 32.0)), (2.0, 1.0));
        for skin in Skin::all() {
            apply(&ctx, &t, &skin.metrics(), 1.0, false);
            let want = skin.metrics().focus_ring_width;
            assert_eq!(ring_metrics_in(&ctx, Vec2::new(80.0, 32.0)), (want, 1.0));
            assert_eq!(ring_metrics_in(&ctx, Vec2::new(16.0, 16.0)), (1.5, 0.0));
        }
    }

    #[test]
    fn each_skin_has_a_bundled_face_that_lays_out_text() {
        for skin in Skin::all() {
            let (name, bytes) = bundled_face(skin);
            assert!(is_single_font(bytes), "{name} is not a single font file");
            let ctx = egui::Context::default();
            install_skin_fonts(&ctx, skin);
            let _ = ctx.run(Default::default(), |_| {});
            let w = ctx.run(Default::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let g = ui.painter().layout_no_wrap(
                        "Agents and sessions".into(),
                        FontId::proportional(13.0),
                        Color32::WHITE,
                    );
                    assert!(g.size().x > 60.0, "{name}");
                });
            });
            drop(w);
            for fam in [
                semibold_family(),
                jetbrains_mono_family(),
                cascadia_code_family(),
            ] {
                assert!(ctx.fonts(|f| f.families().contains(&fam)), "{fam:?}");
            }
        }
    }

    #[test]
    fn the_windows_skin_has_its_own_semibold_and_the_others_use_lato() {
        let win = font_definitions(Skin::Windows, None);
        let mac = font_definitions(Skin::MacOs, None);
        let sb = |f: &FontDefinitions| f.font_data[SEMIBOLD].font.len();
        assert_eq!(sb(&win), SELAWIK_SEMIBOLD_FONT.len());
        assert_eq!(sb(&mac), SEMIBOLD_FONT.len());
        assert_eq!(
            font_definitions(Skin::Gnome, None).font_data[SEMIBOLD]
                .font
                .len(),
            SEMIBOLD_FONT.len()
        );
    }

    #[test]
    fn the_macos_glass_pair_has_one_family_with_inter_semibold() {
        let glass = font_definitions_in(Skin::MacOs, None, true);
        assert_eq!(
            glass.families[&semibold_family()][0],
            INTER_SEMIBOLD,
            "the semibold family starts with Inter SemiBold"
        );
        assert_eq!(
            glass.font_data[INTER_SEMIBOLD].font.len(),
            INTER_SEMIBOLD_FONT.len()
        );
        assert!(
            !glass.font_data.contains_key(SEMIBOLD),
            "no Lato in the glass pair"
        );
        // The regular face is Inter too (the skin's bundled face).
        assert_eq!(bundled_face(Skin::MacOs).0, "Inter");
        assert_eq!(
            glass.families[&FontFamily::Proportional][0],
            SKIN_FACE,
            "the proportional chain starts with the skin face"
        );
        // Every other pair is as before: the flag changes nothing for Windows and GNOME, and macOS without it keeps Lato.
        for skin in Skin::all() {
            let plain = font_definitions(skin, None);
            let flagged = font_definitions_in(skin, None, false);
            assert_eq!(plain.families, flagged.families);
            assert_eq!(plain.families[&semibold_family()][0], SEMIBOLD);
        }
        // The Windows skin with the flag keys its semibold Selawik Semibold (no Inter, no Lato there).
        assert_eq!(
            font_definitions_in(Skin::Windows, None, true).families[&semibold_family()][0],
            SELAWIK_SEMIBOLD,
        );
        // Inter SemiBold is a real static TrueType face, not the variable file.
        assert!(is_single_font(INTER_SEMIBOLD_FONT));
        assert_ne!(INTER_SEMIBOLD_FONT.len(), INTER_FONT.len());
    }

    #[test]
    fn the_glass_pair_draws_no_12_px_text_and_other_pairs_keep_it() {
        for skin in Skin::all() {
            for theme in Theme::all() {
                let ctx = egui::Context::default();
                apply(
                    &ctx,
                    &Tokens::for_look(theme, false, skin),
                    &skin.metrics(),
                    1.0,
                    false,
                );
                // The glass pair and the flat look share the macOS caption scale.
                let glass =
                    Tokens::uses_macos_glass(skin, theme) || Tokens::uses_macos_flat(skin, theme);
                let want12 = if glass {
                    11.0
                } else if Tokens::uses_gnome_flat(skin, theme) {
                    14.0
                } else if Tokens::uses_kde_flat(skin, theme) {
                    12.0
                } else {
                    scaled_px_at(12.0, 1.0)
                };
                let fluent = Tokens::uses_windows_fluent(skin, theme);
                assert_eq!(
                    scaled_px(&ctx, 12.0),
                    want12,
                    "{} {} at 12",
                    skin.id(),
                    theme.id()
                );
                let flat = Tokens::uses_gnome_flat(skin, theme);
                assert_eq!(
                    scaled_px(&ctx, 13.0),
                    if flat {
                        15.0
                    } else if fluent {
                        14.0
                    } else if Tokens::uses_kde_flat(skin, theme) {
                        13.0
                    } else {
                        13.0
                    },
                    "{} {} at 13",
                    skin.id(),
                    theme.id()
                );
                if glass {
                    let z = sizes(&ctx);
                    assert_eq!((z.title, z.body, z.caption), (13.0, 13.0, 11.0));
                    assert_eq!(text_px(&ctx, type_scale::CAPTION), 11.0);
                    assert_eq!(text_px(&ctx, type_scale::TITLE), 13.0);
                }
            }
        }
    }

    #[test]
    fn the_gnome_flat_pair_has_one_family_with_inter_semibold() {
        let flat = font_definitions_in(Skin::Gnome, None, true);
        assert_eq!(flat.families[&semibold_family()][0], INTER_SEMIBOLD);
        assert_eq!(
            flat.font_data[INTER_SEMIBOLD].font.len(),
            INTER_SEMIBOLD_FONT.len()
        );
        assert!(
            !flat.font_data.contains_key(SEMIBOLD),
            "no Lato in the pair"
        );
        assert_eq!(
            flat.families[&FontFamily::Proportional][0],
            SKIN_FACE,
            "the proportional chain starts with the skin face (Adwaita Sans)"
        );
        assert_eq!(bundled_face(Skin::Gnome).0, "Adwaita Sans");
        // Without the flag GNOME keeps Lato Semibold, as before.
        let plain = font_definitions_in(Skin::Gnome, None, false);
        assert_eq!(plain.families[&semibold_family()][0], SEMIBOLD);
        assert!(plain.font_data.contains_key(SEMIBOLD));
    }

    #[test]
    fn the_gnome_flat_pair_has_the_g2_type_scale_and_ring() {
        for theme in [Theme::Dark, Theme::Light] {
            let ctx = egui::Context::default();
            let t = Tokens::for_look(theme, false, Skin::Gnome);
            apply(&ctx, &t, &Skin::Gnome.metrics(), 1.0, false);
            assert!(is_gnome_flat(&ctx) && !is_macos_glass(&ctx));
            // 15 body, 14 secondary, 15 title, micro 12: no 11 or 13 px size at scale 1.
            let z = sizes(&ctx);
            assert_eq!(
                (z.body, z.caption, z.title, z.micro),
                (15.0, 14.0, 15.0, 12.0)
            );
            for step in type_scale::ALL {
                let px = text_px(&ctx, step);
                assert!(px != 11.0 && px != 13.0, "step {step} is {px}");
                let px = scaled_px(&ctx, step);
                assert!(px != 11.0 && px != 13.0, "scaled step {step} is {px}");
            }
            assert_eq!(
                (
                    scaled_px(&ctx, 11.0),
                    scaled_px(&ctx, 12.0),
                    scaled_px(&ctx, 13.0)
                ),
                (12.0, 14.0, 15.0)
            );
            // Every egui text style is one of 12, 14, 15, 18 or 22 px.
            let ok = [12.0, 14.0, 15.0, 20.0, 24.0];
            for (style, font) in ctx.style().text_styles.iter() {
                if matches!(style, TextStyle::Monospace) {
                    continue;
                }
                assert!(ok.contains(&font.size), "{style:?} is {}", font.size);
            }
            // The ring: 2 px at alpha 1 (255), drawn 2 px inside the edge.
            let m = skin_metrics(&ctx).unwrap();
            assert_eq!(
                (m.focus_ring_width, m.focus_ring_alpha, m.focus_ring_gap),
                (2.0, 1.0, -2.0)
            );
            assert_eq!(
                (m.control_draw_height, m.radius_window, m.grid),
                (34.0, 12.0, 8.0)
            );
        }
        // The text scale scales the pair's sizes, and the floor holds.
        let ctx = egui::Context::default();
        apply(
            &ctx,
            &Tokens::for_look(Theme::Dark, false, Skin::Gnome),
            &Skin::Gnome.metrics(),
            1.3,
            false,
        );
        assert!((sizes(&ctx).body - 19.5).abs() < 0.01);
        // GNOME in another theme is unchanged.
        let ctx = egui::Context::default();
        apply(
            &ctx,
            &Tokens::for_look(Theme::HighContrast, false, Skin::Gnome),
            &Skin::Gnome.metrics(),
            1.0,
            false,
        );
        assert!(!is_gnome_flat(&ctx));
        assert_eq!(scaled_px(&ctx, 13.0), 13.0);
        assert_eq!(skin_metrics(&ctx).unwrap(), Skin::Gnome.metrics());
    }

    #[test]
    fn the_windows_fluent_pair_has_one_family_in_selawik() {
        let flat = font_definitions_in(Skin::Windows, None, true);
        assert_eq!(flat.families[&semibold_family()][0], SELAWIK_SEMIBOLD);
        assert_eq!(
            flat.font_data[SELAWIK_SEMIBOLD].font.len(),
            SELAWIK_SEMIBOLD_FONT.len()
        );
        assert!(
            !flat.font_data.contains_key(SEMIBOLD),
            "no Lato in the pair"
        );
        assert!(
            !flat.font_data.contains_key(INTER_SEMIBOLD),
            "no Inter in the pair"
        );
        assert_eq!(flat.families[&FontFamily::Proportional][0], SKIN_FACE);
        assert_eq!(flat.font_data[SKIN_FACE].font.len(), SELAWIK_FONT.len());
        assert_eq!(bundled_face(Skin::Windows).0, "Selawik");
        // Without the flag the Windows skin is as it was (the same Selawik Semibold file under the old key).
        let plain = font_definitions_in(Skin::Windows, None, false);
        assert_eq!(plain.families[&semibold_family()][0], SEMIBOLD);
        assert_eq!(
            plain.font_data[SEMIBOLD].font.len(),
            SELAWIK_SEMIBOLD_FONT.len()
        );
        // The ctx reports the face's key for the dump.
        let ctx = egui::Context::default();
        install_look_fonts(&ctx, Skin::Windows, true);
        let _ = ctx.run(Default::default(), |_| {});
        assert_eq!(semibold_face(&ctx).as_deref(), Some(SELAWIK_SEMIBOLD));
    }

    #[test]
    fn the_windows_fluent_pair_has_the_g3_type_scale_and_ring() {
        for theme in [Theme::Dark, Theme::Light] {
            let ctx = egui::Context::default();
            let t = Tokens::for_look(theme, false, Skin::Windows);
            apply(&ctx, &t, &Skin::Windows.metrics(), 1.0, false);
            assert!(is_windows_fluent(&ctx) && !is_macos_glass(&ctx) && !is_gnome_flat(&ctx));
            // 14 body and strong body, 12 caption and micro, 20 subtitle, 28 page title: no 11, 13 or 15 px size at scale 1.
            let z = sizes(&ctx);
            assert_eq!(
                (z.body, z.caption, z.title, z.micro, z.heading, z.display),
                (14.0, 12.0, 14.0, 12.0, 20.0, 28.0)
            );
            for step in type_scale::ALL {
                let px = text_px(&ctx, step);
                assert!(![11.0, 13.0, 15.0].contains(&px), "step {step} is {px}");
                let px = scaled_px(&ctx, step);
                assert!(
                    ![11.0, 13.0, 15.0].contains(&px),
                    "scaled step {step} is {px}"
                );
            }
            assert_eq!(
                (
                    scaled_px(&ctx, 11.0),
                    scaled_px(&ctx, 12.0),
                    scaled_px(&ctx, 13.0),
                    scaled_px(&ctx, 15.0),
                    scaled_px(&ctx, 18.0),
                    scaled_px(&ctx, 22.0),
                ),
                (12.0, 12.0, 14.0, 14.0, 20.0, 28.0)
            );
            let ok = [12.0, 14.0, 20.0, 28.0];
            for (style, font) in ctx.style().text_styles.iter() {
                if matches!(style, TextStyle::Monospace) {
                    continue;
                }
                assert!(ok.contains(&font.size), "{style:?} is {}", font.size);
            }
            // The ring (2.6): 2 px at alpha 1, flush (gap 0), with a 1 px inner line.
            let m = skin_metrics(&ctx).unwrap();
            assert_eq!(
                (
                    m.focus_ring_width,
                    m.focus_ring_alpha,
                    m.focus_ring_gap,
                    m.focus_ring_inner
                ),
                (2.0, 1.0, 0.0, 1.0)
            );
            assert_eq!(
                (m.control_draw_height, m.row_height_sidebar, m.radius_window),
                (32.0, 36.0, 8.0)
            );
            let spec = crate::button::ring_spec_in(&ctx, egui::vec2(120.0, 32.0));
            assert_eq!(
                (spec.w, spec.gap, spec.alpha, spec.inner),
                (2.0, 0.0, 1.0, 1.0)
            );
            assert_eq!(spec.reach(), 3.0);
        }
        // The text scale scales the pair's sizes.
        let ctx = egui::Context::default();
        apply(
            &ctx,
            &Tokens::for_look(Theme::Dark, false, Skin::Windows),
            &Skin::Windows.metrics(),
            1.3,
            false,
        );
        assert!((sizes(&ctx).body - 18.2).abs() < 0.01);
        assert!((scaled_px(&ctx, 13.0) - 18.2).abs() < 0.01);
        // Windows in another theme is unchanged.
        let ctx = egui::Context::default();
        apply(
            &ctx,
            &Tokens::for_look(Theme::HighContrast, false, Skin::Windows),
            &Skin::Windows.metrics(),
            1.0,
            false,
        );
        assert!(!is_windows_fluent(&ctx));
        assert_eq!(scaled_px(&ctx, 13.0), 13.0);
        assert_eq!(skin_metrics(&ctx).unwrap(), Skin::Windows.metrics());
    }

    #[test]
    fn the_kde_flat_pair_has_one_family_in_noto_sans() {
        let flat = font_definitions_in(Skin::Kde, None, true);
        // The semibold family starts with Noto Sans Bold, keyed `noto-bold`: no Lato and no Inter in the pair.
        assert_eq!(flat.families[&semibold_family()][0], NOTO_BOLD);
        assert_eq!(flat.font_data[NOTO_BOLD].font.len(), NOTO_BOLD_FONT.len());
        assert!(
            !flat.font_data.contains_key(SEMIBOLD),
            "no Lato in the pair"
        );
        assert!(
            !flat.font_data.contains_key(INTER_SEMIBOLD),
            "no Inter in the pair"
        );
        assert!(!flat.font_data.contains_key(SELAWIK_SEMIBOLD));
        assert_eq!(flat.families[&FontFamily::Proportional][0], SKIN_FACE);
        assert_eq!(flat.font_data[SKIN_FACE].font.len(), NOTO_FONT.len());
        assert_eq!(bundled_face(Skin::Kde).0, "Noto Sans");
        assert!(is_single_font(NOTO_FONT) && is_single_font(NOTO_BOLD_FONT));
        assert_ne!(NOTO_FONT.len(), NOTO_BOLD_FONT.len());
        // The other skins do not get it: GNOME keeps Adwaita Sans and Inter SemiBold, Windows Selawik.
        for skin in [Skin::MacOs, Skin::Gnome, Skin::Windows] {
            let d = font_definitions_in(skin, None, true);
            assert!(!d.font_data.contains_key(NOTO_BOLD), "{skin:?}");
        }
        assert_eq!(bundled_face(Skin::Gnome).0, "Adwaita Sans");
        // Without the flag KDE keeps Lato Semibold and Adwaita Sans (the look of the themes the overlay does not cover, so the gate
        // holds for KDE in High contrast and the glass themes).
        let plain = font_definitions_in(Skin::Kde, None, false);
        assert_eq!(plain.families[&semibold_family()][0], SEMIBOLD);
        assert!(!plain.font_data.contains_key(NOTO_BOLD));
        assert_eq!(plain.font_data[SKIN_FACE].font.len(), ADWAITA_FONT.len());
        // The ctx reports the face's key for the dump.
        let ctx = egui::Context::default();
        install_look_fonts(&ctx, Skin::Kde, true);
        let _ = ctx.run(Default::default(), |_| {});
        assert_eq!(semibold_face(&ctx).as_deref(), Some(NOTO_BOLD));
    }

    #[test]
    fn the_kde_flat_pair_has_the_g4_type_scale_and_ring() {
        for theme in [Theme::Dark, Theme::Light] {
            let ctx = egui::Context::default();
            let t = Tokens::for_look(theme, false, Skin::Kde);
            apply(&ctx, &t, &Skin::Kde.metrics(), 1.0, false);
            assert!(
                is_kde_flat(&ctx)
                    && !is_macos_glass(&ctx)
                    && !is_gnome_flat(&ctx)
                    && !is_windows_fluent(&ctx)
            );
            // 13 body and title, 12 secondary and micro, 18 page title, 22 display: no 11, 14 or 15 px size at scale 1.
            let z = sizes(&ctx);
            assert_eq!(
                (z.body, z.caption, z.title, z.micro, z.heading, z.display),
                (13.0, 12.0, 13.0, 12.0, 18.0, 22.0)
            );
            for step in type_scale::ALL {
                let px = text_px(&ctx, step);
                assert!(![11.0, 14.0, 15.0].contains(&px), "step {step} is {px}");
                let px = scaled_px(&ctx, step);
                assert!(
                    ![11.0, 14.0, 15.0].contains(&px),
                    "scaled step {step} is {px}"
                );
            }
            assert_eq!(
                (
                    scaled_px(&ctx, 11.0),
                    scaled_px(&ctx, 12.0),
                    scaled_px(&ctx, 13.0),
                    scaled_px(&ctx, 15.0),
                    scaled_px(&ctx, 18.0),
                    scaled_px(&ctx, 22.0),
                ),
                (12.0, 12.0, 13.0, 13.0, 18.0, 22.0)
            );
            let ok = [12.0, 13.0, 18.0, 22.0];
            for (style, font) in ctx.style().text_styles.iter() {
                if matches!(style, TextStyle::Monospace) {
                    continue;
                }
                assert!(ok.contains(&font.size), "{style:?} is {}", font.size);
            }
            // The ring: 2 px at alpha 1 (255), drawn 2 px inside the edge, 30 px controls.
            let m = skin_metrics(&ctx).unwrap();
            assert_eq!(
                (m.focus_ring_width, m.focus_ring_alpha, m.focus_ring_gap),
                (2.0, 1.0, -2.0)
            );
            assert_eq!(
                (
                    m.control_draw_height,
                    m.control_height,
                    m.row_height_sidebar,
                    m.radius_window,
                    m.grid
                ),
                (30.0, 30.0, 28.0, 6.0, 6.0)
            );
            let spec = crate::button::ring_spec_in(&ctx, egui::vec2(120.0, 30.0));
            assert_eq!((spec.w, spec.alpha), (2.0, 1.0));
            assert_eq!(skin_accent_in(&ctx), Some(bevy_ui_core::skin::KDE_ACCENT));
        }
        // The text scale scales the pair's sizes.
        let ctx = egui::Context::default();
        apply(
            &ctx,
            &Tokens::for_look(Theme::Dark, false, Skin::Kde),
            &Skin::Kde.metrics(),
            1.5,
            false,
        );
        assert!((sizes(&ctx).body - 19.5).abs() < 0.01);
        assert!((scaled_px(&ctx, 13.0) - 19.5).abs() < 0.01);
        // KDE in another theme is unchanged.
        let ctx = egui::Context::default();
        apply(
            &ctx,
            &Tokens::for_look(Theme::HighContrast, false, Skin::Kde),
            &Skin::Kde.metrics(),
            1.0,
            false,
        );
        assert!(!is_kde_flat(&ctx));
        assert_eq!(scaled_px(&ctx, 13.0), 13.0);
        assert_eq!(skin_metrics(&ctx).unwrap(), Skin::Kde.metrics());
    }

    #[test]
    fn the_painted_text_runs_name_the_family_and_the_size() {
        let ctx = egui::Context::default();
        install_look_fonts(&ctx, Skin::MacOs, true);
        let _ = ctx.run(Default::default(), |_| {});
        assert_eq!(semibold_face(&ctx).as_deref(), Some(INTER_SEMIBOLD));
        let _ = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.label(egui::RichText::new("one").font(FontId::proportional(11.0)));
                ui.label(egui::RichText::new("two").font(FontId::proportional(11.0)));
                ui.label(egui::RichText::new("three").font(FontId::new(13.0, semibold_family())));
            });
            let runs = painted_text_runs(ctx);
            let count = |f: &str, px: &str| runs.get(&(f.to_string(), px.to_string())).copied();
            assert!(count("proportional", "11") >= Some(2));
            assert!(count("semibold", "13") >= Some(1));
            assert!(count("proportional", "11") > count("semibold", "13"));
            assert_eq!(count("proportional", "12"), None);
        });
    }

    #[test]
    fn a_system_face_goes_first_and_is_read_only_on_its_own_os() {
        let with = font_definitions(Skin::MacOs, Some(INTER_FONT.to_vec()));
        let chain = &with.families[&FontFamily::Proportional];
        assert_eq!(chain[0], SYSTEM_FACE);
        assert_eq!(chain[1], SKIN_FACE);
        let without = font_definitions(Skin::MacOs, None);
        assert_eq!(without.families[&FontFamily::Proportional][0], SKIN_FACE);
        // Only the skin of the OS this binary runs on reads a system face; GNOME never does.
        assert!(system_face_paths(Skin::Gnome).is_empty());
        for skin in Skin::all() {
            if skin != Skin::host() {
                assert!(system_face_paths(skin).is_empty(), "{}", skin.id());
                assert!(read_system_face(skin).is_none(), "{}", skin.id());
            }
        }
        // A collection and junk are not taken as a face.
        assert!(!is_single_font(b"ttcf\0\0\0\0"));
        assert!(!is_single_font(b""));
        assert!(is_single_font(INTER_FONT));
    }

    #[test]
    fn the_bundled_faces_stay_under_the_size_budget() {
        let total: usize = bundled_faces().iter().map(|(_, n)| n).sum();
        assert!(total < 6 * 1024 * 1024, "{total} bytes bundled");
    }

    // ---- Unit C: resolved metrics, user accent, font plan, floors ----

    const CORAL: Rgb = [0xff, 0x6b, 0x57];

    fn user_look(skin: Skin, theme: Theme) -> Tokens {
        let mut t = Tokens::for_look(theme, false, skin);
        t.accent = CORAL;
        t.accent_to = CORAL;
        t.on_accent = crate::button::ink_on(CORAL);
        t
    }

    #[test]
    fn user_accent_wins_over_the_windows_and_gnome_skin_accent() {
        use crate::button::{Kind, State, look_in};
        for skin in [Skin::Windows, Skin::Gnome] {
            for theme in [Theme::Dark, Theme::Light] {
                let t = user_look(skin, theme);
                let on = egui::Context::default();
                apply_with(
                    &on,
                    &t,
                    &skin.metrics(),
                    1.0,
                    true,
                    ApplyOptions {
                        user_accent: true,
                        ..Default::default()
                    },
                );
                assert_eq!(skin_accent_in(&on), None, "{skin:?} {theme:?}");
                assert_eq!(accent_in(&on, &t), CORAL);
                assert_eq!(
                    look_in(&on, &t, Kind::Primary, State::Rest).fill,
                    Some(CORAL),
                    "Primary fill follows the user accent"
                );
                let v = visuals_for(&t, &skin.metrics());
                assert_eq!(v.selection.stroke.color, rgb(CORAL), "ring");
                assert_eq!(v.selection.bg_fill, rgb(selection_fill(&t)), "tint");
                assert_eq!(selection_fill(&t), lerp(t.panel_top, CORAL, 0.28));

                // Without the flag the skin accent still beats the token's.
                let off = egui::Context::default();
                apply(&off, &t, &skin.metrics(), 1.0, true);
                assert!(skin_accent_in(&off).is_some());
                assert_ne!(accent_in(&off, &t), CORAL);
            }
        }
    }

    #[test]
    fn default_options_change_nothing() {
        for skin in Skin::all() {
            for theme in Theme::all() {
                let t = Tokens::for_look(theme, false, skin);
                let a = egui::Context::default();
                let b = egui::Context::default();
                apply(&a, &t, &skin.metrics(), 1.2, false);
                apply_with(&b, &t, &skin.metrics(), 1.2, false, ApplyOptions::default());
                let (va, vb) = (a.style().visuals.clone(), b.style().visuals.clone());
                assert_eq!(format!("{va:?}"), format!("{vb:?}"));
                assert_eq!(skin_metrics(&a), skin_metrics(&b));
                assert_eq!(skin_accent_in(&a), skin_accent_in(&b));
                assert_eq!(floored(&skin.metrics()), skin.metrics());
            }
        }
    }

    #[test]
    fn skipping_the_glass_overlay_keeps_the_callers_metrics() {
        let t = Tokens::for_look(Theme::LiquidGlassDark, false, Skin::MacOs);
        assert!(t.macos_glass);
        let mut m = Skin::MacOs.metrics().macos_glass();
        m.radius_surface = 11.0;
        let ctx = egui::Context::default();
        apply_with(
            &ctx,
            &t,
            &m,
            1.0,
            true,
            ApplyOptions {
                skip_glass_overlay: true,
                ..Default::default()
            },
        );
        assert_eq!(skin_metrics(&ctx).unwrap().radius_surface, 11.0);
        assert!(is_macos_glass(&ctx));
        // With the overlay left on, the glass value replaces the caller's.
        let ctx = egui::Context::default();
        apply(&ctx, &t, &m, 1.0, true);
        assert_ne!(skin_metrics(&ctx).unwrap().radius_surface, 11.0);
    }

    #[test]
    fn sizes_below_the_floor_are_clamped() {
        let mut m = Skin::Gnome.metrics();
        m.font_size_small = 4.0;
        m.font_size_base = 6.0;
        m.font_size_title = f32::NAN;
        m.title_font_size = 1.0;
        m.focus_ring_width = 0.5;
        m.focus_ring_alpha = 0.1;
        let t = Tokens::for_look(Theme::HighContrast, false, Skin::Gnome);
        let ctx = egui::Context::default();
        apply_with(&ctx, &t, &m, 1.0, true, ApplyOptions::default());
        let got = skin_metrics(&ctx).unwrap();
        assert_eq!(got.font_size_small, MIN_TEXT_PX);
        assert_eq!(got.font_size_base, MIN_TEXT_PX);
        assert_eq!(got.font_size_title, MIN_TEXT_PX);
        assert_eq!(got.title_font_size, MIN_TEXT_PX);
        assert_eq!(got.focus_ring_width, MIN_RING_WIDTH);
        assert_eq!(got.focus_ring_alpha, MIN_RING_ALPHA);
        let z = sizes(&ctx);
        for px in [z.micro, z.caption, z.body, z.title] {
            assert!(px >= MIN_TEXT_PX, "{px}");
        }
        let mut tiny = Skin::Gnome.metrics();
        tiny.control_height = 10.0;
        assert!(interact_size(&tiny, 1.0).y >= MIN_TARGET);
    }

    struct Fake;
    impl FontResolver for Fake {
        fn resolve(&self, reference: &str, _slot: FontSlot) -> Option<ResolvedFace> {
            let mono = reference == "Fake Mono";
            match reference {
                "Fake Sans" | "Fake Mono" | "Fake Wide" => Some(ResolvedFace {
                    name: reference.to_string(),
                    bytes: SEMIBOLD_FONT.to_vec(),
                    index: 0,
                    fixed_pitch: mono,
                }),
                _ => None,
            }
        }
    }

    fn plan_ui(names: &[&str]) -> FontPlan {
        FontPlan {
            ui: names.iter().map(|s| s.to_string()).collect(),
            ..Default::default()
        }
    }

    #[test]
    fn an_empty_plan_or_a_resolver_that_finds_nothing_changes_no_family() {
        for skin in Skin::all() {
            let base = font_definitions_in(skin, None, false);
            let (empty, notes) =
                font_definitions_planned(skin, None, false, &FontPlan::default(), &Fake);
            assert!(notes.is_empty());
            assert_eq!(empty.families, base.families);
            let (none, notes) = font_definitions_planned(
                skin,
                None,
                false,
                &plan_ui(&["No Such Sans", "Also Missing"]),
                &NoFonts,
            );
            assert_eq!(none.families, base.families);
            assert_eq!(notes.len(), 2);
            assert_eq!(notes[0].wanted, "No Such Sans");
            assert!(notes[0].line().contains("not found"));
        }
    }

    #[test]
    fn a_plan_orders_found_faces_first_and_the_bundled_face_after_them() {
        let (fonts, notes) = font_definitions_planned(
            Skin::MacOs,
            None,
            false,
            &plan_ui(&["No Such Sans", "Fake Sans"]),
            &Fake,
        );
        assert_eq!(notes.len(), 1, "only the missing family is noted");
        let chain = &fonts.families[&FontFamily::Proportional];
        let user = chain.iter().position(|k| k.starts_with("user-")).unwrap();
        let bundled = chain.iter().position(|k| k == SKIN_FACE).unwrap();
        assert_eq!(user, 0);
        assert!(user < bundled, "{chain:?}");
        // Everything after the bundled face is egui's own fallback, never a user face.
        assert!(chain[bundled + 1..].iter().all(|k| !k.starts_with("user-")));
        for k in chain {
            assert!(fonts.font_data.contains_key(k), "{k} registered");
        }
        // The semibold family keeps its own face and ends in the same chain.
        let semi = &fonts.families[&semibold_family()];
        assert_eq!(semi.first().map(String::as_str), Some(SEMIBOLD));
        assert!(semi.contains(&SKIN_FACE.to_string()));
    }

    #[test]
    fn terminal_and_mono_slots_take_monospace_faces_only() {
        let plan = FontPlan {
            terminal: vec!["Fake Wide".into(), "Fake Mono".into()],
            mono: vec!["Fake Wide".into()],
            ..Default::default()
        };
        let (fonts, notes) = font_definitions_planned(Skin::Gnome, None, false, &plan, &Fake);
        assert_eq!(notes.len(), 2);
        assert!(notes.iter().all(|n| n.why == "is not monospace"));
        let term = &fonts.families[&terminal_family()];
        assert_eq!(
            term.len(),
            1 + fonts.families[&jetbrains_mono_family()].len()
        );
        assert_eq!(term[1], JETBRAINS_MONO, "bundled terminal face follows");
        // The mono slot found nothing usable: Monospace is egui's, unchanged.
        let base = font_definitions_in(Skin::Gnome, None, false);
        assert_eq!(
            fonts.families[&FontFamily::Monospace],
            base.families[&FontFamily::Monospace]
        );
        // No terminal entries: no `terminal` family is registered.
        let (plain, _) =
            font_definitions_planned(Skin::Gnome, None, false, &FontPlan::default(), &NoFonts);
        assert!(!plain.families.contains_key(&terminal_family()));
    }

    #[test]
    fn a_planned_install_draws_every_family_it_registers() {
        let ctx = egui::Context::default();
        let notes = install_look_fonts_with(
            &ctx,
            Skin::MacOs,
            false,
            &plan_ui(&["Fake Sans", "Missing"]),
            &Fake,
        );
        assert_eq!(notes.len(), 1);
        let _ = ctx.run(Default::default(), |_| {});
        assert!(ctx.fonts(|f| f.families().contains(&FontFamily::Proportional)));
    }
}
