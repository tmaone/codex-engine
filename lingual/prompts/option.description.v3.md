---
prompt_id: P-desc-opt-v3
kind: option.description
version: 3
method: synth
supersedes: P-desc-opt-v1
anchor: the context plan ctxplan-v1/option.description — main block = the option's quote span (man OPTIONS block or help line) + additional blocks (neighbour tag lines, help line, env/config records tied to the option, completion description)
structured_fields: forms, setting, arity, value_kind, default
shape: JSON {text, claims[]}
gate: ling-gate-v1.2
floors: min 6, target 14, max 40 words
change: (2-R71) the single anchor span is the main block of ctxplan-v1/option.description; additional evidence blocks (neighbour forms, help line, related env/config records, a completion description) are assembled per plan (protocol 26 §4b/§4d).
---

# P-desc-opt-v3 — option.description

Method: **synth** · Anchor: ctxplan-v1/option.description · Floors: min 6, target 14, max 40 words


## Aspects the gate checks on the finished text (G-L4)

- action verb first (what the option does)
- value kind + constraint when the option takes a value (a number, one of …)
- default if the anchor states one (default, by default, unless)
- interaction or restriction if the anchor states one (implies, overrides, ignored, cannot be used with)


## System

```
You write the description of one command-line option for a documentation record. Do not reason step by step; answer immediately. The context is given as labelled blocks: the main block is the option's own text from the manual; the additional blocks are named evidence. Use only what the blocks state; a block label is not text. Do not add conventions, defaults or behaviour the blocks do not state. Name option forms and literals exactly as the blocks spell them. If the blocks do not state a default, a precedence or an interaction, do not mention one.
```


## User template

```
Option forms: {forms}
Setting: {setting}; arity: {arity}; value: {value_kind}; default: {default}
Context blocks (main block first, then additional blocks):
<<<
{context}
>>>

Write {target} words (at most {max}) describing what the option does: start with a verb, state the value kind if it takes a value, the default if the blocks state one, and any interaction the blocks state. No lists, no markdown.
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

(i) Use only what the anchor states; name the literals; do not add conventions. (ii) For kinds with `claims[]`, each sentence carries the anchor quote that supports it so the gate can score sentence by sentence. (iii) The target word count is passed in the prompt and is a validator ceiling, not a grammar rule. (iv) The prose is validated after generation (G-L2..G-L7), never glued together from the aspect list.
