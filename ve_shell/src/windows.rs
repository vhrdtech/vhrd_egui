//! The shell's own windows: Settings (CHR-10's panel), About (the app menu, BAS-4), Debug (WID-8).

use egui::Ui;
use ve_dash::ProgressStrip;
use ve_theme::props::{ScalarField, Segmented};
use ve_theme::settings::{Setting, SettingsPanel, SettingsUi};
use ve_theme::topbar::{BadgePlace, FieldMode, MenuButton, MenuStyle, WindowControls};
use ve_theme::window::Window;
use ve_theme::{Density, LightStyle};

use crate::scope::Salt;
use crate::state::State;
use crate::{
    Body, SCALE_DEFAULT, SCROLL_SPEED_MAX, SCROLL_SPEED_MIN, ScrollSpeed, Shell, ShellOptions, view,
};

/// The Settings window's size when it first opens, points.
/// Why the *Colours* row is off while the app pins its colours (CHR-15).
const FIXED_COLORS: &str = "This app draws its content in fixed colours, so the window keeps them";

const SETTINGS_SIZE: [f32; 2] = [720.0, 480.0];

/// Draw whichever windows are open.
pub(crate) fn show(
    ctx: &egui::Context,
    shell: &mut Shell,
    body: &mut dyn Body,
    mut app: Option<crate::slots::DeclareSettings<'_>>,
) {
    let scope = shell.options.scope.clone();
    let scope = scope.as_deref();
    let about = shell.state.windows.about;
    if about {
        let mut open = true;
        Window::new("About")
            .id(Salt::new("About", scope).id())
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.set_max_width(320.0);
                shell.app_menu().contents(ui);
            });
        shell.state.windows.about = open;
    }
    let Shell {
        state,
        options,
        look,
        perf,
        rehearsal,
        repaint,
        memory,
        resume,
        ..
    } = shell;
    let mut open = state.windows.settings;
    Window::new("Settings")
        .id(Salt::new("Settings", scope).id())
        .open(&mut open)
        .collapsible(true)
        .default_size(SETTINGS_SIZE)
        .show(ctx, |ui| {
            settings(ui, state, options, look, app.as_deref_mut())
        });
    state.windows.settings = open;
    Window::new("Debug")
        .id(Salt::new("Debug", scope).id())
        .open(&mut state.windows.debug)
        .collapsible(true)
        .scroll([true, true])
        .show(ctx, |ui| {
            ve_theme::motion::slow_switch(ui);
            body.debug(ui);
            let app = options
                .trim
                .as_deref()
                .map(|t| (options.app_name.as_str(), t));
            crate::memory::section(ui, memory, || crate::memory::parts(ctx, &*body, app));
            crate::calls::section(ui, options.calls.as_ref());
            perf.process.debug(ui, &perf.recorder);
            resume.debug(ui, &state.coming_back.apply(options.resume));
            rehearsal.debug(ui, &perf.recorder, options.rehearsal, &repaint.repainter());
            ui.collapsing("egui", |ui| ui.ctx().clone().inspection_ui(ui));
        });
}

