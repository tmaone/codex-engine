# Notice to the research thread — the language round landed as v3.4

*Written 2026-12-23 by the specification thread; informational only, no action needed unless you
touch §8 or anything that refers to it.*

- New file: `docs/1-specification/codex-engine-spec-v3.4.md` (Edition 3.4, from v3.3). v3.3 is
  untouched.
- New sections: **§8.9** methods and multiple dispatch, **§8.10** namespace elevation and the
  prelude, **§8.11** the canonical `Query<T>` selector IR, **§8.12** environment overlays (a new
  `node` plane in §10.1), **§8.13** graph-mounted functions and `Builder`, **§8.14** units,
  vector operations and the boundary; **Annex S** (grammar delta, alias table, examples).
- Changed in place: §8.2 grammar (adds `mount_path`, `lambda`, `brackets`, `env_overlay`,
  `cmd_stmt`, `glob_lit`), §8.4 rule 6 (call-style invariance), §8.5 (dotted names pointer), §8.6
  (`@methods`), §10.1 (`node` plane), §11.3, §13.2, §14.3/§14.5 (type-directed completion),
  §16.2 (Skeleton/Resolved/Anchored phases), §27.6, §29.1 (four passes in `codex-lang`).
- New ids: **R264–R285**, **D172–D181**, **Q95–Q97**. No existing id was renumbered.
- Research batch `deleg_3ed95881` is running on dispatch/elevation/completion prior art and on
  selector IR / env scoping / job dispatch prior art; results will land in **v3.5** (not in v3.4)
  and the verification log. If your work produces findings that bear on §8.9–§8.14 before then,
  they will be folded in that bump.
- Nothing in `docs/1-specification/codex-engine-spec-v3.3.md`, `docs/2-research/` or the protocol
  docs was changed by this round.
