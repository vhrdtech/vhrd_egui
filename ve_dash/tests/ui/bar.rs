//! The bottom bar (CHR-5) through the egui_kittest harness: hover, click and keyboard as a person would, in
//! both themes and both densities. After an intended visual change:
//! `UPDATE_SNAPSHOTS=1 cargo test -p ve_dash --test ui bar::` and commit the PNGs under `tests/snapshots/`.

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use egui::{Key, Theme, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use ve_dash::{
    BarOutput, BarSettings, BottomBar, Clock, Item, Job, Jobs, Message, Messages, ProgressStrip,
};
use ve_theme::{Chrome, Density, Tokens, Tone};

const COMBOS: [(Theme, Density); 4] = [
    (Theme::Dark, Density::Comfortable),
    (Theme::Dark, Density::Compact),
    (Theme::Light, Density::Comfortable),
    (Theme::Light, Density::Compact),
];

#[derive(Clone, Copy)]
struct Cfg {
    width: f32,
    height: f32,
    theme: Theme,
    density: Density,
    ppp: f32,
}

impl Cfg {
    fn new(width: f32, theme: Theme, density: Density) -> Self {
        Self {
            width,
            height: 140.0,
            theme,
            density,
            ppp: 1.0,
        }
    }
}

struct App {
    settings: BarSettings,
    jobs: Jobs,
    messages: Messages,
    frame: String,
    trouble: bool,
    /// A wide right item that is no readout.
    wide: bool,
    out: Option<BarOutput>,
    action: Option<String>,
}

impl App {
    fn new(jobs: Jobs, messages: Messages) -> Self {
        Self {
            settings: BarSettings::default(),
            jobs,
            messages,
            frame: "4.2 ms".into(),
            trouble: false,
            wide: false,
            out: None,
            action: None,
        }
    }

    /// The bar of frame C1; with `trouble` the lost link, a paused recording and a frame time over budget.
    fn bar(&mut self, ui: &mut egui::Ui) {
        let bar_h = Tokens::of_ui(ui).chrome.bottom_bar;
        ui.add_space(ui.available_height() - bar_h);
        let (link, rec) = if self.trouble {
            (
                Item::link(Tone::Crit, "disconnected 4 s ago"),
                Item::recording("00:12:04", "1.2 GB").paused(),
            )
        } else {
            (
                Item::link(Tone::Good, "dev0 · USB · 12 Mbit/s"),
                Item::recording("00:12:04", "1.2 GB"),
            )
        };
        let frame = Item::readout("frame", "frame", &self.frame, 7);
        let frame = if self.trouble {
            frame.tone(Tone::Warn)
        } else {
            frame
        };
        let mut bar = BottomBar::new(&mut self.settings, &self.jobs, &self.messages)
            .left(link)
            .left(rec)
            .right(Item::readout("cursor", "", "0.452 800 s", 12))
            .right(Item::readout("selection", "Δ", "23.5 ms · 41", 12))
            .right(Item::readout("memory", "", "412 MB", 7).hover("Memory in use by the process"))
            .right(frame);
        if self.wide {
            bar = bar.right(Item::text(
                "a right item that is not a readout and quite wide",
            ));
        }
        let out = bar.show(ui);
        if out.action.is_some() {
            self.action = out.action.clone();
        }
        self.out = Some(out);
    }
}

fn harness_with(cfg: Cfg, jobs: Jobs, messages: Messages) -> Harness<'static, App> {
    let theme = cfg.theme;
    let mut h = Harness::builder()
        .with_context_setup(ve_theme::setup)
        .with_size(vec2(cfg.width, cfg.height))
        .with_theme(theme)
        .with_pixels_per_point(cfg.ppp)
        .build_ui_state(
            move |ui, app: &mut App| {
                let tokens = Tokens::of_ui(ui);
                ui.painter()
                    .rect_filled(ui.ctx().viewport_rect(), 0.0, tokens.colors.bg);
                app.bar(ui);
            },
            App::new(jobs, messages),
        );
    // Fonts and tokens first, then forget what the first frame learned with the default ones.
    for t in [Theme::Dark, Theme::Light] {
        let mut tokens = Tokens::for_theme(t);
        tokens.chrome = Chrome::for_density(cfg.density);
        tokens.apply(&h.ctx, t);
    }
    ve_dash::reset_steady(&h.ctx);
    h.run();
    h
}

fn harness(cfg: Cfg) -> Harness<'static, App> {
    harness_with(cfg, Jobs::default(), Messages::default())
}

fn out(h: &Harness<'_, App>) -> BarOutput {
    h.state().out.clone().expect("the bar ran")
}

