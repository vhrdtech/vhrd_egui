//! The VHRD design system for egui: one call gives an app the brand look in dark and light.
//!
//! ```ignore
//! // in eframe's app creator:
//! ve_theme::setup(&cc.egui_ctx);
//! ```
//!
//! [`setup`] installs the brand fonts (feature `fonts`) and a dark and a light [`egui::Style`] built from
//! [`Tokens`] (`ctx.set_style_of(Theme::Dark | Theme::Light, ..)`), so egui follows the system preference
//! and every plain egui widget already looks right. [`setup_with`] takes your own tokens.
//!
//! - [`Tokens`]: named colors ([`Palette`]), spacing, radii, strokes, shadows, type scale; [`Tokens::apply`]
//!   fills a whole egui style from them (THM-1). [`Tokens::dark`] / [`Tokens::light`] are the vhrd_brand sets
//!   (THM-2); [`Tokens::of_ui`] gives the tokens matching a `Ui`'s current theme.
//! - [`typography`]: the type scale on egui's text styles plus `title` and `caption` (THM-3).
//! - [`UiExt`]: what `Style` cannot express — primary / danger buttons, section header, panel title bar,
//!   toolbar, muted label, badge — each with its tooltip (THM-4).
//! - [`ActionButton`]: a plain, primary, danger or icon button with its tooltip, off with the reason it says
//!   (THM-49). [`ConfirmButton`]: a button that asks in place, with Cancel and a crit confirm, before it throws
//!   work away (THM-51). [`Dialog`]: the one modal layer, a question over the window that closes with a typed
//!   answer (THM-53).
//! - [`EmptyState`]: a view with nothing to show: a title, what will appear, the actions that fill it (THM-47).
//! - [`ColorSource`]: where the colours come from, a setting: the desktop theme (omarchy's `colors.toml`,
//!   [`DesktopColors`], [`Tokens::with_desktop`]), the brand, or a fixed accent ([`Tokens::with_accent`]);
//!   every text colour stays legible ([`Tokens::contrast_problems`]). [`Look::setup`] installs it in place of
//!   [`setup`] and follows a desktop theme switch live on native; the web has no desktop theme (THM-18).
//! - [`hue`]: OKLab distance and the red / orange hue range reserved for error and warning, to test that
//!   categorical colours (labels, chips, series, hosts, models) stay out of it and apart from each other (THM-10).
//! - [`motion`]: [`Motion`] tokens (durations, easing) and the helpers every animation shares: `fade`,
//!   `toggle`, `Glide`; reduced motion and a slow-down for tuning (THM-23).
//! - [`paint`]: shapes whose colour changes over them (n-stop linear, OKLCH hue ramp, conic arc, ring with a
//!   falloff, additive light) as CPU meshes with a colour per vertex (THM-24).
//! - [`props`]: property-panel widgets: pane, sub-pane, group, property row, number and axis fields,
//!   segmented choice, toggle chip, list view (THM-17).
//! - [`segments`]: the segmented control: choice, toggles, actions, menus and values about one subject in one
//!   piece, on its own or as a part of a bar (THM-58).
//! - [`transport`]: record, two plays, stop, jumps, loop, speed and the playhead's place as one piece of a bar
//!   (THM-59).
//! - [`menu`]: the parts of a settings menu (THM-55): header with icon buttons, group, tiles, sliders, colour rows,
//!   footer; on them the flyout menu (THM-56) and tabs down a side (THM-57).
//! - [`panel`]: the side panel and its rail: groups of rows, filter, resize, dock, float, hide, and the link
//!   that reveals a row in a view beside it (CHR-6).
//! - [`settings`]: the settings panel: categories in a sidebar or a phone list, search across every setting,
//!   rows with a description, Reset with Undo and an inline problem; [`settings::ListEditor`] (CHR-10).
//! - [`topbar`]: `TopBar`, the bar every app's window starts with — logo and name, menus from the action
//!   registry, the app's slots, the optional command field, the build badge opening `ve_basics::AppMenu`,
//!   global actions, window controls, the collapse ladder (CHR-8).
//! - [`PerforatedLight`]: a status light as a square of holes lit from behind, crisp on the pixel grid at any
//!   scale; hole, gap and glow are [`Perforation`] tokens (CHR-2).
//! - `icons` (features `phosphor` and `icons`): the Phosphor regular font (`icons::ph`) and SVG icons with
//!   colour slots bound to tokens, rasterised per size into cached masks tinted at paint (`IconImage`, CHR-7).
//! - [`Tip`]: the card every button shows on hover: its name, its key, what a click does, why it is off (THM-64).
//! - [`gallery`]: every egui widget and helper in one view, the tuning tool (THM-5);
//!   `cargo run -p ve_demo -- --page gallery`.
//!
//! Labels stay selectable unless the app also calls `ve_basics::setup_labels` (after `setup`).
//!
//! # Sources and licences
//!
//! Checked 8 Oct 2026. Ideas only were taken from these; no code or assets were copied:
//! - Rerun's `re_ui` (MIT OR Apache-2.0): tokens kept apart from widgets and applied per theme with
//!   `set_style_of`, a `UiExt` trait for styles `Style` can't hold, the panel title bar. Its fonts are not
//!   used.
//! - catppuccin-egui (MIT): filling every `WidgetVisuals` state from one palette.
//! - egui_aesthetix (MIT): a theme as a complete `Style`, spacing included, not only colors.
//!
//! Colors come from vhrd_brand (`web/palette.json`, `tokens.css`). The bundled fonts are IBM Plex Sans and
//! IBM Plex Mono, © IBM Corp., SIL Open Font License 1.1 (`fonts/LICENSE.txt`), which permits embedding.

