//! Where a process's memory is: its mappings from `/proc/PID/smaps`, grouped into a [`Breakdown`].

use std::path::Path;

use crate::error::{ParseError, ReadError, number, read_text};

/// The most of a smaps file read: about 1 KiB per mapping, so room for some 60,000 mappings.
pub const SMAPS_BYTES_MAX: u64 = 64 * 1024 * 1024;

/// The most of a maps file read: about 100 bytes per mapping, room for [`MAPPINGS_MAX`].
pub const MAPS_BYTES_MAX: u64 = 16 * 1024 * 1024;

/// The most mappings parsed from one file.
pub const MAPPINGS_MAX: usize = 100_000;

/// What a mapping holds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum MappingKind {
    /// Anonymous memory without a name, or named by the app (`[anon:...]`): allocator arenas, buffers.
    #[default]
    Anon,
    /// The main heap (`[heap]`).
    Heap,
    /// The main thread's stack (`[stack]`).
    Stack,
    /// A mapped file: code, libraries, fonts, shader caches, memfds.
    File,
    /// Another kernel mapping (`[vdso]`, `[vvar]`).
    Special,
}

impl MappingKind {
    fn of(name: &str) -> Self {
        match name {
            "" => Self::Anon,
            "[heap]" => Self::Heap,
            "[stack]" => Self::Stack,
            n if n.starts_with("[anon") => Self::Anon,
            n if n.starts_with('[') => Self::Special,
            _ => Self::File,
        }
    }

    /// Its anonymous memory goes to swap when reclaimed (files are dropped and read again instead).
    pub fn is_anon(self) -> bool {
        matches!(self, Self::Anon | Self::Heap | Self::Stack)
    }
}

/// One mapping of a smaps file.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Mapping {
    /// Its first address.
    pub start: u64,
    /// The address after its last.
    pub end: u64,
    /// `rwxp` or `rwxs`.
    pub perms: String,
    /// Where in the file it starts; 0 for anonymous memory.
    pub offset: u64,
    /// The file's inode; 0 for anonymous memory.
    pub inode: u64,
    /// The file or the kernel's name for it; empty for plain anonymous memory.
    pub name: String,
    /// Resident (`Rss`).
    pub rss_bytes: u64,
    /// Resident anonymous pages, a private file mapping's written pages included (`Anonymous`).
    pub anon_bytes: u64,
    /// Swapped out (`Swap`).
    pub swap_bytes: u64,
}

impl Mapping {
    /// What it holds, from its name.
    pub fn kind(&self) -> MappingKind {
        MappingKind::of(&self.name)
    }

    /// Whether the process may read it (`r` in its permissions); a guard region is not.
    pub fn is_readable(&self) -> bool {
        self.perms.starts_with('r')
    }

    /// Whether it is private (`p`): written pages are the process's own, and swap when anonymous.
    pub fn is_private(&self) -> bool {
        self.perms.ends_with('p')
    }

    /// Whether it holds code (`x` in its permissions).
    pub fn is_executable(&self) -> bool {
        self.perms.as_bytes().get(2) == Some(&b'x')
    }

    /// Its size in the address space.
    pub fn size_bytes(&self) -> u64 {
        self.end.saturating_sub(self.start)
    }
}

/// The header of a mapping: `start-end perms offset dev inode [name]`.
fn header(line: &str) -> Option<Mapping> {
    let mut parts = line.splitn(6, ' ');
    let range = parts.next()?;
    let (start, end) = range.split_once('-')?;
    let start = u64::from_str_radix(start, 16).ok()?;
    let end = u64::from_str_radix(end, 16).ok()?;
    let perms = parts.next()?;
    if perms.len() != 4 {
        return None;
    }
    let offset = u64::from_str_radix(parts.next()?, 16).ok()?;
    let _device = parts.next()?;
    let inode = parts.next()?.parse().ok()?;
    let name = parts.next().unwrap_or("").trim_start().to_owned();
    Some(Mapping {
        start,
        end,
        perms: perms.to_owned(),
        offset,
        inode,
        name,
        ..Mapping::default()
    })
}

fn kib(field: &'static str, value: &str) -> Result<u64, ParseError> {
    let value = value.trim().trim_end_matches("kB").trim();
    number(field, Some(value)).map(|k| k.saturating_mul(1024))
}

