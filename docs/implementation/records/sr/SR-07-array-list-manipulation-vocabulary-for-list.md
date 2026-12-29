---
id: "SR-07"
type: "sr"
title: "Array / list manipulation vocabulary for list-valued variables (draft \u00b7 open) (2026-12-28)"
status: "folded"
since: "v3.9"
---

**Owner's words.** "in the case where vars are arrays (of paths for example) do we have adequate array
manipulation methods, are such like these applied? Are we accounting for?"

**What exists today.** `List<T>` and `Table`; §8.14 vector operations (scalar broadcast,
equal-length pairwise, aggregates `sum mean min max count`, length mismatch `E_SHAPE`, no rank > 2);
the seed stdlib (§8.7): `sort uniq take drop filter map len sum avg min max group join split lines`,
`parse/render`, `glob match replace`, `which exists read`; indexing `xs[i]`; `in` membership;
lambdas `f => …`; order-free postfix composition `xs.sort.top(10)` / `xs.filter(f => …)` /
`xs.("fish").cpu` (§8.4); builder chains `.map(f)`/`.where(p)` (§8.13); `env.PATH` is a `List<Path>`
split on `:` (§10); `for x in expr` loops; ranges `1..10`.

**Gaps to propose** (make list ergonomics adequate for PATH-like variables):
- construction/update (immutable, returning a new list): concat `+` (lists; also strings), append /
  prepend, remove-at, insert-at, slice `xs[a..b]` and `xs.take(n)` / `xs.drop(n)`, `reverse`,
  `flatten`, `zip`, `enumerate`, `first` / `last`.
- queries: `any(p)`, `all(p)`, `find(p)`, `count(p)`, `index_of(v)`, `is_empty` (`len == 0` already),
  `in` (exists).
- ordering/dedupe by key: `sort(by = …)`, `unique(by = …)`, `group(by = …)`.
- set operations: `intersect`, `diff`, `union`.
- higher-order: `map`, `filter`, `fold`/`reduce`, `each` (for side-effecting loops, gated).
- string bridges: `split(d)`, `join(d)`, `lines` (exists).
- typing: `List<Path>` keeps its element type through the verbs; mixing element types is `E_TYPE`;
  shape mismatch `E_SHAPE`; no nested broadcasting.

**PATH-like examples to make the fold concrete.**
`"/opt/bin" in PATH` · `PATH |> join(":")` · `env.PATH |> sort(by = …) |> unique` ·
`PATH = ["/opt/bin"] + PATH` (session write; SR-06) · `env.PATH@chain` inspection ·
`which("git")` / `exists(p)`.

**Owner's answer (2026-12-28).** "ok agreed, these are conveniences."

**Locked.** The list vocabulary above — `+` concat/prepend, append/remove_at/insert_at, `xs[a..b]`,
first/last, reverse, flatten, zip, enumerate, any/all/find/count/index_of, sort/unique/group with
`by =`, intersect/diff/union, fold/reduce, `each` (gated) — pure verbs returning new lists, typed
(`List<Path>` stays `List<Path>`, `E_TYPE` on mixed elements, `E_SHAPE` on mismatch), composable in
either order; string bridges `split`/`join`/`lines`.

**Status.** folded in v3.9 (§8.7 list vocabulary; §8.14).

---
