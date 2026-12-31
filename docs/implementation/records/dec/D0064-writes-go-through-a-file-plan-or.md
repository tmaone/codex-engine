---
id: "D64"
type: "dec"
title: "Writes go through a file plan or a consented, audited API call (launchctl domain, LaunchAg"
status: "agreed"
defined_in: "§E.1"
status_cell: "agreed (design round)"
reason: "C45; measured: setenv from a terminal cannot reach the GUI domain"
reversal: "If users want one-click user-login edits, offer a \"persist in LaunchAgent\" action with consent"
refs: ["M.7"]
---

Writes go through a file plan or a consented, audited API call (launchctl domain, LaunchAgent plist); `/etc` is never written; a write applies at the next exec
