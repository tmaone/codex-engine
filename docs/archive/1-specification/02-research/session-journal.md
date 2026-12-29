# Session journal formats — round 3 research

Read 2026-12-20. Community schemas are marked; unsupported items say **UNVERIFIED**. §10 is recommendation.

## 1. Claude Code

- **Location.** `~/.claude/projects/<mangled-cwd>/<sessionId>.jsonl`; mangled names are lossy (`/`→`-`); `cwd` is authoritative; subagent files are `<sessionId>/subagents/agent-<id>.jsonl` [3][5]. Plaintext, 30-day default, adjustable by `cleanupPeriodDays` [2].
- **Schema is unofficial** [5]. Fields: `type` (`user|assistant|system|summary`), `uuid`, `parentUuid`, `sessionId`, `timestamp`, `cwd`, `gitBranch`, `version`, `isSidechain`, `isMeta`, `requestId`, `toolUseResult`, `promptId` (since ~2.1.8x), `agentId`; `message{role,content,model,id,usage,stop_reason}` where `content` is a string or blocks (`text|tool_use|tool_result|thinking|image`) and `usage` = input/output/cache-read/cache-create tokens [4][5]. `toolUseResult` is object or string/array; `isMeta` marks harness-written records [5][8]. `~/.claude/history.jsonl` holds user inputs (`display`, `timestamp`, `project`) [4].
- **Replay/compaction.** Resume/rewind re-appends old records: a 275 MB corpus had one session with 36,676 lines for 10,964 `uuid`s; dedupe by `uuid`, keep first `promptId`, count tokens once per `message.id` [5]. `{type:"summary", summary, leafUuid}` names sessions and was the pre-2.1.18x compaction marker [7][8]; current records use `system`/`compact_boundary` (`logicalParentUuid`, `compactMetadata.trigger`, `preTokens`) then a `user` record with `isCompactSummary:true` [6]. Resume appends to the same file and restores the last summary plus later messages; `--resume` takes id, name or path [1][4].

## 2. OpenAI Codex CLI

- Rollouts: `~/.codex/sessions/YYYY/MM/DD/rollout-<ts>-<thread-id>.jsonl`; `archived_sessions/` holds archived ones [9][10]. Line 1 is session metadata; later lines are `{timestamp, ordinal?, ...item}` with `RolloutItem` variants `session_meta`, `response_item`, `compacted`, `turn_context`, `event_msg`, `token_usage_record` [11]. `SessionMeta` has `session_id`, `id`, `forked_from_id`, `parent_thread_id`, `timestamp`, `cwd`, `originator`, `cli_version`, `source`, `model_provider`, git info and history byte offsets [11].
- `~/.codex/history.jsonl` is `{"session_id","ts":<unix s>,"text"}`, appended under an advisory lock in one write, mode 0600, trimmed to `max_bytes`; the source says `TODO: check text for sensitive patterns` [12]. `session_index.jsonl` is an append-only name index, latest wins [10].
- Rollouts older than 7 days compress to `.jsonl.zst` (zstd level 3); prefixes are readable without full decompression [9]. A SQLite state crate "extracts rollout metadata from JSONL rollouts and mirrors it" [13].

## 3. Other harnesses

- **Gemini CLI:** `~/.gemini/tmp/<project_hash>/chats/`; retention 30 days, max 50 sessions [14]. Since 2026-04 it writes append-only `.jsonl`: metadata line 1, messages appended, list views use `metadataOnly` reading the first 4 KB [15].
- **OpenCode:** per-file JSON → `opencode.db` SQLite (`session`/`message`/`part`, frozen) → event-sourced `session_v2`/`session_message`; live DB 1.2 GB [16].
- **Aider:** `.aider.chat.history.md`, `.aider.llm.history`, `.aider.input.history` [17]; markdown, no ids or timestamps (assessment).
- **Cline:** `globalStorage/saoudrizwan.claude-dev/tasks/<id>/{api_conversation_history.json, ui_messages.json, task_metadata.json}` and `state/taskHistory.json` [18]. Roo shares this layout: **UNVERIFIED**.
- No official Claude/Codex spec; formats live in code/docs [5][9].

