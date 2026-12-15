#!/bin/sh
# WSLg display defaults, for shells that do not have them set.
export DISPLAY="${DISPLAY:-:0}" WAYLAND_DISPLAY="${WAYLAND_DISPLAY:-wayland-0}" XDG_RUNTIME_DIR="${XDG_RUNTIME_DIR:-/mnt/wslg/runtime-dir}"
cd "$(dirname "$(readlink -f "$0")")" && exec .venv/bin/python treadmill.py "$@"
