//! Safe unpacking of a release archive into an empty folder (CHR-48).
//!
//! A release archive is untrusted until the whole chain before it has passed (signature, serial, size, hash), and
//! the unpacker assumes nothing even then. It writes only regular files and folders, and only below the folder it
//! is given:
//!
//! - Entry names are printable ASCII without `\ : * ? " < > |`, relative, without `..`, empty or `.` parts (a
//!   leading `./` excepted), and without a Windows device name (`CON`, `NUL`, `COM1`, ...) or a part ending in a dot
//!   or space. The same archive therefore unpacks to the same tree on Linux and Windows.
//! - Two entries may not name the same path, also not in another letter case.
//! - Links, devices, FIFOs, sparse and encrypted entries are refused, and so is any compression but stored and
//!   deflate.
//! - [`Limits`] caps the entry count, the total size, the path length and depth. A size is checked against the
//!   bytes actually written, never only against what a header claims.
//! - Files are created new (`create_new`), so nothing that exists is overwritten or followed. A file is executable
//!   exactly when the archive gives it an execute bit; set-id and sticky bits are dropped.
//!
//! On a refusal the folder keeps what was written so far: the caller unpacks into a staging folder and removes it.

use std::collections::HashMap;
use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, Write};
use std::path::{Path, PathBuf};

/// The caps on one archive.
///
/// The defaults fit an app's release folder (a binary, a launcher, a desktop entry, an icon, a licence) with a wide
/// margin; an app with a bigger payload raises them through its settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    /// Most entries, and most files and folders made: a folder made for a file's path counts too.
    pub entries_max: u32,
    /// Most bytes of all files together, as written.
    pub bytes_max: u64,
    /// Longest path of an entry, in bytes.
    pub path_bytes_max: usize,
    /// Most folders a path may go down.
    pub depth_max: usize,
}

/// [`Limits::entries_max`] by default.
pub const ENTRIES_MAX_DEFAULT: u32 = 4096;
/// [`Limits::bytes_max`] by default: 1 GiB.
pub const BYTES_MAX_DEFAULT: u64 = 1 << 30;
/// [`Limits::path_bytes_max`] by default.
pub const PATH_BYTES_MAX_DEFAULT: usize = 512;
/// [`Limits::depth_max`] by default.
pub const DEPTH_MAX_DEFAULT: usize = 16;

impl Default for Limits {
    fn default() -> Self {
        Self {
            entries_max: ENTRIES_MAX_DEFAULT,
            bytes_max: BYTES_MAX_DEFAULT,
            path_bytes_max: PATH_BYTES_MAX_DEFAULT,
            depth_max: DEPTH_MAX_DEFAULT,
        }
    }
}

/// Bytes a tar stream may carry per entry beyond the file's own: its header, padding and a short extension header.
const TAR_ENTRY_OVERHEAD: u64 = 4096;

/// The archive formats of a release.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    /// A gzip-compressed tar, the Linux payload.
    TarGz,
    /// A zip, the Windows payload.
    Zip,
}

impl Format {
    /// The format a file name ends in: `.tar.gz`, `.tgz` or `.zip`.
    pub fn of_name(name: &str) -> Option<Self> {
        let lower = name.to_ascii_lowercase();
        if lower.ends_with(".tar.gz") || lower.ends_with(".tgz") {
            Some(Self::TarGz)
        } else if lower.ends_with(".zip") {
            Some(Self::Zip)
        } else {
            None
        }
    }
}

/// What an unpack wrote.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Unpacked {
    /// Regular files written.
    pub files: u32,
    /// Folders made.
    pub dirs: u32,
    /// Bytes of all files.
    pub bytes: u64,
}

