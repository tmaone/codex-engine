---
prompt_id: P-desc-card-v1
kind: card.description
version: 1
method: synth
anchor: the full document window (first 12,000 characters of the rendered page, DESCRIPTION first) + the selected sentences
structured_fields: name, family, n_options, available_words
shape: JSON {text}; ids and booleans in JSON; text free
gate: ling-gate-v1
floors: min 40, target clamp(round100(available_words), 400, 1000) when available_words >= 400 else short_of_target, max 1000 words
---

# P-desc-card-v1 — card.description

Method: **synth** · Anchor: the full document window (first 12,000 characters of the rendered page, DESCRIPTION first) + the selected sentences · Floors: min 40, target clamp(round100(available_words), 400, 1000) when available_words >= 400 else short_of_target, max 1000 words


## Aspects the gate checks on the finished text (G-L4)

- purpose: the first sentence says what the program does
- mechanism / scope: how it works or what it operates on
- named options: the option forms a reader will use (>= 3 literals when the page has them)
- inputs and outputs: what it reads, what it writes
- caveats / defaults: only where the page states one


## System

```
You write the description of one program from its manual page for a documentation record. Do not reason step by step; answer immediately. Use only what the ANCHOR states. Do not add conventions, defaults or behaviour the anchor does not state. Name option forms and literals exactly as the anchor spells them. If the anchor does not state a default, a precedence or an interaction, do not mention one.
```


## User template

```
Program: {name}
Family: {family}; options in the card: {n_options}; available words: {available_words}
Document (first 12,000 characters):
<<<
{document}
>>>

Write about {target} words (at least {min}, at most {max}) describing the program: purpose first, then the mechanism and scope, the named options that matter, inputs and outputs, and any caveat the document states. No lists, no markdown, no heading.
```


## Shape grammar (the JSON object of the reply; shape is constrained, text is free)

```json
{"text": "string (the description)"}
```


## Text template

```json
{"text": "<the description>"}
```


## Rules

(i) Use only what the anchor states; name the literals; do not add conventions. (ii) For kinds with `claims[]`, each sentence carries the anchor quote that supports it so the gate can score sentence by sentence. (iii) The target word count is passed in the prompt and is a validator ceiling (G-L1), not a grammar rule. (iv) The prose is validated after generation (G-L2..G-L7), never glued together from the aspect list.
