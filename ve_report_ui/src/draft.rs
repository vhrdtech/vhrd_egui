//! The own report while the person looks at it, and the window that shows it.

use egui::{Label, Panel, Rect, ScrollArea, TextEdit, Ui};
#[cfg(not(target_arch = "wasm32"))]
use ve_basics::Repainter;
use ve_i18n::t;
use ve_theme::props::{Group, Switch, hint, notice};
use ve_theme::{ActionButton, Tokens, Tone, UiExt as _, loading};
use vhrd_report::limits::TEXT_BYTES_MAX;
#[cfg(not(target_arch = "wasm32"))]
use vhrd_report::{Address, Packed, Receipt};
use vhrd_report::{App, Body, Field, Issue, Kind, Part, Report, UtcSeconds, pack};

use crate::body::BodyView;
use crate::rows::Click;
use crate::sending::Sending;
#[cfg(not(target_arch = "wasm32"))]
use crate::sending::{Ended, SendFailure};
use crate::ways::{self, Request, SIDE_BY_SIDE_WIDTH_MIN, Stops, Way, Ways};
use crate::words::{
    Filled, MARK_CHARS_MAX, TITLE_CHARS_MAX, WORDS_CHARS_MAX, Words, hidden_characters, text_box,
};

/// The id of the part with the person's own words.
pub const WORDS: &str = "words";
/// The id of the picture's part.
pub const PICTURE: &str = "picture";
/// The id of the part with the versions, which go into an issue's address too.
pub const VERSIONS: &str = "versions";
/// The id of the part that says how to reach the person.
pub const CONTACT: &str = "contact";

/// Most characters of the address to answer to.
const CONTACT_CHARS_MAX: usize = 256;
/// How long nothing leaves after somebody else changed the report, seconds: a click on its way was meant for what stood
/// there before.
const LOOK_AGAIN: f64 = 2.0;
/// How much of its colour a part keeps that is off.
const OFF_OPACITY: f32 = 0.5;
/// Lower than this the ways out scroll with the parts instead of standing below them, points.
const PINNED_HEIGHT_MIN: f32 = 420.0;

const _: () = assert!(
    // four bytes are the longest character; a blank line stands after the title and after who wrote it
    (TITLE_CHARS_MAX + MARK_CHARS_MAX + WORDS_CHARS_MAX) * 4 + 4 <= TEXT_BYTES_MAX,
    "the longest words fit a part"
);

/// A switch of the picture: something the app can leave out of it, such as recorded data.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PictureSwitch {
    /// Its name for code, as [`PictureWanted::is_on`] takes it.
    pub id: String,
    /// Its name for the person: "Recorded data in the picture".
    pub label: String,
    /// What on and off do.
    pub tooltip: String,
    /// What it lets into the picture.
    pub kind: Kind,
    /// Whether it does.
    pub on: bool,
}

impl PictureSwitch {
    /// A switch, on unless it lets [`Kind::Terminal`] in.
    pub fn new(
        id: impl Into<String>,
        label: impl Into<String>,
        tooltip: impl Into<String>,
        kind: Kind,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            tooltip: tooltip.into(),
            kind,
            on: kind != Kind::Terminal,
        }
    }
}

/// A picture the window waits for: what it may hold.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PictureWanted {
    /// The id of the picture's part, for a report with several.
    pub part: String,
    /// Which wish it is; an answer to an older one is dropped.
    round: u64,
    on: Vec<String>,
}

impl PictureWanted {
    /// Whether the switch `id` is on. What is not on must be blank in the picture.
    pub fn is_on(&self, id: &str) -> bool {
        self.on.iter().any(|on| on == id)
    }
}

enum Drawing {
    /// The app was not asked yet.
    Due,
    /// It was asked and has not answered.
    Asked,
    Done(BodyView),
    Failed(String),
}

struct PicturePart {
    switches: Vec<PictureSwitch>,
    round: u64,
    drawing: Drawing,
}

enum Content {
    Words(Words),
    Picture(PicturePart),
    Fixed(BodyView),
    Contact(String),
}

struct DraftPart {
    id: String,
    title: String,
    kind: Kind,
    on: bool,
    content: Content,
    /// Somebody else changed it under the person's eyes, and it was not on the screen since.
    unseen: Option<Unseen>,
}

/// What was on the screen of a part since it changed: one longer than the window is seen once both ends were.
#[derive(Clone, Copy, Default)]
struct Unseen {
    top: bool,
    bottom: bool,
}

