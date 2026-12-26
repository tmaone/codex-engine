---
prompt_id: P-usage-v1
kind: card.usage
version: 1
method: extracted
anchor: the SYNOPSIS section lines
structured_fields: program, synopsis_lines[]
shape: JSON {invocations: [argv string]}
gate: ling-gate-v1
floors: 1–3 invocations, min 1 word, max 30 words each
---

# P-usage-v1 — card.usage

Method: **extracted** · Anchor: the SYNOPSIS section lines · Floors: 1–3 invocations, min 1 word, max 30 words each


## Aspects the gate checks on the finished text (G-L4)

- the standard invocation
- the -h / --help or --version form when documented
- one argument-bearing form when the program takes options with arguments


## System

```
You write the description of one program invocation from its SYNOPSIS section (extracted, never invented) for a documentation record. Do not reason step by step; answer immediately. Use only what the ANCHOR states. Do not add conventions, defaults or behaviour the anchor does not state. Name option forms and literals exactly as the anchor spells them. If the anchor does not state a default, a precedence or an interaction, do not mention one.
```


## User template

```
Program: {program}
SYNOPSIS lines:
<<<
{synopsis}
>>>

Return 1 to 3 invocations in POSIX notation ([ ] optional, | choice, … repeat). Every token must occur in the SYNOPSIS lines; no invented operand.
```


## Shape grammar (the JSON object of the reply; shape is constrained, text is free)

```json
{"invocations": ["<argv string>", "…"]}
```


## Text template

```json
{"invocations": ["<argv string>"]}
```


## Rules

(i) Use only what the anchor states; name the literals; do not add conventions. (ii) For kinds with `claims[]`, each sentence carries the anchor quote that supports it so the gate can score sentence by sentence. (iii) The target word count is passed in the prompt and is a validator ceiling (G-L1), not a grammar rule. (iv) The prose is validated after generation (G-L2..G-L7), never glued together from the aspect list.
