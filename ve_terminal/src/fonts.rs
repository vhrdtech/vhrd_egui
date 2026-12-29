//! The terminal's font, the size of its cell and the CJK font of the system (TERM-2).

use egui::{Context, FontFamily, FontId, TextStyle, Ui, Vec2, vec2};

/// The bold monospace family of `ve_theme::NUMBER_FAMILY`, which exists only with that crate's feature `fonts`.
const BOLD_FAMILY: &str = "ve-number";

/// The name the system's CJK font gets in egui.
#[cfg(not(target_arch = "wasm32"))]
const CJK_FONT: &str = "ve-terminal-cjk";

/// The font of the screen and the size of one cell in it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Font {
    /// The monospace font of the style.
    pub(crate) id: FontId,
    /// Its bold face; the same as `id` where the theme's fonts are not installed.
    pub(crate) bold: FontId,
    /// One cell, on whole pixels.
    pub(crate) cell: Vec2,
}

/// The bold family, when it is installed in `ctx`: egui panics on a family it does not know.
fn bold_family(ctx: &Context) -> Option<FontFamily> {
    let family = FontFamily::Name(BOLD_FAMILY.into());
    ctx.fonts(|fonts| fonts.definitions().families.contains_key(&family))
        .then_some(family)
}

impl Font {
    /// The style's monospace font.
    pub(crate) fn of(ui: &Ui) -> Self {
        let id = TextStyle::Monospace.resolve(ui.style());
        let family = bold_family(ui.ctx()).unwrap_or_else(|| id.family.clone());
        let pixels = ui.pixels_per_point();
        let whole = |points: f32| (points * pixels).round().max(1.0) / pixels;
        let cell = ui.fonts_mut(|fonts| vec2(fonts.glyph_width(&id, 'M'), fonts.row_height(&id)));
        Self {
            bold: FontId::new(id.size, family),
            id,
            cell: vec2(whole(cell.x), whole(cell.y)),
        }
    }
}

/// Whether `symbol` is of a script that a CJK font has: ideographs, kana, bopomofo, hangul and their punctuation.
pub(crate) fn is_cjk(symbol: char) -> bool {
    matches!(symbol,
        '\u{1100}'..='\u{11FF}'
            | '\u{2E80}'..='\u{9FFF}'
            | '\u{A960}'..='\u{A97F}'
            | '\u{AC00}'..='\u{D7FF}'
            | '\u{F900}'..='\u{FAFF}'
            | '\u{FE30}'..='\u{FE4F}'
            | '\u{FF00}'..='\u{FFEF}'
            | '\u{20000}'..='\u{3FFFF}')
}

/// Adds the CJK font of the system to `ctx`, and says whether it is still being looked for; then ask again.
///
/// The first call of the process starts a thread that finds and reads the font. A system without one, and the
/// browser, get none. egui draws with the font from the next frame on.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn is_loading_cjk(ctx: &Context) -> bool {
    let Some(found) = system::cjk() else {
        return true;
    };
    if let Some(bytes) = found {
        install(ctx, bytes);
    }
    false
}

/// Adds the CJK font of `bytes` to `ctx` and asks for the frame that draws with it. Does nothing once it is there, so
/// that a caller may ask in every frame without keeping the app awake.
#[cfg(not(target_arch = "wasm32"))]
fn install(ctx: &Context, bytes: &'static [u8]) {
    use egui::epaint::text::{FontInsert, FontPriority, InsertFontFamily};

    if ctx.fonts(|fonts| fonts.definitions().font_data.contains_key(CJK_FONT)) {
        return;
    }
    // A family that is not there must not come to exist with this font alone.
    let families = [Some(FontFamily::Monospace), bold_family(ctx)];
    let families = families
        .into_iter()
        .flatten()
        .map(|family| InsertFontFamily {
            family,
            priority: FontPriority::Lowest,
        });
    let data = egui::FontData::from_static(bytes);
    ctx.add_font(FontInsert::new(CJK_FONT, data, families.collect()));
    // egui adds it at the start of a frame and asks for none itself.
    ctx.request_repaint();
}

/// The browser gives no font files.
#[cfg(target_arch = "wasm32")]
pub(crate) fn is_loading_cjk(_ctx: &Context) -> bool {
    false
}

