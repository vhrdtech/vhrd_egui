//! A download that ended early goes on where it was: only the rest is asked for, and only what adds up is installed.

use std::fs;

use ve_release::manifest::Channel;
use ve_release::view::{Line, Releases, UpdateState};
use ve_self_update::Mode;

use crate::server::Reply;
use crate::support::{Fixture, NEW, Watched, archive, manifest, payload_path, settings};
use crate::{failed, state};

fn installed(w: &Watched) {
    w.until("the new release installed", |v| {
        v.installed.as_deref() == Some(NEW)
    });
}

/// Runs an updater until `half` bytes of the stalling download arrived, then stops it as a quit does.
fn stopped_at(f: &Fixture, half: usize) {
    let w = Watched::start(f.config(), settings(Mode::Download, true));
    arrived(&w, half);
    drop(w);
    f.end_downloads();
    let kept: Vec<u64> = f
        .leftovers()
        .iter()
        .map(|p| fs::metadata(p).expect("a part file").len())
        .collect();
    assert_eq!(kept, [half as u64], "the part file stays");
}

fn arrived(w: &Watched, half: usize) {
    w.until(
        "the first half",
        |v| matches!(state(v), Some(UpdateState::Downloading { done, .. }) if *done == half as u64),
    );
}

/// A stopped download, then a start against `reply`: the release is installed, after requests with these ranges.
fn goes_on(reply: impl Fn(Vec<u8>) -> Reply, ranges: impl Fn(String) -> Vec<Option<String>>) {
    let f = Fixture::new();
    let (payload, half) = f.publish_stalling();
    stopped_at(&f, half);
    f.serve(reply(payload));
    let w = Watched::start(f.config(), settings(Mode::Download, true));
    installed(&w);
    assert_eq!(f.asked(), ranges(format!("bytes={half}-")));
    assert!(f.leftovers().is_empty(), "{:?}", f.leftovers());
}

#[test]
fn a_stopped_download_asks_only_for_the_rest_at_the_next_start() {
    goes_on(Reply::Body, |rest| vec![None, Some(rest)]);
}

#[test]
fn a_server_without_ranges_sends_it_whole_again() {
    goes_on(Reply::NoRange, |rest| vec![None, Some(rest)]);
}

#[test]
fn a_part_with_another_range_than_asked_is_not_used() {
    goes_on(Reply::WrongRange, |rest| vec![None, Some(rest), None]);
}

#[test]
fn altered_kept_bytes_begin_the_download_again_once() {
    let f = Fixture::new();
    let (payload, half) = f.publish_stalling();
    stopped_at(&f, half);
    let part = f.leftovers().pop().expect("a part file");
    let mut kept = fs::read(&part).expect("its bytes");
    kept[0] ^= 1;
    fs::write(&part, kept).expect("altered");
    f.serve(Reply::Body(payload));
    let w = Watched::start(f.config(), settings(Mode::Download, true));
    installed(&w);
    assert_eq!(f.asked(), [None, Some(format!("bytes={half}-")), None]);
}

#[test]
fn an_altered_rest_is_refused_after_one_more_download() {
    let f = Fixture::new();
    let (mut payload, half) = f.publish_stalling();
    stopped_at(&f, half);
    *payload.last_mut().expect("a byte") ^= 1;
    f.serve(Reply::Body(payload));
    let w = Watched::start(f.config(), settings(Mode::Download, true));
    let v = w.until("the refusal", |v| failed(v).is_some());
    assert!(failed(&v).is_some_and(|r| r.contains("SHA-256")), "{v:#?}");
    assert_eq!(f.asked(), [None, Some(format!("bytes={half}-")), None]);
    assert!(f.leftovers().is_empty(), "{:?}", f.leftovers());
}

#[test]
fn the_range_goes_along_with_a_redirect() {
    let f = Fixture::new();
    let (payload, half) = f.publish_stalling();
    stopped_at(&f, half);
    f.server.route("/storage/x", Reply::Body(payload));
    f.serve(Reply::Redirect(format!("{}/storage/x", f.server.url())));
    let w = Watched::start(f.config(), settings(Mode::Download, true));
    installed(&w);
    assert_eq!(
        f.server.ranges("/storage/x"),
        [Some(format!("bytes={half}-"))]
    );
}

#[test]
fn a_redirect_off_the_own_machine_is_not_followed() {
    let f = Fixture::new();
    f.publish_new();
    f.serve(Reply::Redirect("http://release.invalid/x".to_owned()));
    let w = Watched::start(f.config(), settings(Mode::Download, true));
    let v = w.until("the refusal", |v| failed(v).is_some());
    assert!(
        failed(&v).is_some_and(|r| r.contains("release.invalid") && r.contains("not an HTTPS")),
        "{v:#?}"
    );
}

