# File-type universes: what a program can seed from

Annex for review round 10 (2026-12-21). Probes 2026-12-21: macOS 27.3 (26C62), `file` 5.41, `gio` 2.90.3; Debian trixie (shared-mime-info 2.4-5+b2, `file` 5.46, glib 2.84.4, xdg-utils 1.2.1, File::MimeInfo 0.35); sid (smi 2.4-5+b4, `file` 5.47-4). Unmeasured = **UNVERIFIED**.

## 1 IANA Media Types

- Index `iana.org/assignments/media-types/media-types.xhtml` ("Last Updated 2026-12-17"); licence none stated (ICANN ToS in the footer). **No combined CSV** (`…/media-types.csv` → 404): export is per-type `<type>.csv`, columns `Name,Template,Reference`; **no extension data**.
- Counts: application 1,834 · audio 166 · font 6 · image 90 · message 27 · model 46 · multipart 17 · text 110 · video 97 = **2,393**.
- Procedure: "Expert Review for Vendor and Personal Trees", Standards Tree per **RFC 6838 §3.1**; experts Melnikov/Miller/Kucherawy. RFC 6838 = BCP 13, January 2013, obsoletes 4288; trees standards / vendor `vnd.` / personal `prs.` / unregistered `x.` (§3.1–3.4); template §5.6, suffix template §6.2.

## 2 shared-mime-info

- `gitlab.freedesktop.org/xdg/shared-mime-info`; tags 2.5.1 + 2.5 (2026-06-29), 2.4 (2023-11-12), 2.2 (2022-03-27). Spec `specifications.freedesktop.org/shared-mime-info-spec/latest/`.
- `COPYING` **GPL-2.0-or-later**, one data file (`freedesktop.org.xml.in`, 2.49 MB installed) → embedding is GPL; reading the host copy is not.
- XML: `<mime-type>` + `comment`, `acronym`, `expanded-acronym`, `generic-icon`, `glob pattern weight case-sensitive`, `magic priority`/`match type offset value`, `alias`, `sub-class-of`, `root-XML`, `treemagic`. Spec defaults: glob weight 50; magic priority 50 (max 100).
- **2.4 measured** (trixie, `mime.cache` 157,560 B): **908 types · 1,225 globs** (820 types) **· 507 magic blocks / 885 matches** (493 types) **· 323 aliases · 496 sub-class-of** (471 types) · 445 generic-icon · 30 root-XML · 12 treemagic · 37,362 comments in 58 languages. Cache: globs2 1,232 lines, magic 1,840, aliases 323, subclasses 496.
- globs2 = `weight:mime:pattern`; **50×1,190** of 1,232 dominate (rest 10–80); only 4 compound globs → an extension table in practice.
- **2.5.1 template**: 1,038 types, 1,441 globs, 657 magic, 1,664 matches, 351 aliases, 574 sub-class-of (install-level **UNVERIFIED**; sid = 2.4).
- Layout `/usr/share/mime/`: `packages/freedesktop.org.xml`, `globs2`, `magic`, `aliases`, `subclasses`, `mime.cache`, `treemagic`, `types/`, `XMLnamespaces`, `x-content/`; `update-mime-database` compiles.
- **GLib/GIO** reads `mime.cache`; `g_content_type_guess(filename,data,len,&uncertain)` is content-first with an uncertainty flag (docs.gtk.org/gio). **Qt/KDE**: QMimeDatabase "provided by the freedesktop.org shared-mime-info project"; where absent (macOS/Windows/iOS) Qt uses its own copy (doc.qt.io, 2026-12-21).
- `xdg-mime` 1.2.1 backend chain: kmimetypefinder5 → `gio info` → qtxdg-mat → `mimetype` (perl) → `file --mime-type`; with File::MimeInfo installed it used `mimetype` (glob-first), so xdg ≠ gio.

## 3 macOS UTIs