/// What came of the file, below the buttons until the next press.
enum Said {
    Saved(String),
    NotSaved(String),
    NotPacked(String),
}

/// A bug report that the person looks at, changes and sends off.
///
/// It has the person's words first and how to reach them last; between them stand the parts of the app, in the order they
/// are added. A part leaves as it stands in the window or not at all: [`Draft::report`] is made from what is shown.
pub struct Draft {
    app: App,
    time: UtcSeconds,
    parts: Vec<DraftPart>,
    sending: Sending,
    /// How the last send ended, until the app takes it.
    #[cfg(not(target_arch = "wasm32"))]
    ended: Option<Ended>,
    said: Option<Said>,
    changed: Changed,
    /// Whether the window was drawn yet. What changes after that has to be on the screen before anything leaves.
    is_shown: bool,
}

/// Whether somebody else changed the report under the person's eyes.
#[derive(Clone, Copy, PartialEq)]
enum Changed {
    No,
    /// Not shown since.
    Unseen,
    /// Shown first at this time of the window, seconds.
    Shown(f64),
}

impl Draft {
    /// A report of `app` made at `time`; both are always in it, and the window says so.
    pub fn new(app: App, time: UtcSeconds) -> Self {
        let words = DraftPart {
            id: WORDS.to_owned(),
            title: t!("words"),
            kind: Kind::Plain,
            on: true,
            content: Content::Words(Words::default()),
            unseen: None,
        };
        let contact = DraftPart {
            id: CONTACT.to_owned(),
            title: t!("contact"),
            kind: Kind::Plain,
            on: false,
            content: Content::Contact(String::new()),
            unseen: None,
        };
        Self {
            app,
            time,
            parts: vec![words, contact],
            sending: Sending::NotSent,
            #[cfg(not(target_arch = "wasm32"))]
            ended: None,
            said: None,
            changed: Changed::No,
            is_shown: false,
        }
    }

    /// Adds the picture of the app, with what can be left out of it. The window asks for it with
    /// [`Request::Picture`], at first and whenever a switch changes; the picture before is gone at once.
    #[must_use]
    pub fn with_picture(self, switches: Vec<PictureSwitch>) -> Self {
        self.with(DraftPart::picture(PICTURE, t!("picture"), switches))
    }

    /// Adds the versions of the app, its system and its parts. An issue's address has them too while they are on.
    #[must_use]
    pub fn with_versions(self, versions: Vec<Field>) -> Self {
        self.with_part(Part::new(
            VERSIONS,
            t!("versions"),
            Kind::Plain,
            Body::Fields(versions),
        ))
    }

    /// Adds a part of the app, on or off as it says. The person can take single lines out of a [`Body::Lines`]. Of a
    /// [`Body::Png`] the window shows the pixels, so it must hold no text beside them.
    #[must_use]
    pub fn with_part(self, part: Part) -> Self {
        self.with(DraftPart::of(part))
    }

    /// Writes words of somebody else, such as an agent, into the report, each marked with who wrote it until the person
    /// changes it. A text the person changed stays as it is, so a second call only touches the others.
    ///
    /// Nothing leaves until a change was on the screen for two seconds: also one the person has to scroll to.
    pub fn fill(&mut self, filled: Filled) {
        for part in &mut self.parts {
            if let Content::Words(words) = &mut part.content {
                if words.fill(filled) {
                    self.changed = Changed::Unseen;
                    part.unseen = self.is_shown.then(Unseen::default);
                }
                return;
            }
        }
    }

    /// Puts `part` in the place of the app's part with its id, or adds it. The same body changes nothing, so the lines
    /// that were taken out stay out. Another body starts whole, and off if the part before it was off.
    pub fn set_part(&mut self, part: Part) {
        let known = self.parts.iter_mut().find(|known| known.id == part.id);
        let Some(known) = known else {
            self.changed = Changed::Unseen;
            let unseen = self.is_shown.then(Unseen::default);
            let added = DraftPart {
                unseen,
                ..DraftPart::of(part)
            };
            let last = self.parts.len().saturating_sub(1);
            self.parts.insert(last, added);
            return;
        };
        if let Content::Fixed(view) = &known.content
            && *view.body() != part.body
        {
            let on = known.on && part.on;
            *known = DraftPart {
                on,
                unseen: self.is_shown.then(Unseen::default),
                ..DraftPart::of(part)
            };
            self.changed = Changed::Unseen;
        }
    }

