---
prompt_id: P-cfg-v3
kind: config_path
version: 3
method: synth
supersedes: P-cfg-v2
anchor: the context plan ctxplan-v1/config_path — main block = the FILES block of the manual page (NAME line, path tag, paragraph) + additional blocks (the program NAME line, the option that names the path, sibling paths, an env variable that names it)
structured_fields: path, role (enum config|state|cache|data|runtime, else n/a), access (enum read|write, else n/a), format (else n/a)
shape: JSON {text, format?}
gate: ling-gate-v1.2
floors: min 5, target 15, max 50 words
change: (2-R71) the single FILES block is the main block of ctxplan-v1/config_path; the program NAME line, the related option's text, the sibling paths and a naming env record are additional evidence blocks assembled per plan (protocol 26 §4b/§4d). Aspects, shape and floors as P-cfg-v2.
---

# P-cfg-v3 — config_path

Method: **synth** · Anchor: ctxplan-v1/config_path · Floors: min 5, target 15, max 50 words


## Aspects the gate checks on the finished text (G-L4)

- what is read / what the path holds
- format or line shape if the anchor states it
- role / access if the anchor states it (not as labels)
- precedence: only where the anchor states one
- default: only where the anchor or `fields.default` carries one (P4)


## System

```
You write the description of one configuration file path for a documentation record. Do not reason step by step; answer immediately. The context is given as labelled blocks: the main block is the file's own entry from the manual; the additional blocks are named evidence (the program line, an option that names the path). Use only what the blocks state; a block label is not text. The role, access and format given to you are record fields: do not echo them as labels ("Path: …", "role: …"), and never write sentences about what the blocks do not state (no "format: n/a"). Name option forms and literals exactly as the blocks spell them. Write plain sentences, no lists, no markdown.
```


## User template

```
Path: {path}; role: {role}; access: {access}; format: {format}
Context blocks (main block first, then additional blocks):
<<<
{context}
>>>

Write {target} words (at most 50): what the program reads from this path or what the path holds, and then only what the blocks state about its format or line shape, the keys or lines it contains, who reads it and when, precedence and defaults. Leave out everything the blocks do not state.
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