- `CoreTypes.bundle/Contents/Info.plist` (182,885 B): exported **768** + imported **474** = **1,242** distinct ids (250 public.*, 847 com.apple.*); 183 conforms-to targets, 47 roots; top parents `com.apple.graphic-icon` 219, `public.data` 129, `public.composite-content` 47; `UTTypeConformsTo` string or array.
- `UTTypeTagSpecification`: `public.filename-extension` 398/1,242; `public.mime-type` **192/1,242** (255 distinct MIME, 48 types >1); also `com.apple.ostype`, `com.apple.nspboard-type`. **No `UTTypePreferredMIMEType` key** — only `MIMETypeToExtensionMap` (89) and `public.mime-type`. Swift `preferredMIMEType`: nil for `public.c-source`, `public.c-header`, `public.delimited-values-text`; stale `application/x-yaml` for `public.yaml` (IANA: `application/yaml`).
- `UniformTypeIdentifiers.framework` (Swift `UTType`), `swiftc` probe: `UTType(filenameExtension:"ts")` → `public.mpeg-2-transport-stream`; `UTType.types(tag:"ts",.filenameExtension,nil)` → that id, `com.microsoft.typescript`, `org.videolan.mpeg-stream`, `io.iina.mpeg-stream`; `supertypes` walks the chain. No all-types enumerator found (**UNVERIFIED**).
- Unknown extensions → dynamic `dyn.ah62d4…` (dockerfile, parquet, sqlite, db, m4, rs); two encodings observed (`filenameExtension:` → `dyn.ah62d4…`, `types(tag:)` → `dyn.age80…`), algorithm **UNVERIFIED**; treat `dyn.*` as unknown.
- `lsregister -dump`: 267,841 lines / 24.5 MB / 4.3 s; 6,002 `uti:` lines, **2,839 distinct ids**, 5,864 `conforms to:`, 4,430 `tags:` (656 with MIME), 365 `dyn.*`; includes third-party types. No list-all flag; `-dump` is the enumeration.
- `mdls -name kMDItemContentType -name kMDItemContentTypeTree`: csv → `public.comma-separated-values-text` (tree includes `public.delimited-values-text`); Dockerfile → `public.data`; `.ts` → `public.mpeg-2-transport-stream`. LS/Spotlight state, not content.

## 4 libmagic and mime.types

- `github.com/file/file` tags FILE5_46–48; Magdir **362 files**; `magic.mgc` 7,275,224 B (macOS 5.41) / 10,655,712 B (sid 5.47); macOS sources 333 files, ~18,001 rule lines. Licence **BSD-2-Clause-alike**. `--mime-type`, `--mime-encoding` (separate), `--mime`, `-b`. python-magic 0.4.27 MIT.
- `/etc/apache2/mime.types` 783 types / 1,010 exts (Apache-2.0); nginx 80 / 108 (BSD-2-Clause); `/etc/mime.types` absent on macOS. Python mimetypes: 198 built-ins + 8 paths → 1,051 here (PSF-2.0). **mime-db 1.54.0** (2025-03-18, MIT): 2,522 entries, 1,015 with extensions, **1,291 pairs / 1,239 exts**; source 2,136 iana / 275 apache / 13 nginx / 98 null; **no magic field**. mime-types 3.0.2, mime 4.1.2 MIT.

## 5 Overlaps and collisions

- Union mime-db+smi+apache: **2,126 pairs / 1,835 exts**; 236 exts >1 MIME; 426 in all three; smi-only 585, mime-db-only 159; of 507 shared exts **204 disagree**.
- Disagreeing sources: `.ts`, `.rs`, `.yaml`, `.h`, `.c/.cpp`, `.m4`, `.pl`, `.tsx`; unmapped: `.db`, `.wal`, `.avro` (parquet IANA-only). §(e).
- Precedence: content magic > declared UTI > smi magic > smi glob weight > filename rule > ext tables > linguist. Keep candidates + evidence, never one string.

## 6 Editors

- linguist `languages.yml` (MIT, v9.8.2 2026-12-09): **869 languages** (589 programming, 190 data, 72 markup, 18 prose); `tm_scope`/`ace_mode`/`language_id` 869 each, `color` 726, `extensions` 819 (**1,791 entries / 1,520 distinct**), `aliases` 273, `codemirror_mode` 310, `codemirror_mime_type` 311, `filenames` 112 (443 entries; `Dockerfile`, alias `Containerfile`), `wrap` 30.
- VS Code ids = `contributes.languages[].id` per extension `package.json`; docs list **72** (2026-12-21); full set **UNVERIFIED**. Neither is a MIME authority: `.ts` is TypeScript there.

## 7 HTTP Content-Type

RFC 9110 (June 2022) §8.3 Content-Type, §8.3.1 Media Type (`type "/" subtype *( OWS ";" OWS parameter )`), registered in IANA. Extension-only breaks: no extension (Dockerfile), wrong extension, table disagreement (Apache 783 vs nginx 80; `text/yaml` vs `application/yaml`; `.ts` served as video; `.md` is `text/markdown`, RFC 7763), libmagic's own guesses (`a.ts` → `application/javascript`). Return `(mime, confidence, evidence, alternatives)`.

