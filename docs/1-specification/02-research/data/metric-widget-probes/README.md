# Metric widget probes

Harnesses behind `docs/1-specification/02-research/metric-widgets.md` and `data/metric-widget-probes.json`, run 2026-12-20.

- `bench.c` — macOS: `clang -O2 -o bench bench.c -framework IOKit -framework CoreFoundation && ./bench 2000`
- `hid_bench.c` — macOS IOHID temperature sensors (private symbols; links from IOKit): `clang -O2 -o hidbench hid_bench.c -framework CoreFoundation -framework IOKit && ./hidbench`
- `lbench.c` — Linux: `zig cc -target aarch64-linux-musl -O2 -static -o lbench lbench.c`, then run inside the container: `... -c 'cat > /x && chmod +x /x && /x 2000' < lbench`