/// Why an unpack stopped.
#[derive(Debug)]
pub enum UnpackError {
    /// The folder to unpack into is missing, not a folder or not empty.
    Dest(PathBuf),
    /// Reading the archive failed: malformed, truncated, or the stream cap was hit.
    Read(io::Error),
    /// The zip's structure is malformed.
    Zip(zip::result::ZipError),
    /// An entry breaks a rule.
    Refused {
        /// The entry's name as the archive gives it, lossily decoded.
        entry: String,
        /// The rule it breaks.
        why: Refusal,
    },
    /// Writing below the folder failed.
    Write {
        /// The path being written.
        path: PathBuf,
        /// The cause.
        source: io::Error,
    },
}

impl fmt::Display for UnpackError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Dest(path) => write!(f, "{} is not an empty folder", path.display()),
            Self::Read(e) => write!(f, "the archive is unreadable: {e}"),
            Self::Zip(e) => write!(f, "the zip is unreadable: {e}"),
            Self::Refused { entry, why } => write!(f, "refused entry {entry:?}: {why}"),
            Self::Write { path, source } => write!(f, "cannot write {}: {source}", path.display()),
        }
    }
}

impl std::error::Error for UnpackError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Read(e) | Self::Write { source: e, .. } => Some(e),
            Self::Zip(e) => Some(e),
            Self::Dest(_) | Self::Refused { .. } => None,
        }
    }
}

/// The rule an entry breaks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// Its name breaks a naming rule.
    Name(NameProblem),
    /// It is not a regular file or folder: a link, device, FIFO or sparse file.
    Kind,
    /// It is encrypted.
    Encrypted,
    /// Its compression is neither stored nor deflate.
    Compression,
    /// A file or folder of that name, perhaps in another letter case, came before; or a path goes through a file.
    Clash,
    /// The archive has more entries than [`Limits::entries_max`].
    TooManyEntries,
    /// The files together would exceed [`Limits::bytes_max`].
    TooLarge,
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Name(p) => write!(f, "{p}"),
            Self::Kind => f.write_str("not a regular file or folder"),
            Self::Encrypted => f.write_str("encrypted"),
            Self::Compression => f.write_str("compressed other than stored or deflate"),
            Self::Clash => f.write_str("clashes with an entry before it"),
            Self::TooManyEntries => f.write_str("too many entries"),
            Self::TooLarge => f.write_str("the files exceed the size cap"),
        }
    }
}

/// The naming rule an entry's name breaks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NameProblem {
    /// Not ASCII, a control character, or one of `\ : * ? " < > |`.
    Character,
    /// It starts with `/`.
    Absolute,
    /// A `..` part.
    Parent,
    /// An empty or `.` part past the start.
    EmptyPart,
    /// A Windows device name, or a part ending in a dot or space.
    Reserved,
    /// Longer than [`Limits::path_bytes_max`].
    TooLong,
    /// Deeper than [`Limits::depth_max`].
    TooDeep,
    /// Names nothing: a file entry named `./`.
    Empty,
    /// A zip whose Unicode path field names another path than its plain name.
    Ambiguous,
}

impl fmt::Display for NameProblem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Character => "a character outside printable ASCII or one Windows forbids",
            Self::Absolute => "an absolute path",
            Self::Parent => "a `..` part",
            Self::EmptyPart => "an empty or `.` part",
            Self::Reserved => "a name Windows reserves",
            Self::TooLong => "a path over the length cap",
            Self::TooDeep => "a path over the depth cap",
            Self::Empty => "no name",
            Self::Ambiguous => "two different names",
        })
    }
}

/// Unpacks the archive file `archive` in `format` into the empty folder `dest`.
///
/// # Errors
///
/// See [`UnpackError`]; any refusal stops at the first entry that breaks a rule.
pub fn unpack_file(
    archive: &Path,
    format: Format,
    dest: &Path,
    limits: &Limits,
) -> Result<Unpacked, UnpackError> {
    let file = File::open(archive).map_err(UnpackError::Read)?;
    match format {
        Format::TarGz => unpack_tar_gz(io::BufReader::new(file), dest, limits),
        Format::Zip => unpack_zip(io::BufReader::new(file), dest, limits),
    }
}

