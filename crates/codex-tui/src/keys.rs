//! The keymap (§21.3; D33): the reserved global set, the host-pane passthrough rule, the lock and
//! the prefix presets (`codex` default, `tmux`, `zellij`).

use crate::layout::Direction;

/// A key code of the workspace's key layer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Code {
    Char(char),
    Tab,
    BackTab,
    Enter,
    Esc,
    Left,
    Right,
    Up,
    Down,
    Backspace,
}

/// Modifier state.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Mods {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
}

/// One key with its modifiers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Key {
    pub code: Code,
    pub mods: Mods,
}

impl Key {
    /// A bare character key.
    pub fn ch(ch: char) -> Self {
        Self {
            code: Code::Char(ch),
            mods: Mods::default(),
        }
    }

    /// A key with modifiers.
    pub fn with(code: Code, mods: Mods) -> Self {
        Self { code, mods }
    }
}

/// A workspace action (§21.3 table).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    NextPane,
    PrevPane,
    FocusDir(Direction),
    ResizeDir(Direction),
    Zoom,
    Find,
    RecallPalette,
    CommandPalette,
    JobsSheet,
    Handover,
    QuoteNext,
    LockToggle,
    Help,
    CloseOrPrompt,
    Quit,
    SplitHorizontal,
    SplitVertical,
    /// `Alt+1…9`: switch to the view tab printed with that digit (§21.16.5).
    ViewDigit(u8),
    /// `Ctrl+Shift+Tab`: next view.
    ViewNext,
    /// `Ctrl+Shift+BackTab`: previous view.
    ViewPrev,
}

/// What a key resolves to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Resolution {
    /// A workspace action.
    Action(Action),
    /// The focused program gets it (§21.3: "a key means what it means in the focused program").
    PassThrough,
    /// The prefix key was pressed; the next key is a preset second key.
    PrefixPending,
    /// `Ctrl+\` was pressed: the next key is inserted literally.
    Literal,
}

/// The keymap preset.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Preset {
    Codex,
    Tmux,
    Zellij,
}

impl Preset {
    /// Parse a preset name.
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "codex" => Some(Preset::Codex),
            "tmux" => Some(Preset::Tmux),
            "zellij" => Some(Preset::Zellij),
            _ => None,
        }
    }

    /// The preset's name.
    pub const fn name(self) -> &'static str {
        match self {
            Preset::Codex => "codex",
            Preset::Tmux => "tmux",
            Preset::Zellij => "zellij",
        }
    }

    /// The preset's prefix key, when it has one.
    pub const fn prefix(self) -> Option<Key> {
        match self {
            Preset::Codex => None,
            Preset::Tmux => Some(Key {
                code: Code::Char('b'),
                mods: Mods {
                    ctrl: true,
                    alt: false,
                    shift: false,
                },
            }),
            Preset::Zellij => Some(Key {
                code: Code::Char('g'),
                mods: Mods {
                    ctrl: true,
                    alt: false,
                    shift: false,
                },
            }),
        }
    }
}

/// The keymap state: preset, prefix pending.
#[derive(Debug, Clone)]
pub struct Keymap {
    preset: Preset,
    pending_prefix: bool,
    pending_literal: bool,
}

impl Default for Keymap {
    fn default() -> Self {
        Self::new(Preset::Codex)
    }
}

impl Keymap {
    /// A keymap for `preset`.
    pub fn new(preset: Preset) -> Self {
        Self {
            preset,
            pending_prefix: false,
            pending_literal: false,
        }
    }

    /// The preset.
    pub fn preset(&self) -> Preset {
        self.preset
    }

    /// Whether a prefix key is pending.
    pub fn pending_prefix(&self) -> bool {
        self.pending_prefix
    }

    /// Resolve one key.
    ///
    /// * `host_focus` — the focused pane is a host pane (a program owns Tab and most keys).
    /// * `locked` — `Ctrl+g` lock: every key passes to the focused program except the unlock.
    ///
    /// The order is: the literal escape hatch first, then the lock, then the pending prefix, then
    /// the reserved global set, then passthrough.
    pub fn resolve(&mut self, key: Key, host_focus: bool, locked: bool) -> Resolution {
        if self.pending_literal {
            self.pending_literal = false;
            return Resolution::PassThrough;
        }
        let ctrl_shift_g = Key::with(
            Code::Char('g'),
            Mods {
                ctrl: true,
                alt: false,
                shift: true,
            },
        );
        // The escape hatch and the lock are reachable whatever the focus or lock state.
        if !locked
            && is_key(
                key,
                Code::Char('\\'),
                Mods {
                    ctrl: true,
                    alt: false,
                    shift: false,
                },
            )
        {
            self.pending_literal = true;
            return Resolution::Literal;
        }
        if locked {
            let unlock = if self.preset == Preset::Zellij {
                ctrl_shift_g
            } else {
                Key::with(
                    Code::Char('g'),
                    Mods {
                        ctrl: true,
                        alt: false,
                        shift: false,
                    },
                )
            };
            if key == unlock {
                return Resolution::Action(Action::LockToggle);
            }
            return Resolution::PassThrough;
        }
        if self.pending_prefix {
            self.pending_prefix = false;
            return self.preset_second(key);
        }
        // the prefix key itself
        if let Some(prefix) = self.preset.prefix()
            && key == prefix
        {
            self.pending_prefix = true;
            return Resolution::PrefixPending;
        }
        // inside a host pane the program owns Tab/Shift+Tab, Esc, `?` and its Ctrl+C (R47)
        if host_focus
            && (key.mods.ctrl && key.code == Code::Char('c')
                || !key.mods.ctrl
                    && matches!(
                        key.code,
                        Code::Tab | Code::BackTab | Code::Esc | Code::Char('?') | Code::Char('c')
                    ))
        {
            return Resolution::PassThrough;
        }
        // the reserved global set (§21.3)
        if let Some(action) = global_action(key) {
            // Ctrl+Shift+O is a host-pane action
            if action == Action::Handover && !host_focus {
                return Resolution::PassThrough;
            }
            return Resolution::Action(action);
        }
        Resolution::PassThrough
    }

