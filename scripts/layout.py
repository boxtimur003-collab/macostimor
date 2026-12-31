"""Write the Timor session into a live-build overlay. No host paths are modified."""
from pathlib import Path
import xml.etree.ElementTree as ET
import sys
sys.dont_write_bytecode=True
from art import draw
import sidebar
import shutil
import struct
import zlib

SRC = Path(__file__).resolve().parents[1]
OUT = Path(sys.argv[1]).resolve()
if OUT == Path(OUT.anchor) or OUT == SRC:
    raise SystemExit('Choose a staging folder')
SKEL = 'etc/skel/.config/'
CONF = SKEL+'xfce4/xfconf/xfce-perchannel-xml/'

def write(name, text):
    dst = OUT / name
    dst.parent.mkdir(parents=True, exist_ok=True)
    dst.write_text(text.rstrip()+'\n', encoding='utf8', newline='\n')
    return dst

sidebar.install(write)

def asset(src, name):
    return write(name, (SRC/'assets'/src).read_text(encoding='utf8'))

def channel(name):
    return ET.Element('channel', name=name, version='1.0')

def prop(node, name, value=None, kind=None):
    if kind is None:
        kind={str:'string', bool:'bool', int:'int', list:'array', type(None):'empty'}[type(value)]
    e=ET.SubElement(node,'property',name=name,type=kind)
    if kind=='array':
        for v in value:
            ET.SubElement(e,'value',type='int' if type(v)==int else 'string',value=str(v))
    elif value is not None:
        e.set('value',str(value).lower() if type(value)==bool else str(value))
    return e

def save(node):
    ET.indent(node)
    write(CONF+node.attrib['name']+'.xml',ET.tostring(node,encoding='unicode'))

def prefs(name,groups):
    c=channel(name)
    for group,values in groups.items():
        p=prop(c,group)
        for k,v in values.items():prop(p,k,v)
    save(c)

def desktop(title,execute,icon,visible=True):
    return f"""[Desktop Entry]
Type=Application
Name={title}
Exec={execute}
Icon={icon}
Terminal=false
NoDisplay={'false' if visible else 'true'}
Categories=Utility;
"""

def wm_theme(dark):
    theme='Timor-Dark' if dark else 'Timor-Light'
    path='usr/share/themes/'+theme+'/xfwm4/'
    base='#28282B' if dark else '#F7F7F8'
    fg='#F7F7FA' if dark else '#20222A'
    write(path+'themerc',f"""active_text_color={fg}
inactive_text_color=#92939E
button_offset=9
button_spacing=0
full_width_title=true
frame_border_top=5
show_app_icon=false
title_shadow_active=false
title_shadow_inactive=false
title_vertical_offset_active=0
title_horizontal_offset=0""")
    # Tiny original pixmaps for the three Xfwm titlebar buttons.
    def button(file,c,shape,show):
        pixels=[]
        for j in range(34):
            row=''
            for i in range(22):
                x,y=i-10,j-16
                marker={'close':abs(x)==abs(y),'hide':y==0,'maximize':x==0 or y==0,'maximize-toggled':y==0}[shape]
                dot=x*x+y*y<=43
                row+=('+' if show and max(abs(x),abs(y))<=3 and marker else 'o') if dot else '.'
            pixels.append(row)
        pix=['22 34 3 1','. c '+base,'o c '+c,'+ c #322633']+pixels
        write(path+file+'.xpm','/* XPM */\nstatic char * timor[] = {\n'+',\n'.join('"'+s+'"' for s in pix)+'};')
    for key,c in [('close','#FF6059'),('hide','#FEBB36'),('maximize','#2CCB4A'),('maximize-toggled','#2CCB4A')]:
        for state in ['active','inactive','pressed','prelight']:
            button(key+'-'+state,c if state!='inactive' else '#92929B',key,state in ['pressed','prelight'])
    for state in ['active','inactive']:
        for name in ['title-'+str(n) for n in range(1,6)]+['top-left','top-right','bottom-left','bottom-right','left','right','bottom']:
            width=12 if name.startswith(('top-','bottom-')) else 2
            height=34 if name.startswith(('top-','title-')) else 5
            pixels=[]
            for j in range(height):
                row=''
                for i in range(width):
                    x=width-1-i if name.endswith('right') else i
                    cut=(name.startswith('top-') and (x-12)**2+max(12-j,0)**2>144) or (name.startswith('bottom-') and max(5-x,0)**2+j*j>25)
                    row+=' ' if cut else '.'
                pixels.append(row)
            pix=[f'{width} {height} 2 1','. c '+base,'  c None']+pixels
            write(path+name+'-'+state+'.xpm','/* XPM */\nstatic char * timor[] = {\n'+',\n'.join('"'+s+'"' for s in pix)+'};')

