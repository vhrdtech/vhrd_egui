//! A small HTTP/1.1 server on the loopback address that answers each path as a test says: a body or the asked part of
//! it, a body that breaks off or stalls, a redirect, no answer at all, or 404.

use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{Shutdown, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;

/// How the server answers a path.
#[derive(Clone)]
pub enum Reply {
    /// This body: 200 with all of it, 206 with the asked range, 416 for a range past its end.
    Body(Vec<u8>),
    /// 200 with all of this body, whatever range was asked for.
    NoRange(Vec<u8>),
    /// 206 with all of this body to any request with a range, said to start at 0; 200 without a range.
    WrongRange(Vec<u8>),
    /// As [`Reply::Body`], but only the bytes before `until` of the body come; then nothing, until
    /// [`Server::release`] or the server is dropped.
    Stalls { body: Vec<u8>, until: usize },
    /// 302 to this location.
    Redirect(String),
    /// 200 announcing `len` bytes, then this shorter body, then the connection closes.
    BreaksOff { len: usize, body: Vec<u8> },
    /// Reads the request and never answers, until the server is dropped.
    Hang,
}

#[derive(Default)]
struct Routes {
    replies: HashMap<String, Reply>,
    hits: Vec<(String, Option<String>)>,
}

/// The server; dropping it releases every hanging connection and ends the accept loop.
pub struct Server {
    addr: SocketAddr,
    routes: Arc<Mutex<Routes>>,
    closed: Arc<Gate>,
    stop: Arc<AtomicBool>,
}

/// Holds connections open; opened once for those that wait, or for good.
#[derive(Default)]
struct Gate {
    state: Mutex<(u64, bool)>,
    changed: Condvar,
}

impl Gate {
    fn wait(&self) {
        let mut state = self.state.lock().expect("the gate");
        let at = state.0;
        while state.0 == at && !state.1 {
            state = self.changed.wait(state).expect("the gate");
        }
    }

    fn open(&self, for_good: bool) {
        let mut state = self.state.lock().expect("the gate");
        *state = (state.0 + 1, for_good);
        self.changed.notify_all();
    }
}

/// Longest request head read.
const HEAD_BYTES_MAX: usize = 8 << 10;

impl Server {
    pub fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a loopback port");
        let addr = listener.local_addr().expect("its address");
        let routes = Arc::new(Mutex::new(Routes::default()));
        let closed = Arc::new(Gate::default());
        let stop = Arc::new(AtomicBool::new(false));
        let (r, c, s) = (Arc::clone(&routes), Arc::clone(&closed), Arc::clone(&stop));
        thread::spawn(move || {
            for stream in listener.incoming() {
                if s.load(Ordering::SeqCst) {
                    return;
                }
                let Ok(stream) = stream else { continue };
                let (r, c) = (Arc::clone(&r), Arc::clone(&c));
                thread::spawn(move || answer(stream, &r, &c));
            }
        });
        Self {
            addr,
            routes,
            closed,
            stop,
        }
    }

    /// `http://127.0.0.1:PORT`.
    pub fn url(&self) -> String {
        format!("http://{}", self.addr)
    }

    /// Answers `path` with `reply` from now on.
    pub fn route(&self, path: &str, reply: Reply) {
        self.routes
            .lock()
            .expect("routes")
            .replies
            .insert(path.to_owned(), reply);
    }

    /// How many requests asked for `path`.
    pub fn hits(&self, path: &str) -> usize {
        self.routes
            .lock()
            .expect("routes")
            .hits
            .iter()
            .filter(|(p, _)| p == path)
            .count()
    }

    /// The `Range` header of each request for `path`, in order.
    pub fn ranges(&self, path: &str) -> Vec<Option<String>> {
        self.routes
            .lock()
            .expect("routes")
            .hits
            .iter()
            .filter(|(p, _)| p == path)
            .map(|(_, range)| range.clone())
            .collect()
    }

    /// Closes every connection that hangs or stalls now.
    pub fn release(&self) {
        self.closed.open(false);
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        self.closed.open(true);
        // wakes the accept loop so it sees the stop
        TcpStream::connect(self.addr).ok();
    }
}

fn answer(mut stream: TcpStream, routes: &Mutex<Routes>, closed: &Gate) {
    let mut head = Vec::new();
    let mut byte = [0u8; 1];
    while !head.ends_with(b"\r\n\r\n") && head.len() < HEAD_BYTES_MAX {
        match stream.read(&mut byte) {
            Ok(1) => head.push(byte[0]),
            _ => return,
        }
    }
    let head = String::from_utf8_lossy(&head);
    let path = head.split(' ').nth(1).unwrap_or("").to_owned();
    let range = head.lines().find_map(|line| {
        let (name, value) = line.split_once(':')?;
        name.eq_ignore_ascii_case("range")
            .then(|| value.trim().to_owned())
    });
    let from = range
        .as_deref()
        .and_then(|r| r.strip_prefix("bytes=")?.strip_suffix('-')?.parse().ok())
        .unwrap_or(0usize);
    let reply = {
        let mut routes = routes.lock().expect("routes");
        routes.hits.push((path.clone(), range.clone()));
        routes.replies.get(&path).cloned()
    };
    let mut stalls = false;
    let (status, len, extra, body) = match reply {
        Some(Reply::Body(body)) => part_of(&body, from, body.len()),
        Some(Reply::Stalls { body, until }) => {
            stalls = true;
            part_of(&body, from, until)
        }
        Some(Reply::NoRange(body)) => ("200 OK", body.len(), String::new(), body),
        Some(Reply::WrongRange(body)) if range.is_some() => {
            let said = format!(
                "Content-Range: bytes 0-{}/{}\r\n",
                body.len() - 1,
                body.len()
            );
            ("206 Partial Content", body.len(), said, body)
        }
        Some(Reply::WrongRange(body)) => ("200 OK", body.len(), String::new(), body),
        Some(Reply::BreaksOff { len, body }) => ("200 OK", len, String::new(), body),
        Some(Reply::Redirect(to)) => {
            let to = format!("Location: {to}\r\n");
            ("302 Found", 0, to, Vec::new())
        }
        Some(Reply::Hang) => {
            closed.wait();
            return;
        }
        None => ("404 Not Found", 0, String::new(), Vec::new()),
    };
    let head =
        format!("HTTP/1.1 {status}\r\nContent-Length: {len}\r\n{extra}Connection: close\r\n\r\n");
    stream.write_all(head.as_bytes()).ok();
    stream.write_all(&body).ok();
    stream.flush().ok();
    if stalls {
        closed.wait();
    }
    stream.shutdown(Shutdown::Both).ok();
}

/// The answer to a request for `body` from byte `from` on, of which only the bytes before `until` are sent.
fn part_of(body: &[u8], from: usize, until: usize) -> (&'static str, usize, String, Vec<u8>) {
    if from >= body.len() {
        return ("416 Range Not Satisfiable", 0, String::new(), Vec::new());
    }
    let sent = body.get(from..until).unwrap_or_default().to_vec();
    if from == 0 {
        return ("200 OK", body.len(), String::new(), sent);
    }
    let said = format!(
        "Content-Range: bytes {from}-{}/{}\r\n",
        body.len() - 1,
        body.len()
    );
    ("206 Partial Content", body.len() - from, said, sent)
}
