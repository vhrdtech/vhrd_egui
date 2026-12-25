//! `pass-bytes N`: passes the first N bytes of stdin to stdout as they come, then ends. The line of the scratch site
//! that breaks in the middle of a file: `head -c` holds bytes back, and `dd` counts a short read as a whole block.

use std::env;
use std::io::{self, Read, Write};
use std::process::ExitCode;

fn main() -> ExitCode {
    let Some(mut left) = env::args().nth(1).and_then(|n| n.parse::<usize>().ok()) else {
        eprintln!("pass-bytes: no number of bytes");
        return ExitCode::FAILURE;
    };
    let (mut from, mut to) = (io::stdin().lock(), io::stdout().lock());
    let mut buffer = [0; 1 << 16];
    while left > 0 {
        let most = left.min(buffer.len());
        // either end may close first; the line is broken then too
        let Ok(n @ 1..) = from.read(&mut buffer[..most]) else {
            break;
        };
        if to
            .write_all(&buffer[..n])
            .and_then(|()| to.flush())
            .is_err()
        {
            break;
        }
        left -= n;
    }
    ExitCode::SUCCESS
}
