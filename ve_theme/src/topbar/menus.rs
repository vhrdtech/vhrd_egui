//! The menus: the menu row's titles, their popups, the menu button's menu (every menu as a submenu, the
//! folded slot items, global actions and badge, the command palette) and the entries, all from the action
//! registry.
//!
//! Keyboard: Enter or Arrow Down on a focused title or menu button opens its menu with the first entry
//! focused; the arrows walk the entries (egui's focus moves); Enter on a submenu entry opens it with its first
//! entry focused; Enter runs an entry. Arrow Right and Left across submenus, Escape and where focus goes after
//! a menu closes are the keyboard regions' (piece K8).

use egui::containers::menu::{MenuConfig, MenuState, SubMenu, menu_style};
use egui::style::StyleModifier;
use egui::{
    Color32, Frame, Id, Key, Modifiers, Popup, PopupCloseBehavior, Rect, Response, Role, Sense,
    Shape, Style, Ui, WidgetInfo, pos2, vec2,
};
use ve_basics::actions::{Actions, MenuItem, MenuNode, Source};

use super::parts::{Ctx, Look, app_menu_of, palette_keys};
use super::{BadgeExtra, Brand, PALETTE_ACTION, PALETTE_ENTRY, Problem, SlotItem, TopBarOutput};
use crate::Tokens;
use crate::icons::{Icon, ph};

/// What the menu button's menu holds besides the menus.
pub(crate) struct Folded<'f, 's> {
    pub left: &'f mut [SlotItem<'s>],
    pub right: &'f mut [SlotItem<'s>],
    /// Global actions folded into the menu, by id.
    pub globals: &'f [&'f str],
    /// The badge folded: an entry with the app menu.
    pub badge: Option<&'f Brand<'f>>,
    /// What another crate adds to the folded badge: its menu head in the app menu, its part as an item.
    pub extra: Option<&'f mut BadgeExtra<'s>>,
    /// The breadcrumb folded: the document's name.
    pub document: Option<&'f str>,
    /// The document tabs folded: a submenu of every document and the new button's entry.
    pub tabs: Option<&'f super::DocTabs<'f>>,
}

/// Where a menu's wish to focus an entry is kept: the label to focus, empty for the first entry.
fn focus_key(owner: Id) -> Id {
    owner.with("ve_theme::topbar::focus")
}

/// Asks the menu `owner` to focus its entry `label` (the first when empty) once it is drawn.
pub(crate) fn want_focus(ctx: &egui::Context, owner: Id, label: &str) {
    ctx.data_mut(|d| d.insert_temp(focus_key(owner), label.to_owned()));
}

/// The menu row from `x`: a groove, then a title per menu. Returns the x after it.
pub(crate) fn row(
    ui: &mut Ui,
    cx: &Ctx,
    x: f32,
    menus: &[MenuNode],
    mut actions: Option<&mut Actions>,
    out: &mut TopBarOutput,
) -> f32 {
    let t = &cx.tokens;
    let inset = t.space.l;
    let mut p = cx.pixels();
    p.vline(
        x + t.space.s,
        cx.rect.top() + inset,
        cx.rect.bottom() - inset,
        t.colors.line,
    );
    ui.painter().add(p.finish());
    let mut x = x + cx.groove_width();
    let alt = ui.input(|i| i.modifiers.alt && !i.modifiers.command && !i.modifiers.shift);
    let open = menus
        .iter()
        .position(|m| Popup::is_id_open(ui.ctx(), cx.menu_popup_id(&m.name)));
    for (i, m) in menus.iter().enumerate() {
        let w = cx.menu_title_width(ui, &m.name);
        let rect = cx.button_rect(x, w);
        let popup = cx.menu_popup_id(&m.name);
        let r = ui.interact(rect, cx.menu_title_id(&m.name), Sense::click());
        r.widget_info(|| WidgetInfo::labeled(Role::Button, true, &m.name));
        if open.is_some_and(|o| o != i) && r.hovered() {
            Popup::open_id(ui.ctx(), popup);
        }
        open_by_keys(ui, &r, popup);
        let is_open = Popup::is_id_open(ui.ctx(), popup);
        cx.plate(ui, &r, rect, Look::of(&r, is_open));
        let letter = alt.then(|| Actions::menu_mnemonic(&m.name)).flatten();
        title_text(ui, cx, rect, &m.name, letter, t.colors.text);
        menu_popup(&r, cx).show(|ui| {
            body(ui, cx, |ui| {
                entries(ui, cx, popup, &m.items, actions.as_deref_mut(), out);
            });
        });
        x += w;
    }
    x
}

