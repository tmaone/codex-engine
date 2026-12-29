# Review round 1 — comments and where they landed

The user's comments on v0.1, in the order given, compressed to their point, with the change they
caused. Comments covered §1–§6; §7 onwards had not been read at the time of writing. Numbering is
`C1…C15` and is used by the spec's "What changed in v0.2" table.

| # | The comment, compressed | My reading | Change | Where |
|---|---|---|---|---|
| C1 | NG1 stays a non-goal, but the system must be *extensible* towards it — it may be added later | Keep it out of v0.2; leave the seam where a kernel/FUSE projection would attach, and say so | NG1 reworded ("for now"); `MountResolver`/`ChangeSource` kept object-safe, registered at start-up; D28 | §4, §9.12 |
| C2 | NG2 semi-agreed; but defaults exist and should be declared: e.g. *any system + nix*; what the user/OS has is what we work with | Two layers: a declared **default target set**, and capability-detected fallbacks | NG2 reworded; §16.4 "supported configurations", target table + fallback chains + CI matrix; NFR16 | §4, §16.4 |
| C3 | Disagree with NG3: a general scripting language is intended — scripts, functions, evaluated expressions, in leaves and at the TUI — first class. And a broad shell surface, not a POSIX replacement | Reverse D2; write the language; keep POSIX compliance out, with declared levels | New §10 (language); NG3 rewritten; D23 supersedes D2; R31, R42; `codex-lang` crate; M1.5 | §4, §10, §8.1, §18 |
| C4 | One daemon **per machine**, serving several users and agents; sessions; principles in place even if scopes are simple now | Per-user daemons duplicate the only heavy thing (the model). Split heavy/shared from light/per-user | §8.2 rewritten (machine daemon + broker + per-user workers, `personal` mode); D21; R40; §15.9 isolation table; NFR15 | §8.2, §5.3, §15.9 |
| C5 | Unsure where the frontend/core split lies. Leaning: daemon captures/constructs/exposes; endpoints input & glue. But wary of latency, incompatibility, large sets, and losing scripting at the endpoints. Some core things in the daemon, glue at endpoints; agent must get the rich annotations | Split by **data flow**, not feature: source ops in the worker, value ops + display at the endpoint; streams for large sets; glue = provider table and per-surface formatting | §5 rewritten: placement table, streaming handles, "what endpoints never decide"; D22; NFR13; §8.1 rule for `codex-lang` | §5.1–5.3, §8.1 |
| C6 | Tiered configuration, globally: OS default → user-altered; plus formal declarations (`/etc/shells`, `/etc/paths` + `paths.d`, `/etc/manpath`); the same logic for `/Library/LaunchDaemons → ~/Library/LaunchAgents`, `/etc → /usr/local/etc`, `/Library/Preferences → ~/Library/Preferences` | One layer vocabulary and one pair table, used by every resolver | New §9.8: six layers, six rules, the pair table, worked shell example, honesty limit; D24; R35 | §9.8, §9.4 (facets) |
| C7 | **Core idea (mark important):** each individual component consolidates *all* its surrounding artifacts — configs, settings, primitives — in its own construct, wherever they live. Don't force binaries; unify per config/file/dir/env-var construct | A computed `comp.<name>` view, membership from recipes + package lists + convention, nothing moved on disk | New §9.9 with the fish example and five membership sources; `@component`; D25; R36; `codex-recipe` crate | §9.9, §9.5 |
| C8 | Paths shortened/imported; resolvable in any compatible order; implicit from cwd or suggested from history; locations and histories first class | `ctx` domain; cwd binding, aliases, history-as-suggestion | New §9.10; resolution order stated; R37 | §9.10, §3 (definitions) |
| C9 | Interchangeable/pipelined calls regardless of order: `ps.sort.top`, `ps.("fish").cpu` | Postfix call syntax over values; same call operator as `|>` | §10.4 rules; R32 | §10.4 |
| C10 | Standard utilities' switches available in the REPL with their help strings; user never types flags, agent never re-learns them; *typed* by what they expect (`--file` = existing/creatable/follow …) | Switch schema per callable, typed arguments, help as data, bounded learning | §10.6 (types table, derivation order, learning bound); R33; D26 | §10.6 |
| C11 | Modern math and regex, clean and intuitive, first class | Unit/dimension types, small math builtins, regex as a value with named captures | §9.11; R34; `E_REGEX_UNSUPPORTED` | §9.11 |
| C12 | Every config format readable: plist, json, jsonl, yaml, toml … "virtually anything" | Make reads a registry; add JSONL, XML; writes stay as they are | §9.3 adapter table (+JSONL, +XML); R38 | §9.3 |
| C13 | Start with binaries, variables, fs, packages; later `dev` (compilers/toolchains) and `lib` (libraries); libraries may accompany binaries | Domain registry; name the two future domains and their shape | §9.12; `@libs`; R39; NG1's seam | §9.12 |
| C14 | Best available AI/ML (latest jina), not limited by the model — plus a ≤ 200–300 MB RAM fallback | Two tiers, both first-class, lite as a hard gate | §16.5; NFR14; D27; NG5 amended; R41 | §16.5 |
| C15 | Deep fan-out research on the *class* of modern CLI utils (eza/bat/fd/rg/dust/duf/zoxide/atuin, fresh, fish …), find all of them, validate the level, inform the design | Separate annex: five parallel survey passes, then every shortlisted repo checked against the GitHub API (59 of 59 exist, stars/licence/last-push as of 2026-12-20) | `../02-research/modern-cli-landscape.md`; provider defaults rewritten in §9.7 (D29); carapace as a switch-schema source (D30, §10.6); `surface_kind` for components (R43, §9.9) | §9.7, §9.9, §10.6 |

