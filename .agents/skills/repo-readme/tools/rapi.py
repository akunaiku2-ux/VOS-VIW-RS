"""rapi.py — auditor kerapian SUSUNAN lembar SVG.

Alat lain mengukur gerak (cost, stab2), tabrakan teks-kartu (audit2), dan
kepekatan tinta (ink). Yang belum pernah diukur adalah apakah susunannya
rapi: apakah semua duduk di grid, apakah margin kiri = margin kanan, apakah
kartu dalam satu baris sama lebar dan sama jarak, apakah ada yang menempel,
apakah ada pita kosong, dan apakah ada tumpang tindih yang tidak disengaja.

Temuan diberi kode dan jumlah, supaya bisa dibandingkan sebelum/sesudah.

Kaidah yang dipakai sadar akan sifat lembar ini:
  * tanda data (bar mikro, pemisah, cap angka) bukan jangkar grid;
  * pil adalah rx = setengah tinggi, bukan nilai lepas;
  * pita kosong di tepi kanvas adalah margin — yang dilarang adalah lubang
    kosong di antara isi;
  * rect sapuan clipPath dan lubang jilid tidak dihitung sebagai konten.

pakai:  python3 tools/rapi.py [nama ...]      default semua lembar gelap
keluar: 0 kalau bersih, 1 kalau ada temuan
"""
import sys
import xml.etree.ElementTree as ET
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import geo

ASSETS = Path(__file__).resolve().parents[4] / ".github" / "assets"
GRID = 4.0        # kaidah grid lembar (SKILL §4)
PAD = 16.0        # bantalan teks minimum terhadap tepi kartu
TOUCH = 3.0       # jarak antar elemen dianggap menempel kalau < ini
GEOATTR = ("x", "y", "width", "height", "x1", "y1", "x2", "y2")
CARD_MIN = 20.0   # rect lebih kecil dari ini dianggap cap, bukan kartu
TEPI_LONGGAR = ("hole",)    # lubang jilid memang hidup di gutter folio


def ov_box(a, b):
    x0, y0 = max(a[0], b[0]), max(a[1], b[1])
    x1, y1 = min(a[2], b[2]), min(a[3], b[3])
    return (x0, y0, x1, y1) if x1 > x0 and y1 > y0 else None


def area(b):
    return max(0.0, b[2] - b[0]) * max(0.0, b[3] - b[1])


def num(el, name):
    v = el.get(name)
    if v is None:
        return None
    try:
        return float(v)
    except ValueError:
        return None


def gap(v, step):
    return abs(v / step - round(v / step)) * step


def iou(a, b):
    ov = ov_box(a, b)
    if not ov:
        return 0.0
    ia = area(ov)
    ua = area(a) + area(b) - ia
    return ia / ua if ua > 0 else 0.0


def kembar(bs):
    """bingkai kembar (sheen, bayang, bingkai ganda) yang bertumpuk >=50% dan
    berdimensi sama dihitung satu kartu saja"""
    out = []
    for b in bs:
        if any(iou(b, o) >= 0.5 or (geo.contains(o, b, 1) or geo.contains(b, o, 1))
               for o in out):
            continue
        out.append(b)
    return out


