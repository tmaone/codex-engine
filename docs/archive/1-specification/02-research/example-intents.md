# Example intents — tooling and host signals

Review-round-6 research for the three intents. Host: macOS 27.3 (26C62), arm64, APFS, 2026-12-21.
**[P]** = measured here (scratch `research-r6/`). Versions/availability: `brew info --json=v2` and the
repology API, 2026-12-21. **UNVERIFIED** = not confirmed by probe or source.

## 1. Summary

- Host signals are weak: provenance xattrs on 3 of 8 files in `~/Downloads` **[P]**; Photos' DB holds
  96,008 assets but 21,759 originals on disk **[P]**. Check preconditions; verify with the authoritative
  count, not a file count.
- Dedupe tools split into "prints commands" (rmlint, fclones `--dry-run`, czkawka `-Q`) and "deletes on
  `-d`" (jdupes, fdupes) with no dry-run flag.
- `du` over-reports clones; `fclones dedupe --dry-run` names the primitives (`mv`/`cp -c`/`rm`) an undo
  journal can reuse.

## 2. Photos

### 2.1 macOS library

`~/Pictures/Photos Library.photoslibrary` **[P]**: `database/` (`Photos.sqlite`, `-wal`, `-shm`, `-lock`,
`metaSchema.db`, `photos.db`, `search/`), `originals/`, `resources/`, `external/`, `private/`, `scopes/`,
`internal/`. `originals/` is sharded into sixteen dirs (`0`–`9`, `A`–`F`) with UUID filenames; edits never
overwrite originals; `resources/derivatives/` holds display copies (tonkata.com; Apple Community 8577003).
`Photos.sqlite` **[P]**: 3.33 GB, 98 `Z*` tables; `ZASSET` has `ZFILENAME`, `ZDIRECTORY`, `ZDATECREATED`
(Core Data epoch: seconds since 2001-01-01 UTC), `ZUNIFORMTYPEIDENTIFIER`, `ZTRASHEDSTATE`, `ZCLOUDLOCALSTATE`.
Measured **[P]**: 96,008 rows, 95,992 non-trashed; UTI histogram `public.jpeg` 80,763, `public.heic` 9,432,
`public.png` 3,068, quicktime 1,260, `com.canon.cr2-raw-image` 311; `originals/` 21,759 files / 5.4 GB;
library 34 GB. Extension ≠ type (`ZFILENAME` `.png`, UTI `public.jpeg`) — read the UTI; counts diverge by
~74k (cause UNVERIFIED: Optimize Mac Storage, shared library or eviction). **Verify imports by DB count or
AppleScript `count media items`, never `find originals | wc -l`.**

### 2.2 Import scripting

`sdef /System/Applications/Photos.app` **[P]** declares `import` ("Import files into the library"; direct
parameter: file list; optional `into album`, `skip check duplicates` boolean, *defaults to false*), plus
`export`, `duplicate`, `make`, `add`, `delete`. Shape: `osascript -e 'tell application "Photos" to import POSIX file "/p/a.jpg" into album "Archive"'` (Apple Community DOC-8931; macscripter 68736; alexwlchan 2023).
Preconditions: TCC Automation consent; library from `IPXDefaultLibraryURLBookmark` **[P]**
(`defaults read com.apple.Photos`). Blocking, return value, skipping: **UNVERIFIED**. `skip check
duplicates false` is the import-time duplicate check, distinct from the
**Duplicates** collection: Apple Support `pht5a3157c1d` (modified 2026-12-15) says duplicates "appear
automatically in the Duplicates collection in Utilities", merged manually (⌘A). GUI-only; sdef has no
duplicate command **[P]**.

Shortcuts: `shortcuts run "Name" -i ~/Downloads/*.jpg -o ~/out.txt` (Apple Support `apd455c82f02`); `/usr/bin/shortcuts` and 62 shortcuts exist **[P]**. Photos action is "Save to Photo Album" (Apple Support `apdaf74d75a5`) — an album add, not a documented library-import action; a shortcut that prompts pauses the process, so authoring is the non-scriptable step. Import behaviour **UNVERIFIED**.

