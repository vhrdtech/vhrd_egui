//! Small egui basics every vhrd app wants.
//!
//! - [`BuildInfo`] / [`build_info!`] / [`build_info_label`]: version, git SHA, build time and a
//!   debug / release marker, with a tooltip spelling it out (BAS-1); [`ago`] and [`countdown`] put a time in
//!   words (BAS-1, BAS-18).
//! - [`AppMenu`]: the app menu on the version badge (about, build, reset storage to defaults) (BAS-4).
//! - [`setup_labels`] / [`copyable_label`] / [`copyable`]: labels are not selectable by default, text worth
//!   copying is: one label (BAS-2) or a whole region (BAS-7).
//! - [`hover_link`]: hovering one item highlights every item registered under the same key (BAS-3);
//!   [`hover_link_outline`] draws that highlight in a stroke of the caller's.
//! - [`FoldRest`] / [`fold_rest`]: a list cut for room ends in a fold with the rest, never a bare "N more" (BAS-5).
//! - [`Draft`]: a draft edited apart from the value in force, with bounded undo, for an editor that applies it (BAS-16).
//! - [`ScrollStrip`]: a row wider than its room scrolls in place, with arrows that say so (BAS-8).
//! - [`StartupGuard`]: a start that died before its first frame moves the persisted state aside (PLT-4).
//! - [`actions`]: one registry of the app's actions for menus, palette and keys, with a user keymap (CHR-1).
//! - [`load_icon`]: decode a PNG into a texture, for an app's own icon (BAS-9; the top bar draws it as `ve_theme::topbar::Logo::Image`).
//! - [`perf`]: the frame recorder behind the performance panel: frame times, named scopes, counters, repaint
//!   causes, statistics over a window (BAS-10).
//! - [`calls`]: a panel's calls as `im_promise` promises that run off the UI thread and wake a frame; its reads on a
//!   timer and its commands in one [`calls::Feed`], one promise drawn by [`calls::status`] with Retry (BAS-17).
//! - [`snapshot`]: a worker publishes an `Arc` snapshot that `ui()` takes each frame, with a repaint wake (BAS-12).
//! - [`Repainter`] / [`RepaintOwner`]: wake the window from a thread that never keeps the egui context (BAS-20).
//! - [`trim`]: parts holding memory they can rebuild register in the egui context; one call drops it and hands
//!   the heap back to the kernel, with a report of each part's bytes (BAS-13).
//!
//! The UI guide rule behind these (tooltips everywhere, highlight related items, nothing hidden) is in the repo's `AGENTS.md`.

pub mod actions;
mod app_menu;
mod build_info;
pub mod calls;
mod checklist;
mod draft;
mod fold_rest;
mod hover_link;
mod icon;
mod labels;
pub mod perf;
mod repaint;
mod scroll_strip;
pub mod snapshot;
mod startup_guard;
pub mod trim;

ve_i18n::locales!();

pub use app_menu::{AppMenu, AppMenuAction, AppMenuResponse, BADGE_HOVER, reset_egui_memory};
pub use build_info::{BuildInfo, ago, build_info_label, countdown};
pub use checklist::Checklist;
pub use draft::{DRAFT_UNDO_MAX, Draft};
pub use fold_rest::{FoldRest, fold_rest};
pub use hover_link::{hide_hover_links, hover_link, hover_link_outline, share_hover_links};
pub use icon::load_icon;
pub use labels::{copyable, copyable_label, setup_labels};
pub use repaint::{RepaintOwner, Repainter};
pub use scroll_strip::{ScrollStrip, StripTexts};
pub use startup_guard::StartupGuard;
