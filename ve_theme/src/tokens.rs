//! Design tokens (THM-1) and the brand dark / light sets (THM-2).
//!
//! [`Tokens`] is the whole design system in one value: named colors ([`Palette`]), a spacing scale
//! ([`Space`]), corner radii ([`Radius`]), stroke widths ([`Strokes`]), shadows ([`Elevation`]) and the
//! type scale ([`TypeScale`]). [`Tokens::apply`] turns it into an egui [`Style`] for one theme, so plain egui
//! widgets already look right; the [`crate::UiExt`] helpers read the same tokens for what `Style` cannot say.
//!
//! Colors come from the vhrd_brand export: `brand/palette.json` is a copy of its `web/palette.json` (`just
//! brand` refreshes it) and `build.rs` turns it into the constants of [`vhrd`], so no brand hex is typed here
//! (THM-11). The hex values left below are this crate's own. Deviations, each for legibility in a dense
//! tool UI rather than a web page:
//! - `surface_raised` in dark is a step above `surface` (the brand has them equal) so menus and buttons
//!   stand off the panels.
//! - `line` in light is the brand `line-strong` (#d0d0d0): the brand hairline #e6e6e6 vanishes on `surface`.
//! - `text_muted` in light is #666666 (brand #6e6e6e) so it stays AA on `surface` too.
//! - Brand red (`primary`) marks what is picked and where the person is: a thin line, an
//!   edge, a ring; and it fills the one main action. It never fills a state: what is on or live is `good`, what is
//!   under way is `status.info`, and what is picked stands on the neutral `wash` or `selection`, its text and icon in
//!   the text colour. Links (`hyperlink_color`) are the one red text. `crit` / danger is a
//!   crimson apart from it (`error_and_warning_are_apart_from_brand_red_and_power_orange`). `accent`, the
//!   first chart series, stays the CAN teal: a series is never an alert hue.
//!
//! Status colors come from the brand status groups ([`Status`]: error, warning, ok, info, neutral, each a
//! [`Ramp`] of solid, soft, line and hover); `good`, `warn`, `crit` are the solids of ok, warning and error,
//! `off` the neutral line. Error is a crimson apart from the brand `red`, warning an amber apart from the
//! power orange. They mark state and are always paired with a text label
//! ([`crate::UiExt::badge`] carries one by construction); never the only carrier of meaning.

use egui::epaint::Shadow;
use egui::{
    Color32, CornerRadius, Id, Margin, Stroke, Style, Theme, Visuals, style::WidgetVisuals,
};
use std::sync::Arc;

use crate::LightStyle;
use crate::contrast::{AA_TEXT, contrast, ensure_contrast};
use crate::typography::TypeScale;

/// The vhrd_brand palette as constants, generated from `brand/palette.json`: `vhrd::brand::RED`,
/// `vhrd::grey::S700`, `vhrd::status_dark::error::SOFT`, `vhrd::categorical::TEAL`, ...
pub mod vhrd {
    include!(concat!(env!("OUT_DIR"), "/brand.rs"));
}

/// One status group: the steps a state is drawn with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ramp {
    /// Text or icon: AA on the surfaces and on this tone's `soft` and `hover`.
    pub solid: Color32,
    /// Background of a badge, banner or row in this state.
    pub soft: Color32,
    /// Border or outline (3:1 or more on the surfaces).
    pub line: Color32,
    /// Highlight fill: a hovered or cross-referenced item, a step past `soft`.
    pub hover: Color32,
}

/// The brand status groups for one theme (vhrd_brand `status` / `status-dark`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Status {
    pub error: Ramp,
    pub warning: Ramp,
    pub ok: Ramp,
    /// Neutral information; its `hover` is the cross-reference highlight.
    pub info: Ramp,
    /// Off, disabled, no data.
    pub neutral: Ramp,
}

macro_rules! tone {
    ($set:ident, $group:ident) => {
        Ramp {
            solid: vhrd::$set::$group::SOLID,
            soft: vhrd::$set::$group::SOFT,
            line: vhrd::$set::$group::LINE,
            hover: vhrd::$set::$group::HOVER,
        }
    };
}

macro_rules! status {
    ($set:ident) => {
        Status {
            error: tone!($set, error),
            warning: tone!($set, warning),
            ok: tone!($set, ok),
            info: tone!($set, info),
            neutral: tone!($set, neutral),
        }
    };
}

macro_rules! categorical {
    ($set:ident) => {
        [
            vhrd::$set::VIOLET,
            vhrd::$set::TEAL,
            vhrd::$set::BLUE,
            vhrd::$set::PINK,
            vhrd::$set::LIME,
        ]
    };
}

/// The debug-build badge's own colors, apart from the status ramps (CHR-4, OQ6): a release build stays
/// quiet `text_muted`; a debug build gets this instead, so it is never mistaken for a release one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DebugBadge {
    /// Text or icon on `fill`.
    pub text: Color32,
    /// The badge's own background.
    pub fill: Color32,
    /// The badge's outline.
    pub line: Color32,
}

