#!/bin/sh
if [ "$(uname -s)" = Linux ]; then
    # WSLg display defaults, for shells that do not have them set.
    export DISPLAY="${DISPLAY:-:0}" WAYLAND_DISPLAY="${WAYLAND_DISPLAY:-wayland-0}" XDG_RUNTIME_DIR="${XDG_RUNTIME_DIR:-/mnt/wslg/runtime-dir}"
fi
cd "$(dirname "$0")" && exec .venv/bin/python treadmill.py "$@"