## (a) Source table

| Source | Format, count (measured), licence | Local path | Fetch, cadence |
|---|---|---|---|
| IANA media types | 9 CSVs, 2,393, none stated | — | `…/media-types/<type>.csv`, continuous (page 2026-12-17) |
| shared-mime-info | XML+cache, 2.4: 908/1,225/507/496/323; 2.5.1: 1,038, GPL-2.0-or-later | `/usr/share/mime/{globs2,magic,aliases,subclasses,mime.cache}` | gitlab / distro, yearly |
| macOS UTIs | plist+LS db, 1,242 declared / 2,839 dumped, Apple system data | `CoreTypes.bundle/Contents/Info.plist`; `lsregister -dump` | local, with OS updates |
| libmagic | mgc + Magdir, 362 files, 7.3/10.7 MB, BSD-2-Clause-alike | `/usr/share/file/magic.mgc`, Linux `/usr/lib/file/magic.mgc` | file/file, 2–3/yr |
| Apache mime.types | text, 783 types/1,010 exts, Apache-2.0 | `/etc/apache2/mime.types` | httpd, with httpd |
| nginx mime.types | text, 80/108, BSD-2-Clause | `/etc/nginx/mime.types` | nginx, rare |
| mime-db | JSON, 2,522 entries/1,291 pairs, MIT | npm | npm/CDN, 1.54.0 2025-03 |
| Python mimetypes | stdlib, 198 built-ins, PSF-2.0 | stdlib | CPython |
| linguist | YAML, 869 langs/1,791 exts/443 filenames, MIT | `lib/linguist/languages.yml` | repo, monthly |

## (b) Merged record

```
id           canonical MIME, or "filename:<name>"
mime         [aliases, legacy x- types]
extensions   [{ext, weight, source}]
magic        [{offset, pattern|mask, type, priority, source}]
subclass_of  [mime]
uti          {id, conforms_to[], tags[], dynamic:false}
filename     [Dockerfile, Makefile, Containerfile]
description  acronym, generic_icon
language     {linguist, vscode_ids[], tm_scope, codemirror_mime}
category     text|data|code|image|audio|video|archive|model|inode|message
view         {default: table|source|rendered|hex|media, binary}
tools        {inspect, convert, query, validate}
evidence     {magic|uti|glob|filename|ext}
```

## (c) Precedence and ambiguity

Score every signal, never short-circuit: (1) libmagic / smi magic — high, honour `uncertain`; (2) declared OS type — high if declared, **zero for `dyn.*`/`public.data`**; (3) smi glob weight; (4) exact filename; (5) external tables. Ordered candidates: `.ts` → MPEG-TS if 0x47 every 188 B, else TypeScript with `video/mp2t` flagged *wrong table*; `.h` → `text/x-chdr` unless C++ tokens; `.db` → sqlite if `SQLite format 3\0`. Show `TS (video/mp2t or text/x-typescript)`, not one MIME.

## (d) Seed strategy

- **Build**: compiled, deduped index from vendored snapshots — IANA CSVs (names), mime-db 1.54.0 (ext→mime), nginx + Apache mime.types, linguist (ext/filename→language), plus hand rules for headers that matter (SQLite, PAR1, ZIP, gzip, PNG, PDF, WAL `377f0682`), a few hundred KB. **Do not embed** smi XML (GPL) or `magic.mgc`; read host copies, or ship an optional data pack with the licence recorded (round-10 policy).
- **Runtime, macOS**: CoreTypes.plist (1,242, instant) + `mdls`/`UTType` per file; `file` 5.41; `gio` only via Homebrew glib; **no `/usr/share/mime`**. `lsregister -dump`: 4.3 s / 24 MB → refresh on LS database change, cached.
- **Runtime, Linux**: parse `/usr/share/mime/{globs2,magic,aliases,subclasses}` (or 157 KB `mime.cache`); `gio info`, `file`, `/etc/mime.types`.
- IANA/mime-db/linguist have no OS source: version-stamp the index, update on release.

## (e) Worked examples

