"""Build a standalone design study with the same rendered wallpapers and dock art as the ISO."""
from pathlib import Path
import base64, json, sys, re

def sections():
    src=Path(__file__).parent.parent/'src'
    pages=(src/'main.rs').read_text(encoding="utf-8").split("static PAGES:",1)[1]
    groups=[re.findall(r'Tile\(\s*"([^"]+)",\s*"([^"]*)"',part.split("];",1)[0]) for part in pages.split("    Page(")[1:]]
    sidebar=(src/'settings.rs').read_text(encoding="utf-8").split("static SECTIONS:",1)[1].split("];",1)[0]
    result=[]
    for part in sidebar.split("Section(")[1:]:
        title=part.split('"')[1]
        rows=[groups[int(a)][int(b)] for a,b in re.findall(r'\((\d+), (\d+)\)',part)]
        assert rows, title
        result.append((title,rows))
    assert len(result)==17
    return result

def render(overlay, target):
    base = overlay/'usr/share'
    def url(file, typ):
        return 'data:image/'+typ+';base64,'+base64.b64encode(file.read_bytes()).decode('ascii')
    icons = {p.stem[6:]:url(p,'svg+xml') for p in (base/'icons/hicolor/scalable/apps').glob('timor-*.svg')}
    icons.update({p.stem:url(p,'svg+xml') for p in (base/'timor').glob('*.svg')})
    samples=Path(sys.argv[3]) if len(sys.argv)>3 else overlay/'samples'
    for i in range(7):
        for theme in ('light','dark'):
            key=f'card{i}-{theme}'
            icons[key]=url(samples/(key+'.svg'),'svg+xml')
    walls = {p.stem:url(p,'png') for p in (base/'backgrounds/timor').glob('*.png') if '-' not in p.stem}
    template=(Path(__file__).parent.parent/'assets/preview.html').read_text(encoding='utf-8')
    target.write_text(template.replace('/*IMAGES*/',json.dumps([icons,walls,sections()])),encoding='utf-8')

if __name__ == '__main__':
    render(Path(sys.argv[1]),Path(sys.argv[2]))
