//! The process groups of a session. A shell puts every job into a group of its own, all within its session.

use rustix::process::Pid;

/// The groups of the session that `leader` leads, found now: its own, and each that holds a running process. Only
/// its own where the system does not tell.
pub(crate) fn groups(leader: Pid) -> Vec<Pid> {
    let mut groups = vec![leader];
    for group in others(leader) {
        if !groups.contains(&group) {
            groups.push(group);
        }
    }
    groups
}

/// Whether a process of the session that `leader` leads still runs, in whatever group.
pub(crate) fn is_alive(leader: Pid) -> bool {
    rustix::process::test_kill_process_group(leader).is_ok() || !others(leader).is_empty()
}

/// The group of each running process in the session of `leader`, as far as the system tells.
#[cfg(target_os = "linux")]
fn others(leader: Pid) -> Vec<Pid> {
    let Ok(processes) = std::fs::read_dir("/proc") else {
        return Vec::new();
    };
    processes
        .flatten()
        .filter(|entry| {
            let name = entry.file_name();
            name.as_encoded_bytes().iter().all(u8::is_ascii_digit)
        })
        // A process that ended meanwhile has no file any more. A name need not be UTF-8.
        .filter_map(|entry| std::fs::read(entry.path().join("stat")).ok())
        .filter_map(|stat| group_in(&String::from_utf8_lossy(&stat), leader))
        .collect()
}

/// The group of the process whose `/proc/PID/stat` is `stat`, if it runs in the session of `leader`.
#[cfg(target_os = "linux")]
fn group_in(stat: &str, leader: Pid) -> Option<Pid> {
    // The name stands in brackets and may hold brackets and spaces itself; after it: state, parent, group, session.
    let (_, rest) = stat.rsplit_once(')')?;
    let mut fields = rest.split_ascii_whitespace();
    let has_ended = matches!(fields.next()?, "Z" | "X");
    let mut numbers = fields.skip(1).map(str::parse::<i32>);
    let (group, session) = (numbers.next()?.ok()?, numbers.next()?.ok()?);
    let is_ours = !has_ended && session == leader.as_raw_nonzero().get();
    is_ours.then(|| Pid::from_raw(group)).flatten()
}

/// The group of each running process in the session of `leader`, as far as the system tells.
#[cfg(not(target_os = "linux"))]
fn others(leader: Pid) -> Vec<Pid> {
    // The list of processes has no safe call here; `ps` is part of POSIX.
    let Ok(listed) = std::process::Command::new("ps")
        .args(["-A", "-o", "pid=,stat="])
        .stdin(std::process::Stdio::null())
        .output()
    else {
        return Vec::new();
    };
    String::from_utf8_lossy(&listed.stdout)
        .lines()
        .filter_map(|line| {
            let mut fields = line.split_ascii_whitespace();
            let process = Pid::from_raw(fields.next()?.parse().ok()?)?;
            let has_ended = fields.next()?.starts_with('Z');
            let is_ours = !has_ended && rustix::process::getsid(Some(process)).ok()? == leader;
            is_ours
                .then(|| rustix::process::getpgid(Some(process)).ok())
                .flatten()
        })
        .collect()
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;

    fn pid(raw: i32) -> Pid {
        Pid::from_raw(raw).expect("not 0")
    }

    #[test]
    fn a_group_is_read_past_any_name() {
        let of = |stat: &str| group_in(stat, pid(40));
        assert_eq!(of("41 (sh) S 40 41 40 34816 41 4194304"), Some(pid(41)));
        assert_eq!(of("42 (a) Z 9 (b) R 40 42 40 34816"), Some(pid(42)));
        assert_eq!(of("43 (sh) S 40 43 43 0"), None, "a session of its own");
        assert_eq!(of("44 (sh) Z 40 44 40 0"), None, "it ended");
        assert_eq!(of("45 (sh"), None);
    }
}