    /// Adds a picture with an id and a title of its own, such as that of a second area, or asks for the one with that id
    /// again. A picture that was there keeps its switches as the person left them.
    pub fn set_picture(
        &mut self,
        id: &str,
        title: impl Into<String>,
        switches: Vec<PictureSwitch>,
    ) {
        self.changed = Changed::Unseen;
        let unseen = self.is_shown.then(Unseen::default);
        for part in &mut self.parts {
            if part.id == id
                && let Content::Picture(picture) = &mut part.content
            {
                picture.draw_again();
                part.unseen = unseen;
                return;
            }
        }
        let last = self.parts.len().saturating_sub(1);
        let added = DraftPart {
            unseen,
            ..DraftPart::picture(id, title.into(), switches)
        };
        self.parts.insert(last, added);
    }

    /// Takes the app's part `id` out, such as that of an area the report no longer shows. The person's words and how to
    /// reach them stay. Says whether there was one.
    pub fn remove_part(&mut self, id: &str) -> bool {
        let is_it = |part: &DraftPart| {
            part.id == id && matches!(part.content, Content::Picture(_) | Content::Fixed(_))
        };
        let Some(at) = self.parts.iter().position(is_it) else {
            return false;
        };
        self.parts.remove(at);
        self.changed = Changed::Unseen;
        true
    }

    /// Presses the button of `way` for the person, as a key or a command of theirs does, under the same conditions: the
    /// app carries the [`Request`] out as one of [`Draft::show`].
    ///
    /// An app calls it for a person alone. It must refuse an agent's call before this one.
    ///
    /// # Errors
    ///
    /// Why the button is off now, or why the report was not packed, in words.
    pub fn ask(&mut self, way: Way, ways: &Ways) -> Result<Request, String> {
        self.poll();
        if let Some(why) = self.stops().of(way, ways) {
            return Err(why);
        }
        self.said = None;
        self.request(way, ways)
    }

    /// Asks for the pictures again, when what the app draws there has changed.
    pub fn draw_picture_again(&mut self) {
        for part in &mut self.parts {
            if let Content::Picture(picture) = &mut part.content {
                picture.draw_again();
                part.unseen = self.is_shown.then(Unseen::default);
                self.changed = Changed::Unseen;
            }
        }
    }

    /// Switches the part `id` on or off, as a click on its switch does. Says whether there is one.
    pub fn switch(&mut self, id: &str, on: bool) -> bool {
        let part = self.parts.iter_mut().find(|part| part.id == id);
        part.map(|part| part.on = on).is_some()
    }

    /// Whether the person wrote something in it, how to reach them too. What was filled in for them does not count until
    /// they change it.
    pub fn has_own_words(&self) -> bool {
        self.parts.iter().any(|part| match &part.content {
            Content::Words(words) => words.has_own(),
            Content::Contact(address) => !address.trim().is_empty(),
            Content::Picture(_) | Content::Fixed(_) => false,
        })
    }

    /// `part` before the contact, which stays last.
    fn with(mut self, part: DraftPart) -> Self {
        let last = self.parts.len().saturating_sub(1);
        self.parts.insert(last, part);
        self
    }

    /// The app's answer to [`Request::Picture`]: a PNG file, or why there is none. Dropped when a switch changed since.
    pub fn picture_drawn(&mut self, wanted: &PictureWanted, png: Result<Vec<u8>, String>) {
        for part in &mut self.parts {
            if part.id == wanted.part
                && let Content::Picture(picture) = &mut part.content
                && picture.round == wanted.round
            {
                picture.drawing = match png {
                    Ok(png) => match vhrd_report::png::size(&png) {
                        Ok(_) => Drawing::Done(BodyView::new(Body::Png(png))),
                        Err(e) => Drawing::Failed(e.to_string()),
                    },
                    Err(why) => Drawing::Failed(why),
                };
                return;
            }
        }
    }