/// Arrow Down on a focused title or button opens its menu, and so does a keyboard click; either focuses
/// the menu's first entry. Keys are taken only while the button has focus.
fn open_by_keys(ui: &Ui, r: &Response, popup: Id) {
    if !r.has_focus() {
        return;
    }
    let down = ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowDown));
    let key_click = r.clicked() && !r.clicked_by(egui::PointerButton::Primary);
    if down {
        Popup::open_id(ui.ctx(), popup);
    }
    if down || key_click {
        want_focus(ui.ctx(), popup, "");
    }
}

/// The menu button's menu on `anchor`: every menu as a submenu, then what the bar folded, then the
/// command palette.
pub(crate) fn name_menu(
    ui: &mut Ui,
    cx: &Ctx,
    anchor: &Response,
    menus: &[MenuNode],
    mut actions: Option<&mut Actions>,
    folded: Folded<'_, '_>,
    out: &mut TopBarOutput,
) {
    let popup = Popup::default_response_id(anchor);
    open_by_keys(ui, anchor, popup);
    let Folded {
        left,
        right,
        globals,
        badge,
        mut extra,
        document,
        tabs,
    } = folded;
    let palette = palette_keys(ui.ctx(), actions.as_deref());
    menu_popup(anchor, cx).show(|ui| {
        body(ui, cx, |ui| {
            if let Some(doc) = document {
                caption(ui, cx, doc);
            }
            for m in menus {
                let r = entry(ui, cx, popup, &Entry::submenu(&m.name));
                let sub = submenu_of(&r);
                submenu(cx).show(ui, &r, |ui| {
                    body(ui, cx, |ui| {
                        entries(ui, cx, sub, &m.items, actions.as_deref_mut(), out);
                    });
                });
            }
            if let Some(tabs) = tabs {
                separator(ui, cx);
                let r = entry(ui, cx, popup, &Entry::submenu(&tabs.title()));
                let sub = submenu_of(&r);
                submenu(cx).show(ui, &r, |ui| {
                    body(ui, cx, |ui| {
                        if let Some(i) = doc_entries(ui, cx, sub, tabs) {
                            out.documents.picked = Some(tabs.tabs[i].id.to_owned());
                        }
                        if let Some(label) = tabs.new_button {
                            let e = Entry {
                                label: label.to_owned(),
                                icon: Some(ph::PLUS.into()),
                                ..Entry::default()
                            };
                            if entry(ui, cx, sub, &e).clicked() {
                                out.documents.new = true;
                                ui.close();
                            }
                        }
                    });
                });
            }
            if !globals.is_empty() {
                separator(ui, cx);
                let items: Vec<MenuItem> = globals
                    .iter()
                    .filter_map(|&g| global_item(g, actions.as_deref(), out))
                    .collect();
                entries(ui, cx, popup, &items, actions.as_deref_mut(), out);
            }
            if let Some(brand) = badge {
                separator(ui, cx);
                let r = entry(ui, cx, popup, &Entry::submenu(&about(brand)));
                submenu(cx).show(ui, &r, |ui| {
                    body(ui, cx, |ui| {
                        if let Some(head) = extra.as_mut().and_then(|e| e.menu.as_mut()) {
                            head(ui);
                            ui.separator();
                        }
                        let channel = extra.as_ref().and_then(|e| e.channel.as_deref());
                        app_menu_of(brand).channel(channel).contents(ui);
                    });
                });
            }
            if let Some(e) = extra.as_mut()
                && let Some(b) = e.beside.as_mut()
            {
                separator(ui, cx);
                caption(ui, cx, e.label);
                ui.horizontal(|ui| {
                    ui.add_space(cx.tokens.space.m);
                    (b.add)(ui);
                });
            }
            for item in left.iter_mut().chain(right.iter_mut()) {
                separator(ui, cx);
                caption(ui, cx, item.label);
                ui.horizontal(|ui| {
                    ui.add_space(cx.tokens.space.m);
                    (item.add)(ui);
                });
            }
            separator(ui, cx);
            let e = Entry {
                label: PALETTE_ENTRY.to_owned(),
                keys: palette,
                icon: Some(ph::MAGNIFYING_GLASS.into()),
                ..Entry::default()
            };
            if entry(ui, cx, popup, &e).clicked() {
                fire(actions, PALETTE_ACTION, out);
                ui.close();
            }
        });
    });
}

