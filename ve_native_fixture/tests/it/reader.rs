//! What a screen reader sees of the app. The buses of a desktop are played by the test: one private bus carries the
//! session's names, the accessibility status and the registry, so nothing of the machine's own takes part.

use std::path::Path;
use std::process::Stdio;
use std::sync::{Arc, Mutex, PoisonError};

use zbus::blocking::{Connection, connection};
use zbus::zvariant::OwnedObjectPath;

use super::{App, Bed, Running, Sway, apart, wait_for};

/// An accessible object: the bus name of its app and its path.
type Object = (String, OwnedObjectPath);

const ROOT: &str = "/org/a11y/atspi/accessible/root";

/// The accessibility bus's address, of a desktop with a screen reader on.
struct Status;

#[zbus::interface(name = "org.a11y.Status")]
impl Status {
    #[zbus(property)]
    fn is_enabled(&self) -> bool {
        true
    }

    #[zbus(property)]
    fn screen_reader_enabled(&self) -> bool {
        true
    }
}

struct Address(String);

#[zbus::interface(name = "org.a11y.Bus")]
impl Address {
    fn get_address(&self) -> &str {
        &self.0
    }
}

/// Takes the apps that make themselves known.
#[derive(Clone, Default)]
struct Registry(Arc<Mutex<Vec<Object>>>);

#[zbus::interface(name = "org.a11y.atspi.Socket")]
impl Registry {
    fn embed(&self, plug: Object, #[zbus(connection)] bus: &zbus::Connection) -> Object {
        let mut apps = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        apps.push(plug);
        let root = OwnedObjectPath::try_from(ROOT).expect("a path");
        // the caller takes a unique name only
        let name = bus.unique_name().map(ToString::to_string);
        (name.unwrap_or_default(), root)
    }
}

pub(super) struct Reader {
    // the connection before its bus, and both before the folder of the socket
    bus: Connection,
    _daemon: Running,
    sway: Sway,
    address: String,
    apps: Registry,
}

impl Reader {
    pub(super) fn start() -> Self {
        let sway = Sway::start();
        let socket = sway.runtime().join("bus");
        let address = format!("unix:path={}", socket.display());
        // without folders of services: the machine's own would be started
        let config = sway.runtime().join("bus.conf");
        let text = format!(
            "<busconfig><listen>{address}</listen><policy context=\"default\"><allow send_destination=\"*\" \
             eavesdrop=\"true\"/><allow eavesdrop=\"true\"/><allow own=\"*\"/></policy></busconfig>"
        );
        std::fs::write(&config, text).expect("write the bus's settings");
        let daemon = apart("dbus-daemon", sway.runtime())
            .arg("--nofork")
            .arg(format!("--config-file={}", config.display()))
            .stderr(Stdio::null())
            .spawn()
            .expect("start dbus-daemon");
        let daemon = Running(daemon);
        let apps = Registry::default();
        let bus = wait_for("the bus", || {
            connection::Builder::address(address.as_str())
                .and_then(|b| b.serve_at("/org/a11y/bus", Status))
                .and_then(|b| b.serve_at("/org/a11y/bus", Address(address.clone())))
                .and_then(|b| b.serve_at(ROOT, apps.clone()))
                .and_then(|b| b.name("org.a11y.Bus")?.name("org.a11y.atspi.Registry"))
                .and_then(connection::Builder::build)
                .ok()
        });
        Self {
            bus,
            _daemon: daemon,
            sway,
            address,
            apps,
        }
    }

    fn children(&self, (name, path): &Object) -> Vec<Object> {
        let interface = Some("org.a11y.atspi.Accessible");
        let reply = self
            .bus
            .call_method(Some(name.as_str()), path, interface, "GetChildren", &());
        reply
            .ok()
            .and_then(|reply| reply.body().deserialize().ok())
            .unwrap_or_default()
    }

    /// The windows whose content the reader can read.
    fn windows(&self) -> usize {
        let apps = self.apps.0.lock().unwrap_or_else(PoisonError::into_inner);
        let apps = apps.clone();
        let windows = apps.iter().flat_map(|app| self.children(app));
        // a window without its tree has no children
        windows.filter(|w| !self.children(w).is_empty()).count()
    }
}

impl Bed for Reader {
    fn runtime(&self) -> &Path {
        self.sway.runtime()
    }

    fn display(&self) -> &str {
        self.sway.display()
    }

    fn windows(&self) -> String {
        self.sway.windows()
    }

    fn env(&self) -> Vec<(String, String)> {
        vec![("DBUS_SESSION_BUS_ADDRESS".to_owned(), self.address.clone())]
    }
}

/// Each window's tree comes from a thread of its own.
#[test]
fn a_screen_reader_sees_both_windows() {
    if let Some(what) = super::missing().or((!super::has("dbus-daemon")).then_some("dbus-daemon")) {
        println!("skipped: {what} missing");
        return;
    }
    let app = App::on(Reader::start(), &["--threads"], "vulkan,gl");
    wait_for("both windows' trees", || {
        (Reader::windows(&app.bed) == 2).then_some(())
    });
}
