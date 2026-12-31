//! `codex-journal` — the session journal (M5.7, ORD-163; spec §22; R57–R75).
//!
//! The append-only session file ([`writer`], [`file`]): an 8 KiB JSON card slot at offset 0,
//! JSONL records after it, an optional close footer with the BLAKE3 digest. The card ([`card`])
//! is the index unit — self-sufficient, replayable on its own. The catalog ([`catalog`]) is a
//! derived convenience; the preamble query ([`preamble`]) is the bounded lookup at session start;
//! the echo ([`echo`]) renders one submitted line with its gutters and the shared scrubber.

pub mod card;
pub mod catalog;
pub mod echo;
pub mod file;
pub mod preamble;
pub mod record;
pub mod store;
pub mod time;
pub mod writer;

pub use card::{
    CARD_BYTES, Card, Counts, Entities, FORMAT, Identity, Mutations, OutlineEntry, Project, Replay,
    ReplaySection,
};
pub use catalog::CardLite;
pub use echo::{EchoGlyphs, EchoInput, EchoMode, GutterTime, RenderedEcho, render_echo};
pub use file::{Footer, SessionFile, read_session};
pub use preamble::{Preamble, preamble, preamble_lines};
pub use record::{Kind, Record};
pub use store::{StoreRecord, StoreSession};
pub use writer::{SessionMeta, SessionWriter};