/// Parse a smaps file into its mappings, at most [`MAPPINGS_MAX`] of them.
pub fn parse_smaps(text: &str) -> Result<Vec<Mapping>, ParseError> {
    let mut out: Vec<Mapping> = Vec::new();
    for line in text.lines() {
        if let Some(m) = header(line) {
            if out.len() == MAPPINGS_MAX {
                break;
            }
            out.push(m);
            continue;
        }
        let Some(m) = out.last_mut() else {
            return Err(ParseError::Missing("mapping header"));
        };
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        match key {
            "Rss" => m.rss_bytes = kib("Rss", value)?,
            "Anonymous" => m.anon_bytes = kib("Anonymous", value)?,
            "Swap" => m.swap_bytes = kib("Swap", value)?,
            _ => {}
        }
    }
    Ok(out)
}

/// Parse a maps file (`/proc/PID/maps`: the smaps headers alone), at most [`MAPPINGS_MAX`] mappings; their
/// sizes stay 0. Lines that are no mapping header are skipped.
pub fn parse_maps(text: &str) -> Vec<Mapping> {
    text.lines().filter_map(header).take(MAPPINGS_MAX).collect()
}

/// Read and parse a maps file. Far cheaper than smaps: the kernel walks no page tables for it.
pub fn read_maps(path: &Path) -> Result<Vec<Mapping>, ReadError> {
    read_text(path, MAPS_BYTES_MAX).map(|text| parse_maps(&text))
}

/// Read and parse a smaps file.
pub fn read_smaps(path: &Path) -> Result<Vec<Mapping>, ReadError> {
    let text = read_text(path, SMAPS_BYTES_MAX)?;
    parse_smaps(&text).map_err(|e| ReadError::parse(path, e))
}

/// The mappings of one name together: a library's code, data and relro, or all unnamed anonymous memory.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Group {
    /// The name; empty for plain anonymous memory.
    pub name: String,
    /// What it holds.
    pub kind: MappingKind,
    /// How many mappings.
    pub mappings: u32,
    /// Resident.
    pub rss_bytes: u64,
    /// Resident anonymous pages.
    pub anon_bytes: u64,
    /// Swapped out.
    pub swap_bytes: u64,
}

/// A process's memory by where it is: anonymous against file-backed, and the groups that hold most.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Breakdown {
    /// Resident anonymous pages, in every mapping.
    pub anon_rss_bytes: u64,
    /// Resident file pages: `Rss` minus `Anonymous`, in every mapping.
    pub file_rss_bytes: u64,
    /// Swapped out.
    pub swap_bytes: u64,
    /// Every group, largest resident first.
    pub groups: Vec<Group>,
}

impl Breakdown {
    /// Group `mappings` by name.
    pub fn of(mappings: &[Mapping]) -> Self {
        let mut groups: Vec<Group> = Vec::new();
        let mut index = std::collections::HashMap::new();
        let mut out = Self::default();
        for m in mappings {
            out.anon_rss_bytes += m.anon_bytes;
            out.file_rss_bytes += m.rss_bytes.saturating_sub(m.anon_bytes);
            out.swap_bytes += m.swap_bytes;
            let i = *index.entry(m.name.as_str()).or_insert_with(|| {
                groups.push(Group {
                    name: m.name.clone(),
                    kind: m.kind(),
                    ..Group::default()
                });
                groups.len() - 1
            });
            let g = &mut groups[i];
            g.mappings += 1;
            g.rss_bytes += m.rss_bytes;
            g.anon_bytes += m.anon_bytes;
            g.swap_bytes += m.swap_bytes;
        }
        groups.sort_by(|a, b| b.rss_bytes.cmp(&a.rss_bytes).then(a.name.cmp(&b.name)));
        out.groups = groups;
        out
    }