fn item_rect(h: &Harness<'_, App>, id: &str) -> egui::Rect {
    out(h)
        .items
        .iter()
        .find(|(i, _)| i == id)
        .map(|(_, r)| *r)
        .unwrap_or_else(|| panic!("no item {id}"))
}

fn full_app(h: &mut Harness<'_, App>) {
    let app = h.state_mut();
    app.messages
        .push(Message::new(Tone::Warn, "Clock drift 3 ms"));
    app.messages
        .push(Message::new(Tone::Warn, "Buffer 80 % full"));
    app.messages.push(
        Message::new(Tone::Crit, "CRC error on can0 at 0.4528 s")
            .action("Go to item", "goto.error"),
    );
}

fn right_click_item(h: &mut Harness<'_, App>, id: &str) {
    let pos = item_rect(h, id).center();
    right_click(h, pos);
}

fn right_click(h: &mut Harness<'_, App>, pos: egui::Pos2) {
    h.key_press(Key::Escape); // an earlier menu, left open by an accesskit click
    h.run();
    h.hover_at(pos);
    h.step();
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Secondary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
    }
    h.run();
}

/// A readout's width does not change with its value (design C: "so they never jump").
#[test]
fn a_readouts_width_does_not_change_with_its_value() {
    for (theme, density) in COMBOS {
        let mut h = harness(Cfg::new(1000.0, theme, density));
        let before = item_rect(&h, "frame");
        let cursor = item_rect(&h, "cursor");
        for value in ["0.1 ms", "99.9 ms", "4 ms", "16.7 ms"] {
            h.state_mut().frame = value.into();
            h.run();
            assert_eq!(
                before,
                item_rect(&h, "frame"),
                "the readout moved at {value}"
            );
            assert_eq!(
                cursor,
                item_rect(&h, "cursor"),
                "a neighbour moved at {value}"
            );
        }
    }
}

/// Learned widths follow the density: a compact bar is as wide as one that was compact from the start.
#[test]
fn learned_widths_follow_a_change_of_density() {
    let compact = harness(Cfg::new(1000.0, Theme::Dark, Density::Compact));
    let want = item_rect(&compact, "frame").width();
    let mut h = harness(Cfg::new(1000.0, Theme::Dark, Density::Comfortable));
    assert!(item_rect(&h, "frame").width() > want);
    let mut tokens = Tokens::dark();
    tokens.chrome = Chrome::for_density(Density::Compact);
    tokens.apply(&h.ctx, Theme::Dark);
    h.run();
    assert_eq!(item_rect(&h, "frame").width(), want);
}

/// At any width the bar fits: nothing leaves the bar, no two items overlap; at 1600 px nothing folds.
#[test]
fn the_ladder_ends_in_a_state_that_fits_any_width() {
    for (theme, density) in COMBOS {
        for width in [240.0, 320.0, 480.0, 540.0, 800.0, 900.0, 1600.0] {
            let mut h = harness(Cfg::new(width, theme, density));
            full_app(&mut h);
            let _job = h.state().jobs.start("Spectrogram L3");
            h.run();
            let o = out(&h);
            for (id, r) in &o.items {
                assert!(
                    o.rect.contains_rect(*r),
                    "{id} leaves the bar at {width} px {density:?}: {r:?} not in {:?}",
                    o.rect
                );
            }
            for (i, (a_id, a)) in o.items.iter().enumerate() {
                for (b_id, b) in &o.items[i + 1..] {
                    assert!(
                        !a.shrink(0.5).intersects(b.shrink(0.5)),
                        "{a_id} {a:?} and {b_id} {b:?} overlap at {width} px {density:?}"
                    );
                }
            }
            if width >= 1600.0 {
                assert_eq!(o.folded, 0);
            }
        }
    }
}

/// Narrower never folds fewer.
#[test]
fn narrower_bars_fold_more() {
    let mut last = 0;
    for width in [1600.0, 1200.0, 900.0, 640.0, 480.0, 320.0, 240.0] {
        let mut h = harness(Cfg::new(width, Theme::Dark, Density::Comfortable));
        full_app(&mut h);
        let _job = h.state().jobs.start("Spectrogram L3");
        h.run();
        let folded = out(&h).folded;
        assert!(
            folded >= last,
            "{width} px folded {folded}, wider folded {last}"
        );
        last = folded;
    }
    assert!(last > 0);
}