/// Unpacks a gzip-compressed tar into the empty folder `dest`.
///
/// # Errors
///
/// See [`UnpackError`].
pub fn unpack_tar_gz(
    archive: impl Read,
    dest: &Path,
    limits: &Limits,
) -> Result<Unpacked, UnpackError> {
    unpack_tar(flate2::read::MultiGzDecoder::new(archive), dest, limits)
}

/// Unpacks an uncompressed tar into the empty folder `dest`.
///
/// The tar stream itself is capped at [`Limits::bytes_max`] plus a few KiB per entry, so neither a header nor an
/// extension can make the reader hold more.
///
/// # Errors
///
/// See [`UnpackError`].
pub fn unpack_tar(
    archive: impl Read,
    dest: &Path,
    limits: &Limits,
) -> Result<Unpacked, UnpackError> {
    let mut out = Out::new(dest, limits)?;
    let stream_max = limits
        .bytes_max
        .saturating_add(u64::from(limits.entries_max).saturating_mul(TAR_ENTRY_OVERHEAD));
    let mut tar = tar::Archive::new(Capped {
        inner: archive,
        left: stream_max,
    });
    for entry in tar.entries().map_err(UnpackError::Read)? {
        let entry = entry.map_err(UnpackError::Read)?;
        let raw = entry.path_bytes().into_owned();
        out.count(&raw)?;
        let kind = entry.header().entry_type();
        if kind.is_pax_global_extensions() {
            // Carries no file; the tar reader applies nothing from it to later entries.
            continue;
        }
        if kind.is_dir() {
            out.dir(&raw)?;
        } else if kind.is_file() {
            let mode = entry.header().mode().map_err(UnpackError::Read)?;
            let declared = entry.size();
            out.file(&raw, entry, Some(declared), executable(mode))?;
        } else {
            return Err(refused(&raw, Refusal::Kind));
        }
    }
    Ok(out.done)
}

/// Unpacks a zip into the empty folder `dest`.
///
/// # Errors
///
/// See [`UnpackError`].
pub fn unpack_zip(
    archive: impl Read + Seek,
    dest: &Path,
    limits: &Limits,
) -> Result<Unpacked, UnpackError> {
    let mut out = Out::new(dest, limits)?;
    let mut zip = zip::ZipArchive::new(archive).map_err(UnpackError::Zip)?;
    if zip.len() > usize::try_from(limits.entries_max).unwrap_or(usize::MAX) {
        return Err(refused(b"", Refusal::TooManyEntries));
    }
    for index in 0..zip.len() {
        let entry = zip.by_index(index).map_err(UnpackError::Zip)?;
        let raw = entry.name_raw().to_vec();
        out.count(&raw)?;
        // The Info-ZIP Unicode path field may name another path than the plain name: one name only.
        match entry.name() {
            Ok(name) if name.as_bytes() == raw.as_slice() => {}
            _ => return Err(refused(&raw, Refusal::Name(NameProblem::Ambiguous))),
        }
        if entry.encrypted() {
            return Err(refused(&raw, Refusal::Encrypted));
        }
        let mode = entry.unix_mode();
        let kind = mode.map_or(0, |m| m & S_IFMT);
        if entry.is_dir() {
            if kind != 0 && kind != S_IFDIR {
                return Err(refused(&raw, Refusal::Kind));
            }
            out.dir(&raw)?;
            continue;
        }
        if kind != 0 && kind != S_IFREG {
            return Err(refused(&raw, Refusal::Kind));
        }
        match entry.compression() {
            zip::CompressionMethod::Stored | zip::CompressionMethod::Deflated => {}
            _ => return Err(refused(&raw, Refusal::Compression)),
        }
        // The zip's own size field is not trusted: only the bytes written count.
        out.file(&raw, entry, None, mode.is_some_and(executable))?;
    }
    Ok(out.done)
}

const S_IFMT: u32 = 0o170_000;
const S_IFDIR: u32 = 0o040_000;
const S_IFREG: u32 = 0o100_000;

fn executable(mode: u32) -> bool {
    mode & 0o111 != 0
}

