# ve_report_ui

The window of a bug report for every egui app, on [vhrd_report](https://github.com/vhrdtech/vhrd_report). The person sees each part to its last
line, switches parts off, takes log lines out with a click, and then opens a GitHub issue, sends the report privately
or saves it as a file. What leaves is packed from the same data the window shows.

- `Draft`: the report while the person looks at it. `Draft::show` gives a `Request` when a button is pressed.
- `Draft::send_ended`: how the private send ended, given to the app once: the receipt, or a `SendFailure`.
- `Ways`: which of the three ways out are on, and why the others are off.
- `Outside`: a report somebody else made: read only, plain text without links, hidden characters visible.

The window opens no browser, no file dialog and no connection by itself: the app carries the request out.

```rust
let mut draft = Draft::new(app, time)
    .with_picture(vec![PictureSwitch::new("recorded", "Recorded data in the picture", "Off: lanes are blank", Kind::Recorded)])
    .with_versions(versions)
    .with_part(Part::new("log", "Last log lines", Kind::Plain, Body::Lines(lines)));

// every frame
match draft.show(ui, &ways) {
    Some(Request::Picture(wanted)) => draft.picture_drawn(&wanted, picture(wanted.is_on("recorded"))),
    Some(Request::Issue { report, address }) => save_show_and_open(report, address),
    Some(Request::Send(report)) => draft.send(report, inbox.clone(), repainter.clone()),
    Some(Request::Save(report)) => ask_where_and_save(report),
    None => {}
}
```

The app keeps a `ve_basics::RepaintOwner` (every shell has one), so that the end of sending wakes the window.

Tests: `cargo nextest run -p ve_report_ui`. Demo: `just demo --page report`.
