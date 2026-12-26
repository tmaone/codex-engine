---
prompt_id: P-knob-v1
kind: system_knob
version: 1
method: synth
anchor: the man 5 NAME line + paragraph that describes the key, or the T2 enumerator's card record
structured_fields: knob, layer (L0–L7), volatility (enum static|slow|dynamic|volatile), evidence_tier (T1–T6), kind, type, default
shape: JSON {text, layer, volatility}
gate: ling-gate-v1
floors: min 8, target 25, max 60 words
---

# P-knob-v1 — system_knob

Method: **synth** · Anchor: the man 5 NAME line + paragraph that describes the key, or the T2 enumerator's card record · Floors: min 8, target 25, max 60 words


## Aspects the gate checks on the finished text (G-L4)

- meaning: what it is for
- type and units
- layer (L0–L7)
- default
- precedence (first-wins, last-wins, ordered)
- how it is enumerated (the T2 command)
- volatility class


## System

```
You write the description of one system configuration file, environment variable or kernel knob for a documentation record. Do not reason step by step; answer immediately. Use only what the ANCHOR states. Do not add conventions, defaults or behaviour the anchor does not state. Name option forms and literals exactly as the anchor spells them. If the anchor does not state a default, a precedence or an interaction, do not mention one.
```


## User template

```
Knob: {knob} ({kind}); layer: {layer}; volatility: {volatility}; evidence tier: {evidence_tier}
Anchor (verbatim from the manual page):
<<<
{anchor}
>>>

Write {target} words (at most 60) saying what the knob is for, its type or units, its layer, the default and how it is read. Return layer and volatility in the JSON. No lists, no markdown.
```


## Shape grammar (the JSON object of the reply; shape is constrained, text is free)

```json
{"text": "string", "layer": "L0…L7", "volatility": "static | slow | dynamic | volatile"}
```


## Text template

```json
{"text": "<the description>", "layer": "<L0-L7>", "volatility": "<static|slow|dynamic|volatile>"}
```


## Rules

(i) Use only what the anchor states; name the literals; do not add conventions. (ii) For kinds with `claims[]`, each sentence carries the anchor quote that supports it so the gate can score sentence by sentence. (iii) The target word count is passed in the prompt and is a validator ceiling (G-L1), not a grammar rule. (iv) The prose is validated after generation (G-L2..G-L7), never glued together from the aspect list.