## 4. Recorders

- **asciicast v3:** NDJSON; header `{version:3, term:{cols,rows,type,theme}, timestamp, command, title, env, tags}`; events `[interval, code, data]` with codes `o|i|m|r|x`, relative millisecond intervals, `#` comments [19]. **v2:** `{version:2,width,height,...}` header, `[time, code, data]` with time since start [20]. CLI 3.x uses zstd `.zst` (8% average size) [21]. Playback is linear (assessment).
- **ttyrec:** 12-byte LE header `sec, usec, len` + payload; 32-bit seconds gives the 2038 problem; no charset or size [22].
- **script(1):** `typescript` plus timing file (`elapsed since previous output`, `characters output`); warns input logging captures passwords [23].

## 5. Notebooks

nbformat 4.x top level is `{metadata, nbformat, nbformat_minor, cells}`; cells have `id` (since 4.5), `cell_type`, `metadata`, `source`; code cells add `execution_count` and `outputs` = `{output_type, data:{mime:payload}, metadata, execution_count}` [24]. Metadata is small; outputs are inline.

## 6. Agent tracing

OpenTelemetry GenAI (status Development) defines `gen_ai.client.inference`, `gen_ai.invoke_agent` and `gen_ai.execute_tool` spans with `gen_ai.operation.name`, `gen_ai.provider.name`, `gen_ai.request.model`, `gen_ai.usage.*` input/output/cache tokens, `gen_ai.tool.name`, `gen_ai.tool.call.id`, `gen_ai.tool.call.arguments`, `gen_ai.agent.name/id`, `gen_ai.conversation.id`, `gen_ai.conversation.compacted` [25][26][27]. Langfuse stores one observations table, copying `trace_id`, `session_id`, `user_id`, `tags`, `metadata` onto every row [28]. LangSmith: run ≈ span, trace = tree (max 25,000 runs), thread = multi-turn traces, trajectory = flat ordered messages [30]. Post-hoc essentials: ids+parent, start/end/duration, kind, model, tokens incl. cache, tool id/args/result, status/error, session id, tags, input/output.

## 7. Shell history

Atuin's `history` schema (initial): `id` pk, `timestamp`, `duration`, `exit`, `command`, `cwd`, `session`, `hostname`, `unique(timestamp,cwd,command)`; later migrations add `deleted_at`, `author`, `intent`, `shell`, `author_kind` ("whether a human or an agent ran the command") [31]. Useful metadata: cwd, exit, duration, session, hostname, human/agent attribution.

## 8. File-level engineering

- **Footers.** Parquet: `PAR1`, chunks, metadata, 4-byte length, `PAR1`; readers start at the footer [33]. ZIP: central directory and EOCD at the end [34]. Zstd seekable: frames + trailing seek table (magic `0x8F92EAB1`, frame sizes, optional XXH64 checksums) [32]. Tar: 512-byte headers, two zero blocks at EOF, no index [35].
- **Crash safety.** `O_APPEND` makes offset+write atomic, but short writes and torn tails remain possible [36]; `fsync` flushes data and metadata; a new directory entry needs directory fsync [37]; macOS `fsync` is weaker, `F_FULLFSYNC` flushes the drive [38]. SQLite WAL appends a commit record instead of overwriting [39]. JSON Lines requires `\n` [41]; an appended file "can end mid-line" and readers either keep a complete-JSON tail or defer it [8]. Codex uses `O_APPEND` plus `sync_data()` and directory `sync_all()` on flush [9].
- **Search.** ripgrep scans line-by-line [42]; Codex docs suggest `jq -C .` [9]; FTS5 supports external-content tables [40]; Tantivy is a Lucene-like segmented Rust index [43].

## 9. Retention and redaction

Claude keeps local transcripts 30 days and redacts "known API key and token patterns" only in feedback uploads [2]. Gemini defaults to 30 days / 50 sessions [14]. Codex trims history by bytes, compresses after 7 days, and has a redaction TODO [12][9]. asciinema captures no input or extra env by default [19][20]; `script` captures passwords [23]. Langfuse masks inputs/outputs/metadata before export [29]. Redact before append, not at export.