/// Named color tokens. Field docs say where egui (or a helper) uses each.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Palette {
    /// Window / central panel background (`panel_fill`).
    pub bg: Color32,
    /// Cards, windows, side panels' content frames (`window_fill`, `faint_bg_color`).
    pub surface: Color32,
    /// Raised things on a surface: buttons, menus, check boxes, title bars.
    pub surface_raised: Color32,
    /// Hairlines: separators, panel and window borders.
    pub line: Color32,
    /// Stronger lines: widget outlines, the inactive button border.
    pub line_strong: Color32,
    /// Panel and section titles (a step quieter than `text`).
    pub title: Color32,
    /// Primary text.
    pub text: Color32,
    /// Secondary text: captions, units, hints (`weak_text_color`).
    pub text_muted: Color32,
    /// Primary series color (charts).
    pub accent: Color32,
    /// Secondary series color (charts).
    pub accent_alt: Color32,
    /// Fill of the one main action per view ([`crate::UiExt::primary_button`]).
    pub primary: Color32,
    /// The colour `primary` runs to in a gradient ([`crate::GradientButton`], THM-28): a neighbour of the brand
    /// red, coral in dark and deep red in light; the on-colour of `primary` is AA on both.
    pub primary_2: Color32,
    /// Status: healthy / online (`status.ok.solid`).
    pub good: Color32,
    /// Status: degraded / attention (`status.warning.solid`).
    pub warn: Color32,
    /// Status: failing / critical; danger buttons (`status.error.solid`).
    pub crit: Color32,
    /// Status: offline / disabled (`status.neutral.line`).
    pub off: Color32,
    /// The status groups in full: soft backgrounds, lines and highlight fills beside the solids above.
    pub status: Status,
    /// Categorical label colors (models, series, tags): violet, teal, blue, pink, lime. Never a state.
    pub cat: [Color32; 5],
    /// Brand red (wordmark, product name). Use sparingly; not a series or status color.
    pub red: Color32,
    /// Background of selected text and selected items (`selection.bg_fill`): neutral, the thin brand red bar or edge
    /// says which it is.
    pub selection: Color32,
    /// Fill of a hovered widget.
    pub hover: Color32,
    /// Neutral ground of a picked tab, card or row, beside its red mark. A button that is on is turned round
    /// instead ([`Tokens::turned`]). Laid over the
    /// control's own fill.
    pub wash: Color32,
    /// One colour per kind of measured value, the same wherever the value shows (THM-60).
    pub kinds: Kinds,
    /// The thin ring of the keyboard focus, the edge of a field being typed in, a hovered or dragged handle: neutral,
    /// 3:1 on every ground. [`shows_focus`](crate::shows_focus) says when the ring shows.
    pub focus: Color32,
    /// Identifier text: an agent session's slug (`sajiv`). Distinct from every series, status and model color.
    pub slug: Color32,
    /// Identifier text: a task name or id. Distinct from `slug` and from every series color.
    pub task: Color32,
    /// Under the command palette and the narrow-window drawer (CHR-4): black at 50 % (dark) or 25 % (light).
    pub scrim: Color32,
    /// The debug-build badge (CHR-4).
    pub debug: DebugBadge,
    /// Kind colours of figures (bit layouts, protocol diagrams), the same pairs as the docs' figures (THM-21).
    pub figure: Figure,
}

impl Palette {
    /// The colour of the `index`-th owner (a project, a session) whose tiles share a view: the categorical
    /// colours in turn, from the first again after the last (CHR-64).
    pub fn owner(&self, index: usize) -> Color32 {
        self.cat[index % self.cat.len()]
    }
}

/// One colour per kind of value a device has: its number, its lane, its pin and its wire share it (THM-60). None is
/// a state's colour, and none carries the meaning alone: the value's name stands beside it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Kinds {
    pub voltage: Color32,
    pub current: Color32,
    /// Voltage times current.
    pub power: Color32,
    /// USB data.
    pub data: Color32,
    /// The side channel of a plug (SBU): debug, UART, I2C.
    pub sideband: Color32,
    /// USB Power Delivery: CC and the contract.
    pub contract: Color32,
    /// The pins of a header.
    pub header: Color32,
    /// The level of the signals (VIO).
    pub level: Color32,
}

const KINDS_DARK: Kinds = Kinds {
    voltage: rgb(0xd5ec6e),
    current: rgb(0xfdb12c),
    power: rgb(0xb94dfb),
    data: rgb(0x3499ba),
    sideband: rgb(0x9983e9),
    contract: rgb(0x78f1f8),
    header: rgb(0xa3876e),
    level: rgb(0xd266a1),
};

const KINDS_LIGHT: Kinds = Kinds {
    voltage: rgb(0x6f7122),
    current: rgb(0xbf8115),
    power: rgb(0x6d45a1),
    data: rgb(0x0b98de),
    sideband: rgb(0x763df3),
    contract: rgb(0x076b6f),
    header: rgb(0x6b4b3c),
    level: rgb(0xe832bd),
};

/// A figure colour: ink for text and marks, and the soft fill it sits on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pair {
    /// Text, outlines, the bar where a part starts.
    pub ink: Color32,
    /// The part's background.
    pub fill: Color32,
}

/// The kind colours of figures, as the docs' figures (vhrd_zensical `vz-figures.css`) draw them: a deep fill
/// with light ink in dark, a pale fill with deep ink in light. Categorical, so no red or orange.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Figure {
    pub blue: Pair,
    pub green: Pair,
    pub purple: Pair,
    pub teal: Pair,
    pub pink: Pair,
    /// Padding, reserved and unused parts.
    pub neutral: Pair,
}

const fn pair(ink: u32, fill: u32) -> Pair {
    Pair {
        ink: rgb(ink),
        fill: rgb(fill),
    }
}

const FIGURE_DARK: Figure = Figure {
    blue: pair(0x9cc0ee, 0x1d2c42),
    green: pair(0x8fd6a1, 0x1c3324),
    purple: pair(0xcdaeea, 0x2e2240),
    teal: pair(0x86d6d6, 0x163434),
    pink: pair(0xeaaecf, 0x40222f),
    neutral: pair(0x8f8f8f, 0x232325),
};

const FIGURE_LIGHT: Figure = Figure {
    blue: pair(0x2f5f9e, 0xdbe7f6),
    green: pair(0x2e7d43, 0xdcefe0),
    purple: pair(0x7a3fa0, 0xece0f5),
    teal: pair(0x1f7070, 0xd7efef),
    pink: pair(0xa03f78, 0xf5e0ec),
    neutral: pair(0x7a7a7a, 0xefefef),
};