ve_i18n::locales!();

mod action_button;
mod checklist;
#[cfg(feature = "icons")]
pub mod command_palette;
mod confirm_button;
pub mod contrast;
mod desktop;
mod dialog;
mod empty_state;
mod focus;
#[cfg(feature = "fonts")]
mod fonts;
pub mod gallery;
mod gradient_button;
mod hatch;
pub mod hue;
#[cfg(feature = "phosphor")]
pub mod icons;
pub mod loading;
mod look;
pub mod menu;
pub mod motion;
pub mod paint;
pub mod panel;
mod perforation;
pub mod props;
pub mod segments;
pub mod settings;
pub mod split;
mod status;
mod theme_picker;
mod tip;
mod tokens;
#[cfg(feature = "icons")]
pub mod topbar;
pub mod transport;
pub mod typography;
mod ui_ext;
pub mod window;

pub use action_button::{ActionButton, ButtonRole};
pub use checklist::checklist_item;
pub use confirm_button::{CONFIRM_CANCEL, ConfirmButton, ConfirmResponse};
pub use desktop::{ColorSource, DesktopColors, parse_hex, to_hex};
pub use dialog::{Answers, DIALOG_WIDTH, Dialog, DialogOutcome};
pub use empty_state::{EMPTY_STATE_WIDTH_MAX, EmptyAction, EmptyState, EmptyStateResponse};
pub use focus::shows_focus;
#[cfg(all(feature = "fonts", feature = "phosphor"))]
pub use fonts::install_icon_font;
#[cfg(feature = "fonts")]
pub use fonts::{
    BRAND_FAMILY, NUMBER_FAMILY, PLEX_MONO, PLEX_MONO_BOLD, PLEX_SANS, PLEX_SANS_BOLD, brand_font,
    install_fonts, number_font, number_text,
};
pub use gradient_button::{GradientButton, SLANT, cover_polygon};
pub use hatch::{
    HATCH_CLEAR_PAD, HATCH_PITCH, HATCH_UNDER_LABEL, HatchLine, hatch_color, hatch_segments,
    paint_disabled_hatch,
};
pub use look::{Look, omarchy_colors_path};
pub use motion::Motion;
pub use perforation::{HOLES_DEFAULT, HOLES_MAX, LightStyle, PerforatedLight};
pub use status::{STATUS_GLYPHS, StatusGlyph, status_glyph, status_icon, status_icon_with};
pub use theme_picker::theme_picker;
pub use tip::Tip;
pub use tokens::{
    Chrome, DebugBadge, Density, Elevation, Figure, Kinds, Pair, Palette, Perforation, Radius,
    Ramp, Space, Status, Strokes, Tokens, vhrd,
};
pub use ui_ext::{BadgeColors, Tone, UiExt};

/// Turn the VHRD theme on: brand fonts, dark and light styles from [`Tokens::dark`] / [`Tokens::light`].
/// Call once at startup; egui picks dark or light from the system and falls back to dark.
pub fn setup(ctx: &egui::Context) {
    setup_with(ctx, Tokens::dark(), Tokens::light());
}

/// [`setup`] with your own tokens, e.g. `Tokens { colors: Palette { primary: .., ..Tokens::dark().colors },
/// ..Tokens::dark() }`.
pub fn setup_with(ctx: &egui::Context, dark: Tokens, light: Tokens) {
    #[cfg(feature = "fonts")]
    install_fonts(ctx);
    ctx.options_mut(|o| o.fallback_theme = egui::Theme::Dark);
    dark.apply(ctx, egui::Theme::Dark);
    light.apply(ctx, egui::Theme::Light);
}

/// Give the egui context `to` the look of `from`: fonts, both styles with their [`Tokens`], the theme in use and the
/// zoom. For a window with a context of its own; again whenever `from` changed. Nothing when they are the same.
///
/// `from` has drawn its first frame: egui has no fonts before.
pub fn copy_look(from: &egui::Context, to: &egui::Context) {
    if from == to {
        return;
    }
    let fonts = from.fonts(|f| f.definitions().clone());
    if to.cumulative_pass_nr() == 0 || to.fonts(|f| *f.definitions() != fonts) {
        to.set_fonts(fonts);
    }
    for theme in [egui::Theme::Dark, egui::Theme::Light] {
        to.set_style_of(theme, from.style_of(theme));
        Tokens::of(from, theme).remember(to, theme);
    }
    let (preference, fallback) = from.options(|o| (o.theme_preference, o.fallback_theme));
    to.options_mut(|o| {
        o.theme_preference = preference;
        o.fallback_theme = fallback;
    });
    to.set_zoom_factor(from.zoom_factor());
}
