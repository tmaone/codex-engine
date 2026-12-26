---
prompt_id: P-edge-v1
kind: graph_edge_type
version: 1
method: authored
anchor: the type table row + one instance edge
structured_fields: id, source_type, target_type, direction, example
shape: JSON {text, example?}
gate: ling-gate-v1
floors: min 4, target 12, max 25 words
---

# P-edge-v1 — graph_edge_type

Method: **authored** · Anchor: the type table row + one instance edge · Floors: min 4, target 12, max 25 words


## Aspects the gate checks on the finished text (G-L4)

- direction (from -> to)
- relation verb (reads, declares, overrides, enumerates)
- cardinality


## System

```
You write the description of one graph edge type for a documentation record. Do not reason step by step; answer immediately. Use only what the ANCHOR states. Do not add conventions, defaults or behaviour the anchor does not state. Name option forms and literals exactly as the anchor spells them. If the anchor does not state a default, a precedence or an interaction, do not mention one.
```


## User template

```
Edge type: {id}
From: {source_type} -> To: {target_type}; direction: {direction}

Write {target} words (at most 25): '<id>: <from> -> <to>, <cardinality>', with the relation verb and the direction explicit.
```


## Shape grammar (the JSON object of the reply; shape is constrained, text is free)

```json
{"text": "string", "example": "one instance edge"}
```


## Text template

```json
{"text": "<the gloss>", "example": "<example edge>"}
```


## Rules

(i) Use only what the anchor states; name the literals; do not add conventions. (ii) For kinds with `claims[]`, each sentence carries the anchor quote that supports it so the gate can score sentence by sentence. (iii) The target word count is passed in the prompt and is a validator ceiling (G-L1), not a grammar rule. (iv) The prose is validated after generation (G-L2..G-L7), never glued together from the aspect list.