/// Spacing scale, points: 2, 4, 8, 12, 16, 24.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Space {
    pub xs: f32,
    pub s: f32,
    pub m: f32,
    pub l: f32,
    pub xl: f32,
    pub xxl: f32,
}

/// Corner radii, points: small (badges, check boxes), medium (buttons, menus; the brand 3 px), large
/// (windows, panels).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Radius {
    pub s: u8,
    pub m: u8,
    pub l: u8,
}

/// Stroke widths, points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Strokes {
    /// Hairlines and resting outlines.
    pub thin: f32,
    /// Hovered text and icons.
    pub medium: f32,
    /// Pressed widgets, focus ring, text cursor.
    pub thick: f32,
}

/// Shadows by elevation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Elevation {
    /// Menus, combo boxes, tooltips.
    pub popup: Shadow,
    /// Floating windows.
    pub window: Shadow,
    /// A widget lifted out of its grid and floating over it: larger and softer than `window`, so it reads as
    /// above the layout, not as a part of it that slipped.
    pub floating: Shadow,
}

/// The perforated light ([`crate::PerforatedLight`]): holes on the pixel grid, lit from behind.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Perforation {
    /// A hole's side, points; drawn as a whole number of pixels, at least one.
    pub hole: f32,
    /// The metal between two holes, points; a whole number of pixels, at least one.
    pub gap: f32,
    /// How much light leaks into the metal between two lit holes: the hole colour's alpha there, 0 to 1.
    pub glow: f32,
}

/// The chrome's density (E1): comfortable is the pick, compact the alternative; every size between them
/// steps by 4 px.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Density {
    #[default]
    Comfortable,
    Compact,
}

/// Chrome sizes that are not in [`Space`] (table "Sizes", app-chrome.md): bar and row heights, rail and
/// panel widths, one set per [`Density`]. `text_size` and `wordmark_size` are type-scale point sizes,
/// `toast_max` a count and `dirty_dot` a mark, so none of them sits on the 4 px grid the other fields do.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Chrome {
    /// Top bar height.
    pub top_bar: f32,
    /// Bottom bar height.
    pub bottom_bar: f32,
    /// A square bar button's side.
    pub bar_button: f32,
    /// The logo mark's side (its clear space is 4 pt on every side, at every density).
    pub logo_mark: f32,
    /// A side panel collapsed to its rail: that rail's width. Twice the top bar's edge ([`Space::l`]) plus
    /// `bar_button`, so the rail's icons, centred in it, stand under the panel switch at the bar's end.
    pub rail_width: f32,
    /// A list row or a menu row's height.
    pub row: f32,
    /// A side panel's header height.
    pub panel_header: f32,
    /// A text field's height.
    pub text_field: f32,
    /// Chrome text size, points.
    pub text_size: f32,
    /// An icon's side in bars, rows and menus (CHR-7).
    pub icon: f32,
    /// An icon's side on a side panel's rail: its live area, the middle 18 of the 24 units where the Phosphor
    /// and SVG icons draw, is as wide as the panel switch's glyph, which fills `icon`.
    pub rail_icon: f32,
    /// A tree row's indent per level.
    pub tree_indent: f32,
    /// A side panel's default width.
    pub side_panel_default: f32,
    /// A side panel's minimum width (it cannot cross half the window's width either, checked at layout).
    pub side_panel_min: f32,
    /// An inspector panel's default width.
    pub inspector_width: f32,
    /// A toast's width.
    pub toast_width: f32,
    /// Gap between stacked toasts.
    pub toast_gap: f32,
    /// How many toasts show before the rest fold.
    pub toast_max: u8,
    /// A side panel's widest, as a share of the room beside it (0.5: half the window).
    pub side_panel_max_share: f32,
    /// How long a revealed row flashes, seconds.
    pub flash_secs: f32,
    /// How far a revealed row's ground moves toward `focus` at the flash's start, 0 to 1.
    pub flash: f32,
    /// How status lights are drawn app-wide (S29); a panel may override it (`PanelSettings::lights`).
    /// [`Chrome::for_density`] gives the default; switching density keeps an app's choice (`set_density`).
    pub lights: LightStyle,
    /// One of the app's own window controls (minimise, maximise, close): its width; it is the bar's height.
    pub window_control: f32,
    /// The top bar's command field at full width.
    pub field_width: f32,
    /// The command field's first step down the collapse ladder.
    pub field_width_mid: f32,
    /// The narrowest command field; under it the field becomes a search button.
    pub field_width_min: f32,
    /// The narrowest stretch of the top bar no part covers, where the window is grabbed to move it.
    pub drag_min: f32,
    /// The document's breadcrumb after the app's name (top bar style B).
    pub breadcrumb: f32,
    /// A document's tab in the top bar at its widest (CHR-38); a longer name is cut in the middle.
    pub doc_tab: f32,
    /// A document's tab at its narrowest; tabs that would need less fold into the tabs' menu.
    pub doc_tab_min: f32,
    /// The narrowest a menu is drawn.
    pub menu_width_min: f32,
    /// A small icon: chevrons on menu buttons and submenu entries.
    pub icon_small: f32,
    /// The wordmark's text size, points.
    pub wordmark_size: f32,
    /// The unsaved-changes dot's diameter.
    pub dirty_dot: f32,
}

