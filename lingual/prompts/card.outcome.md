---
prompt_id: P-outcome-v1
kind: card.outcome
version: 1
method: synth
anchor: the EXIT STATUS section and the DESCRIPTION sentences that state the effect
structured_fields: program, exit_codes[], effects[]
shape: JSON {text, effects: [{kind}]}; effect kind in the protocol 23 enum (stdout | file-write | state-change | none)
gate: ling-gate-v1
floors: min 8, target 20, max 60 words
---

# P-outcome-v1 — card.outcome

Method: **synth** · Anchor: the EXIT STATUS section and the DESCRIPTION sentences that state the effect · Floors: min 8, target 20, max 60 words


## Aspects the gate checks on the finished text (G-L4)

- primary effect class
- exit status: the documented codes, or the exact words 'exit status not documented'
- side effects (files touched, network, signal)
- no builder template sentence


## System

```
You write the description of one program's effect and exit behaviour for a documentation record. Do not reason step by step; answer immediately. Use only what the ANCHOR states. Do not add conventions, defaults or behaviour the anchor does not state. Name option forms and literals exactly as the anchor spells them. If the anchor does not state a default, a precedence or an interaction, do not mention one.
```


## User template

```
Program: {program}
Anchor:
<<<
{anchor}
>>>

Write {target} words (at most 60) on what the program changes on disk or in the world, its exit status and its side effects. Do not write the sentence 'Runs and writes its primary output to standard output'.
```


## Shape grammar (the JSON object of the reply; shape is constrained, text is free)

```json
{"text": "string", "effects": [{"kind": "stdout | file-write | state-change | none"}]}
```


## Text template

```json
{"text": "<the outcome>", "effects": [{"kind": "<enum>"}]}
```


## Rules

(i) Use only what the anchor states; name the literals; do not add conventions. (ii) For kinds with `claims[]`, each sentence carries the anchor quote that supports it so the gate can score sentence by sentence. (iii) The target word count is passed in the prompt and is a validator ceiling (G-L1), not a grammar rule. (iv) The prose is validated after generation (G-L2..G-L7), never glued together from the aspect list.
