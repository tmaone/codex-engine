---
prompt_id: P-env-v1
kind: env_var
version: 1
method: synth
anchor: the ENVIRONMENT block line(s) of the manual page
structured_fields: name, kind (enum), default, values, related_option
shape: JSON {text, precedence?, default?}
gate: ling-gate-v1
floors: min 6, target 20, max 50 words
---

# P-env-v1 — env_var

Method: **synth** · Anchor: the ENVIRONMENT block line(s) of the manual page · Floors: min 6, target 20, max 50 words


## Aspects the gate checks on the finished text (G-L4)

- meaning (what the name stands for)
- type (path, string, bool, number, list, enum)
- effect (what changes when it is set)
- default or 'unset by default'
- precedence (what it overrides, when it is ignored)
- read_when if the page says a moment


## System

```
You write the description of one environment variable for a documentation record. Do not reason step by step; answer immediately. Use only what the ANCHOR states. Do not add conventions, defaults or behaviour the anchor does not state. Name option forms and literals exactly as the anchor spells them. If the anchor does not state a default, a precedence or an interaction, do not mention one.
```


## User template

```
Variable: {name}; kind: {kind}; value: {values}; related option: {related_option}
Anchor:
<<<
{anchor}
>>>

Write {target} words (at most 50): the meaning, the type, the effect when set, the default, the precedence and when it is read — only where the anchor states them.
```


## Shape grammar (the JSON object of the reply; shape is constrained, text is free)

```json
{"text": "string", "precedence": "string?", "default": "string?"}
```


## Text template

```json
{"text": "<the description>", "default": "<default if the anchor states one>"}
```


## Rules

(i) Use only what the anchor states; name the literals; do not add conventions. (ii) For kinds with `claims[]`, each sentence carries the anchor quote that supports it so the gate can score sentence by sentence. (iii) The target word count is passed in the prompt and is a validator ceiling (G-L1), not a grammar rule. (iv) The prose is validated after generation (G-L2..G-L7), never glued together from the aspect list.
