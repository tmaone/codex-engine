---
prompt_id: P-lex-v1
kind: lexicon_term
version: 1
method: authored
anchor: the term's instances (labels, type names, vocabulary)
structured_fields: term, instances[]
shape: JSON {text}
gate: ling-gate-v1
floors: min 1, target 3, max 5 words (+ definition <= 25 words)
---

# P-lex-v1 — lexicon_term

Method: **authored** · Anchor: the term's instances (labels, type names, vocabulary) · Floors: min 1, target 3, max 5 words (+ definition <= 25 words)


## Aspects the gate checks on the finished text (G-L4)

- the term (1–5 words)
- a one-sentence definition of at most 25 words
- one use


## System

```
You write the description of one lexicon term for a documentation record. Do not reason step by step; answer immediately. Use only what the ANCHOR states. Do not add conventions, defaults or behaviour the anchor does not state. Name option forms and literals exactly as the anchor spells them. If the anchor does not state a default, a precedence or an interaction, do not mention one.
```


## User template

```
Term: {term}
Instances: {instances}

Write the term, a one-sentence definition of at most 25 words, and one example use.
```


## Shape grammar (the JSON object of the reply; shape is constrained, text is free)

```json
{"text": "string"}
```


## Text template

```json
{"text": "<the term> — <definition>; e.g. <use>"}
```


## Rules

(i) Use only what the anchor states; name the literals; do not add conventions. (ii) For kinds with `claims[]`, each sentence carries the anchor quote that supports it so the gate can score sentence by sentence. (iii) The target word count is passed in the prompt and is a validator ceiling (G-L1), not a grammar rule. (iv) The prose is validated after generation (G-L2..G-L7), never glued together from the aspect list.