    /// The `n` groups with most swapped out, most first; groups with nothing swapped are left out.
    pub fn top_swapped(&self, n: usize) -> Vec<&Group> {
        let mut by_swap: Vec<&Group> = self.groups.iter().filter(|g| g.swap_bytes > 0).collect();
        by_swap.sort_by(|a, b| b.swap_bytes.cmp(&a.swap_bytes).then(a.name.cmp(&b.name)));
        by_swap.truncate(n);
        by_swap
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Five mappings in the shape of a real smaps file, cut to the lines around the ones read.
    const SMAPS: &str = "\
5612a0000000-5612a0400000 r-xp 00002000 00:23 102625879                  /opt/app/bin/app
Size:               4096 kB
Rss:                3072 kB
Anonymous:             0 kB
Swap:                  0 kB
VmFlags: rd ex mr mw me sd
5612a2000000-5612a6000000 rw-p 00000000 00:00 0                          [heap]
Size:              65536 kB
Rss:               40000 kB
Anonymous:         40000 kB
Swap:              12000 kB
THPeligible:           0
7f0000000000-7f0004000000 rw-p 00000000 00:00 0
Rss:               20000 kB
Anonymous:         20000 kB
Swap:              30000 kB
7f1000000000-7f1000100000 r-xp 00000000 00:23 5555                       /usr/lib/libvulkan_radeon.so
Rss:                 900 kB
Anonymous:             0 kB
Swap:                  0 kB
7f1000100000-7f1000110000 rw-p 00100000 00:23 5555                       /usr/lib/libvulkan_radeon.so
Rss:                  64 kB
Anonymous:            48 kB
Swap:                 16 kB
7ffd00000000-7ffd00002000 r-xp 00000000 00:00 0                          [vdso]
Rss:                   8 kB
Anonymous:             0 kB
Swap:                  0 kB
";

    #[test]
    fn mappings_are_parsed_with_their_names_and_sizes() {
        let maps = parse_smaps(SMAPS).unwrap();
        assert_eq!(maps.len(), 6);
        assert_eq!(maps[0].name, "/opt/app/bin/app");
        assert_eq!(maps[0].perms, "r-xp");
        assert_eq!(maps[0].size_bytes(), 0x40_0000);
        assert_eq!(maps[0].offset, 0x2000);
        assert_eq!(maps[0].inode, 102_625_879);
        assert!(maps[0].is_executable() && maps[0].is_private() && maps[0].is_readable());
        assert_eq!(maps[1].inode, 0);
        assert!(!maps[1].is_executable());
        assert_eq!(maps[1].kind(), MappingKind::Heap);
        assert_eq!(maps[1].swap_bytes, 12_000 * 1024);
        assert_eq!(maps[2].name, "");
        assert_eq!(maps[2].kind(), MappingKind::Anon);
        assert_eq!(maps[5].kind(), MappingKind::Special);
    }

    #[test]
    fn the_breakdown_groups_by_name_and_splits_anon_from_file() {
        let b = Breakdown::of(&parse_smaps(SMAPS).unwrap());
        assert_eq!(b.anon_rss_bytes, (40_000 + 20_000 + 48) * 1024);
        assert_eq!(b.file_rss_bytes, (3072 + 900 + 16 + 8) * 1024);
        assert_eq!(b.swap_bytes, (12_000 + 30_000 + 16) * 1024);
        let lib = b
            .groups
            .iter()
            .find(|g| g.name.ends_with("libvulkan_radeon.so"))
            .unwrap();
        assert_eq!(lib.mappings, 2);
        assert_eq!(lib.rss_bytes, 964 * 1024);
        assert_eq!(b.groups[0].kind, MappingKind::Heap);
        let swapped: Vec<&str> = b.top_swapped(2).iter().map(|g| g.name.as_str()).collect();
        assert_eq!(swapped, ["", "[heap]"]);
    }

    #[test]
    fn a_maps_file_is_the_headers_alone() {
        let headers: String = SMAPS
            .lines()
            .filter(|l| header(l).is_some())
            .map(|l| format!("{l}\n"))
            .collect();
        let maps = parse_maps(&headers);
        assert_eq!(maps.len(), 6);
        assert_eq!(maps[4].offset, 0x10_0000);
        assert_eq!(maps[4].perms, "rw-p");
        assert_eq!(maps[4].rss_bytes, 0);
        let guard = parse_maps("7f2000000000-7f2000001000 ---p 00000000 00:00 0 \n");
        assert!(!guard[0].is_readable());
    }

    #[test]
    fn a_field_before_any_header_is_refused() {
        assert_eq!(
            parse_smaps("Rss: 4 kB\n"),
            Err(ParseError::Missing("mapping header"))
        );
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn this_process_has_mappings() {
        let maps = read_smaps(Path::new("/proc/self/smaps")).unwrap();
        assert!(maps.iter().any(|m| m.kind() == MappingKind::File));
        assert!(Breakdown::of(&maps).file_rss_bytes > 0);
        let plain = read_maps(Path::new("/proc/self/maps")).unwrap();
        assert!(
            plain
                .iter()
                .any(|m| m.kind() == MappingKind::Heap || m.kind() == MappingKind::Anon)
        );
    }
}
