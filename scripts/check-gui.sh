#!/bin/bash
set -Eeu
report_failure() {
    local rc=$1 line=$2
    printf 'GUI test failed in %s at line %s (exit %s)\n' "$phase" "$line" "$rc" >&2
    xdotool search --onlyvisible --name . getwindowname %@ >&2 || true
    exit "$rc"
}
phase=themes
trap 'report_failure "$?" "$LINENO"' ERR
export PATH="/overlay/usr/local/bin:$PATH"
rofi -rasi-validate /usr/share/timor/launcher.rasi
rofi -rasi-validate /usr/share/timor/search.rasi
phase=compositor
# Parse the shipping GLX / animation configuration on the private X server.
picom --config assets/picom.conf --diagnostics >"$XDG_RUNTIME_DIR/picom-info"
phase=settings
echo "GUI test $phase"
/overlay/usr/local/bin/timor-center &
pid=$!
timeout 20s xdotool search --sync --onlyvisible --name 'Системные настройки' >/dev/null
sleep .35
python3 scripts/capture.py settings
# Activating the center a second time must return promptly and reuse its window.
timeout 10s /overlay/usr/local/bin/timor-center
phase=dock
echo "GUI test $phase"
bash scripts/check-dock.sh
test "$(xdotool search --onlyvisible --name 'Системные настройки' | wc -l)" -eq 1
kill "$pid"
wait "$pid" || true
# Exercise the exact GTK gallery, including SVG rendering at desktop size.
mkdir -p "$HOME/.config/timor"
printf '1 3 1\n0 0 0\n1 2500 0\n2 0 5200\n3 10000 0\n6 10000 4200\n' >"$HOME/.config/timor/widgets"
phase=system-menu
echo "GUI test $phase"
timor-center --menu &
pid=$!
menu=$(timeout 10s xdotool search --sync --onlyvisible --name '^Системное меню$' | head -n 1)
xdotool windowfocus --sync "$menu"
sleep .4
python3 scripts/capture.py system-menu
xdotool key --clearmodifiers Escape
wait "$pid"
timor-action about &
pid=$!
about=$(timeout 10s xdotool search --sync --onlyvisible --name '^Об этом компьютере$' | head -n 1)
xdotool windowfocus --sync "$about"
sleep .65
python3 scripts/capture.py about
xdotool key --clearmodifiers Escape
wait "$pid"
echo 'Verified system menu and About window'
phase=desktop-widgets
echo "GUI test $phase"
/overlay/usr/local/bin/timor-center --desktop-widgets &
cards=$!
timeout 12s xdotool search --sync --onlyvisible --name 'Виджет · Часы' >/dev/null
sleep .5
test "$(xdotool search --onlyvisible --name 'Виджет · ' | wc -l)" -eq 5
python3 scripts/capture.py desktop-widgets
island=$(timeout 10s xdotool search --sync --onlyvisible --name '^Медиаостровок$' | head -n 1)
xdotool getwindowgeometry --shell "$island" | grep -qx 'WIDTH=180'
xdotool mousemove --window "$island" 80 14 click 1
sleep .5
xdotool getwindowgeometry --shell "$island" | grep -qx 'WIDTH=332'
python3 scripts/capture.py island
xdotool mousemove --window "$island" 90 14 click 1
sleep .5
xdotool getwindowgeometry --shell "$island" | grep -qx 'WIDTH=180'
echo 'Island opened and collapsed'
phase=gallery
echo "GUI test $phase"
/overlay/usr/local/bin/timor-center --widgets &
pid=$!
timeout 12s xdotool search --sync --onlyvisible --name 'Галерея виджетов' >/dev/null
sleep .5
python3 scripts/capture.py gallery
kill "$pid"
wait "$pid" || true
# A hidden layout must stop the background process, without losing the layout.
sed -i '1s/1 3 1/1 3 0/' "$HOME/.config/timor/widgets"
for i in {1..20};do
    kill -0 "$cards" 2>/dev/null || break
    sleep .2
done
if kill -0 "$cards" 2>/dev/null; then echo "Widgets did not stop after hiding" >&2; exit 1; fi
wait "$cards"
phase=spectrum
echo "GUI test $phase"
bash scripts/check-spectrum.sh
phase=controls
echo "GUI test $phase"
for key in panel-radio panel-focus panel-power panel-media; do
    test "$(timor-setting get "$key")" = true
    timor-setting set "$key" false
    test "$(timor-setting get "$key")" = false
    timor-setting set "$key" true
