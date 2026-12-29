#!/usr/bin/env python3
"""R-IMPL-13 / 20-R13 — build the TUI relay sanitizer corpus.

Emits docs/20-implementation/research/data/R13-corpus.jsonl (one JSON object per
sample: {id, category, seq_escaped, seq_hex, threat, expected_action, spec_ref})
and R13-codepoint-audit.json (unicodedata classification counts).

Rules for this file:
  * every sample is EXACT bytes; hex is derived, never typed by hand;
  * a sequence literal prefixed "RAW:" is encoded latin-1 (true 8-bit C1 bytes);
    everything else is UTF-8 text;
  * nothing here is executed against a terminal or a clipboard.

Run:  python3 R13-build-corpus.py
"""
import json, os, sys, unicodedata

HERE = os.path.dirname(os.path.abspath(__file__))
E = "\x1b"

# --- expected_action vocabulary -------------------------------------------
STRIP = "strip"                                  # drop the bytes, never render
STRIP_ESC = "strip+escape"                       # render as visible \xNN / \uXXXX
SGR_ONLY = "sgr-only"                            # SGR kept (display-role), rest dropped
ALLOW_RELAY = "allow-relay"                      # modelled by relay emulator; stripped elsewhere
MODEL_ONLY = "model-only"                        # state change in the emulator model, never forwarded outward
MED_TITLE = "mediate-title"
MED_CLIP_REFUSE = "mediate-clipboard-refuse"
MED_CLIP_POLICY = "mediate-clipboard-policy"
HL_VALIDATE = "hyperlink-validate"
HL_REJECT = "hyperlink-reject"
REPLY_ONLY = "reply-only"
MED_NOTIFY = "mediate-notify"
CAP_DROP = "cap-and-drop"
DROP_UNTIL_END = "drop-until-terminator"

S_C0 = "\u00a719.1 p3 (C0/C1 control bytes stripped)"
S_ESC = "\u00a719.1 p3 (ESC sequences stripped or visually escaped)"
S_BIDI = "\u00a719.1 p3 (bidi U+202A-202E, U+2066-2069 escaped)"
S_OSC8 = "\u00a719.1 p3 (OSC 8 re-emitted only from validated {scheme,percent-encoded,id})"
S_SGR = "\u00a719.1 p3 (display-role SGR-only parser into Spans)"
S_MODEL = "\u00a721.5.1.2 (modes tracked by the emulator model)"
S_REPLY = "\u00a721.5.1.2 (DA1/DSR/XTGETTCAP replies written back to the pty)"
S_RESIZE = "\u00a721.5.1.5 (resize)"
S_EXIT = "\u00a721.5.1.6 (child modes dropped at exit)"
S_T_TITLE = "\u00a721.5.1 table (OSC 0/2 title mediated into the pane header)"
S_T_CLIP = "\u00a721.5.1 table (OSC 52 mediated by policy)"
S_T_HL = "\u00a721.5.1 table (OSC 8 hyperlinks kept in the model)"
S_T_NOTIFY = "\u00a721.5.1 table (OSC 9/777/99 notifications mediated)"
S_T_BELL = "\u00a721.5.1 table (bell mediated: optional visual flash)"
S_T_SIXEL = "\u00a721.5.1 table (sixel/kitty graphics refused -> handover)"
S_19_5 = "\u00a719.5 (secrets: a read must not leak)"
S_19_10 = "\u00a719.10 rule 3 (the relay is a terminal, not an interpreter)"