def make_wallpaper(src,name,small=False):
    # Convert the Rust renderer's own RGB output to PNG for the GTK desktop.
    head,wh,depth,data=src.read_bytes().split(b'\n',3)
    w,h=map(int,wh.split())
    assert head==b'P6' and depth==b'255' and len(data)==w*h*3
    def chunk(t,v):
        return struct.pack('>I',len(v))+t+v+struct.pack('>I',zlib.crc32(t+v))
    if small:
        sw,sh=(112,63) if small==2 else (192,108)
        data=b''.join(data[p:p+3] for y in range(sh) for x in range(sw)
                      for p in (3*((y*h//sh)*w+x*w//sw),))
        w,h=sw,sh
    stride=w*3
    rows=b''.join(b'\0'+data[i:i+stride] for i in range(0,len(data),stride))
    target=OUT/'usr/share/backgrounds/timor'/name
    target.parent.mkdir(parents=True,exist_ok=True)
    target.write_bytes(b'\x89PNG\r\n\x1a\n'+chunk(b'IHDR',struct.pack('>2I5B',w,h,8,2,0,0,0))+chunk(b'IDAT',zlib.compress(rows,4))+chunk(b'IEND',b''))

for file in (SRC/'bin').glob('timor-*'):
    write('usr/local/bin/'+file.name,file.read_text(encoding='utf8')).chmod(0o755)
draw(write)
for mode in ('light','dark','auto'):
    left='#f8f8fc' if mode!='dark' else '#272a34'
    right='#f8f8fc' if mode=='light' else '#272a34'
    write('usr/share/timor/'+mode+'.svg',f"""<svg xmlns="http://www.w3.org/2000/svg" width="82" height="52" viewBox="0 0 82 52">
    <rect x="1" y="1" width="80" height="50" rx="8" fill="#387ad1"/>
    <path d="M1 22Q43 30 81 8V42Q81 51 73 51H10Q1 51 1 43Z" fill="#173962"/>
    <rect x="11" y="14" width="60" height="37" rx="5" fill="{left}"/>
    <path d="M41 14H66Q71 14 71 19V46Q71 51 66 51H41Z" fill="{right}"/>
    <circle cx="18" cy="21" r="2" fill="#ff6558"/><circle cx="25" cy="21" r="2" fill="#ffbd36"/><circle cx="32" cy="21" r="2" fill="#30c547"/>
    </svg>""")

for a in ['center.css','launcher.rasi','search.rasi','picom.conf']:asset(a,'usr/share/timor/'+a)
asset('gtk.css',SKEL+'gtk-3.0/gtk.css')
asset('gtk4.css',SKEL+'gtk-4.0/gtk.css')
for icon in ('timor-grid.svg',):
    asset(icon,'usr/share/icons/hicolor/scalable/apps/'+icon)
asset('dock.theme','usr/share/plank/themes/Timor-Dark/dock.theme')
light=(SRC/'assets/dock.theme').read_text(encoding="utf-8").replace("69;;67;;90;;202","255;;255;;255;;196").replace("40;;39;;61;;215","216;;224;;235;;205")
write('usr/share/plank/themes/Timor-Light/dock.theme',light)
write(SKEL+'gtk-3.0/timor-colors.css',"""@define-color timor_accent #176def;
@define-color timor_ink #ffffff;
@define-color timor_panel rgba(40,39,39,0.46);
""")
write('etc/default/zramswap','ALGO=lz4\nPERCENT=20\nPRIORITY=100')
write(SKEL+'autostart/xfce4-notes-autostart.desktop','[Desktop Entry]\nType=Application\nName=Notes\nHidden=true')
write('etc/X11/Xsession.d/81timor-latitude',"""# Apply this override only to the matching panel and Intel iGPU.
if [ "$(cat /sys/class/dmi/id/product_name 2>/dev/null)" = "Latitude 5420" ] &&
   [ "$(cat /sys/bus/pci/devices/0000:00:02.0/vendor 2>/dev/null)" = "0x8086" ] &&
   [ -r /usr/lib/x86_64-linux-gnu/dri/iHD_drv_video.so ]; then
    export LIBVA_DRIVER_NAME=iHD
fi
""")
write(SKEL+'mpv/mpv.conf' ,'hwdec=auto-safe\nvo=gpu\nkeep-open=no')
write(SKEL+'autostart/org.gnome.Software.desktop','[Desktop Entry]\nType=Application\nName=Software\nHidden=true')
write('etc/systemd/user/timor-theme.service',"""[Unit]
Description=Update Timor theme
[Service]
Type=oneshot
ExecStart=/usr/local/bin/timor-look tick
""")
write('etc/systemd/user/timor-theme.timer',"""[Unit]
Description=Timor daylight schedule
PartOf=graphical-session.target
[Timer]
OnCalendar=*-*-* 07:00:00
OnCalendar=*-*-* 19:00:00
""")
write('etc/systemd/user/timor-glass.service',"""[Unit]
Description=Timor glass compositor
PartOf=graphical-session.target
[Service]
ExecStart=/usr/bin/picom --config /usr/share/timor/picom.conf
ExecStopPost=-/usr/bin/xfconf-query -c xfwm4 -p /general/use_compositing -s true
""")
write('etc/X11/Xsession.d/80timor-menu','export GTK_MODULES="${GTK_MODULES:+$GTK_MODULES:}appmenu-gtk-module"')
write(SKEL+'xfce4/xfconf/xfce-perchannel-xml/xfce4-notifyd.xml','<channel name="xfce4-notifyd" version="1.0"><property name="do-not-disturb" type="bool" value="false"/></channel>')
asset('mimeapps.list',SKEL+'mimeapps.list')
for filename in ('timor.script','timor.plymouth','line.svg'):
    asset(filename,'usr/share/plymouth/themes/timor/'+filename)
# Initial anchors are resolved to primary-screen coordinates on first login.
write(SKEL+'timor/widgets', '1 3 1\n0 9999 9999\n1 9999 9999\n2 9999 9999\n3 9999 9999\n6 9999 9999')
write('etc/systemd/user/timor-widgets.service',"""[Unit]
Description=Desktop widgets
PartOf=graphical-session.target
[Service]
ExecStart=/usr/local/bin/timor-center --desktop-widgets
Restart=on-failure
RestartSec=3s
""")
asset('timor-spectrum.svg','usr/share/icons/hicolor/scalable/apps/timor-spectrum.svg')
write('usr/share/applications/timor-spectrum.desktop',desktop('Визуализатор','timor-center --spectrum','timor-spectrum'))
write('usr/share/applications/timor-updates.desktop',desktop('Обновления','timor-center --updates','system-software-update'))
write('usr/share/applications/timor-widgets.desktop',desktop('Виджеты рабочего стола','timor-widgets','preferences-desktop'))
write('usr/share/applications/timor-restore.desktop',desktop('Установка и восстановление','timor-restore','drive-harddisk'))
write('usr/share/applications/timor-share.desktop',desktop('Передать по Bluetooth','blueman-sendto','bluetooth'))
write('usr/share/applications/timor-notify.desktop',desktop('Не беспокоить','timor-action focus','preferences-desktop-notification'))
write('usr/share/applications/timor-power.desktop',desktop('Сведения о компьютере','timor-action about','computer'))
write('usr/share/applications/timor-archive.desktop',desktop('Архивы','engrampa','package-x-generic',False))

for mode in [True,False]:wm_theme(mode)
if len(sys.argv)>2:
    for n in ['silk','prism','day','night']:
        make_wallpaper(Path(sys.argv[2])/(n+'.ppm'),n+'.png')
        make_wallpaper(Path(sys.argv[2])/(n+'.ppm'),'thumb-'+n+'.png',True)
        make_wallpaper(Path(sys.argv[2])/(n+'.ppm'),'small-'+n+'.png',2)

write('etc/lightdm/lightdm.conf.d/55-timor.conf',"""[Seat:*]
user-session=xfce
autologin-session=xfce
allow-guest=false
""")
write('etc/default/keyboard','XKBMODEL="pc105"\nXKBLAYOUT="us,ru"\nXKBVARIANT=""\nXKBOPTIONS="grp:alt_shift_toggle"')
write('etc/xdg/autostart/timor.desktop',desktop('Рабочий стол','timor-session','timor-settings',False)+'OnlyShowIn=XFCE;\n')
write('usr/share/xfce4/helpers/timor-files.desktop',"""[Desktop Entry]
Type=X-XFCE-Helper
Name=Файлы
Icon=timor-files
StartupNotify=false
X-XFCE-Category=FileManager
X-XFCE-Commands=timor-files;
X-XFCE-CommandsWithParameter=timor-files "%s";
""")
write(SKEL+'xfce4/helpers.rc','WebBrowser=firefox\nFileManager=timor-files\nTerminalEmulator=xfce4-terminal')
write(SKEL+'gtk-3.0/settings.ini','[Settings]\ngtk-decoration-layout=close,minimize,maximize:\ngtk-font-name=Inter 10\ngtk-icon-theme-name=Papirus')
write(SKEL+'xfce4/terminal/terminalrc','[Configuration]\nFontName=JetBrains Mono 11\nColorForeground=#f7f8ff\nColorBackground=#181825\nMiscMenubarDefault=FALSE')
write('usr/share/applications/timor-center.desktop',desktop('Системные настройки','timor-center','timor-settings'))
write('usr/share/applications/timor-apps.desktop',desktop('Приложения','timor-apps','timor-grid',False))
prefs('xsettings',{'Net':{'ThemeName':'Orchis-Light','IconThemeName':'Papirus'},'Gtk':{'FontName':'Inter 10','DecorationLayout':'close,minimize,maximize:','EnableAnimations':True},'Xft':{'Antialias':1,'Hinting':1,'HintStyle':'hintslight'}})
prefs('xfwm4',{'general':{'theme':'Timor-Light','button_layout':'CHM|','title_alignment':'center','title_font':'Inter Semi-Bold 10','use_compositing':True,'show_frame_shadow':True,'show_popup_shadow':True,'workspace_count':3,'tile_on_move':True,'wrap_layout':False,'wrap_windows':False}})
prefs('xfce4-session',{'general':{'SaveOnExit':False,'PromptOnLogout':True}})
prefs('xfce4-screensaver',{'saver':{'enabled':False},'lock':{'enabled':True}})
prefs('xfce4-desktop',{'desktop-icons':{'style':0},'backdrop':{'single-workspace-mode':True,'single-workspace-number':0}})

# The channel uses flat keys for Thunar.
t=channel('thunar')
for k,v in [('misc-volume-management',False),('misc-thumbnail-mode','THUNAR_THUMBNAIL_MODE_ONLY_LOCAL'),('misc-single-click',False),('last-view','ThunarIconView'),('last-show-hidden',False),('last-window-width',920),('last-window-height',585)]:prop(t,k,v)
save(t)
# The live session never opens a newly inserted drive or runs its software automatically.
vol=channel('thunar-volman')
for option in ('automount-drives/enabled','automount-media/enabled','autobrowse/enabled','autorun/enabled','autoopen/enabled'):
    group,key=option.split('/')
    prop(prop(vol,group),key,False)
save(vol)

panel=channel('xfce4-panel')
prop(panel,'configver',2)
panels=prop(panel,'panels',[1])
prop(panels,'dark-mode',True)
top=prop(panels,'panel-1')
prop(top,'position','p=6;x=0;y=0')
prop(top,'position-locked',True)
for key,val in [('size',30),('length',100),('icon-size',20)]:prop(top,key,val,'uint')
plugins=prop(panel,'plugins')
ids=[]
def plugin(kind):
    idx=len(ids)+1
    ids.append(idx)
    return prop(plugins,'plugin-'+str(idx),kind)
def launcher(title,execute,icon):
    p=plugin('launcher')
    name='timor-'+str(len(ids))+'.desktop'
    prop(p,'items',[name])
    write(SKEL+'xfce4/panel/launcher-'+str(len(ids))+'/'+name,desktop(title,execute,icon))
launcher('Системные настройки','timor-center','preferences-system-symbolic')
plugin('appmenu')
plugin('windowmenu')
prop(plugin('separator'),'style',0,'uint')
spacer=plugin('separator')
prop(spacer,'expand',True)
prop(spacer,'style',0,'uint')
prop(plugin('systray'),'square-icons',True)
plugin('xkb')
plugin('notification-plugin')
launcher('Виджеты','timor-widgets','view-grid-symbolic')
launcher('Поиск','timor-search','system-search-symbolic')
launcher('Пункт управления','timor-control','timor-control')
plugin('pulseaudio')
plugin('power-manager-plugin')
clock=plugin('clock')
prop(clock,'mode',2,'uint')
prop(clock,'digital-time-format','%a, %e %b    %H:%M')
prop(clock,'digital-layout',3,'uint')
launcher('Заблокировать сеанс','timor-lock','system-lock-screen-symbolic')
launcher('Выключить или перезагрузить','timor-center --power','system-shutdown-symbolic')
prop(top,'plugin-ids',ids)
save(panel)
# Xfce also uses this template if the user's panel channel has not been loaded yet.
asset_dir=OUT/'etc/xdg/xfce4/panel'
asset_dir.mkdir(parents=True,exist_ok=True)
shutil.copyfile(OUT/(CONF+'xfce4-panel.xml'),asset_dir/'default.xml')
docks=['timor-files','timor-apps','firefox-esr','timor-notes','timor-calendar','timor-photos','timor-video','timor-store','timor-center','timor-trash']
for key,title,cmd,show in [
 ('files','Файлы','timor-files %f',True),('notes','Заметки','xfce4-notes',False),
 ('calendar','Календарь','orage',False),('photos','Фотографии','timor-center --photos %f',True),
 ('video','Медиаплеер','celluloid',False),('store','Магазин приложений','timor-center --store',True),
 ('trash','Корзина','thunar trash:///',False),('search','Поиск','timor-search',True),
 ('control','Пункт управления','timor-control',True),('profile','Режим работы','timor-profile',True),
 ('term','Терминал','xfce4-terminal',False)]:
    icon={'search':'system-search','profile':'battery'}.get(key,'timor-'+key)
    write('usr/share/applications/timor-'+key+'.desktop',desktop(title,cmd,icon,show)+('MimeType=inode/directory;\n' if key=='files' else 'MimeType=image/jpeg;image/png;image/bmp;\n' if key=='photos' else ''))
for i,app in enumerate(docks):
    write(SKEL+f'plank/dock1/launchers/{i:02}.dockitem','[PlankDockItemPreferences]\nLauncher=file:///usr/share/applications/'+app+'.desktop')
for f in OUT.rglob('*.xml'): ET.parse(f)
