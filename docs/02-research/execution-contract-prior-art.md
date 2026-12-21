# Execution contracts and result chains: prior art

Round-11 annex, 2026-12-21; sources read live that day. **[U]** = not re-verified.

## 1 Workflow and plan schemas

- **ASL** (states-language.net/spec.html, page 2025-03-31): `StartAt`, `States`, `QueryLanguage`
  JSONPath/JSONata; states Task, Choice, Parallel, Map,
  Wait, Pass, Succeed, Fail. Task: `Resource`, `Parameters`/`Arguments`, `ResultSelector`, `ResultPath`
  (default `$` replaces input), `OutputPath`, `TimeoutSeconds`, `HeartbeatSeconds`. Retry:
  `ErrorEquals`, `IntervalSeconds` 1, `MaxAttempts` 3, `BackoffRate` 2.0, `MaxDelaySeconds`,
  `JitterStrategy`. Catch: `ErrorEquals`, `Next`, `ResultPath`. `Assign` variables. Map:
  `ItemReader`, `ItemProcessor`, `ItemBatcher`, `MaxConcurrency` (0 = unbounded),
  `ToleratedFailureCount`, `ToleratedFailurePercentage`, `ResultWriter`.
- **Temporal** (docs.temporal.io): deterministic workflow code; activity timeouts
  ScheduleToClose/StartToClose/ScheduleToStart, heartbeat; RetryPolicy (initial 1 s, coefficient
  2.0, max 100×initial, attempts ∞, `nonRetryableErrorTypes`). `WorkflowId` unique per Namespace:
  reuse AllowDuplicate (default)/AllowDuplicateFailedOnly/RejectDuplicate/TerminateIfRunning;
  open-id conflict UseExisting/TerminateExisting. Signals, queries, updates, ContinueAsNew,
  child workflows, SAGA compensation [U]. History cap 51,200 events or 50 MB (warn 10,240/10 MB).
- **Argo** (readthedocs fields, "latest"): `activeDeadlineSeconds`, `parallelism`, `onExit`,
  `hooks`, `synchronization`; nested step lists or DAG `dependencies` +
  `failFast`; `retryStrategy{limit (excludes first run), retryPolicy, backoff{duration,factor,
  cap,maxDuration}, expression}`. Semaphores: workflow-level holds to workflow end, template-level
  releases at template end even after retries; mutex = limit 1; size in a ConfigMap;
  `withItems`/`withParam` loops [U].
- **Airflow** (3.4.1 docs, 2026-12-11): `retries`, `retry_delay`, `retry_exponential_backoff`,
  `execution_timeout`, `trigger_rule`, pool slots, `priority_weight`, `depends_on_past`. Trigger rules:
  all_success (default), all_failed, all_done, one_success, one_failed,
  none_failed, none_skipped, none_failed_min_one_success, always. States include skipped,
  upstream_failed, deferred, up_for_retry, queued. New Retry Policies: exception rules, chains,
  `RESCHEDULE` (wait without spending a retry). DAG: schedule, catchup, max_active_runs,
  max_active_tasks, dagrun_timeout; `expand` mapping ≤ 1024 [U]. 3.0 GA 2025-04-22.
- **GitHub Actions** (workflow syntax docs): `needs` (implicit success; failure cascades unless
  `if: always()`), `if` with success()/failure()/always()/cancelled(), `strategy.fail-fast`
  (default true), `max-parallel`, `matrix.include/exclude`, `continue-on-error`,
  `timeout-minutes` (job default 360, step max 360), `concurrency{group, cancel-in-progress}`,
  matrix ≤ 256 jobs [U].
- **K8s Job/CronJob** (concepts docs, text cites v1.38): `completions`, `parallelism`,
  `completionMode` NonIndexed|Indexed, `backoffLimit` 6, `backoffLimitPerIndex` +
  `maxFailedIndexes` (`status.failedIndexes`, `completedIndexes`), `podFailurePolicy`,
  `successPolicy`, `activeDeadlineSeconds` (kills pods;
  beats backoffLimit; `DeadlineExceeded`), `ttlSecondsAfterFinished`, `suspend`. CronJob
  `concurrencyPolicy` Allow (default)/Forbid (skip)/Replace, `startingDeadlineSeconds`, history
  limits 3 and 1.
