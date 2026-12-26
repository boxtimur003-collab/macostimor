use std::{env, fs, path::PathBuf};
fn u16s(b: &mut Vec<u8>, n: usize) {
    b.extend_from_slice(&(n as u16).to_le_bytes())
}
fn u32s(b: &mut Vec<u8>, n: usize) {
    b.extend_from_slice(&(n as u32).to_le_bytes())
}
fn put(b: &mut [u8], i: usize, n: usize) {
    b[i..i + 4].copy_from_slice(&(n as u32).to_le_bytes())
}
fn pad(b: &mut Vec<u8>) {
    while b.len() % 4 != 0 {
        b.push(0)
    }
}
fn wide(b: &mut Vec<u8>, s: &str) {
    for c in s.encode_utf16().chain([0]) {
        u16s(b, c as usize)
    }
}
fn res(name: &str, value: Vec<u8>, text: bool, children: Vec<Vec<u8>>) -> Vec<u8> {
    let mut b = vec![];
    u16s(&mut b, 0);
    u16s(&mut b, if text { value.len() / 2 } else { value.len() });
    u16s(&mut b, text as usize);
    wide(&mut b, name);
    pad(&mut b);
    b.extend(value);
    for c in children {
        pad(&mut b);
        b.extend(c)
    }
    let n = b.len() as u16;
    b[..2].copy_from_slice(&n.to_le_bytes());
    b
}
fn version() -> Vec<u8> {
    let v = env::var("CARGO_PKG_VERSION").unwrap();
    let numbers: Vec<usize> = v.split('.').map(|x| x.parse().unwrap()).collect();
    let a = numbers[0] * 65536 + numbers[1];
    let b = numbers[2] * 65536;
    let mut fixed = vec![];
    for n in [0xfeef04bd, 65536, a, b, a, b, 63, 0, 0x40004, 1, 0, 0, 0] {
        u32s(&mut fixed, n)
    }
    let strings = [
        ("FileDescription", "Timor — рабочий стол"),
        ("CompanyName", "Timor"),
        ("InternalName", "Timor"),
        ("FileVersion", &v),
        ("ProductName", "Timor"),
        ("ProductVersion", &v),
        ("OriginalFilename", "Timor.exe"),
    ]
    .into_iter()
    .map(|(k, s)| {
        let mut b = vec![];
        wide(&mut b, s);
        res(k, b, true, vec![])
    })
    .collect();
    res(
        "VS_VERSION_INFO",
        fixed,
        false,
        vec![
            res(
                "StringFileInfo",
                vec![],
                true,
                vec![res("041904B0", vec![], true, strings)],
            ),
            res(
                "VarFileInfo",
                vec![],
                true,
                vec![res("Translation", vec![0x19, 4, 0xb0, 4], false, vec![])],
            ),
        ],
    )
}
fn icon(n: usize) -> Vec<u8> {
    let mut b = vec![];
    for x in [40, n, 2 * n, 0x00200001, 0, 4 * n * n, 0, 0, 0, 0] {
        u32s(&mut b, x)
    }
    for j in (0..n).rev() {
        for i in 0..n {
            let mut sum = [0.; 4];
            for a in 0..4 {
                for z in 0..4 {
                    let x = ((i * 4 + a) as f32 + 0.5) * 64. / n as f32;
                    let y = ((j * 4 + z) as f32 + 0.5) * 64. / n as f32;
                    let d = (((x - 128.).abs() - 69.).max(0.).powi(2)
                        + ((y - 128.).abs() - 69.).max(0.).powi(2))
                    .sqrt();
                    if d > 54. {
                        continue;
                    }
                    let glow = 1. / (1. + ((x - 193.).powi(2) + (y - 178.).powi(2)) / 2300.);
                    let base = 10. + 23. * (1. - y / 256.).powi(2) + 8. * (1. - x / 256.);
                    let mut rgb = [base + 100. * glow, base + 2. * glow, base + 6. + 6. * glow];
                    if d > 51. {
                        rgb = [83. + 50. * glow, 78., 85.]
                    }
                    let r = ((x - 190.).powi(2) + (y - 183.).powi(2)).sqrt();
                    if r < 22. {
                        rgb = [255., 62. + (202. - y) * 0.9, 62. + (202. - y) * 0.7];
                    }
                    let tt = if n <= 24 {
                        (x >= 46. && x <= 209. && y >= 54. && y < 95.)
                            || (x > 104. && x < 149. && y >= 88. && y < 205.)
                    } else {
                        let xx = (x - 56.) / 18.;
                        let yy = (y - 64.) / 18.;
                        let h = xx.round();
                        let k = yy.round();
                        (h >= 0.
                            && h <= 8.
                            && k >= 0.
                            && k <= 7.
                            && (k <= 1. || h >= 3. && h <= 5.))
                            && ((xx - h).powi(2) + (yy - k).powi(2)) < 0.204
                    };
                    if tt {
                        rgb = [255., 253., 249.]
                    }
                    for l in 0..3 {
                        sum[l] += rgb[l];
                    }
                    sum[3] += 1.;
                }
            }
            let count = sum[3].max(1.);
            b.extend([
                (sum[2] / count) as u8,
                (sum[1] / count) as u8,
                (sum[0] / count) as u8,
                (sum[3] * 255. / 16.) as u8,
            ]);
        }
    }
    b.resize(b.len() + ((n + 31) / 32) * 4 * n, 0);
    b
}
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=Cargo.toml");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let sizes = [16, 20, 24, 32, 40, 48, 64, 96, 128, 256];
    let mut group = vec![0, 0, 1, 0, sizes.len() as u8, 0];
    let mut ico = group.clone();
    let mut images = vec![];
    let mut data: Vec<u8> = vec![];
    for (i, n) in sizes.into_iter().enumerate() {
        let v = icon(n);
        for b in [&mut group, &mut ico] {
            b.extend([n as u8, n as u8, 0, 0, 1, 0, 32, 0]);
            u32s(b, v.len());
        }
        u16s(&mut group, i + 1);
        u32s(&mut ico, 6 + sizes.len() * 16 + data.len());
        data.extend(&v);
        images.push((i + 1, v));
    }
    ico.extend(data);
    fs::write(out.join("Timor.ico"), ico).unwrap();
    let kinds = vec![
        (3, images),
        (14, vec![(101, group)]),
        (16, vec![(1, version())]),
    ];
    let mut r = vec![0; 16 + kinds.len() * 8];
    r[14] = kinds.len() as u8;
    let mut relocation = vec![];
    for (i, (kind, entries)) in kinds.into_iter().enumerate() {
        let base = r.len();
        put(&mut r, 16 + i * 8, kind);
        put(&mut r, 20 + i * 8, base | 0x80000000);
        r.resize(base + 16 + 8 * entries.len(), 0);
        r[base + 14] = entries.len() as u8;
        for (j, (id, bytes)) in entries.into_iter().enumerate() {
            let lang = r.len();
            put(&mut r, base + 16 + j * 8, id);
            put(&mut r, base + 20 + j * 8, lang | 0x80000000);
            r.resize(lang + 40, 0);
            r[lang + 14] = 1;
            put(&mut r, lang + 16, 0x419);
            put(&mut r, lang + 20, lang + 24);
            put(&mut r, lang + 24, lang + 40);
            put(&mut r, lang + 28, bytes.len());
            u32s(&mut relocation, lang + 24);
            u32s(&mut relocation, 0);
            u16s(&mut relocation, 3);
            r.extend(bytes);
            pad(&mut r);
        }
    }
    let mut o = vec![0; 60];
    put(&mut o, 0, 0x18664);
    put(&mut o, 8, 60 + r.len() + relocation.len());
    put(&mut o, 12, 1);
    o[20..25].copy_from_slice(b".rsrc");
    put(&mut o, 36, r.len());
    put(&mut o, 40, 60);
    put(&mut o, 44, 60 + r.len());
    put(&mut o, 52, relocation.len() / 10);
    put(&mut o, 56, 0x40300040);
    o.extend(r);
    o.extend(relocation);
    o.extend(b".rsrc\0\0\0");
    o.extend([0, 0, 0, 0, 1, 0, 0, 0, 3, 0, 4, 0, 0, 0]);
    let obj = out.join("timor-res.o");
    fs::write(&obj, o).unwrap();
    println!("cargo:rustc-link-arg={}", obj.display());
}
