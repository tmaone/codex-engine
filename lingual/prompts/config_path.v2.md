---
prompt_id: P-cfg-v2
kind: config_path
version: 2
method: synth
supersedes: P-cfg-v1
anchor: the FILES block of the manual page — the NAME line, the path's tag and its whole paragraph (anchors.field_block_anchor)
structured_fields: path, role (enum config|state|cache|data|runtime, else n/a), access (enum read|write, else n/a), format (else n/a)
shape: JSON {text, format?}
gate: ling-gate-v1.2
floors: min 5, target 15, max 50 words
change: (2-R69) v1 listed "what is read from the file, its format, its role and access, the precedence and the
  default" and the models wrote the checklist as labels ("Path: /proc; role: config; access: read; format: n/a"),
  which cost G-L2 on every record. v2 asks what the program reads from the path or what the path holds, and then only
  what the anchor states about its line shape, who reads it and when, precedence or defaults; the role/access/format
  fields are returned in the JSON only when the anchor states them.
---

# P-cfg-v2 — config_path

Method: **synth** · Anchor: the FILES block of the manual page (NAME line + tag + paragraph) · Floors: min 5, target 15, max 50 words


## Aspects the gate checks on the finished text (G-L4)

- what is read from it (which keys or lines)
- format: only where the anchor or `fields.format` carries it (P4)
- role / access: from `fields.role` / `fields.access`
- precedence: only where the anchor states one
- default / created-if-missing: only where the anchor or `fields.default` carries one


## System

```
You write the description of one configuration file for a documentation record. Do not reason step by step; answer immediately. Use only what the ANCHOR states. Do not add conventions, defaults or behaviour the anchor does not state. The role, access and format given to you are record fields: do not echo them as labels ("role: config; access: read"), and never write sentences about what the anchor does not state (no "format: n/a", "no precedence stated"). Name option forms and literals exactly as the anchor spells them. Write plain sentences, no lists, no markdown.
```


## User template

```
Path: {path}; role: {role}; access: {access}; format: {format}
Anchor (verbatim from the manual page):
<<<
{anchor}
>>>

Write {target} words (at most 50): what the program reads from this path or what the path holds, and then only what the anchor states about its format or line shape, the keys or lines it contains, who reads it and when, precedence and defaults. Leave out everything the anchor does not state.
```


## Shape grammar (the JSON object of the reply; shape is constrained, text is free)

```json
{"text": "string", "format": "string?"}
```


## Text template

```json
{"text": "<the description>", "format": "<format if the anchor states one>"}
```


## Rules

(i) Use only what the anchor states; name the literals; do not add conventions. (ii) For kinds with `claims[]`, each sentence carries the anchor quote that supports it so the gate can score sentence by sentence. (iii) The target word count is passed in the prompt and is a validator ceiling (G-L1), not a grammar rule. (iv) The prose is validated after generation (G-L2..G-L7), never glued together from the aspect list. (v) The structured fields are returned in the JSON only where the anchor states them.
