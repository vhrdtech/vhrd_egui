//! The private send against a server on the loopback address.

use std::io::{BufRead as _, BufReader, Read as _, Write as _};
use std::net::TcpListener;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use egui::accesskit::Role;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use ve_basics::RepaintOwner;
use ve_report_ui::{Request, SendFailure};
use vhrd_report::{Address, SendError};

use crate::support::{Window, click, draft, holds, save, tall};

/// How long a test waits for the sending thread before it fails.
const PATIENCE: Duration = Duration::from_secs(20);

/// An answer with a receipt.
const RECEIPT: &[u8] = b"HTTP/1.1 200 OK\r\nContent-Length: 10\r\n\r\naB3dE6gH9j";

/// Takes one report, gives `answer` once told to, and gives the report's bytes.
#[expect(
    clippy::disallowed_methods,
    reason = "a native test server, never on the web"
)]
fn server(answer: &'static [u8]) -> (Address, Sender<()>, JoinHandle<Vec<u8>>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a loopback port");
    let port = listener.local_addr().expect("its address").port();
    let (go, told) = channel();
    let thread = thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("a client");
        let mut reader = BufReader::new(stream.try_clone().expect("a second handle"));
        let mut length = 0;
        loop {
            let mut line = String::new();
            reader.read_line(&mut line).expect("a header");
            let line = line.trim_end().to_lowercase();
            if line.is_empty() {
                break;
            }
            if let Some(bytes) = line.strip_prefix("content-length: ") {
                length = bytes.parse().expect("a length");
            }
        }
        stream
            .write_all(b"HTTP/1.1 100 Continue\r\n\r\n")
            .expect("the client waits");
        let mut body = vec![0; length];
        reader.read_exact(&mut body).expect("the report");
        told.recv().expect("the test says when");
        stream.write_all(answer).expect("the client waits");
        body
    });
    let address = Address::new(&format!("http://127.0.0.1:{port}/")).expect("an address");
    (address, go, thread)
}

/// Presses Send and carries the request out as an app does. The receiver hears every wake of the window.
fn send(h: &mut Window, address: Address) -> (RepaintOwner, Receiver<()>) {
    let owner = RepaintOwner::new(&h.ctx);
    click(h, Role::Button, "Send privately");
    let Some(Request::Send(report)) = h.state_mut().requests.pop() else {
        panic!("a report to send");
    };
    assert!(holds(&report, b"log three"));
    let (wake, woken) = channel();
    h.ctx.set_request_repaint_callback(move |_| {
        // the test may be over
        let _ = wake.send(());
    });
    let repainter = owner.repainter();
    h.state_mut().draft.send(report, address, repainter);
    (owner, woken)
}

/// Draws frames as the window is woken, until the report is no longer on its way.
fn finish(h: &mut Window, woken: &Receiver<()>) {
    h.step();
    while h.state().draft.is_sending() {
        woken
            .recv_timeout(PATIENCE)
            .expect("the thread wakes the window");
        h.step();
    }
    h.run_steps(2);
}

#[test]
fn a_report_is_sent_once_and_its_receipt_shown() {
    let (address, go, server) = server(RECEIPT);
    let mut h = tall(draft());
    let shown = save(&mut h);
    let (_owner, woken) = send(&mut h, address);
    h.run_steps(3);
    let button = h.get_by_role_and_label(Role::Button, "Sending…");
    assert!(button.accesskit_node().is_disabled(), "not twice");
    h.get_by_label_contains("Off: the report is on its way");
    click(&mut h, Role::Button, "Sending…");
    assert!(h.state().requests.is_empty());
    go.send(()).expect("the server waits");
    finish(&mut h, &woken);
    h.get_by_label("Sent. Receipt number aB3dE6gH9j");
    h.get_by_label_contains("Off: this report is sent");
    assert_eq!(server.join().expect("the server"), shown.bytes());
}

#[test]
fn a_failure_keeps_everything_and_points_at_the_file() {
    let closed = TcpListener::bind("127.0.0.1:0").expect("a loopback port");
    let port = closed.local_addr().expect("its address").port();
    drop(closed);
    let address = Address::new(&format!("http://127.0.0.1:{port}/")).expect("an address");
    let mut h = tall(draft());
    let before = h.state().draft.report();
    let (_owner, woken) = send(&mut h, address);
    finish(&mut h, &woken);
    h.get_by_label_contains("Not sent: no connection. Nothing is lost; save it as a file");
    assert_eq!(h.state().draft.report(), before);
    click(&mut h, Role::Button, "Send privately");
    assert_eq!(h.state().requests.len(), 1, "it can be pressed again");
}

/// Nobody draws the window: it was closed.
#[test]
fn the_app_gets_the_receipt_once_without_a_window() {
    let (address, go, server) = server(RECEIPT);
    let mut h = tall(draft());
    let (_owner, _woken) = send(&mut h, address);
    let draft = &mut h.state_mut().draft;
    assert!(draft.send_ended().is_none(), "the server did not answer");
    assert!(draft.is_sending());
    go.send(()).expect("the server waits");
    server.join().expect("the server");
    let ended = loop {
        match draft.send_ended() {
            Some(ended) => break ended,
            None => thread::yield_now(),
        }
    };
    assert_eq!(ended.expect("a receipt").as_str(), "aB3dE6gH9j");
    assert!(!draft.is_sending());
    assert!(draft.send_ended().is_none(), "it is given once");
}

#[test]
fn a_busy_server_may_have_the_report() {
    let (address, go, server) =
        server(b"HTTP/1.1 503 Service Unavailable\r\nContent-Length: 0\r\n\r\n");
    let mut h = tall(draft());
    let (_owner, woken) = send(&mut h, address);
    go.send(()).expect("the server waits");
    finish(&mut h, &woken);
    h.get_by_label_contains("The server takes no reports now. It may have arrived.");
    server.join().expect("the server");
    let ended = h.state_mut().draft.send_ended();
    assert!(
        matches!(
            ended,
            Some(Err(SendFailure::Send(SendError::Full { status: 503 })))
        ),
        "the app gets it after the window showed it: {ended:?}"
    );
}