/// The settings: appearance (theme, colours, density, lights), input, the top bar, the bottom bar, coming back,
/// the app's own.
fn settings(
    ui: &mut Ui,
    state: &mut State,
    options: &mut ShellOptions,
    look: &ve_theme::Look,
    mut declare: Option<&mut (dyn FnMut(&mut SettingsUi<'_>) + '_)>,
) {
    let State {
        settings_page,
        colors,
        density,
        lights,
        top_bar,
        bottom_bar,
        view,
        coming_back,
        ..
    } = state;
    let app_name = options.app_name.clone();
    let fixed = options.fixed_colors.is_some();
    let app_settings = &mut options.settings;
    let _ = SettingsPanel::new(Salt::new("ve_shell.settings", options.scope.as_deref()))
        .title_row(false)
        .show(ui, settings_page, |s| {
            appearance(
                s,
                look,
                (!fixed).then_some(colors),
                density,
                lights,
                &mut view.scale,
            );
            scroll_settings(s, &mut view.scroll);
            top_bar_settings(s, top_bar);
            bottom_bar_settings(s, bottom_bar);
            crate::resume::coming_back_settings(s, coming_back, &options.resume);
            if let Some(declare) = declare.as_deref_mut() {
                declare(s);
            }
            if let Some(app) = app_settings {
                s.category("app", &app_name, "Settings of this app", |s| {
                    s.custom("app.settings", &[], |ui| app(ui));
                });
            }
        });
}

/// Appearance: theme, colours (THM-18; off while the app pins them, CHR-15), density (S3), status lights (S29),
/// scale (CHR-24).
fn appearance(
    s: &mut SettingsUi<'_>,
    look: &ve_theme::Look,
    colors: Option<&mut ve_theme::ColorSource>,
    density: &mut Density,
    lights: &mut LightStyle,
    scale: &mut f32,
) {
    s.category(
        "appearance",
        "Appearance",
        "Theme, colours, scale, density and status lights",
        |s| {
            s.section("Look", |s| {
                s.row(
                    Setting::new("appearance.theme", "Theme")
                        .description("Follow the system, or force dark or light")
                        .keywords(&["dark", "light"]),
                    egui::widgets::global_theme_preference_buttons,
                );
                s.row(
                    Setting::new("appearance.colours", "Colours")
                        .description("Where the accent, background and text colours come from")
                        .keywords(&["accent", "desktop", "brand", "omarchy"])
                        .disabled_because(colors.is_none().then_some(FIXED_COLORS)),
                    |ui| {
                        if let Some(source) = look.ui(ui)
                            && let Some(colors) = colors
                        {
                            *colors = source;
                        }
                    },
                );
                choice(
                    s,
                    Setting::new("appearance.density", "Density")
                        .description("How much room the bars, rows and panels take (S3)")
                        .default_text("Comfortable"),
                    density,
                    &Density::default(),
                    &[
                        (
                            Density::Comfortable,
                            "Comfortable",
                            "The roomy sizes (the pick)",
                        ),
                        (
                            Density::Compact,
                            "Compact",
                            "Every size 4 px smaller, text 12",
                        ),
                    ],
                );
                choice(
                    s,
                    Setting::new("appearance.lights", "Status lights")
                        .description("How status lights are drawn (S29)")
                        .default_text("Perforated"),
                    lights,
                    &LightStyle::default(),
                    &[
                        (
                            LightStyle::Perforated,
                            "Perforated",
                            "Holes lit from behind (the pick)",
                        ),
                        (LightStyle::Dot, "Dot", "A plain filled dot"),
                    ],
                );
            });
            scale_section(s, scale);
        },
    );
}

/// The UI scale (CHR-24), in Appearance: the same steps as *View → Scale*.
fn scale_section(s: &mut SettingsUi<'_>, scale: &mut f32) {
    s.section("Scale", |s| {
        let items: Vec<(f32, &str, &str)> = view::steps()
            .map(|(step, label)| (step, label, "Scale the whole UI to this size"))
            .collect();
        choice(
            s,
            Setting::new("appearance.scale", "Scale")
                .description(
                    "The size of everything in the window; also View → Scale, Ctrl+Plus, Ctrl+Minus, Ctrl+0",
                )
                .keywords(&["zoom", "size", "dpi", "bigger", "smaller"])
                .default_text(view::scale_label(SCALE_DEFAULT)),
            scale,
            &SCALE_DEFAULT,
            &items,
        );
    });
}

/// The trackpad's and the wheel's scroll speed (CHR-25).
fn scroll_settings(s: &mut SettingsUi<'_>, scroll: &mut ScrollSpeed) {
    s.category(
        "input",
        "Input",
        "Scroll speed of the trackpad and the mouse wheel",
        |s| {
            s.section("Scrolling", |s| {
                let d = ScrollSpeed::default();
                speed(
                    s,
                    Setting::new("input.trackpad_speed", "Trackpad scroll speed")
                        .description(
                            "Times the distance the fingers move; 2.5 matches GTK apps on Wayland",
                        )
                        .keywords(&["touchpad", "scroll", "smooth", "slow", "fast"])
                        .default_text(format!("{}×", d.trackpad)),
                    &mut scroll.trackpad,
                    d.trackpad,
                );
                speed(
                    s,
                    Setting::new("input.wheel_speed", "Mouse wheel scroll speed")
                        .description("Times egui's 40 points a notch")
                        .keywords(&["mouse", "wheel", "scroll", "notch", "slow", "fast"])
                        .default_text(format!("{}×", d.wheel)),
                    &mut scroll.wheel,
                    d.wheel,
                );
            });
        },
    );
}

/// A row of a scroll speed, a multiple from `SCROLL_SPEED_MIN` to `SCROLL_SPEED_MAX`, bound to its default.
fn speed(s: &mut SettingsUi<'_>, setting: Setting, value: &mut f32, default: f32) {
    s.value(setting, value, &default, |ui, v| {
        ui.add(
            ScalarField::new(v)
                .unit("×")
                .range(f64::from(SCROLL_SPEED_MIN)..=f64::from(SCROLL_SPEED_MAX))
                .speed(0.05)
                .decimals(2)
                .tooltip(format!(
                    "Drag or type a multiple from {SCROLL_SPEED_MIN} to {SCROLL_SPEED_MAX}"
                )),
        )
    });
}

/// The top bar: S1, S13 and S24, S23, S5, S4.
fn top_bar_settings(s: &mut SettingsUi<'_>, top_bar: &mut ve_theme::topbar::TopBarSettings) {
    s.category(
        "top_bar",
        "Top bar",
        "Menus, command field, badge, window controls",
        |s| {
            s.section("Top bar", |s| {
                let d = ve_theme::topbar::TopBarSettings::default();
                choice(
                    s,
                    Setting::new("top_bar.menus", "Menus")
                        .description("How the menus show (S1)")
                        .default_text("Row and field"),
                    &mut top_bar.menu_style,
                    &d.menu_style,
                    &[
                        (
                            MenuStyle::RowAndField,
                            "Row and field",
                            "The menu row and the command field",
                        ),
                        (
                            MenuStyle::Classic,
                            "Classic",
                            "A menu row; the document as a title",
                        ),
                        (
                            MenuStyle::Button,
                            "One button",
                            "Every menu behind one button",
                        ),
                    ],
                );
                choice(
                    s,
                    Setting::new("top_bar.field", "Command field")
                        .description(
                            "The field in the centre (S13, S24); a click on it opens the command palette",
                        )
                        .default_text("Document"),
                    &mut top_bar.field,
                    &FieldMode::Document,
                    &[
                        (FieldMode::None, "None", "No field; the centre stays free"),
                        (
                            FieldMode::Document,
                            "Document",
                            "The document's name and its unsaved dot",
                        ),
                        (
                            FieldMode::Search,
                            "Search",
                            "Always \"Search or run a command\"",
                        ),
                    ],
                );
                choice(
                    s,
                    Setting::new("top_bar.menu_button", "Collapsed menu button")
                        .description("What the menu button is when the menus fold (S23)")
                        .default_text("The name"),
                    &mut top_bar.menu_button,
                    &d.menu_button,
                    &[
                        (MenuButton::Name, "Name", "The app's name"),
                        (MenuButton::Mark, "Mark", "The logo"),
                        (MenuButton::Dots, "Dots", "A grid of dots"),
                        (MenuButton::Word, "Word", "The word Menu"),
                        (MenuButton::Lines, "Lines", "Three lines"),
                    ],
                );
                choice(
                    s,
                    Setting::new("top_bar.badge", "Build badge")
                        .description("Where the build badge sits (S5)")
                        .default_text("Right end"),
                    &mut top_bar.badge,
                    &d.badge,
                    &[
                        (
                            BadgePlace::Right,
                            "Right end",
                            "Before the theme and settings buttons",
                        ),
                        (
                            BadgePlace::ByName,
                            "By the name",
                            "Right after the app's name",
                        ),
                    ],
                );
                choice(
                    s,
                    Setting::new("top_bar.window_controls", "Window controls")
                        .description("Minimise, maximise and close drawn by the app (S4)")
                        .default_text("Automatic"),
                    &mut top_bar.window_controls,
                    &d.window_controls,
                    &[
                        (
                            WindowControls::Auto,
                            "Automatic",
                            "None under a tiling window manager",
                        ),
                        (WindowControls::Ours, "Ours", "The app's own buttons"),
                        (WindowControls::System, "System", "The system's title bar"),
                        (WindowControls::None, "None", "No controls at all"),
                    ],
                );
            });
        },
    );
}

/// The bottom bar: S8; S10 is on the bar's context menu.
fn bottom_bar_settings(s: &mut SettingsUi<'_>, bottom_bar: &mut ve_dash::BarSettings) {
    s.category(
        "bottom_bar",
        "Bottom bar",
        "Progress strip and readouts",
        |s| {
            s.section("Bottom bar", |s| {
                choice(
                    s,
                    Setting::new("bottom_bar.strip", "Progress strip")
                        .description("Along the bar's top edge while jobs run (S8)")
                        .default_text("Plain"),
                    &mut bottom_bar.strip,
                    &ProgressStrip::default(),
                    &[
                        (
                            ProgressStrip::Vernier,
                            "Vernier",
                            "A line with a scale under it, lit where done",
                        ),
                        (ProgressStrip::Plain, "Plain", "A plain line"),
                        (
                            ProgressStrip::Off,
                            "Off",
                            "No strip; the job item still shows progress",
                        ),
                    ],
                );
                s.custom(
                    "bottom_bar.readouts",
                    &["readouts", "frame", "hide"],
                    |ui| {
                        ui.weak("Readouts: right click the bottom bar to show or hide each (S10).");
                    },
                );
            });
        },
    );
}

/// A row of a segmented choice bound to its default.
fn choice<T: Clone + PartialEq + Send + Sync + 'static>(
    s: &mut SettingsUi<'_>,
    setting: Setting,
    value: &mut T,
    default: &T,
    items: &[(T, &str, &str)],
) {
    s.value(setting, value, default, |ui, v| {
        let mut seg = Segmented::new(v);
        for (item, label, tip) in items {
            seg = seg.item(item.clone(), *label, *tip);
        }
        seg.show(ui)
    });
}
