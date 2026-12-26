# lingual/prompts — the anchored-prompt family (protocol 26 §4)

One prompt per kind (`P-<kind>-v1`), each with an anchor, the structured fields passed in, a shape grammar (JSON) for the structural part and a text template. The family is closed: a new lingual kind adds a prompt file and a floor row (`lingual/floors.json`), never a free-form prompt at build time.

| prompt | kind | method | shape | floors |
|---|---|---|---|---|
| `P-desc-card-v1` (`card.description.md`) | `card.description` | synth | `JSON {text}; ids and booleans in JSON; text free` | min 40, target clamp(round100(available_words), 400, 1000) when available_words >= 400 else short_of_target, max 1000 words |
| `P-syn-v1` (`card.synopsis.md`) | `card.synopsis` | extractive | `JSON {text}` | min 4, target 14, max 40 words |
| `P-usage-v1` (`card.usage.md`) | `card.usage` | extracted | `JSON {invocations: [argv string]}` | 1–3 invocations, min 1 word, max 30 words each |
| `P-outcome-v1` (`card.outcome.md`) | `card.outcome` | synth | `JSON {text, effects: [{kind}]}; effect kind in the protocol 23 enum (stdout | file-write | state-change | none)` | min 8, target 20, max 60 words |
| `P-label-v1` (`option.label.md`) | `option.label` | normalised | `JSON {label}; a word, kebab-case` | min 1, target 1, max 3 words; kebab-case; no short-x placeholder; unique in the card |
| `P-desc-opt-v1` (`option.description.md`) | `option.description` | synth | `JSON {text, claims[]}` | min 6, target 14, max 40 words |
| `P-desc-val-v1` (`option.value_description.md`) | `option.value_description` | synth | `JSON {text}` | min 4, target 10, max 30 words |
| `P-env-v1` (`env_var.md`) | `env_var` | synth | `JSON {text, precedence?, default?}` | min 6, target 20, max 50 words |
| `P-env-v2` (`env_var.v2.md`) | `env_var` | synth | `JSON {text, precedence?, default?}` | min 6, target 20, max 50 words; 2-R69 — block anchor, no checklist echo, fields in the JSON |
| `P-cfg-v1` (`config_path.md`) | `config_path` | synth | `JSON {text, format?}` | min 5, target 15, max 50 words |
| `P-cfg-v2` (`config_path.v2.md`) | `config_path` | synth | `JSON {text, format?}` | min 5, target 15, max 50 words; 2-R69 — block anchor, no checklist echo, fields in the JSON |
| `P-node-v1` (`graph_node_type.md`) | `graph_node_type` | authored | `JSON {text, example?}` | min 3, target 8, max 15 words |
| `P-edge-v1` (`graph_edge_type.md`) | `graph_edge_type` | authored | `JSON {text, example?}` | min 4, target 12, max 25 words |
| `P-verb-v1` (`query_verb.md`) | `query_verb` | authored | `JSON {text, example?}` | min 5, target 12, max 30 words |
| `P-intent-v1` (`intent_class.md`) | `intent_class` | authored | `JSON {text, example?}` | min 3, target 10, max 20 words |
| `P-knob-v1` (`system_knob.md`) | `system_knob` | synth | `JSON {text, layer, volatility}` | min 8, target 25, max 60 words |
| `P-knob-v2` (`system_knob.v2.md`) | `system_knob` | synth | `JSON {text, layer, volatility}` | min 8, target 25, max 60 words; 2-R69 — declared layer/volatility returned in the JSON, no checklist echo, "say Y here" is not a default |
| `P-err-v1` (`error_class.md`) | `error_class` | authored | `JSON {text}` | min 4, target 12, max 30 words |
| `P-example-v1` (`example.md`) | `example` | extracted | `JSON {text}` | min 3, target 8, max 20 words, <= 300 chars |
| `P-lex-v1` (`lexicon_term.md`) | `lexicon_term` | authored | `JSON {text}` | min 1, target 3, max 5 words (+ definition <= 25 words) |

Method: `synth` = a model writes the text from the anchor; `extractive` / `extracted` / `normalised` = deterministic selection or normalisation of the anchor (no model); `authored` = written by hand and reviewed. All kinds pass the same gate (ling-gate-v1, `lingual/gate.py`).


The v1 prompts used in the 2-R44 pilot (`probes/lingual/vendor.py`) are a subset of these: P-desc-opt, P-knob, P-desc-card. `P-knob-v1` here returns `layer` and `volatility` in the JSON as §4 requires; the pilot prompt did not, which is why the pilot's 49 knob assets carry `layer: null` and fail G-L4.