impl Chrome {
    /// The chrome sizes for `density`.
    pub const fn for_density(density: Density) -> Self {
        match density {
            Density::Comfortable => Self {
                top_bar: 40.0,
                bottom_bar: 28.0,
                bar_button: 28.0,
                logo_mark: 24.0,
                rail_width: rail_width(28.0),
                row: 28.0,
                panel_header: 36.0,
                text_field: 28.0,
                text_size: 13.0,
                icon: 16.0,
                rail_icon: 22.0,
                tree_indent: 16.0,
                side_panel_default: 264.0,
                side_panel_min: 200.0,
                inspector_width: 296.0,
                toast_width: 360.0,
                toast_gap: 8.0,
                toast_max: 3,
                side_panel_max_share: 0.5,
                flash_secs: 0.8,
                flash: 0.35,
                lights: LightStyle::Perforated,
                window_control: 44.0,
                field_width: 440.0,
                field_width_mid: 320.0,
                field_width_min: 200.0,
                drag_min: 32.0,
                breadcrumb: 192.0,
                doc_tab: 240.0,
                doc_tab_min: 104.0,
                menu_width_min: 208.0,
                icon_small: 12.0,
                wordmark_size: 15.0,
                dirty_dot: 6.0,
            },
            Density::Compact => Self {
                top_bar: 32.0,
                bottom_bar: 24.0,
                bar_button: 24.0,
                logo_mark: 20.0,
                rail_width: rail_width(24.0),
                row: 24.0,
                panel_header: 28.0,
                text_field: 24.0,
                text_size: 12.0,
                icon: 16.0,
                rail_icon: 22.0,
                tree_indent: 12.0,
                side_panel_default: 264.0,
                side_panel_min: 200.0,
                inspector_width: 296.0,
                toast_width: 360.0,
                toast_gap: 8.0,
                toast_max: 3,
                side_panel_max_share: 0.5,
                flash_secs: 0.8,
                flash: 0.35,
                lights: LightStyle::Perforated,
                window_control: 44.0,
                field_width: 440.0,
                field_width_mid: 320.0,
                field_width_min: 200.0,
                drag_min: 24.0,
                breadcrumb: 160.0,
                doc_tab: 208.0,
                doc_tab_min: 96.0,
                menu_width_min: 192.0,
                icon_small: 12.0,
                wordmark_size: 14.0,
                dirty_dot: 6.0,
            },
        }
    }
}

/// The design system in one value. Start from [`Tokens::dark`] / [`Tokens::light`] and override fields.
#[derive(Clone, Debug, PartialEq)]
pub struct Tokens {
    pub colors: Palette,
    pub space: Space,
    pub radius: Radius,
    pub stroke: Strokes,
    pub shadow: Elevation,
    pub type_scale: TypeScale,
    pub chrome: Chrome,
    pub perforation: Perforation,
    /// Durations and easing of every animation (THM-23).
    pub motion: crate::motion::Motion,
}

/// The rail's width for a bar button of `bar_button`: the top bar's edge ([`Space::l`]) on both sides of the
/// button, so the centre of a rail at the window's edge is the centre of the panel switch at the bar's end.
const fn rail_width(bar_button: f32) -> f32 {
    2.0 * SPACE.l + bar_button
}

const fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

const SPACE: Space = Space {
    xs: 2.0,
    s: 4.0,
    m: 8.0,
    l: 12.0,
    xl: 16.0,
    xxl: 24.0,
};
const RADIUS: Radius = Radius { s: 2, m: 3, l: 6 };
const STROKES: Strokes = Strokes {
    thin: 1.0,
    medium: 1.5,
    thick: 2.0,
};

const fn shadow(offset_y: i8, blur: u8, alpha: u8) -> Shadow {
    Shadow {
        offset: [0, offset_y],
        blur,
        spread: 0,
        color: Color32::from_black_alpha(alpha),
    }
}

impl Tokens {
    /// The VHRD brand dark variant (the same colors ve_dash's dark theme has always used).
    pub const fn dark() -> Self {
        Self {
            colors: Palette {
                bg: vhrd::dark::BG,
                surface: vhrd::dark::SURFACE,
                surface_raised: rgb(0x212123), // between dark.surface and grey.800
                line: vhrd::dark::LINE,
                line_strong: vhrd::grey::S700,
                title: vhrd::grey::S400,
                text: vhrd::dark::TEXT,
                text_muted: vhrd::dark::MUTED,
                accent: rgb(0x118ea1),     // signal.can, chart-darkened
                accent_alt: rgb(0xaa74d4), // signal.analog, chart-darkened
                primary: vhrd::dark::RED,
                primary_2: rgb(0xff7a66), // coral, a lighter neighbour of the red
                good: vhrd::status_dark::ok::SOLID,
                warn: vhrd::status_dark::warning::SOLID,
                crit: vhrd::status_dark::error::SOLID,
                off: vhrd::status_dark::neutral::LINE,
                status: status!(status_dark),
                cat: categorical!(categorical_dark),
                red: vhrd::dark::RED,
                selection: rgb(0x39393c), // a step over `hover`
                hover: rgb(0x2c2c2e),
                wash: Color32::from_rgba_premultiplied(20, 20, 20, 20), // white, 8 %
                kinds: KINDS_DARK,
                focus: vhrd::grey::S400,
                slug: rgb(0xa6e3c4),                   // pale mint
                task: rgb(0xe8c44e),                   // gold
                scrim: Color32::from_black_alpha(128), // 50 %
                debug: DebugBadge {
                    text: rgb(0xffa24d),
                    fill: rgb(0x3a2108),
                    line: rgb(0xa85a12),
                },
                figure: FIGURE_DARK,
            },
            space: SPACE,
            radius: RADIUS,
            stroke: STROKES,
            shadow: Elevation {
                popup: shadow(4, 12, 110),
                window: shadow(8, 24, 140),
                floating: shadow(10, 40, 200),
            },
            type_scale: TypeScale::new(),
            chrome: Chrome::for_density(Density::Comfortable),
            perforation: Perforation {
                hole: 1.0,
                gap: 1.0,
                glow: 0.14,
            },
            motion: crate::motion::Motion::new(),
        }
    }