fn refused(raw: &[u8], why: Refusal) -> UnpackError {
    UnpackError::Refused {
        entry: String::from_utf8_lossy(raw).into_owned(),
        why,
    }
}

/// A reader that fails once it has given `left` bytes.
struct Capped<R> {
    inner: R,
    left: u64,
}

impl<R: Read> Read for Capped<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.left == 0 {
            return Err(io::Error::other("the archive stream exceeds its size cap"));
        }
        let want = usize::try_from(self.left).map_or(buf.len(), |left| left.min(buf.len()));
        let n = self.inner.read(&mut buf[..want])?;
        self.left -= n as u64;
        Ok(n)
    }
}

/// What was made below the folder, by lowercase path.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Made {
    Dir(String),
    File,
}

/// The writer below `dest`, with its counts and what it made.
struct Out<'a> {
    dest: &'a Path,
    limits: &'a Limits,
    entries: u32,
    made: HashMap<String, Made>,
    done: Unpacked,
}

impl<'a> Out<'a> {
    fn new(dest: &'a Path, limits: &'a Limits) -> Result<Self, UnpackError> {
        let empty = fs::read_dir(dest).is_ok_and(|mut d| d.next().is_none());
        if !empty {
            return Err(UnpackError::Dest(dest.to_owned()));
        }
        Ok(Self {
            dest,
            limits,
            entries: 0,
            made: HashMap::new(),
            done: Unpacked::default(),
        })
    }

    fn count(&mut self, raw: &[u8]) -> Result<(), UnpackError> {
        self.entries += 1;
        if self.entries > self.limits.entries_max {
            return Err(refused(raw, Refusal::TooManyEntries));
        }
        Ok(())
    }

    fn dir(&mut self, raw: &[u8]) -> Result<(), UnpackError> {
        let parts = entry_parts(raw, self.limits).map_err(|p| refused(raw, Refusal::Name(p)))?;
        if parts.is_empty() {
            return Ok(());
        }
        self.parents(raw, &parts, parts.len())
    }

    fn file(
        &mut self,
        raw: &[u8],
        mut body: impl Read,
        declared: Option<u64>,
        exec: bool,
    ) -> Result<(), UnpackError> {
        let parts = entry_parts(raw, self.limits).map_err(|p| refused(raw, Refusal::Name(p)))?;
        let Some(name) = parts.last() else {
            return Err(refused(raw, Refusal::Name(NameProblem::Empty)));
        };
        self.parents(raw, &parts, parts.len() - 1)?;
        let key = parts.join("/").to_ascii_lowercase();
        if self.made.contains_key(&key) {
            return Err(refused(raw, Refusal::Clash));
        }
        let left = self.limits.bytes_max - self.done.bytes;
        if declared.is_some_and(|size| size > left) {
            return Err(refused(raw, Refusal::TooLarge));
        }
        let mut path = self.dest.to_owned();
        path.extend(parts.iter().take(parts.len() - 1));
        path.push(name);
        let write_err = |source| UnpackError::Write {
            path: path.clone(),
            source,
        };
        self.room(raw)?;
        let mut file = open_new(&path, exec).map_err(write_err)?;
        self.made.insert(key, Made::File);
        self.done.files += 1;
        let written = copy_capped(&mut body, &mut file, left, &write_err)?;
        if written == left && body.read(&mut [0u8]).map_err(UnpackError::Read)? > 0 {
            return Err(refused(raw, Refusal::TooLarge));
        }
        if declared.is_some_and(|size| size != written) {
            return Err(UnpackError::Read(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "an entry is shorter than its header says",
            )));
        }
        file.flush().map_err(write_err)?;
        file.sync_all().map_err(write_err)?;
        self.done.bytes += written;
        Ok(())
    }

    /// Refuses one more file or folder past [`Limits::entries_max`], those made for a file's path included.
    fn room(&self, raw: &[u8]) -> Result<(), UnpackError> {
        if self.done.files + self.done.dirs >= self.limits.entries_max {
            return Err(refused(raw, Refusal::TooManyEntries));
        }
        Ok(())
    }

    /// Makes the first `depth` parts of `parts` as folders, refusing a clash with a file or another spelling.
    fn parents(&mut self, raw: &[u8], parts: &[&str], depth: usize) -> Result<(), UnpackError> {
        let mut path = self.dest.to_owned();
        for at in 0..depth {
            path.push(parts[at]);
            let spelled = parts[..=at].join("/");
            let key = spelled.to_ascii_lowercase();
            match self.made.get(&key) {
                Some(Made::Dir(before)) if *before == spelled => continue,
                Some(_) => return Err(refused(raw, Refusal::Clash)),
                None => {}
            }
            self.room(raw)?;
            make_dir(&path).map_err(|source| UnpackError::Write {
                path: path.clone(),
                source,
            })?;
            self.made.insert(key, Made::Dir(spelled));
            self.done.dirs += 1;
        }
        Ok(())
    }
}

