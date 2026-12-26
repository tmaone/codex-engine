---
prompt_id: P-env-v2
kind: env_var
version: 2
method: synth
supersedes: P-env-v1
anchor: the ENVIRONMENT block of the manual page — the NAME line, the variable's tag and its whole paragraph (anchors.field_block_anchor)
structured_fields: name, kind (enum string|path|bool|number|list|enum), default (else n/a), values (else n/a), related_option (else n/a)
shape: JSON {text, precedence?, default?}
gate: ling-gate-v1.2
floors: min 6, target 20, max 50 words
change: (2-R69) v1 listed the aspects as prose ("the meaning, the type, the effect when set, the default, the precedence
  and when it is read") and let the models answer the checklist ("Type: string. Value: n/a. The anchor does not state
  the default …"), which cost G-L2 and G-L6 (`default: n/a`). v2 asks for the meaning and what it controls, says the
  kind of value it holds (a string, a path, a number — from the record's `kind`), and then only what the anchor
  states; nothing about what the anchor leaves out.
---

# P-env-v2 — env_var

Method: **synth** · Anchor: the ENVIRONMENT block of the manual page (NAME line + tag + paragraph) · Floors: min 6, target 20, max 50 words


## Aspects the gate checks on the finished text (G-L4)

- meaning (what the name stands for)
- type: a type word (string, path, number, bool, list) or a non-string `kind` field
- effect (what changes when it is set)
- default: only where the anchor or `fields.default` carries one (P4)
- precedence: only where the anchor states one
- read_when if the page says a moment


## System

```
You write the description of one environment variable for a documentation record. Do not reason step by step; answer immediately. Use only what the ANCHOR states. Do not add conventions, defaults or behaviour the anchor does not state. The kind, values and related option given to you are record fields: do not echo them as labels ("Type: …", "Value: …"), and never write sentences about what the anchor does not state (no "default: n/a", "precedence: not stated"). Name option forms and literals exactly as the anchor spells them. Write plain sentences, no lists, no markdown.
```


## User template

```
Variable: {name}; kind: {kind}; values: {values}; related option: {related_option}
Anchor (verbatim from the manual page):
<<<
{anchor}
>>>

Write {target} words (at most 50): what the variable means and what it controls or selects, what kind of value it holds (a string, a path, a number — from the kind above), and then only what the anchor states about the values it takes, its default, precedence and when it is read. Leave out everything the anchor does not state.
```


## Shape grammar (the JSON object of the reply; shape is constrained, text is free)

```json
{"text": "string", "precedence": "string?", "default": "string?"}
```


## Text template

```json
{"text": "<the description>", "default": "<default if the anchor states one>", "precedence": "<precedence if the anchor states one>"}
```


## Rules

(i) Use only what the anchor states; name the literals; do not add conventions. (ii) For kinds with `claims[]`, each sentence carries the anchor quote that supports it so the gate can score sentence by sentence. (iii) The target word count is passed in the prompt and is a validator ceiling (G-L1), not a grammar rule. (iv) The prose is validated after generation (G-L2..G-L7), never glued together from the aspect list. (v) The structured fields are returned in the JSON only where the anchor states them.
