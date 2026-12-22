//! The sample menus' pictures: the forms a lane draws in, the analyses it offers, the panel's tools. Each keeps the size
//! it was drawn for; its view box is the square around it.

use egui::vec2;
use ve_theme::icons::SvgIcon;
use ve_theme::menu::Picture;

/// Defines a function per picture: its size in points and its shapes in the slots' classes.
macro_rules! pictures {
    ($($(#[$doc:meta])* $name:ident $w:literal x $h:literal in $view:literal: $shapes:literal;)*) => {$(
        $(#[$doc])*
        pub(super) fn $name() -> Picture {
            static ICON: SvgIcon = SvgIcon::new(
                concat!("menus-", stringify!($name)),
                concat!(
                    r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox=""#, $view,
                    r#"" fill="none" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round">"#,
                    $shapes,
                    "</svg>",
                ),
            );
            Picture::icon(&ICON, vec2($w, $h))
        }
    )*};
}

pictures! {
    line 22.0 x 12.0 in "0 -5 22 22": r##"<path class="s-ink" d="M1 9 L6 3 L10 8 L15 2 L21 7"/>"##;
    marks 22.0 x 12.0 in "0 -5 22 22": r##"<path class="s-ink" d="M3 2v8M8 2v8M11 2v8M18 2v8"/>"##;
    icons 22.0 x 12.0 in "0 -5 22 22": r##"<circle class="s-ink" cx="4" cy="6" r="3"/><path class="s-ink" d="M4 6l2-2"/><circle class="s-ink" cx="16" cy="6" r="3"/><path class="s-ink" d="M16 6v-3"/>"##;
    both 22.0 x 14.0 in "0 -4 22 22": r##"<circle class="s-ink" cx="4" cy="3.4" r="2.2"/><circle class="s-ink" cx="11" cy="3.4" r="2.2"/><circle class="s-ink" cx="18" cy="3.4" r="2.2"/><path class="s-ink" d="M1 12l5-3 5 3 5-3 5 2"/>"##;
    heat 22.0 x 12.0 in "0 -5 22 22": r##"<path class="s-ink" d="M2 2h3M8 2h3M14 2h6M2 6h6M11 6h3M17 6h3M2 10h3M8 10h6" stroke-width="2.4" stroke-linecap="butt"/>"##;
    auto 22.0 x 12.0 in "0 -5 22 22": r##"<path class="s-ink" d="M4 10L7 2l3 8M5 7.4h4"/><path class="s-ink" d="M13 9l3-5 4 3"/>"##;
    over 22.0 x 12.0 in "0 -5 22 22": r##"<path class="s-ink" d="M1 9L7 3l7 6 7-5"/><path class="s-muted" d="M1 4l7 5 6-6 7 6"/>"##;
    stack 22.0 x 14.0 in "0 -4 22 22": r##"<path class="s-ink" d="M1 4.5l5-3 5 3 5-3 5 3"/><path class="s-muted" d="M1 12.5l5-3 5 3 5-3 5 3"/>"##;
    held 30.0 x 14.0 in "0 -8 30 30": r##"<path class="s-ink" d="M4 10h18" stroke-dasharray="1.5 2.5"/><circle class="f-ink" cx="4" cy="10" r="2"/><circle class="s-ink" cx="27" cy="3" r="1.6"/><path class="s-accent" d="M16 0v14"/>"##;
    interp 30.0 x 14.0 in "0 -8 30 30": r##"<path class="s-ink" d="M4 10L27 3"/><circle class="s-ink" cx="4" cy="10" r="1.6"/><circle class="s-ink" cx="27" cy="3" r="1.6"/><path class="s-accent" d="M16 0v14"/><circle class="f-ink" cx="16" cy="6.4" r="2"/>"##;
    neigh 30.0 x 14.0 in "0 -8 30 30": r##"<circle class="f-ink" cx="4" cy="10" r="2"/><circle class="f-ink" cx="27" cy="3" r="2"/><path class="s-accent" d="M16 0v14"/>"##;
    spectrogram 22.0 x 16.0 in "0 -3 22 22": r##"<path class="s-ink" d="M2 13h3M8 13h3M14 13h6M2 8h6M11 8h3M17 8h3M2 3h3M8 3h6" stroke-width="3" stroke-linecap="butt"/>"##;
    spectrum 22.0 x 16.0 in "0 -3 22 22": r##"<path class="s-ink" d="M1 14h20M3 14V9M7 14V3M11 14v-4M15 14V6M19 14v-2"/>"##;
    bursts 22.0 x 16.0 in "0 -3 22 22": r##"<path class="s-ink" d="M1 8h4l1-6 2 12 2-9 1 5 1-2h3l1-4 2 8 1-4h2"/>"##;
    xy 22.0 x 16.0 in "0 -3 22 22": r##"<path class="s-ink" d="M4 1v13h16"/><path class="s-ink" d="M7 11c0-9 11-9 9-3s-9 2-4-3"/>"##;
    split 22.0 x 16.0 in "0 -3 22 22": r##"<path class="s-ink" d="M1 8h6M7 8l4-5h9M7 8l4 5h9"/>"##;
    rate 22.0 x 16.0 in "0 -3 22 22": r##"<path class="s-ink" d="M1 14h3V9h4V4h4v6h4V7h5"/>"##;
    table 22.0 x 16.0 in "0 -3 22 22": r##"<rect class="s-ink" x="2" y="2" width="18" height="12" rx="1.5"/><path class="s-ink" d="M2 6h18M2 10h18M8 2v12"/>"##;
    histogram 22.0 x 16.0 in "0 -3 22 22": r##"<path class="s-ink" d="M2 14h18M4 14v-3M8 14V6M12 14V2M16 14V8"/>"##;
    filter 22.0 x 16.0 in "0 -3 22 22": r##"<path class="s-ink" d="M4 2h14l-5 6v5l-4 1.5V8z"/>"##;
    rect 22.0 x 12.0 in "0 -5 22 22": r##"<path class="s-ink" d="M2 11V2h18v9"/>"##;
    hann 22.0 x 12.0 in "0 -5 22 22": r##"<path class="s-ink" d="M1 11c6 0 6-9 10-9s4 9 10 9"/>"##;
    harris 22.0 x 12.0 in "0 -5 22 22": r##"<path class="s-ink" d="M1 11c8 0 8-9 10-9s2 9 10 9"/>"##;
    up 12.0 x 14.0 in "-1 0 14 14": r##"<path class="s-ink" d="M6 13V2M2.5 5.5L6 2l3.5 3.5"/>"##;
    down 12.0 x 14.0 in "-1 0 14 14": r##"<path class="s-ink" d="M6 1v11M2.5 8.5L6 12l3.5-3.5"/>"##;
    pin 14.0 x 14.0 in "0 0 14 14": r##"<path class="s-ink" d="M4.5 1.5h5M5.5 1.5v4L3.5 8.5h7l-2-3v-4M7 8.5v4.5"/>"##;
    eye 16.0 x 14.0 in "0 -1 16 16": r##"<path class="s-ink" d="M1.5 7S4 2.8 8 2.8 14.5 7 14.5 7 12 11.2 8 11.2 1.5 7 1.5 7z"/><path class="s-ink" d="M2.5 12.5l11-11"/>"##;
    open 16.0 x 14.0 in "0 -1 16 16": r##"<path class="s-ink" d="M1.5 7S4 2.8 8 2.8 14.5 7 14.5 7 12 11.2 8 11.2 1.5 7 1.5 7z"/><circle class="s-ink" cx="8" cy="7" r="1.8"/>"##;
    lock 14.0 x 14.0 in "0 0 14 14": r##"<rect class="s-ink" x="2.5" y="6" width="9" height="6.5" rx="1"/><path class="s-ink" d="M4.5 6V4a2.5 2.5 0 015 0v2"/>"##;
    size 14.0 x 14.0 in "0 0 14 14": r##"<path class="s-ink" d="M2 2h10M2 12h10M7 4v6M5.3 5.5L7 3.8l1.7 1.7M5.3 8.5L7 10.2l1.7-1.7"/>"##;
    caret 18.0 x 16.0 in "0 -1 18 18": r##"<path class="s-ink" d="M2 11l5-5 4 3 5-6"/><path class="s-accent" d="M9 1v14"/>"##;
    look 18.0 x 16.0 in "0 -1 18 18": r##"<path class="s-ink" d="M2 12L6 5l4 5 3-6 3 5"/><path class="s-ink" d="M2 15h14"/>"##;
    num 18.0 x 16.0 in "0 -1 18 18": r##"<path class="s-ink" d="M4 4l2-1.5V13M10.5 5a2.2 2.2 0 114 1.4L10.5 13h4.5"/>"##;
    flask 18.0 x 16.0 in "0 -1 18 18": r##"<path class="s-ink" d="M7 2h4M8 2v4l-4.5 7.5h11L10 6V2"/>"##;
    lane 18.0 x 16.0 in "0 -1 18 18": r##"<rect class="s-ink" x="2" y="3" width="14" height="4" rx="1"/><rect class="s-ink" x="2" y="10" width="14" height="4" rx="1"/>"##;
}