done
if timor-setting set panel-media invalid; then exit 1; fi
timor-setting set panel-media false
timor-center --control &
pid=$!
panel=$(timeout 12s xdotool search --sync --onlyvisible --name '^Пункт управления$' | head -n 1)
test -n "$panel"
xdotool windowfocus --sync "$panel"
sleep .45
xdotool key --clearmodifiers F5
sleep .45
kill -0 "$pid"
python3 scripts/capture.py controls
xdotool key --clearmodifiers Escape
wait "$pid"
timor-setting set panel-media true
phase=store
echo "GUI test $phase"
(
    mkdir "$XDG_RUNTIME_DIR/store-test"
    export PATH="$XDG_RUNTIME_DIR/store-test:$PATH"
    cat > "$XDG_RUNTIME_DIR/store-test/flatpak" <<'MOCK'
#!/bin/bash
printf '%s\n' "$*" > "$XDG_RUNTIME_DIR/flatpak.call"
MOCK
    chmod +x "$XDG_RUNTIME_DIR/store-test/flatpak"
    if timor-package install --invalid; then exit 1; fi
    printf 'нет\n' | timor-package connect
    test ! -f "$XDG_RUNTIME_DIR/flatpak.call"
    timor-package install org.gimp.GIMP
    test "$(cat "$XDG_RUNTIME_DIR/flatpak.call")" = 'install --user --app flathub org.gimp.GIMP'
)
flatpak list --user --app --columns=application,name,version,description
flatpak remotes --user --columns=name,url
timor-center --store &
pid=$!
store_id=$(timeout 12s xdotool search --sync --onlyvisible --name '^Магазин приложений$' | head -n 1)
test -n "$store_id"
xdotool windowfocus --sync "$store_id"
sleep .65
python3 scripts/capture.py store
xdotool type --clearmodifiers --delay 35 'Firefox'
sleep .35
python3 scripts/capture.py store-search
xdotool key --clearmodifiers ctrl+4
sleep .45
kill -0 "$pid"
python3 scripts/capture.py updates
python3 - <<'CHECK_STORE'
import os
from gi.repository import GdkPixbuf
def pixels(name):
    p = os.path.join(os.environ["XDG_RUNTIME_DIR"], "screens", name + ".png")
    return GdkPixbuf.Pixbuf.new_from_file(p).get_pixels()
frames = list(map(pixels, ("store", "store-search", "updates")))
for before, after in zip(frames, frames[1:]):
    assert sum(a != b for a,b in zip(before[::12], after[::12])) > 800, "Store did not visibly change"
CHECK_STORE
kill "$pid"
wait "$pid" || true
phase=recovery
echo "GUI test $phase"
timor-restore &
pid=$!
timeout 12s xdotool search --sync --onlyvisible --name '^Установка и восстановление$' >/dev/null
sleep .45
kill -0 "$pid"
python3 scripts/capture.py recovery
kill "$pid"
wait "$pid" || true
# Only a fake lsblk is visible to the read-only dialog. Enter must cancel.
(
    mkdir "$XDG_RUNTIME_DIR/preflight-test"
    export PATH="$XDG_RUNTIME_DIR/preflight-test:$PATH"
    printf '%s\n' '#!/bin/bash' 'echo "disk 0 vda 32G Virtual Drive"' >"$XDG_RUNTIME_DIR/preflight-test/lsblk"
    chmod +x "$XDG_RUNTIME_DIR/preflight-test/lsblk"
    timor-center --preflight &
    pid=$!
    dialog=$(timeout 10s xdotool search --sync --onlyvisible --name '^Проверка дисков$' | head -n 1)
    xdotool windowfocus --sync "$dialog"
    sleep .35
    python3 scripts/capture.py preflight
    xdotool key --clearmodifiers Return
    if wait "$pid";then echo 'Default response should cancel installation';exit 1;else test "$?" -eq 1;fi
)
# Exercise the compiled profile codec and undo against isolated settings adapters.
(
    export HOME="$XDG_RUNTIME_DIR/profile-test"
    cfg="$HOME/.config/timor"
    mkdir -p "$cfg" "$HOME/bin"
    export PATH="$HOME/bin:$PATH"
    cat > "$HOME/bin/timor-setting" <<'MOCK'
#!/bin/bash
if [[ $1 == set ]];then echo "$3" >"$HOME/$2";exit;fi
if [[ -f "$HOME/$2" ]];then cat "$HOME/$2";exit;fi
case "$2" in
 dock) echo 44;; edge) echo bottom;; hide) echo intelligent;;
 zoom|tile) echo true;; pinned|lock-dock|local-apps) echo false;; magnification) echo 126;; *) exit 2;;