    /// The VHRD brand light set (`tokens.css` `:root`).
    pub const fn light() -> Self {
        Self {
            colors: Palette {
                bg: vhrd::brand::PAPER,
                surface: vhrd::grey::S100,
                surface_raised: vhrd::grey::S0,
                line: vhrd::grey::S300, // the brand line-strong, see module docs
                line_strong: vhrd::grey::S400,
                title: vhrd::grey::S700,
                text: vhrd::brand::BLACK,
                text_muted: rgb(0x666666), // brand.grey, a touch darker for AA
                accent: vhrd::signal::CAN,
                accent_alt: vhrd::signal::ANALOG,
                primary: vhrd::brand::RED,
                primary_2: rgb(0x8a1210), // a deeper red
                good: vhrd::status::ok::SOLID,
                warn: vhrd::status::warning::SOLID,
                crit: vhrd::status::error::SOLID,
                off: vhrd::status::neutral::LINE,
                status: status!(status),
                cat: categorical!(categorical),
                red: vhrd::brand::RED,
                selection: rgb(0xdadada), // a step over `hover`
                hover: vhrd::grey::S200,
                wash: Color32::from_rgba_premultiplied(0, 0, 0, 18), // black, 7 %
                kinds: KINDS_LIGHT,
                focus: vhrd::grey::S700,
                slug: rgb(0x1f8a54),                  // deep mint
                task: rgb(0xa48200),                  // deep gold
                scrim: Color32::from_black_alpha(64), // 25 %
                debug: DebugBadge {
                    text: rgb(0x9c4300),
                    fill: rgb(0xfde4cc),
                    line: rgb(0xe07a1f),
                },
                figure: FIGURE_LIGHT,
            },
            space: SPACE,
            radius: RADIUS,
            stroke: STROKES,
            shadow: Elevation {
                popup: shadow(4, 12, 28),
                window: shadow(8, 24, 36),
                floating: shadow(10, 40, 64),
            },
            type_scale: TypeScale::new(),
            chrome: Chrome::for_density(Density::Comfortable),
            perforation: Perforation {
                hole: 1.0,
                gap: 1.0,
                glow: 0.10,
            },
            motion: crate::motion::Motion::new(),
        }
    }

    /// The built-in set for `theme`.
    pub const fn for_theme(theme: Theme) -> Self {
        match theme {
            Theme::Dark => Self::dark(),
            Theme::Light => Self::light(),
        }
    }

    /// High contrast, dark (E2): a black ground, AAA text (7:1), lines at 4.5:1; everything else as
    /// [`Tokens::dark`] (same layout, same focus hue, "at full strength" already).
    pub fn high_contrast_dark() -> Self {
        let mut t = Self::dark();
        t.colors.bg = Color32::BLACK;
        t.colors.surface = Color32::BLACK;
        t.colors.surface_raised = Color32::BLACK;
        t.colors.text = Color32::WHITE;
        t.colors.text_muted = rgb(0xa0a0a0);
        t.colors.line = rgb(0x808080);
        t.colors.line_strong = rgb(0x999999);
        t
    }

    /// High contrast, light (E2): a white ground, AAA text (7:1), lines at 4.5:1; everything else as
    /// [`Tokens::light`].
    pub fn high_contrast_light() -> Self {
        let mut t = Self::light();
        t.colors.bg = Color32::WHITE;
        t.colors.surface = Color32::WHITE;
        t.colors.surface_raised = Color32::WHITE;
        t.colors.text = Color32::BLACK;
        t.colors.text_muted = rgb(0x505050);
        t.colors.line = rgb(0x646464);
        t.colors.line_strong = rgb(0x464646);
        t
    }

    /// Text color for something filled with `fill`: whichever of `text`, `bg` and `surface_raised` reads best.
    pub fn on(&self, fill: Color32) -> Color32 {
        let c = &self.colors;
        [c.text, c.bg, c.surface_raised]
            .into_iter()
            .max_by(|a, b| contrast(*a, fill).total_cmp(&contrast(*b, fill)))
            .unwrap_or(c.text)
    }

    /// `color` as text on `bg`, nudged toward `text` until it is AA (status colors as text, links).
    pub fn legible(&self, color: Color32, bg: Color32) -> Color32 {
        ensure_contrast(color, bg, self.colors.text, AA_TEXT)
    }

    /// The ground and the ink of a button that is on: the text colour and the surface, turned round (THM-58).
    pub fn turned(&self) -> (Color32, Color32) {
        (self.colors.text, self.colors.surface)
    }

    /// `color` on the ground of [`Self::turned`], moved toward its ink until it has the contrast `least`.
    pub fn on_turned(&self, color: Color32, least: f32) -> Color32 {
        let (ground, ink) = self.turned();
        ensure_contrast(color, ground, ink, least)
    }

    /// The tokens installed for `theme` by [`crate::setup`] / [`Tokens::apply`], or the built-in set.
    pub fn of(ctx: &egui::Context, theme: Theme) -> Arc<Tokens> {
        ctx.data(|d| d.get_temp::<Arc<Tokens>>(storage_id(theme)))
            .unwrap_or_else(|| Arc::new(Self::for_theme(theme)))
    }

    /// The tokens matching `ui`'s current visuals (dark or light).
    pub fn of_ui(ui: &egui::Ui) -> Arc<Tokens> {
        let theme = if ui.visuals().dark_mode {
            Theme::Dark
        } else {
            Theme::Light
        };
        Self::of(ui.ctx(), theme)
    }

    /// Install these tokens as the egui style for `theme` (`ctx.set_style_of`) and remember them for
    /// [`Tokens::of`]. egui shows the dark or light style following the system preference.
    pub fn apply(&self, ctx: &egui::Context, theme: Theme) {
        let mut style = Arc::unwrap_or_clone(ctx.style_of(theme));
        self.apply_to_style(&mut style, theme);
        ctx.set_style_of(theme, style);
        self.remember(ctx, theme);
    }

    /// Keeps these tokens for [`Tokens::of`], the style as it is.
    pub(crate) fn remember(&self, ctx: &egui::Context, theme: Theme) {
        ctx.data_mut(|d| d.insert_temp(storage_id(theme), Arc::new(self.clone())));
    }

