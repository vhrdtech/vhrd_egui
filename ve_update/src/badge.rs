//! The updates in the top bar's build badge (CHR-60): the channel after the version, a mark once a newer release is
//! installed, the update's progress and Restart beside the badge, the kept releases and the check in its menu.

use std::rc::Rc;

use egui::{Context, Id, Rect, RichText, Ui, UiBuilder, vec2};
use ve_release::view::{Fate, Releases, Running, UpdateState, View};
use ve_theme::topbar::BadgeExtra;

use crate::bar::{UP_TO_DATE_SHOWN, UpdateBar, menu};
use crate::crash::CrashNotice;
use crate::relaunch::Relaunch;

/// The label of the part beside the badge, where the badge folds into the menu button's menu.
pub const UPDATES: &str = "Updates";
/// The widest the part beside the badge grows, in points.
const BESIDE_MAX_PX: f32 = 560.0;
/// The part's width before it was drawn once, in points.
const BESIDE_FIRST_PX: f32 = 120.0;

/// The updates in the top bar's build badge, for `ve_theme::topbar::TopBar::badge_extra` (CHR-60).
///
/// The badge shows the running version as it always does; this adds:
///
/// - the channel the update check reads, in the badge's hover and on its card;
/// - a mark once a newer release is installed, with "New version VERSION installed" first in the badge's hover;
/// - beside the badge, what asks for attention: [`RESTART`](crate::RESTART), the download's progress,
///   with [`PAUSE`](crate::PAUSE), [`DOWNLOAD`](crate::DOWNLOAD), a newer release that waits for a switch, a failed check, a switch at work, the crash notice, and Restart's question
///   while [`UpdateBadge::busy`] says why;
/// - first in the app menu: [`CHECK`](crate::CHECK), the last check, the newest release and what happens to it, and
///   every kept release with
///   [`SWITCH`](crate::SWITCH).
///
/// ```no_run
/// # fn f(ui: &mut egui::Ui, releases: &dyn ve_update::Releases, relaunch: &ve_update::Relaunch, brand: &ve_theme::topbar::Brand<'_>) {
/// let extra = ve_update::UpdateBadge::new(releases, relaunch)
///     .busy(Some("A capture records: a restart now stops it."))
///     .extra(ui.ctx());
/// ve_theme::topbar::TopBar::new(brand, &Default::default()).badge_extra(extra).show(ui);
/// # }
/// ```
#[derive(Clone, Copy)]
pub struct UpdateBadge<'a> {
    bar: UpdateBar<'a>,
}

impl<'a> UpdateBadge<'a> {
    /// The badge's updates over `releases`; Restart plans into `relaunch`.
    pub fn new(releases: &'a dyn Releases, relaunch: &'a Relaunch) -> Self {
        let mut bar = UpdateBar::new(releases, relaunch).id_salt("badge");
        bar.compact = true;
        Self { bar }
    }

    /// Why a restart now would interrupt something: Restart then asks first, showing this.
    #[must_use]
    pub fn busy(self, why: Option<&'a str>) -> Self {
        Self {
            bar: self.bar.busy(why),
        }
    }

    /// The last run's crash: shown first beside the badge, until dismissed (CHR-55).
    #[must_use]
    pub fn crash(self, notice: Option<&'a CrashNotice>) -> Self {
        Self {
            bar: self.bar.crash(notice),
        }
    }

    /// The time ages are counted to, in Unix seconds; the system clock by default.
    #[must_use]
    pub fn now_unix(self, now: i64) -> Self {
        Self {
            bar: self.bar.now_unix(now),
        }
    }

    /// What the badge gets: the channel, the mark, the part beside it and the menu head, from the view as it is now.
    pub fn extra(self, ctx: &Context) -> BadgeExtra<'a> {
        let view = Rc::new(self.bar.releases.view());
        let now = self.bar.now();
        let mut extra = BadgeExtra::new(UPDATES);
        if let Some(u) = &view.updates {
            extra = extra.channel(u.channel.name());
        }
        if let Some(newer) = view.newer() {
            let what = if view.went_back() {
                format!("Switched to {}", newer.label())
            } else {
                format!("New version {} installed", newer.label())
            };
            extra = extra.mark(format!("{what}: {} starts it.", crate::RESTART));
        }
        let bar = self.bar;
        if self.shows_beside(ctx, &view, now) {
            let width_id = bar.id.with("width");
            let width = ctx
                .data(|d| d.get_temp::<f32>(width_id))
                .unwrap_or(BESIDE_FIRST_PX);
            let shown = view.clone();
            extra = extra.beside(width, move |ui| beside(ui, &bar, &shown, now, width_id));
        }
        extra.menu(move |ui| {
            // a build that does not update itself says what it is, as the bar's version button does
            if let Running::Other(what) = &view.running {
                ui.label(RichText::new(what).weak());
            }
            menu(ui, bar.releases, &view, now);
        })
    }

    /// Whether anything asks for room beside the badge: the question, the crash, a newer release, a check's state
    /// worth showing, a switch at work, a problem.
    fn shows_beside(&self, ctx: &Context, view: &View, now: i64) -> bool {
        let asking = self.bar.busy.is_some()
            && ctx
                .data(|d| d.get_temp::<bool>(self.bar.id))
                .unwrap_or(false);
        let check = view.updates.as_ref().is_some_and(|u| match &u.state {
            UpdateState::Idle | UpdateState::Checking { manual: false } => false,
            UpdateState::UpToDate { manual } => {
                *manual
                    && u.last_checked_unix
                        .is_some_and(|t| now - t < UP_TO_DATE_SHOWN)
            }
            UpdateState::Checking { manual: true }
            | UpdateState::Available { .. }
            | UpdateState::Downloading { .. }
            | UpdateState::Paused { .. }
            | UpdateState::Verifying { .. }
            | UpdateState::Failed { .. } => true,
        });
        let ready = view
            .updates
            .as_ref()
            .and_then(|u| u.newest.as_ref())
            .is_some_and(|n| matches!(n.fate, Fate::Ready(_)));
        asking
            || ready
            || self.bar.crash.is_some()
            || view.newer().is_some()
            || check
            || view.working.is_some()
            || view.problem.is_some()
    }
}

/// The part beside the badge, in room up to [`BESIDE_MAX_PX`]; the width it took is kept under `width_id` for the
/// next frame's layout.
fn beside(ui: &mut Ui, bar: &UpdateBar<'_>, view: &View, now: i64, width_id: Id) {
    let room = Rect::from_min_size(
        ui.max_rect().min,
        vec2(BESIDE_MAX_PX, ui.max_rect().height()),
    );
    let drawn = ui.scope_builder(UiBuilder::new().max_rect(room).layout(*ui.layout()), |ui| {
        bar.parts(ui, view, now);
    });
    let width = drawn.response.rect.width().ceil().min(BESIDE_MAX_PX);
    let last = ui.data(|d| d.get_temp::<f32>(width_id));
    if last.is_none_or(|w| (w - width).abs() >= 1.0) {
        ui.data_mut(|d| d.insert_temp(width_id, width));
        ui.ctx().request_repaint();
    }
}