---

## Positions I took that you may want to overturn

These are the places where the comment admitted more than one answer and I picked one. Each is a
sentence; each is reversible.

1. **Machine daemon: no root, no sshd-style controller.** I split the "one daemon per machine" into
   an unprivileged `codexd` (model broker + shared tier-0) and per-user *session workers* that a
   user's own client spawns. The alternative you might have meant is one root controller that forks
   per-user workers — I rejected it because it reintroduces a privileged listener (D17) and macOS
   has no per-thread credential switch. If you want literally one process, that is the trade-off
   to reopen (D21).
2. **`machine` mode is not the v1 default.** `personal` (one process) is; the machine paths are
   built but not the default (Q18). If the shared-machine case is the point of the product, say so
   and it moves up.
3. **History suggests; cwd binds.** You allowed "implied from cwd, *or* suggested from history". I
   made only cwd binding, because a path whose meaning depends on where you have been breaks
   determinism (NFR12). History feeds completion, `@recent` and recall.
4. **Language: own evaluator, not Rhai.** An embedded engine's value model is not ours; every
   operation would be a conversion (D23). Rhai stays as a possible extension mechanism.
5. **Shell levels are a promise, not a roadmap.** L0–L1 in v0.2; L2 named; L3 explicitly not
   promised. If "broad surface" meant *now*, that is Q16.
6. **Components are computed, never a stored subtree.** A hand-built tree goes stale; the recipe +
   facet approach was chosen for that reason (D25). The cost: `comp.*` queries are slower than a
   tree walk and must be cached per epoch.
7. **A declaration constrains but never supplies** (§9.8 rule 2). `/etc/shells` can refuse a
   `set shell.default`, but it is not a source of `shell.default`'s value. I read your example that
   way; the alternative reading (that `/etc/shells` *defines* the default) is not how macOS works.
8. **Switches stay typed, not free-form.** A switch with no schema is `Str` and marked as untyped —
   I did not invent types from `--help` heuristics (D26).

## What was not touched

- §7 (non-functional), §10–§20 of v0.1 (coherence, write path, discovery, interfaces, security,
  budgets, testing, milestones) — your comments stopped at §6, so these are unchanged apart from
  the renumbering (§10–§20 → §11–§21) and the few places the new sections forced an edit
  (§8.2, §15.2, §15.9, §16.4–16.5, §19, §20, §21).
- The verification log and Appendix A are unchanged; no new external claim was made except in the
  research annex.