/// The document tabs' fold menu on `anchor`: every document, the focused one checked, each with its folder and
/// state on hover. Returns the index of the one picked.
pub(crate) fn doc_menu(
    ui: &mut Ui,
    cx: &Ctx,
    anchor: &Response,
    tabs: &super::DocTabs<'_>,
) -> Option<usize> {
    let popup = Popup::default_response_id(anchor);
    open_by_keys(ui, anchor, popup);
    let mut picked = None;
    menu_popup(anchor, cx).show(|ui| {
        body(ui, cx, |ui| picked = doc_entries(ui, cx, popup, tabs));
    });
    picked
}

/// The context menu of the tab `anchor` of document `d`: the app's entries ([`super::DocTabs::menu`]), each
/// disabled with why where it cannot be used on `d`; the id of the one picked. Nothing without entries.
pub(crate) fn doc_tab_menu(
    cx: &Ctx,
    anchor: &Response,
    tabs: &super::DocTabs<'_>,
    d: &super::DocTab<'_>,
) -> Option<String> {
    if tabs.menu.is_empty() {
        return None;
    }
    let mut picked = None;
    Popup::context_menu(anchor)
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .frame(Frame::NONE.inner_margin(cx.tokens.space.s))
        .show(|ui| {
            body(ui, cx, |ui| {
                let owner = Popup::default_response_id(anchor);
                for m in &tabs.menu {
                    let e = Entry {
                        label: m.label.to_owned(),
                        disabled: d.off_why(m).map(str::to_owned),
                        help: m.tooltip.unwrap_or_default().to_owned(),
                        ..Entry::default()
                    };
                    if entry(ui, cx, owner, &e).clicked() {
                        picked = Some(m.id.to_owned());
                        ui.close();
                    }
                }
            });
        });
    picked
}

/// Every document as an entry of the menu `owner`, the focused one checked; the index of the one picked.
fn doc_entries(ui: &mut Ui, cx: &Ctx, owner: Id, tabs: &super::DocTabs<'_>) -> Option<usize> {
    let mut picked = None;
    for (i, d) in tabs.tabs.iter().enumerate() {
        let mut help = super::parts::document_whole(d.name, d.path, d.dirty);
        if let Some((text, why)) = d.tag {
            help.push_str(&format!("\n{text}: {why}"));
        }
        let e = Entry {
            label: d.name.to_owned(),
            checked: Some(tabs.focused == Some(d.id)),
            help,
            ..Entry::default()
        };
        if entry(ui, cx, owner, &e).clicked() {
            picked = Some(i);
            ui.close();
        }
    }
    picked
}

/// The label of the folded badge's entry: the app's name and version.
pub(crate) fn about(brand: &Brand<'_>) -> String {
    format!("About {} {}", brand.name, brand.info.version)
}

/// A folded global action as a menu item; an unknown id is a [`Problem`].
fn global_item(id: &str, actions: Option<&Actions>, out: &mut TopBarOutput) -> Option<MenuItem> {
    let found = actions
        .and_then(|a| a.get(id))
        .map(|s| MenuItem::Action(s.action.id()));
    if found.is_none() {
        out.problems.push(Problem::UnknownAction(id.to_owned()));
    }
    found
}