/// Copies at most `cap` bytes; a read error is the archive's, a write error the folder's.
fn copy_capped(
    body: &mut impl Read,
    file: &mut File,
    cap: u64,
    write_err: &impl Fn(io::Error) -> UnpackError,
) -> Result<u64, UnpackError> {
    let mut buf = [0u8; 64 * 1024];
    let mut written = 0u64;
    while written < cap {
        let want = usize::try_from(cap - written).map_or(buf.len(), |c| c.min(buf.len()));
        let n = match body.read(&mut buf[..want]) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(UnpackError::Read(e)),
        };
        file.write_all(&buf[..n]).map_err(write_err)?;
        written += n as u64;
    }
    Ok(written)
}

#[cfg(unix)]
fn open_new(path: &Path, exec: bool) -> io::Result<File> {
    use std::os::unix::fs::OpenOptionsExt;
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(if exec { 0o755 } else { 0o644 })
        .open(path)
}

#[cfg(not(unix))]
fn open_new(path: &Path, _exec: bool) -> io::Result<File> {
    OpenOptions::new().write(true).create_new(true).open(path)
}

#[cfg(unix)]
fn make_dir(path: &Path) -> io::Result<()> {
    use std::os::unix::fs::DirBuilderExt;
    fs::DirBuilder::new().mode(0o755).create(path)
}

#[cfg(not(unix))]
fn make_dir(path: &Path) -> io::Result<()> {
    fs::DirBuilder::new().create(path)
}

/// Windows device names, refused as a whole part or before its first dot.
const RESERVED: [&str; 4] = ["CON", "PRN", "AUX", "NUL"];
/// Windows device names followed by one digit.
const RESERVED_NUMBERED: [&str; 2] = ["COM", "LPT"];

/// The parts of an entry's name, after the naming rules; empty for the archive's own root (`./`).
fn entry_parts<'r>(raw: &'r [u8], limits: &Limits) -> Result<Vec<&'r str>, NameProblem> {
    if raw.len() > limits.path_bytes_max {
        return Err(NameProblem::TooLong);
    }
    let allowed = |b: &u8| (0x20..0x7f).contains(b) && !br#"\:*?"<>|"#.contains(b);
    if !raw.iter().all(allowed) {
        return Err(NameProblem::Character);
    }
    let name = std::str::from_utf8(raw).map_err(|_| NameProblem::Character)?;
    if name.starts_with('/') {
        return Err(NameProblem::Absolute);
    }
    let name = name.strip_suffix('/').unwrap_or(name);
    let mut parts: Vec<&str> = name.split('/').collect();
    let leading_dots = parts.iter().take_while(|p| **p == ".").count();
    parts.drain(..leading_dots);
    if parts == [""] {
        parts.clear();
    }
    for part in &parts {
        part_ok(part)?;
    }
    if parts.len() > limits.depth_max {
        return Err(NameProblem::TooDeep);
    }
    Ok(parts)
}