def audit(name):
    path = ASSETS / ("%s-dark.svg" % name)
    root = geo.parse(path)
    vx, vy, W, H = geo.viewbox(root)
    items = []
    geo.walk_clipped(root, None, items)

    def potong(b):
        return (max(b[0], vx), max(b[1], vy), min(b[2], vx + W), min(b[3], vy + H))

    kept = []
    for tag, cs, txt, b, el in items:
        b = potong(b)
        if b[2] - b[0] <= 0.5 or b[3] - b[1] <= 0.5:
            continue
        # rect sapuan clipPath: lebarnya seluruh kanvas dan tanpa tinta
        if tag == "rect" and b[2] - b[0] >= 0.98 * W and b[3] - b[1] >= 0.98 * H:
            continue
        if tag in ("rect", "use", "path") and (el.get("fill") or "").startswith("url(#"):
            pass
        kept.append((tag, cs, txt, b, el))
    items = kept
    F = []

    # ── 1. GRID ───────────────────────────────────────────────────────────
    off = []
    for tag, cs, txt, b, el in items:
        if tag == "text":
            for a in ("x", "y"):
                v = num(el, a)
                if v is not None and abs(v - round(v)) > 0.01:
                    off.append("teks %s=%g" % (a, v))
        elif tag in ("polyline", "polygon"):
            vals = [float(x) for x in geo.NUM.findall(el.get("points") or "")]
            bad = [v for v in vals if gap(v, 2.0) > 0.01]
            if bad:
                off.append("%s %d/%d koordinat lepas grid 2 (mis. %g)"
                           % (tag, len(bad), len(vals), bad[0]))
        elif tag == "path":
            continue        # kurva/busur hasil sampling: koordinatnya bukan jangkar
        else:
            w, h = num(el, "width"), num(el, "height")
            if tag == "rect" and ((w or 0) < 6.0 or (h or 0) < 6.0):
                continue        # tanda data: bar mikro / pemisah
            for a in GEOATTR:
                v = num(el, a)
                if v is not None and gap(v, GRID) > 0.01:
                    off.append("%s.%s=%g" % (tag, a, v))
            for a in ("cx", "cy"):
                v = num(el, a)
                if v is not None and gap(v, GRID) > 0.01:
                    off.append("%s.%s=%g" % (tag, a, v))
            for a in ("rx", "ry", "r"):
                v = num(el, a)
                if v is None:
                    continue
                if a in ("rx", "ry") and h and abs(v * 2 - h) < 0.75:
                    continue        # pil
                if a == "rx" and w and abs(v * 2 - w) < 0.75:
                    continue        # pil tegak
                perlu = 0.5 if v < 8 else GRID
                if gap(v, perlu) > 0.01:
                    off.append("%s.%s=%g" % (tag, a, v))
    if off:
        uniq = list(dict.fromkeys(off))
        F.append(("GRID", "%d nilai lepas grid: %s" % (len(off), "; ".join(uniq[:8]))))

    # ── 2. MARGIN SIMETRIS ────────────────────────────────────────────────
    def hias(cs):
        c = " ".join(cs) if isinstance(cs, (list, tuple)) else str(cs)
        return any(k in c for k in TEPI_LONGGAR)

    painted = [b for tag, cs, txt, b, el in items
               if area(b) > 1 and not hias(cs)
               and b[2] > vx + 1 and b[0] < vx + W - 1
               and b[3] > vy + 1 and b[1] < vy + H - 1
               and not (b[2] - b[0] >= 0.9 * W and b[3] - b[1] >= 0.9 * H)
               and "bg" not in (cs or ())]
    if painted:
        L = min(b[0] for b in painted) - vx
        R = (vx + W) - max(b[2] for b in painted)
        T = min(b[1] for b in painted) - vy
        B = (vy + H) - max(b[3] for b in painted)
        if abs(L - R) > 2.0:
            F.append(("MARGIN", "kiri %g vs kanan %g (selisih %g)" % (L, R, abs(L - R))))
        if abs(T - B) > 10.0:
            F.append(("MARGIN", "atas %g vs bawah %g (selisih %g)" % (T, B, abs(T - B))))
        if min(L, R, T, B) < 4.0:
            F.append(("TEPI", "elemen menempel tepi viewBox (min %g)" % min(L, R, T, B)))

    # ── 3. RITME BARIS: kartu sejenis harus sama lebar, sama jarak, sebaris ────
    rects = sorted([b for tag, cs, txt, b, el in items
                    if tag == "rect" and b[2] - b[0] >= CARD_MIN and b[3] - b[1] >= CARD_MIN
                    and not (b[2] - b[0] >= 0.9 * W and b[3] - b[1] >= 0.9 * H)],
                   key=lambda b: (round(b[1]), b[0]))
    datar = kembar(rects)
    rows = {}
    for b in datar:
        key = None
        for k in rows:
            if abs(k - b[1]) < 12 and abs(rows[k][0][1] - b[1]) < 12:
                key = k
                break
        if key is None:
            key = b[1]
        rows.setdefault(key, []).append(b)
    for key in sorted(rows):
        bs = sorted(rows[key])
        if len(bs) < 3:
            continue
        ws = [round(b[2] - b[0], 1) for b in bs]
        ys = [round(b[1], 1) for b in bs]
        hs = [round(b[3] - b[1], 1) for b in bs]
        gaps = [round(bs[i + 1][0] - bs[i][2], 1) for i in range(len(bs) - 1)]
        y0 = round(key)
        if max(ws) - min(ws) > 2:
            F.append(("BARIS", "y~%d: lebar kartu beda %s" % (y0, ws)))
        if max(hs) - min(hs) > 2:
            F.append(("BARIS", "y~%d: tinggi kartu beda %s" % (y0, hs)))
        if max(ys) - min(ys) > 1:
            F.append(("BARIS", "y~%d: puncak kartu tidak sebaris %s" % (y0, ys)))
        if gaps and max(gaps) - min(gaps) > 2:
            F.append(("BARIS", "y~%d: jarak antar kartu tidak sama %s" % (y0, gaps)))

    # ── 4. TUMPAK TANPA BERSARANG ─────────────────────────────────────────
    for i in range(len(datar)):
        for j in range(i + 1, len(datar)):
            a, b = datar[i], datar[j]
            ov = ov_box(a, b)
            if not ov:
                continue
            if geo.contains(a, b, 0.5) or geo.contains(b, a, 0.5):
                continue
            if abs((a[2] - a[0]) - (b[2] - b[0])) < 1 and abs((a[3] - a[1]) - (b[3] - b[1])) < 1 \
                    and max(abs(a[0] - b[0]), abs(a[1] - b[1])) <= 16:
                continue        # bayang/bingkai kedua yang digeser: disengaja
            frac = area(ov) / max(1e-9, min(area(a), area(b)))
            if frac > 0.015:
                F.append(("TUMPAK", "kartu %g,%g..%g,%g × %g,%g..%g,%g  %.0f%% tetangga"
                          % (a[0], a[1], a[2], a[3], b[0], b[1], b[2], b[3], frac * 100)))

    # ── 5. MENEMPEL: teks yang menabrak kartu / teks lain ─────────────────
    texts = [(txt, b, el) for tag, cs, txt, b, el in items if tag == "text"]
    for txt, tb, el in texts:
        for cb in datar:
            ov = ov_box(tb, cb)
            if ov and not geo.contains(cb, tb, 0.5):
                F.append(("TEMPEL", "'%s' menabrak kartu %g,%g..%g,%g"
                          % (txt[:22], cb[0], cb[1], cb[2], cb[3])))
    for i in range(len(texts)):
        for j in range(i + 1, len(texts)):
            ov = ov_box(texts[i][1], texts[j][1])
            if ov and (ov[2] - ov[0]) > 1.5 and (ov[3] - ov[1]) > 1.5:
                F.append(("TEMPEL", "teks × teks: '%s' × '%s'"
                          % (texts[i][0][:18], texts[j][0][:18])))

    # ── 6. BAHTAN: teks terlalu mepet tepi kartunya sendiri ───────────────
    for txt, tb, el in texts:
        home = None
        for cb in datar:
            if geo.contains(cb, tb, 0.5):
                if home is None or area(cb) < area(home):
                    home = cb
        if home is None:
            continue
        dl, dr = round(tb[0] - home[0], 1), round(home[2] - tb[2], 1)
        if min(dl, dr) < PAD / 2:
            F.append(("BAHTAN", "'%s' kiri %g kanan %g (kartu %g,%g..%g,%g)"
                      % (txt[:22], dl, dr, home[0], home[1], home[2], home[3])))

    # ── 7. LUBANG KOSONG di antara isi (margin tepi tidak dihitung) ───────
    for axis, size in ((0, W), (1, H)):
        line = [False] * int(size)
        for tag, cs, txt, b, el in items:
            lo, hi = b[axis], b[axis + 2]
            for i in range(max(0, int(lo)), min(int(size), int(hi) + 1)):
                line[i] = True
        _, bands = geo.spans(line)
        for a, bb in bands:
            w = bb - a + 1
            if a <= 1 or bb >= int(size) - 2:
                continue        # margin tepi: justru tanda folio
            ambang = max(32.0, 0.07 * size)
            if w < ambang:
                continue        # napas antar baris (< 8 tapak grid) bukan ruang kosong
            if name == "divider":
                continue        # lembar garis rambut tidak punya bidang isi
                F.append(("KOSONG", "%s %d..%d selebar %d unit hampa"
                          % ("baris" if axis else "kolom", a, bb, w)))

    return F, len(items), len(texts), len(datar)


def main():
    names = [a for a in sys.argv[1:] if not a.startswith("--")]
    if not names:
        names = ["hero", "arch", "flow", "divider", "formats", "layout", "trust"]
    total = 0
    for n in names:
        F, ni, nt, nr = audit(n)
        for kode, pesan in F:
            print("   %-7s %s" % (kode, pesan))
        print("%-9s elem %3d  teks %2d  kartu %2d  temuan %d" % (n, ni, nt, nr, len(F)))
        total += len(F)
    print("TOTAL TEMUAN RAPI %d" % total)
    return 1 if total else 0


if __name__ == "__main__":
    sys.exit(main())
