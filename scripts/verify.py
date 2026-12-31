"""Static and staging checks. Python >= 3.11, no external dependencies."""
import configparser
from pathlib import Path
import re
import subprocess
import sys
import tempfile
sys.dont_write_bytecode=True
import tomllib
import xml.etree.ElementTree as ET

ROOT = Path(__file__).resolve().parents[1]


def read(path):
    data = path.read_bytes()
    assert b'\r' not in data and b'\0' not in data, path
    return data.decode('utf-8')


def section(path, name):
    doc = configparser.ConfigParser(interpolation=None)
    doc.read_string(read(path))
    return doc[name]


def check_rofi_units(path):
    # Catch CSS viewport sizes even on hosts without rofi. Its parser runs in Debian.
    source = read(path)
    tokens = r'"(?:\\.|[^"\\])*"|/\*.*?\*/|//[^\n]*|(?<![\w#])\d+(?:\.\d+)?(?:d?v[wh]|vmin|vmax|rem)\b'
    for match in re.finditer(tokens, source, re.S | re.I):
        if match[0][0].isdigit():
            line = source.count('\n', 0, match.start()) + 1
            raise ValueError(f'{path.name}:{line} - unsupported rofi distance {match[0]}, use px')


assert sys.flags.optimize == 0
for theme in ('launcher.rasi', 'search.rasi'):
    check_rofi_units(ROOT/'assets'/theme)
assert (ROOT / '.github/workflows/timor-iso.yml').is_file()
packages = read(ROOT / 'packages.list').splitlines()
assert len(set(packages)) == len(packages)
assert all(re.fullmatch('[a-z0-9][a-z0-9.+-]+', pkg) for pkg in packages)
for name in 'lightdm xfce4-session thunar celluloid xcape rofi plank xfwm4 xfce4-panel live-config-systemd live-boot linux-image-amd64'.split():
    assert name in packages, name
package = tomllib.loads(read(ROOT/'Cargo.toml'))['package']
assert package['name'] == 'timor-center'
assert package['rust-version'] == '1.85'
version = package['version']
assert tomllib.loads(read(ROOT/'Cargo.lock'))['package'][0]['version'] == version
assert f'Timor OS Live {version}' in read(ROOT/'README.md')
for release in ['1.0',*[f'1.{v}' for v in range(1,10)],'2.0']:
    assert release in read(ROOT/'ROADMAP.md')
assert 'Timor OS '+version in read(ROOT/'scripts/0900-timor.hook.chroot')
for path in ('scripts/build.sh','.github/workflows/timor-iso.yml'):
    assert f'Timor-OS-{version}-amd64.iso' in read(ROOT/path), path
for path in ('scripts/usb.py','scripts/0900-timor.hook.chroot'):
    assert f'Timor OS Live {version}' in read(ROOT/path), path
assert len(tomllib.loads(read(ROOT/'Cargo.lock'))['package']) == 1
for path in list((ROOT/'bin').glob('*')) + list((ROOT/'scripts').glob('*.sh')) + list((ROOT/'scripts').glob('*.chroot')):
    assert read(path).startswith('#!/bin/bash\n'), path
for path in (ROOT/'scripts').glob('*.py'):
    compile(read(path), str(path), 'exec')
for path in (ROOT/'src').glob('*.rs'):
    assert 'windows_sys' not in read(path)

