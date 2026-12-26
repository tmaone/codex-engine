---
prompt_id: P-cfg-v1
kind: config_path
version: 1
method: synth
anchor: the FILES block line(s) of the manual page
structured_fields: path, role (enum), access (enum), format
shape: JSON {text, format?}
gate: ling-gate-v1
floors: min 5, target 15, max 50 words
---

# P-cfg-v1 — config_path

Method: **synth** · Anchor: the FILES block line(s) of the manual page · Floors: min 5, target 15, max 50 words


## Aspects the gate checks on the finished text (G-L4)

- what is read from it (which keys or lines)
- format (one per line, key=value, plist, table)
- role (config, state, cache, data) and access (read, write)
- precedence (who overrides whom)
- default / created-if-missing


## System

```
You write the description of one configuration file for a documentation record. Do not reason step by step; answer immediately. Use only what the ANCHOR states. Do not add conventions, defaults or behaviour the anchor does not state. Name option forms and literals exactly as the anchor spells them. If the anchor does not state a default, a precedence or an interaction, do not mention one.
```


## User template

```
Path: {path}; role: {role}; access: {access}; format: {format}
Anchor:
<<<
{anchor}
>>>

Write {target} words (at most 50): what is read from the file, its format, its role and access, the precedence and the default — only where the anchor states them.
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

(i) Use only what the anchor states; name the literals; do not add conventions. (ii) For kinds with `claims[]`, each sentence carries the anchor quote that supports it so the gate can score sentence by sentence. (iii) The target word count is passed in the prompt and is a validator ceiling (G-L1), not a grammar rule. (iv) The prose is validated after generation (G-L2..G-L7), never glued together from the aspect list.