- **Nomad** (job-specification): `restart{attempts, delay, interval, mode fail|delay}` (batch
  3/15 s/24 h); `reschedule{attempts, interval, delay, delay_function constant|exponential|
  fibonacci, max_delay, unlimited}` (service unlimited, cap 1 h); `update{max_parallel,
  health_check, min_healthy_time, healthy_deadline, progress_deadline, auto_revert,
  auto_promote, canary, stagger}`; lifecycle, periodic, dispatch [U].
- **WDL** (openwdl.org): 1.3.0 (2026-01-12) adds else-if, enums, `task.previous`; **1.4.0
  (2026-12-09)** adds `validation` blocks on inputs and outputs — Boolean condition + error
  message; input validation never retries; output validation failure retries unless
  `retry_on_validation_failure: false`. Closest prior art to postconditions; shape
  `task{input, command, output, requirements, hints}`, `workflow{input, call, scatter, if,
  output}` [U].
- **CWL 1.2.1** (commonwl.org/v1.2/Workflow.html): step `run, in, out, scatter, scatterMethod,
  when`; outcomes success, temporaryFailure (may retry), permanentFailure (may abort); workflow
  status = worst step [U].
- **Celery** protocol v2 headers: task, id, root_id, parent_id, group, eta, expires, retries,
  timelimit (soft, hard); body `(args, kwargs, embed{callbacks, errbacks, chain,
  chord})`; correlation_id = task id. **RQ**: timeout, result_ttl 500 s, failure_ttl 1 y, ttl
  (max queue time), depends_on (deferred), `stopped` never retried. **BullMQ**: attempts, backoff
  fixed/exponential/custom (retries keep priority), stalled jobs, jobId dedupe, flows [U].

## 2 Envelopes, transport, streams

- **JSON-RPC 2.0** (jsonrpc.org, 2010 [U day]): `{jsonrpc:"2.0", method, params, id}` → `result`
  or `error{code, message, data}`; notifications omit `id`; batch may run concurrently in any
  order; codes −32700…−32603, −32000…−32099.
- **gRPC**: unary and three streaming shapes; deadline → `DEADLINE_EXCEEDED` (4); plus CANCELLED,
  RESOURCE_EXHAUSTED, FAILED_PRECONDITION, ABORTED, UNAVAILABLE. Docs: deadline may
  expire after the call *succeeded* — the origin of "uncertain".
- **MQTT 5.0** (OASIS Standard, 2019-03-07 [U]): QoS 0 at-most-once, 1 at-least-once, 2
  exactly-once; session/message expiry, reason codes, will.
- **NATS**: request uses a unique inbox reply subject, first reply wins; `NATS_NO_RESPONDERS`
  immediately; JetStream ack wait, max deliver, `Nats-Msg-Id` dedupe [U].
- **HTTP `Idempotency-Key`** (draft-ietf-httpapi-idempotency-key-header, Nov 2026, expires
  2027-05-25): UUID v4 recommended; resource defines expiry; optional request *fingerprint*
  detects key reuse with a different payload.
- **Large results**: `GetExecutionHistory` `nextToken`; inline payloads flagged `truncated`;
  k8s `limit`+`continue`; Argo/S3 artefacts by URI.

## 3 Result formats

- **Step Functions**: ordered events `{id, previousEventId, type, timestamp, details}` — state
  entered/exited, TaskScheduled/Started/Succeeded/Failed/TimedOut, execution
  Started/Succeeded/Failed/Aborted/TimedOut; 90-day retention after close; Standard fails at
  25,000 events, Express logs to CloudWatch.
- **Temporal**: append-only `HistoryEvent` list (`eventId`, `eventType`), and replay source.
- **GitHub check runs**: status queued/in_progress/completed, conclusion (success, failure,
  cancelled…), `output{title, summary, text, annotations[]}` with
  `{path, start_line, end_line, annotation_level notice|warning|failure, message}`; ≤ 50
  annotations per request, appended over updates.
- **Terraform plan JSON**: `format_version`, `prior_state`, `resource_changes[].change{actions, before, after,
  after_unknown, replace_paths}`,
  `output_changes`, `checks`, plus `applyable`, `complete`,
  `errored` (plan cannot be applied; planned actions explain why).
  `-detailed-exitcode`: 0 none, 1 error, 2 changes. Saved plan holds config, values, variables
  in cleartext.
