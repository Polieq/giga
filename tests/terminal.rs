// Exercise the process-wide panic hook in an isolated test process.
use giga::terminal::Terminal;
use nix::{pty::openpty, sys::termios::tcgetattr};
use std::{
    env,
    process::{Command, Stdio},
};
#[test]
fn terminal_cleanup() {
    if let Ok(case) = env::var("GIGA_TEST_CHILD_TERMINAL") {
        let result = (|| -> std::io::Result<()> {
            let _terminal = Terminal::enter()?;
            assert!(
                !tcgetattr(std::io::stdin())?
                    .local_flags
                    .contains(nix::sys::termios::LocalFlags::ICANON)
            );
            if case == "output_error" {
                use std::io::Write;
                std::fs::OpenOptions::new()
                    .write(true)
                    .open("/dev/full")?
                    .write_all(b"test")?;
            }
            if case == "panic" {
                panic!("test terminal panic")
            }
            Ok(())
        })();
        assert_eq!(result.is_err(), case == "output_error");
        return;
    }
    for case in ["return", "panic", "output_error"] {
        let pair = openpty(None, None).unwrap();
        let before = tcgetattr(&pair.slave).unwrap();
        let status = Command::new(env::current_exe().unwrap())
            .args(["--exact", "terminal_cleanup", "--nocapture"])
            .env("GIGA_TEST_CHILD_TERMINAL", case)
            .stdin(Stdio::from(pair.slave.try_clone().unwrap()))
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .unwrap();
        assert_eq!(status.success(), case != "panic");
        assert_eq!(tcgetattr(&pair.slave).unwrap(), before);
    }
}
