### U.3 The claim ledger and the T7 layer (measured)

`2-R63` built the ledger: **1,712,441 claims, 135,655 subjects, 8 sources, 5.30 GB** (T1 1,674,504
· T2 3,210 · T3 15,664 · T4 10,992 · T5 8,071), parity record-for-record, validation clean on all
claims (not a sample), idempotent (`claim_id` = sha256(subject, predicate, value_hash,
source_hash)), 201,464 anchor files sha-ok. `2-R76` reset and re-migrated it after the capture-failure
scrub: **2,612,947 claims**, 0 errors, 214,363 anchors sha-ok, parity 100 %, idempotent; active
2,549,054, proposed 59,435, conflict 4,458.

The T7 adapters (`2-R66a`–`2-R66d`) are 17 sources and **797,940 claims** — tldr 59,454, homebrew
64,421, nix 93,532, ubuntu-cnf 4,007, carapace 42,268, fig 20,161, debian-contents 71,970,
ubuntu-contents 87,211, arch-files 16,311, appstream-dep11 4,284, sysctl-db 2,539, kconfig-db 68,297,
udev-modules 7,131, nl2bash 205,030, cheat-sheets 17,816, navi-cheats 4,090, unixman 29,418 — with
the licence ledger at 17 rows. Measured properties: 0 conflicts on descriptive predicates; 162
proposed subjects; every source 0 validation errors and re-run adds 0; unmapped records counted in
each source's `_unmapped.jsonl`. Corrections found while ingesting: cheat/cheatsheets is CC0-1.0
(not MIT), UnixMan's release is tokenised and states no licence (`licence_status: unstated`,
`command_form: tokenized`), tldr translations were not ingested.

Findings recorded about the stores, not fixed here: the F1-era label map matches the VM cards on
940/1,359 entries (415 description-derived and 4 same-program-consensus entries match no current
label → 419 proposed claims); the doc manifest over-counts files (gentoo 3 pages lost to APFS case
collisions, fedora development 2 unlisted files and 2 case collisions); 15 macOS/debian services and
415 packages share an id across two families (both claims kept with family/manager qualifiers);
33 services list an uncaptured unit file; only 5 of 89 curated capabilities carry a note.
