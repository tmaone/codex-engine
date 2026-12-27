# 31 — Capability & Normalization Protocol (draft v0.1)

Status: **draft v0.1 (round 23; amended 2-R82 §9; 2-R85 §10)**, owner-directed 2026-12-25. Companion to protocols `24`
(graph), `28` (claims), `29` (routines). Implemented by the normalization pass after the
landscapes.

## 1. The unit is the capability, not the name

A **capability** is a function a user or an agent needs — "search text with a regular
expression", "copy a directory tree preserving metadata", "list processes", "set a key in a
plist", "compute a sha256". A capability is **satisfied on a family** if that family has at
least one **function-equivalent implementation** in its frames. What matters:

- **not the name**: `awk` on macOS, `gawk` or `mawk` on Linux; `otool`/`dyld_helper` vs
  `readelf`/`objdump`; `pbcopy` vs `xclip`;
- **not the version**: the Xcode `clang`/LLVM is older and customized; it still implements
  the compile capability;
- **not identical behaviour**: option deltas are recorded (the cards already know them) and
  surfaced when an intent needs an option that one implementation lacks — that is a *partial*
  equivalence, recorded as such, not a reason to install the other implementation.

Owner statement (2026-12-25): *"if they serve the same function, we may not need to install
gawk on macOS since it has awk already … not looking for exact identicals with version
parity. Just function equivalence."*

## 2. Capability record and claims (on protocol 28)

```
capability_id     capability:<kebab-name>          e.g. capability:regex-search-text
name, description (lingual, protocol 26), aliases
members[]         (program, family, equivalence: full | partial, note, evidence)
```

Claims: `provides(capability, program@family)`, `equivalent_to` (program ↔ program, the
existing edge type; carries `equivalence: full|partial`), `satisfies(capability, family)`,
`gap(capability, family)`, `fills_gap(capability, family, package)` (the normalized layer),
`no_equivalent(capability, family)`. Capability classes are construct subjects (28 §2).

## 3. Satisfaction rule (the normalization rule)

For every capability and every family:

1. **Satisfied as-shipped** — ≥ 1 member in the family's baseline frame (or dev frame for
   development capabilities). Nothing is installed; the card of the present implementation
   answers.
2. **Satisfied by an equivalent** — a member exists under a different name (curated bridge,
   T5, with `equivalence: full|partial`). Nothing is installed.
3. **Gap** — no member. **Fill**: install the best candidate with that family's package
   manager → `added_for_normalization` in `data/normalized/<family>/`, recorded with package
   and version.
4. **No equivalent** — nothing installable and nothing equivalent (e.g. macOS `say` vs a
   headless Linux): record `no_equivalent(capability, family)`; the resolver must say so.

Normalization therefore installs **only where a capability gap exists** — not name parity,
not version parity. A family with `awk` needs no `gawk`; macOS's Xcode `clang` needs no
`llvm-23`.

## 4. What is and is not normalized

| Normalized | Not normalized (recorded instead) |
|---|---|
| availability of a capability per family | program names |
| equivalence relation and its degree (full/partial) | versions / version parity |
| the fetch path when a gap is filled (package name) | option behaviour (stays in the cards; partial equivalence noted) |
| the `no_equivalent` residue | licence/cost of the package |

The as-shipped and dev frames stay exactly as harvested (truth about defaults). The normalized
layer is **additive**: `data/normalized/<family>-arm64-<date>/`, only gap-filling programs.

## 5. Where capability classes come from

(a) the graph's `equivalent_to` edges (2,310 in F1; more at full scale) and implementation
classes (D169); (b) the label map and option-level matches; (c) **curated bridges** (T5,
reviewed) for the cross-OS pairs no corpus states — `awk ↔ gawk/mawk`, `sed`, `tar`, `find`,
`sort`, `cp`, `ls`; `pbcopy ↔ xclip/wl-copy`; `launchctl ↔ systemctl` (partial);
`otool/readelf`, `codesign ↔ gpg`-class (partial), etc. Each curated bridge carries evidence
and a `partial` flag; a capability whose bridges are all partial is still reported with the
delta.

## 6. Measurement (the probe before any install)

The **capability matrix**: capabilities × 8 families × {satisfied as-shipped, by equivalent,
gap(installable→package), no_equivalent}. Output: coverage per family before and after, the
list of gaps, the installability of each gap. The probe runs without installing anything;
the normalized snapshots are built only from its gap list.

## 7. Resolver rule

An intent resolving to a capability on a host whose frame lacks an implementation: (1) use a
present equivalent (say which); (2) if the normalized layer names a package, answer with the
normalized implementation and the install command as the fetch path; (3) else
`no_equivalent` — never a silent substitution (D170).

## 8. Pipeline slot

After the landscapes (dev done; OS-services running; package-manager next — it supplies the
package mapping the gap probe needs), **before** the claim-ledger migration and the long
produces: capability matrix probe → normalized layer for gaps only → claims → resolver rule.
Then folded into spec v3.7 with the other protocols.

## 9. Amendment (2-R82) — the outcome contract on the capability record (Q109)

The satisfaction rule (§3) is unchanged. A capability record (protocol 34 §1) gains the field
**`outcome_contract`** — what an operation of this capability is expected to leave behind and how
it is observed: phases (`preflight → precondition → mutate → postcheck`), the probe for each,
the expected state, and the exit semantics (both sources: curated T5, parsed T1 — 34 §14). The
`members[]` record keeps `{program, family, equivalence, note, evidence}` and points at the
contract; `partial` equivalence now also names which side lacks which contract probe. A capability
with no contract is `outcome_contract: pending` and its runs report `verdict: unknown`.

---

## 10. Amendment (2-R85) — how `equivalent_to` gets its full/partial and its delta (CR-006)

The edge's value and the delta rule are fixed in protocol 34 §16: `equivalent_to` per capability ×
family pair with `{equivalence, categories (EQD-1 flag-name, EQD-2 command-structure, EQD-3
semantics, EQD-4 object-model, EQD-5 missing-capability, EQD-6 evidence-gap), delta, class}`,
derived from the 51 class pairs of `SYSTEM-correspondence.json` plus the matrix cells and census
members of both sides (R-EQ, 34 §16.1). At class level the correspondence stands at 7 full / 34
partial / 10 unknown; derived at capability level it is 3 full / 38 partial / 10 unknown. §3's
satisfaction rule is unchanged: `partial` is still satisfied as-shipped, and the delta is what the
resolver reads when the intent needs the missing behaviour.