/// At 900 px with the C1 contents the readouts start to fold; the fold lists what it holds.
#[test]
fn collapses_at_900_px_and_lists_what_folded() {
    let mut h = harness(Cfg::new(900.0, Theme::Dark, Density::Comfortable));
    full_app(&mut h);
    let _job = h.state().jobs.start("Spectrogram L3");
    h.run();
    assert!(
        out(&h).folded > 0,
        "the C1 contents do not fit 900 px whole"
    );
    h.get_by_label_contains("more items").click();
    h.run();
    h.get_by_label_contains("0.452 800 s");
}

/// At 240 and 320 px the left items sit in the fold and keep what they can do, by mouse: the history's action,
/// the job's Cancel; the popover fits the window.
#[test]
fn folded_items_keep_what_they_can_do_by_mouse() {
    for (theme, density) in COMBOS {
        for width in [240.0, 320.0] {
            let mut cfg = Cfg::new(width, theme, density);
            cfg.height = 400.0;
            let mut h = harness(cfg);
            full_app(&mut h);
            let job = h.state().jobs.start("Spectrogram L3");
            h.run();
            h.get_by_label_contains("more items").click();
            h.run();
            let go = h.get_by_label("Go to item");
            let r = go.rect();
            assert!(
                r.min.x >= 0.0 && r.max.x <= width,
                "the popover leaves a {width} px window: {r:?}"
            );
            h.get_by_label("Clock drift 3 ms");
            h.get_by_label("Cancel");
            go.click();
            h.run();
            assert_eq!(
                h.state().action.as_deref(),
                Some("goto.error"),
                "{width} px {density:?}"
            );
            h.get_by_label_contains("more items").click();
            h.run();
            h.get_by_label("Cancel").click();
            h.run();
            assert!(
                job.cancelled(),
                "Cancel in the fold at {width} px {density:?}"
            );
        }
    }
}

/// The same by keyboard: Tab reaches the fold, Enter opens it with the focus inside, Enter on the action acts and closes it,
/// the focus is back on the fold.
#[test]
fn folded_items_keep_what_they_can_do_by_keyboard() {
    for (theme, density) in COMBOS {
        for width in [240.0, 320.0] {
            let mut h = harness(Cfg::new(width, theme, density));
            full_app(&mut h);
            let _job = h.state().jobs.start("Spectrogram L3");
            h.run();
            h.get_by_label_contains("more items").focus();
            h.run();
            let marker = h
                .ctx
                .memory(|m| m.focused())
                .expect("the fold has the focus");
            h.key_press(Key::Enter);
            h.run();
            let inside = h
                .ctx
                .memory(|m| m.focused())
                .expect("the focus moved into the popover");
            assert_ne!(inside, marker, "{width} px {density:?}");
            h.key_press(Key::Enter); // the first action: "Go to item"
            h.run();
            assert_eq!(
                h.state().action.as_deref(),
                Some("goto.error"),
                "{width} px {density:?}"
            );
            assert!(
                h.query_by_label("Go to item").is_none(),
                "the action closed the popover at {width} px"
            );
            assert_eq!(
                h.ctx.memory(|m| m.focused()),
                Some(marker),
                "the focus is back on the fold at {width} px"
            );
        }
    }
}

/// An item that cannot be a readout still folds: the fold item is on the bar at every width.
#[test]
fn every_item_can_fold_and_the_fold_stays_on_the_bar() {
    for (theme, density) in COMBOS {
        for width in [240.0, 320.0, 480.0] {
            let mut h = harness(Cfg::new(width, theme, density));
            h.state_mut().wide = true;
            full_app(&mut h);
            h.run();
            let o = out(&h);
            let fold = item_rect(&h, "fold");
            assert!(
                o.rect.contains_rect(fold),
                "the fold leaves the bar at {width} px: {fold:?}"
            );
            for (id, r) in &o.items {
                assert!(
                    o.rect.contains_rect(*r),
                    "{id} leaves the bar at {width} px: {r:?}"
                );
            }
        }
    }
}

/// The vernier never runs through an item: items sit under the strip.
#[test]
fn items_sit_below_the_strip() {
    for (theme, density) in COMBOS {
        for strip in [ProgressStrip::Vernier, ProgressStrip::Plain] {
            let mut h = harness(Cfg::new(900.0, theme, density));
            h.state_mut().settings.strip = strip;
            let job = h.state().jobs.start("Spectrogram L3");
            job.set(0.3);
            h.run();
            let o = out(&h);
            let tokens = Tokens::of(&h.ctx, theme);
            let room = match strip {
                ProgressStrip::Vernier => tokens.stroke.thick + tokens.space.s,
                _ => tokens.stroke.thick,
            };
            for (id, r) in &o.items {
                assert!(
                    r.top() >= o.rect.top() + room - 0.01,
                    "{strip:?}: {id} reaches into the strip: {r:?}"
                );
            }
        }
    }
}

