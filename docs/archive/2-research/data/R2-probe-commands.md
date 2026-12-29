# R-IMPL-2 host probe — exact commands and headline outputs

Host: macOS 27.3.1 arm64, Apple M1, 16 GB. Date: 2026-12-22.
Toolchain: llama.cpp CLI 1.2.0, build b13368, commit `7b923e60a` (Homebrew
`/opt/homebrew/Cellar/llama.cpp/1.2.0`); `/opt/homebrew/bin/llama-cli`,
`llama-completion`, `llama-bench`, `llama-gguf`, `llama-tokenize`.
Scratch: `~/.hermes/cache/scratch/codex-research-R2/`. Nothing installed; nothing
written outside scratch and this data directory.

## 0. What the installed llama.cpp provides (measured)

```sh
ls /opt/homebrew/bin | grep -i -E "gbnf|llama"
# no llama-gbnf-validator binary; llama-cli, llama-completion, llama-bench, llama-tokenize, ...
llama-cli --version
# version: 1.2.0 (build 13368, commit 7b923e60a) built with AppleClang 21.0.0.21000401 for Darwin arm64
llama-cli --help | grep -i -E "grammar|json-schema"
# --grammar GRAMMAR / --grammar-file FNAME / -j, --json-schema SCHEMA / -jf, --json-schema-file FILE
strings libllama-common.1.2.0.dylib | grep -i llguidance
# llguidance (cmake -DLLAMA_LLGUIDANCE=ON) is not enabled
# %llguidance
# failed to parse grammar: llguidance is not enabled
nm -gU libllama-common.1.2.0.dylib | c++filt | grep json_schema_to_grammar
# json_schema_to_grammar(common_json const&, bool)
# json_schema_to_grammar(common_chat_schema_document const&)
```

`llama-cli -jf` → LLGuidance attempted with `--grammar-file` holding a `%llguidance`
header terminates with:

```
libc++abi: terminating due to uncaught exception of type std::runtime_error:
  failed to parse grammar: llguidance is not enabled
```

## 1. Converter driver (built against the installed dylib, headers from commit 7b923e60a)

```sh
curl -sS -O https://raw.githubusercontent.com/ggml-org/llama.cpp/7b923e60a/common/json.h
curl -sS -O https://raw.githubusercontent.com/ggml-org/llama.cpp/7b923e60a/common/json-schema-to-grammar.h
curl -sS -O https://raw.githubusercontent.com/ggml-org/llama.cpp/7b923e60a/common/json-schema-to-grammar.cpp
c++ -std=c++17 -O2 gbnf_driver.cpp -o gbnf_driver -I. \
  -L/opt/homebrew/Cellar/llama.cpp/1.2.0/lib -lllama-common \
  -Wl,-rpath,/opt/homebrew/Cellar/llama.cpp/1.2.0/lib
# driver: common_json::parse(file) -> json_schema_to_grammar(schema, force_gbnf) -> GBNF on stdout,
#         "OK bytes= lines= rules= us=" and any "WARNING: JSON schema conversion was incomplete: ..." on stderr
```

The driver uses llama.cpp's own C++ converter (`common/json-schema-to-grammar.cpp`,
commit 7b923e60a) — not a Python re-implementation. The repository's source file at
that commit was read for the supported-construct list.

## 2. Conversion of the Contract-shaped schema and 35 construct probes

```sh
python3 make_schemas.py   # 36 schemas -> schemas/*.json
python3 run_probe.py      # 5 reps each, force_gbnf 0 and 1 -> R2-probe-conversion.json
python3 gbnf_check.py     # rule closure + alternation/quantifier counts -> R2-probe-structure.json
```

Headline (full table in `R2-probe-conversion.json`, 36 schemas, 0 conversion failures):

| schema | rules | bytes | median µs |
|---|---|---|---|
| S_intentframe | 52 | 3,721 | 171 |
| S_contract (11 node kinds, oneOf, $defs-free, additionalProperties false) | 600 | 51,961 | 2,266 |
| S_contract_rec (recursive `$ref` node list) | 342 | 29,888 | 1,131 |

