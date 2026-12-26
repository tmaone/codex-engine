---
prompt_id: P-intent-v1
kind: intent_class
version: 1
method: authored
anchor: the intent table row + one canonical utterance
structured_fields: id, action_class, program_family, utterance
shape: JSON {text, example?}
gate: ling-gate-v1
floors: min 3, target 10, max 20 words
---

# P-intent-v1 — intent_class

Method: **authored** · Anchor: the intent table row + one canonical utterance · Floors: min 3, target 10, max 20 words


## Aspects the gate checks on the finished text (G-L4)

- user goal
- action class (list/read/write/search/transform/connect)
- expected program family
- one utterance


## System

```
You write the description of one runtime intent class for a documentation record. Do not reason step by step; answer immediately. Use only what the ANCHOR states. Do not add conventions, defaults or behaviour the anchor does not state. Name option forms and literals exactly as the anchor spells them. If the anchor does not state a default, a precedence or an interaction, do not mention one.
```


## User template

```
Class: {id}; action class: {action_class}; program family: {program_family}; utterance: {utterance}

Write {target} words (at most 20): the user goal, the action class, the program family and one quoted utterance.
```


## Shape grammar (the JSON object of the reply; shape is constrained, text is free)

```json
{"text": "string", "example": "one utterance"}
```


## Text template

```json
{"text": "<the gloss>", "example": "<one utterance>"}
```


## Rules

(i) Use only what the anchor states; name the literals; do not add conventions. (ii) For kinds with `claims[]`, each sentence carries the anchor quote that supports it so the gate can score sentence by sentence. (iii) The target word count is passed in the prompt and is a validator ceiling (G-L1), not a grammar rule. (iv) The prose is validated after generation (G-L2..G-L7), never glued together from the aspect list.
