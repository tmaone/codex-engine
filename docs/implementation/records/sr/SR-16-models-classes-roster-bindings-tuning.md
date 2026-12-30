---
id: "SR-16"
type: "sr"
title: "Models: classes (models.language, models.coding, models.embedding, models.rerank), the adopted roster and its variants (dynamic quants, MoE/engram offload), enlistment profiles, per-function bindings (local or a node's served model), the host tuner"
status: "agreed"
---

**Owner's words.** "just an sr regarding models and their selections and choices and options and
applicability and in general model selection, adoption, support and tuning. i will start as with
an example. we have found and identified that for example the quen4 35 B seems and appears to be
a capable model for general english language use as a model but also for the things we asked it
to provide. certainly more capable than the 2 and 4b ones, but! and here comes the but, the 2 and
4b are also adequate for the level of tasks we assume and in general consider, for the whole
universe of our platform and our application. … one is actually i saw recently, unsloth, a company
has made available a new version of the mixture of experts model based on Qwen 4 35 B A3B, in
another version that can perhaps with some tuning be made available on a plethora of memory
configurations, using smart ssd caching of the experts and so on, and the performance aligns well
and is almost lossless in some cases with the full model. … its fairly recent and its called
unsloth dynamic 3.5 ggufs, and its the unsloth dynamic v.3.5 algorithm. … for example it would
make sense to actually test it, (given gpu lease availability to test the capacities, and so on)
… to fully extend and further develop the codex models functionality to become more effortless
on the one hand, to devise automatically or sort of, approximately, knobs tuning for the engine,
but also the model configuration, the version, or variant, selection, adoption, to offer
enlistment, of the models we adopt and have adopted and have worked and which we have tested to
work … the pipeline that shall work are sort of like this: the user models list, enlists the
adopted … one may pick the minimal settings lets say 2b without caring about the model-based
indexing the re-ranging or potentially any model we may leverage for … capable and competent
embeddings … another distinction is models.coding to declare the coding and terminal workflow
assignment … imagine a third scenario, that a headless server or whatever node in the network may
have codex engine running, may be more capable and may be able to serve that model over the
network protocols and our system framework. so the daemon actually uses the more advanced
version, whereas a user the macbook or laptop may have only the 4b for local tasks, or none for
local tasks, but rely on the capabilities, of the networked one … models.local.default may be the
local 4b, and models.coding.default may be the codex networks nodes provided one … please make
all the commonsensical combinations and distinctions available to be listed, proposed,
configured, and utilized as per my above motivation and use cases and also expand upon them,
complement, generalize and make suggestions, and also suggestions for completeness."

**Formal reading (folded §30.13–§30.17; R343–R350; D258–D265; Q125–Q126).**

| ask | ruling |
|---|---|
| a model taxonomy by use | **classes** closed v1: `models.language`, `models.coding`, `models.embedding`, `models.rerank`; functions map §30.2 roles (`parse`, `companion`, `classify`, `code`, `terminal`, `embed.code|text`, `shortlist`); vision/audio reserved; quality is the rung (§32.8), not a class |
| a roster of what we adopted and tested | **`models.adopted.<id>`** (shipped read-only): state adopted/candidate/retired, classes, variants (quant scheme, file/loads bytes, min ram/vram, engram/experts offload, measured tps + quality, sha256), gates per class, evidence, fit | 
| the user enlists | **`models.enlisted.<id>`**, `codex models enlist <id>[@<variant>]`, profiles `minimal|standard|full`; `models.coverage.<function>` ok/degraded/off; no-model operation guaranteed |
| assign models per function | **bindings**: `models.<class>.<function>.default`, `models.<class>.default`, `models.local.default`, `models.network.default`, `models.default`; targets `<id>@<variant>` | `node.<alias>.models…` | `none`; resolution order and fallback recorded; no silent substitution |
| automatic knob tuning | **the tuner** §30.16: `models.tuning.<id>` derived from `models.host.*` + variant fit; explainable (`models why`), cached/versioned/audited, overridable, `--measure` |
| a dynamic-quant / SSD-offload variant | variant fields + R350: quant scheme and engram/experts placement are first-class; fit judged by `loads_bytes`; Qwen4-35B-A3B UD3.5 is a **candidate** (D265, 2-R98) to test under the GPU lease |
| a node serves a model | §30.17: `models.serve` grant; `MODEL_CAPS/INFER/EMBED/RERANK` on the op protocol; remote target `node.<alias>.models.<class>`; both-sides audit; `allow_remote_context`; local fallback; parse stays local by default |

**Expansions for completeness (the owner asked for them).** (a) the coverage surface
(`models.coverage`) so a minimal host knows what is off; (b) `local_only` per class; (c) the
parse hot path stays local by default (sub-100 ms budget) — remote targets are for `coding`,
`companion` and batch; (d) a coding gate `eval/coding/` and its threshold (**Q126**); (e) the
hosted-API question (**Q125**): no, only local models and codex nodes; (f) a candidate never
adopted without its measured gate (D260, D265).

**Fold**: §30.13–§30.17 (new), §7.5 `models` row + 17 roots, §30.2 class note, §30.8 verbs,
§30.12 non-goals, §29.1 `codex-models`, §37.2 op set, §37.4 `models.serve`, Annex D **M3.5**
(v1.1) + M9.0 model serving, Ring 2/4 text, `M3.5-DoR.md` (outline), `M9-DoR.md` N12, SR-REGISTER,
`2-R98` dossier, records R343–R350, D258–D265, Q125–Q126.

**Addendum (owner steering, 2026-12-30).** "in the development landscape we shall also have the
pipelines in place … to benchmark it to characterise it describe it and complement the adoption
on the particular aspects that are necessary for users to have opinionated, educated, grounded,
factual decisions on which models and model combinations they may want to use … document and
summarise the findings we have drawn from the researches to be available in the `models/` folder,
mainly oriented for front facing human consumption … upon entering the models folder on github
there shall be a `models.md` (one single page) that describes the SR in practice (you can mock
what we anticipate will be after the milestone) … assumptions about hardware characteristics and
expected performances, suggested usages and task adequacies … amend and complement it and fine
tune it as we have more."

Folded as **§30.18**, **R351–R353**, **D266–D268**, M3.5-DoR tasks G/H, and the folder `models/`
(`README.md`, `models.md`, `findings.md`, `benchmarks.md`).

**Owner answers (2026-12-30).** (1) External APIs: "in general we should also support external
apis, but for this, my stance at the moment is we implement all with local and adoptions until we
finalise the development sprint and release first version, not v1.0, the first release i mean.
when we do that, we may actually support a few providers out of the box but that is a post first
release mandate." → **D269**, Q125 closed. (2) Coding gate: "the one who actually wants a 35b
coding model for coding tasks, he would be leveraging all our framework and system … when being
part of the process the codex process the model shall be proficient wrt the functions,
capabilities, mappings, toolcalls, arguments (and all that codex operates on) graph subsets,
semantics and semantic alignments and correspondences, experimentations and tryouts routing the
toolcalls through us to accommodate a chain and synthesize and deliver." → **D270**, Q126 closed.
The owner agrees with the SR proposal and its expansions.
