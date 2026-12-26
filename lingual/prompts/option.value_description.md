---
prompt_id: P-desc-val-v1
kind: option.value_description
version: 1
method: synth
anchor: the value's quote span + the option's span
structured_fields: kind (11-kind enum), arity, enum_values[], option_description
shape: JSON {text}
gate: ling-gate-v1
floors: min 4, target 10, max 30 words
---

# P-desc-val-v1 — option.value_description

Method: **synth** · Anchor: the value's quote span + the option's span · Floors: min 4, target 10, max 30 words


## Aspects the gate checks on the finished text (G-L4)

- the kind (path, number, enum, regexp, time …)
- units or range
- the closed set when enum
- how it is written (separator, quoting)
- differs from the option's own text


## System

```
You write the description of one option value for a documentation record. Do not reason step by step; answer immediately. Use only what the ANCHOR states. Do not add conventions, defaults or behaviour the anchor does not state. Name option forms and literals exactly as the anchor spells them. If the anchor does not state a default, a precedence or an interaction, do not mention one.
```


## User template

```
Option forms: {forms}
Value kind: {kind}; arity: {arity}; enum members: {enum_values}
Option text: {option_description}
Anchor:
<<<
{anchor}
>>>

Write {target} words (at most 30) a reader can use to write the value: the kind, the units or range, the enum members, the syntax. Do not repeat the option text.
```


## Shape grammar (the JSON object of the reply; shape is constrained, text is free)

```json
{"text": "string"}
```


## Text template

```json
{"text": "<the description>"}
```


## Rules

(i) Use only what the anchor states; name the literals; do not add conventions. (ii) For kinds with `claims[]`, each sentence carries the anchor quote that supports it so the gate can score sentence by sentence. (iii) The target word count is passed in the prompt and is a validator ceiling (G-L1), not a grammar rule. (iv) The prose is validated after generation (G-L2..G-L7), never glued together from the aspect list.