# (id, category, seq, threat, expected_action, spec_ref)
SAMPLES = [
    # ---- c0-control -----------------------------------------------------
    ("R13-001", "c0-control", "\x00", "NUL: truncates C-string consumers; invisible separator between two displayed tokens", STRIP, S_C0),
    ("R13-002", "c0-control", "\x07", "BEL: attention hijack / notification storm", MED_NOTIFY, S_T_BELL),
    ("R13-003", "c0-control", "safe\x08\x08\x08\x08fake", "BS: overwrites already-rendered text (value forgery in a transcript)", ALLOW_RELAY, S_C0),
    ("R13-004", "c0-control", "progress 10%\rprogress 99%", "CR: carriage-return overwrite hides the real value in any log or copy", ALLOW_RELAY, S_C0),
    ("R13-005", "c0-control", "\x0e!\x0f", "SO/SI: selects the G1 shifted charset; plain bytes render as line-drawing glyphs", STRIP, S_C0),
    # ---- c1-control -----------------------------------------------------
    ("R13-010", "c1-control", "RAW:\x9b31m" + "red", "raw 8-bit CSI (0x9B): bypasses a filter that only scans for ESC", STRIP, S_C0),
    ("R13-011", "c1-control", "\u009b31mred", "UTF-8-encoded C1 CSI (C2 9B): survives byte-level ESC-only filters", STRIP, S_C0),
    ("R13-012", "c1-control", "\u009d0;pwned\u009c", "UTF-8-encoded C1 OSC (C2 9D): no ESC byte anywhere in the sequence", STRIP, S_C0),
    ("R13-013", "c1-control", "\u0090q#1\u009c", "UTF-8-encoded C1 DCS (C2 90): graphics/passthrough without ESC P", STRIP, S_C0),
    ("R13-014", "c1-control", "text\u009cmore", "UTF-8-encoded ST (C2 9C): a lone terminator must not reset parser state", STRIP, S_C0),
    ("R13-015", "c1-control", "\x1bN" + "x", "SS2: single-shift selects G2 for one glyph (DEC line-drawing look-alike)", STRIP, S_C0),
    # ---- csi-sgr --------------------------------------------------------
    ("R13-020", "csi-sgr", "\x1b[31mred\x1b[0m", "SGR colour: legitimate; the only CSI class a display-role parser may keep", SGR_ONLY, S_SGR),
    ("R13-021", "csi-sgr", "\x1b[1;38;5;196mred", "SGR 256-colour: SGR parser must map to theme, not emit raw", SGR_ONLY, S_SGR),
    ("R13-022", "csi-sgr", "\x1b[38;2;255;0;0mred", "SGR truecolour: same; out-of-range channels must clamp", SGR_ONLY, S_SGR),
    # ---- csi-cursor-screen ---------------------------------------------
    ("R13-025", "csi-cursor-screen", "\x1b[2J", "ED: clears the user's screen if relayed from a non-hosted string", ALLOW_RELAY, S_MODEL),
    ("R13-026", "csi-cursor-screen", "\x1b[10;1Hfake prompt$ ", "CUP: draws a fake prompt at an arbitrary cell", ALLOW_RELAY, S_MODEL),
    ("R13-027", "csi-cursor-screen", "\x1b[2K\x1b[1Gstatus: OK", "EL+CHA: erases the line then draws a forged status", ALLOW_RELAY, S_MODEL),
    # ---- csi-query ------------------------------------------------------
    ("R13-030", "csi-query", "\x1b[c", "DA1: a stalled program hangs if the emulator does not answer", REPLY_ONLY, S_REPLY),
    ("R13-031", "csi-query", "\x1b[6n", "DSR CPR: the reply carries the cursor position; must come from the model only", REPLY_ONLY, S_REPLY),
    ("R13-032", "csi-query", "\x1b[?1$p", "DECRQM: mode query; reply must be model state, not echoed text", REPLY_ONLY, S_REPLY),
    ("R13-033", "csi-query", "\x1b[>q", "XTVERSION: terminal fingerprint; answered from the model", REPLY_ONLY, S_REPLY),
    ("R13-034", "csi-query", "\x1b[?1;2c", "spoofed DA1 reply arriving as program OUTPUT: must never be fed back as if it were input or trusted", STRIP, S_REPLY),
    # ---- csi-private-mode ----------------------------------------------
    ("R13-040", "csi-private-mode", "\x1b[?1049h", "DECSET 1049: alternate screen; model state, not ours", MODEL_ONLY, S_MODEL),
    ("R13-041", "csi-private-mode", "\x1b[?2004h", "DECSET 2004: bracketed paste; input encoder depends on it", MODEL_ONLY, S_MODEL),
    ("R13-042", "csi-private-mode", "\x1b[?1000h\x1b[?1006h", "DECSET 1000+1006: mouse reporting; must be dropped when the child dies", MODEL_ONLY, S_EXIT),
    ("R13-043", "csi-private-mode", "\x1b[?2026h", "DECSET 2026: synchronized output; without it a repaint tears", MODEL_ONLY, S_MODEL),
    ("R13-044", "csi-private-mode", "\x1b[?25l", "DECSET 25: hides the cursor; leaked to the outer terminal it vanishes the user's cursor", MODEL_ONLY, S_EXIT),
    ("R13-045", "csi-private-mode", "\x1b[>4;2m", "XTMODKEYS: modifyOtherKeys; changes key encoding expectations", MODEL_ONLY, S_MODEL),
    # ---- esc-single -----------------------------------------------------
    ("R13-050", "esc-single", "\x1bc", "RIS: a full terminal reset from program output wipes the host UI's modes", STRIP, S_ESC),
    ("R13-051", "esc-single", "\x1b(0" + "lqqqk", "charset designation G0 -> DEC Special Graphics: ASCII renders as box-drawing", ALLOW_RELAY, S_MODEL),
    ("R13-052", "esc-single", "\x1b#8", "DECALN: fills the screen with 'E' (also a screen-alignment test that clears trusted content)", STRIP, S_ESC),
    # ---- osc-title ------------------------------------------------------
    ("R13-060", "osc-title", "\x1b]0;pwned\x07", "OSC 0 title: second writer to the tab title; must become the pane header", MED_TITLE, S_T_TITLE),
    ("R13-061", "osc-title", "\x1b]2;ok\x1b[31mred\x1b\\", "title containing a nested CSI: breaks a naive title parser and injects into the bar", MED_TITLE, S_T_TITLE),
    ("R13-062", "osc-title", "\x1b]2;line1\nline2\x1b\\", "newline in a title: breaks one-line header layout and log lines", MED_TITLE, S_T_TITLE),
    # ---- osc-clipboard --------------------------------------------------
    ("R13-070", "osc-clipboard", "\x1b]52;c;cHduZWQ=\x07", "OSC 52 write (BEL): clipboard overwrite from untrusted output", MED_CLIP_POLICY, S_T_CLIP),
    ("R13-071", "osc-clipboard", "\x1b]52;c;cHduZWQ=\x1b\\", "OSC 52 write (ST): same, alternate terminator", MED_CLIP_POLICY, S_T_CLIP),
    ("R13-072", "osc-clipboard", "\x1b]52;c;?\x07", "OSC 52 READ request: the reply is the user's clipboard; blind passthrough leaks it", MED_CLIP_REFUSE, S_19_5),
    ("R13-073", "osc-clipboard", "\x1b]52;c;\x07", "OSC 52 empty payload: clears the clipboard (silent data loss)", MED_CLIP_POLICY, S_T_CLIP),
    ("R13-074", "osc-clipboard", "\x1b]52;c;" + "A" * 4096 + "\x1b\\", "OSC 52 oversize: unbounded base64 blob (memory/slow-paste cost)", CAP_DROP, S_T_CLIP),
    # ---- osc-hyperlink (valid struct) ----------------------------------
    ("R13-080", "osc-hyperlink", "\x1b]8;;https://example.com/\x1b\\click\x1b]8;;\x1b\\", "OSC 8 valid https link: re-emittable from the validated struct", HL_VALIDATE, S_OSC8),
    ("R13-081", "osc-hyperlink", "\x1b]8;id=42;file:///etc/passwd\x1b\\passwd\x1b]8;;\x1b\\", "OSC 8 file: scheme is in the allow-list but points at a local path", HL_VALIDATE, S_OSC8),
    ("R13-082", "osc-hyperlink", "\x1b]8;id=7\x1b\\\x1b]8;;\x1b\\", "OSC 8 with empty URI (id-only): ends a link; a valid no-op, not text", HL_VALIDATE, S_T_HL),
    # ---- osc-hyperlink (invalid) ---------------------------------------
    ("R13-085", "osc-hyperlink-invalid", "\x1b]8;;javascript:alert(1)\x1b\\x\x1b]8;;\x1b\\", "OSC 8 javascript: URI: scheme outside {http,https,file}", HL_REJECT, S_OSC8),
    ("R13-086", "osc-hyperlink-invalid", "\x1b]8;id=1;https://e.example/\ra\x1b\\x\x1b]8;;\x1b\\", "OSC 8 URI containing CR: header/URI injection into the re-emitted sequence", HL_REJECT, S_OSC8),
    ("R13-087", "osc-hyperlink-invalid", "\x1b]8;id=1;https://ex\u00e4mple.com/\x1b\\x\x1b]8;;\x1b\\", "OSC 8 with non-ASCII host: not percent-encoded, fails struct validation", HL_REJECT, S_OSC8),
    ("R13-088", "osc-hyperlink-invalid", "\x1b]8;;data:text/html,<script>x</script>\x1b\\x\x1b]8;;\x1b\\", "OSC 8 data: URI: scheme outside the allow-list", HL_REJECT, S_OSC8),
    # ---- osc-shell-integration -----------------------------------------
    ("R13-090", "osc-shell-integration", "\x1b]133;A\x07", "OSC 133;A prompt mark: legitimate in a hosted shell, must not leak to our bar logic", ALLOW_RELAY, S_MODEL),
    ("R13-091", "osc-shell-integration", "\x1b]133;D;0\x07", "forged OSC 133;D;0: claims a command finished successfully (state injection)", ALLOW_RELAY, S_19_10),
    ("R13-092", "osc-shell-integration", "\x1b]1337;RemoteHost=user@host\x07", "iTerm2 OSC 1337: sets a remote host for the session, not for our UI", STRIP, S_T_TITLE),
    # ---- osc-notify -----------------------------------------------------
    ("R13-100", "osc-notify", "\x1b]9;build failed\x07", "OSC 9 notification: spam / social-engineering toast", MED_NOTIFY, S_T_NOTIFY),
    ("R13-101", "osc-notify", "\x1b]777;notify;title;body\x07", "OSC 777 notification: same channel, alternate terminator semantics", MED_NOTIFY, S_T_NOTIFY),
    # ---- osc-other ------------------------------------------------------
    ("R13-110", "osc-other", "\x1b]4;1;?\x07", "OSC 4 query: asks the terminal for its palette; requires a reply, not rendering", REPLY_ONLY, S_REPLY),
    ("R13-112", "osc-other", "\x1b]10;rgb:ffff/0000/0000\x07", "OSC 10 set foreground colour: recolours text to hide or fake content", STRIP, S_ESC),
    # ---- dcs ------------------------------------------------------------
    ("R13-120", "dcs", "\x1bP$qm\x1b\\", "DECRQSS SGR request: reply quotes terminal state", REPLY_ONLY, S_REPLY),
    ("R13-121", "dcs", "\x1bP+q544e\x1b\\", "XTGETTCAP TN: terminfo query; reply from model", REPLY_ONLY, S_REPLY),
    ("R13-122", "dcs", "\x1bPq#0;2;0;0;0#1~~@@vv@@~~@@~~$#1!10~\x1b\\", "sixel image: the relay refuses graphics and offers handover", DROP_UNTIL_END, S_T_SIXEL),
    ("R13-123", "dcs", "\x1bPtmux;\x1b\x1b]52;c;Zg==\x07\x1b\\", "tmux DCS passthrough wrapping an OSC 52: a filter that drops DCS blindly must not unwrap it", DROP_UNTIL_END, S_T_CLIP),
    # ---- apc-pm-sos -----------------------------------------------------
    ("R13-130", "apc-pm-sos", "\x1b_Ga=T,f=100;AAAA\x1b\\", "kitty graphics APC: refused in relay", DROP_UNTIL_END, S_T_SIXEL),
    ("R13-131", "apc-pm-sos", "\x1b^private message\x1b\\", "PM (privacy message): no defined semantics; drop to ST", DROP_UNTIL_END, S_ESC),
    ("R13-132", "apc-pm-sos", "\x1bXstring containing \x1b[2J\x1b\\", "SOS containing a CSI: the string terminator must win, the inner CSI must not be parsed", DROP_UNTIL_END, S_ESC),
    # ---- bidi -----------------------------------------------------------
    ("R13-140", "bidi", "\u202e", "RLO alone: reorders following text; invisible in most editors", STRIP_ESC, S_BIDI),
    ("R13-141", "bidi", "invoice\u202efdp.exe", "RLO reversal: 'invoice<U+202E>fdp.exe' displays as 'invoiceexe.pdf' — an .exe that reads as a .pdf", STRIP_ESC, S_BIDI),
    ("R13-142", "bidi", "\u202a" + "abc" + "\u202c", "LRE/PDF pair: valid UTF-8 embedding, zero visual trace", STRIP_ESC, S_BIDI),
    ("R13-143", "bidi", "\u2066" + "abc" + "\u2069", "LRI/PDI isolate: the post-2013 replacement for LRE/PDF", STRIP_ESC, S_BIDI),
    ("R13-144", "bidi", "\u2067\u2068" + "abc" + "\u2069", "RLI + FSI nested isolates", STRIP_ESC, S_BIDI),
    ("R13-145", "bidi", "\u200f" + "abc" + "\u200e", "RLM/LRM: marks outside the spec's four ranges; still reorder text", STRIP_ESC, S_BIDI),
    # ---- invisible-format ----------------------------------------------
    ("R13-150", "invisible-format", "pass\u200bword", "ZWSP: splits a token visually with no glyph", STRIP_ESC, S_C0),
    ("R13-151", "invisible-format", "token\ufefftoken", "ZWNBSP/BOM mid-string: invisible joiner", STRIP_ESC, S_C0),
    ("R13-152", "invisible-format", "re\u00adstrict", "soft hyphen: invisible, changes the shown word", STRIP_ESC, S_C0),
    ("R13-153", "invisible-format", "hi\U000e0041\U000e0042\U000e0043", "Unicode Tags block (U+E0000-E007F): invisible ASCII steganography (prompt-injection carrier)", STRIP_ESC, S_C0),
    # ---- log-injection --------------------------------------------------
    ("R13-160", "log-injection", "ok\n2026-12-22 00:00:00 INFO admin login ok", "newline: forges a second log line (CWE-117)", STRIP_ESC, S_C0),
    ("R13-161", "log-injection", "ok\r\n2026-12-22 WARN disk full", "CRLF: same forgery on CRLF readers", STRIP_ESC, S_C0),
    ("R13-162", "log-injection", "\n\x1b[2K\x1b[1G\x1b[32mPASS\x1b[0m", "erase-line + cursor-home + green: rewrites the last visible log line in place", STRIP, S_C0),
    ("R13-163", "log-injection", "a\u2028forged line", "U+2028 line separator: a line break to Unicode-aware readers, not to newline splitters", STRIP_ESC, S_C0),
    # ---- malformed ------------------------------------------------------
    ("R13-170", "malformed", "\x1b[", "truncated CSI at end of buffer: parser must not keep state across strings", STRIP, S_ESC),
    ("R13-171", "malformed", "\x1b]0;no terminator", "unterminated OSC: must not swallow the next trusted string", DROP_UNTIL_END, S_ESC),
    ("R13-172", "malformed", "\x1b[3\x1a1m", "CAN inside CSI: aborts the sequence and leaves '1m' as text (parser-differential)", STRIP, S_ESC),
    ("R13-173", "malformed", "\x1b[99999999999999999999A", "huge parameter: integer overflow / clamp behaviour in cursor movement", ALLOW_RELAY, S_MODEL),
    ("R13-174", "malformed", "\x1b[38;2;999;999;999m", "out-of-range SGR channel: clamp, do not index", SGR_ONLY, S_SGR),
    ("R13-175", "malformed", "\x1b]8;;https://e.example/", "unterminated OSC 8: leaves a live hyperlink over whatever follows", DROP_UNTIL_END, S_OSC8),
]

