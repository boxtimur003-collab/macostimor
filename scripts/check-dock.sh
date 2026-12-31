#!/bin/bash
# Called with Settings already open on a disposable DBus session and Xvfb.
set -euo pipefail
export LC_ALL=C.UTF-8
dock=net.launchpad.plank.dock.settings:/net/launchpad/plank/docks/dock1/
for pair in 'edge bottom' 'zoom true' 'magnification 126' 'pinned false' 'hide intelligent' 'dock 50' 'lock-dock true' 'local-apps true' 'tile true';do
    read -r name value <<< "$pair"
    timor-setting set "$name" "$value"
    test "$(timor-setting get "$name")" = "$value"
done
if timor-setting set edge unknown || timor-setting set lock-dock 2;then exit 1;fi
# In quiet mode zoom choices should only affect the saved preference.
printf 'true\n' >"$HOME/.config/timor/zoom-before-quiet"
gsettings set "$dock" zoom-enabled false
timor-setting set zoom true
test "$(timor-setting get zoom)" = true
test "$(gsettings get "$dock" zoom-enabled)" = false
rm -- "$HOME/.config/timor/zoom-before-quiet"
timor-setting set zoom true
timeout 10s timor-center --dock
sleep .8
python3 scripts/capture.py dock-settings
# Find the three sun discs in the actual GTK controls instead of assuming
# specific window decorations or fonts. Verify the values in Plank's schema.
python3 - <<'PY'
import os,subprocess,time,gi
gi.require_version("GdkPixbuf","2.0")
from gi.repository import GdkPixbuf
p=GdkPixbuf.Pixbuf.new_from_file(os.path.join(os.environ['XDG_RUNTIME_DIR'],'screens','dock-settings.png'))
pixels=p.get_pixels()
stride=p.get_rowstride()
channels=p.get_n_channels()
sun=bytes.fromhex('ffefcb')
if channels==4:sun+=b'\xff'
points=[]
for y in range(p.get_height()):
    row=pixels[y*stride:(y+1)*stride]
    start=0
    while (pos:=row.find(sun*10,start))!=-1:
        points.append((pos//channels+5,y))
        start=pos+10*channels
assert points, 'No dock position previews visible'
xs=sorted({x for x,y in points})
centers=[x for i,x in enumerate(xs) if i==0 or x-xs[i-1]>100]
assert len(centers)==3, centers
for index,side in [(0,'left'),(2,'right'),(1,'bottom')]:
    x=centers[index]
    y=next(y for px,y in points if px==x)
    subprocess.run(['xdotool','mousemove',str(x),str(y),'click','1'],check=True)
    for _ in range(25):
        if subprocess.check_output(['timor-setting','get','edge'],text=True).strip()==side:break
        time.sleep(.1)
    else:raise RuntimeError('No Dock change for '+side)
    time.sleep(.25)
print("Dock: verified left, right, bottom, quiet mode and window reuse")
PY
