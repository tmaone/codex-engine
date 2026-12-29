# SYSTEM-src — builders for the 2-R64 system catalogue

Regenerate the four JSON files and the report:

    python3 r64_data.py   # loads the data modules, writes SYSTEM-{catalogue,enumerators,correspondence,corpus-crosscheck}.json
    python3 r64_md.py     # writes docs/2-research/2-R64-system-spectrum-taxonomy.md from the JSONs

| File | Holds |
|---|---|
| `r64_enum_a.py` | enumerators E-001… (init, kernel, devices, storage, boot) |
| `r64_enum_b.py` | enumerators (identity, policy, network) |
| `r64_enum_c.py` | enumerators (runtime, scheduling, logging, locale, env, registry) |
| `r64_enum_d.py` | enumerators (subsystems, packages, update, cloud, crypto, virt, power, macOS, behaviour) |
| `r64_classes.py` | the 51 classes: covers, mode × group, universe source × group, captured, residue, keyword keys |
| `r64_corr.py` | the 51 draft Linux↔macOS correspondence pairs |
| `r64_data.py` | joins classes↔enumerators (keyword, `primary_class` = longest key), corpus cross-check, JSON writers |
| `r64_md.py` | report writer (all counts and tables are derived from the JSONs — never hand-edit the numbers) |

Family codes in `r64_enum_*.py`: A all 9 · L all Linux · S systemd families (ubuntu, debian, fedora, opensuse, arch, nixos) ·
N nixos · O openrc (gentoo, alpine) · M macos · D debian-family · R rpm · P arch · G gentoo · B alpine · K systemd-Linux
(ubuntu, debian, fedora, opensuse, arch). Mode codes: E enumerable, A attributable, D derived, O observable, X absent.
