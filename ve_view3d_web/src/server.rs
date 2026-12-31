//! A server for one page: its files out, its pictures in. Only this PC reaches it, and only for the check.

use std::collections::BTreeMap;
use std::io::{self, BufRead as _, BufReader, Read as _, Write as _};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::time::Duration;

/// The most a page may post: a picture of 2048 pixels a side.
const BODY_MAX: usize = 2048 * 2048 * 4;
/// The longest line of a request, and the most lines.
const LINE_MAX: u64 = 8192;
const LINES_MAX: usize = 100;
/// The longest a connection may be silent.
const SILENT_MAX: Duration = Duration::from_secs(10);
/// Messages that wait for the runner.
const WAITING_MAX: usize = 64;

/// What the page said.
pub enum Said {
    /// One of its pictures: name, size, four bytes a pixel.
    Picture {
        name: String,
        size: [u32; 2],
        pixels: Vec<u8>,
    },
    /// All pictures are sent.
    Done(String),
    /// Something went wrong.
    Failed(String),
}

/// Serves the files of a folder from its start to the end of the process.
pub struct Server {
    /// Where.
    pub address: SocketAddr,
    /// What the page said, in the order it came.
    pub said: Receiver<Said>,
}

impl Server {
    /// Serve the files of `folder`.
    pub fn start(folder: &Path) -> io::Result<Self> {
        let mut files = BTreeMap::new();
        for entry in std::fs::read_dir(folder)? {
            let path = entry?.path();
            if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                files.insert(name.to_owned(), path.clone());
            }
        }
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        let address = listener.local_addr()?;
        let (send, said) = sync_channel(WAITING_MAX);
        std::thread::Builder::new()
            .name("server".to_owned())
            .spawn(move || {
                for stream in listener.incoming().flatten() {
                    let (files, send) = (files.clone(), send.clone());
                    // a browser that hangs up early is no failure of the page
                    let answer = move || drop(answer(stream, &files, &send));
                    drop(std::thread::Builder::new().spawn(answer));
                }
            })?;
        Ok(Self { address, said })
    }
}

fn answer(
    stream: TcpStream,
    files: &BTreeMap<String, PathBuf>,
    send: &SyncSender<Said>,
) -> io::Result<()> {
    stream.set_read_timeout(Some(SILENT_MAX))?;
    let mut to = stream.try_clone()?;
    let mut from = BufReader::new(stream);
    let first = line(&mut from)?;
    let mut length = 0;
    for _ in 0..LINES_MAX {
        let header = line(&mut from)?;
        if header.is_empty() {
            break;
        }
        if let Some((key, value)) = header.split_once(':')
            && key.eq_ignore_ascii_case("content-length")
        {
            length = value.trim().parse().unwrap_or(0);
        }
    }
    let mut words = first.split(' ');
    let (method, path) = (words.next(), words.next().unwrap_or("/"));
    let path = path
        .split('?')
        .next()
        .unwrap_or("/")
        .trim_start_matches('/');
    if method == Some("POST") {
        if length > BODY_MAX {
            return reply(&mut to, "413 Content Too Large", "text/plain", b"");
        }
        let mut body = vec![0; length];
        from.read_exact(&mut body)?;
        let known = said(path, body).is_some_and(|said| send.send(said).is_ok());
        let status = if known { "200 OK" } else { "404 Not Found" };
        return reply(&mut to, status, "text/plain", b"");
    }
    let name = if path.is_empty() { "index.html" } else { path };
    // only names found in the folder at the start: a path leads nowhere else
    match files.get(name) {
        Some(file) => reply(&mut to, "200 OK", kind(name), &std::fs::read(file)?),
        None => reply(&mut to, "404 Not Found", "text/plain", b""),
    }
}

fn line(from: &mut BufReader<TcpStream>) -> io::Result<String> {
    let mut line = String::new();
    from.by_ref().take(LINE_MAX).read_line(&mut line)?;
    Ok(line.trim_end().to_owned())
}

fn said(path: &str, body: Vec<u8>) -> Option<Said> {
    let text = |body: Vec<u8>| String::from_utf8_lossy(&body).into_owned();
    match path.split('/').collect::<Vec<_>>()[..] {
        ["done"] => Some(Said::Done(text(body))),
        ["failed"] => Some(Said::Failed(text(body))),
        ["picture", name, w, h] => Some(Said::Picture {
            name: name.to_owned(),
            size: [w.parse().ok()?, h.parse().ok()?],
            pixels: body,
        }),
        _ => None,
    }
}

fn kind(name: &str) -> &'static str {
    match name.rsplit('.').next() {
        Some("html") => "text/html",
        Some("js") => "text/javascript",
        Some("wasm") => "application/wasm",
        _ => "application/octet-stream",
    }
}

fn reply(to: &mut TcpStream, status: &str, kind: &str, body: &[u8]) -> io::Result<()> {
    write!(
        to,
        "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    )?;
    to.write_all(body)
}