- **Kubernetes**: `conditions[]{type, status, reason, message, lastTransitionTime,
  observedGeneration}`; Job Complete/Failed/Suspended with reasons BackoffLimitExceeded,
  DeadlineExceeded; per-index failed/completed lists.
- **Ansible**: recap counters ok/changed/unreachable/failed/skipped/rescued/ignored; check mode
  reports would-be changes, unsupported modules do nothing; `--diff` before/after,
  disabled per task for secrets.

## 4 Conflict: locks, leases, queues

- **etcd** (v3.7 docs): transactions are `If/Then/Else` compares on VERSION/CREATE/MOD/VALUE;
  leases carry a TTL and expire without keepAlive; mutexes = lease + revision [U].
- **Kubernetes**: stale `resourceVersion` on PUT/PATCH → **409 Conflict** on stale reads;
  server-side apply tracks field ownership [U].
- **git**: `index.lock` exclusive, second writer fails [U]. **Queueing**: Postgres `SKIP
  LOCKED`, `flock(2)`, dpkg locks; apt `-s` simulates with locking off.
- **Declared conflict**: systemd `Conflicts=` stops the other; a transaction starting both
  fails or drops the non-required job; if neither is required the conflicting unit wins;
  CronJob Forbid/Replace; Temporal UseExisting/TerminateExisting; Argo semaphores;
  Airflow pools.
- **Satisfiability prior art is thin**: Terraform plan evaluates refreshed state and reports
  applyable/complete/errored; k8s `dryRun=All` runs admission, validation, merge, no persist
  (webhooks declare `sideEffects: None|NoneOnDryRun`); WDL 1.4 validates inputs and outputs;
  `systemd-analyze verify`, `cwltool --validate`, `argo lint` are static [U]. No system found
  makes "∃ a schedule satisfying these postconditions here" machine-checkable — **[U]** gap,
  not proof of absence.

## 5 Daemons that schedule client transactions

- **apt/dpkg**: `apt-get -s` prints Inst/Conf/Remv without acting; install locks per phase,
  so update can pass and install then fail on a lock; dpkg states (`half-configured`, `unpacked`) expose partial completion [U].
- **systemd**: requests become jobs per unit; `systemctl list-jobs` shows `JOB UNIT TYPE STATE`;
  ordering cycles are broken by deleting a job; `--job-mode=` picks the conflict policy: replace
  (default), fail, lenient, isolate, flush, ignore-dependencies/requirements;
  `systemctl cancel` drops pending jobs [U].
- **Nix**: `--max-jobs`/`--cores`, build-users-group, store/GC locks; content-addressed builds
  idempotent [U].
- **Docker**: versioned API (`/v1.51` in 2026); name conflict on create; `/wait` gives ExitCode;
  `/events` streams; `stop?t=` then SIGKILL; Swarm `UpdateConfig{parallelism, failure_action,
  max_failure_ratio, rollback}` [U].
- **cron/at**: cron neither persists nor retries; atd queues one-shots [U].

## (a) Eight schemas compared

Schema | Step fields | Conditions | Loops | Parallel | Result
|---|---|---|---|---|---|
ASL | type, Resource, Parameters, ResultPath, timeouts | Choice, JSONata | Map (MaxConcurrency, tolerance) | Parallel state | history events; ResultPath; S3 writer
Temporal | timeouts, RetryPolicy, cancellation | code, Signals/Updates | code, ContinueAsNew | code; worker caps [U] | history + payloads
Argo | template, arguments, outputs, when, continueOn, retryStrategy | `when`, DAG status deps | withItems, withParam | nested lists, DAG, parallelism, semaphores | node phases, outputs, artefacts
Airflow | retries, backoff, execution_timeout, pool, trigger_rule | trigger_rule (9), branching | `expand` | max_active_tasks, pools, max_active_runs | TaskInstance state, XCom
GitHub Actions | uses/run, with, env, if, timeout, continue-on-error | `if` + status functions | matrix | max-parallel, concurrency group | check run output, annotations
K8s Job/CronJob | pod template, completions, parallelism, backoffLimit, podFailurePolicy | CronJob concurrencyPolicy | indexed completions | parallelism | conditions + reason, failedIndexes
Nomad | driver/config, resources, restart, lifecycle | placement constraints only | count, periodic, dispatch | count, update max_parallel | alloc/task states [U]
systemd | Exec*, Timeout*Sec, Restart=, OnFailure | ExecCondition, Condition* | none (templates, timers) | independent units, transactions | job result, unit state

