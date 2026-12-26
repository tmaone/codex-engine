---
prompt_id: P-err-v1
kind: error_class
version: 1
method: authored
anchor: the program's error text
structured_fields: error_id, program, class
shape: JSON {text}
gate: ling-gate-v1
floors: min 4, target 12, max 30 words
---

# P-err-v1 — error_class

Method: **authored** · Anchor: the program's error text · Floors: min 4, target 12, max 30 words


## Aspects the gate checks on the finished text (G-L4)

- when it is raised
- what it means
- the remedy
- exit-code mapping when known


## System

```
You write the description of one error class for a documentation record. Do not reason step by step; answer immediately. Use only what the ANCHOR states. Do not add conventions, defaults or behaviour the anchor does not state. Name option forms and literals exactly as the anchor spells them. If the anchor does not state a default, a precedence or an interaction, do not mention one.
```


## User template

```
Error: {error_id} (program {program})
Anchor:
<<<
{anchor}
>>>

Write {target} words (at most 30): when the error is raised, what it means, what to do next and the exit code.
```


## Shape grammar (the JSON object of the reply; shape is constrained, text is free)

```json
{"text": "string"}
```


## Text template

```json
{"text": "<the gloss>"}
```


## Rules

(i) Use only what the anchor states; name the literals; do not add conventions. (ii) For kinds with `claims[]`, each sentence carries the anchor quote that supports it so the gate can score sentence by sentence. (iii) The target word count is passed in the prompt and is a validator ceiling (G-L1), not a grammar rule. (iv) The prose is validated after generation (G-L2..G-L7), never glued together from the aspect list.
