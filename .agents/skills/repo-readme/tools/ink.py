"""Ukuru kerapatan tinta dari PNG hasil render (resvg).

Alat ini dipakai karena metrik bbox gabungan terlalu murah hati: kartu yang
isinya kosong tetap dihitung 'tertutup'. Yang dilihat pengguna adalah piksel.
Hasil: persentase piksel tinta, pita baris yang nyaris kosong, dan kolom yang
nyaris kosong.
"""
import struct
import sys
import zlib
from pathlib import Path

PREVIEW = Path(__file__).resolve().parent / "preview"


def read_png(path):
    data = path.read_bytes()
    assert data[:8] == b"\x89PNG\r\n\x1a\n", "bukan PNG"
    pos, w, h, depth, ctype, idat = 8, 0, 0, 8, 6, b""
    while pos < len(data):
        ln = struct.unpack(">I", data[pos:pos + 4])[0]
        typ = data[pos + 4:pos + 8]
        body = data[pos + 8:pos + 8 + ln]
        if typ == b"IHDR":
            w, h, depth, ctype = struct.unpack(">IIBB", body[:10])
        elif typ == b"IDAT":
            idat += body
        pos += 12 + ln
    raw = zlib.decompress(idat)
    ch = {0: 1, 2: 3, 3: 1, 4: 2, 6: 4}[ctype]
    assert depth == 8, "hanya 8-bit"
    stride = w * ch
    out = bytearray()
    prev = bytearray(stride)
    i = 0
    for _ in range(h):
        f = raw[i]
        i += 1
        line = bytearray(raw[i:i + stride])
        i += stride
        for x in range(stride):
            a = line[x - ch] if x >= ch else 0
            b = prev[x]
            c = prev[x - ch] if x >= ch else 0
            if f == 1:
                line[x] = (line[x] + a) & 255
            elif f == 2:
                line[x] = (line[x] + b) & 255
            elif f == 3:
                line[x] = (line[x] + ((a + b) >> 1)) & 255
            elif f == 4:
                pp = a + b - c
                pa, pb, pc = abs(pp - a), abs(pp - b), abs(pp - c)
                pr = a if (pa <= pb and pa <= pc) else (b if pb <= pc else c)
                line[x] = (line[x] + pr) & 255
        out += line
        prev = line
    return w, h, ch, bytes(out)


def analyse(name, png):
    w, h, ch, px = read_png(png)
    bg = px[:ch]
    if ch == 4:
        bg = px[0:3]

    def ink_at(x, y):
        o = (y * w + x) * ch
        return sum(abs(px[o + k] - bg[k]) for k in range(3)) > 26

    rows, cols = [], []
    step = max(1, w // 440)
    for y in range(h):
        n = sum(1 for x in range(0, w, step) if ink_at(x, y))
        rows.append(n / (w / step))
    for x in range(0, w, step):
        n = sum(1 for y in range(h) if ink_at(x, y))
        cols.append(n / h)
    total = sum(1 for y in range(0, h, step) for x in range(0, w, step) if ink_at(x, y))
    dens = 100.0 * total / ((h / step) * (w / step))

    def runs(prof, thr):
        out, run = [], None
        for i, v in enumerate(prof):
            if v < thr and run is None:
                run = i
            elif v >= thr and run is not None:
                if i - run >= max(4, 0.02 * len(prof)):
                    out.append((run, i - 1))
                run = None
        if run is not None and len(prof) - run >= max(4, 0.02 * len(prof)):
            out.append((run, len(prof) - 1))
        return out

    dead_r = runs(rows, 0.02)
    dead_c = runs(cols, 0.02)
    mati_baris = sum(b - a + 1 for a, b in dead_r) / float(h) * 100
    mati_kolom = sum(b - a + 1 for a, b in dead_c) / float(w) * 100
    lebar = max([(b - a + 1) for a, b in dead_r], default=0)
    print("%-20s %4dx%-4d tinta %5.1f%%  baris mati %4.1f%% (pita terlebar %dpx)  "
          "kolom mati %4.1f%%  pita %s"
          % (name, w, h, dens, mati_baris, lebar, mati_kolom, dead_r[:4] or "-"))
    return dens


if __name__ == "__main__":
    for p in sorted(PREVIEW.glob("*.png")):
        if "dark-desk" not in p.name:
            continue
        analyse(p.name.replace("-desk.png", ""), p)
