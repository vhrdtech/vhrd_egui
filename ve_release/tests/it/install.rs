//! The Linux install and uninstall in a scratch home.

use std::ffi::OsStr;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use ve_release::install::{self, App, Home, InstallError, Warning};
use ve_release::layout::{LocalBuild, ReleaseInfo, Source};

const APP: App<'static> = App {
    name: "scopewright",
    program: "scopewright-app",
    launcher: "scopewright",
    desktop: "scopewright.desktop",
    icon: Some("scopewright.svg"),
    desktop_id: "tech.vhrd.Scopewright",
};

const DESKTOP: &str =
    "[Desktop Entry]\nType=Application\nName=Scopewright\nExec=scopewright %F\nIcon=scopewright\n";

/// A release folder as the archive unpacks it, in `dir`.
fn release_folder(dir: &Path, tag: &str) -> PathBuf {
    fs::create_dir_all(dir).expect("a release folder");
    fs::write(dir.join(APP.program), format!("app {tag}")).expect("the program");
    fs::write(dir.join(APP.launcher), format!("launcher {tag}")).expect("the launcher");
    fs::write(dir.join(APP.desktop), DESKTOP).expect("the desktop entry");
    fs::write(dir.join("scopewright.svg"), format!("<svg>{tag}</svg>")).expect("the icon");
    dir.to_owned()
}

fn info(version: &str) -> ReleaseInfo {
    ReleaseInfo {
        version: version.to_owned(),
        commit: Some("ef34aa1d2c".to_owned()),
        source: Source::Installer,
        installed: SystemTime::UNIX_EPOCH + Duration::from_secs(1_797_638_400),
    }
}

#[test]
fn install_places_everything_and_uninstall_keeps_user_data() {
    let scratch = tempfile::tempdir().expect("a scratch home");
    let root = scratch.path();
    let bin = root.join(".local/bin");
    let home = Home::at(root).with_path(OsStr::new(&format!("/usr/bin:{}", bin.display())));
    let unpacked = release_folder(&root.join("Downloads/scopewright-0.28.0"), "0.28.0");

    let installed = install::install(&home, &APP, &unpacked, &info("0.28.0")).expect("installed");
    assert_eq!(installed.release.as_str(), "0.28.0-ef34aa1");
    assert_eq!(installed.warnings, []);
    assert_eq!(installed.launcher, bin.join("scopewright"));
    assert_eq!(
        fs::read_to_string(&installed.launcher).expect("the launcher"),
        "launcher 0.28.0"
    );
    let mode = fs::metadata(&installed.launcher)
        .expect("the launcher")
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, 0o755);
    let desktop = fs::read_to_string(&installed.desktop).expect("the entry");
    assert_eq!(
        installed.desktop,
        root.join(".local/share/applications/tech.vhrd.Scopewright.desktop")
    );
    assert!(
        desktop.contains(&format!("Exec=\"{}\" %F\n", installed.launcher.display())),
        "{desktop}"
    );
    assert!(
        desktop.contains("Icon=tech.vhrd.Scopewright\n"),
        "{desktop}"
    );
    let icon = installed.icon.expect("an icon");
    assert_eq!(
        icon,
        root.join(".local/share/icons/hicolor/scalable/apps/tech.vhrd.Scopewright.svg")
    );
    assert!(
        !fs::symlink_metadata(&icon)
            .expect("the icon")
            .file_type()
            .is_symlink(),
        "copied, not linked"
    );

    let layout = home.layout(&APP);
    let state = layout.state().expect("a state");
    assert_eq!(state.current.as_ref(), Some(&installed.release));
    assert_eq!(
        (state.good.as_ref(), state.trial.as_ref()),
        (Some(&installed.release), None),
        "started by hand"
    );

    let again = install::install(&home, &APP, &unpacked, &info("0.28.0")).expect("installed again");
    assert_eq!(
        again.release, installed.release,
        "a second install reuses the kept release"
    );

    let settings = root.join(".config/scopewright/settings.toml");
    let data = root.join(".local/share/scopewright/captures/a.bin");
    for kept in [&settings, &data] {
        fs::create_dir_all(kept.parent().expect("a parent")).expect("a user folder");
        fs::write(kept, b"mine").expect("user data");
    }

    let removed = install::uninstall(&home, &APP)
        .expect("uninstalled")
        .removed;
    assert_eq!(removed.len(), 4, "{removed:?}");
    for gone in [
        &installed.launcher,
        &installed.desktop,
        &icon,
        &layout.root().to_owned(),
    ] {
        assert!(!gone.exists(), "{} stays", gone.display());
    }
    assert!(
        settings.is_file() && data.is_file(),
        "settings and data stay"
    );
    assert!(bin.is_dir(), "the shared bin folder stays");
    assert_eq!(
        install::uninstall(&home, &APP)
            .expect("nothing left")
            .removed,
        Vec::<PathBuf>::new()
    );
}

#[test]
fn a_local_build_installs_on_trial_and_warns_off_path() {
    let scratch = tempfile::tempdir().expect("a scratch home");
    let root = scratch.path();
    let home = Home::at(root);
    let build = release_folder(&root.join("git/scopewright/target/deploy"), "local");
    let files: Vec<PathBuf> = [APP.program, APP.launcher, APP.desktop, "scopewright.svg"]
        .iter()
        .map(|f| build.join(f))
        .collect();
    let local = LocalBuild {
        files: &files,
        version: "0.29.0",
        commit: Some("0badc0de-dirty"),
        now: SystemTime::UNIX_EPOCH + Duration::from_secs(1_797_638_400),
    };

    let installed = install::install_local(&home, &APP, &local).expect("installed");
    assert_eq!(installed.release.as_str(), "0.29.0-0badc0d-local1");
    assert_eq!(
        installed.warnings,
        [Warning::BinNotOnPath(root.join(".local/bin"))]
    );
    let state = home.layout(&APP).state().expect("a state");
    assert_eq!(
        state.trial.as_ref(),
        Some(&installed.release),
        "a local build proves itself like any release"
    );
    let second = install::install_local(&home, &APP, &local).expect("installed");
    assert_eq!(second.release.as_str(), "0.29.0-0badc0d-local2");
}

#[test]
fn uninstall_refuses_a_folder_without_state() {
    let scratch = tempfile::tempdir().expect("a scratch home");
    let home = Home::at(scratch.path());
    let foreign = scratch.path().join(".local/lib/scopewright");
    fs::create_dir_all(&foreign).expect("a folder of something else");
    fs::write(foreign.join("keep.txt"), b"x").expect("a file");
    let err = install::uninstall(&home, &APP).expect_err("refused");
    assert!(
        matches!(err, InstallError::NotAnInstall(ref p) if *p == foreign),
        "{err:?}"
    );
    assert!(foreign.join("keep.txt").is_file());
}

#[test]
fn a_release_without_exec_is_not_installed_half() {
    let scratch = tempfile::tempdir().expect("a scratch home");
    let root = scratch.path();
    let home = Home::at(root);
    let unpacked = release_folder(&root.join("unpacked"), "x");
    fs::write(unpacked.join(APP.desktop), "[Desktop Entry]\nName=x\n").expect("a bad entry");
    let err = install::install(&home, &APP, &unpacked, &info("0.1.0")).expect_err("refused");
    assert!(
        matches!(
            err,
            InstallError::Desktop {
                problem: "no Exec= line",
                ..
            }
        ),
        "{err:?}"
    );
    assert!(
        !root
            .join(".local/share/applications")
            .join("tech.vhrd.Scopewright.desktop")
            .exists()
    );
}