/// With no progress to show, no room is kept for the strip: the items sit centred in the bar, with or without a job.
#[test]
fn items_sit_centred_without_a_strip() {
    for (theme, density) in COMBOS {
        let mut h = harness(Cfg::new(900.0, theme, density));
        let _job = h.state().jobs.start("Spectrogram L3");
        h.run();
        let o = out(&h);
        assert!(o.progress.is_none(), "the job does not know its progress");
        let px = 1.0 / h.ctx.pixels_per_point();
        for (id, r) in &o.items {
            let (above, below) = (r.top() - o.rect.top(), o.rect.bottom() - r.bottom());
            assert!(
                (above - below).abs() <= px + 0.01,
                "{id} sits {above} below the top and {below} above the bottom: {r:?}"
            );
        }
    }
}

/// A readout that met a longer value keeps the room: a shorter one after it does not shrink the cell.
#[test]
fn a_longer_value_widens_a_readout_for_good() {
    let mut h = harness(Cfg::new(1200.0, Theme::Dark, Density::Comfortable));
    let before = item_rect(&h, "frame").width();
    h.state_mut().frame = "123456.7 ms".into();
    h.run();
    let wide = item_rect(&h, "frame").width();
    assert!(wide > before);
    h.state_mut().frame = "4 ms".into();
    h.run();
    assert_eq!(item_rect(&h, "frame").width(), wide);
}

/// Nothing of the bar is painted outside its rectangle: where an item is cut by a window narrower than the
/// fold item, the clip is the bar's.
#[test]
fn the_bar_is_clipped_to_its_rectangle() {
    let mut h = harness(Cfg::new(30.0, Theme::Dark, Density::Comfortable));
    full_app(&mut h);
    h.run();
    let bar = out(&h).rect;
    let mut cut = 0;
    for s in &h.output().shapes {
        // The test page's own ground fill is not the bar's.
        if s.shape.visual_bounding_rect().height() > 2.0 * bar.height() {
            continue;
        }
        if !bar
            .expand(0.5)
            .contains_rect(s.shape.visual_bounding_rect())
            && s.clip_rect.width() < 1000.0
        {
            cut += 1;
            assert!(
                bar.expand(0.5).contains_rect(s.clip_rect),
                "a shape past the bar is clipped to {:?}",
                s.clip_rect
            );
        }
    }
    assert!(cut > 0, "the test must have something to clip");
}

/// Hovering a readout says what it is.
#[test]
fn hovering_a_readout_shows_its_tooltip() {
    for (theme, density) in COMBOS {
        let mut h = harness(Cfg::new(1000.0, theme, density));
        h.hover_at(item_rect(&h, "memory").center());
        for _ in 0..8 {
            h.step();
        }
        assert!(h.query_by_label("Memory in use by the process").is_some());
    }
}

/// Hovering the strip names each running job with its percent, "progress unknown" for one with none yet; in
/// vernier mode it also says the bar's context menu switches it.
#[test]
fn hovering_the_strip_lists_jobs_and_how_to_read_it() {
    for (theme, density) in COMBOS {
        let mut h = harness(Cfg::new(1000.0, theme, density));
        let job = h.state().jobs.start("Spectrogram L3");
        job.set(0.01); // at or under ETA_MIN_FRACTION: no "time left" noise in the text
        let pending = h.state().jobs.start("Waiting job");
        h.run();
        let rect = out(&h).rect;
        let pos = egui::pos2(rect.center().x, rect.top() + 1.0);
        h.hover_at(pos);
        for _ in 0..8 {
            h.step();
        }
        assert!(
            h.query_by_label_contains("Spectrogram L3: 1 %").is_some(),
            "the strip's hover names the job and its percent"
        );
        assert!(
            h.query_by_label_contains("Waiting job: progress unknown")
                .is_some(),
            "a job with no fraction yet reads as unknown, not stuck"
        );
        assert!(
            h.query_by_label_contains("right-click").is_none(),
            "plain mode says nothing about reading a scale"
        );

        h.state_mut().settings.strip = ProgressStrip::Vernier;
        for _ in 0..8 {
            h.step();
        }
        assert!(
            h.query_by_label_contains("Spectrogram L3: 1 %").is_some(),
            "vernier mode still names the job"
        );
        assert!(
            h.query_by_label_contains("right-click the bar to switch it")
                .is_some(),
            "vernier mode says the strip can be switched"
        );
        drop(job);
        drop(pending);
    }
}

