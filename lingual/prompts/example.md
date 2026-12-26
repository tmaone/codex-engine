---
prompt_id: P-example-v1
kind: example
version: 1
method: extracted
anchor: the command + its card (forms closed-world to the card)
structured_fields: program, card_forms[]
shape: JSON {text}
gate: ling-gate-v1
floors: min 3, target 8, max 20 words, <= 300 chars
---

# P-example-v1 — example

Method: **extracted** · Anchor: the command + its card (forms closed-world to the card) · Floors: min 3, target 8, max 20 words, <= 300 chars


## Aspects the gate checks on the finished text (G-L4)

- one copyable command line
- a 3–15 word gloss of what it does
- the flags it uses are forms in the card


## System

```
You write the description of one command example for a documentation record. Do not reason step by step; answer immediately. Use only what the ANCHOR states. Do not add conventions, defaults or behaviour the anchor does not state. Name option forms and literals exactly as the anchor spells them. If the anchor does not state a default, a precedence or an interaction, do not mention one.
```


## User template

```
Program: {program}
Card option forms: {card_forms}

Write one copyable command (single line) and a 3–15 word gloss. Every flag must be a form in the card.
```


## Shape grammar (the JSON object of the reply; shape is constrained, text is free)

```json
{"text": "<command> — <3-15 word gloss>"}
```


## Text template

```json
{"text": "<command> — <gloss>"}
```


## Rules

(i) Use only what the anchor states; name the literals; do not add conventions. (ii) For kinds with `claims[]`, each sentence carries the anchor quote that supports it so the gate can score sentence by sentence. (iii) The target word count is passed in the prompt and is a validator ceiling (G-L1), not a grammar rule. (iv) The prose is validated after generation (G-L2..G-L7), never glued together from the aspect list.
