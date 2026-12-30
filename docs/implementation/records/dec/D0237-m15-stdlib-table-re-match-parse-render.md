---
id: "D237"
type: "dec"
title: "M1.5 stdlib L0–L1: one builtin table with named args for any parameter; x |> f(…) = x.f(…) = f(x, …); re_match canonical + postfix s.match(re); replace regex default (literal = true); parse/render json|toml; read-only trio exists/read/which"
status: "agreed"
defined_in: "§8.7"
reason: "M1.5-RESULTS.md (ORD-114)"
refs: ["8.7", "8.14", "8.4"]
---

`stdlib.rs` (T114) holds one builtin table: name → parameter names, required count, signature. Named arguments match any parameter by name; duplicates/unknown names are `E_TYPE`; arity errors carry the signature. `x |> f(args)` and `x.f(args)` both prepend `x` as the first positional argument. Resolution order: lexical binding/Map field → mounted `fn.*` → builtin → `E_NOT_FOUND`. The vocabulary implements the §8.7 list (`len first last is_empty append prepend remove_at insert_at reverse flatten zip enumerate take drop sort(by=) unique(by=) group(by=) map filter any all find count index_of intersect diff union fold reduce sum avg min max join split lines`), strings (`upper lower trim starts_with ends_with contains`), `re_match` (canonical name; `match` stays a keyword, callable postfix `s.match(re)`), `replace` (regex default, `literal = true`), `parse/json|toml` + `render/json|toml` (TOML reuses the workspace `toml` crate), and the read-only trio `exists`/`read` (missing → `E_NOT_FOUND`, non-UTF-8 → `E_ENCODING`)/`which` from `PATH`. Element types are preserved; shape mismatch is `E_SHAPE` (Q124); budgets apply to big lists.
