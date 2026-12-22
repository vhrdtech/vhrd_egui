//! The menu page (THM-55, THM-56, THM-57): one lane's settings menu in three arrangements, all on the same settings: a
//! panel that holds everything, a short menu whose rows open their controls, and a panel with tabs. The lane's kind
//! decides what applies. "Lane menu" opens the short one as a popup, the way an app does.
//!
//! Run: `cargo run -p ve_demo -- --page menus`

mod controls;
mod lane;
mod pictures;

use egui::{Frame, Popup, Ui};
use ve_theme::UiExt as _;
use ve_theme::menu::{
    FlyoutMenu, FlyoutRow, FlyoutRows, Group, NotFor, PANEL_WIDTH, SideTab, SideTabs, TABBED_WIDTH,
    menu_panel,
};
use ve_theme::props::Segmented;

use controls::{analyse_tiles, look_rows, number_rows, result_rows};
use lane::{Item, Kind, Lane};

/// A row's label is this wide in the narrower page beside the tabs, points.
const TABBED_LABEL: f32 = 64.0;
/// Columns of the analysis tiles on the panel and in a flyout, and beside the tabs.
const TILES: usize = 5;
const TABBED_TILES: usize = 3;

/// The sample lane and the tab its tabbed menu shows.
#[derive(Default)]
pub struct Page {
    lane: Lane,
    tab: Tab,
}

#[derive(Clone, Copy, Default, PartialEq)]
enum Tab {
    Settings,
    #[default]
    Analyse,
    Look,
    Numbers,
}

impl super::Page for Page {
    fn ui(&mut self, ui: &mut Ui) {
        egui::ScrollArea::both().show(ui, |ui| self.page(ui));
    }
}

impl Page {
    /// The page with a lane of the kind called `kind`, for the tests; the first kind when there is none.
    #[doc(hidden)]
    pub fn on(kind: &str) -> Self {
        let kind = Kind::ALL.into_iter().find(|k| k.title() == kind);
        Self {
            lane: Lane::new(kind.unwrap_or_default()),
            tab: Tab::default(),
        }
    }

    fn page(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            let mut kind = self.lane.kind;
            let mut kinds = Segmented::new(&mut kind);
            for k in Kind::ALL {
                kinds = kinds.item(k, k.title(), k.about());
            }
            if kinds.show(ui).changed() {
                self.lane = Lane::new(kind);
            }
            let button = ui.button("Lane menu");
            Popup::menu(&button)
                .frame(Frame::NONE)
                .show(|ui| short_menu(ui, "popup", &mut self.lane));
            if let Some(name) = self.lane.started {
                ui.muted_label(format!("Started: {name}"));
            }
        });
        ui.add_space(12.0);
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 24.0;
            ui.vertical(|ui| {
                ui.strong("One panel");
                panel(ui, &mut self.lane);
            });
            ui.vertical(|ui| {
                ui.strong("Short menu, flyouts");
                short_menu(ui, "short", &mut self.lane);
            });
            ui.vertical(|ui| {
                ui.strong("Tabs");
                tabbed(ui, &mut self.lane, &mut self.tab);
            });
        });
    }
}

/// Everything on one panel. What the kind can never use is named in one line at the bottom.
fn panel(ui: &mut Ui, lane: &mut Lane) {
    menu_panel(ui, PANEL_WIDTH, |ui| {
        lane.header(ui);
        if lane.kind == Kind::HeatMap {
            Group::new("Spectrogram")
                .state(lane.state(), lane.state_text())
                .note(lane.state_text())
                .show(ui, |ui| result_rows(ui, lane, None));
        } else {
            let mut more = lane.more;
            Group::new("Analyse")
                .more("not for this lane", &mut more)
                .show(ui, |ui| {
                    analyse_tiles(ui, lane, TILES, Some(true));
                    if lane.more {
                        analyse_tiles(ui, lane, TILES, Some(false));
                    }
                });
            lane.more = more;
        }
        let never = |item: &Item| lane.never(*item).is_none();
        let look: Vec<_> = Item::LOOK.into_iter().filter(never).collect();
        let numbers: Vec<_> = Item::NUMBERS.into_iter().filter(never).collect();
        let mut not_for = NotFor::new(format!("Not for {}:", lane.kind.plural()));
        for item in Item::LOOK.into_iter().chain(Item::NUMBERS) {
            if let Some(why) = lane.never(item) {
                not_for = not_for.item(item.name(), why);
            }
        }
        Group::new("Look").show(ui, |ui| look_rows(ui, lane, &look, None));
        if !numbers.is_empty() {
            Group::new("Numbers").show(ui, |ui| number_rows(ui, lane, &numbers, None));
        }
        not_for.show(ui);
        lane.footer(ui);
    });
}

