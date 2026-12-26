---
prompt_id: P-node-v1
kind: graph_node_type
version: 1
method: authored
anchor: the type table row + one instance id
structured_fields: id, fields, example_id
shape: JSON {text, example?}
gate: ling-gate-v1
floors: min 3, target 8, max 15 words
---

# P-node-v1 — graph_node_type

Method: **authored** · Anchor: the type table row + one instance id · Floors: min 3, target 8, max 15 words


## Aspects the gate checks on the finished text (G-L4)

- category (does what)
- what it denotes
- one example id


## System

```
You write the description of one graph node type for a documentation record. Do not reason step by step; answer immediately. Use only what the ANCHOR states. Do not add conventions, defaults or behaviour the anchor does not state. Name option forms and literals exactly as the anchor spells them. If the anchor does not state a default, a precedence or an interaction, do not mention one.
```


## User template

```
Node type: {id}
Fields: {fields}
One instance: {example_id}

Write {target} words (at most 15): a category, what a node of this type denotes, and name the example id.
```


## Shape grammar (the JSON object of the reply; shape is constrained, text is free)

```json
{"text": "string", "example": "one concrete instance id"}
```


## Text template

```json
{"text": "<the gloss>", "example": "<example id>"}
```


## Rules

(i) Use only what the anchor states; name the literals; do not add conventions. (ii) For kinds with `claims[]`, each sentence carries the anchor quote that supports it so the gate can score sentence by sentence. (iii) The target word count is passed in the prompt and is a validator ceiling (G-L1), not a grammar rule. (iv) The prose is validated after generation (G-L2..G-L7), never glued together from the aspect list.