/// Finding and reading the font on a thread of its own.
#[cfg(not(target_arch = "wasm32"))]
#[expect(
    clippy::disallowed_methods,
    reason = "files are read on a thread of a PC; the browser has none of this module"
)]
mod system {
    use std::ffi::OsString;
    use std::fs::File;
    use std::io::Read as _;
    use std::path::{Path, PathBuf};
    use std::sync::{Once, OnceLock};

    /// The largest font file read, in bytes. The CJK fonts of the common systems have up to about 30 MB.
    const FONT_BYTES_MAX: u64 = 64 << 20;
    /// How deep a font folder is searched.
    const DEPTH_MAX: u8 = 6;
    /// How many files and folders are looked at.
    const ENTRIES_MAX: usize = 20_000;

    /// File names of CJK fonts, best first: lower case, without blanks, `-` and `_`. The ones with cells of equal
    /// width come first, then the common ones of Linux, macOS and Windows.
    const NAMES: [&str; 26] = [
        "notosansmonocjk",
        "sarasamono",
        "sarasaterm",
        "notosanscjk",
        "sourcehansans",
        "sourcehanmono",
        "notosansjp",
        "notosanssc",
        "notosanstc",
        "notosanskr",
        "wqymicrohei",
        "wqyzenhei",
        "ipagothic",
        "ipag",
        "takaogothic",
        "vlgothic",
        "droidsansfallback",
        "nanumgothic",
        "pingfang",
        "hiraginosansgb",
        "applesdgothicneo",
        "arialunicode",
        "msyh",
        "msgothic",
        "malgun",
        "simsun",
    ];

    /// The font once the search is over; `None` inside when there is none. It stays for the life of the process, so
    /// that egui, which copies owned font data each time it rebuilds its atlas, only borrows it.
    static FOUND: OnceLock<Option<&'static [u8]>> = OnceLock::new();
    static START: Once = Once::new();

