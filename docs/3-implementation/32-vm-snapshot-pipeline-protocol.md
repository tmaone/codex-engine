# 32 — VM Snapshot Pipeline Protocol (draft v0.1)

Status: **draft v0.1 (round 23)**, owner-directed 2026-12-26. Replaces the container-based
harvest for the host families with one **native VM per family** (Lima / Apple Virtualization,
aarch64), provisioned from the distro's official cloud image, captured booted, sanity-checked,
kept complete and trimmable. Companion to protocol `22` (dataset), `25` (state), `27` (docs).

## 1. Why

The containers trimmed the system layer: no booted systemd (`systemctl show` / `list-units` are
error captures), no real kernel (`/proc/cmdline`, `sysctl -a` are the colima VM's), no unit
runtime state, no `/etc` beyond the slim layer (`2-R49` blockers). A native VM per family is a
real OS: booted init, real kernel, real services — the systemic artifacts are observable.

## 2. Pins and updates

One pin per family (`harvest/vm/pins.json`): distro release, image URL, **sha256**, release
date, arch `aarch64`, Lima template (or custom YAML), and the expected version identifiers
(`/etc/os-release` `VERSION_ID`). The pipeline fetches **latest at pin time, pinned once**;
`harvest/vm/update_pin.sh <family>` bumps a pin (new URL/sha256/date) and re-provisions — a
pump is a deliberate, recorded event, never implicit. The image file is cached under
`data/vm/images/` (git-ignored) and checksum-verified on every create.

## 3. VM definition (no GUI, trimmable, isolated)

`vmType: vz` (Apple Virtualization) where the template supports it, else `qemu`; 2–4 CPUs, 2–4
GiB RAM, **no mounts** from the host, no GUI/X, 26–30 GiB sparse disk (cloud image growpart
expands to the full size only as written), user with passwordless sudo (captures that need root:
`/etc/shadow` hash-only, `systemctl`, `sysctl -a`, `modprobe`, `udevadm`), SSH only.
One VM runs at a time (16 GiB host); others stopped.

## 4. Pipeline (one command family)

```
harvest/vm/pin.sh <family>        fetch + sha256 + record pin               (idempotent)
harvest/vm/create.sh <family>     limactl create --name codex-<family> ... (no auto-start)
harvest/vm/provision.sh <family>  cloud-init: base frame (+doc packages, dev frame when asked)
harvest/vm/capture.sh <family>    inside VM via limactl shell: census, programs, docs
                                  (man/info), help forms, subcommands, completions,
                                  services (systemd state + unit files), sysctl/kernel,
                                  /etc tree, packages (installed + metadata)
harvest/vm/organize.sh <family>   build the snapshot layout (programs/, os/man, os/services,
                                  os/etc, packages/, _snapshot.json, programs.jsonl)
harvest/vm/verify.sh <family>     sanity checks (§5) → report + exit code
harvest/vm/trim.sh <family>       fstrim inside, stop, compact the disk; record sizes
harvest/vm/retire.sh <family>     delete the legacy container image / colima when all families
                                  migrated and verified
```

Snapshots keep the existing layout and names (`data/programs/<family>-arm64-<date>/`,
`data/operating-system/<family>-<date>/`, `data/packages/<family>-<date>/`), so cards, docs
parser, graph builder and claims read them unchanged; `_snapshot.json` gains
`source: vm`, `pin`, `capture_date`.

## 5. Sanity checks (no silent loss)

The verify step fails the build if any check fails, and writes `verify.json`:
1. **Non-empty**: programs ≥ expected floor (per family baseline), docs > 0, services > 0 with
   `systemctl is-system-running` / `ps -p 1` recorded (init = systemd/launchd/OpenRC);
2. **Superset of the container snapshot** for program names and doc pages (except documented
   removals): VM-vs-container discrepancy table printed; any loss blocks retiring the container
   snapshot;
3. **Structural**: every program has meta.json; every man file is readable/parsable; zero-byte
   files are zero; symlinks resolved or recorded unresolvable; manifest sha256 verified;
4. **Spot re-read**: deterministic sample of 20 programs re-opened from disk and compared with
   their parsed record;
5. **Root-only fields** captured (shadow hash-only, sysctl, kernel cmdline) and marked;
6. **Leak check**: no host paths, no credentials in snapshot content.
The card builder + docs parser + graph run after capture; their gates (G1–G8) act as the second
line.

## 6. Trimming

Inside the VM `fstrim -av` (discard) before stop; the sparse disk shrinks on the host when the
filesystem frees blocks (vz raw sparse → `hdiutil compact`; qemu qcow2 → `qemu-img convert`).
`trim.sh` records the before/after sizes and reclaims the VMs that were only capture targets.

## 7. Retirement of the container layer

After each family is migrated and verified: `docker rmi` its image; after the last family,
delete the colima instance (`colima delete`) and the old `~/.colima` disk, keeping only the
pins, scripts and snapshots. The container snapshots stay in `data/` until a later cleanup
decision (trash, not rm).

## 8. What changes in the pipeline

- Harvest = VM pipeline per family, one at a time; the OS-services layer, real `systemctl`
  state, kernel surfaces and `/etc` gain what `2-R49` could not capture (the state probe of
  protocol 25 becomes possible inside the VM).
- The dev frame, package-manager landscape and capability probe read VM snapshots the same
  way; their discrepancy tables are re-run against the VM captures.
- Every capture script is idempotent and logged; the harness is the build pipeline: pins →
  fetch → create → provision → capture → organize → verify → trim → report.
