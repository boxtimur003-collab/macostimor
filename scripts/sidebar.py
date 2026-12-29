"""Small vector symbols shared by GTK and the local design preview."""
import xml.etree.ElementTree as ET
SYMBOLS = [
    ('248cf7','M4 8Q10 3 16 8M6 11Q10 7.5 14 11M8 13.6Q10 12 12 13.6M10 15.4h.1'),
    ('2385f4','M6 6l8 7-4 3V4l4 3-8 7'),
    ('298bee','M4 10h12M16 10a6 6 0 1 1-12 0 6 6 0 0 1 12 0M10 4q-5 6 0 12 5-6 0-12'),
    ('28bd58','M4 7h11v6H4zM17 9v2M6.5 9.2h5v1.6h-5z'),
    ('858b95','M15 10a5 5 0 1 1-10 0 5 5 0 0 1 10 0M12 10a2 2 0 1 1-4 0 2 2 0 0 1 4 0M10 3v2m0 10v2M3 10h2m10 0h2M5 5l1 1m8 8 1 1M5 15l1-1m8-8 1-1'),
    ('328aed','M4 5h12v8H4zM10 13v2m-3 0h6'),
    ('43a5db','M3 14l4-6 3 4 2-2 5 5H4M14.5 6.5a1 1 0 1 1-2 0 1 1 0 0 1 2 0'),
    ('535864','M16 10a6 6 0 1 1-12 0 6 6 0 0 1 12 0M10 4v12M8 5v10M6 6v8'),
    ('328bf9','M4 5h12v10H4zM7 12.5h6'),
    ('fa485b','M5 13h10l-1.6-2V8a3.4 3.4 0 0 0-6.8 0v3zM9 15h2'),
    ('f25473','M4 8h2l4-3v10l-4-3H4zM13 8q1 2 0 4m2-6q2 4 0 8'),
    ('838997','M3.5 6h13v8h-13zM6 8.6h.15m2.5 0h.15m2.5 0h.15m2.5 0h.15M7 11.6h6'),
    ('818792','M6 8a4 4 0 0 1 8 0v4a4 4 0 0 1-8 0zM10 6v2'),
    ('208bff','M5 5h3v3H5zM12 5h3v3h-3zM5 12h3v3H5zM12 12h3v3h-3z'),
    ('9870dc','M4 6h4m3 0h5M4 14h8m3 0h1M9 4.5v3M13 12.5v3'),
    ('2e89f2','M5.5 9h9v6h-9zM7 9V7a3 3 0 0 1 6 0v2M10 11.5v1'),
    ('4763d6','M4 4h12v5H4zM4 12h5v4H4zM12 12h4v4h-4z'),
]
def install(write):
    for i,(rgb,path) in enumerate(SYMBOLS):
        svg=f"""<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20" viewBox="0 0 20 20">
<defs><linearGradient id="l" x2="0" y2="1"><stop stop-color="#fff" stop-opacity=".2"/><stop offset="1" stop-opacity=".09"/></linearGradient></defs>
<rect width="20" height="20" rx="5" fill="#{rgb}"/><rect width="20" height="20" rx="5" fill="url(#l)"/>
<path d="{path}" stroke="white" fill="none" stroke-width="1.45" stroke-linecap="round" stroke-linejoin="round"/></svg>"""
        ET.fromstring(svg)
        write(f'usr/share/timor/nav{i}.svg',svg)