    /// Sends `report` to `address` on a thread of its own, which wakes the window through `repainter`. The window shows
    /// the receipt or why it failed, and [`Draft::send_ended`] gives the same to the app. Does nothing while one is on
    /// its way.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn send(&mut self, report: Packed, address: Address, repainter: Repainter) {
        if !self.sending.is_on_its_way() {
            self.ended = None;
            self.sending = Sending::start(report, address, repainter);
        }
    }

    /// How the last [`Draft::send`] ended, once: the server's receipt, or why there is none. `None` before the end and
    /// after it was given. It works without [`Draft::show`] too, for a report whose window was closed meanwhile.
    ///
    /// The window shows the person the same by itself.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn send_ended(&mut self) -> Option<Result<Receipt, SendFailure>> {
        self.poll();
        self.ended.take()
    }

    /// Takes the answer of a send when it is there.
    fn poll(&mut self) {
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(ended) = self.sending.poll() {
            self.ended = Some(ended);
        }
    }

    /// Whether a report is on its way now. It goes on when the window closes, and ends with the process.
    pub fn is_sending(&self) -> bool {
        self.sending.is_on_its_way()
    }

    /// Says that the file was saved as `path`.
    pub fn saved(&mut self, path: impl Into<String>) {
        self.said = Some(Said::Saved(path.into()));
    }

    /// Says that the file was not saved, and why.
    pub fn not_saved(&mut self, why: impl Into<String>) {
        self.said = Some(Said::NotSaved(why.into()));
    }

    /// The report as it would leave now: the parts that are on, without the lines that were taken out. An empty box
    /// and a picture that is not drawn are no parts.
    pub fn report(&self) -> Report {
        Report {
            app: self.app.clone(),
            time: self.time,
            parts: self.parts.iter().filter_map(DraftPart::leaving).collect(),
        }
    }

    /// Draws the window's content into the room there is, and gives what the person or the picture asks for.
    #[must_use = "the window only asks; the app does it"]
    pub fn show(&mut self, ui: &mut Ui, ways: &Ways) -> Option<Request> {
        self.poll();
        self.is_shown = true;
        self.look_again(ui);
        let room = ui.available_size();
        let is_pinned = room.y >= PINNED_HEIGHT_MIN && room.x >= SIDE_BY_SIDE_WIDTH_MIN;
        let mut pressed = None;
        if is_pinned {
            let gap = Tokens::of_ui(ui).space.s as i8;
            // a switch in the parts below counts from the next frame on; `press` checks again
            Panel::bottom(ui.scope_id().with("ways"))
                .frame(egui::Frame::new().inner_margin(egui::Margin::symmetric(0, gap)))
                .show(ui, |ui| pressed = self.ways(ui, ways));
        }
        ScrollArea::vertical()
            .id_salt("parts")
            .auto_shrink(false)
            .show(ui, |ui| {
                self.head(ui);
                for part in &mut self.parts {
                    let id = egui::Id::unique(&part.id);
                    let shown = ui.push_id(id, |ui| {
                        Group::untitled().show(ui, |ui| part.show(ui));
                    });
                    if part.look(shown.response.rect, ui.clip_rect()) {
                        // the two seconds count from here
                        self.changed = Changed::Unseen;
                        ui.ctx().request_repaint();
                    }
                }
                if !is_pinned {
                    pressed = self.ways(ui, ways);
                }
            });
        let request = pressed.and_then(|pressed| self.press(pressed, ways));
        if request.is_some() {
            return request;
        }
        self.parts.iter_mut().find_map(DraftPart::due_picture)
    }

    fn head(&self, ui: &mut Ui) {
        ui.add(Label::new(t!("intro")).wrap());
        hint(
            ui,
            t!(
                "always",
                app = self.app.id.as_str(),
                version = self.app.version.as_str(),
                commit = self.app.commit.as_str(),
                time = self.time.to_string()
            ),
        );
    }

    fn ways(&self, ui: &mut Ui, ways: &Ways) -> Option<Way> {
        let pressed = ways::show(ui, ways, &self.stops());
        self.sending.show(ui);
        match &self.said {
            Some(Said::Saved(path)) => {
                notice(ui, Tone::Good, t!("saved", path = path.as_str()));
            }
            Some(Said::NotSaved(why)) => {
                notice(ui, Tone::Crit, t!("not-saved", why = why.as_str()));
            }
            Some(Said::NotPacked(why)) => {
                notice(ui, Tone::Crit, t!("not-packed", why = why.as_str()));
            }
            None => {}
        }
        pressed
    }

    /// What stops the ways out now, beside what the app says of each.
    fn stops(&self) -> Stops {
        let is_sending = self.sending.is_on_its_way();
        let private = match &self.sending {
            Sending::Sent(_) => Some(t!("send.done")),
            _ if is_sending => Some(t!("send.waits")),
            _ => None,
        };
        Stops {
            all: self.why_not_now(),
            private,
            is_sending,
        }
    }

    /// Counts the time since somebody else's change was first shown.
    fn look_again(&mut self, ui: &Ui) {
        let now = ui.input(|input| input.time);
        if self.changed == Changed::Unseen {
            self.changed = Changed::Shown(now);
        }
        if let Changed::Shown(at) = self.changed {
            let left = LOOK_AGAIN - (now - at);
            if left > 0.0 {
                let left = std::time::Duration::from_secs_f64(left);
                ui.ctx().request_repaint_after(left);
            } else {
                self.changed = Changed::No;
            }
        }
    }

    /// What stops every way out: a picture that is still drawn, a change just made, or nothing to report.
    fn why_not_now(&self) -> Option<String> {
        let is_drawing = self.parts.iter().any(|part| {
            part.on
                && matches!(&part.content, Content::Picture(picture)
                    if matches!(picture.drawing, Drawing::Due | Drawing::Asked))
        });
        let unseen = self
            .parts
            .iter()
            .find(|part| part.on && part.unseen.is_some());
        if is_drawing {
            Some(t!("off-drawing"))
        } else if let Some(part) = unseen {
            Some(t!("off-unseen", part = part.title.as_str()))
        } else if self.changed != Changed::No {
            Some(t!("off-changed"))
        } else if !self.parts.iter().any(DraftPart::has_content) {
            Some(t!("off-nothing"))
        } else {
            None
        }
    }

    /// Packs what is shown, for the way that was pressed.
    fn press(&mut self, pressed: Way, ways: &Ways) -> Option<Request> {
        // a switch of this very frame may have changed what the button stood for
        if self.why_not_now().is_some() {
            return None;
        }
        self.said = None;
        match self.request(pressed, ways) {
            Ok(request) => Some(request),
            Err(why) => {
                self.said = Some(Said::NotPacked(why));
                None
            }
        }
    }

    fn request(&self, pressed: Way, ways: &Ways) -> Result<Request, String> {
        let report = pack(&self.report()).map_err(|e| e.to_string())?;
        Ok(match (pressed, &ways.issue) {
            (Way::Issue, Ok(repo)) => Request::Issue {
                report,
                address: self.address(repo)?,
            },
            (Way::Send, _) => Request::Send(report),
            // an issue without a repository has no button to press
            (Way::Save | Way::Issue, _) => Request::Save(report),
        })
    }

    /// GitHub's page for a new issue, with the words and versions that are on.
    fn address(&self, repo: &str) -> Result<String, String> {
        let on = |id: &str| {
            self.parts
                .iter()
                .find(|part| part.id == id && part.on)
                .map(|part| &part.content)
        };
        let (title, text) = match on(WORDS) {
            Some(Content::Words(words)) => (words.issue_title(), words.issue_text()),
            _ => ("".into(), String::new()),
        };
        let versions: Vec<(&str, &str)> = match on(VERSIONS) {
            Some(Content::Fixed(view)) => match view.body() {
                Body::Fields(fields) => fields
                    .iter()
                    .map(|field| (field.name.as_str(), field.value.as_str()))
                    .collect(),
                _ => Vec::new(),
            },
            _ => Vec::new(),
        };
        Issue {
            title: &title,
            text: &text,
            versions: &versions,
        }
        .address(repo)
        .map_err(|e| e.to_string())
    }
}

