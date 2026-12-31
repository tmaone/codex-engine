---
id: "D25"
type: "dec"
title: "Components are `@component` + recipe + convention + package file list, exposed as a comput"
status: "agreed"
defined_in: "§E.1"
status_cell: "agreed (design round)"
reason: "C7 (\"core idea\") but explicitly not \"forcing each binary to our way\"; a hand-built subtree would go stale"
reversal: "If a component's surface needs an imperative probe (e.g. `--print-config-dir`), add a recipe `probe` field rather than code"
refs: ["7.9"]
---

Components are `@component` + recipe + convention + package file list, exposed as a computed `comp.<name>` view; nothing on disk moves