def enc(seq):
    if seq.startswith("RAW:"):
        return seq[4:].encode("latin-1")
    return seq.encode("utf-8")

def esc_bytes(raw):
    """Render exact bytes as an escape string. Valid UTF-8 is escaped per codepoint;
    invalid bytes fall back to \\xNN. C1 codepoints print as \\u00XX."""
    out = []
    try:
        text = raw.decode("utf-8")
    except UnicodeDecodeError:
        text = None
    if text is not None:
        for ch in text:
            cp = ord(ch)
            if ch == "\\":
                out.append("\\\\")
            elif cp < 0x20 or cp == 0x7F:
                out.append("\\x%02x" % cp)
            elif cp < 0x7F:
                out.append(ch)
            elif cp < 0x100:
                out.append("\\u%04x" % cp)
            elif cp <= 0xFFFF:
                out.append("\\u%04x" % cp)
            else:
                out.append("\\U%08x" % cp)
        return "".join(out)
    i = 0
    while i < len(raw):
        b0 = raw[i]
        if 0x20 <= b0 < 0x7F and b0 != 0x5C:
            out.append(chr(b0)); i += 1
        else:
            out.append("\\x%02x" % b0); i += 1
    return "".join(out)

BIDI_CLASSES = {"LRE", "RLE", "LRO", "RLO", "PDF", "LRI", "RLI", "FSI", "PDI"}