/// A short menu: each row says what holds now, its flyout holds the controls.
fn short_menu(ui: &mut Ui, salt: &str, lane: &mut Lane) {
    FlyoutMenu::new(salt).show(ui, |rows| {
        if lane.kind == Kind::HeatMap {
            rows.row(
                FlyoutRow::new(pictures::spectrogram(), "Spectrogram").value(lane.fft_text()),
                |ui| result_rows(ui, lane, None),
            );
        }
        let none = (lane.kind == Kind::HeatMap)
            .then_some("A heat map holds levels, not samples or events.");
        rows.row(
            FlyoutRow::new(pictures::flask(), "Analyse").disabled_because(none),
            |ui| analyse_tiles(ui, lane, TILES, None),
        );
        rows.separator();
        look_flyouts(rows, lane);
        rows.separator();
        let digits = format!("{} digits", lane.digits);
        rows.row(
            FlyoutRow::new(pictures::num(), "Numbers")
                .value(digits)
                .disabled_because(lane.never(Item::Digits)),
            |ui| number_rows(ui, lane, &[Item::Digits, Item::From, Item::Width], None),
        );
        rows.row(
            FlyoutRow::new(pictures::caret(), "At the cursor")
                .value(lane.cursor_text())
                .disabled_because(lane.never(Item::Cursor)),
            |ui| number_rows(ui, lane, &[Item::Cursor], None),
        );
        rows.separator();
        rows.row(
            FlyoutRow::new(pictures::size(), "Lane").value("2 hidden"),
            |ui| lane.footer(ui),
        );
    });
}

fn look_flyouts(rows: &mut FlyoutRows<'_>, lane: &mut Lane) {
    rows.row(
        FlyoutRow::new(pictures::line(), "Draw as")
            .value(lane.form_text())
            .disabled_because(lane.never(Item::Form)),
        |ui| look_rows(ui, lane, &[Item::Form, Item::Sizes], None),
    );
    if lane.kind == Kind::HeatMap {
        rows.row(
            FlyoutRow::new(pictures::heat(), "Colours and levels")
                .value_picture(lane.map_picture()),
            |ui| look_rows(ui, lane, &[Item::Map, Item::Levels, Item::Flip], None),
        );
    } else {
        rows.row(
            FlyoutRow::new(pictures::look(), "Colour").value_picture(lane.color_picture()),
            |ui| look_rows(ui, lane, &[Item::Color], None),
        );
    }
    rows.row(
        FlyoutRow::new(pictures::over(), "Channels")
            .value(lane.channels_text())
            .disabled_because(lane.never(Item::Channels)),
        |ui| look_rows(ui, lane, &[Item::Channels], None),
    );
    rows.row(
        FlyoutRow::new(pictures::lane(), "Rows")
            .value(lane.rows_text())
            .disabled_because(lane.never(Item::Rows)),
        |ui| look_rows(ui, lane, &[Item::Rows], None),
    );
}

/// Tabs beside a page of one size: a tab with nothing for this lane is off.
fn tabbed(ui: &mut Ui, lane: &mut Lane, tab: &mut Tab) {
    let heat = lane.kind == Kind::HeatMap;
    menu_panel(ui, TABBED_WIDTH, |ui| {
        lane.header(ui);
        SideTabs::new(tab)
            .tab(
                SideTab::new(Tab::Settings, pictures::size(), "Settings").disabled_because(
                    (!heat).then_some("Only a lane an analysis computed has settings of its own."),
                ),
            )
            .tab(
                SideTab::new(Tab::Analyse, pictures::flask(), "Analyse").disabled_because(
                    heat.then_some("A heat map holds levels, not samples or events."),
                ),
            )
            .tab(SideTab::new(Tab::Look, pictures::look(), "Look"))
            .tab(
                SideTab::new(Tab::Numbers, pictures::num(), "Numbers")
                    .disabled_because(lane.never(Item::Digits)),
            )
            .show(ui, |ui, tab| {
                let label = Some(TABBED_LABEL);
                match tab {
                    Tab::Settings => result_rows(ui, lane, label),
                    Tab::Analyse => analyse_tiles(ui, lane, TABBED_TILES, None),
                    Tab::Look => look_rows(ui, lane, &Item::LOOK, label),
                    Tab::Numbers => number_rows(ui, lane, &Item::NUMBERS, label),
                }
            });
        lane.footer(ui);
    });
}