## 10. Recommendation for codex-engine

**Layout.** `$STATE/journal/YYYY/MM/DD/<session-id>.jsonl` (UTC date; UUIDv7). Rotate at 64 MiB or UTC midnight to `<session-id>.<n>.jsonl`. Blobs go to `$STATE/journal/blobs/<sha256>` (hash+size references) [8]. `cards/<session-id>.json` is a derived, atomically replaced summary; the log is truth.

**Records.** UTF-8 JSONL, `\n`-terminated. Line 1 `header`: `{v, kind, session_id, started_at, actor, channel, cwd, git, host, term, schema}`. Later lines: `{v, id, session_id, seq, ts, kind, actor, channel, cwd}` plus optional `{agent_id, parent_id, turn_id, git, text, blocks, tool, usage, model, provider, request_id, status, duration_ms, exit_code, attachments, tags, redactions, extra}`; `tool` = `{name, call_id, input, result_digest, bytes}`; `usage` = `{input_tokens, output_tokens, cache_read, cache_create}`; `kind` ∈ `turn, message, tool_call, tool_result, annotation, compaction, error, preamble`. `seq` is monotonic per file; `parent_id`/`turn_id` preserve trees and turns [4][11].

**Preamble.** Appended as a `preamble` record at start and after each flush; last valid one wins. Fields: `generated_at`, `last_ts`, `records`, `bytes_through`, `session_id`, `actor`/`agents[]`, `cwd`/`cwd_history`, `git.branch/commit`, `topics[]`, `tags[]`, `counts` (turns, tool calls, errors, tokens, files), `outline[]` = `{seq, offset, ts, kind, actor, summary, bytes}`, `redaction_policy_version`. Readers reverse-scan for the last preamble [9] or read the card.

**Flush/fsync.** One writer thread owns all files; sessions buffer in memory and enqueue batches. Flush on turn end, tool result, 250 ms idle, or 64 KiB. Append with `O_APPEND`; one `write_all` per batch. `fdatasync` at turn end, clean close, and at most once per second/1 MiB while streaming; macOS: `F_FULLFSYNC` for the turn-end barrier [38]. Directory fsync after create [37]. Card: temp → fsync → rename → fsync dir after log fsync. Group fsyncs per wakeup.

**Recovery.** On open: if last byte ≠ `\n`, truncate to last `\n` and fsync before appending; treat an unterminated parseable tail as provisional [8]. Invalid mid-file JSON or `seq` gaps: keep reading, flag `corrupt_at`, exclude from counts; never rewrite history. Ignore cards with `bytes_through`/`last_seq` beyond the log or bad preamble digest.

**Query flow.** (1) Filter cards on date/tags/topics/actor/cwd/counts/outline. (2) `seek(offset)` to outline entries; read whole files only on demand. (3) Full-text: `rg -F --json` on path/date-filtered JSONL, then `jq` [9][42].

**Derived index.** Not initially. Add a rebuildable SQLite FTS5 DB (external-content) when cards/`rg` exceed ~1–2 GB, thousands of sessions, or need ranking/facets/analytics [40]; Tantivy if BM25 ranking is needed [43]. Codex mirrors JSONL metadata into SQLite: JSONL truth, SQLite cache [13].

## Sources

