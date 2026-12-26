---
prompt_id: P-env-v3
kind: env_var
version: 3
method: synth
supersedes: P-env-v2
anchor: the context plan ctxplan-v1/env_var — main block = the ENVIRONMENT block of the manual page (NAME line, tag, paragraph) + additional blocks (the program NAME line, the related option, sibling variable names, FILES)
structured_fields: name, kind (enum string|path|bool|number|list|enum), default (else n/a), values (else n/a), related_option (else n/a)
shape: JSON {text, precedence?, default?}
gate: ling-gate-v1.2
floors: min 6, target 20, max 50 words
change: (2-R71) the single ENVIRONMENT block is the main block of ctxplan-v1/env_var; the program NAME line, the related option's text and the sibling variable names are additional evidence blocks assembled per plan (protocol 26 §4b/§4d). Aspects, shape and floors as P-env-v2.
---

# P-env-v3 — env_var

Method: **synth** · Anchor: ctxplan-v1/env_var · Floors: min 6, target 20, max 50 words


## Aspects the gate checks on the finished text (G-L4)

- meaning (what the name stands for)
- type: a type word (string, path, number, bool, list) or a non-string `kind` field
- effect (what changes when it is set)
- default: only where the anchor or `fields.default` carries one (P4)
- precedence: only where the anchor states one
- read_when if the page says a moment


## System

```
You write the description of one environment variable for a documentation record. Do not reason step by step; answer immediately. The context is given as labelled blocks: the main block is the variable's own entry from the manual; the additional blocks are named evidence (the program line, a related option). Use only what the blocks state; a block label is not text. The kind, values and related option given to you are record fields: do not echo them as labels ("Type: …", "Value: …"), and never write sentences about what the blocks do not state (no "default: n/a", "precedence: not stated"). Name option forms and literals exactly as the blocks spell them. Write plain sentences, no lists, no markdown.
```


## User template

```
Variable: {name}; kind: {kind}; values: {values}; related option: {related_option}
Context blocks (main block first, then additional blocks):
<<<
{context}
>>>

Write {target} words (at most 50): what the variable means and what it controls or selects, what kind of value it holds (a string, a path, a number — from the kind above), and then only what the blocks state about the values it takes, its default, precedence and when it is read. Leave out everything the blocks do not state.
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
