---
prompt_id: P-label-v1
kind: option.label
version: 1
method: normalised
anchor: the option's long form, or the short-label-map entry (labels/short-label-map.json)
structured_fields: forms[], label_basis, existing_labels[]
shape: JSON {label}; a word, kebab-case
gate: ling-gate-v1
floors: min 1, target 1, max 3 words; kebab-case; no short-x placeholder; unique in the card
---

# P-label-v1 — option.label

Method: **normalised** · Anchor: the option's long form, or the short-label-map entry (labels/short-label-map.json) · Floors: min 1, target 1, max 3 words; kebab-case; no short-x placeholder; unique in the card


## Aspects the gate checks on the finished text (G-L4)

- a word, kebab-case, from the document's long form or the short-label-map
- no letter placeholder (short-a, short-x-2)
- unique inside the card


## System

```
You write the description of one option label for a documentation record. Do not reason step by step; answer immediately. Use only what the ANCHOR states. Do not add conventions, defaults or behaviour the anchor does not state. Name option forms and literals exactly as the anchor spells them. If the anchor does not state a default, a precedence or an interaction, do not mention one.
```


## User template

```
Option forms: {forms}
Long form: {long_form}
Labels already in the card: {existing_labels}

Return one kebab-case label of 1–3 words: the documented long word, not a paraphrase and not a short-x placeholder.
```


## Shape grammar (the JSON object of the reply; shape is constrained, text is free)

```json
{"label": "kebab-case-word"}
```


## Text template

```json
{"label": "<kebab-case-word>"}
```


## Rules

(i) Use only what the anchor states; name the literals; do not add conventions. (ii) For kinds with `claims[]`, each sentence carries the anchor quote that supports it so the gate can score sentence by sentence. (iii) The target word count is passed in the prompt and is a validator ceiling (G-L1), not a grammar rule. (iv) The prose is validated after generation (G-L2..G-L7), never glued together from the aspect list.
