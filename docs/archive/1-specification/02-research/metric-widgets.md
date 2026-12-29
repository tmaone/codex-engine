# Metric widgets — sources, cost, and display (round 3)

User-enabled metric widgets — CPU total or per-core, memory, GPU where present, disk, network,
battery, temperature — appear as a docked pane: histogram, gauge, or activity list, visible until
closed. Probed 2026-12-20: macOS 27.3 arm64 (M1, 8 cores, 16 GB); Linux 6.8 container (4 CPUs).
Costs: µs/sample, mean of 2 000, allocate and free included. **UNVERIFIED** = not measured.

## 1. macOS

- **CPU per-core** — `host_processor_info(PROCESSOR_CPU_LOAD_INFO)`: 4 ticks/core (user, system, idle,
  nice), **9.6 µs** for 8 cores, unprivileged; array `vm_allocate`d per call (free it); total = sum of
  deltas.
- **Memory** — `host_statistics64(HOST_VM_INFO64)` **1.3 µs**: free, active, inactive, wire,
  compressor, purgeable, speculative, internal, external (16 KiB pages). `hw.memsize` 1.2 µs,
  `vm.swapusage` 1.4 µs, `getloadavg`/`vm.loadavg` 0.65–1.3 µs. Pressure: `kern.memorystatus_vm_pressure_level`
  (1 observed; XNU tests `kVMPressureNormal`).[25]
- **Processes** — `proc_listallpids` 12 µs (842); `proc_pidinfo(PROC_PIDTASKINFO)` **1.12 µs/pid**
  (945 µs, 542/842 readable); `proc_pid_rusage(RUSAGE_INFO_V6)` 1.18 µs/pid, adds
  `ri_diskio_bytesread/written`, `ri_phys_footprint`.
- **GPU** — `IOAccelerator` → `PerformanceStatistics`: `Device Utilization %`, `Renderer/Tiler
  Utilization %`, `In use system memory`, `Alloc system memory`; enumerate **5.2 µs**, re-read
  **18.5 µs**, no root; `IOAccelerator2` matched nothing. Metal has no utilization. `powermetrics`
  needs root; macmon 0.12.3 reads the same unprivileged via IOReport + IOHID.[5][6]
- **Disk** — `IOBlockStorageDriver` → `Statistics` (`Bytes (Read/Write)`, `Operations`, `Errors`):
  **96 µs for 10 drivers**; BSD name from child `IOMedia`; `iostat -d -w 1` external.
