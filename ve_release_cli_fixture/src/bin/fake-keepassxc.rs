//! Stands in for `keepassxc-cli`: the arguments and messages of KeePassXC 2.8.0 for a text file whose lines are the
//! password, the entry, the attachment's name and then the attachment. See the crate's README.

use std::fs;
use std::io::{self, BufRead as _, Write as _};
use std::process::ExitCode;

const WRONG_PASSWORD: &str = "Error while reading the database: Invalid credentials were provided, please try again.\n\
     If this reoccurs, then your database file may be corrupt.";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let ["attachment-export", "--stdout", database, entry, attachment] = args[..] else {
        println!("2.8.0");
        return ExitCode::SUCCESS;
    };
    let exported = export(database, entry, attachment).and_then(|key| {
        io::stdout()
            .write_all(key.as_bytes())
            .map_err(|e| e.to_string())
    });
    match exported {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

fn export(database: &str, entry: &str, attachment: &str) -> Result<String, String> {
    let text = fs::read_to_string(database)
        .map_err(|e| format!("Failed to open database file {database}: {e}"))?;
    eprint!("Enter password to unlock {database}: ");
    let mut typed = String::new();
    io::stdin()
        .lock()
        .read_line(&mut typed)
        .map_err(|e| e.to_string())?;
    eprintln!();
    let parts: Vec<&str> = text.splitn(4, '\n').collect();
    let [password, has_entry, has_attachment, key] = parts[..] else {
        return Err("Error while reading the database: Failed to read database file.".to_owned());
    };
    if typed.strip_suffix('\n') != Some(password) {
        return Err(WRONG_PASSWORD.to_owned());
    }
    if entry != has_entry {
        return Err(format!("Could not find entry with path {entry}."));
    }
    if attachment != has_attachment {
        return Err(format!("Could not find attachment with name {attachment}."));
    }
    Ok(key.to_owned())
}
