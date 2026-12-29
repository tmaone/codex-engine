### O.2 Body amendments applied in this edition

| Where | Amendment |
|---|---|
| §26.8, §30.6 tier table | measured RSS paragraph added after the table (0.8B/2B/4B at 4K; ORT embedder and reranker; tokenizer; the feasible compositions) |
| §30.6 governor | degrade order refined for `max`; `resident_mb` defined as `ri_resident_size`; the "measured from the build" bullet now names the counter |
| §24.5 step 5 | measured barrier and commit latencies added (APFS 4.95/7.99 ms; `F_BARRIERFSYNC` 432 µs vs `F_FULLFSYNC` 3,805 µs; ext4/xfs/NFS) |
| §24.5 step 6 | `FICLONE` note: ext4 has none (EOPNOTSUPP); `RWF_ATOMIC` is EOPNOTSUPP on every tested Linux device |
| §30.5 ladder | truncation is a design error; the repair order is deterministic repair → field-scoped re-ask → fallback |
| §30.5 pins | `ort` CoreML default; `llama-cpp-2` 0.1.161; Metal default, one GPU tenant |
| §9.3 watch | Linux one-watch note and the `wd = −1` overflow caveat |
| §19.3 mount-type | refusal by mount type; NFS `flock` behaves like a local lock |