- **Network** — `getifaddrs` **38.5 µs**, 32-bit `ifi_ibytes`; `NET_RT_IFLIST2` **121 µs** →
  `if_data64` (sysinfo's pick);[4] `nettop` 19 ms (§15.6).
- **Battery** — `IOPSCopyPowerSourcesInfo` **10.5 µs**; none here.
- **Temperature** — IOHID `SetMatching(0xff00, 0x0005)`: 51 sensors, non-root, **48.7 ms/scan**,
  private headers; SMC fallback UNVERIFIED.[6]

## 2. Linux

`/proc/stat` **5.9 µs** (`cpu` + `cpuN`; user nice system idle iowait irq softirq steal guest
guest_nice);[19] `/proc/meminfo` 2.7 µs (`MemTotal`, `MemAvailable`); `/proc/loadavg` 1.7 µs;
`/proc/pressure/*` 2.1 µs; `/proc/vmstat` 5.1 µs. `/proc/<pid>/stat` **2.5 µs** (14 utime, 15 stime,
24 rss);[20] `/proc/<pid>/io` 1.8 µs (own uid); 500 pids ≈ 1.2 ms. `/proc/diskstats` **10.4 µs**;
`/proc/net/dev` **3.8 µs**; `/sys/class/net/<if>/statistics/rx_bytes` 2.4 µs. GPU:
`drm/cardN/device/gpu_busy_percent`, `mem_info_vram_used` (amdgpu),[21] NVML for NVIDIA. Temperature:
`hwmon/*/temp*_input` (millidegree C);[22] battery: `power_supply/BAT*/capacity`, `status`.[23] Container:
no DRM card, 0 hwmon, 0 power supplies; bare metal UNVERIFIED.

## 3. Crates

crates.io and GitHub metadata, 2026-12-20.[1][28]

Crate | Version (date) | Licence | ★ | Verdict
---|---|---|---|---
**sysinfo** | 0.40.5 (2026-11-30) | MIT | 2.8k | **use** — active; covers CPU, memory, disks, networks, processes, `gpu`
systemstat | 0.2.8 (2026-11-15) | Unlicense | 673 | fallback
heim | 0.0.11 (2020-12-15) | MIT/Apache | 935 | no, stale 2024-07
psutil | 5.4.0 (2025-07-25) | MIT | 370 | alt
procfs | 0.18.0 (2025-08-30) | MIT/Apache | 451 | typed /proc
battery | 0.7.8 (2020-11-01) | MIT/Apache | 382 | no, stale 2023-08
**starship-battery** | 0.12.0 (2026-09-27) | ISC | 38 | **use** — active; battery, Linux + macOS[24]
nvml-wrapper | 0.13.0 (2026-08-31) | MIT/Apache | 215 | NVIDIA
gpu-info | no stable release | — | 24 | no
metal | 0.33.0 (2025-12-17) | MIT/Apache | 695 | no utilization
ratatui | 0.30.2 (2026-06-19) | MIT | 23.6k | **use** — widgets

sysinfo 0.40.5: `refresh_cpu_usage`, `cpus()[i].usage()`, `global_cpu_usage`, `refresh_cpu_list`,
`refresh_memory`, `refresh_processes`; `Disks`/`Networks` are separate types; `gpu` feature →
`GPUs::usage()`, `used_memory()`; CPU deltas under 200 ms refused.[2] Its sources: macOS
`host_processor_info`, `host_statistics64`, `NET_RT_IFLIST2`, `IOAccelerator`, `IOBlockStorageDriver`;
Linux `/proc/stat`, `/proc/meminfo`, `/proc/diskstats`, `/proc/net/dev`, NVML/Vulkan.[3][4] Missing:
memory pressure, per-process disk, GPU memory.

## 4. Sampling design and ring buffer

- **Interval** 1 s: CPU, memory, GPU, disk, network; 2 s: process list; 5 s: temperature; 10 s:
  battery. Precedent: htop 1.5 s,[13] btop ≥ 2 s,[15] macmon 1 s.[5]
- **Delta** keep `(t0, counter)`; rate = Δ/Δt; CPU% = 1 − Δidle/Δtotal per core. Negative delta = reset
  or wrap: drop, emit `None`, never 0. First sample `None`.
- **Jitter** monotonic deadline, skip missed ticks, stamp samples; Δt > 2× nominal → coarse, no
  smoothing. EMA (α 0.25–0.33) for gauges only; histograms raw.
- **Scale** CPU, per-core, memory 0–100%; network/disk window max (floor 1 KiB/s); load capped at cores.
- **Budget** 1 Hz set: macOS ≈ 248 µs/s (0.025% of a core), Linux ≈ 23 µs/s; process refresh 0.95 ms/s
  macOS, 1.2 ms/s Linux.
- **Ring** one per series, `N = window_s / interval`, 60–300, default 120; overwrite oldest; no
  per-frame allocation. CPU% `u8`: 8 cores × 120 = 960 B, 64 × 300 = 19.2 KB; rates and memory `u64`
  2.4 KB each; previous ticks 32 B/core; five widgets < 32 KB. A missed tick inserts `None` (max 4);
  max recomputed per push; UI reads a snapshot; sampler off the UI thread; reset on reopen.

## 5. Prior art for display

htop meters: bar, text, graph, led (`BAR_METERMODE` … `LED_METERMODE`); `AllCPUs` one meter for all
cores, `AllCPUs2` two columns, `CPUMeter` single; graph history 32 768 values.[11][12] btop graphs
braille (`U+2800–28FF`), `graph_symbol = braille|block|tty`.[15] bottom: one graph per widget,
focused-widget expansion, htop-like basic mode.[16] ratatui 0.30.2 — `Sparkline`:
`data(&[u64] | &[Option<u64>] | &[SparklineBar])`, `max`, `direction`, `absent_value_symbol`,
`style`, `bar_set` (`NINE_LEVELS` ▁▂▃▄▅▆▇█);[7] `BarChart`: `bar_width`, `bar_gap`, `group_gap`,
`direction`;[8] `Chart` + `Dataset::data(&[(f64,f64)])`, `graph_type`, `marker` (Braille, Dot, Block,
Bar, HalfBlock), `fill_to_y`, `Axis::bounds/labels`.[9] Textual: `Sparkline(data, min_color,
max_color, summary_function)`, `ProgressBar(total, progress, percentage, gradient)`.[10] GNOME System
Monitor draws each processor separately.[17] Activity Monitor: one aggregate CPU Load graph plus an
expandable, sortable per-process table (no per-core chart — UNVERIFIED); its memory pane lists Memory
Pressure ("free memory, swap rate, wired memory, and file cached memory"), Physical Memory, Memory
Used, App, Wired, Compressed, Cached Files, Swap Used[18] — the memory widget's fields.

## 6. Attach, dock, close

Metric widgets are a micro-pane rule family (§15.6): `metric.*`, user-enabled, `ttl = manual`,
docked by default. `p` pins → grid pane; `×` writes the rule off in `workspace.toml`; `:metric cpu`
re-enables. Docked = tiled strip above the bottom bar, never floating; grid renormalises, floor
20 × 4. Heights: histogram 6 rows, per-core grid ≤ 8, list 12; past 40% of rows the excess becomes
tabs `[cpu] [mem] [gpu]`; under 12 rows the dock collapses to one meter row. Precedent: btop
`shown_boxes`, keys `5/6/7/0`, presets 0–9;[15] htop's fixed top meters;[14] macmon boxes on top,
rates below, processes at the bottom;[5] lazygit side panels, `[` `]` tabs, `+` fullscreen;[26] k9s
full-screen views, `:pulses`.[27]

## 7. Metric → source

Metric | macOS | Linux | Class | Permission | Every
---|---|---|---|---|---
CPU per-core | `host_processor_info` 9.6 µs | `/proc/stat` 5.9 µs | A | none | 1 s
Memory (+swap, load) | `host_statistics64` 1.3 µs | `/proc/meminfo` 2.7 µs | A | none | 1 s
GPU (+GPU mem) | `PerformanceStatistics` 18.5 µs | `gpu_busy_percent`, NVML | A | none | 1 s
Disk | `IOBlockStorageDriver` 96 µs | `/proc/diskstats` 10.4 µs | B/A | none | 1 s
Disk per process | `PROC_PIDTASKINFO` 1.1 µs/pid | `/proc/<pid>/io` 1.8 µs | B | own uid | 2 s
Network | `NET_RT_IFLIST2` 121 µs | `/proc/net/dev` 3.8 µs | B | none | 1 s
Battery | `IOPowerSources` 10.5 µs | `power_supply/*/capacity` | A | none | 10 s
Temperature | IOHID 48.7 ms | `hwmon/*/temp*_input` | D | none (SMC ?) | 5 s
Pressure | `memorystatus_vm_pressure_level` | `/proc/pressure/*` 2.1 µs | A | none | 2 s
Processes | 0.95 ms / 842 pids | 1.2 ms / 500 pids | C | partial 542/842 | 2 s

A ≤ 50 µs · B ≤ 500 µs · C ≤ 10 ms · D ≥ 10 ms.

## 8. Widget sketches

```
cpu · total                    34% avg · 61% max    [pin] [×]
100│                       ▂▃▂
 50│▂▄▃▂▂▄▆▄▃▂▂▃▄▅▆▇█▇▆▅▄▃▂▂▃▄▅▄▃▂▂▃▄▅▆▅▄▃▂▂▃▄▅▄▃▂▂▃▄▅▆▄▃▂▂▃▅
  0└─60 s ───────────────────────────────────────── now ─
  u 62%  s 14%  id 24%   load 1.4 1.8 2.0   8 cores · 1 Hz
```
`Sparkline` (`max` 100, `direction` RightToLeft); header avg + window max; legend, load,
interval; first sample `absent_value_symbol`.

```
cpu · per-core                   8 cores · 41% busy    [pin] [×]
0  ▇▆▅▄▃▂▁▂▃▄▅▆  41%   │ 4  ▁▁▂▂▁▁▁▂▁▁▁▁  3%
1  ▂▂▂▃▃▂▂▂▂▂▂▂   8%   │ 5  ▁▁▁▁▁▁▁▁▁▁▁▁  1%
…
7  ▁▁▁▁▁▁▁▁▁▁▁▁   0%   ▲ hottest 0
```
Index, mini sparkline (same ring), percent, hottest marker; two columns past 8 cores; narrow dock
packs per-core means as a `BarChart`.

```
cpu · processes        top 5 by cpu · 1 Hz · 2 s    [pin] [×]
pid    name          cpu%  footprint  disk r/w     thr  state
10866  WindowServer  18.4    412 MB   —            9    run
51233  node          12.1    188 MB   1.2/0.4 MB/s 22   run
```
pid, name, cpu%, footprint, disk r/w, threads, state; `▲` on the sorted column. Gauge (memory):
used/total bar, pressure (0/1/2/4), swap.

## Caveats

64 cores ≈ 8× on `host_processor_info`; block drivers follow attached disks (10).
Linux figures from a container (4 CPUs, 1 pid): per-pid/per-disk scaling is arithmetic.
**UNVERIFIED**: Activity Monitor per-core absence; SMC privilege; amdgpu/NVML on hardware; pressure
level encoding; `iostat` start cost.

## Sources

All accessed 2026-12-20.

[1] https://crates.io/api/v1/crates/sysinfo
[2] https://docs.rs/sysinfo/0.40.5/sysinfo/struct.System.html
[3] https://github.com/GuillaumeGomez/sysinfo/blob/master/src/unix/apple/gpu.rs
[4] https://github.com/GuillaumeGomez/sysinfo/blob/master/src/unix/apple/macos/network.rs
[5] https://github.com/vladkens/macmon
[6] https://github.com/vladkens/macmon/blob/main/src/sources.rs
[7] https://docs.rs/ratatui/0.30.2/ratatui/widgets/struct.Sparkline.html
[8] https://docs.rs/ratatui/0.30.2/ratatui/widgets/struct.BarChart.html
[9] https://docs.rs/ratatui/0.30.2/ratatui/widgets/struct.Dataset.html
[10] https://textual.textualize.io/widgets/sparkline
[11] https://github.com/htop-dev/htop/blob/main/MeterMode.h
[12] https://github.com/htop-dev/htop/blob/main/CPUMeter.c
[13] https://github.com/htop-dev/htop/blob/main/include/Settings.h
[14] https://manpages.debian.org/bookworm/htop/htop.1.en.html
[15] https://github.com/aristocratos/btop
[16] https://github.com/ClementTsang/bottom
[17] https://help.gnome.org/users/gnome-system-monitor/stable/cpu-check.html.en
[18] https://support.apple.com/en-us/guide/activity-monitor/actmntr1004/mac
[19] https://man7.org/linux/man-pages/man5/proc_stat.5.html
[20] https://man7.org/linux/man-pages/man5/proc_pid_stat.5.html
[21] https://docs.kernel.org/gpu/amdgpu/thermal.html
[22] https://docs.kernel.org/hwmon/sysfs-interface.html
[23] https://docs.kernel.org/power/power_supply_class.html
[24] https://github.com/starship/rust-battery
[25] https://github.com/apple-oss-distributions/xnu/blob/main/bsd/kern/kern_memorystatus.c
[26] https://github.com/jesseduffield/lazygit/blob/master/docs/keybindings/Keybindings_en.md
[27] https://github.com/derailed/k9s
[28] https://docs.github.com/en/rest/repos/repos