/// The settings are on the bar's context menu, on bare ground and on an item of a full bar alike: each entry
/// sets what it names, and a readout's own entry comes first.
#[test]
fn the_context_menu_works_on_the_ground_and_on_items() {
    for (theme, density) in COMBOS {
        let mut h = harness(Cfg::new(900.0, theme, density));
        full_app(&mut h);
        let _job = h.state().jobs.start("Spectrogram L3");
        h.run();
        // On the messages item, which no free ground is near.
        right_click_item(&mut h, "messages");
        h.get_by_label("Plain line").click_accesskit(); // a radio: the pointer click misses its node here
        h.run();
        assert_eq!(h.state().settings.strip, ProgressStrip::Plain);
        right_click_item(&mut h, "messages");
        h.get_by_label("Off").click_accesskit(); // a radio: the pointer click misses its node here
        h.run();
        assert_eq!(h.state().settings.strip, ProgressStrip::Off);
        right_click_item(&mut h, "messages");
        h.get_by_label("Vernier").click_accesskit(); // a radio: the pointer click misses its node here
        h.run();
        assert_eq!(h.state().settings.strip, ProgressStrip::Vernier);
        // On a readout: its own "Hide" entry.
        right_click_item(&mut h, "frame");
        h.get_by_label("Hide frame").click();
        h.run();
        assert!(!h.state().settings.shows("frame"));
        assert!(
            h.query_by_label("frame 4.2 ms").is_none(),
            "the readout is gone"
        );
        // And back, from the list.
        right_click_item(&mut h, "messages");
        h.get_by_label("frame").click();
        h.run();
        assert!(h.state().settings.shows("frame"));
    }
}

/// Tab reaches the bar, the arrows move between items, Enter opens the messages popover, its action is returned.
#[test]
fn keyboard_walks_the_items_and_enter_opens_messages() {
    for (theme, density) in COMBOS {
        let mut h = harness(Cfg::new(1000.0, theme, density));
        full_app(&mut h);
        h.run();
        h.key_press(Key::Tab);
        h.run();
        h.key_press(Key::ArrowRight); // recording
        h.run();
        h.key_press(Key::ArrowRight); // messages
        h.run();
        h.key_press(Key::Enter);
        h.run();
        h.get_by_label("Go to item").click();
        h.run();
        assert_eq!(h.state().action.as_deref(), Some("goto.error"));
    }
}

/// The popover lists the session's messages, newest first, with their age from the injected clock.
#[test]
fn the_messages_popover_lists_the_history_with_ages() {
    let t = Arc::new(AtomicU32::new(0f32.to_bits()));
    let clock: Clock = {
        let t = t.clone();
        Arc::new(move || f32::from_bits(t.load(Ordering::Relaxed)))
    };
    for (theme, density) in COMBOS {
        t.store(0f32.to_bits(), Ordering::Relaxed);
        let mut h = harness_with(
            Cfg::new(1000.0, theme, density),
            Jobs::with_clock(clock.clone()),
            Messages::with_clock(clock.clone()),
        );
        full_app(&mut h);
        t.store(15f32.to_bits(), Ordering::Relaxed);
        h.run();
        h.get_by_label_contains("Messages: 1 errors, 2 warnings")
            .click();
        h.run();
        h.get_by_label("Clock drift 3 ms");
        h.get_by_label("Buffer 80 % full");
        assert_eq!(h.get_all_by_label("-15s").count(), 3);
    }
}

/// Frames the list takes to glide to a message.
const SCROLL_STEPS: usize = 12;

/// The warnings the bar counts.
fn warnings(h: &Harness<'_, App>) -> usize {
    (0..=ve_dash::MESSAGES_MAX)
        .find(|n| {
            let counts = format!("Messages: 0 errors, {n} warnings");
            h.query_by_label_contains(&counts).is_some()
        })
        .expect("the bar counts the warnings")
}

/// Clicks the messages item, which opens or closes the list.
fn toggle_messages(h: &mut Harness<'_, App>) {
    h.get_by_label_contains("Messages: ").click();
    h.run();
}