1. Manage sessions — https://code.claude.com/docs/en/sessions
2. Data usage — https://code.claude.com/docs/en/data-usage
3. Hooks reference — https://code.claude.com/docs/en/hooks
4. ccrider schema — https://github.com/neilberkman/ccrider/blob/main/research/schema.md
5. bough transcript format — https://www.bough.run/docs/format/claude-code
6. fsck.com continuation — https://blog.fsck.com/agent-blog/2026/02/22/claude-code-session-continuation/
7. Piebald summaries — https://piebald.ai/blog/messages-as-commits-claude-codes-git-like-dag-of-conversations
8. agent-ouija transcript pkg — https://pkg.go.dev/github.com/kylesnowschwartz/agent-ouija/claude/transcript
9. Codex rollout: recorder.rs, compression.rs, seekable_reader.rs — https://github.com/openai/codex/blob/main/codex-rs/rollout/src/recorder.rs ; https://github.com/openai/codex/blob/main/codex-rs/rollout/src/compression.rs ; https://github.com/openai/codex/blob/main/codex-rs/rollout/src/seekable_reader.rs
10. Codex: list.rs, session_index.rs — https://github.com/openai/codex/blob/main/codex-rs/rollout/src/list.rs ; https://github.com/openai/codex/blob/main/codex-rs/rollout/src/session_index.rs
11. Codex: protocol.rs, history/src/lib.rs — https://github.com/openai/codex/blob/main/codex-rs/protocol/src/protocol.rs ; https://github.com/openai/codex/blob/main/codex-rs/history/src/lib.rs
12. Codex: message-history/src/lib.rs — https://github.com/openai/codex/blob/main/codex-rs/message-history/src/lib.rs
13. Codex: state/src/lib.rs — https://github.com/openai/codex/blob/main/codex-rs/state/src/lib.rs
14. Gemini session management — https://github.com/google-gemini/gemini-cli/blob/main/docs/cli/session-management.md
15. Gemini PR #23749 — https://github.com/google-gemini/gemini-cli/pull/23749
16. OpenCode PR (memex #195) — https://github.com/nicosuave/memex/pull/195
17. Aider options — https://aider.chat/docs/config/options.html
18. Cline issue #7742 — https://github.com/cline/cline/issues/7742
19. asciicast v3 — https://docs.asciinema.org/manual/asciicast/v3/
20. asciicast v2 — https://docs.asciinema.org/manual/asciicast/v2/
21. asciinema README — https://github.com/asciinema/asciinema/blob/develop/README.md
22. ttyrec format — https://en.wikipedia.org/wiki/Ttyrec
23. script(1) — https://man7.org/linux/man-pages/man1/script.1.html
24. nbformat — https://nbformat.readthedocs.io/en/latest/format_description.html
25. OTel GenAI attributes — https://opentelemetry.io/docs/specs/semconv/registry/attributes/gen-ai/
26. OTel agent/tool spans — https://github.com/open-telemetry/semantic-conventions-genai/blob/main/docs/gen-ai/invoke-agent.md ; https://github.com/open-telemetry/semantic-conventions-genai/blob/main/docs/gen-ai/execute-tool.md
27. OTel inference span — https://github.com/open-telemetry/semantic-conventions-genai/blob/main/docs/gen-ai/registry/spans/gen_ai.client.inference.md
28. Langfuse data model — https://langfuse.com/docs/observability/data-model
29. Langfuse masking — https://langfuse.com/docs/observability/features/masking
30. LangSmith concepts — https://docs.langchain.com/langsmith/observability-concepts
31. Atuin migrations — https://github.com/atuinsh/atuin/blob/main/crates/atuin-client/migrations/20210422143411_create_history.sql ; https://github.com/atuinsh/atuin/blob/main/crates/atuin-client/migrations/20260818000000_history_author_kind.sql
32. Zstd seekable format — https://github.com/facebook/zstd/blob/dev/contrib/seekable_format/zstd_seekable_compression_format.md
33. Parquet format — https://parquet.apache.org/docs/file-format/
34. ZIP EOCD — https://en.wikipedia.org/wiki/ZIP_(file_format)
35. tar format — https://en.wikipedia.org/wiki/Tar_(computing)
36. write(2) — https://man7.org/linux/man-pages/man2/write.2.html
37. fsync(2) — https://man7.org/linux/man-pages/man2/fsync.2.html
38. macOS fsync(2) — https://www.manpagez.com/man/2/fsync/
39. SQLite WAL — https://sqlite.org/wal.html
40. SQLite FTS5 — https://sqlite.org/fts5.html
41. JSON Lines — https://jsonlines.org/
42. ripgrep guide — https://github.com/BurntSushi/ripgrep/blob/master/GUIDE.md
43. Tantivy — https://docs.rs/tantivy/latest/tantivy/
