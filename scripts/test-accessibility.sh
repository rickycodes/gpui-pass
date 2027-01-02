#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."

cargo build --locked --manifest-path desktop/Cargo.toml --bin gpui-pass
binary=${CARGO_TARGET_DIR:-desktop/target}/debug/gpui-pass
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
export HOME="$work" XDG_RUNTIME_DIR="$work/runtime" XDG_CONFIG_HOME="$work/config"
export XDG_STATE_HOME="$work/state" XDG_CACHE_HOME="$work/cache" XDG_DATA_HOME="$work/data"
export GNUPGHOME="$work/gnupg" GSETTINGS_BACKEND=memory LC_ALL=C.UTF-8
# Keep GTK portal helpers off the session's systemd-backed AT-SPI launcher.
# GPUI uses AccessKit and the private registry provided by accessibility.py.
export NO_AT_BRIDGE=1
unset WAYLAND_DISPLAY AT_SPI_BUS_ADDRESS DBUS_SESSION_BUS_ADDRESS PASSWORD_STORE_DIR
unset PASSWORD_STORE_KEY PASSWORD_STORE_SIGNING_KEY GPUI_PASS_LOG
mkdir -m 700 "$XDG_RUNTIME_DIR" "$GNUPGHOME"

# Mesa changed the Lavapipe manifest name between Ubuntu releases.
for icd in /usr/share/vulkan/icd.d/lvp_icd{,.x86_64}.json; do
    if [[ -f $icd ]]; then
        export VK_ICD_FILENAMES="$icd"
        break
    fi
done

case ${1:-accessibility} in
    accessibility) test_file=desktop/tests/accessibility.py ;;
    window_frame) test_file=desktop/tests/window_frame.py ;;
    *) echo "usage: $0 [accessibility|window_frame]" >&2; exit 2 ;;
esac
timeout 45s xvfb-run -a dbus-run-session -- /usr/bin/python3 "$test_file" "$binary"