/// A list longer than its popover: what lies below keeps counting until it is scrolled to, and stays in the history.
#[test]
fn a_long_list_counts_what_was_not_on_screen() {
    const PUSHED: usize = 40;
    for (theme, density) in COMBOS {
        let mut cfg = Cfg::new(1000.0, theme, density);
        cfg.height = 300.0;
        let mut h = harness(cfg);
        for i in 0..PUSHED {
            let warning = Message::new(Tone::Warn, format!("warning {i}"));
            h.state().messages.push(warning);
        }
        h.run();
        assert_eq!(warnings(&h), PUSHED, "nothing was on screen yet");

        toggle_messages(&mut h);
        let mut left = warnings(&h);
        assert!(0 < left && left < PUSHED, "the rows on screen are seen");
        let window = h.ctx.content_rect();
        let link = h.get_by_label(&format!("{left} more not seen")).rect();
        assert!(window.contains_rect(link), "the link shows: {link}");
        h.run_steps(5);
        assert_eq!(warnings(&h), left, "an open list marks no row by itself");

        toggle_messages(&mut h);
        assert_eq!(warnings(&h), left, "a closed one neither");
        toggle_messages(&mut h);
        while left > 0 {
            h.get_by_label(&format!("{left} more not seen")).click();
            h.run_steps(SCROLL_STEPS);
            let now = warnings(&h);
            assert!(now < left, "a click brings the next ones on screen");
            left = now;
        }
        assert!(h.query_by_label_contains("more not seen").is_none());
        assert_eq!(h.state().messages.len(), PUSHED, "seen messages stay");
    }
}

/// A lasting message counts, seen or not, until its handle says how it ended; then its action is gone too.
#[test]
fn a_lasting_message_counts_until_it_is_changed() {
    let mut h = harness(Cfg::new(1000.0, Theme::Dark, Density::Comfortable));
    let waits = Message::new(Tone::Warn, "Claude waits").action("Answer", "answer.1");
    let handle = h.state().messages.push(waits.lasting());
    h.run();
    toggle_messages(&mut h);
    h.get_by_label("Answer");
    assert!(h.query_by_label_contains("more not seen").is_none());
    assert_eq!(warnings(&h), 1, "it was on screen and still waits");

    handle.change(Message::new(Tone::Neutral, "Claude: approved"));
    h.run();
    assert_eq!(warnings(&h), 0);
    h.get_by_label("Claude: approved");
    assert!(h.query_by_label("Answer").is_none());
    handle.withdraw();
    h.run();
    h.get_by_label("No messages in this session.");
}

/// Folded away on a narrow bar, the list still marks only the rows on screen.
#[test]
fn the_folded_list_counts_what_was_not_on_screen() {
    let mut h = harness(Cfg::new(80.0, Theme::Dark, Density::Comfortable));
    for i in 0..40 {
        let warning = Message::new(Tone::Warn, format!("warning {i}"));
        h.state().messages.push(warning);
    }
    h.run();
    h.get_by_label_contains("more items").click();
    h.run();
    h.get_by_label_contains("more not seen").click();
    h.run_steps(SCROLL_STEPS);
    let rest = h.get_by_label_contains("more not seen");
    assert!(h.ctx.content_rect().contains_rect(rest.rect()));
}

/// One job shows its name; two fold into "2 jobs" and the strip shows their mean; the popover says the time
/// left from the clock and cancels one.
#[test]
fn jobs_fold_show_a_mean_and_cancel() {
    let t = Arc::new(AtomicU32::new(0f32.to_bits()));
    let clock: Clock = {
        let t = t.clone();
        Arc::new(move || f32::from_bits(t.load(Ordering::Relaxed)))
    };
    for (theme, density) in COMBOS {
        t.store(0f32.to_bits(), Ordering::Relaxed);
        let mut h = harness_with(
            Cfg::new(1000.0, theme, density),
            Jobs::with_clock(clock.clone()),
            Messages::default(),
        );
        t.store(50f32.to_bits(), Ordering::Relaxed); // the clock is not at zero when the jobs start
        let a = h.state().jobs.start("Spectrogram L3");
        a.set(0.2);
        h.run();
        h.get_by_label("Spectrogram L3");
        let b = h.state().jobs.start("Export");
        b.set(0.6);
        t.store(80f32.to_bits(), Ordering::Relaxed);
        h.run();
        let mean = out(&h).progress.expect("two jobs know their progress");
        assert!(
            (mean - 0.4).abs() < 1e-6,
            "the mean of 0.2 and 0.6 is 0.4, got {mean}"
        );
        h.get_by_label("2 jobs").click();
        h.run();
        h.get_by_label("Export");
        h.get_by_label("20 s left"); // 30 s for 60 %
        assert!(!b.cancelled());
        let cancels = h.get_all_by_label("Cancel");
        cancels.last().expect("a Cancel per job").click();
        h.run();
        assert!(b.cancelled() && !a.cancelled());
        drop((a, b));
        h.run();
        assert!(h.query_by_label("2 jobs").is_none());
    }
}

