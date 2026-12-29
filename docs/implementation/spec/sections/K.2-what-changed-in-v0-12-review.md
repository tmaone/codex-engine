### What changed in v0.12 (review round 11)

Round 11 asked for the execution contract between frontends and the daemon, top-down grounding
with slot filling, a `net` domain and a correction to the Nix stance. Two chapters were added.

| # | Comment | Change |
|---|---|---|
| C61 | frontends compose the contract; composite: chained/nested/conditional/timed/measured/constrained/silent/verbose/dry-run; daemon parses, prioritises, resolves conflicts, executes, returns the result chain | **new §16**: envelope, modes, nodes, arbitration, result chain, error classes, prior art; R172–R177; D109–D113 |
| C61d | curate and complement the lists | added `idem_key`, `wait`, `report`, `secrets`, `annotations`, `schedule`, `limit`, `uncertain`, presentation fields for blocked jobs; §16.10 |
| C62 | upstream Nix installer, not Determinate; home-manager and nix-darwin on macOS | §13.8 rewritten: receipted upstream installer preferred, scripted = manual undo, existing install detected; option documents ingested with `writes[]`; R178; D108 revised |
| C63 | top-down grounding; specificity, exclusions, unions from the graph; slots filled or suggested in the TUI | **new §14.1–23.6, §14.8**: skeleton, slot kinds, constraints, uniqueness rule, ghost text/popup/keys; R179–R183; D114–D116 |
| C64 | a `net` root domain, researched | §14.7 and §7.5: measured `net.*` cells, tools, privileges, exemptions; R184–R185; D117 |

Structural note: inserting two chapters shifted §22–§29 of v0.11 to §24–§31. New rows:
R172–R185, NFR61–NFR64, D109–D117 (and D108 revised), Q84–Q92, milestone M8.5. The research
corrected the draft on the Nix installer (the receipted installer is upstream NixOS/nix-installer,
not Determinate), on `ip -j route`, on macOS `netstat` having no TCP table, and on the ghost-text
accept key — all fixed in §13.8, §14.5 and §14.7.

---
