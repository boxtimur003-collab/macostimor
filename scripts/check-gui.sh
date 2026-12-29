#!/bin/bash
set -eu
rofi -rasi-validate /usr/share/timor/launcher.rasi
rofi -rasi-validate /usr/share/timor/search.rasi
/overlay/usr/local/bin/timor-center &
pid=$!
timeout 20s xdotool search --sync --onlyvisible --name 'Системные настройки' >/dev/null
sleep .35
python3 scripts/capture.py settings
# Activating the center a second time must return promptly and reuse its window.
timeout 10s /overlay/usr/local/bin/timor-center
test "$(xdotool search --onlyvisible --name 'Системные настройки' | wc -l)" -eq 1
kill "$pid"
wait "$pid" || true
# Exercise the exact GTK gallery, including SVG rendering at desktop size.
mkdir -p "$HOME/.config/timor"
printf '1 0 1\n0 0 0\n1 2500 0\n2 0 5200\n3 10000 0\n' >"$HOME/.config/timor/widgets"
/overlay/usr/local/bin/timor-center --desktop-widgets &
cards=$!
timeout 12s xdotool search --sync --onlyvisible --name 'Виджет · Часы' >/dev/null
sleep .5
test "$(xdotool search --onlyvisible --name 'Виджет · ' | wc -l)" -eq 4
python3 scripts/capture.py desktop-widgets
/overlay/usr/local/bin/timor-center --widgets &
pid=$!
timeout 12s xdotool search --sync --onlyvisible --name 'Галерея виджетов' >/dev/null
sleep .5
python3 scripts/capture.py gallery
kill "$pid"
wait "$pid" || true
# A hidden layout must stop the background process, without losing the layout.
sed -i '1s/1 0 1/1 0 0/' "$HOME/.config/timor/widgets"
for i in {1..20};do
    kill -0 "$cards" 2>/dev/null || break
    sleep .2
done
if kill -0 "$cards" 2>/dev/null;then exit 1;fi
wait "$cards"
/overlay/usr/local/bin/timor-center --power &
pid=$!
timeout 10s xdotool search --sync --onlyvisible --name 'Завершение работы' >/dev/null
sleep .35
python3 scripts/capture.py power
kill "$pid"
wait "$pid" || true
/overlay/usr/local/bin/timor-center --files &
pid=$!
timeout 12s xdotool search --sync --onlyvisible --name 'Файлы' >/dev/null
sleep .35
python3 scripts/capture.py files
kill "$pid"
wait "$pid" || true
/overlay/usr/local/bin/timor-apps &
pid=$!
timeout 20s xdotool search --sync --onlyvisible --class '[Rr]ofi' >/dev/null
sleep .5
xdotool key ctrl+space
for i in {1..20}; do
    if ! kill -0 "$pid" 2>/dev/null; then
        rc=0
        wait "$pid" || rc=$?
        test "$rc" -eq 1
        exit
    fi
    sleep .2
done
echo 'The app grid did not close on Ctrl+Space' >&2
exit 1