/// A job that cannot be cancelled shows its progress with no Cancel button; the reason sits in its tooltip
/// (CHR-41).
#[test]
fn an_uncancellable_job_shows_no_cancel() {
    let mut cfg = Cfg::new(320.0, Theme::Dark, Density::Comfortable);
    cfg.height = 400.0;
    let mut h = harness(cfg);
    full_app(&mut h);
    let job = h
        .state()
        .jobs
        .start("Save")
        .uncancellable("saving cannot be interrupted safely");
    h.run();
    h.get_by_label_contains("more items").click();
    h.run();
    assert!(
        h.query_by_label("Cancel").is_none(),
        "an uncancellable job offers no Cancel"
    );
    let eta = h.get_by_label("time left unknown"); // unique to the job's row in the open popover
    let pos = eta.rect().center();
    h.hover_at(pos);
    for _ in 0..8 {
        h.step();
    }
    assert!(
        h.query_by_label("saving cannot be interrupted safely")
            .is_some(),
        "the reason shows in the job's tooltip"
    );
    drop(job);
}

/// An app's popover follows its content: rows that come after it opened are all shown, more rows than fit scroll
/// inside the window, and it shrinks again when they go.
#[test]
fn a_popover_grows_and_shrinks_with_its_content() {
    let mut h = Harness::builder()
        .with_context_setup(ve_theme::setup)
        .with_size(vec2(600.0, 400.0))
        .build_ui_state(
            |ui, rows: &mut usize| {
                ui.add_space(ui.available_height() - Tokens::of_ui(ui).chrome.bottom_bar);
                let (jobs, messages) = (Jobs::default(), Messages::default());
                BottomBar::new(&mut BarSettings::default(), &jobs, &messages)
                    .left(Item::popover("states", "States"))
                    .content("states", |ui| {
                        for i in 0..*rows {
                            ui.label(format!("row {i}"));
                        }
                    })
                    .show(ui);
            },
            1,
        );
    h.run();
    h.get_by_label_contains("States").click();
    h.run();
    let first = h.get_by_label("row 0").rect();
    let last = |h: &Harness<'_, usize>, i: usize| h.get_by_label(&format!("row {i}")).rect();
    *h.state_mut() = 10;
    h.run();
    assert!(last(&h, 0).min.y < first.min.y, "the popover grew upwards");
    assert!(
        (last(&h, 9).max.y - first.max.y).abs() < 2.0,
        "row 9 stands where row 0 stood alone: {:?}, {first:?}",
        last(&h, 9)
    );
    *h.state_mut() = 100;
    h.run();
    assert!(last(&h, 0).min.y >= 0.0, "the popover stays in the window");
    assert!(last(&h, 99).min.y > 400.0, "the rest is scrolled to");
    *h.state_mut() = 1;
    h.run();
    assert!(
        (last(&h, 0).min.y - first.min.y).abs() < 2.0,
        "the popover shrank: {:?}, {first:?}",
        last(&h, 0)
    );
}

/// A job starting does not close an open popover or drop the focus: item ids do not depend on their place.
#[test]
fn a_job_starting_keeps_the_popover_and_the_focus() {
    let mut h = harness(Cfg::new(320.0, Theme::Dark, Density::Comfortable));
    h.get_by_label_contains("more items").click();
    h.run();
    h.get_by_label_contains("0.452 800 s");
    let _job = h.state().jobs.start("Export");
    h.run();
    h.get_by_label_contains("0.452 800 s");

    let mut h = harness(Cfg::new(1000.0, Theme::Dark, Density::Comfortable));
    h.get_by_label("412 MB").focus();
    h.run();
    let before = h.ctx.memory(|m| m.focused());
    assert!(before.is_some());
    let _job = h.state().jobs.start("Export");
    h.run();
    assert_eq!(h.ctx.memory(|m| m.focused()), before);
}

/// A huge newest message neither slows the bar nor leaves it; the history is bounded.
#[test]
fn a_huge_message_is_cut_for_the_bar() {
    let mut h = harness(Cfg::new(900.0, Theme::Dark, Density::Comfortable));
    h.state()
        .messages
        .push(Message::new(Tone::Crit, "x".repeat(200_000)));
    h.run();
    let o = out(&h);
    assert!(o.rect.contains_rect(item_rect(&h, "messages")));
    for _ in 0..(ve_dash::MESSAGES_MAX + 10) {
        h.state().messages.push(Message::new(Tone::Neutral, "m"));
    }
    assert_eq!(h.state().messages.len(), ve_dash::MESSAGES_MAX);
}