with tempfile.TemporaryDirectory() as work:
    art = Path(work)
    stage = art / 'overlay'
    for mode in ('silk','prism','day','night'):
        (art / (mode+'.ppm')).write_bytes(b'P6\n2 1\n255\n'+bytes(range(6)))
    subprocess.run([sys.executable, str(ROOT/'scripts/layout.py'), str(stage), str(art)], check=True)
    for path in stage.rglob('*.png'):
        assert path.read_bytes().startswith(b'\x89PNG\r\n\x1a\n')
    assert len(list(stage.rglob('*.png'))) == 12
    for path in stage.rglob('*.xml'):
        ET.parse(path)
    for icon in (stage/'usr/share/icons/hicolor/scalable/apps').glob('timor-*.svg'):
        ET.parse(icon)
    for position in ('left','bottom','right'):
        ET.parse(stage/f'usr/share/timor/dock-{position}.svg')
    for name in ('menu','files','notes','calendar','photos','video','calc','edit','zip','term','spectrum','store','settings','widget','control','find','update','repair'):
        assert (stage/f'usr/share/icons/hicolor/scalable/apps/timor-{name}.svg').exists()
    for mode in ('Dark','Light'):
        theme=section(stage/f'usr/share/plank/themes/Timor-{mode}/dock.theme','PlankDockTheme')
        assert 0 < float(theme['TopPadding']) < float(theme['BottomPadding']) <= 3
        assert 0 < float(theme['IndicatorSize']) < 2
    thunar=ET.parse(stage/'etc/skel/.config/xfce4/xfconf/xfce-perchannel-xml/thunar.xml')
    assert thunar.find("./property[@name='misc-volume-management']").attrib['value']=='false'
    seat=section(stage/'etc/lightdm/lightdm.conf.d/55-timor.conf','Seat:*')
    assert seat['user-session']=='xfce' and 'autologin-user' not in seat
    assert 'username=timor' in read(ROOT/'scripts/build.sh')
    for icon in (stage/'usr/share/icons/hicolor/scalable/apps').glob('*.svg'):
        ET.parse(icon)
    cfg = stage / 'etc/skel/.config'
    panel = ET.parse(stage/'etc/xdg/xfce4/panel/default.xml')
    ids = [v.attrib['value'] for v in panel.findall(".//property[@name='plugin-ids']/value")]
    plugins = panel.findall("./property[@name='plugins']/property")
    assert 'timor-center --menu' in read(cfg/'xfce4/panel/launcher-1/timor-1.desktop')
    assert len(ids) == len(plugins) == len(set(ids))
    for i, p in zip(ids, plugins):
        assert p.attrib['name'] == 'plugin-'+i
        if p.attrib['value'] == 'launcher':
            entry = p.find("./property[@name='items']/value").attrib['value']
            assert (cfg/'xfce4/panel'/('launcher-'+i)/entry).is_file()
    for path in stage.rglob('*.desktop'):
        item = section(path,'Desktop Entry')
        if item.get('Hidden')=='true': continue
        if item['Type']=='X-XFCE-Helper':
            assert item['X-XFCE-Commands']=='timor-files;'
            continue
        cmd = item['Exec'].split()[0]
        if item['Icon'].startswith('timor'):
            assert (stage/'usr/share/icons/hicolor/scalable/apps'/(item['Icon']+'.svg')).is_file()
        if cmd.startswith('timor-') and cmd != 'timor-center':
            assert (stage/'usr/local/bin'/cmd).is_file(), cmd
    for unit in ('timor-widgets.service','timor-glass.service','timor-theme.timer','timor-theme.service'):
        assert (stage/'etc/systemd/user'/unit).exists()
    assert 'Latitude 5420' in read(stage/'etc/X11/Xsession.d/81timor-latitude')
    for key in ('<Super>space','<Super>e','<Super>a','<Super>i','<Super>l'):
        assert key in read(stage/'usr/local/bin/timor-session')
    from preview import sections
    assert not (stage/'usr/share/icons/hicolor/scalable/apps/timor.svg').exists()
    for i, (name, commands) in enumerate(sections()):
        assert name and commands
        ET.parse(stage/f'usr/share/timor/nav{i}.svg')
    service=read(stage/'etc/systemd/user/timor-widgets.service')
    assert 'timor-center --desktop-widgets' in service
    assert 'conky' not in service
    assert (cfg/'gtk-4.0/gtk.css').exists()
    assert 'timor-center --widgets' in read(stage/'usr/local/bin/timor-widgets')
    assert 'timor-widgets' in read(stage/'usr/local/bin/timor-session')
    assert (cfg/'timor/widgets').read_text().splitlines()[0]=='1 3 1'
    assert (stage/'usr/share/xfce4/helpers/timor-files.desktop').exists()
    for theme in ('launcher.rasi', 'search.rasi'):
        assert read(stage/'usr/share/timor'/theme) == read(ROOT/'assets'/theme)
    launcher = read(stage/'usr/local/bin/timor-apps')
    assert (stage/'usr/local/bin/timor-grid').exists()
    assert '-modes apps:timor-grid,window' in launcher and 'Control+Tab' in launcher
    assert 'mode-switcher' in read(stage/'usr/share/timor/launcher.rasi')
    for key in ('position','zoom-enabled','zoom-percent','hide-mode','pinned-only'):
        assert 'prop=' + key in read(stage/'usr/local/bin/timor-setting')
    dock = sorted((cfg/'plank/dock1/launchers').glob('*.dockitem'))
    session=read(stage/'usr/local/bin/timor-session')
    assert re.findall(r"'([0-9][0-9][.]dockitem)'",session)==[p.name for p in dock]
    assert 'timor-files.desktop' in read(dock[0]) and 'timor-trash.desktop' in read(dock[-1])
    assert "<Super>b" in session and "timor-center --dock" in session
    refs = {section(p, 'PlankDockItemPreferences')['Launcher'] for p in dock}
    assert len(refs) == len(dock) == 10
    assert all(r.startswith('file:///usr/share/applications/') and r.endswith('.desktop') for r in refs)
    mime = section(cfg/'mimeapps.list', 'Default Applications')
    assert mime['inode/directory'] == 'timor-files.desktop;'
    assert all('Celluloid.desktop;' in value for k, value in mime.items() if k.startswith('video/'))
    assert 'video/mp4' in mime
    for app in ('store','updates','spectrum'):
        assert section(stage/f'usr/share/applications/timor-{app}.desktop','Desktop Entry')['Exec'] == f'timor-center --{app}'
    for cmd in ('timor-package','timor-install','timor-restore'):
        assert (stage/'usr/local/bin'/cmd).is_file()
    assert 'tile_left_key' in read(stage/'usr/local/bin/timor-session')
    assert '<Super>r' in read(stage/'usr/local/bin/timor-session')
    assert section(stage/'usr/share/applications/timor-restore.desktop','Desktop Entry')['Exec']=='timor-restore'
    assert '<Super>j' in read(stage/'usr/local/bin/timor-session')
    assert '<Super>u' in read(stage/'usr/local/bin/timor-session')
    photos = section(stage/'usr/share/applications/timor-photos.desktop', 'Desktop Entry')
    assert photos['Exec'] == 'timor-center --photos %f'
    for fmt in ['image/jpeg','image/png','image/bmp']:
        assert mime[fmt] == 'timor-photos.desktop;' and fmt in photos['MimeType'].split(';')
    for mode in ('Light','Dark'):
        folder = stage / ('usr/share/themes/Timor-'+mode+'/xfwm4')
        assert len(list(folder.glob('*.xpm'))) == 40
        for button in ('close','hide','maximize'):
            assert (folder/(button+'-active.xpm')).is_file()
    print(f'OK: {len(packages)} package names, {len(ids)} panel items, {len(dock)} dock items, {len(mime)} MIME defaults, two themes')
