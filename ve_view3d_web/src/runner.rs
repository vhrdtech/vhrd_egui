//! The runner: serves the page, opens the browsers, compares.

use std::collections::BTreeMap;
use std::error::Error;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, Instant};

use egui_wgpu::wgpu;
use ve_gpu::headless::{Headless, HeadlessOptions};

use crate::browser::{Browser, OpenError};
use crate::compare::Difference;
use crate::pictures::Picture;
use crate::read::Reading;
use crate::server::{Said, Server};

/// The longest a browser may take for the whole page.
const PAGE_MAX: Duration = Duration::from_secs(90);

const USAGE: &str = "\
Usage: ve_view3d_web PAGE_FOLDER [--serve | --only chromium|firefox]

Opens the page in a headless Chromium and Firefox on WebGL2 and compares its pictures with the native ones.
The pictures go into PAGE_FOLDER/pictures. Firefox has no WebGL without a display, so it runs in a headless sway
of its own. A browser that is not installed is skipped, and said so.

  --serve   leave the page open for a browser of your own";

type Pictures = BTreeMap<String, ([u32; 2], Vec<u8>)>;

/// Run by the arguments of the process.
pub fn main() -> ExitCode {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let words: Vec<_> = args.iter().map(String::as_str).collect();
    let result = match words[..] {
        [folder, "--serve"] if !folder.starts_with('-') => serve(Path::new(folder)),
        [folder] if !folder.starts_with('-') => check(Path::new(folder), &Browser::ALL),
        [folder, "--only", name] => match Browser::ALL.iter().find(|b| b.name() == name) {
            Some(browser) => check(Path::new(folder), &[*browser]),
            None => Err(format!("no browser {name}\n\n{USAGE}").into()),
        },
        ["-h" | "--help"] => {
            println!("{USAGE}");
            Ok(true)
        }
        _ => Err(USAGE.into()),
    };
    match result {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::from(2)
        }
    }
}

fn serve(folder: &Path) -> Result<bool, Box<dyn Error>> {
    let server = Server::start(folder)?;
    println!("http://{}/?renderer=webgl", server.address);
    println!("http://{}/?renderer=webgpu", server.address);
    for said in server.said {
        match said {
            Said::Picture { name, .. } => println!("picture {name}"),
            Said::Done(words) => println!("{words}"),
            Said::Failed(words) => println!("failed: {words}"),
        }
    }
    Ok(true)
}

fn check(folder: &Path, browsers: &[Browser]) -> Result<bool, Box<dyn Error>> {
    let pictures = folder.join("pictures");
    std::fs::create_dir_all(&pictures)?;
    let native = native()?;
    save(&pictures, "native", &native)?;
    let mut good = true;
    for browser in browsers {
        let server = Server::start(folder)?;
        let address = format!("http://{}/?renderer=webgl", server.address);
        let profile = tempfile::tempdir()?;
        let running = match browser.open(&address, profile.path()) {
            Ok(running) => running,
            Err(OpenError::Missing(what)) => {
                println!("{}: skipped, {what} is not installed", browser.name());
                continue;
            }
            Err(e) => return Err(e.into()),
        };
        let (theirs, words) = listen(&server);
        drop(running);
        println!("{}: {words}", browser.name());
        save(&pictures, browser.name(), &theirs)?;
        good &= same(&native, &theirs);
    }
    Ok(good)
}

/// What a page sends until it is done, fails or takes too long.
fn listen(server: &Server) -> (Pictures, String) {
    let mut pictures = Pictures::new();
    let end = Instant::now() + PAGE_MAX;
    loop {
        let left = end.saturating_duration_since(Instant::now());
        match server.said.recv_timeout(left) {
            Ok(Said::Picture { name, size, pixels }) => {
                pictures.insert(name, (size, pixels));
            }
            Ok(Said::Done(words)) => return (pictures, words),
            Ok(Said::Failed(words)) => return (pictures, format!("failed: {words}")),
            Err(_) => return (pictures, format!("nothing more after {PAGE_MAX:?}")),
        }
    }
}

/// Whether each of `native` is among `theirs` and looks the same.
fn same(native: &Pictures, theirs: &Pictures) -> bool {
    let mut good = true;
    for (name, (size, pixels)) in native {
        let one = theirs.get(name).filter(|(s, _)| s == size);
        let Some(d) = one.and_then(|(_, p)| Difference::between(pixels, p, size[0] as usize))
        else {
            println!("  {name}: missing");
            good = false;
            continue;
        };
        let word = if d.is_same() { "same" } else { "DIFFERENT" };
        println!(
            "  {name}: {word}, {} of {} pixels differ, at most {} in a block",
            d.differ, d.covered, d.in_block
        );
        good &= d.is_same();
    }
    good
}

/// The pictures on a software adapter, as the browsers have one.
fn native() -> Result<Pictures, Box<dyn Error>> {
    let gpu = Headless::new(HeadlessOptions {
        webgl2_limits: true,
        ..HeadlessOptions::default()
    })?;
    println!("native: {}", gpu.adapter_name());
    let mut all = Pictures::new();
    for picture in Picture::ALL {
        let texture = picture.draw(gpu.render_state());
        let reading = Reading::start(gpu.render_state(), &texture);
        gpu.render_state()
            .device
            .poll(wgpu::PollType::wait_indefinitely())?;
        let pixels = reading.take().ok_or("the picture did not come back")?;
        all.insert(picture.name().to_owned(), (reading.size, pixels));
    }
    Ok(all)
}

fn save(folder: &Path, whose: &str, pictures: &Pictures) -> Result<(), image::ImageError> {
    for (name, ([w, h], pixels)) in pictures {
        let path: PathBuf = folder.join(format!("{whose}-{name}.png"));
        if pixels.len() == *w as usize * *h as usize * 4 {
            image::save_buffer(path, pixels, *w, *h, image::ColorType::Rgba8)?;
        }
    }
    Ok(())
}
