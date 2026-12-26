---
prompt_id: P-verb-v1
kind: query_verb
version: 1
method: authored
anchor: the query catalogue row (protocol 24 §5)
structured_fields: id, params[], returns
shape: JSON {text, example?}
gate: ling-gate-v1
floors: min 5, target 12, max 30 words
---

# P-verb-v1 — query_verb

Method: **authored** · Anchor: the query catalogue row (protocol 24 §5) · Floors: min 5, target 12, max 30 words


## Aspects the gate checks on the finished text (G-L4)

- what it returns (one row shape)
- inputs with their kinds
- scope (single card, family, whole corpus)


## System

```
You write the description of one graph query verb for a documentation record. Do not reason step by step; answer immediately. Use only what the ANCHOR states. Do not add conventions, defaults or behaviour the anchor does not state. Name option forms and literals exactly as the anchor spells them. If the anchor does not state a default, a precedence or an interaction, do not mention one.
```


## User template

```
Verb: {id}
Parameters: {params}
Returns: {returns}

Write {target} words (at most 30): the return row, the typed inputs and the scope. Name the node and edge types it traverses.
```


## Shape grammar (the JSON object of the reply; shape is constrained, text is free)

```json
{"text": "string", "example": "one call"}
```


## Text template

```json
{"text": "<the gloss>", "example": "<one call>"}
```


## Rules

(i) Use only what the anchor states; name the literals; do not add conventions. (ii) For kinds with `claims[]`, each sentence carries the anchor quote that supports it so the gate can score sentence by sentence. (iii) The target word count is passed in the prompt and is a validator ceiling (G-L1), not a grammar rule. (iv) The prose is validated after generation (G-L2..G-L7), never glued together from the aspect list.