/// Fires `id` from a menu; a refusal is kept in `out`.
fn fire(actions: Option<&mut Actions>, id: &str, out: &mut TopBarOutput) {
    match actions {
        Some(a) => {
            if let Err(e) = a.trigger(id, Source::Menu) {
                out.refused.push(e);
            }
        }
        None => out.problems.push(Problem::UnknownAction(id.to_owned())),
    }
}

/// The id a submenu opened from entry `r` has.
fn submenu_of(r: &Response) -> Id {
    SubMenu::id_from_widget_id(r.id)
}

/// A menu popup under `anchor`, framed by [`body`].
fn menu_popup<'a>(anchor: &Response, cx: &Ctx) -> Popup<'a> {
    Popup::menu(anchor)
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .frame(Frame::NONE.inner_margin(cx.tokens.space.s))
}

/// The gap egui's `SubMenu` leaves between a menu's edge and its submenu's, beyond the frames' margins
/// (egui 0.38, `containers/menu.rs`).
const SUBMENU_SEAM: f32 = 2.0;

/// Makes [`Frame::menu`] of `style` room only, without a fill, a line or a shadow: [`body`] draws those.
fn frame_nothing(style: &mut Style, t: &Tokens) {
    style.visuals.window_fill = Color32::TRANSPARENT;
    style.visuals.window_stroke = egui::Stroke::NONE;
    style.visuals.popup_shadow = egui::Shadow::NONE;
    style.visuals.menu_corner_radius = egui::CornerRadius::same(t.radius.m);
    style.spacing.menu_margin = egui::Margin::same(t.space.s as i8);
}

/// A submenu whose own frame draws nothing. egui takes that frame from the style of the [`MenuConfig`], not from the
/// menu it is opened in.
fn submenu(cx: &Ctx) -> SubMenu {
    let t = cx.tokens.clone();
    let style = StyleModifier::new(move |s| {
        menu_style(s);
        frame_nothing(s, &t);
    });
    SubMenu::new().config(MenuConfig::new().style(style))
}

/// A menu's contents on a crisp ground: a whole-pixel shadow, `surface_raised` with a one pixel `line`,
/// under whatever `add` draws. Submenus opened inside get the same frame.
///
/// The ground holds the pointer: egui's hit test lets the hover through to the layers below wherever no
/// widget of the menu covers the pointer's interact radius, which is along every edge and in the seam the
/// pointer crosses into a submenu. Tabs, panel edges and the bar's grip under the menu then lit up while the
/// pointer moved over it (CHR-31).
fn body(ui: &mut Ui, cx: &Ctx, add: impl FnOnce(&mut Ui)) {
    let t = &cx.tokens;
    // Claimed before the entries so it sits under them in the layer: the entries keep the hover and clicks.
    let hold = ui.scope_id().with("ve_theme::topbar::menu_ground");
    ui.interact(
        Rect::from_min_size(ui.min_rect().min, vec2(0.0, 0.0)),
        hold,
        Sense::hover(),
    );
    let painter = ui.ctx().layer_painter(ui.layer_id());
    let ground = painter.add(Shape::Noop);
    {
        let s = ui.style_mut();
        frame_nothing(s, t);
        s.spacing.item_spacing = vec2(t.space.s, 0.0);
    }
    ui.set_min_width(t.chrome.menu_width_min);
    add(ui);
    let width = ui.min_rect().width();
    ui.data_mut(|d| d.insert_temp(width_key(ui), width));
    let rect = ui.min_rect().expand(t.space.s);
    // Out to the interact radius all round, and over the seam at the sides, where submenus open; never
    // further above, where the anchor is.
    let r = ui.style().interaction.interact_radius;
    ui.interact(
        rect.expand2(vec2(r + SUBMENU_SEAM, r)),
        hold,
        Sense::hover(),
    );
    let radius = f32::from(t.radius.m);
    let mut p = cx.pixels();
    p.shadow(ui.ctx(), rect, radius, t.shadow.popup);
    p.rounded(rect, radius, t.colors.surface_raised);
    p.outline(rect, radius, t.colors.line);
    painter.set(ground, p.finish());
}

