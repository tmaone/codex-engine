//! The [`Adapter`] trait on its own: the §7.3 format contract.

use codex_proto::{CellPath, DataValue};

use crate::{Caps, Confidence, Document, Op, Patch, Result};

/// One format adapter (§7.3): the format contract behind every write.
///
/// * [`Adapter::id`] — the format's stable name (`json`, `toml`, `fish`).
/// * [`Adapter::sniff`] — whether some bytes look like this format, given an optional extension
///   hint (`".json"`, `".toml"`).
/// * [`Adapter::parse`] — bytes to [`Document`] (value view + CST-lite + original bytes). Parsing
///   never reformats, never writes and never panics: bad input is a §17.3 error with a span.
/// * [`Adapter::plan`] — a target [`CellPath`], an [`Op`] and a value become a [`Patch`]: the
///   structural anchor, the exact replacement bytes and the `blake3` hashes. `plan` derives the
///   replacement from `doc` (the bytes the plan is made against) and asserts its own result by
///   re-parsing the spliced bytes and comparing the target's value type-strictly (W2). It performs
///   no I/O.
/// * [`Adapter::validate`] — the adapter's share of W1–W6 (§24.4) on the bytes about to be
///   written: W1 reparse, W2 value type-strict against the replacement, W3 every byte outside the
///   anchored range unchanged, W4 line endings, W5 UTF-8 + BOM, W6 size cap. W7 (containment,
///   managed files, elevation) and the request-level W2 belong to `codex-write`.
/// * [`Adapter::capabilities`] — the §7.3 capability row.
pub trait Adapter {
    /// The format's stable identifier (`"json"`, `"toml"`, `"fish"`).
    fn id(&self) -> &str;

    /// How strongly `bytes` (and an optional extension `hint`, e.g. `".json"`) look like this
    /// format.
    fn sniff(&self, bytes: &[u8], hint: Option<&str>) -> Confidence;

    /// Parse `bytes` into a [`Document`]. Errors: `E_PARSE`, `E_UNSUPPORTED_FORMAT` (a neighbour
    /// format that is refused rather than rewritten, e.g. JSONC), `E_TOO_LARGE` (the parse cap,
    /// W6), `E_ENCODING` (not UTF-8, W5).
    fn parse(&self, bytes: &[u8]) -> Result<Document>;

    /// Plan one write: `target` is the cell path inside the document (its root ident names the
    /// file's cell in the graph and is not looked up inside the document), `op` the §24.1
    /// operation and `value` the requested value. Returns the anchored [`Patch`]; `Patch::file`
    /// is `doc.file`.
    ///
    /// Errors: `E_NOT_FOUND` (a path step or index is absent where the op cannot create it),
    /// `E_ANCHOR_GONE` (the anchor no longer resolves), `E_UNSUPPORTED` (`+=`/`-=` on a target
    /// that is not a list or object; a non-concrete target path), `E_UNSUPPORTED_OP` is not a
    /// §17.3 code so those refusals carry `E_UNSUPPORTED`, `E_VALIDATION` (the op is refused
    /// semantically, e.g. `+=` on an existing key), `E_TOO_LARGE` / `E_ENCODING` via `parse`.
    fn plan(&self, doc: &Document, target: &CellPath, op: Op, value: &DataValue) -> Result<Patch>;

    /// Run the adapter-side checks of W1–W6 on `new`, the bytes that would be written in place
    /// of `old` for `patch`. `Ok(())` means the patch is safe to commit; any failure is
    /// `E_VALIDATION` (W1–W4, hash mismatch), `E_ENCODING` (W5) or `E_TOO_LARGE` (W6), or
    /// `E_ANCHOR_GONE` when the anchor does not resolve in `old`.
    fn validate(&self, old: &[u8], new: &[u8], patch: &Patch) -> Result<()>;

    /// The §7.3 capability row of this adapter.
    fn capabilities(&self) -> Caps;
}
