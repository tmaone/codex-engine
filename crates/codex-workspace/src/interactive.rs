//! The interactive loop (§21.10): raw mode, the alternate screen, crossterm events read with
//! the idle deadline, and a repaint only when something displayed changed.
//!
//! The live loop ([`run_live`]) runs the same loop with the workspace wired to the graph, the
//! journal and the metric sampler (`T181`): submitted lines are recorded, the clock ticks at
//! most once a second, and the open metric widgets sample at their cadences.

use std::io::Write;
use std::time::{Duration, Instant};

use crate::app::{App, Effect};
use crate::keys::{Code, Key, Mods};
use crate::live::Live;
use crate::render_to_text;

/// The interactive loop: raw mode, the alternate screen, events read with the idle deadline
/// (§21.10: poll with a timeout; a repaint only when something displayed changed).
pub fn run(app: App) -> Result<(), String> {
    run_inner(app, None)
}

/// The live loop: as [`run`], with the graph, journal and metric wiring of [`Live`]. The
/// journal is closed (footer written) when the loop returns — on quit, on Ctrl+C at the prompt,
/// and on an error.
pub fn run_live(app: App, live: Live) -> Result<(), String> {
    run_inner(app, Some(live))
}

fn run_inner(mut app: App, mut live: Option<Live>) -> Result<(), String> {
    use crossterm::event::{self, Event};
    use crossterm::terminal::{disable_raw_mode, enable_raw_mode};

    if let Some(live) = live.as_mut() {
        live.wire(&mut app);
    }
    enable_raw_mode().map_err(|error| format!("raw mode failed: {error}"))?;
    let mut stdout = std::io::stdout();
    let _ = stdout.write_all(b"\x1b[?1049h\x1b[?25l");
    let _ = stdout.flush();
    let mut last_tick = Instant::now();
    let result: Result<(), String> = 'outer: loop {
        let now = Instant::now();
        app.area = ratatui::layout::Rect::new(
            0,
            0,
            crossterm::terminal::size().map(|(w, _)| w).unwrap_or(80),
            crossterm::terminal::size().map(|(_, h)| h).unwrap_or(24),
        );
        let deadline = app.next_deadline(now).unwrap_or(Duration::from_secs(1));
        if app.needs_paint() {
            let width = app.area.width;
            let height = app.area.height;
            match render_to_text(&mut app, width, height) {
                Ok(lines) => {
                    let _ = stdout.write_all(b"\x1b[H");
                    for line in lines.iter().take(usize::from(height)) {
                        let _ = write!(stdout, "{line}\x1b[K\r\n");
                    }
                    let _ = stdout.flush();
                }
                Err(error) => break Err(error),
            }
        }
        if event::poll(deadline).unwrap_or(false) {
            match event::read() {
                Ok(Event::Key(key_event)) => {
                    let key = map_key(key_event);
                    // a host program in the pane takes the keys (the workspace's quit chord and
                    // the interrupt still belong to the workspace)
                    if let Some(live) = live.as_mut()
                        && live.host_active()
                        && !crate::keys::is_interrupt(key)
                        && !(key.mods.ctrl && key.mods.shift)
                    {
                        let bytes = crate::live::key_bytes(key);
                        if !bytes.is_empty() {
                            live.host_input(&bytes);
                            live.pump_host(&mut app);
                        }
                        continue;
                    }
                    let effects = app.handle_key(key, Instant::now());
                    for effect in effects {
                        match effect {
                            Effect::Quit => break 'outer Ok(()),
                            Effect::PassThrough(bytes) => {
                                let _ = stdout.write_all(&bytes);
                                let _ = stdout.flush();
                            }
                            Effect::Handover => {
                                // suspend the workspace, hand the terminal over, resume on exit
                                let _ = stdout.write_all(b"\x1b[?25h\x1b[?1049l");
                                let _ = stdout.flush();
                                let _ = disable_raw_mode();
                                println!(
                                    "[handover] the focused program takes the terminal; press Enter to return"
                                );
                                let _ = std::io::stdin().read_line(&mut String::new());
                                let _ = enable_raw_mode();
                                let _ = stdout.write_all(b"\x1b[?1049h\x1b[?25l");
                                app.dirty = true;
                            }
                            Effect::Submit(line) => match live.as_mut() {
                                Some(live) => live.submit(&mut app, &line),
                                None => app.prompt.set_input(line),
                            },
                        }
                    }
                    let events = std::mem::take(&mut app.command_events);
                    if let Some(live) = live.as_mut() {
                        for (line, outcome) in events {
                            live.command(&mut app, &line, &outcome);
                        }
                        live.post_command(&mut app);
                        live.pump_host(&mut app);
                        live.refresh(&mut app);
                        live.refresh_slots(&mut app);
                    }
                }
                Ok(Event::Resize(_, _)) => app.dirty = true,
                _ => {}
            }
        }
        if now.duration_since(last_tick) >= Duration::from_secs(1) {
            last_tick = now;
            app.micro.tick(now);
            if let Some(live) = live.as_mut() {
                live.tick(&mut app, now);
                live.pump_host(&mut app);
            }
        }
    };
    let _ = stdout.write_all(b"\x1b[?25h\x1b[?1049l");
    let _ = stdout.flush();
    let _ = disable_raw_mode();
    if let Some(live) = live {
        let outcome = if result.is_ok() { "ok" } else { "error" };
        live.close(outcome);
    }
    result
}

fn map_key(event: crossterm::event::KeyEvent) -> Key {
    use crossterm::event::{KeyCode, KeyModifiers};
    let mods = Mods {
        ctrl: event.modifiers.contains(KeyModifiers::CONTROL),
        alt: event.modifiers.contains(KeyModifiers::ALT),
        shift: event.modifiers.contains(KeyModifiers::SHIFT),
    };
    let code = match event.code {
        KeyCode::Char(ch) => Code::Char(if event.modifiers.contains(KeyModifiers::SHIFT) {
            ch.to_ascii_uppercase()
        } else {
            ch
        }),
        KeyCode::Tab => Code::Tab,
        KeyCode::BackTab => Code::BackTab,
        KeyCode::Enter => Code::Enter,
        KeyCode::Esc => Code::Esc,
        KeyCode::Left => Code::Left,
        KeyCode::Right => Code::Right,
        KeyCode::Up => Code::Up,
        KeyCode::Down => Code::Down,
        KeyCode::Backspace => Code::Backspace,
        _ => Code::Esc,
    };
    Key::with(code, mods)
}
