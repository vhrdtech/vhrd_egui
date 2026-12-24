//! Every way sending can end, and that each sends once.

use std::time::Duration;

use ve_report::{Address, Packed, Receipt, SendError, Sender, pack};

use crate::server::{Reply, Server};
use crate::zips::{all_parts, report};

fn packed() -> Packed {
    pack(&report(all_parts())).expect("it packs")
}

/// What sending to a server that answers with `reply` ends in; it is asked exactly once.
fn sent(sender: Sender, reply: Reply) -> Result<Receipt, SendError> {
    let server = Server::start(reply);
    let outcome = sender.send(&packed(), &server.address());
    assert_eq!(server.requests().len(), 1, "sent once: {outcome:?}");
    outcome
}

fn answer(status: &'static str, body: &str) -> Reply {
    Reply::Answer(status, "", body.to_owned())
}

#[test]
fn a_report_arrives_and_gives_its_receipt() {
    let server = Server::start(answer("201 Created", "aB3dE6gH9j\n"));
    let packed = packed();
    let receipt = Sender::default()
        .send(&packed, &server.address())
        .expect("a receipt");
    assert_eq!(receipt.as_str(), "aB3dE6gH9j");
    let requests = server.requests();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].head[0], "post /1/report http/1.1");
    assert!(
        requests[0]
            .head
            .contains(&"content-type: application/zip".to_owned()),
        "{:?}",
        requests[0].head
    );
    assert_eq!(requests[0].body, packed.bytes());
}

#[test]
fn a_request_carries_the_report_and_nothing_about_the_sender() {
    let server = Server::start(answer("201 Created", "aB3dE6gH9j\n"));
    Sender::default()
        .send(&packed(), &server.address())
        .expect("a receipt");
    let requests = server.requests();
    let mut names: Vec<&str> = requests[0].head[1..]
        .iter()
        .filter_map(|line| line.split(':').next())
        .collect();
    names.sort_unstable();
    assert_eq!(names, ["content-length", "content-type", "expect", "host"]);
}

#[test]
fn a_server_that_is_not_there_is_offline() {
    // nothing can listen on port 0
    let address = Address::new("http://127.0.0.1:0/").expect("an address");
    let outcome = Sender::default().send(&packed(), &address);
    assert!(matches!(outcome, Err(SendError::Offline(_))), "{outcome:?}");
}

#[test]
fn a_silent_server_is_an_error() {
    assert_eq!(Sender::default().silence_max, Duration::from_secs(20));
    let sender = Sender {
        silence_max: Duration::from_millis(500),
        ..Sender::default()
    };
    let outcome = sent(sender, Reply::Silent);
    assert!(matches!(outcome, Err(SendError::Silent(_))), "{outcome:?}");
}

#[test]
fn a_server_that_hangs_up_is_an_error() {
    let outcome = sent(Sender::default(), Reply::HangUp);
    assert!(matches!(outcome, Err(SendError::Broken(_))), "{outcome:?}");
}

#[test]
fn a_redirect_is_refused_and_not_followed() {
    let other = Server::start(answer("200 OK", "aB3dE6gH9j"));
    let location = format!("Location: {}\r\n", other.address());
    for status in [
        "301 Moved",
        "302 Found",
        "307 Temporary Redirect",
        "308 Permanent",
    ] {
        let outcome = sent(
            Sender::default(),
            Reply::Answer(status, location.clone().leak(), String::new()),
        );
        assert!(
            matches!(outcome, Err(SendError::Redirected { status: 301..=308 })),
            "{status}: {outcome:?}"
        );
    }
    assert_eq!(other.requests(), []);
}

#[test]
fn a_refusal_says_which() {
    for status in [
        "400 Bad Request",
        "403 Forbidden",
        "404 Not Found",
        "500 Error",
    ] {
        let outcome = sent(Sender::default(), answer(status, "aB3dE6gH9j"));
        assert!(
            matches!(outcome, Err(SendError::Refused { status: 400..=500 })),
            "{status}: {outcome:?}"
        );
    }
    for status in [
        "429 Too Many Requests",
        "503 Unavailable",
        "507 Insufficient Storage",
    ] {
        let outcome = sent(Sender::default(), answer(status, ""));
        assert!(
            matches!(outcome, Err(SendError::Full { .. })),
            "{status}: {outcome:?}"
        );
    }
    let outcome = sent(Sender::default(), answer("413 Content Too Large", ""));
    assert!(matches!(outcome, Err(SendError::TooLarge)), "{outcome:?}");
}

#[test]
fn a_server_can_refuse_before_the_report_is_sent() {
    let server = Server::start(Reply::Early("429 Too Many Requests"));
    let outcome = Sender::default().send(&packed(), &server.address());
    assert!(
        matches!(outcome, Err(SendError::Full { status: 429 })),
        "{outcome:?}"
    );
    assert_eq!(server.requests().len(), 1);
}

#[test]
fn an_answer_that_is_no_receipt_is_an_error() {
    for body in [
        "",
        "ok",
        "<html>captive portal</html>",
        &"a".repeat(1 << 20),
    ] {
        let outcome = sent(Sender::default(), answer("200 OK", body));
        assert!(matches!(outcome, Err(SendError::NoReceipt)), "{outcome:?}");
    }
}