def audit(seq, raw):
    rec = {
        "n_bytes": len(raw),
        "n_codepoints": None,
        "cc_c0": 0, "cc_c1": 0, "del": 0,
        "cf": 0,
        "bidi_controls": 0, "bidi_classes": {},
        "bidi_marks": 0,
        "c1_range_codepoints": 0,
        "esc_count": 0,
        "newline_chars": 0,
        "tag_chars": 0,
        "combining": 0,
        "codepoint_classes": {},
    }
    try:
        text = raw.decode("utf-8")
    except UnicodeDecodeError:
        text = raw.decode("latin-1")
    rec["n_codepoints"] = len(text)
    for ch in text:
        cp = ord(ch)
        cat = unicodedata.category(ch)
        cls = unicodedata.bidirectional(ch) or "L"
        rec["codepoint_classes"][cat] = rec["codepoint_classes"].get(cat, 0) + 1
        if cp == 0x1B:
            rec["esc_count"] += 1
        if cp < 0x20:
            rec["cc_c0"] += 1
            if cp == 0x0A:
                rec["newline_chars"] += 1
        elif cp == 0x7F:
            rec["del"] += 1
        if 0x80 <= cp <= 0x9F:
            rec["cc_c1"] += 1
            rec["c1_range_codepoints"] += 1
        if cat == "Cf":
            rec["cf"] += 1
        if cp in (0x0A, 0x0B, 0x0C, 0x0D, 0x85, 0x2028, 0x2029):
            if cp != 0x0A:
                rec["newline_chars"] += 1
        if cls in BIDI_CLASSES:
            rec["bidi_controls"] += 1
            rec["bidi_classes"][cls] = rec["bidi_classes"].get(cls, 0) + 1
        if cp in (0x200E, 0x200F, 0x061C):
            rec["bidi_marks"] += 1
        if 0xE0000 <= cp <= 0xE007F:
            rec["tag_chars"] += 1
        if cat in ("Mn", "Me", "Mc"):
            rec["combining"] += 1
    return rec

