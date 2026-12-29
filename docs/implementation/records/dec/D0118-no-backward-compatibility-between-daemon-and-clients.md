---
id: "D118"
type: "dec"
title: "No backward compatibility between daemon and clients: same host, same build, `protocol: 1`"
status: "agreed"
defined_in: "§E.1"
status_cell: "agreed (r12)"
reason: "C80"
reversal: "None; remote daemons bring their own rule later"
refs: ["17.1", "18.5", "M.5", "M.9"]
---

No backward compatibility between daemon and clients: same host, same build, `protocol: 1` checked at handshake; mismatch refuses to attach
