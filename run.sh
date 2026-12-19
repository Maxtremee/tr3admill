#!/bin/sh
if [ "$(uname -s)" = Linux ]; then
    # WSLg display defaults, for shells that do not have them set.
    export DISPLAY="${DISPLAY:-:0}" WAYLAND_DISPLAY="${WAYLAND_DISPLAY:-wayland-0}" XDG_RUNTIME_DIR="${XDG_RUNTIME_DIR:-/mnt/wslg/runtime-dir}"
fi
set -eu
cd "$(dirname "$0")"
if ! command -v cargo >/dev/null && [ -f "$HOME/.cargo/env" ]; then
    . "$HOME/.cargo/env"
fi
cargo build --locked
if [ "$(uname -s)" = Darwin ]; then
    app=target/Tr3admill.app/Contents
    if [ "${1:-}" = --demo ]; then
        app=target/Tr3admillDemo.app/Contents
    fi
    mkdir -p "$app/MacOS"
    cp Info.plist "$app/"
    exe=tr3admill
    if [ "${1:-}" = --demo ]; then
        exe=tr3admill-demo
        plutil -replace CFBundleExecutable -string "$exe" "$app/Info.plist"
        plutil -replace CFBundleIdentifier -string org.tr3admill.demo "$app/Info.plist"
        plutil -replace CFBundleName -string Tr3admillDemo "$app/Info.plist"
    fi
    cp target/debug/tr3admill "$app/MacOS/$exe.new"
    mv "$app/MacOS/$exe.new" "$app/MacOS/$exe"
    codesign --force --sign - "$app/.."
    exec "$app/MacOS/$exe" "$@"
fi
exec target/debug/tr3admill "$@"