/// Where a menu keeps its width: the widest entry of the last frame, so every row spans the menu.
fn width_key(ui: &Ui) -> Id {
    ui.scope_id().with("ve_theme::topbar::menu_width")
}

/// The menu's width as its widest entry left it last frame; at least its minimum.
fn menu_width(ui: &Ui) -> f32 {
    ui.data(|d| d.get_temp::<f32>(width_key(ui)))
        .unwrap_or(0.0)
        .max(ui.min_rect().width())
}

/// One entry as drawn.
#[derive(Default)]
struct Entry {
    label: String,
    keys: Vec<String>,
    icon: Option<Icon>,
    /// Why it cannot run now.
    disabled: Option<String>,
    checked: Option<bool>,
    destructive: bool,
    submenu: bool,
    help: String,
    /// A badge at the row's end.
    mark: Option<String>,
    /// Tells apart entries with the same label (a dynamic menu's keys).
    key: String,
}

impl Entry {
    fn submenu(name: &str) -> Self {
        Self {
            label: name.to_owned(),
            submenu: true,
            ..Self::default()
        }
    }
}

/// A menu's entries, in order; picking one fires its action and closes the menu.
fn entries(
    ui: &mut Ui,
    cx: &Ctx,
    owner: Id,
    items: &[MenuItem],
    mut actions: Option<&mut Actions>,
    out: &mut TopBarOutput,
) {
    for item in items {
        match item {
            MenuItem::Menu(node) => {
                let r = entry(ui, cx, owner, &Entry::submenu(&node.name));
                let sub = submenu_of(&r);
                submenu(cx).show(ui, &r, |ui| {
                    body(ui, cx, |ui| {
                        entries(ui, cx, sub, &node.items, actions.as_deref_mut(), out);
                    });
                });
            }
            MenuItem::Dynamic(id) => {
                let Some(acts) = actions.as_deref_mut() else {
                    continue;
                };
                for (key, e) in dynamic_entries(acts, id) {
                    if entry(ui, cx, owner, &e).clicked() {
                        if let Some(key) = key
                            && let Err(refused) = acts.trigger_entry(id, &key, Source::Menu)
                        {
                            out.refused.push(refused);
                        }
                        ui.close();
                    }
                }
            }
            MenuItem::Action(id) => {
                let Some(acts) = actions.as_deref_mut() else {
                    continue;
                };
                let Some(e) = action_entry(ui, acts, id, out) else {
                    continue;
                };
                if entry(ui, cx, owner, &e).clicked() {
                    fire(Some(acts), id, out);
                    ui.close();
                }
            }
        }
    }
}

/// The rows of the dynamic menu `id` with the key each gives back; one disabled row when it has no entries.
fn dynamic_entries(actions: &Actions, id: &str) -> Vec<(Option<String>, Entry)> {
    let Some(menu) = actions.dynamic(id) else {
        return Vec::new();
    };
    if menu.entry_list().is_empty() {
        let (label, why) = menu.empty_text();
        let e = Entry {
            label: label.to_owned(),
            disabled: Some(why.to_owned()),
            ..Entry::default()
        };
        return vec![(None, e)];
    }
    menu.entry_list()
        .iter()
        .map(|d| {
            let e = Entry {
                label: d.label().to_owned(),
                disabled: d.enabled().err().map(str::to_owned),
                help: d.tooltip_text().to_owned(),
                mark: d.mark_text().map(str::to_owned),
                key: d.key().to_owned(),
                ..Entry::default()
            };
            (Some(d.key().to_owned()), e)
        })
        .collect()
}