fn part_ok(part: &str) -> Result<(), NameProblem> {
    match part {
        ".." => return Err(NameProblem::Parent),
        "" | "." => return Err(NameProblem::EmptyPart),
        _ => {}
    }
    if part.ends_with('.') || part.ends_with(' ') {
        return Err(NameProblem::Reserved);
    }
    let stem = part
        .split('.')
        .next()
        .unwrap_or(part)
        .trim_end()
        .to_ascii_uppercase();
    let numbered = RESERVED_NUMBERED.iter().any(|r| {
        stem.strip_prefix(r)
            .is_some_and(|rest| rest.len() == 1 && rest.as_bytes()[0].is_ascii_digit())
    });
    if RESERVED.contains(&stem.as_str()) || numbered {
        return Err(NameProblem::Reserved);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parts(name: &str) -> Result<Vec<&str>, NameProblem> {
        entry_parts(name.as_bytes(), &Limits::default())
    }

    #[test]
    fn plain_and_dotted_names_pass() {
        assert_eq!(parts("app"), Ok(vec!["app"]));
        assert_eq!(parts("./app"), Ok(vec!["app"]));
        assert_eq!(parts("././share/icons/"), Ok(vec!["share", "icons"]));
        assert_eq!(parts("./"), Ok(vec![]));
        assert_eq!(
            parts("app-0.28.0+x_y.tar~"),
            Ok(vec!["app-0.28.0+x_y.tar~"])
        );
    }

    #[test]
    fn escapes_and_odd_parts_are_refused() {
        assert_eq!(parts("/etc/passwd"), Err(NameProblem::Absolute));
        assert_eq!(parts("../x"), Err(NameProblem::Parent));
        assert_eq!(parts("a/../../x"), Err(NameProblem::Parent));
        assert_eq!(parts("a//b"), Err(NameProblem::EmptyPart));
        assert_eq!(parts("a/./b"), Err(NameProblem::EmptyPart));
        assert_eq!(parts("C:/x"), Err(NameProblem::Character));
        assert_eq!(parts("a\\..\\x"), Err(NameProblem::Character));
        assert_eq!(parts("a\0b"), Err(NameProblem::Character));
        assert_eq!(parts("caf\u{e9}"), Err(NameProblem::Character));
        assert_eq!(parts("a\nb"), Err(NameProblem::Character));
    }

    #[test]
    fn windows_reserved_names_are_refused() {
        for name in [
            "CON", "con.txt", "a/Nul", "COM1", "lpt9.log", "aux .x", "x.", "x ",
        ] {
            assert_eq!(parts(name), Err(NameProblem::Reserved), "{name}");
        }
        for name in ["CONSOLE", "COM10", "COMX", "nullable"] {
            assert!(parts(name).is_ok(), "{name}");
        }
    }

    #[test]
    fn length_and_depth_caps_hold() {
        let limits = Limits {
            path_bytes_max: 8,
            depth_max: 2,
            ..Limits::default()
        };
        assert_eq!(
            entry_parts(b"123456789", &limits),
            Err(NameProblem::TooLong)
        );
        assert_eq!(entry_parts(b"a/b/c", &limits), Err(NameProblem::TooDeep));
        assert_eq!(entry_parts(b"a/b", &limits), Ok(vec!["a", "b"]));
    }

    #[test]
    fn the_stream_cap_fails_reads_past_it() {
        let mut capped = Capped {
            inner: &[7u8; 10][..],
            left: 4,
        };
        let mut buf = Vec::new();
        let e = capped.read_to_end(&mut buf).expect_err("over the cap");
        assert_eq!(buf, [7; 4]);
        assert!(e.to_string().contains("size cap"), "{e}");
    }

    #[test]
    fn format_follows_the_file_name() {
        assert_eq!(
            Format::of_name("app-0.28.0-x86_64.tar.gz"),
            Some(Format::TarGz)
        );
        assert_eq!(Format::of_name("APP.TGZ"), Some(Format::TarGz));
        assert_eq!(Format::of_name("app.zip"), Some(Format::Zip));
        assert_eq!(Format::of_name("app.tar.xz"), None);
    }
}