#[test]
fn a_broken_download_goes_on_by_itself_and_not_forever() {
    let f = Fixture::new();
    let payload = f.publish_new();
    let half = payload.len() / 2;
    f.serve(Reply::BreaksOff {
        len: payload.len(),
        body: payload[..half].to_vec(),
    });
    let mut s = settings(Mode::Download, true);
    s.retries_max = 2;
    s.retry_wait = ve_self_update::Secs(1);
    let w = Watched::start(f.config(), s);
    let v = w.until("the wait for the next try", |v| {
        matches!(
            state(v),
            Some(UpdateState::Downloading {
                line: Line::Retrying { .. },
                ..
            })
        )
    });
    assert!(
        matches!(state(&v), Some(UpdateState::Downloading { done, .. }) if *done == half as u64),
        "{v:#?}"
    );
    f.serve(Reply::Body(payload));
    installed(&w);
    assert_eq!(f.asked(), [None, Some(format!("bytes={half}-"))]);
    drop(w);

    let f = Fixture::new();
    f.publish_new();
    f.server.route(&payload_path("0.28.0"), Reply::Hang);
    let mut s = settings(Mode::Download, true);
    s.retries_max = 2;
    s.stall_timeout = ve_self_update::Secs(1);
    let w = Watched::start(f.config(), s);
    w.until("the end of the tries", |v| failed(v).is_some());
    assert_eq!(f.asked().len(), 3, "one download and two more tries");
}

#[test]
fn a_part_of_another_release_is_swept() {
    let f = Fixture::new();
    let (_, half) = f.publish_stalling();
    stopped_at(&f, half);
    let newer = archive("0.29.0");
    let m = manifest(&f.server, Channel::Stable, 42, "0.29.0", &newer);
    f.publish(&m, &f.keys.release, Reply::Body(newer));
    let w = Watched::start(f.config(), settings(Mode::Download, true));
    w.until("the newer release installed", |v| {
        v.installed.as_deref() == Some("0.29.0-ef34aa0")
    });
    assert_eq!(f.server.ranges(&payload_path("0.29.0")), [None]);
    assert!(f.leftovers().is_empty(), "{:?}", f.leftovers());
}

#[cfg(unix)]
#[test]
fn links_in_the_downloads_folder_are_removed_not_followed() {
    use std::os::unix::fs::symlink;
    let f = Fixture::new();
    let (payload, half) = f.publish_stalling();
    stopped_at(&f, half);
    let part = f.leftovers().pop().expect("a part file");
    let outside = f.root.path().join("outside");
    fs::write(&outside, &payload[..half]).expect("a file elsewhere");
    fs::remove_file(&part).expect("the part gone");
    symlink(&outside, &part).expect("a link in its place");
    let lock = f.root.path().join("downloads/.lock");
    fs::remove_file(&lock).expect("the lock gone");
    symlink(f.root.path().join("made"), &lock).expect("a link in its place");
    f.serve(Reply::Body(payload.clone()));
    let w = Watched::start(f.config(), settings(Mode::Download, true));
    installed(&w);
    assert_eq!(f.asked(), [None, None], "nothing read through the link");
    assert_eq!(fs::read(&outside).expect("still there"), payload[..half]);
    assert!(!f.root.path().join("made").exists());
}

#[test]
fn a_paused_download_waits_across_a_restart_and_resumes_on_a_click() {
    let f = Fixture::new();
    let (payload, half) = f.publish_stalling();
    let w = Watched::start(f.config(), settings(Mode::Download, true));
    arrived(&w, half);
    w.releases.pause();
    let paused = UpdateState::Paused {
        version: "0.28.0".to_owned(),
        done: half as u64,
        total: payload.len() as u64,
    };
    w.until("the pause, whatever the line does", |v| {
        state(v) == Some(&paused)
    });
    drop(w);
    f.end_downloads();

    f.serve(Reply::Body(payload));
    let w = Watched::start(f.config(), settings(Mode::Download, true));
    w.until("the check to find it paused", |v| state(v) == Some(&paused));
    assert_eq!(f.asked(), [None], "nothing more asked for");
    w.releases.download();
    installed(&w);
    assert_eq!(f.asked(), [None, Some(format!("bytes={half}-"))]);
}

#[test]
fn a_pause_taken_back_at_once_goes_on() {
    let f = Fixture::new();
    let (payload, half) = f.publish_stalling();
    let w = Watched::start(f.config(), settings(Mode::Download, true));
    arrived(&w, half);
    w.releases.pause();
    w.until("the pause", |v| {
        matches!(state(v), Some(UpdateState::Paused { .. }))
    });
    w.releases.download();
    arrived(&w, half);
    let mut s = settings(Mode::Download, true);
    s.retries_max = 1;
    w.releases.set_settings(s);
    f.serve(Reply::Body(payload));
    f.server.release();
    installed(&w);
}