### 2.3 EXIF, type detection

exiftool 13.68 brew/nix, 13.25 Debian 13; Perl licence (Artistic or GPL — exiftool.org, 2026-12-18);
`-r -json`, `DateTimeOriginal`. libexif LGPL-2.1 (**UNVERIFIED**). Types: `mdls -name kMDItemContentType`
(UTI; `.csv` → `public.comma-separated-values-text`) **[P]**; `file --mime-type` **[P]**.

### 2.4 Linux

`~/Pictures` = `xdg-user-dir PICTURES`, from `$XDG_CONFIG_HOME/user-dirs.dirs` (freedesktop xdg-user-dirs). Shotwell DB `~/.local/share/shotwell/data/photo.db`; edits never in sidecars (Shotwell FAQ; wiki.gnome.org `Design/Apps/Photos/Storage`). digiKam collection roots ("a Root Album Folder", docs.digikam.org 9.3.0), `digikam4.db`. Labels: `gio set FILE metadata::k v` / `gio info`; stored in `$XDG_DATA_HOME/gvfs-metadata` binaries, not xattrs (gvfs doc). Trash: freedesktop spec (`files/`, `info/*.trashinfo`).

## 3. Download provenance

macOS: `com.apple.metadata:kMDItemWhereFroms` = binary plist array, usually (download URL, referrer); plus
`…kMDItemDownloadedDate`, `com.apple.quarantine` (quarantineparser.com; eclecticlight.co 2017-12-11).
**[P]** `~/Downloads/openclaw-integration.md`: quarantine `0083;6aff6b74;Safari;CA585254-…`
(flags;hex secs;agent;UUID); WhereFroms decoded to `['https://clawhub.ai/api/v1/skills/…',
'https://clawhub.ai/pskoett/skills/…']`. Working decode **[P]**: `xattr -px NAME F | xxd -r -p | python3 -c
'import plistlib,sys;print(plistlib.loads(sys.stdin.buffer.read()))'`; `plutil -p -` on the same pipeline
(scriptingosx 2017-08-08). `xattr -p` alone prints raw bytes. Indexed form: `mdls -name kMDItemWhereFroms`
**[P]**.

Coverage **[P]**: 8 top-level `~/Downloads` files → 3 WhereFroms, 3 quarantine, 2 DownloadedDate;
`mdfind 'kMDItemWhereFroms == "*"' | wc -l` = 3 and `…"*github*"` = 1 → Spotlight adds nothing; Chrome
`Default/History` has 0 `downloads` rows **[P]**. So "downloaded" is **inferred**: membership of
`~/Downloads` (or configured browser dir), xattrs when present, else birth/mtime; record the signal used.
`mv` within a volume preserves xattrs **[P]**; cross-volume third-party copy: **UNVERIFIED**.

Linux: no WhereFroms. `$XDG_DATA_HOME/recently-used.xbel` (freedesktop desktop-bookmark-spec, XBEL):
`Bookmark href added modified visited` + `applications`/`mime-type` — "opened", not "downloaded", GTK-only.
Signals: `~/Downloads`/`~/Desktop` membership, mtime (btime where available), partial files (`.crdownload`,
`.part` — **UNVERIFIED** here), inotify `IN_MOVED_TO` while watching (inotify(7), man7, 2026-12-17;
`inotify-tools` via apt). Firefox's `browser.download.dir`; Chrome default `~/Downloads` (**UNVERIFIED**).

## 4. Dedupe

**[P]** jdupes 1.31.3 (MIT, xxHash64 v2, `-j` JSON), fdupes 2.5.2 (MIT, no JSON), rmlint 2.11.0
(GPL-3.0-or-later, blake2b), fclones 0.35.0 (MIT); czkawka absent here, brew 12.0.2 (MIT CLI; Krokiet
GPL-3.0).