impl DraftPart {
    fn picture(id: &str, title: String, switches: Vec<PictureSwitch>) -> Self {
        Self {
            id: id.to_owned(),
            title,
            kind: Kind::Recorded,
            on: true,
            content: Content::Picture(PicturePart {
                switches,
                round: 0,
                drawing: Drawing::Due,
            }),
            unseen: None,
        }
    }

    fn of(part: Part) -> Self {
        Self {
            id: part.id,
            title: part.title,
            kind: part.kind,
            on: part.on,
            content: Content::Fixed(BodyView::new(part.body)),
            unseen: None,
        }
    }

    /// Notes what of it, drawn at `rect`, is on the screen inside `clip`. Says whether all of its change has been now.
    fn look(&mut self, rect: Rect, clip: Rect) -> bool {
        let is_coming = matches!(&self.content, Content::Picture(picture)
            if matches!(picture.drawing, Drawing::Due | Drawing::Asked));
        let Some(unseen) = self.unseen.as_mut().filter(|_| !is_coming) else {
            return false;
        };
        let is_in = |y: f32| clip.is_positive() && clip.expand(1.0).y_range().contains(y);
        unseen.top |= is_in(rect.top());
        unseen.bottom |= is_in(rect.bottom());
        let is_seen = unseen.top && unseen.bottom;
        self.unseen.take_if(|_| is_seen).is_some()
    }