    /// Fill `style` from the tokens: text styles, spacing, and every visual (all widget states, windows,
    /// popups, tooltips, selection, links, separators, scroll bars). Keeps fields the tokens don't cover
    /// (interaction, animation, debug) as they are.
    pub fn apply_to_style(&self, style: &mut Style, theme: Theme) {
        self.type_scale.apply(&mut style.text_styles);
        self.apply_spacing(&mut style.spacing);
        style.visuals = self.visuals(theme);
    }

    fn apply_spacing(&self, sp: &mut egui::style::Spacing) {
        let s = &self.space;
        sp.item_spacing = egui::vec2(s.m, s.s);
        sp.button_padding = egui::vec2(s.m, s.xs + 1.0);
        sp.window_margin = Margin::same(s.l as i8);
        sp.menu_margin = Margin::same(s.s as i8 + 2);
        sp.indent = s.xl;
        sp.interact_size.y = self.type_scale.body.line_height + s.xs;
        sp.icon_spacing = s.s + 1.0;
        sp.tooltip_width = 420.0;
        sp.scroll.bar_width = s.m;
        sp.scroll.floating_width = s.xs;
        sp.scroll.bar_inner_margin = s.s;
        sp.scroll.bar_outer_margin = 0.0;
    }

    /// The egui visuals for `theme`.
    pub fn visuals(&self, theme: Theme) -> Visuals {
        let c = &self.colors;
        let st = &self.stroke;
        let dark = theme == Theme::Dark;
        let mut v = if dark {
            Visuals::dark()
        } else {
            Visuals::light()
        };
        let strong = if dark { Color32::WHITE } else { Color32::BLACK };
        let r_s = CornerRadius::same(self.radius.s);
        let r_m = CornerRadius::same(self.radius.m);
        let r_l = CornerRadius::same(self.radius.l);
        let pressed = c.hover.lerp_to_gamma(c.line_strong, 0.35);

        v.dark_mode = dark;
        v.override_text_color = None;
        v.weak_text_color = Some(c.text_muted);

        v.widgets.noninteractive = WidgetVisuals {
            bg_fill: c.surface,
            weak_bg_fill: c.surface,
            bg_stroke: Stroke::new(st.thin, c.line), // separators, frames
            corner_radius: r_s,
            fg_stroke: Stroke::new(st.thin, c.text), // labels
            expansion: 0.0,
        };
        v.widgets.inactive = WidgetVisuals {
            bg_fill: c.surface_raised,      // check box, radio, slider rail, scroll bar
            weak_bg_fill: c.surface_raised, // buttons
            bg_stroke: Stroke::new(st.thin, c.line_strong),
            corner_radius: r_m,
            fg_stroke: Stroke::new(st.thin, c.text),
            expansion: 0.0,
        };
        v.widgets.hovered = WidgetVisuals {
            bg_fill: c.hover,
            weak_bg_fill: c.hover,
            bg_stroke: Stroke::new(st.thin, c.focus),
            corner_radius: r_m,
            fg_stroke: Stroke::new(st.medium, strong),
            expansion: 1.0,
        };
        v.widgets.active = WidgetVisuals {
            bg_fill: pressed,
            weak_bg_fill: pressed,
            bg_stroke: Stroke::new(st.thin, c.focus),
            corner_radius: r_m,
            fg_stroke: Stroke::new(st.thick, strong),
            expansion: 1.0,
        };
        v.widgets.open = WidgetVisuals {
            bg_fill: c.hover,
            weak_bg_fill: c.hover,
            bg_stroke: Stroke::new(st.thin, c.line_strong),
            corner_radius: r_m,
            fg_stroke: Stroke::new(st.thin, c.text),
            expansion: 0.0,
        };

        v.selection.bg_fill = c.selection;
        // The text colour of a picked item as well as egui's own focus outline: neutral, red would read as trouble.
        v.selection.stroke = Stroke::new(st.thin, self.legible(c.text, c.selection));

        v.hyperlink_color = self.legible(c.primary, c.bg);
        v.faint_bg_color = c.surface;
        v.extreme_bg_color = crate::props::input_fill(self, theme);
        v.text_edit_bg_color = Some(v.extreme_bg_color);
        v.code.bg_color = c.surface;
        v.warn_fg_color = self.legible(c.warn, c.bg);
        v.error_fg_color = self.legible(c.crit, c.bg);

        v.window_corner_radius = r_l;
        v.window_shadow = self.shadow.window;
        v.window_fill = c.surface;
        v.window_stroke = Stroke::new(st.thin, c.line);
        v.menu_corner_radius = r_m;
        v.panel_fill = c.bg;
        v.popup_shadow = self.shadow.popup;

        v.text_cursor.stroke = Stroke::new(st.thick, c.primary);
        v.button_frame = true;
        v.collapsing_header_frame = false;
        v.indent_has_left_vline = true;
        v.grid.striped = false;
        v.table.striped = false;
        v.slider_trailing_fill = true;
        v
    }
}

impl Default for Tokens {
    fn default() -> Self {
        Self::dark()
    }
}

