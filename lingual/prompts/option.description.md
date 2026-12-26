---
prompt_id: P-desc-opt-v1
kind: option.description
version: 1
method: synth
anchor: the option's quote span (man page or help output), extended past a bare tag line
structured_fields: forms, setting, arity, value_kind, default
shape: JSON {text, claims[]}
gate: ling-gate-v1
floors: min 6, target 14, max 40 words
---

# P-desc-opt-v1 — option.description

Method: **synth** · Anchor: the option's quote span (man page or help output), extended past a bare tag line · Floors: min 6, target 14, max 40 words


## Aspects the gate checks on the finished text (G-L4)

- action verb first (what the option does)
- value kind + constraint when the option takes a value (a number, one of …)
- default if the anchor states one (default, by default, unless)
- interaction or restriction if the anchor states one (implies, overrides, ignored, cannot be used with)


## System

```
You write the description of one command-line option for a documentation record. Do not reason step by step; answer immediately. Use only what the ANCHOR states. Do not add conventions, defaults or behaviour the anchor does not state. Name option forms and literals exactly as the anchor spells them. If the anchor does not state a default, a precedence or an interaction, do not mention one.
```


## User template

```
Option forms: {forms}
Setting: {setting}; arity: {arity}; value: {value_kind}; default: {default}
Anchor (verbatim from the manual):
<<<
{anchor}
>>>

Write {target} words (at most {max}) describing what the option does: start with a verb, state the value kind if it takes a value, the default if the anchor states one, and any interaction the anchor states. No lists, no markdown.
{"text": "<the description>", "claims": [{"sentence": "<one sentence of the text>", "quote": "<the words of the anchor that support it>"}]}
```


## Shape grammar (the JSON object of the reply; shape is constrained, text is free)

```json
{"text": "<the description>", "claims": [{"sentence": "<one sentence of the text>", "quote": "<the words of the anchor that support it>"}]}
```


## Text template

```json
{"text": "<the description>", "claims": [{"sentence": "<one sentence of the text>", "quote": "<the words of the anchor that support it>"}]}
```


## Rules

(i) Use only what the anchor states; name the literals; do not add conventions. (ii) For kinds with `claims[]`, each sentence carries the anchor quote that supports it so the gate can score sentence by sentence. (iii) The target word count is passed in the prompt and is a validator ceiling (G-L1), not a grammar rule. (iv) The prose is validated after generation (G-L2..G-L7), never glued together from the aspect list.
