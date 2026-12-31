"""Original scalable launchers. Geometry is shared by the dock and settings."""
def draw(write):
    # Position controls remain legible on low-DPI panels without an icon theme.
    for side,transform in [('left','translate(5 9)'),('right','translate(116 9)'),('bottom','translate(34 59)')]:
        row=side=='bottom'
        colors=['#179dff','#fff','#ff8353','#ffd355','#805df4','#27d598','#edf6ff']
        dots=''.join(f'<rect x="{3+9*i if row else 3}" y="{3 if row else 3+9*i}" width="7" height="7" rx="2" fill="{c}"/>' for i,c in enumerate(colors))
        write('usr/share/timor/dock-'+side+'.svg',f"""<svg xmlns="http://www.w3.org/2000/svg" width="134" height="78">
        <defs><linearGradient id="sky" x2="0.15" y2="1">
        <stop stop-color="#14255e"/><stop offset=".42" stop-color="#37a2bf"/><stop offset=".82" stop-color="#f8b5a4"/><stop offset="1" stop-color="#864a7c"/>
        </linearGradient><clipPath id="screen"><rect width="134" height="78" rx="9"/></clipPath></defs>
        <g clip-path="url(#screen)"><rect width="134" height="78" fill="url(#sky)"/>
        <circle cx="92" cy="39" r="8" fill="#ffefcb"/>
        <path d="M0 26L19 32L39 49L63 52L88 57L134 40V78H0Z" fill="#465381"/>
        <path d="M0 39Q24 47 50 61Q65 67 106 54L134 41V78H0Z" fill="#172853"/>
        <path d="M0 0H134V6H0Z" fill="#121732" opacity=".55"/>
        <path d="M8 3H20M24 3H31M111 3H116M119 3H128" stroke="#f8faff" stroke-width="1.5" opacity=".8"/>
        <g transform="{transform}"><rect width="{67 if row else 13}" height="{13 if row else 67}" rx="4" fill="white" fill-opacity=".52"/>{dots}</g></g></svg>""")
    def icon(key,top,bottom,body):
        svg=f"""<svg xmlns="http://www.w3.org/2000/svg" width="128" height="128" viewBox="0 0 128 128">
<defs>
<linearGradient id="t" x1="0.35" x2="0.65" y1="0" y2="1"><stop stop-color="{top}"/><stop offset="1" stop-color="{bottom}"/></linearGradient>
<linearGradient id="rim" x2="0" y2="1"><stop stop-color="white" stop-opacity=".68"/><stop offset=".55" stop-color="white" stop-opacity=".12"/><stop offset="1" stop-color="#142858" stop-opacity=".22"/></linearGradient>
<clipPath id="mask"><rect x="5" y="4" width="118" height="118" rx="29"/></clipPath>
</defs>
<rect x="5" y="7" width="118" height="118" rx="29" fill="#121732" opacity=".17"/>
<rect x="5" y="4" width="118" height="118" rx="29" fill="url(#t)"/>
<g clip-path="url(#mask)">{body}</g>
<rect x="6" y="5" width="116" height="116" rx="28" fill="none" stroke="url(#rim)" stroke-width="2"/></svg>"""
        write('usr/share/icons/hicolor/scalable/apps/timor-'+key+'.svg',svg)
    icon('files','#53ccff','#0353d8',"""
    <path d="M17 39Q17 31 25 31H47L58 41H102Q111 41 111 49V87Q111 98 102 98H26Q17 98 17 89Z" fill="#92dfff"/>
    <rect x="24" y="47" width="80" height="39" rx="6" fill="#fff"/>
    <path d="M13 65Q12 57 21 57H107Q116 57 115 65L111 91Q110 100 101 100H27Q18 100 17 91Z" fill="#e1f6ff"/>
    <path d="M14 64Q14 58 22 58H106Q114 58 114 64" stroke="white" stroke-width="3" fill="none"/>
    <path d="M52 72H76" stroke="#2682eb" stroke-width="6" stroke-linecap="round"/>""")
    icon('video','#35385f','#07091d',"""
    <defs><linearGradient id="play" x2=".95" y2=".6"><stop stop-color="#3fdffc"/><stop offset=".5" stop-color="#8f8bff"/><stop offset="1" stop-color="#ff65ac"/></linearGradient></defs>
    <circle cx="64" cy="63" r="44" stroke="url(#play)" stroke-width="7" fill="none"/>
    <path d="M51 43Q51 38 56 41L89 60Q94 63 89 66L56 85Q51 88 51 83Z" fill="white"/>""")
    icon('notes','#fffffe','#ecebf0',"""
    <path fill="#fcb718" d="M4 3H124V37H4Z"/>
    <path d="M5 38H123" stroke="#d09c27" opacity=".45" stroke-width="2"/>
    <path d="M5 46H123" stroke="#bdb6ae" stroke-width="2" stroke-dasharray="4 4"/>
    <path d="M5 65H123M5 84H123M5 103H123" stroke="#bbc2cd" stroke-width="2"/>""")
    petals=['#ffab00','#ffe024','#75c747','#00bfaf','#0077ff','#7345ed','#eb398f','#ff4c31']
    icon('photos','#ffffff','#eef1f7',''.join(
        f'<ellipse cx="64" cy="36" rx="13" ry="23" transform="rotate({i*45-22.5} 64 63)" fill="{color}" opacity=".82"/>'
        for i,color in enumerate(petals)))
    icon('store','#52bcff','#1954ee',"""
    <path d="M29 47H99L105 95Q105 102 98 102H30Q23 102 23 95Z" fill="white"/>
    <path d="M47 54V41C47 17 81 17 81 41V54" stroke="white" fill="none" stroke-width="8" stroke-linecap="round"/>
    <path d="M64 60V87M51 74L64 87L77 74" fill="none" stroke="#2774f1" stroke-width="7" stroke-linecap="round" stroke-linejoin="round"/>""")
    icon('calendar','#ffffff','#f2f3f9',"""
    <path d="M5 4H123V37H5Z" fill="#ff4843"/>
    <path d="M38 17V26M90 17V26" stroke="#fff" stroke-width="7" stroke-linecap="round"/>"""+
    ''.join(f'<circle cx="{x}" cy="{y}" r="{9 if x==75 and y==75 else 5}" fill="{("#ff4843" if x==75 and y==75 else "#384055")}"/>' for x in [31,53,75,97] for y in [53,75,97]))
    icon('control','#8594ac','#323a50','''<rect x="25" y="31" width="78" height="27" rx="13" fill="#27304a"/><circle cx="42" cy="44.5" r="10" fill="white"/><rect x="25" y="69" width="78" height="27" rx="13" fill="#61caff"/><circle cx="86" cy="82.5" r="10" fill="white"/>''')
    icon('term','#525d72','#101521','''<path d="M28 42L48 60L28 78M58 84H91" stroke="white" fill="none" stroke-width="8" stroke-linecap="round" stroke-linejoin="round"/>''')
    icon('settings','#e9eff8','#828fa6',"""
    <circle cx="64" cy="63" r="47" fill="#222b3a" stroke="#f8fbff" stroke-width="3"/>
    <circle cx="64" cy="63" r="39" stroke="#99a8bf" stroke-width="8" stroke-dasharray="3.6 4.06" fill="none"/>
    <circle cx="64" cy="63" r="28" stroke="url(#t)" stroke-width="15" stroke-dasharray="9 7" fill="none"/>
    <circle cx="64" cy="63" r="22" fill="#293448" stroke="#e0e6ef" stroke-width="8"/>
    <circle cx="64" cy="63" r="14" fill="none" stroke="#8292a8" stroke-width="3"/>""")
    icon('trash','#e8f2ff','#97a8c1',"""
    <path d="M30 43H98L93 98Q91 106 84 106H44Q37 106 35 98Z" fill="#637792"/>
    <path d="M27 33H101M52 23H76" stroke="#4c617e" stroke-linecap="round" stroke-width="8"/>
    <path d="M49 56L51 91M64 56V91M79 56L77 91" stroke="#f0f8ff" stroke-width="6" stroke-linecap="round"/>""")