    /// The font's bytes, or that there is none; `None` while the search runs, which the first call starts.
    pub(super) fn cjk() -> Option<Option<&'static [u8]>> {
        START.call_once(|| {
            let search = || {
                // Only this thread sets it, and once.
                FOUND
                    .set(find(&folders(&|name| std::env::var_os(name))))
                    .ok();
            };
            let thread = std::thread::Builder::new().name("ve-terminal-fonts".to_owned());
            if thread.spawn(search).is_err() {
                // A PC out of threads shows boxes; there is nothing to wait for.
                FOUND.set(None).ok();
            }
        });
        FOUND.get().copied()
    }

    /// The folders fonts are installed in, those of the person first.
    fn folders(var: &dyn Fn(&str) -> Option<OsString>) -> Vec<PathBuf> {
        let under = |name: &str, rest: &str| var(name).map(|base| PathBuf::from(base).join(rest));
        let own = [
            under("XDG_DATA_HOME", "fonts"),
            under("HOME", ".local/share/fonts"),
            under("HOME", ".fonts"),
            under("HOME", "Library/Fonts"),
            under("LOCALAPPDATA", "Microsoft/Windows/Fonts"),
            under("WINDIR", "Fonts"),
        ];
        let shared = [
            "/usr/share/fonts",
            "/usr/local/share/fonts",
            "/run/current-system/sw/share/X11/fonts",
            "/System/Library/Fonts",
            "/Library/Fonts",
        ];
        let own = own
            .into_iter()
            .flatten()
            .filter(|folder| folder.is_absolute());
        own.chain(shared.map(PathBuf::from)).collect()
    }

    /// The best CJK font in `folders` that can be read.
    fn find(folders: &[PathBuf]) -> Option<&'static [u8]> {
        let mut fonts = Vec::new();
        let mut entries_left = ENTRIES_MAX;
        for folder in folders {
            collect(folder, DEPTH_MAX, &mut entries_left, &mut fonts);
        }
        fonts.sort();
        let bytes = fonts.iter().find_map(|(_, path)| read(path))?;
        Some(Vec::leak(bytes))
    }

    /// Adds the CJK fonts below `folder` to `fonts`, each with its rank. A folder that cannot be read has none.
    fn collect(
        folder: &Path,
        depth_left: u8,
        entries_left: &mut usize,
        fonts: &mut Vec<((bool, usize), PathBuf)>,
    ) {
        let Ok(entries) = std::fs::read_dir(folder) else {
            return;
        };
        for entry in entries.flatten() {
            let Some(left) = entries_left.checked_sub(1) else {
                return;
            };
            *entries_left = left;
            let path = entry.path();
            if let Some(rank) = path
                .file_name()
                .and_then(|name| rank(&name.to_string_lossy()))
            {
                fonts.push((rank, path));
            } else if depth_left > 0 && path.is_dir() {
                collect(&path, depth_left - 1, entries_left, fonts);
            }
        }
    }

    /// The rank of the font file `name`, lower is better: whether it is another weight than the regular one, then its
    /// place in [`NAMES`]. `None` for any other file.
    fn rank(name: &str) -> Option<(bool, usize)> {
        let name = name.to_lowercase();
        let (stem, ending) = name.rsplit_once('.')?;
        if !["ttf", "ttc", "otf", "otc"].contains(&ending) {
            return None;
        }
        let stem: String = stem
            .chars()
            .filter(|c| !matches!(c, ' ' | '-' | '_'))
            .collect();
        let place = NAMES.iter().position(|known| stem.starts_with(known))?;
        // A variable font (VF) opens at its default weight, which is thin for the Noto ones.
        let others = [
            "bold", "black", "light", "thin", "medium", "heavy", "italic", "vf",
        ];
        let is_other = others.iter().any(|weight| stem.contains(weight));
        // Windows names its weights by an ending: msyhbd, malgunbd, malgunsl.
        let is_other =
            is_other || (stem.len() > 4 && (stem.ends_with("bd") || stem.ends_with("sl")));
        Some((is_other, place))
    }

    /// The bytes of the font at `path`; `None` when it cannot be read, is too large or is no font.
    fn read(path: &Path) -> Option<Vec<u8>> {
        let file = File::open(path).ok()?;
        // One more than allowed tells a file of the largest size from a longer one.
        let mut bytes = Vec::new();
        file.take(FONT_BYTES_MAX + 1).read_to_end(&mut bytes).ok()?;
        let is_whole = u64::try_from(bytes.len()).is_ok_and(|length| length <= FONT_BYTES_MAX);
        (is_whole && is_font(&bytes)).then_some(bytes)
    }

    /// Whether egui can open the first face of `bytes`: it panics on a font whose table list it cannot read.
    fn is_font(bytes: &[u8]) -> bool {
        let long = |at: usize| -> Option<u32> {
            let four = bytes.get(at..at.checked_add(4)?)?;
            four.try_into().ok().map(u32::from_be_bytes)
        };
        let face = match long(0) {
            // A collection: its version, the count of its faces, then where each begins.
            Some(tag) if tag.to_be_bytes() == *b"ttcf" => {
                let has_faces = long(8).is_some_and(|count| count > 0);
                long(12)
                    .filter(|_| has_faces)
                    .and_then(|at| usize::try_from(at).ok())
            }
            _ => Some(0),
        };
        let Some(face) = face else {
            return false;
        };
        let is_known = long(face).is_some_and(|kind| {
            kind == 0x0001_0000 || [*b"OTTO", *b"true"].contains(&kind.to_be_bytes())
        });
        // The count of tables is the upper half of the next four bytes; the list begins at 12, 16 bytes a table.
        let tables = face
            .checked_add(4)
            .and_then(long)
            .map(|counts| counts >> 16);
        let end = tables
            .and_then(|count| usize::try_from(count).ok())
            .filter(|count| *count > 0)
            .and_then(|count| face.checked_add(12 + count * 16));
        is_known && end.is_some_and(|end| end <= bytes.len())
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn a_regular_font_comes_before_a_bold_one_and_the_equal_width_one_first() {
            let mut names = [
                "msyh.ttc",
                "NotoSansCJK-Bold.ttc",
                "NotoSansCJK-Regular.ttc",
                "NotoSansMonoCJK-VF.otf.ttc",
                "NotoSansMonoCJKjp-Regular.otf",
            ];
            names.sort_by_key(|name| rank(name));
            assert_eq!(
                names,
                [
                    "NotoSansMonoCJKjp-Regular.otf",
                    "NotoSansCJK-Regular.ttc",
                    "msyh.ttc",
                    "NotoSansMonoCJK-VF.otf.ttc",
                    "NotoSansCJK-Bold.ttc",
                ]
            );
            assert!(rank("msyh.ttc") < rank("msyhbd.ttc"));
        }

        #[test]
        fn other_files_are_no_cjk_fonts() {
            for name in [
                "DejaVuSans.ttf",
                "NotoSansCJK-Regular.txt",
                "fonts.dir",
                "README",
                "",
            ] {
                assert_eq!(rank(name), None, "{name}");
            }
        }

        /// The start of a font with `tables` tables, whole.
        fn font(tables: u8) -> Vec<u8> {
            let mut bytes = vec![0, 1, 0, 0, 0, tables, 0, 0, 0, 0, 0, 0];
            bytes.resize(12 + usize::from(tables) * 16, 0);
            bytes
        }

        #[test]
        fn a_broken_file_is_no_font_and_never_a_panic() {
            assert!(is_font(&font(3)));
            for length in 0..font(3).len() {
                assert!(!is_font(&font(3)[..length]), "cut to {length}");
            }
            assert!(!is_font(&font(0)));
            assert!(!is_font(b"<html>not a font at all</html>"));
        }

        #[test]
        fn a_collection_opens_at_its_first_face() {
            let mut bytes = b"ttcf\0\x01\0\0\0\0\0\x01\0\0\0\x10".to_vec();
            assert!(!is_font(&bytes), "it names a face past its end");
            bytes.extend(font(2));
            assert!(is_font(&bytes));
            bytes[12..16].fill(0xFF);
            assert!(!is_font(&bytes));
        }

        #[test]
        fn the_persons_fonts_come_first_and_a_relative_folder_is_left_out() {
            let var = |name: &str| match name {
                "HOME" => Some(OsString::from("/home/ann")),
                "XDG_DATA_HOME" => Some(OsString::from("data")),
                _ => None,
            };
            let folders = folders(&var);
            assert_eq!(
                folders.first(),
                Some(&PathBuf::from("/home/ann/.local/share/fonts"))
            );
            assert!(folders.contains(&PathBuf::from("/usr/share/fonts")));
            assert!(!folders.contains(&PathBuf::from("data/fonts")));
        }

        #[test]
        fn a_missing_folder_gives_no_font() {
            assert_eq!(find(&[PathBuf::from("/no/such/folder")]), None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cjk_is_asked_for_by_script() {
        for symbol in ['漢', 'か', 'カ', '한', '、', 'Ａ', '𠀀'] {
            assert!(is_cjk(symbol), "{symbol}");
        }
        for symbol in ['a', 'é', 'Ж', '─', '⣿', '→', '😀'] {
            assert!(!is_cjk(symbol), "{symbol}");
        }
    }

    /// Runs one frame of `ctx`, and gives whether it asks for the next one at once.
    #[cfg(not(target_arch = "wasm32"))]
    fn asks_for_a_frame(ctx: &Context, show: impl Fn(&Context)) -> bool {
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| show(ui.ctx()));
        output.textures_delta.clear();
        output
            .viewport_output
            .values()
            .any(|viewport| viewport.repaint_delay.is_zero())
    }

    #[test]
    #[cfg(not(target_arch = "wasm32"))]
    fn a_font_found_on_an_idle_screen_is_drawn_without_any_input() {
        let ctx = Context::default();
        ve_theme::setup(&ctx);
        // egui asks for frames of its own at the start.
        let is_idle = (0..10).any(|_| !asks_for_a_frame(&ctx, |_| {}));
        assert!(is_idle, "egui comes to rest");
        // Any font egui can read stands for the system's.
        let bytes = ctx.fonts(|fonts| {
            let mut data = fonts.definitions().font_data.values();
            data.next().map(|data| (*data.font).as_ref().to_vec())
        });
        let bytes: &'static [u8] = Vec::leak(bytes.expect("the theme has a font"));
        assert!(asks_for_a_frame(&ctx, |ctx| install(ctx, bytes)));
        let rests = (0..10).any(|_| !asks_for_a_frame(&ctx, |ctx| install(ctx, bytes)));
        assert!(rests, "the font is there, so no more frames are asked for");
    }
}