| tool | preview | act | notes |
|---|---|---|---|
| jdupes | `-m` summary, `-S` sizes, `-j` JSON | `-d`, `-N` | **no dry-run**; `-d -N` deleted 3 scratch files despite reading as preview **[P]**; `-B` reflink dedupe, `-L` hardlink |
| fdupes | `-m`, `-S` | `-d` | no dry-run, no JSON |
| rmlint | prints `rm`/`ls`; `-o sh:F`, `-o json:F`, `-o pretty:stdout` | run the generated script | `-c sh:hardlink` accepted, `--dedupe` (extent), `--is-reflink`, `-Y` replay, `-k/-K` tagged keep **[P]** |
| fclones | `group`, then `dedupe --dry-run` / `remove --dry-run` / `link --dry-run` | pipe `group` into `dedupe`/`remove`/`link --hard\|--soft` | `--format json`: `header.stats` + `groups[]` **[P]**; `--match-links` includes hardlink pairs |
| czkawka_cli | `dup -d DIR -D AEN -Q` | drop `-Q` | `-d` directory, `-D` keeper (`HARD` hardlinks), `-r` reference dir |

fclones order: size → path/id → prefix → suffix → full hash (`--skip-content-hash` for the cheap stages; its
README shows prefix/suffix producing false positives). rmlint ranks by size then hashes (`-p` paranoid).
**A plan must never stop at the cheap stage.** `fclones dedupe --dry-run` printed `mv …; cp -c …; rm …` per
file **[P]** — reflink dedupe, not deletion.

APFS **[P]**: `cp -c` cloned a 20 MB file (`cmp` identical, inodes differ); `du -k` reported 19,532 KB *each*
and 39,064 KB for the pair → `du` counts cloned blocks per file, so it is no space-saved metric. Linux:
`cp --reflink=auto` (btrfs/XFS), `rmlint --dedupe`. Hardlink = safe "delete" (one inode, undo by copying
back). Deletion: keep one per group, stay inside the reference dir, trash over unlink (`/usr/bin/trash` built
in on macOS 27 **[P]**; `gio trash` on Linux).

Install (2026-12-21): brew and nixpkgs ship all five; Debian 13 has rmlint 2.10.2, jdupes 1.28.0, fdupes
2.3.2, czkawka-cli 8.0.0 but **no fclones** (cargo or `nix shell`); Ubuntu 24.04 rmlint 2.9.0, jdupes 1.27.3,
fdupes 2.3.0.

## 5. Dataset organisation

`mlr --icsv --ojson cat s.csv` (miller 6.24.0, `nix shell nixpkgs#miller` **[P]**) emits one **JSON array**. `uvx --from csvkit csvjson s.csv` **[P]** emits `[{…}]` but infers integer keys as floats (`id` → `1.0`) unless `--no-inference`. `jq -e 'length==3'` validated **[P]**.

Availability (repology, 2026-12-21): miller 6.24.0 brew/nix, Debian 6.13.0, Ubuntu 6.11.0; csvkit 2.2.0
brew/nix, Debian 2.0.1; dasel 3.12.1 brew, 2.8.1 Debian; yq 4.55.1 brew (MIT); duckdb and qsv brew/nix/arch
only (MIT); `jq` at `/usr/bin` **[P]**. On-demand: `nix shell nixpkgs#miller` and
`uvx --from csvkit csvjson` both worked **[P]**; `pkgx`/`mise` absent **[P]** (2026 status **UNVERIFIED**).

Day grouping needs a named date source: CSV column (`mlr … put '$day = substr($ts,0,10)'`), filename, or mtime (`stat -f '%Sm' -t '%F'`); timezone is a decision (`ZDATECREATED` is UTC). Chunking: `split -l 1000 -d --additional-suffix=.csv`, `xargs -P "$(nproc)"`, GNU parallel (GPL-3.0). Atomic swap: build `dir.new/`, one `rename(2)` on the same filesystem; `renamex_np(2)` `RENAME_SWAP` (macOS man **[P]**), `renameat2(2)` `RENAME_EXCHANGE` (Linux man7, 2026-12-17); `mv` copies across devices (man mv). Validate: `jq -e . file` (exit status is the assertion), `python3 -m json.tool`, row-count equality before the swap.

