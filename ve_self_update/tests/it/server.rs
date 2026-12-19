//! A small HTTP/1.1 server on the loopback address that answers each path as a test says: a body, a body that
//! breaks off, no answer at all, or 404.

use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{Shutdown, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;

/// How the server answers a path.
#[derive(Clone)]
pub enum Reply {
    /// 200 with this body.
    Body(Vec<u8>),
    /// 200 announcing `len` bytes, then this shorter body, then the connection closes.
    BreaksOff { len: usize, body: Vec<u8> },
    /// Reads the request and never answers, until the server is dropped.
    Hang,
}

#[derive(Default)]
struct Routes {
    replies: HashMap<String, Reply>,
    hits: Vec<String>,
}

/// The server; dropping it releases every hanging connection and ends the accept loop.
pub struct Server {
    addr: SocketAddr,
    routes: Arc<Mutex<Routes>>,
    closed: Arc<(Mutex<bool>, Condvar)>,
    stop: Arc<AtomicBool>,
}

/// Longest request head read.
const HEAD_BYTES_MAX: usize = 8 << 10;

impl Server {
    pub fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a loopback port");
        let addr = listener.local_addr().expect("its address");
        let routes = Arc::new(Mutex::new(Routes::default()));
        let closed = Arc::new((Mutex::new(false), Condvar::new()));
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
            .filter(|h| *h == path)
            .count()
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        let (lock, cvar) = &*self.closed;
        *lock.lock().expect("closed") = true;
        cvar.notify_all();
        // wakes the accept loop so it sees the stop
        TcpStream::connect(self.addr).ok();
    }
}

fn answer(mut stream: TcpStream, routes: &Mutex<Routes>, closed: &(Mutex<bool>, Condvar)) {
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
    let reply = {
        let mut routes = routes.lock().expect("routes");
        routes.hits.push(path.clone());
        routes.replies.get(&path).cloned()
    };
    let (status, len, body) = match reply {
        Some(Reply::Body(body)) => ("200 OK", body.len(), body),
        Some(Reply::BreaksOff { len, body }) => ("200 OK", len, body),
        Some(Reply::Hang) => {
            let (lock, cvar) = closed;
            let mut done = lock.lock().expect("closed");
            while !*done {
                done = cvar.wait(done).expect("closed");
            }
            return;
        }
        None => ("404 Not Found", 0, Vec::new()),
    };
    let head = format!("HTTP/1.1 {status}\r\nContent-Length: {len}\r\nConnection: close\r\n\r\n");
    stream.write_all(head.as_bytes()).ok();
    stream.write_all(&body).ok();
    stream.flush().ok();
    stream.shutdown(Shutdown::Both).ok();
}
