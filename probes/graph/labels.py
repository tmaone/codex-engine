#!/usr/bin/env python3
"""label-map-v1 (subset) and kind-map-v1 for the graph prototype.

Protocol 23 §2.7: label is the expanded linguistic variable name, kebab-case, unique in the
card; the mapping table is versioned; a rename is a new version.  Here:
  * a long form gives the label directly (dashes stripped, lower-cased, `_` -> `-`);
  * a small overrides table covers the conventional names (print-help, output-file, ...);
  * a short-only option gets `short-<letter>` — an honest placeholder, not a linguistic
    name; the curated label map is protocol 23 Q7 and is not written yet.
kind-map-v1 maps a value's argument name (FILE, DIR, NUM, ...) to the 16-kind enum.
"""
from __future__ import annotations

import re

LABEL_MAP_VERSION = "label-map-v1"
KIND_MAP_VERSION = "kind-map-v1"

LABEL_OVERRIDES = {
    "--help": "print-help",
    "--version": "print-version",
    "--usage": "print-usage",
    "--verbose": "verbose",
    "--quiet": "quiet",
    "--silent": "silent",
    "--debug": "debug-output",
    "--output": "output-file",
    "--recursive": "recursive",
    "--force": "force",
    "--reverse": "reverse-order",
    "--color": "color",
    "--colour": "color",
    "--all": "all",
    "--null": "zero-terminated",
    "--zero-terminated": "zero-terminated",
    "--in-place": "in-place",
    "--dry-run": "dry-run",
    "--no-clobber": "no-clobber",
    "--interactive": "interactive",
}

KIND_ENUM = ["file", "dir", "path", "url", "ip", "port", "socket", "device", "data",
             "text", "enum", "regexp", "number", "time", "other"]

KIND_BY_NAME = [
    (r"\b(FILE|FILENAME|ARCHIVE|ARCHIVE_NAME|FILES)\b", "file"),
    (r"\b(DIR|DIRECTORY|DIRNAME|TMPDIR)\b", "dir"),
    (r"\b(PATH|PATHNAME|PREFIX)\b", "path"),
    (r"\b(URL|URI)\b", "url"),
    (r"\b(PORT)\b", "port"),
    (r"\b(REGEX|REGEXP|ERE|PATTERN|PATTERNS|EXPRESSION)\b", "regexp"),
    (r"\b(NUM|N|NUMBER|COUNT|SIZE|LEN|LENGTH|WIDTH|BYTES|BLOCKS|LINES|LEVEL|DEPTH|JOBS)\b", "number"),
    (r"\b(SECONDS|SEC|TIME|TIMEOUT|DATE|EPOCH)\b", "time"),
    (r"\b(SEPARATOR|CHAR|CHARACTER|STRING|TEXT|FORMAT|NAME|LABEL)\b", "text"),
    (r"\b(DEVICE|DEV)\b", "device"),
    (r"\b(MODE|WHEN|WORD|ACTION|TYPE|KIND|STYLE|LIST|SHELL|PROGRAM|COMMAND|ENCODING)\b", "text"),
]

KIND_BY_LABEL_WORD = [
    ("output", "file"), ("directory", "dir"), ("dir", "dir"), ("file", "file"),
    ("color", "enum"), ("sort", "text"), ("pattern", "regexp"), ("regexp", "regexp"),
    ("size", "number"), ("count", "number"), ("number", "number"), ("level", "number"),
    ("time", "time"), ("timeout", "time"), ("path", "path"), ("port", "port"),
]

KEBAB = re.compile(r"^[a-z0-9]+(?:-[a-z0-9]+)*$")


def long_label(form: str) -> str:
    name = form.lstrip("-").lower().replace("_", "-")
    name = re.sub(r"[^a-z0-9-]+", "-", name).strip("-")
    name = re.sub(r"-{2,}", "-", name)
    if form in LABEL_OVERRIDES:
        return LABEL_OVERRIDES[form]
    return name or "option"


def label_for(forms: list[dict]) -> tuple[str, str]:
    """Return (label, basis). basis: form | override | short-placeholder."""
    longs = [f["form"] for f in forms if f["style"] == "long" and "=" not in f["form"]]
    if longs:
        f = longs[0]
        lab = long_label(f)
        return lab, ("override" if f in LABEL_OVERRIDES else "form")
    f = forms[0]["form"]
    if f in LABEL_OVERRIDES:
        return LABEL_OVERRIDES[f], "override"
    return "short-" + re.sub(r"[^a-z0-9]", "", f.lstrip("-").lower()), "short-placeholder"


def dedupe_label(label: str, used: set[str]) -> str:
    base = label
    k = 1
    while label in used:
        k += 1
        label = f"{base}-{k}"
    used.add(label)
    return label


def kind_for(value_name: str | None, label: str, enum_values: list[str] | None = None) -> str:
    if enum_values:
        return "enum"
    if value_name:
        vn = value_name.upper().strip("<>[]")
        for rx, kind in KIND_BY_NAME:
            if re.search(rx, vn):
                return kind
        if vn.startswith("-"):
            return "other"
    for word, kind in KIND_BY_LABEL_WORD:
        if word in label:
            return kind
    return "text"