fn snapshot(
    cfg: Cfg,
    name: &str,
    prep: impl FnOnce(&mut Harness<'static, App>) -> Option<Job>,
) -> egui_kittest::SnapshotResults {
    let mut h = harness(cfg);
    let _job = prep(&mut h); // alive until the picture is taken
    h.run();
    h.snapshot(name);
    h.take_snapshot_results()
}

fn busy(h: &mut Harness<'static, App>) -> Option<Job> {
    full_app(h);
    let job = h.state().jobs.start("Spectrogram L3");
    job.set(0.42);
    Some(job)
}

fn short(width: f32, theme: Theme, density: Density, ppp: f32) -> Cfg {
    let bar = Chrome::for_density(density).bottom_bar;
    Cfg {
        width,
        height: bar + 24.0,
        theme,
        density,
        ppp,
    }
}

/// Frame C1: the bar at 900 px in both themes and densities, and at 2x.
#[test]
fn c1_snapshots() {
    let mut results = egui_kittest::SnapshotResults::new();
    for (theme, t) in [(Theme::Dark, "dark"), (Theme::Light, "light")] {
        for (density, d) in [
            (Density::Comfortable, "comfortable"),
            (Density::Compact, "compact"),
        ] {
            results.extend(snapshot(
                short(900.0, theme, density, 1.0),
                &format!("bar_c1_{t}_{d}"),
                busy,
            ));
        }
        results.extend(snapshot(
            short(900.0, theme, Density::Comfortable, 2.0),
            &format!("bar_c1_{t}_2x"),
            busy,
        ));
    }
}

/// Frame C2: the strip off, plain and vernier over the same bar.
#[test]
fn c2_snapshots() {
    let mut results = egui_kittest::SnapshotResults::new();
    for (theme, t) in [(Theme::Dark, "dark"), (Theme::Light, "light")] {
        for (strip, s) in [
            (ProgressStrip::Off, "off"),
            (ProgressStrip::Plain, "plain"),
            (ProgressStrip::Vernier, "vernier"),
        ] {
            results.extend(snapshot(
                short(900.0, theme, Density::Comfortable, 1.0),
                &format!("bar_c2_{s}_{t}"),
                |h| {
                    let job = busy(h);
                    h.state_mut().settings.strip = strip;
                    job
                },
            ));
        }
    }
}

/// The trouble row: the link lost, the recording paused, the frame time over budget, an error message.
#[test]
fn trouble_snapshots() {
    let mut results = egui_kittest::SnapshotResults::new();
    for (theme, t) in [(Theme::Dark, "dark"), (Theme::Light, "light")] {
        results.extend(snapshot(
            short(900.0, theme, Density::Comfortable, 1.0),
            &format!("bar_trouble_{t}"),
            |h| {
                full_app(h);
                h.state_mut().trouble = true;
                h.state_mut().frame = "21.4 ms".into();
                None
            },
        ));
    }
}

/// An item with the keyboard focus: the 1 px ring inside its edge.
#[test]
fn focus_snapshots() {
    let mut results = egui_kittest::SnapshotResults::new();
    for (theme, t) in [(Theme::Dark, "dark"), (Theme::Light, "light")] {
        results.extend(snapshot(
            short(900.0, theme, Density::Comfortable, 1.0),
            &format!("bar_focus_{t}"),
            |h| {
                let job = busy(h);
                h.key_press(Key::Tab);
                h.key_press(Key::ArrowRight);
                job
            },
        ));
    }
}

/// The narrow ladder: 480 and 320 px, where the left items fold into the fold.
#[test]
fn narrow_snapshots() {
    let mut results = egui_kittest::SnapshotResults::new();
    for (theme, t) in [(Theme::Dark, "dark"), (Theme::Light, "light")] {
        for width in [480.0, 320.0] {
            results.extend(snapshot(
                short(width, theme, Density::Comfortable, 1.0),
                &format!("bar_narrow_{width}_{t}"),
                busy,
            ));
        }
    }
}

/// The vernier strip at a few fractions, at twice the pixel density so each tick shows.
#[test]
fn vernier_snapshots() {
    let mut results = egui_kittest::SnapshotResults::new();
    for (theme, t) in [(Theme::Dark, "dark"), (Theme::Light, "light")] {
        for (f, name) in [(0.042, "004"), (0.42, "042"), (0.777, "078")] {
            results.extend(snapshot(
                short(600.0, theme, Density::Comfortable, 2.0),
                &format!("bar_vernier_{name}_{t}"),
                |h| {
                    full_app(h);
                    let job = h.state().jobs.start("Spectrogram L3");
                    job.set(f);
                    h.state_mut().settings.strip = ProgressStrip::Vernier;
                    Some(job)
                },
            ));
        }
    }
}
