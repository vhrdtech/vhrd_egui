//! A report server on the loopback address that answers every request in one given way.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;

use ve_report::Address;

/// How the server answers.
#[derive(Debug, Clone)]
pub enum Reply {
    /// Takes the report, then answers with this status line, headers and body.
    Answer(&'static str, &'static str, String),
    /// Answers with this status as soon as it has the request's head.
    Early(&'static str),
    /// Takes the report and says nothing.
    Silent,
    /// Takes the report and hangs up.
    HangUp,
}

/// What came in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    /// The request line and the headers, lowercase.
    pub head: Vec<String>,
    pub body: Vec<u8>,
}

#[derive(Debug, Default)]
struct Shared {
    requests: Mutex<Vec<Request>>,
    closed: Mutex<bool>,
    closing: Condvar,
}

/// The server; dropping it releases what is silent.
#[derive(Debug)]
pub struct Server {
    port: u16,
    shared: Arc<Shared>,
}

impl Server {
    pub fn start(reply: Reply) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a loopback port");
        let port = listener.local_addr().expect("its address").port();
        let shared = Arc::new(Shared::default());
        let server = Self {
            port,
            shared: Arc::clone(&shared),
        };
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let (reply, shared) = (reply.clone(), Arc::clone(&shared));
                thread::spawn(move || serve(&stream, &reply, &shared));
            }
        });
        server
    }

    pub fn address(&self) -> Address {
        Address::new(&format!("http://127.0.0.1:{}/1/report", self.port)).expect("an address")
    }

    /// Every request so far; one is noted before it is answered.
    pub fn requests(&self) -> Vec<Request> {
        self.shared.requests.lock().expect("no panic").clone()
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        *self.shared.closed.lock().expect("no panic") = true;
        self.shared.closing.notify_all();
    }
}

fn serve(mut stream: &TcpStream, reply: &Reply, shared: &Shared) {
    let mut reader = BufReader::new(stream);
    let mut head = Vec::new();
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).unwrap_or(0) == 0 {
            return;
        }
        let line = line.trim_end().to_lowercase();
        if line.is_empty() {
            break;
        }
        head.push(line);
    }
    let mut body = Vec::new();
    let early = matches!(reply, Reply::Early(_));
    if !early {
        if head.iter().any(|line| line == "expect: 100-continue") {
            stream
                .write_all(b"HTTP/1.1 100 Continue\r\n\r\n")
                .expect("the client waits");
        }
        let length = head
            .iter()
            .find_map(|line| line.strip_prefix("content-length: "))
            .and_then(|length| length.parse().ok())
            .expect("a length");
        body.resize(length, 0);
        reader.read_exact(&mut body).expect("the whole body");
    }
    shared
        .requests
        .lock()
        .expect("no panic")
        .push(Request { head, body });
    let answer = match reply {
        Reply::Answer(status, headers, body) => format!(
            "HTTP/1.1 {status}\r\n{headers}Content-Length: {}\r\n\r\n{body}",
            body.len()
        ),
        Reply::Early(status) => {
            format!("HTTP/1.1 {status}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
        }
        Reply::Silent => {
            let closed = shared.closed.lock().expect("no panic");
            drop(shared.closing.wait_while(closed, |closed| !*closed));
            return;
        }
        Reply::HangUp => return,
    };
    // the client may be gone already
    drop(stream.write_all(answer.as_bytes()));
}