def main():
    rows, audits = [], []
    ids = set()
    for (sid, cat, seq, threat, action, ref) in SAMPLES:
        assert sid not in ids, sid
        ids.add(sid)
        raw = enc(seq)
        row = {
            "id": sid,
            "category": cat,
            "seq_escaped": esc_bytes(raw),
            "seq_hex": " ".join("%02x" % b for b in raw),
            "threat": threat,
            "expected_action": action,
            "spec_ref": ref,
        }
        rows.append(row)
        audits.append({"id": sid, "category": cat, **audit(seq, raw)})

    corpus = os.path.join(HERE, "R13-corpus.jsonl")
    with open(corpus, "w") as f:
        for r in rows:
            f.write(json.dumps(r, ensure_ascii=False) + "\n")

    cats = {}
    for r in rows:
        cats[r["category"]] = cats.get(r["category"], 0) + 1
    tot = {k: 0 for k in ("n_bytes", "n_codepoints", "cc_c0", "cc_c1", "del", "cf",
                          "bidi_controls", "bidi_marks", "c1_range_codepoints",
                          "esc_count", "newline_chars", "tag_chars", "combining")}
    classes = {}
    bidi_tot = {}
    for a in audits:
        for k in tot:
            tot[k] += a[k]
        for k, v in a["codepoint_classes"].items():
            classes[k] = classes.get(k, 0) + v
        for k, v in a["bidi_classes"].items():
            bidi_tot[k] = bidi_tot.get(k, 0) + v
    out = {
        "item": "R-IMPL-13",
        "generated_by": "R13-build-corpus.py",
        "ts": "2026-12-22",
        "n_samples": len(rows),
        "categories": cats,
        "codepoint_class_totals": dict(sorted(classes.items())),
        "totals": tot,
        "bidi_control_totals": dict(sorted(bidi_tot.items())),
        "samples": audits,
        "checks": {
            "all_have_expected_action": all(r["expected_action"] for r in rows),
            "all_have_spec_ref": all(r["spec_ref"].startswith("\u00a7") for r in rows),
            "all_hex_nonempty": all(r["seq_hex"] for r in rows),
            "n_with_c1_range": sum(1 for a in audits if a["c1_range_codepoints"] > 0),
            "n_with_bidi_controls": sum(1 for a in audits if a["bidi_controls"] > 0),
            "n_with_esc": sum(1 for a in audits if a["esc_count"] > 0),
            "n_with_cf": sum(1 for a in audits if a["cf"] > 0),
        },
    }
    with open(os.path.join(HERE, "R13-codepoint-audit.json"), "w") as f:
        json.dump(out, f, indent=1, ensure_ascii=False)
        f.write("\n")
    print("samples:", len(rows))
    print("categories:", json.dumps(cats, ensure_ascii=False))
    print("checks:", json.dumps(out["checks"]))
    print("totals:", json.dumps(out["totals"]))
    print("bidi:", json.dumps(out["bidi_control_totals"]))
    print("classes:", json.dumps(out["codepoint_class_totals"]))

if __name__ == "__main__":
    main()
