#!/bin/bash
# Isolated test user, private sound server, one virtual sink. No physical I/O.
set -euo pipefail
export LC_ALL=C.UTF-8
pulseaudio --daemonize=yes --exit-idle-time=-1 --log-target=stderr -n \
    --load=module-native-protocol-unix --load="module-null-sink sink_name=timor_ci"
cleanup_spectrum() {
    if [[ -n ${noise:-} ]]; then kill "$noise" 2>/dev/null || true; fi
    if [[ -n ${pid:-} ]]; then kill "$pid" 2>/dev/null || true; fi
    pulseaudio --kill || true
}
trap cleanup_spectrum EXIT
wait_for_stream(){
    for _ in {1..50};do
        count=$(pactl list short source-outputs | wc -l)
        if [[ $count -eq $1 ]];then return 0;fi
        sleep .1
    done
    echo "Expected $1 playback monitor, found $count" >&2
    pactl list sinks
    pactl list sink-inputs
    pactl list source-outputs
    exit 1
}
timor-center --spectrum &
pid=$!
window=$(timeout 10s xdotool search --sync --onlyvisible --name '^Визуализатор$' | head -n 1)
xdotool windowfocus --sync "$window"
sleep .45
wait_for_stream 0
xdotool key --clearmodifiers 2
sleep .35
python3 scripts/capture.py spectrum-idle
# Broadband noise plays only into a null sink in the disposable builder.
pacat --playback --device=timor_ci --raw --rate=24000 --channels=1 --format=s16le --latency-msec=100 </dev/urandom &
noise=$!
wait_for_stream 1
# Opening a monitor does not mean the virtual sink has drained its initial
# silence. Wait for a visible response in the drawing area, with a deadline.
if ! python3 - <<'PY'
import os, time, gi
from pathlib import Path
gi.require_version("Gdk", "3.0")
gi.require_version("Gtk", "3.0")
from gi.repository import Gdk, Gtk, GdkPixbuf
Gtk.init([])
root = Gdk.get_default_root_window()
dest = Path(os.environ["XDG_RUNTIME_DIR"]) / "screens"
w, h = root.get_width(), root.get_height()
x, y = w//2-290, h//2-140
idle = GdkPixbuf.Pixbuf.new_from_file(str(dest/"spectrum-idle.png"))
before = idle.new_subpixbuf(x,y,580,280).copy().get_pixels()
start = time.monotonic()
while time.monotonic() - start < 9:
    time.sleep(.2)
    image = Gdk.pixbuf_get_from_window(root,0,0,w,h)
    after = image.new_subpixbuf(x,y,580,280).copy().get_pixels()
    changes = sum(abs(i-j)>22 for i,j in zip(before,after))
    if changes > 3500:
        print("Spectrum first visible response (s)", round(time.monotonic()-start,2))
        image.savev(str(dest/"spectrum-bars.png"),"png",[],[])
        break
else:
    raise RuntimeError(f"No response to active playback, changed channels: {changes}")
PY
then
    xdotool getwindowgeometry "$window"
    pactl list sink-inputs
    pactl list source-outputs
    exit 1
fi
xdotool key --clearmodifiers 1
sleep .25
python3 scripts/capture.py spectrum-orbit
xdotool key --clearmodifiers 3 5
sleep .25
python3 scripts/capture.py spectrum-wave
python3 - <<'PY'
import os, gi
gi.require_version("GdkPixbuf", "2.0")
from gi.repository import GdkPixbuf
def read(name):
    img = GdkPixbuf.Pixbuf.new_from_file(os.path.join(os.environ['XDG_RUNTIME_DIR'],'screens','spectrum-'+name+'.png'))
    w,h=img.get_width(),img.get_height()
    # Ignore all labels, buttons and header status changes.
    return img.new_subpixbuf(w//2-290,h//2-140,580,280).copy().get_pixels()
frames=list(map(read,('idle','bars','orbit','wave')))
for a,b in zip(frames,frames[1:]):
    changes=sum(abs(i-j)>22 for i,j in zip(a,b))
    assert changes>3500, f'Spectrum drawing did not change enough: {changes}'
    print('Spectrum changed channels',changes)
PY
# Pause should freeze the picture and release the stream without stopping playback.
xdotool key --clearmodifiers space
wait_for_stream 0
kill -0 "$noise"
xdotool key --clearmodifiers space
wait_for_stream 1
kill "$noise"
wait "$noise" || true
noise=
wait_for_stream 0
sleep .7
python3 - "$pid" <<'PY'
from pathlib import Path
import sys,time,os
def ticks():
    f=Path('/proc',sys.argv[1],'stat').read_text().split()
    return int(f[13])+int(f[14])
a=ticks()
time.sleep(1)
print('Spectrum idle CPU time over 1s (ms)',1000*(ticks()-a)/os.sysconf('SC_CLK_TCK'))
PY
xdotool key --clearmodifiers Escape
wait "$pid"
pid=
grep -qx '2 1' "$HOME/.config/timor/spectrum"
echo 'Verified live audio, scene selection, pause, resume, playback stop and close'
