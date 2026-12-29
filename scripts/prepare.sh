#!/bin/bash
set -euo pipefail
cd /source
for script in bin/* scripts/*.sh scripts/*.chroot; do bash -n "$script"; done
mkdir -p /art
target/release/timor-center --silk > /art/silk.ppm
target/release/timor-center --prism > /art/prism.ppm
target/release/timor-center --day > /art/day.ppm
target/release/timor-center --night > /art/night.ppm
python3 scripts/layout.py /overlay /art
install -m 755 target/release/timor-center /overlay/usr/local/bin/timor-center
# Verify both desktop entry points in a headless X11 session, before building the ISO.
install -d /usr/share/backgrounds/timor /usr/share/timor
install -m 644 /overlay/usr/share/timor/*.svg /usr/share/timor/
install -m 644 /overlay/usr/share/backgrounds/timor/small-*.png /overlay/usr/share/backgrounds/timor/thumb-*.png /usr/share/backgrounds/timor/
install -D -m 644 assets/center.css /usr/share/timor/center.css
install -D -m 644 assets/search.rasi /usr/share/timor/search.rasi
install -D -m 644 assets/launcher.rasi /usr/share/timor/launcher.rasi
export XDG_RUNTIME_DIR=/tmp/timor-gui
install -d -o timor-test -m 700 "$XDG_RUNTIME_DIR"
install -D -m 644 assets/timor-grid.svg /usr/share/icons/hicolor/scalable/apps/timor-grid.svg
install -D -m 644 /overlay/usr/share/applications/timor-center.desktop /usr/share/applications/timor-center.desktop
# Create the entire tree as its owner. Root's install -d -o only assigns
# the leaf directory, leaving a newly created .config unwritable.
runuser -u timor-test -- bash -eu -s -- /overlay/etc/skel/.config/gtk-3.0 <<'TIMOR_HOME'
umask 077
cfg="$HOME/.config"
mkdir -p "$cfg/gtk-3.0" "$cfg/timor"
for dir in "$cfg" "$cfg/gtk-3.0" "$cfg/timor"; do
    if [[ ! -O "$dir" || ! -w "$dir" || ! -x "$dir" ]]; then
        printf 'GUI test cannot write to %s as %s\n' "$dir" "$(id -un)" >&2
        ls -ld "$dir" >&2
        exit 1
    fi
done
install -m 600 "$1"/*.css "$cfg/gtk-3.0/"
# Exercise the same temporary file and rename operations as the widget layout.
probe=$(mktemp -d "$cfg/timor/.check-XXXXXXXX")
printf '1 0 1\n' >"$probe/widgets.tmp"
mv "$probe/widgets.tmp" "$probe/widgets"
test -s "$probe/widgets"
rm -- "$probe/widgets"
rmdir -- "$probe"
echo "GUI test profile ready for $(id -un)"
TIMOR_HOME
cp -a /overlay/usr/share/icons/hicolor/scalable/apps/. /usr/share/icons/hicolor/scalable/apps/
runuser -u timor-test -- env NO_AT_BRIDGE=1 XDG_RUNTIME_DIR="$XDG_RUNTIME_DIR" xvfb-run -a -s '-screen 0 1440x900x24' timeout 140s dbus-run-session -- bash scripts/check-gui.sh