fn storage_id(theme: Theme) -> Id {
    Id::unique(("ve_theme::tokens", theme))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hue;

    /// What vhrd_brand states for its status groups (PAL-5) holds for the values the export gave us (THM-11):
    /// solid reads on the surfaces and on its own soft and hover, line stands off the surfaces, text reads on
    /// the fills.
    #[test]
    fn status_groups_keep_their_contrast() {
        for (name, t) in [("dark", Tokens::dark()), ("light", Tokens::light())] {
            let c = t.colors;
            let st = c.status;
            for (group, r) in [
                ("error", st.error),
                ("warning", st.warning),
                ("ok", st.ok),
                ("info", st.info),
                ("neutral", st.neutral),
            ] {
                for bg in [c.bg, c.surface, r.soft, r.hover] {
                    let k = contrast(r.solid, bg);
                    assert!(k >= AA_TEXT, "{name} {group} solid on {bg:?}: {k:.2}");
                }
                for bg in [c.bg, c.surface] {
                    let k = contrast(r.line, bg);
                    assert!(k >= 3.0, "{name} {group} line on {bg:?}: {k:.2}");
                }
                for bg in [r.soft, r.hover] {
                    let k = contrast(c.text, bg);
                    assert!(k >= 9.5, "{name} {group} text on {bg:?}: {k:.2}");
                }
            }
        }
    }

    /// Error is not the brand red and warning is not the power orange: apart in hue and in OKLab distance,
    /// while both stay in the hue range reserved for alerts. Categorical colours stay out of it.
    #[test]
    fn error_and_warning_are_apart_from_brand_red_and_power_orange() {
        for (name, t, power) in [
            ("dark", Tokens::dark(), vhrd::signal_dark::POWER),
            ("light", Tokens::light(), vhrd::signal::POWER),
        ] {
            let c = t.colors;
            for (what, a, b) in [
                ("error vs brand red", c.status.error.solid, c.red),
                ("warning vs power", c.status.warning.solid, power),
            ] {
                let gap = hue::hue_gap(a, b).unwrap_or(0.0);
                assert!(gap >= 12.0, "{name} {what}: hue gap {gap:.0}");
                let d = hue::delta_e(a, b);
                assert!(d >= 0.05, "{name} {what}: OKLab distance {d:.3}");
                assert!(hue::is_alert_hue(a), "{name} {what}");
            }
            for cat in c.cat {
                assert!(!hue::is_alert_hue(cat), "{name} categorical {cat:?}");
            }
        }
    }

    /// Figure kinds are categorical (no alert hue), tell apart from each other, and their ink reads on their fill.
    #[test]
    fn figure_pairs_are_categorical_distinct_and_legible() {
        for (name, t) in [("dark", Tokens::dark()), ("light", Tokens::light())] {
            let f = t.colors.figure;
            let kinds = [f.blue, f.green, f.purple, f.teal, f.pink];
            for (i, a) in kinds.iter().enumerate() {
                assert!(!hue::is_alert_hue(a.ink), "{name} figure ink {:?}", a.ink);
                for b in &kinds[i + 1..] {
                    let d = hue::delta_e(a.ink, b.ink);
                    assert!(
                        d >= 0.05,
                        "{name}: {:?} vs {:?}, OKLab distance {d:.3}",
                        a.ink,
                        b.ink
                    );
                }
            }
            for p in kinds.iter().chain([&f.neutral]) {
                let d = hue::delta_e(p.ink, p.fill);
                assert!(
                    d >= 0.3,
                    "{name}: ink {:?} on {:?}, OKLab distance {d:.3}",
                    p.ink,
                    p.fill
                );
            }
        }
    }

    /// The copy of the export is the export: with `VHRD_BRAND_EXPORT` set to vhrd_brand's `web/palette.json`
    /// (`just brand-check` sets it to the sibling checkout's), the two files are the same; `just brand` refreshes
    /// the copy. Without the setting the test says it skipped.
    #[test]
    #[expect(
        clippy::disallowed_methods,
        reason = "a native-only cfg(test) read of the export the setting names; never in a wasm binary"
    )]
    fn palette_copy_matches_the_brand_export() {
        let Some(export) = std::env::var_os("VHRD_BRAND_EXPORT") else {
            eprintln!(
                "skipped: vhrd_brand export missing (set VHRD_BRAND_EXPORT, or run `just brand-check`)"
            );
            return;
        };
        let theirs = std::fs::read_to_string(&export)
            .unwrap_or_else(|e| panic!("VHRD_BRAND_EXPORT={}: {e}", export.to_string_lossy()));
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let ours = std::fs::read_to_string(dir.join("brand/palette.json"))
            .expect("ve_theme/brand/palette.json");
        assert!(
            ours == theirs,
            "ve_theme/brand/palette.json is stale against {}: run `just brand`",
            export.to_string_lossy()
        );
    }

    /// The identifier colors (slug, task) are legible on the backgrounds and differ from each other and from
    /// the series colors (APP-44: told apart at a glance in a session row).
    #[test]
    fn identifier_colors_are_legible_and_distinct() {
        let dist = |a: Color32, b: Color32| {
            let d = |x: u8, y: u8| (x as f32 - y as f32).powi(2);
            (d(a.r(), b.r()) + d(a.g(), b.g()) + d(a.b(), b.b())).sqrt()
        };
        for (name, t) in [("dark", Tokens::dark()), ("light", Tokens::light())] {
            let c = t.colors;
            for (n, fg) in [("slug", c.slug), ("task", c.task)] {
                for bg in [c.bg, c.surface] {
                    let r = contrast(fg, bg);
                    assert!(r >= 3.0, "{name}: {n} on a background is {r:.2}");
                }
                for (o, other) in [
                    ("accent", c.accent),
                    ("accent_alt", c.accent_alt),
                    ("text", c.text),
                ] {
                    assert!(dist(fg, other) > 40.0, "{name}: {n} too close to {o}");
                }
            }
            assert!(dist(c.slug, c.task) > 60.0, "{name}: slug vs task");
            // Red and orange are reserved for error and warning (THM-10).
            for (n, fg) in [
                ("slug", c.slug),
                ("task", c.task),
                ("accent", c.accent),
                ("accent_alt", c.accent_alt),
            ] {
                assert!(
                    !crate::hue::is_alert_hue(fg),
                    "{name}: {n} is in the error / warning hue range"
                );
            }
            assert!(
                crate::hue::delta_e(c.slug, c.task) > 0.1,
                "{name}: slug vs task (OKLab)"
            );
        }
    }

    /// THM-2: text and muted text are AA on every background they sit on, in both sets.
    #[test]
    fn text_is_aa_on_every_background() {
        for (name, t) in [("dark", Tokens::dark()), ("light", Tokens::light())] {
            let c = t.colors;
            for (bg_name, bg) in [
                ("bg", c.bg),
                ("surface", c.surface),
                ("surface_raised", c.surface_raised),
                ("hover", c.hover),
            ] {
                for (fg_name, fg) in [("text", c.text), ("text_muted", c.text_muted)] {
                    let r = contrast(fg, bg);
                    assert!(r >= AA_TEXT, "{name}: {fg_name} on {bg_name} is {r:.2}");
                }
            }
            assert!(
                contrast(c.text, c.selection) >= AA_TEXT,
                "{name}: selection"
            );
            for fill in [c.primary, c.crit] {
                assert!(contrast(t.on(fill), fill) >= AA_TEXT, "{name}: on {fill:?}");
            }
        }
    }

    #[test]
    fn derived_text_colors_are_aa() {
        for theme in [Theme::Dark, Theme::Light] {
            let t = Tokens::for_theme(theme);
            let v = t.visuals(theme);
            for (what, fg, bg) in [
                ("warn", v.warn_fg_color, t.colors.bg),
                ("error", v.error_fg_color, t.colors.bg),
                ("link", v.hyperlink_color, t.colors.bg),
                ("selected", v.selection.stroke.color, v.selection.bg_fill),
            ] {
                let r = contrast(fg, bg);
                assert!(r >= AA_TEXT, "{theme:?}: {what} is {r:.2}");
            }
        }
    }

    /// Picked text is neutral, red would read as trouble; a link stays brand red.
    #[test]
    fn picked_text_is_neutral_and_links_are_red() {
        for theme in [Theme::Dark, Theme::Light] {
            let t = Tokens::for_theme(theme);
            let v = t.visuals(theme);
            assert_eq!(v.selection.stroke.color, t.colors.text, "{theme:?}");
            let red = t.legible(t.colors.primary, t.colors.bg);
            assert_eq!(v.hyperlink_color, red, "{theme:?}");
            assert_ne!(red, t.colors.text, "{theme:?}");
        }
    }

    /// E1: every chrome size steps by 4 px, at both densities. `text_size` and `wordmark_size` (type-scale
    /// point sizes), `toast_max` (a count) and `dirty_dot` (a mark) are not sizes on that grid.
    #[test]
    fn chrome_sizes_are_on_the_4px_grid() {
        for density in [Density::Comfortable, Density::Compact] {
            let c = Chrome::for_density(density);
            for (name, px) in [
                ("top_bar", c.top_bar),
                ("bottom_bar", c.bottom_bar),
                ("bar_button", c.bar_button),
                ("logo_mark", c.logo_mark),
                ("rail_width", c.rail_width),
                ("row", c.row),
                ("panel_header", c.panel_header),
                ("text_field", c.text_field),
                ("tree_indent", c.tree_indent),
                ("icon", c.icon),
                ("side_panel_default", c.side_panel_default),
                ("side_panel_min", c.side_panel_min),
                ("inspector_width", c.inspector_width),
                ("toast_width", c.toast_width),
                ("toast_gap", c.toast_gap),
                ("window_control", c.window_control),
                ("field_width", c.field_width),
                ("field_width_mid", c.field_width_mid),
                ("field_width_min", c.field_width_min),
                ("drag_min", c.drag_min),
                ("breadcrumb", c.breadcrumb),
                ("menu_width_min", c.menu_width_min),
                ("icon_small", c.icon_small),
            ] {
                assert_eq!(px % 4.0, 0.0, "{density:?} {name}: {px}");
            }
        }
    }

    /// E2: the high-contrast sets reach AAA text (7:1) and strong lines (4.5:1) on their own grounds.
    #[test]
    fn high_contrast_sets_reach_aaa_text_and_strong_lines() {
        for (name, t) in [
            ("dark", Tokens::high_contrast_dark()),
            ("light", Tokens::high_contrast_light()),
        ] {
            let c = t.colors;
            for bg in [c.bg, c.surface, c.surface_raised] {
                for (fg_name, fg) in [("text", c.text), ("text_muted", c.text_muted)] {
                    let k = contrast(fg, bg);
                    assert!(k >= 7.0, "{name}: {fg_name} on {bg:?} is {k:.2}");
                }
                for (ln_name, ln) in [("line", c.line), ("line_strong", c.line_strong)] {
                    let k = contrast(ln, bg);
                    assert!(k >= 4.5, "{name}: {ln_name} on {bg:?} is {k:.2}");
                }
            }
        }
    }

    /// CHR-4, OQ6: the debug badge's text reads on its own fill and on `surface` (a badge drawn there), in
    /// both themes.
    #[test]
    fn debug_badge_text_is_legible_on_fill_and_surface() {
        for (name, t) in [("dark", Tokens::dark()), ("light", Tokens::light())] {
            let c = t.colors;
            for (bg_name, bg) in [("fill", c.debug.fill), ("surface", c.surface)] {
                let k = contrast(c.debug.text, bg);
                assert!(k >= AA_TEXT, "{name}: debug text on {bg_name} is {k:.2}");
            }
        }
    }

    #[test]
    fn apply_installs_both_styles_and_remembers_tokens() {
        let ctx = egui::Context::default();
        let mut light = Tokens::light();
        light.colors.focus = Color32::from_rgb(1, 2, 3);
        Tokens::dark().apply(&ctx, Theme::Dark);
        light.apply(&ctx, Theme::Light);
        assert_eq!(
            ctx.style_of(Theme::Dark).visuals.panel_fill,
            Tokens::dark().colors.bg
        );
        assert_eq!(
            ctx.style_of(Theme::Light).visuals.panel_fill,
            light.colors.bg
        );
        assert!(!ctx.style_of(Theme::Light).visuals.dark_mode);
        assert_eq!(
            Tokens::of(&ctx, Theme::Light).colors.focus,
            light.colors.focus
        );
    }
}