    /// Whether it is on and holds something.
    fn has_content(&self) -> bool {
        self.on
            && match &self.content {
                Content::Words(words) => !words.is_empty(),
                Content::Picture(picture) => matches!(picture.drawing, Drawing::Done(_)),
                Content::Fixed(_) => true,
                Content::Contact(address) => !address.trim().is_empty(),
            }
    }

    /// The part as it leaves; `None` when nothing of it does.
    fn leaving(&self) -> Option<Part> {
        if !self.has_content() {
            return None;
        }
        let (kind, body) = match &self.content {
            Content::Words(words) => {
                let (title, text) = (words.title(), words.text());
                let words = match (title.trim().is_empty(), text.trim().is_empty()) {
                    (false, false) => format!("{title}\n\n{text}"),
                    (false, true) => title.to_owned(),
                    (true, _) => text,
                };
                (self.kind, Body::Text(words))
            }
            Content::Picture(picture) => match &picture.drawing {
                Drawing::Done(view) => (picture.kind(), view.kept()),
                Drawing::Due | Drawing::Asked | Drawing::Failed(_) => return None,
            },
            Content::Fixed(view) => (self.kind, view.kept()),
            Content::Contact(address) => (self.kind, Body::Text(address.clone())),
        };
        Some(Part {
            id: self.id.clone(),
            title: self.title.clone(),
            kind,
            on: true,
            body,
        })
    }

    fn due_picture(&mut self) -> Option<Request> {
        let Content::Picture(picture) = &mut self.content else {
            return None;
        };
        if !matches!(picture.drawing, Drawing::Due) {
            return None;
        }
        picture.drawing = Drawing::Asked;
        Some(Request::Picture(PictureWanted {
            part: self.id.clone(),
            round: picture.round,
            on: picture
                .switches
                .iter()
                .filter(|switch| switch.on)
                .map(|switch| switch.id.clone())
                .collect(),
        }))
    }

    fn show(&mut self, ui: &mut Ui) {
        ui.add(Switch::new(&mut self.on, self.title.as_str()).tooltip(t!("part.tooltip")));
        ui.scope(|ui| {
            if !self.on {
                ui.multiply_opacity(OFF_OPACITY);
            }
            match &mut self.content {
                Content::Words(words) => words.show(ui),
                Content::Picture(picture) => picture.show(ui),
                Content::Fixed(view) => view.show(ui, Click::TakesOut),
                Content::Contact(address) => {
                    hint(ui, t!("contact-note"));
                    let field = TextEdit::singleline(address)
                        .hint_text(t!("contact-hint"))
                        .char_limit(CONTACT_CHARS_MAX);
                    text_box(ui, &t!("contact-label"), field);
                    hidden_characters(ui, address);
                }
            }
        });
    }
}

impl PicturePart {
    /// The most private thing the switches let into it.
    fn kind(&self) -> Kind {
        let lets_in = |kind| self.switches.iter().any(|s| s.on && s.kind == kind);
        if lets_in(Kind::Terminal) {
            Kind::Terminal
        } else if lets_in(Kind::Recorded) {
            Kind::Recorded
        } else {
            Kind::Plain
        }
    }

    /// Drops the picture and asks for a new one.
    fn draw_again(&mut self) {
        self.round += 1;
        self.drawing = Drawing::Due;
    }

    fn show(&mut self, ui: &mut Ui) {
        let mut is_changed = false;
        ui.indent("switches", |ui| {
            for switch in &mut self.switches {
                is_changed |= ui
                    .add(
                        Switch::new(&mut switch.on, switch.label.as_str())
                            .tooltip(switch.tooltip.as_str()),
                    )
                    .changed();
            }
        });
        match &mut self.drawing {
            Drawing::Due | Drawing::Asked => {
                ui.horizontal(|ui| {
                    ui.add(loading::Spinner::small().waiting_for(t!("picture-drawing")));
                    ui.muted_label(t!("picture-drawing"));
                });
            }
            Drawing::Done(view) => view.show(ui, Click::Nothing),
            Drawing::Failed(why) => {
                notice(ui, Tone::Crit, t!("picture-failed", why = why.as_str()));
                let again = ActionButton::new(t!("picture-again"), t!("picture-again.tooltip"));
                is_changed |= ui.add(again).clicked();
            }
        }
        if is_changed {
            self.draw_again();
            ui.ctx().request_repaint();
        }
    }
}
