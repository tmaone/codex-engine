//! The host pane relay (M5.5 acceptance row 1): a program in a PTY rendered through the VT
//! emulator, input forwarded, resize, clean exit, and the handover fallback detection.

use std::time::Duration;

use codex_workspace::pty::{PtySession, Screen, handover_reason};

#[test]
fn a_program_runs_in_a_pane_prints_and_exits_clean() {
    let mut session =
        PtySession::spawn(&["sh", "-c", "printf 'hello from the pane\\n'"], 6, 40).expect("spawn");
    let mut screen = Screen::new(6, 40);
    let (code, handover) = session.wait_with_screen(&mut screen, Duration::from_secs(5));
    assert_eq!(code, Some(0), "clean exit");
    assert!(handover.is_none());
    let text = screen.contents();
    assert!(text.contains("hello from the pane"), "screen text:\n{text}");
}

#[test]
fn keys_are_forwarded_to_the_focused_program() {
    // `cat` echoes what it reads; write a line and read it back from the emulated screen
    let mut session = PtySession::spawn(
        &[
            "sh",
            "-c",
            "read line; printf 'got:%s\\n' \"$line\"; exit 0",
        ],
        6,
        40,
    )
    .expect("spawn");
    let mut screen = Screen::new(6, 40);
    session.write_input(b"abc123\r").expect("write input");
    let (code, _) = session.wait_with_screen(&mut screen, Duration::from_secs(5));
    assert_eq!(code, Some(0));
    let text = screen.contents();
    assert!(text.contains("got:abc123"), "screen text:\n{text}");
}

#[test]
fn resize_reaches_the_program_and_the_screen() {
    // a program that prints its tty size after receiving SIGWINCH (poll via stty after sleep)
    let script = "sleep 0.2; stty size; sleep 3";
    let mut session = PtySession::spawn(&["sh", "-c", script], 6, 40).expect("spawn");
    let mut screen = Screen::new(6, 40);
    let (_, _) = session.pump_into(&mut screen, Duration::from_millis(100));
    session.resize(10, 60).expect("resize");
    screen.resize(10, 60);
    assert_eq!(session.size(), (10, 60));
    assert_eq!(screen.size(), (10, 60));
    let (_, _) = session.pump_into(&mut screen, Duration::from_millis(600));
    let text = screen.contents();
    assert!(
        text.contains("10 60"),
        "the program sees the new tty size; screen:\n{text}"
    );
    session.kill();
}

#[test]
fn handover_is_requested_when_the_emulator_cannot_represent_the_output() {
    // mouse reporting: the emulator ignores it, so the workspace hands the terminal over
    assert!(handover_reason(b"\x1b[?1000h").is_some());
    assert!(handover_reason(b"\x1b[?1006h").is_some());
    assert!(handover_reason(b"\x1b[>1u").is_some());
    assert!(handover_reason(b"\x1bPq\x00\x00").is_some());
    // plain text, alternate screen and titles do not need a handover
    assert!(handover_reason(b"plain text\r\ngit status").is_none());
    assert!(handover_reason(b"\x1b[?1049h").is_none());
    assert!(handover_reason(b"\x1b[?25l\x1b[2J").is_none());

    // end to end: a program that turns on mouse reporting flags a handover while running
    let mut session = PtySession::spawn(
        &["sh", "-c", "printf '\\033[?1000h'; sleep 0.3; exit 0"],
        6,
        40,
    )
    .expect("spawn");
    let mut screen = Screen::new(6, 40);
    let (code, handover) = session.wait_with_screen(&mut screen, Duration::from_secs(5));
    assert_eq!(code, Some(0));
    assert!(
        handover.is_some(),
        "a mouse-reporting program requests a handover"
    );
}

#[test]
fn alternate_screen_and_cursor_are_tracked() {
    let mut screen = Screen::new(5, 30);
    screen.feed(b"\x1b[?1049h\x1b[2J\x1b[Halt screen");
    assert!(screen.alternate());
    assert!(screen.contents().contains("alt screen"));
    assert_eq!(screen.cursor(), (0, 10));
    screen.feed(b"\x1b[?1049l");
    assert!(!screen.alternate());
}