esac
MOCK
    printf '%s\n' '#!/bin/bash' 'echo "$1" >"$HOME/.config/timor/effects"' >"$HOME/bin/timor-effects"
    printf '%s\n' '#!/bin/bash' 'exit 0' >"$HOME/bin/timor-look"
    cp "$HOME/bin/timor-look" "$HOME/bin/systemctl"
    chmod +x "$HOME/bin/"*
    printf '1 0 1\n3 9000 30\n' >"$cfg/widgets"
    printf 'dark\n' >"$cfg/theme"
    printf '/home/example/private-image.jpg\n' >"$cfg/wall"
    timor-center --save-desktop "$HOME/test.timor"
    if grep -Fq 'private-image' "$HOME/test.timor"; then exit 1;fi
    printf 'light\n' >"$cfg/theme"
    printf '58\n' >"$HOME/dock"
    printf '1 0 0\n' >"$cfg/widgets"
    timor-center --restore-desktop "$HOME/test.timor"
    test "$(cat "$cfg/theme")" = dark
    test "$(cat "$HOME/dock")" = 44
    grep -qx '3 9000 30' "$cfg/widgets"
    grep -Fq 'private-image.jpg' "$cfg/wall"
    timor-center --undo-desktop
    test "$(cat "$cfg/theme")" = light
    test "$(cat "$HOME/dock")" = 58
    test "$(cat "$cfg/widgets")" = '1 0 0'
    sed -e '1s/Desktop 2/Desktop 1/' -e '/^local-apps=/d;/^lock-dock=/d;/^tile=/d' "$HOME/test.timor" >"$HOME/legacy.timor"
    echo true >"$HOME/lock-dock"
    timor-center --restore-desktop "$HOME/legacy.timor"
    grep -qx true "$HOME/lock-dock"
    timor-center --undo-desktop
    echo 'dock=9000' >>"$HOME/test.timor"
    if timor-center --restore-desktop "$HOME/test.timor"; then exit 1;fi
    test "$(cat "$HOME/dock")" = 58
    echo 'Desktop export, restore, undo and invalid profile checks passed'
)
phase=power
echo "GUI test $phase"
/overlay/usr/local/bin/timor-center --power &
pid=$!
timeout 10s xdotool search --sync --onlyvisible --name 'Завершение работы' >/dev/null
sleep .35
python3 scripts/capture.py power
kill "$pid"
wait "$pid" || true
mkdir -p "$HOME/Documents" "$HOME/Downloads" "$HOME/Pictures"
printf 'Timor OS\n' >"$HOME/Timor-test.txt"
phase=photos
echo "GUI test $phase"
cp /usr/share/backgrounds/timor/small-day.png "$HOME/Pictures/01.png"
cp /usr/share/backgrounds/timor/small-night.png "$HOME/Pictures/02.png"
timor-center --photos "$HOME/Pictures/01.png" &
pid=$!
photo_id=$(timeout 12s xdotool search --sync --onlyvisible --name '^Фотографии · 01[.]png$' | head -n 1)
test -n "$photo_id"
xdotool windowfocus --sync "$photo_id"
xdotool key --clearmodifiers Page_Down
timeout 8s xdotool search --sync --onlyvisible --name '^Фотографии · 02[.]png$' >/dev/null
sleep .35
python3 scripts/capture.py photos
xdotool key --clearmodifiers Escape
wait "$pid"
phase=files
echo "GUI test $phase"
/overlay/usr/local/bin/timor-center --files &
pid=$!
timeout 12s xdotool search --sync --onlyvisible --name 'Файлы' >/dev/null
sleep .35
python3 scripts/capture.py files
# All operations are confined to the ephemeral account in the Debian builder.
files_id=$(xdotool search --onlyvisible --name '^Файлы$' | head -n 1)
xdotool windowfocus --sync "$files_id"
xdotool key --clearmodifiers ctrl+f
xdotool type --delay 35 --clearmodifiers 'Timor-test'
sleep .45
python3 scripts/capture.py file-search
xdotool key --clearmodifiers Escape
sleep .2
xdotool key --clearmodifiers ctrl+shift+n
sheet=$(timeout 8s xdotool search --sync --onlyvisible --name '^Новая папка$' | head -n 1)
test -n "$sheet"
xdotool windowfocus --sync "$sheet"
xdotool key --clearmodifiers ctrl+a
xdotool type --delay 35 --clearmodifiers 'TimorFolder'
python3 scripts/capture.py new-folder
xdotool key --clearmodifiers Return
for i in {1..20}; do test -d "$HOME/TimorFolder" && break; sleep .2; done
test -d "$HOME/TimorFolder"
kill "$pid"
wait "$pid" || true
# Check Spotlight through its installed entry point and open a test file's parent.
phase=spotlight
echo "GUI test $phase"
timor-search &
pid=$!
timeout 15s xdotool search --sync --onlyvisible --class '[Rr]ofi' >/dev/null
sleep .5
xdotool type --clearmodifiers --delay 35 'Timor-test.txt'
sleep .35
python3 scripts/capture.py spotlight
xdotool key --clearmodifiers alt+Return
folder_id=$(timeout 12s xdotool search --sync --onlyvisible --name '^Файлы$' | head -n 1)
test -n "$folder_id"
wait "$pid"
folder_pid=$(xdotool getwindowpid "$folder_id")
test "$(readlink "/proc/$folder_pid/exe")" = /overlay/usr/local/bin/timor-center
kill "$folder_pid"
phase=launcher
echo "GUI test $phase"
# Check the actual Rofi script protocol and applications discovered through GIO.
mkdir -p "$HOME/.local/share/applications"
cat > "$HOME/.local/share/applications/grid-fixture.desktop" <<'TESTAPP'
[Desktop Entry]
Type=Application
Name=TimorFixture
Exec=timor-center --about
TESTAPP
python3 - <<'PY'
import os,subprocess
rows=subprocess.check_output(['timor-grid'],env={**os.environ,'ROFI_RETV':'0'}).decode().splitlines()
assert rows[0]=='\0no-custom\x1ftrue'
assert rows[1].startswith('Файлы\0icon\x1ftimor-files')
assert len([r for r in rows if '\x1finfo\x1fmain:' in r])==18
assert any('TimorFixture\0icon\x1ftimor-grid' in r and r.endswith('app:grid-fixture.desktop') for r in rows)
print('Verified grid targets and fallback icon')
PY
timor-apps &
gridpid=$!
timeout 15s xdotool search --sync --onlyvisible --class '[Rr]ofi' >/dev/null
sleep .55
xdotool type --clearmodifiers --delay 35 'TimorFixture'
sleep .35
xdotool key --clearmodifiers Return
about=$(timeout 12s xdotool search --sync --onlyvisible --name '^Об этом компьютере$' | head -n 1)
test -n "$about"
wait "$gridpid"
xdotool windowfocus --sync "$about"
xdotool key --clearmodifiers Escape
rm -- "$HOME/.local/share/applications/grid-fixture.desktop"
echo 'Verified GIO application launch from grid'
# Compare the two cancel keys and switch to the window list.

