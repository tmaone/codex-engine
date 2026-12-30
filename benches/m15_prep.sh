#!/usr/bin/env bash
# benches/m15_prep.sh — restore the M1.5 exit-script fixture for one timed CLI sample.
#
# The exit-script row commits through the write gate, so every sample starts from the original
# fish config and a deleted state dir (cold state, warm filesystem/page cache), matching the M1
# CLI bench's prepare discipline.
set -euo pipefail

work="${1:?usage: m15_prep.sh <work>}"
mkdir -p "$work/home" "$work/xdg/fish"
printf '%s\n' \
  '# top comment' \
  'set -gx PATH /usr/local/bin /usr/bin /bin' \
  '# trailing comment' \
  'set -gx EDITOR vim' > "$work/xdg/fish/config.fish"
rm -rf "$work/state"