/// An action as a menu entry: title ("…" on a destructive one), its first key, its icon, why it is off. An
/// icon name no icon set has is a [`Problem`].
fn action_entry(ui: &Ui, actions: &Actions, id: &str, out: &mut TopBarOutput) -> Option<Entry> {
    let s = actions.get(id)?;
    let a = s.action;
    let mut label = a.title().to_owned();
    if a.is_destructive() && !label.ends_with('…') {
        label.push('…');
    }
    let icon = a.icon_name().and_then(Icon::named);
    if let (Some(name), None) = (a.icon_name(), icon) {
        out.problems.push(Problem::UnknownIcon {
            action: a.id(),
            icon: Some(name),
        });
    }
    Some(Entry {
        label,
        keys: s
            .keys
            .first()
            .map(|&k| super::parts::chord_keys(ui.ctx(), k))
            .unwrap_or_default(),
        icon,
        disabled: s.enabled.err().map(str::to_owned),
        checked: s.checked,
        destructive: a.is_destructive(),
        submenu: false,
        help: a.help_text().to_owned(),
        mark: None,
        key: String::new(),
    })
}

/// Draws one entry row (and its reason line when disabled) of the menu `owner`; the row's response.
fn entry(ui: &mut Ui, cx: &Ctx, owner: Id, e: &Entry) -> Response {
    let t = &cx.tokens;
    let c = &t.colors;
    let h = t.chrome.row;
    let gs = t.chrome.icon;
    let icon_col = gs + t.space.m;
    let label_w = cx.text_width(ui, &e.label, cx.font());
    let keys: Vec<&str> = e.keys.iter().map(String::as_str).collect();
    let chips = if keys.is_empty() {
        0.0
    } else {
        cx.chips(ui, 0.0, 0.0, &keys, false)
    };
    let mark = e
        .mark
        .as_ref()
        .map(|m| cx.galley(ui, m, mark_font(cx), c.text_muted));
    let mark_w = mark.as_ref().map_or(0.0, |g| g.size().x + t.space.m);
    let tail = if e.submenu {
        t.chrome.icon_small
    } else {
        chips + mark_w
    };
    let want = t.space.m + icon_col + label_w + t.space.xxl + tail + t.space.m;
    let w = want.max(menu_width(ui));
    let enabled = e.disabled.is_none();
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
    let r = ui.interact(rect, ui.scope_id().with(("entry", &e.label, &e.key)), sense);
    r.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, &e.label));
    take_focus(ui, owner, &r, &e.label, enabled);
    if e.submenu && r.clicked() && !r.clicked_by(egui::PointerButton::Primary) {
        want_focus(ui.ctx(), SubMenu::id_from_widget_id(r.id), "");
    }
    let open = e.submenu && sub_open(ui, &r);
    let look = if enabled && (open || r.hovered() || r.has_focus()) {
        Look::Hover
    } else {
        Look::Rest
    };
    let ink = if !enabled {
        c.off
    } else if e.destructive {
        c.crit
    } else {
        c.text
    };
    let cy = rect.center().y;
    cx.plate(ui, &r, rect, look);
    let icon_rect = Rect::from_min_size(pos2(rect.left() + t.space.m, cy - gs / 2.0), vec2(gs, gs));
    if e.checked == Some(true) {
        cx.icon(ui, ph::CHECK.into(), icon_rect, gs, ink);
    } else if let Some(icon) = e.icon {
        cx.icon(ui, icon, icon_rect, gs, c.text_muted);
    }
    if e.submenu {
        let s = t.chrome.icon_small;
        let chevron =
            Rect::from_min_size(pos2(rect.right() - t.space.m - s, cy - s / 2.0), vec2(s, s));
        cx.icon(ui, ph::CARET_RIGHT.into(), chevron, s, c.text_muted);
    }
    let g = cx.galley(ui, &e.label, cx.font(), ink);
    cx.paint_galley(ui, icon_rect.right() + t.space.m, cy, g);
    if !keys.is_empty() {
        cx.chips(ui, rect.right() - t.space.m, cy, &keys, true);
    }
    if let Some(g) = mark {
        let x = rect.right() - t.space.m - g.size().x;
        cx.paint_galley(ui, x, cy, g);
    }
    if let Some(why) = &e.disabled {
        let font = egui::FontId::proportional(t.type_scale.caption.size);
        let g = ui.painter().layout(
            why.clone(),
            font,
            c.text_muted,
            w - icon_col - 2.0 * t.space.m,
        );
        let (cr, cresp) = ui.allocate_exact_size(vec2(w, g.size().y + t.space.s), Sense::hover());
        cresp.widget_info(|| WidgetInfo::labeled(Role::Label, true, why));
        ui.painter().galley(
            cx.pixels()
                .snap_pos(pos2(cr.left() + t.space.m + icon_col, cr.top())),
            g,
            c.text_muted,
        );
        return r.on_hover_text(why);
    }
    if e.help.is_empty() {
        r
    } else {
        r.on_hover_text(&e.help)
    }
}

