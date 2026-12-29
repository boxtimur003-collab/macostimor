"""Original scalable launchers. Geometry is shared by the dock and settings."""
def draw(write):
    def icon(key,top,bottom,body):
        svg=f"""<svg xmlns="http://www.w3.org/2000/svg" width="128" height="128" viewBox="0 0 128 128">
<defs><linearGradient id="t" x1="0.3" x2="0.65" y1="0" y2="1"><stop stop-color="{top}"/><stop offset="1" stop-color="{bottom}"/></linearGradient></defs>
<rect x="5" y="6" width="118" height="118" rx="29" fill="#121732" opacity=".16"/>
<rect x="5" y="4" width="118" height="118" rx="29" fill="url(#t)" stroke="#ffffff" stroke-opacity=".28"/>
{body}</svg>"""
        write('usr/share/icons/hicolor/scalable/apps/timor-'+key+'.svg',svg)
    icon('files','#53c8ff','#1464d9','''<path d="M22 40Q22 34 29 34H51L61 43H98Q105 43 105 50V85Q105 94 96 94H31Q22 94 22 85Z" fill="#c6ecff"/>
    <rect x="30" y="48" width="67" height="31" rx="4" fill="white"/><path d="M19 58Q19 54 24 54H104Q109 54 109 59L104 88Q103 96 94 96H34Q25 96 24 88Z" fill="#f1fbff"/>
    <path d="M37 78H61" stroke="#349df5" stroke-width="5" stroke-linecap="round"/>''')
    icon('video','#505379','#1a1b31','''<circle cx="64" cy="63" r="44" stroke="#65d9ff" stroke-width="7" fill="none"/>
    <path d="M51 44Q51 40 56 42L88 60Q92 63 88 66L56 85Q51 87 51 82Z" fill="white"/>''')
    icon('notes','#ffcf4f','#fa9426','''<rect x="25" y="26" width="78" height="77" rx="9" fill="#fffdf5"/><path d="M36 47H90M36 62H90M36 77H73" stroke="#d6b088" stroke-width="4" stroke-linecap="round"/>
    <path d="M44 21V33M65 21V33M85 21V33" stroke="#55361d" stroke-width="5" stroke-linecap="round"/>''')
    icon('photos','#bff3dd','#228f8f','''<circle cx="80" cy="42" r="15" fill="#ffefab"/><path d="M15 83L45 51L73 79L90 67L113 89Q106 109 89 109H37Q20 109 15 83" fill="#136773"/><path d="M19 94Q44 82 75 91L107 97Q101 111 86 111H40Q26 111 19 94" fill="#f3fffb"/>''')
    icon('store','#5394ff','#3e42d5','''<path d="M32 46H96L102 99H26Z" fill="white"/><path d="M48 54V41C48 17 80 17 80 41V54" stroke="white" fill="none" stroke-width="7" stroke-linecap="round"/><path d="M64 60V83M52 72L64 84L76 72" fill="none" stroke="#4860ea" stroke-width="6" stroke-linecap="round" stroke-linejoin="round"/>''')
    icon('calendar','#ff7369','#eb3848','''<rect x="23" y="31" width="82" height="75" rx="11" fill="white"/><path d="M40 23V39M88 23V39" stroke="#773b45" stroke-width="7" stroke-linecap="round"/>'''+''.join(f'<circle cx="{x}" cy="{y}" r="5" fill="{("#ec4455" if x==64 and y==70 else "#444555")}"/>' for x in [43,64,85] for y in [53,70,87]))
    icon('control','#8594ac','#323a50','''<rect x="25" y="31" width="78" height="27" rx="13" fill="#27304a"/><circle cx="42" cy="44.5" r="10" fill="white"/><rect x="25" y="69" width="78" height="27" rx="13" fill="#61caff"/><circle cx="86" cy="82.5" r="10" fill="white"/>''')
    icon('term','#525d72','#101521','''<path d="M28 42L48 60L28 78M58 84H91" stroke="white" fill="none" stroke-width="8" stroke-linecap="round" stroke-linejoin="round"/>''')
    icon('settings','#e3e7ed','#87909e','''<circle cx="64" cy="63" r="43" fill="#343d50"/><circle cx="64" cy="63" r="29" stroke="#dce2e9" stroke-width="14" stroke-dasharray="8 7.18" fill="none"/><circle cx="64" cy="63" r="19" fill="#343d50" stroke="#dce2e9" stroke-width="8"/>''')
    icon('trash','#f6f9ff','#adb8ca','''<path d="M31 43H97L92 98Q90 105 83 105H45Q37 105 36 98Z" fill="#8291a8"/><path d="M30 33H98M53 24H75" stroke="#536178" stroke-linecap="round" stroke-width="7"/><path d="M51 55V89M64 55V89M77 55V89" stroke="#f6f8fc" stroke-width="5" stroke-linecap="round"/>''')
