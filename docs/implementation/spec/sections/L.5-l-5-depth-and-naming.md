### L.5 Depth and naming

- **Size**: ~90 leaves, ~150 cells once collections expand (`disks`, `volumes`, `usb`, `pci`,
  `displays`, `gpu`, `net.ports`); ceiling **200 cells**. Beyond that it is an inventory dump;
  `sys.capabilities` compresses the union.
- **Grouping** by object: `sys.hardware.cpu.freq_mhz`, not `sys.cpu.freq_mhz` — the parent is the
  thing, the child its attribute; a node is never both. `hardware` = static capability, `power` =
  live state, `software` = installed code, `security` = posture, `devices` = buses, `net` = ports.
- **Naming**: collections plural, leaves singular; natural-key ids in the path, never indices;
  unit suffixes (`size_bytes`, `freq_mhz`, `temp_c`, `uptime_s`, `percent`); closed lowercase enum
  tokens (`ac`, `battery`, `unknown`); no vendor words (`gpu`, not `metal`).