/// The font of an entry's badge.
fn mark_font(cx: &Ctx) -> egui::FontId {
    egui::FontId::proportional(cx.tokens.type_scale.caption.size)
}

/// Gives `r` the focus when its menu `owner` asked for this entry, or for its first one.
fn take_focus(ui: &Ui, owner: Id, r: &Response, label: &str, enabled: bool) {
    if !enabled {
        return;
    }
    let key = focus_key(owner);
    let wanted = ui.data(|d| d.get_temp::<String>(key));
    if wanted.is_some_and(|w| w.is_empty() || w == label) {
        ui.data_mut(|d| d.remove::<String>(key));
        r.request_focus();
    }
}

/// Whether the submenu of the entry `r` is open now.
fn sub_open(ui: &Ui, r: &Response) -> bool {
    let id = SubMenu::id_from_widget_id(r.id);
    MenuState::from_ui(ui, |state, _| state.open_item == Some(id))
}

/// A one pixel rule across the menu.
fn separator(ui: &mut Ui, cx: &Ctx) {
    let t = &cx.tokens;
    let (rect, _) = ui.allocate_exact_size(
        vec2(menu_width(ui), t.space.m + t.stroke.thin),
        Sense::hover(),
    );
    let mut p = cx.pixels();
    let y = rect.center().y;
    p.rect(
        Rect::from_min_max(pos2(rect.left(), y), pos2(rect.right(), y + p.px())),
        t.colors.line,
    );
    ui.painter().add(p.finish());
}

/// A small caption naming what is under it.
fn caption(ui: &mut Ui, cx: &Ctx, text: &str) {
    let t = &cx.tokens;
    let font = egui::FontId::proportional(t.type_scale.caption.size);
    let g = cx.galley(ui, text, font, t.colors.text_muted);
    let (rect, r) =
        ui.allocate_exact_size(vec2(menu_width(ui), g.size().y + t.space.s), Sense::hover());
    r.widget_info(|| WidgetInfo::labeled(Role::Label, true, text));
    cx.paint_galley(ui, rect.left() + t.space.m, rect.center().y, g);
}

/// A menu title's text in `rect`, its mnemonic `letter` underlined with a one pixel rule.
fn title_text(ui: &Ui, cx: &Ctx, rect: Rect, name: &str, letter: Option<char>, color: Color32) {
    let t = &cx.tokens;
    let g = cx.galley(ui, name, cx.font(), color);
    let x = rect.left() + t.space.m;
    let tr = cx.paint_galley(ui, x, rect.center().y, g);
    let Some(letter) = letter else {
        return;
    };
    let Some(at) = name
        .char_indices()
        .find(|(_, ch)| ch.to_ascii_uppercase() == letter)
        .map(|(i, _)| i)
    else {
        return;
    };
    let before = cx.text_width(ui, &name[..at], cx.font());
    let end = at + name[at..].chars().next().map_or(0, char::len_utf8);
    let upto = cx.text_width(ui, &name[..end], cx.font());
    let mut p = cx.pixels();
    let y = tr.bottom() - t.space.xs;
    p.rect(
        Rect::from_min_max(
            pos2(tr.left() + before, y),
            pos2(tr.left() + upto, y + p.px()),
        ),
        color,
    );
    ui.painter().add(p.finish());
}
