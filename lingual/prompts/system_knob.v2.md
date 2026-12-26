---
prompt_id: P-knob-v2
kind: system_knob
version: 2
method: synth
supersedes: P-knob-v1
anchor: the man 5 NAME line + paragraph that describes the key, or the T7 record (description + type/default/summary lines)
structured_fields: knob, kind, layer (L0–L7, declared per protocol 25 §2), volatility (enum static|slow|dynamic|volatile, declared per protocol 25 §3.3), evidence_tier (T1–T7), type, default (scalar, else n/a), enumerator
shape: JSON {text, layer, volatility}
gate: ling-gate-v1.2
floors: min 8, target 25, max 60 words
change: (2-R69) the v1 user template asked for "its layer … the default and how it is read" in prose and the models
  wrote the aspect checklist back as sentences ("Type is bool. Layer is L0. Volatility is static. Default is Y."),
  which cost G-L2 (unanchored tokens) and G-L6 (a default the anchor never states; "Say Y here" is a build
  instruction, not a default). v2 asks for the knob's meaning and what the anchor states about its type/units and
  how it is read or set; the declared layer/volatility are returned in the JSON fields, not restated in the text; no
  'n/a'/'not stated' sentences; a plain 'say Y here' is never written as a default.
---

# P-knob-v2 — system_knob

Method: **synth** · Anchor: the man 5 NAME line + paragraph that describes the key, or the T7 record (description + type/default/summary lines) · Floors: min 8, target 25, max 60 words


## Aspects the gate checks on the finished text (G-L4)

- meaning: what it is for
- type and units
- layer: from `fields.layer` (declared per protocol 25 §2); the text need not restate it
- default: only where the anchor or `fields.default` carries one (P4)
- precedence: only where the anchor states one
- how it is enumerated: only where the record carries the enumerator
- volatility: from `fields.volatility` (declared per protocol 25 §3.3); the text need not restate it


## System

```
You write the description of one kernel or system configuration knob for a documentation record. Do not reason step by step; answer immediately. Use only what the ANCHOR states. Do not add conventions, defaults or behaviour the anchor does not state. A build instruction in the anchor ("say Y here", "choose M here") is not a default value: never write a default unless the anchor states one explicitly. The layer, volatility, kind and evidence tier given to you are carried as record fields — do not restate them in the text, and never write sentences about what the anchor does not state (no "n/a", "not stated" or "unknown"). Name option forms and literals exactly as the anchor spells them. Write plain sentences, no lists, no markdown.
```


## User template

```
Knob: {knob} ({kind}); declared layer: {layer}; declared volatility: {volatility}; evidence tier: {evidence_tier}
Anchor (verbatim):
<<<
{anchor}
>>>

Write {target} words (at most 60) saying what the knob is for and what the anchor states about its type or units and how it is read or set. Mention a default only if the anchor states one explicitly. Return the declared layer and volatility in the JSON fields, not in the text.
```


## Shape grammar (the JSON object of the reply; shape is constrained, text is free)

```json
{"text": "string", "layer": "L0…L7", "volatility": "static | slow | dynamic | volatile"}
```


## Text template

```json
{"text": "<the description>", "layer": "<the declared layer>", "volatility": "<the declared volatility>"}
```


## Rules

(i) Use only what the anchor states; name the literals; do not add conventions. (ii) For kinds with `claims[]`, each sentence carries the anchor quote that supports it so the gate can score sentence by sentence. (iii) The target word count is passed in the prompt and is a validator ceiling (G-L1), not a grammar rule. (iv) The prose is validated after generation (G-L2..G-L7), never glued together from the aspect list. (v) The structured fields are returned in the JSON, not echoed as sentences.
