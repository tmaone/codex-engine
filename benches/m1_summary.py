#!/usr/bin/env python3
"""M1 bench summary: p50 / p95 / p99 / max per hyperfine export (schema v1 `times` or v2
`measurements`), millisecond values, linear interpolation between closest ranks.

usage: python3 benches/m1_summary.py benches/results/m1-*.json
"""

from __future__ import annotations

import json
import sys


def percentile(values: list[float], fraction: float) -> float:
    if not values:
        raise ValueError("empty sample")
    if len(values) == 1:
        return values[0]
    position = (len(values) - 1) * fraction
    low = int(position)
    high = min(low + 1, len(values) - 1)
    weight = position - low
    return values[low] + (values[high] - values[low]) * weight


def wall_ms(result: dict) -> list[float]:
    if "times" in result:
        return sorted(t * 1000.0 for t in result["times"])
    return sorted(
        m["time_wall_clock"]["value"] * 1000.0 for m in result.get("measurements", [])
    )


def main(paths: list[str]) -> int:
    print("| export | n | p50 | p95 | p99 | max |")
    print("|---|---:|---:|---:|---:|---:|")
    for path in paths:
        with open(path, encoding="utf-8") as handle:
            data = json.load(handle)
        if "results" not in data:
            continue
        sorted_ms = wall_ms(data["results"][0])
        print(
            f"| `{path.rsplit('/', 1)[-1]}` | {len(sorted_ms)} "
            f"| {percentile(sorted_ms, 0.50):.2f} | {percentile(sorted_ms, 0.95):.2f} "
            f"| {percentile(sorted_ms, 0.99):.2f} | {max(sorted_ms):.2f} |"
        )
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
