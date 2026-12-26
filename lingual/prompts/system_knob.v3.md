---
prompt_id: P-knob-v3
kind: system_knob
version: 3
method: synth
supersedes: P-knob-v2
anchor: the context plan ctxplan-v1/system_knob — main block = the T7 record (description + type/default/summary lines) + additional blocks (the has_field spec: kconfig prompt/defaults, sysctl namespace/doc_path, nix location; an example claim; the enumerator card's options)
structured_fields: knob, kind, layer (L0–L7, declared per protocol 25 §2), volatility (enum static|slow|dynamic|volatile, declared per protocol 25 §3.3), evidence_tier (T1–T7), type, default (scalar, else n/a), enumerator
shape: JSON {text, layer, volatility}
gate: ling-gate-v1.2
floors: min 8, target 25, max 60 words
change: (2-R71) the T7 record is the main block of ctxplan-v1/system_knob; the has_field spec (prompt/defaults/namespace/location), an example claim and the enumerator tool's option names are additional evidence blocks assembled per plan (protocol 26 §4b/§4d). Aspects, shape and floors as P-knob-v2, including the "say Y here is not a default" rule.
---

# P-knob-v3 — system_knob

Method: **synth** · Anchor: ctxplan-v1/system_knob · Floors: min 8, target 25, max 60 words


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
You write the description of one kernel or system configuration knob for a documentation record. Do not reason step by step; answer immediately. The context is given as labelled blocks: the main block is the knob's own record (description and its declared lines); the additional blocks are named evidence (a prompt or namespace spec, an example, the enumerator tool's options). Use only what the blocks state; a block label is not text. A build instruction in the context ("say Y here", "choose M here") is not a default value: never write a default unless a block states one explicitly. The layer, volatility, kind and evidence tier given to you are carried as record fields — do not restate them in the text, and never write sentences about what the blocks do not state (no "n/a", "not stated" or "unknown"). Name option forms and literals exactly as the blocks spell them. Write plain sentences, no lists, no markdown.
```


## User template

```
Knob: {knob} ({kind}); declared layer: {layer}; declared volatility: {volatility}; evidence tier: {evidence_tier}
Context blocks (main block first, then additional blocks):
<<<
{context}
>>>

Write {target} words (at most 60) saying what the knob is for and what the blocks state about its type or units and how it is read or set. Mention a default only if a block states one explicitly. Return the declared layer and volatility in the JSON fields, not in the text.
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

(i) Use only what the anchor states; name the literals; do not add conventions. (ii) For kinds with `claims[]`, each sentence carries the anchor quote that supports it so the gate can score sentence by sentence. (iii) The target word count is passed in the prompt and is a validator ceiling, not a grammar rule. (iv) The prose is validated after generation, never glued together from the aspect list. (v) The structured fields are returned in the JSON, not echoed as sentences.
