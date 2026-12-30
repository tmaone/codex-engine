---
id: "D272"
type: "dec"
title: "Components: recipes as embedded + user TOML (fish, eza), comp.<name> surface builder (surface_kind, present-only), membership @component/@component_src (recipe, convention), config via @layers; nothing written to disk"
status: "agreed"
defined_in: "§7.9"
reason: "M2.5-RESULTS.md (ORD-134)"
refs: ["7.9", "7.4"]
---

Recipe data (`crates/codex-graph/recipes/<name>.toml`, embedded; origin `embedded:recipes/<name>.toml`):
fields `bins`, `config_dirs`, `functions`, `completions`, `cache`, `state`, `env`, `man`,
`share_dirs`, `defaults`, `plist_bundle_id`, `data`, `history`; unknown field → `Parse` error with
the recipe path. User recipes at `<config_home>/comp/<name>.toml` (same name extends lists, overrides
scalars; new name = new component). `comp.fish` reports six surfaces present on this host — config,
functions, completions, cache, state, man — plus `bins` membership; each surface node carries its
`surface_kind`; member nodes carry `@component = [comp.fish]` and `@component_src` (`recipe`, or
`convention` when derived by name, exercised by `eza`); `comp.fish.config@layers` uses T133's layers.
Read-only task (nothing moved or written).