## 6. Verification

Counts `find … | wc -l` before/after (Photos: DB/AppleScript count, §2.1); new-only via `touch -t … mark` +
`find -newer mark` **[P]**; identity `shasum -a 256` **[P]**; `diff <(sort a) <(sort b)` **[P]**; dedupe
`fclones group -f json | jq '.header.stats.redundant_file_count'` and `stat -f '%i %l'` (link count ≥ 2), not
`du`; undo: manifest + trash/hardlink, rmlint's `.sh` only if journaled.

## 7. Intent plan matrix

| intent | host signals | tools (licence; install) | pre / postconditions | dry run | undo |
|---|---|---|---|---|---|
| **1 photos → archive** | `~/Downloads` membership; WhereFroms/quarantine/DownloadedDate (3/8 **[P]**); UTI (`mdls`/`file`); `DateTimeOriginal`, fallback `ZDATECREATED`; `~/Pictures/*.photoslibrary` | `mv`; Photos `import` (osascript); `shortcuts run`; exiftool (Artistic/GPL; brew/nix/apt); `sips`, `mdls` | pre: TCC Automation; library path; originals present; same-volume move. post: dest +n, source −n, xattrs kept | import not dry-runnable → list files + target; `mv -n` into staging | manifest → reverse `mv`; Photos GUI delete → Recently Deleted |
| **2 CSV dump → JSON** | dir listing; header + date column; mtime; row count; array vs NDJSON; free space | miller (BSD-2), csvkit (MIT), jq, dasel (MIT) via brew/nix/apt; duckdb/qsv (MIT) brew/nix only; `split`/`xargs`; parallel (GPL-3.0) | pre: schema readable, every row dated, no collisions. post: `jq -e .`, totals equal, atomic swap | write `dir.new/`, validate, swap | keep `dir.orig`; swap back via manifest |
| **3 dedupe two folders** | roots, volumes, count + bytes, free space, reflink/hardlink support | fclones (MIT), rmlint (GPL-3.0), jdupes (MIT), czkawka_cli (MIT), fdupes (MIT) — install per §4 | pre: readable, reference dir chosen, no symlink traps. post: reference unchanged, redundant 0, survivor re-hashes | rmlint default; `fclones … --dry-run`; czkawka `-Q`; **never `jdupes -d`** | trash not unlink; manifest (path, hash) |

## 8. Sources (accessed 2026-12-21)

- Apple Support `guide/photos/pht5a3157c1d/mac` (2026-12-15); `guide/shortcuts-mac/apd455c82f02/mac`; `…/apdaf74d75a5/mac`.
- Apple Community 8577003, DOC-8931; macscripter 68736; alexwlchan.net (2023); tonkata.com/posts/apple-photos/.
- eclecticlight.co (2017-12-11) quarantine; quarantineparser.com; scriptingosx.com (2017-08-08).
- freedesktop.org wiki: desktop-bookmark-spec, xdg-user-dirs, trash-spec; askubuntu.com/q/504371; man7.org `inotify.7`, `rename.2` (2026-12-17).
- wiki.gnome.org `Apps/Shotwell/FAQ`, `Design/Apps/Photos/Storage`, `Projects/gvfs/doc`; docs.digikam.org `collections_settings.html`.
- fclones `fclones/README.md` (main); rmlint.readthedocs.io 2.11.0; czkawka `INSTRUCTION_CLI.md`; `--help` of jdupes, fdupes.
- exiftool.org (2026-12-18); repology API; `brew info --json=v2`; GitHub API: fclones MIT 2025-03-03, rmlint GPL-3.0 2026-11-12, jdupes MIT 2026-11-24, czkawka NOASSERTION (README: CLI/GUI MIT, Krokiet GPL-3.0).
