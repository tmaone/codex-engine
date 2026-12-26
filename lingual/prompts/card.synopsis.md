---
prompt_id: P-syn-v1
kind: card.synopsis
version: 1
method: extractive
anchor: the NAME line and the first DESCRIPTION sentence of the page
structured_fields: program, name_line
shape: JSON {text}
gate: ling-gate-v1
floors: min 4, target 14, max 40 words
---

# P-syn-v1 — card.synopsis

Method: **extractive** · Anchor: the NAME line and the first DESCRIPTION sentence of the page · Floors: min 4, target 14, max 40 words


## Aspects the gate checks on the finished text (G-L4)

- what it does (one sentence)
- what it operates on (the operand class)
- no option list


## System

```
You write the description of one program from its NAME line (extractive: select and trim, never paraphrase) for a documentation record. Do not reason step by step; answer immediately. Use only what the ANCHOR states. Do not add conventions, defaults or behaviour the anchor does not state. Name option forms and literals exactly as the anchor spells them. If the anchor does not state a default, a precedence or an interaction, do not mention one.
```


## User template

```
Program: {program}
NAME line: {name_line}

Write one sentence of {target} words (at most 40) from the NAME line / first DESCRIPTION sentence: what it does and what it operates on. No option list.
```


## Shape grammar (the JSON object of the reply; shape is constrained, text is free)

```json
{"text": "string (one sentence, <= 40 words)"}
```


## Text template

```json
{"text": "<one sentence>"}
```


## Rules

(i) Use only what the anchor states; name the literals; do not add conventions. (ii) For kinds with `claims[]`, each sentence carries the anchor quote that supports it so the gate can score sentence by sentence. (iii) The target word count is passed in the prompt and is a validator ceiling (G-L1), not a grammar rule. (iv) The prose is validated after generation (G-L2..G-L7), never glued together from the aspect list.