check_close() {
    local key=$1 pid win rc=0
    timor-apps &
    pid=$!
    win=$(timeout 20s xdotool search --sync --onlyvisible --class '[Rr]ofi')
    sleep .5
    if [[ $key == ctrl+space ]]; then
        python3 scripts/capture.py launcher
        xdotool key --clearmodifiers ctrl+Tab
        sleep .35
        python3 scripts/capture.py window-list
        xdotool key --clearmodifiers ctrl+Tab
        sleep .35
    fi
    xdotool search --onlyvisible --class '[Rr]ofi' >/dev/null
    kill -0 "$pid"
    xdotool key --clearmodifiers "$key"
    for i in {1..20}; do
        if ! kill -0 "$pid" 2>/dev/null; then
            wait "$pid" || rc=$?
            printf 'Launcher key=%s pid=%s window=%s exit=%s\n' "$key" "$pid" "$win" "$rc"
            if ((rc > 1)); then return 1; fi
            if xdotool search --onlyvisible --class '[Rr]ofi' >/dev/null; then
                echo "Rofi still visible after $key" >&2
                return 1
            fi
            close_status=$rc
            return 0
        fi
        sleep .2
    done
    echo "The app grid did not close on $key" >&2
    return 1
}
check_close Escape
escape_status=$close_status
check_close ctrl+space
test "$close_status" -eq "$escape_status"
