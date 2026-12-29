---
id: "NFR86"
type: "nfr"
title: "Ledger validation"
status: "agreed"
defined_in: "§C"
target: "whole-ledger `validate`: 0 schema errors, `claim_id` recomputed == stored on every claim, every anchor sha-ok, 0 orphan claims; a re-run adds 0"
measured_at: "`claims/cli.py validate`; two idempotent re-runs"
refs: ["U.1", "U.2"]
---

Ledger validation — whole-ledger `validate`: 0 schema errors, `claim_id` recomputed == stored on every claim, every anchor sha-ok, 0 orphan claims; a re-run adds 0
