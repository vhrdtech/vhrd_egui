//! How a program ends, by itself or because it is told to.

use std::process::ExitStatus;
use std::time::{Duration, Instant};

use alacritty_terminal::tty;

#[cfg(unix)]
use crate::session;

/// How long a program may take to end after the hang-up before it is killed.
pub const GRACE: Duration = Duration::from_secs(3);

/// How a program ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum End {
    /// By itself, with this exit code; 0 is success.
    Code(i32),
    /// By this signal (Unix).
    Signal(i32),
    /// The system does not say how.
    Unknown,
    /// The PTY failed; why.
    Lost(String),
}

impl End {
    /// The end that `status` tells of.
    pub(crate) fn of(status: Option<ExitStatus>) -> Self {
        let Some(status) = status else {
            return Self::Unknown;
        };
        #[cfg(unix)]
        if let Some(signal) = std::os::unix::process::ExitStatusExt::signal(&status) {
            return Self::Signal(signal);
        }
        status.code().map_or(Self::Unknown, Self::Code)
    }
}

/// How often the programs that were hung up are looked at after its program ended.
const LOOK: Duration = Duration::from_millis(20);

/// How often the kill looks for groups anew: a program may start one while the others are killed.
#[cfg(unix)]
const KILL_ROUNDS: usize = 3;

/// The programs of a PTY: the first one and every child that did not leave its session, in whatever process group. On
/// Windows the console holds the programs together, and closing it ends them.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Programs {
    /// The program, which leads a session and a group of its own.
    #[cfg(unix)]
    leader: Option<rustix::process::Pid>,
}

#[cfg(unix)]
impl Programs {
    /// The program in `pty` and its children.
    pub(crate) fn of(pty: &tty::Pty) -> Self {
        let leader = i32::try_from(pty.child().id())
            .ok()
            .and_then(rustix::process::Pid::from_raw);
        Self { leader }
    }

    fn signal(self, signal: rustix::process::Signal) {
        for group in self.leader.map(session::groups).into_iter().flatten() {
            // An error means that nobody is left, which is what every signal here is for.
            rustix::process::kill_process_group(group, signal).ok();
        }
    }

    /// Tells them that their terminal is gone. A stopped program goes on, so that it can hear it.
    fn hang_up(self) {
        self.signal(rustix::process::Signal::HUP);
        self.signal(rustix::process::Signal::CONT);
    }

    /// Ends whatever is left of them; no program can refuse.
    pub(crate) fn kill(self) {
        for _ in 0..KILL_ROUNDS {
            self.signal(rustix::process::Signal::KILL);
        }
    }

    fn is_alive(self) -> bool {
        self.leader.is_some_and(session::is_alive)
    }
}

#[cfg(windows)]
impl Programs {
    pub(crate) fn of(_: &tty::Pty) -> Self {
        Self {}
    }

    fn hang_up(self) {}

    pub(crate) fn kill(self) {}

    fn is_alive(self) -> bool {
        false
    }
}

/// Where the end of a program stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    /// Nobody asked for it.
    Running,
    /// Asked for; the hang-up is due.
    Told,
    /// Hung up at this time; the kill is due after [`GRACE`].
    HungUp(Instant),
    Killed,
}

/// What is due now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    HangUp,
    Kill,
}

/// The steps that end a program: the hang-up, then after [`GRACE`] the kill.
#[derive(Debug)]
pub(crate) struct Ending {
    programs: Programs,
    stage: Stage,
}

impl Ending {
    pub(crate) fn new(programs: Programs) -> Self {
        Self {
            programs,
            stage: Stage::Running,
        }
    }

    /// Begins, unless it has.
    pub(crate) fn begin(&mut self) {
        if self.stage == Stage::Running {
            self.stage = Stage::Told;
        }
    }

    /// How long the loop may wait until the next step; `None` without one.
    pub(crate) fn wait(&self, now: Instant) -> Option<Duration> {
        match self.stage {
            Stage::Running | Stage::Killed => None,
            Stage::Told => Some(Duration::ZERO),
            Stage::HungUp(at) => Some((at + GRACE).saturating_duration_since(now)),
        }
    }

    fn due(&self, now: Instant) -> Option<Step> {
        match self.stage {
            Stage::Running | Stage::Killed => None,
            Stage::Told => Some(Step::HangUp),
            Stage::HungUp(at) => (now.saturating_duration_since(at) >= GRACE).then_some(Step::Kill),
        }
    }

    /// Takes the step that is due. `true` when the PTY itself has to close now: that is the only step on Windows,
    /// where the system then ends the programs of the console.
    pub(crate) fn press(&mut self, now: Instant) -> bool {
        match self.due(now) {
            None => return false,
            Some(Step::HangUp) => {
                self.programs.hang_up();
                self.stage = Stage::HungUp(now);
            }
            Some(Step::Kill) => {
                self.programs.kill();
                self.stage = Stage::Killed;
            }
        }
        cfg!(windows)
    }

    /// Ends the children that outlived the program, with the same steps. Waits up to [`GRACE`], so only the PTY's
    /// own thread may call it.
    pub(crate) fn clear(mut self) {
        self.begin();
        while self.stage != Stage::Killed && self.programs.is_alive() {
            self.press(Instant::now());
            std::thread::sleep(LOOK);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An ending that signals nobody.
    fn ending() -> Ending {
        Ending::new(Programs {
            #[cfg(unix)]
            leader: None,
        })
    }

    #[test]
    fn a_running_program_is_left_alone() {
        let mut ending = ending();
        let now = Instant::now();
        assert_eq!(ending.wait(now), None);
        assert!(!ending.press(now));
        assert_eq!(ending.stage, Stage::Running);
    }

    #[test]
    fn the_kill_comes_once_the_grace_is_over() {
        let mut ending = ending();
        let told = Instant::now();
        ending.begin();
        assert_eq!(ending.due(told), Some(Step::HangUp));
        ending.press(told);
        assert_eq!(ending.wait(told), Some(GRACE));
        let early = told + GRACE / 2;
        assert_eq!(ending.due(early), None);
        assert_eq!(ending.wait(early), Some(GRACE / 2));
        assert_eq!(ending.due(told + GRACE), Some(Step::Kill));
        ending.press(told + GRACE);
        assert_eq!(ending.wait(told + GRACE), None);
        assert_eq!(ending.due(told + GRACE * 2), None);
    }

    #[test]
    fn asking_again_gives_no_more_time() {
        let mut ending = ending();
        let told = Instant::now();
        ending.begin();
        ending.press(told);
        ending.begin();
        assert_eq!(ending.wait(told + GRACE), Some(Duration::ZERO));
    }
}