## (b) Contract envelope fields

**Identity** — `spec_version` (refuse unknown majors) · `contract_id` UUIDv7 (handle,
logs) · `idempotency{key, scope, expiry, fingerprint, on_mismatch}` (retry returns first chain;
changed body detected) · `created_at`, `sender{kind, session, agent, principal, pid}`
(attribution, consent) · `target{machine, roots, user, namespace}` (several
roots) · `correlation{root_id, parent_id, group_id, trace_id}` (chains, fan-out groups).

**Intent** — `mode{apply, dry_run, check}` (plan, simulate without persisting, report only) · `verbosity{silent, normal, verbose}`, `format{text, json, ndjson}` ·
`priority{class, value, preemptible}` · `deadline{start_by, finish_by}`, `max_runtime`
(`start_by` refuses late; `finish_by` stops) ·
`dependencies{after contracts or leases, gates}` (cross-sender order) · `preconditions{state
digest, capabilities, anchors}` (staleness before locking) · `satisfiability{checks[], witness,
assumed_unchanged}` (can this succeed here) · `lock{keys, shared|exclusive, lease_ttl, wait:
queue|fail|replace|dedupe}` (client sets the conflict rule).

**Body** — `steps[]`: `id/path`, `kind{cell, task, group}`, `inputs{literal, ref, anchor, env}`,
`when` predicate over earlier outputs, `timeout`, `heartbeat`, `retries{max, backoff floor/
factor/cap/jitter, retry_on, non_retryable}`, `on_error{fail, continue, goto, compensate}`,
`postconditions[{expr, evidence}]`, `rollback{compensating node, undo handle}`, `effects{paths,
services, packages, ports}` (what to lock), `secrets{refs, redact[], allow_diff}`
(never inline; diffs leak). `iteration{forEach, items_from, item_var,
max_concurrency, batcher, tolerated failures, writer}`; `parallelism{max_nodes, semaphores[{key,
slots}], mutexes}` (global and keyed); `cancellation{signal, grace, scope node|subtree|contract}`;
`rollback_policy{on_failure, on_cancel}`; `reporting{result_to, stream, max_inline_bytes,
pagination}`.

## (c) Result-chain schema

`chain{contract_id, state, started_at, finished_at, summary{ok, failed, skipped, uncertain,
undone}, postcondition_verdict, nodes[]}`. Node: `id/path`, `kind`, `status` ∈ {ok, failed,
skipped, blocked, uncertain, cancelled, undone, undo_failed}; `outputs[]{digest, size, media,
uri, ttl, inline?}`; `evidence{argv, cwd, exit_code, stderr_tail, log_ref}`; `duration_ms`;
`attempts[]{n, started_at, exit_code, error_class, backoff_ms}`; `postconditions[]{expr,
expected, observed, verdict, evidence_ref}`; `undo{handle, kind, available, applied}`;
`children[]` (map/parallel recursion); `error{class, retryable, message, partial}`. `uncertain`
is mandatory when timeout, lost lease or disconnect leaves the effect unknown; never fold into
`failed`.

## (d) Conflict and priority rules

1. Lock keys derive from declared `effects` (path, package, service, port); acquire all-or-
   nothing in sorted order, so no deadlock.
2. Leases renew while alive; expiry makes the contract `uncertain` and keeps the key reserved
   until a state check reconciles it.
3. On a held key apply the contract's policy: default queue (priority, then arrival); `dedupe`
   on identical idempotency key returns the live chain; `fail` 409; `replace` only on explicit
   supersede.
4. Preempt only at step boundaries and only `preemptible` contracts; the holder runs its undo hook; the chain records `cancelled_by_priority` with a resume point. Never kill inside a
   non-idempotent cell.
5. Ties: earlier deadline, then submission sequence, then `contract_id`; deterministic.
6. Optimistic steps carry a state digest; mismatch is a 409 needing re-plan, not a silent retry.
7. Present every queued or blocked contract with `state`, `blocking_key`, `holder`, `lease
   remaining`, `queue position`, `priority basis`; "busy" is not an answer.