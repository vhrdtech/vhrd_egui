//! Closing the app while its threads run (BAS-20): none of them keeps the egui context, whose last owner frees the
//! renderer.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use egui::{Id, Theme, vec2};
use ve_dash::Message;
use ve_os::psi::Watcher;
use ve_shell::{RehearsalSettings, Repainter};
use ve_theme::Tone;

use crate::harness_with;

/// How often the shell is closed, each time some frames further.
const CLOSINGS: usize = 20;

#[test]
fn a_closed_shell_leaves_no_context_while_its_threads_run() {
    for frames in 0..CLOSINGS {
        let (pressure, mut psi) = Watcher::fake(Duration::from_secs(3600));
        // The desktop theme's thread, the pressure watcher and a rehearsal that waits.
        let options = crate::review::options()
            .desktop_theme(Some("/nonexistent/ve_shell/colors.toml".into()))
            .pressure_watcher(pressure)
            .rehearsal(RehearsalSettings {
                settle: Duration::from_secs(600),
                ..RehearsalSettings::default()
            });
        let mut h = harness_with(options, None, vec2(800.0, 600.0), Theme::Dark);
        let kept = Arc::new(());
        let context = Arc::downgrade(&kept);
        h.ctx.data_mut(|d| d.insert_temp(Id::NULL, kept));

        let shell = &mut h.state_mut().review_mut().shell;
        shell.rehearse();
        let job = shell.jobs().start("Copy");
        let messages = shell.messages().clone();
        let repainter = shell.repainter();
        let early = Repainter::new(h.ctx.clone());
        let waker = ve_basics::calls::waker(&h.ctx);
        let closed = Arc::new(AtomicBool::new(false));
        let told = Arc::clone(&closed);
        // An app's own thread, which wakes the window all the time, also after it closed.
        let worker = std::thread::spawn(move || {
            while !told.load(Ordering::Relaxed) {
                job.set(0.5);
                repainter.repaint();
                early.repaint_after(Duration::from_millis(1));
                waker.wake_by_ref();
            }
            messages.push(Message::new(Tone::Good, "done"));
            repainter.has_owner()
        });
        for _ in 0..frames {
            h.step();
        }
        psi.fire();
        drop(h);
        let left = context.upgrade();
        closed.store(true, Ordering::Relaxed);
        assert!(!worker.join().expect("the worker"), "no owner is left");
        assert!(
            left.is_none(),
            "closed after {frames} frames: something keeps the context"
        );
    }
}