    fn preset_second(&mut self, key: Key) -> Resolution {
        let shift = key.mods.shift;
        let dir = match key.code {
            Code::Char('h') => Some(Direction::Left),
            Code::Char('j') => Some(Direction::Down),
            Code::Char('k') => Some(Direction::Up),
            Code::Char('l') => Some(Direction::Right),
            _ => None,
        };
        if let Some(dir) = dir {
            return if shift {
                Resolution::Action(Action::ResizeDir(dir))
            } else {
                Resolution::Action(Action::FocusDir(dir))
            };
        }
        match key.code {
            Code::Char('o') => Resolution::Action(Action::NextPane),
            Code::Char('z') => Resolution::Action(Action::Zoom),
            Code::Char('f') => Resolution::Action(Action::Find),
            Code::Char('j') if shift => Resolution::Action(Action::JobsSheet),
            Code::Char('q') => Resolution::Action(Action::Quit),
            Code::Char('%') => Resolution::Action(Action::SplitHorizontal),
            Code::Char('"') => Resolution::Action(Action::SplitVertical),
            Code::Char('g') if self.preset == Preset::Zellij => {
                Resolution::Action(Action::LockToggle)
            }
            _ => Resolution::PassThrough,
        }
    }
}

fn is_key(key: Key, code: Code, mods: Mods) -> bool {
    key.code == code && key.mods == mods
}

/// The reserved global set of the default (`codex`) map (§21.3 table).
fn global_action(key: Key) -> Option<Action> {
    let mods = key.mods;
    // `Alt+1…9` selects a view tab (§21.16.5)
    if let Code::Char(ch) = key.code
        && mods.alt
        && !mods.ctrl
        && !mods.shift
        && ch.is_ascii_digit()
    {
        return Some(Action::ViewDigit(ch as u8 - b'0'));
    }
    match (key.code, mods.ctrl, mods.alt, mods.shift) {
        (Code::Char('g'), true, false, false) => Some(Action::LockToggle),
        (Code::Char('f'), true, false, false) => Some(Action::Find),
        (Code::Tab, true, false, false) => Some(Action::NextPane),
        (Code::BackTab, true, false, false) => Some(Action::PrevPane),
        (Code::Tab, false, false, false) => Some(Action::NextPane),
        (Code::BackTab, false, false, false) => Some(Action::PrevPane),
        (Code::Char(' '), true, false, false) => Some(Action::RecallPalette),
        (Code::Char('p'), true, false, true) => Some(Action::CommandPalette),
        (Code::Char('j'), true, false, true) => Some(Action::JobsSheet),
        (Code::Char('o'), true, false, true) => Some(Action::Handover),
        (Code::Char('q'), true, false, true) => Some(Action::Quit),
        (Code::Char('z'), false, true, false) => Some(Action::Zoom),
        (Code::Char('h'), false, true, false) => Some(Action::FocusDir(Direction::Left)),
        (Code::Char('j'), false, true, false) => Some(Action::FocusDir(Direction::Down)),
        (Code::Char('k'), false, true, false) => Some(Action::FocusDir(Direction::Up)),
        (Code::Char('l'), false, true, false) => Some(Action::FocusDir(Direction::Right)),
        (Code::Char('h'), false, true, true) => Some(Action::ResizeDir(Direction::Left)),
        (Code::Char('j'), false, true, true) => Some(Action::ResizeDir(Direction::Down)),
        (Code::Char('k'), false, true, true) => Some(Action::ResizeDir(Direction::Up)),
        (Code::Char('l'), false, true, true) => Some(Action::ResizeDir(Direction::Right)),
        (Code::Left, true, false, false) => Some(Action::FocusDir(Direction::Left)),
        (Code::Right, true, false, false) => Some(Action::FocusDir(Direction::Right)),
        (Code::Up, true, false, false) => Some(Action::FocusDir(Direction::Up)),
        (Code::Down, true, false, false) => Some(Action::FocusDir(Direction::Down)),
        (Code::Left, true, false, true) => Some(Action::ResizeDir(Direction::Left)),
        (Code::Right, true, false, true) => Some(Action::ResizeDir(Direction::Right)),
        (Code::Up, true, false, true) => Some(Action::ResizeDir(Direction::Up)),
        (Code::Down, true, false, true) => Some(Action::ResizeDir(Direction::Down)),
        (Code::Esc, false, false, false) => Some(Action::CloseOrPrompt),
        (Code::Char('?'), false, false, false) => Some(Action::Help),
        (Code::Tab, true, false, true) => Some(Action::ViewNext),
        (Code::BackTab, true, false, true) => Some(Action::ViewPrev),
        _ => None,
    }
}

/// Whether the sequence `Ctrl+C` is the interrupt that must always reach a host program (R47).
pub fn is_interrupt(key: Key) -> bool {
    key.code == Code::Char('c') && key.mods.ctrl && !key.mods.alt && !key.mods.shift
}