| # | File | MIME | smi 2.4 | libmagic 5.46 | UTI (27.3) | language | view |
|---|---|---|---|---|---|---|---|
| 1 | `a.md` | `text/markdown` (RFC 7763) | glob 50, sub-class text/plain, alias text/x-markdown | `text/plain` | `net.daringfireball.markdown` | markdown | rendered+source |
| 2 | `a.db`, `a.db-wal` | `application/vnd.sqlite3`; WAL none | magic `SQLite format 3`@0; no WAL rule | vnd.sqlite3; WAL octet | dyn | — | table (sqlite3) |
| 3 | `a.csv` | `text/csv` (RFC 4180) | glob 50 | `text/plain` | `public.comma-separated-values-text` | csv | table |
| 4 | `a.tsv` | `text/tab-separated-values` | glob 50 | `text/plain` | `public.tab-separated-values-text` | tsv | table |
| 5 | `a.yaml` | `application/yaml` (RFC 9512) | magic `%YAML`@0, globs 50, alias x-yaml | `text/plain` | `public.yaml` (MIME tag x-yaml) | yaml | source/tree |
| 6 | `Dockerfile` | none | none | `text/plain` | `public.data` | dockerfile (filename) | source |
| 7 | `a.json` | `application/json` (RFC 8259) | magic + glob 50 | `application/json` | `public.json` | json | tree |
| 8 | `a.parquet` | `application/vnd.apache.parquet` (IANA only) | none | "Apache Parquet" (PAR1…PAR1); mime octet | dyn | none | table |
| 9 | `a.ts`, `mpeg.ts` | `video/mp2t` (wrong for TS) | globs 50 for mp2t **and** trolltech | TS → `application/javascript`; MPEG → `video/MP2T` | `public.mpeg-2-transport-stream` (+`com.microsoft.typescript`) | typescript | source |
| 10 | `a.h` | `text/x-chdr` (mime-db: text/x-c) | glob 50 | `text/x-c` | `public.c-header` | c/c++ ambiguous | source |

WAL: DB header is 16 bytes `SQLite format 3\0`; WAL starts `377f0682` (12,392 B); **no source maps `.db-wal`** → sibling rule (`a.db` exists + suffix `-wal`/`-shm`/`-journal`).

## Proposed verification rows

For `verification-log.md` (`| V<n> | claim | verdict | evidence | annex § |`). The log reached V212 from a concurrent pass; rows are numbered V213+ and should be renumbered at fold time.

- V213 IANA exports one CSV per top-level type; combined CSV 404 — verified — curl 2026-12-21 — §1
- V214 2,393 IANA media-type registrations — verified — CSV rows — §1
- V215 smi 2.4: 908 types, 1,225 globs, 507 magic blocks, 496 sub-class-of, 323 aliases — verified — XML parse, trixie + sid — §2
- V216 smi 2.5.1: 1,038 types — verified from template only, no packaged install — §2
- V217 smi is GPL-2.0-or-later, single data file — verified — COPYING, Debian copyright — §2
- V218 CoreTypes declares 1,242 UTIs (768 + 474) — verified — plist, macOS 27.3 — §3
- V219 Only 192/1,242 UTIs carry `public.mime-type`; no UTTypePreferredMIMEType key — verified — plist scan — §3
- V220 `lsregister -dump` → 2,839 distinct UTIs in 4.3 s — verified — macOS 27.3 — §3
- V221 `UTType(filenameExtension:"ts")` = `public.mpeg-2-transport-stream` — verified — swiftc probe — §3
- V222 Unknown extensions yield `dyn.*` UTIs — verified — swiftc probe — §3
- V223 mime-db 1.54.0 = 2,522 entries / 1,291 pairs, no magic field — verified — npm db.json — §4
- V224 libmagic: `.ts` source → `application/javascript` — verified — file 5.46 — §5, §e
- V225 smi maps `.ts` to both mp2t and trolltech — verified — globs2 — §5
- V226 Union = 2,126 pairs / 1,835 exts; 236 colliding exts — verified — computed — §5
- V227 xdg-mime 1.2.1 picks backend by chain; used `mimetype` over gio — verified — debug trace — §2
- V228 linguist = 869 languages / 1,791 ext entries / 443 filenames — verified — languages.yml — §6
- V229 VS Code docs list 72 ids; full contributed set unverified — partial — docs page — §6
- V230 libmagic sees "Apache Parquet" but mime = application/octet-stream — verified — file 5.46 — §e
- V231 No source maps `.db-wal` — verified — all tables + file — §e
- V232 Qt bundles its own shared-mime-info copy without a system one — verified — Qt docs — §2