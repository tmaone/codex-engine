---
prompt_id: P-desc-card-v3
kind: card.description
version: 3
method: synth
supersedes: P-desc-card-v1
anchor: the context plan ctxplan-v1/card.description — main block (NAME + SYNOPSIS + DESCRIPTION head) + additional blocks (OPTIONS span, card options index, ENVIRONMENT, FILES, EXAMPLES, EXIT STATUS, help output when the page is thin, completion descriptions)
structured_fields: name, family, n_options, available_words
shape: JSON {text}; ids and booleans in JSON; text free
gate: ling-gate-v1.1 (≡ v1.2 for anchors ≥ 200 words)
floors: min 40, target clamp(round100(available_words), 400, 1000) when available_words >= 400 else short_of_target, max 1000 words
change: (2-R71) the flat 12,000-character document window is replaced by the ctxplan-v1 card plan (protocol 26 §4b/§4d): the producer reads labelled blocks — a main block that carries the defining evidence (NAME, SYNOPSIS, DESCRIPTION head) and named additional blocks with a role and a char budget. SEE ALSO and package metadata are never fed (runtime auxiliaries). The aspects, the shape and the floors are unchanged.
---

# P-desc-card-v3 — card.description

Method: **synth** · Anchor: the ctxplan-v1/card.description context plan · Floors: min 40, target clamp(round100(available_words), 400, 1000) when available_words >= 400 else short_of_target, max 1000 words


## Aspects the gate checks on the finished text (G-L4)

- purpose: the first sentence says what the program does
- mechanism / scope: how it works or what it operates on
- named options: the option forms a reader will use (>= 3 literals when the page has them)
- inputs and outputs: what it reads, what it writes
- caveats / defaults: only where the page states one


## System

```
You write the description of one program from its manual page for a documentation record. Do not reason step by step; answer immediately. The context is given to you as labelled blocks: the main block is the defining evidence (NAME, SYNOPSIS and the opening of DESCRIPTION); the additional blocks are named evidence (OPTIONS, ENVIRONMENT, FILES, EXAMPLES, EXIT STATUS, the options index, a help output). Use only what the blocks state; a block label is not text. Do not add conventions, defaults or behaviour the blocks do not state. Name option forms and literals exactly as the blocks spell them. If the blocks do not state a default, a precedence or an interaction, do not mention one.
```


## User template

```
Program: {name}
Family: {family}; options in the card: {n_options}; available words: {available_words}
Context blocks (main block first, then additional blocks; each block is labelled):
<<<
{context}
>>>

Write about {target} words (at least {min}, at most {max}) describing the program: purpose first, then the mechanism and scope, the named options that matter, inputs and outputs, and any caveat the blocks state. No lists, no markdown, no heading.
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
