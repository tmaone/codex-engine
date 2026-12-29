#!/usr/bin/env python3
"""Summarise hyperfine JSON exports (schema v1 with `times`, or v2 with `measurements`).

usage: python3 benches/pcts.py benches/results/*.json

Prints one markdown row per file: label, command, n, min, p50, mean, p95, max (wall time, ms),
and the peak RSS median (MiB) when the export carries it. Percentiles use linear interpolation
between closest ranks (the numpy `linear` definition): for n=20, p95 sits between the 19th and
20th sorted samples.
"""

from __future__ import annotations

import json
import statistics
import sys
from pathlib import Path


def percentile(sorted_values: list[float], fraction: float) -> float:
    if not sorted_values:
        raise ValueError("empty sample")
    if len(sorted_values) == 1:
        return sorted_values[0]
    position = (len(sorted_values) - 1) * fraction
    low = int(position)
    high = min(low + 1, len(sorted_values) - 1)
    weight = position - low
    return sorted_values[low] + (sorted_values[high] - sorted_values[low]) * weight


def wall_times_ms(result: dict) -> tuple[list[float], list[float]]:
    """(wall times in ms, peak RSS in bytes) from a hyperfine result object."""
    if "times" in result:  # schema v1
        return [t * 1000.0 for t in result["times"]], []
    wall: list[float] = []
    rss: list[float] = []
    for measurement in result.get("measurements", []):
        wall.append(measurement["time_wall_clock"]["value"] * 1000.0)
        memory = measurement.get("memory_peak_resident")
        if memory:
            rss.append(memory["value"])
    return wall, rss


def main(paths: list[str]) -> int:
    if not paths:
        print(__doc__, file=sys.stderr)
        return 2
    print("| export | command | n | min | p50 | mean | p95 | max | peak RSS (median) |")
    print("|---|---|---:|---:|---:|---:|---:|---:|---:|")
    for path in sorted(paths):
        data = json.loads(Path(path).read_text())
        result = data["results"][0]
        wall, rss = wall_times_ms(result)
        ordered = sorted(wall)
        rss_text = (
            f"{statistics.median(rss) / (1024 * 1024):.1f} MiB" if rss else "—"
        )
        name = Path(path).name
        print(
            f"| `{name}` | `{result['command']}` | {len(ordered)} | "
            f"{ordered[0]:.2f} | {percentile(ordered, 0.5):.2f} | "
            f"{statistics.fmean(ordered):.2f} | {percentile(ordered, 0.95):.2f} | "
            f"{ordered[-1]:.2f} | {rss_text} |"
        )
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
