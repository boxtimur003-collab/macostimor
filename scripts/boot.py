"""Boot read-only ISO or simulated USB media in an ephemeral QEMU machine, with no host disks attached."""
import json, os, shutil, socket, subprocess, sys, tempfile, time
from pathlib import Path
from usb import test_disk
from PIL import Image, ImageChops, ImageStat

def colorful_desktop(im):
    # Bootloader/console backgrounds have very few distinct colour bands.
    # Require both a substantial palette and warm and cool parts of the daylight landscape.
    small=im.convert("RGB").resize((128,80))
    pixels=list(small.getdata())
    colors={(r//12,g//12,b//12) for r,g,b in pixels}
    # The northern lights preset has a teal sky and a dark blue shoreline.
    sky=sum(g>110 and g>r+38 and b>r+50 for r,g,b in pixels[:4608])
    coast=sum(b>r+18 and g<88 and b<148 for r,g,b in pixels[5120:])
    if len(colors)>65 and sky>175 and coast>750:
        return True
    neutral=sum(100<r<240 and 8<r-b<75 and r>=g>=b for r,g,b in pixels)
    if len(colors)>36 and neutral>1000 and sum(b>r+6 for r,g,b in pixels)>250:
        return True
    return (len(colors)>68 and
        sum(r>150 and r>b+15 for r,g,b in pixels)>45 and
        sum(b>115 and b>r+30 for r,g,b in pixels)>200)

def run(iso, mode, out, tmp):
    addr=str(tmp/'qmp.sock')
    cmd=['qemu-system-x86_64','-m','2560','-smp','2','-vga','std',
         '-display','none','-nic','none','-no-reboot',
         '-qmp',f'unix:{addr},server=on,wait=off',
         '-accel','kvm' if os.access('/dev/kvm',os.R_OK|os.W_OK) else 'tcg']
    if mode=='usb':
        img=test_disk(iso,tmp)
        cmd+=['-device','qemu-xhci,id=xhci',
              '-drive',f'if=none,id=stick,format=raw,readonly=on,file={img}',
              '-device','usb-storage,drive=stick,bus=xhci.0,bootindex=1,removable=on']
    else:
        cmd+=['-boot','order=d','-cdrom',str(iso)]
    test_preflight = mode == 'uefi' and os.environ.get('INSTALLER') == 'true'
    if test_preflight:
        # Blank sparse file in this run's TemporaryDirectory. Never pass a host device.
        target = tmp/'blank.raw'
        with target.open('xb') as f:
            f.truncate(32 * (1 << 30))
        cmd+=['-drive',f'if=virtio,format=raw,snapshot=on,file={target}']
    if mode in ('uefi','usb'):
        ovmf=Path('/usr/share/OVMF')
        shutil.copyfile(ovmf/'OVMF_VARS_4M.fd',tmp/'vars.fd')
        cmd+=['-drive',f'if=pflash,unit=0,format=raw,readonly=on,file={ovmf}/OVMF_CODE_4M.fd',
              '-drive',f'if=pflash,unit=1,format=raw,file={tmp}/vars.fd']
    vm=subprocess.Popen(cmd)
    try:
        for i in range(150):
            if Path(addr).exists():break
            if vm.poll() is not None:raise RuntimeError('QEMU stopped')
            time.sleep(.1)
        with socket.socket(socket.AF_UNIX) as sock:
            sock.settimeout(30)
            sock.connect(addr)
            io=sock.makefile('rwb',buffering=0)
            assert 'QMP' in json.loads(io.readline())
            def qmp(op,**args):
                io.write((json.dumps({'execute':op,'arguments':args})+'\n').encode())
                while True:
                    event=json.loads(io.readline())
                    if 'error' in event:raise RuntimeError(event)
                    if 'return' in event:return event['return']
            def frame(name):
                path=tmp/'frame.ppm'
                qmp('screendump',filename=str(path))
                with Image.open(path) as im:
                    rgb=im.convert('RGB')
                rgb.save(out/(mode+'-'+name+'.png'))
                return rgb
            def key(*codes):
                keys = [{'type':'qcode','data':code} for code in codes]
                qmp('send-key',keys=keys,**{'hold-time':95})
            def difference(a,b):
                diff=ImageChops.difference(a.resize((128,80)),b.resize((128,80)))
                return sum(ImageStat.Stat(diff).mean)/3
            def changed(baseline, name, threshold=7):
                for _ in range(10):
                    time.sleep(1.5)
                    view=frame(name)
                    if difference(baseline,view)>threshold:
                        time.sleep(1)
                        return frame(name)
                raise RuntimeError(f'No visual response for {name} in 15 seconds')
            qmp('qmp_capabilities')
            time.sleep(8)
            frame('boot')
            key('ret')
            start=time.monotonic()
            while time.monotonic()-start<360:
                time.sleep(6)
                im=frame('latest')
                if colorful_desktop(im):
                    time.sleep(8)
                    before=frame('desktop')
                    if not colorful_desktop(before):continue
                    w,h=before.size
                    # Keep an original-resolution detail for checking alignment at the screen edge.
                    before.crop((max(0,w//2-410),h-105,min(w,w//2+410),h)).save(out/(mode+'-dock.png'))
                    key('meta_l')
                    menu=changed(before,'applications',12)
                    key('meta_l')
                    closed=changed(menu,'closed',12)
                    if difference(before,closed)>difference(before,menu)*0.55:
                        raise RuntimeError('Second Super tap did not return to desktop')
                    key('meta_l','f1')
                    panel=changed(closed,'system-menu',1.7)
                    key('esc')
                    changed(panel,'menu-closed',1.7)
                    key('meta_l','j')
                    visualizer=changed(closed,'spectrum',5)
                    key('esc')
                    changed(visualizer,'spectrum-closed',5)
                    key('meta_l','e')
                    files=changed(closed,'files')
                    key('meta_l','i')
                    settings=changed(files,'settings',2)
                    key('meta_l','b')
                    settings=changed(settings,'dock-settings',1.45)
                    key('meta_l','a')
                    changed(settings,'controls',1)
                    key('esc')
                    time.sleep(1)
                    key('meta_l','spc')
                    changed(settings,'search',2)
                    key('esc')
                    time.sleep(1)
                    base=frame('before-widgets')
                    key('meta_l','w')
                    gallery = changed(base,'gallery',1.25)
                    key('meta_l','r')
                    recovery = changed(gallery,'recovery',1)
                    if test_preflight:
                        time.sleep(2)
                        check = frame('before-preflight')
                        key('ctrl','i')
                        # Ignore the panel, Dock, widgets and cursor. Wait for the
                        # amber warning surface inside the centered confirmation.
                        def middle(im):
                            w,h=im.size
                            return im.crop((w//2-230,h//2-140,w//2+230,h//2+140))
                        def amber(im):
                            return sum(1 for r,g,b in middle(im).getdata()
                                       if r > g+5 and g > b+9 and r > b+20)
                        original=middle(check)
                        for _ in range(24):
                            time.sleep(1)
                            prompt=frame('installer-check')
                            if amber(prompt)>amber(check)+6000 and difference(original,middle(prompt))>4:
                                break
                        else:
                            raise RuntimeError('Installer confirmation not visible')
                        time.sleep(1)
                        frame('installer-check')
                        key('esc')
                        for _ in range(15):
                            time.sleep(1)
                            back=frame('after-cancel')
                            if amber(back)<amber(check)+1000 and difference(original,middle(back))<3:
                                break
                        else:
                            raise RuntimeError('Escape did not return to recovery')
                        print('Installer confirmation opened and cancelled on a blank virtual disk')
                    return
            raise RuntimeError('Desktop not detected within 360 seconds. Inspect latest.png.')
    finally:
        if vm.poll() is None:vm.terminate()
        try: vm.wait(timeout=10)
        except subprocess.TimeoutExpired:
            vm.kill()
            vm.wait()

if __name__=='__main__':
    iso,mode=sys.argv[1:]
    assert mode in ('bios','uefi','usb')
    output=Path('screenshots')
    output.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory() as work:
        run(Path(iso).resolve(),mode,output,Path(work))