`force_gbnf=true` returns the same grammar (identical byte counts) — the `bool` only
matters for the `%llguidance` path, which is compiled out in this build.

## 3. Silent drops found in the installed converter

```sh
printf '{"type":"object","properties":{"s":{"type":"string","pattern":"^[a-z]+$","maxLength":4},...}}' > patlen.json
./gbnf_driver patlen.json   # s ::= "\"" ([a-z]+) "\""   -> maxLength gone, no warning
```

| construct | observed | warning |
|---|---|---|
| `pattern` + `maxLength`/`minLength` | length dropped (pattern wins) | none |
| `patternProperties` | object reduced to `"{}"` (must be empty) | none |
| `uniqueItems` | dropped | none |
| `if`/`then` | dropped (properties become independently optional) | none |
| `minimum`/`maximum` on `number` | dropped (integers are honoured) | none |
| pattern unanchored / lookahead | replaced by `string` | stderr WARNING |
| `additionalProperties` absent | treated as **closed** (README states this is intentional) | none |
| `format` date-time | honoured (date/time rules emitted) | none |
| `additionalProperties: true` | generic JSON object | none |
| `$defs`/`$ref`, recursive `$ref` | honoured, named rules, closure clean | none |

## 4. Grammar init and decode on a real model

```sh
# 135M toy model (105 MB, downloaded into scratch; only model fetched, under the 200 MB limit)
llama-cli -m models/SmolLM2-135M-Instruct-Q4_K_M.gguf -jf schemas/S_contract.json \
  -n 24 --temp 0 -p "emit the contract json" --no-warmup
# -> {"id": "12345678-1234-7 ...   (no grammar-init error; 600 rules, vocab 49,152)

# 0.8B spec-family asset, read-only from R-IMPL-1's scratch (no download):
llama-completion -m ../codex-research-R1/models/Qwen3.5-0.8B-Q4_K_M.gguf \
  -jf schemas/S_contract.json -n 60 -t 4 --temp 0 -p "Reply with a JSON object." --no-warmup -no-cnv
# -> {"id": "12345678-9012-7890-8901-123456789012", "from": "user", "nodes": [
# vocab 248,320 tokens; 600-rule grammar initialises and decodes

# CPU tax, interleaved, n=200, 4 threads (4 rounds for contract, 3 for intent-frame/recursive)
# none:            9.32 9.25 8.11 10.03 ms/token  (median 9.29)
# S_contract:      9.16 9.02 8.97  9.50 ms/token  (median 9.09)
# S_intentframe:  10.01 10.47 8.78          (median 10.01)
# S_contract_rec:  9.05 9.39 10.33          (median 9.39)
```

Caveat: the host was running sibling research probes (`R1`, `R4`, `R5`, `R10`)
concurrently; short runs (n=16–64) were unusable, n=200 interleaved runs were
stable to ±0.5 ms. R-IMPL-4 independently measured +2.86 ms/token (+38.6%) on the
135M/49k-vocab model with a 2-field schema (`R4-probe-grammar-cpu-tax.txt`).

## 5. Blocked probes

- `llama-gbnf-validator` is not shipped by Homebrew; grammar *acceptance* tests could
  not be run with it. The 36 generated grammars were instead checked for rule closure
  (`R2-probe-structure.json`) and 3 were parsed and driven to token generation by
  `llama-cli`/`llama-completion` (which is the stronger check).
- No 2B/4B grammar runs: the 2B/4B Qwen3.5 GGUFs are not on disk (R1's logs cover
  them without a grammar; fetching them is 1.5–2.7 GB, over the 200 MB limit).
- 200-prompt schema-validity rate for a 0.8B model on the Contract schema (§20-17
  exit criterion) is R-IMPL-4's scope; here only 2 generated prefixes were inspected.
