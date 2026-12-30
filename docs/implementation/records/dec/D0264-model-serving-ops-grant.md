---
id: "D264"
type: "dec"
title: "Model serving over the codex network: `models.serve` grant; MODEL_CAPS/INFER/EMBED/RERANK on the op protocol (DRISL); remote bindings; both-sides audit; `allow_remote_context`; quota max_concurrent"
status: "agreed"
defined_in: "§30.17"
reason: "SR-16"
refs: ['30.17', '37.2', '37.4']
---

The serving op set and the grant; a remote binding target `node.<alias>.models.<class>[.<function>]`; prompt/context leaving the host is audited on the requesting side; the server allows remote context only when its grant says so; offline → local fallback or E_MODEL_UNAVAILABLE.
