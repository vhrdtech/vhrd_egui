//! What a program sees and how it ends.

use ve_pty::{End, PtySize, SendError, StartError};

use crate::support::{Script, sh};

#[test]
fn a_program_gets_a_terminal_its_folder_and_its_variables() {
    let mut start = sh("tty >/dev/null && stty size && pwd && echo $COLOUR $TERM; exit 7");
    start.folder = Some("/".into());
    start.env.insert("COLOUR".to_owned(), "green".to_owned());
    let mut script = Script::run(start);
    assert_eq!(script.end(), End::Code(7));
    assert_eq!(script.output, "24 80\r\n/\r\ngreen xterm-256color\r\n");
}

#[test]
fn it_reads_what_is_typed_and_sees_a_new_size() {
    let mut script = Script::run(sh("read line; echo \"<$line>\"; stty size"));
    let size = PtySize {
        columns: 100,
        rows: 30,
    };
    script.pty.resize(size).expect("it runs");
    script.pty.send(b"hello\r").expect("it runs");
    script.wait_for("<hello>");
    script.wait_for("30 100");
    assert_eq!(script.end(), End::Code(0));
    assert_eq!(script.pty.send(b"x"), Err(SendError::Ended));
}

#[test]
fn all_output_comes_before_the_end() {
    let mut script = Script::run(sh("seq 1 20000"));
    assert_eq!(script.end(), End::Code(0));
    assert!(script.output.ends_with("19999\r\n20000\r\n"));
}

#[test]
fn ending_hangs_up() {
    let mut script = Script::run(sh("echo ready; sleep 60"));
    script.wait_for("ready");
    script.pty.end().expect("it runs");
    assert_eq!(script.end(), End::Signal(1));
}

#[test]
fn a_missing_program_or_folder_is_an_error() {
    struct Nobody;
    impl ve_pty::Sink for Nobody {
        fn output(&mut self, _: &[u8]) -> Vec<u8> {
            Vec::new()
        }
        fn ended(&mut self, _: End) {}
    }
    let mut start = sh("true");
    start.program = "/no/such/program".to_owned();
    let error = ve_pty::start(start.clone(), Nobody).expect_err("no program");
    assert!(matches!(error, StartError::System(_)), "{error:?}");
    start.folder = Some("/no/such/folder".into());
    let error = ve_pty::start(start, Nobody).expect_err("no folder");
    assert_eq!(error.to_string(), "/no/such/folder is not a folder");
}
