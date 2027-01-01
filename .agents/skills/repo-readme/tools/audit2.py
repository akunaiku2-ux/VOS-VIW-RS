"""Audit geometri memakai geo.py (path relatif dihitung benar)."""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import xml.etree.ElementTree as ET
from geo import walk, walk_clipped, inter, contains, cls

A = Path(__file__).resolve().parents[4] / ".github" / "assets"
MIN_PAD = 6.0
CARD = {"box", "well", "pill", "core"}


def union_area(rs):
    xs = sorted({r[0] for r in rs} | {r[2] for r in rs})
    tot = 0.0
    for k in range(len(xs) - 1):
        sy = [(max(r[0], xs[k]), r[1], min(r[2], xs[k + 1]), r[3])
              for r in rs if r[0] < xs[k + 1] and r[2] > xs[k]]
        sy.sort(key=lambda s: s[1])
        y_end, run = None, 0.0
        for s in sy:
            if y_end is None or s[1] > y_end:
                run += s[3] - s[1]
                y_end = s[3]
            elif s[3] > y_end:
                run += s[3] - y_end
                y_end = s[3]
        tot += run * (xs[k + 1] - xs[k])
    return tot


def audit(name):
    root = ET.fromstring((A / f"{name}-dark.svg").read_text(encoding="utf-8"))
    vb = [float(x) for x in root.get("viewBox").split()]
    W, H = vb[2], vb[3]
    items = []
    walk_clipped(root, None, items)
    texts = [i for i in items if i[0] == "text" and i[2].strip()]
    cards = [i for i in items if i[0] == "rect" and set(i[1]) & CARD]
    deco = [i for i in items if i[0] in ("path", "circle", "ellipse") and
            not set(i[1]) & {"edge", "link", "band", "bg", "well", "box", "pill", "core"} and
            any(c in ("acc", "accs", "s1", "s2", "s3", "s4", "s5", "s6", "f1", "f2", "f3", "f4", "f5", "f6",
                      "c1", "c2", "c3", "c4", "c5", "h1", "h2", "h3", "h4", "h5", "h6", "g1", "g2", "g3",
                      "g4", "g5", "g6", "k1", "k2", "k3", "k4", "k5", "k6", "rose", "sky", "lilac", "mint",
                      "frose", "fsky", "flilac", "fmint", "fcore", "cap", "acc", "tin", "t1", "t2", "t3",
                      "t4", "apricot", "skyD", "limeD", "spark", "ink") for c in i[1])]
    iss = []
    for _, c, s, b, _el in texts:
        if b[0] < 2 or b[2] > W - 2 or b[1] < 1 or b[3] > H - 1:
            iss.append("KELUAR-VB   '%s' x=%.0f..%.0f y=%.0f..%.0f" % (s[:32], b[0], b[2], b[1], b[3]))
        for cc in cards:
            _, cccl, _, cb, _ = cc
            ov = inter(b, cb)
            if ov > 1:
                if contains(cb, b, 1.5):
                    pad = (b[0] - cb[0], cb[2] - b[2], b[1] - cb[1], cb[3] - b[3])
                    need = MIN_PAD if "well" not in cccl else 3.0
                    if min(pad) < need:
                        iss.append("MEPET-KARTU '%s' padding K%.0f R%.0f A%.0f B%.0f (butuh %.0f)"
                                   % (s[:28], pad[0], pad[1], pad[2], pad[3], need))
                else:
                    iss.append("TABRAK-KARTU '%s' x=%.0f..%.0f y=%.0f..%.0f memotong kartu x=%.0f..%.0f y=%.0f..%.0f"
                               % (s[:28], b[0], b[2], b[1], b[3], cb[0], cb[2], cb[1], cb[3]))
        for dd in deco:
            _, dc, _, db, _ = dd
            if inter(b, db) > 6 and not contains(b, db, 1):
                iss.append("TABRAK-GRAF  '%s' menindih %s x=%.0f..%.0f y=%.0f..%.0f"
                           % (s[:26], dc[0] if dc else "?", db[0], db[2], db[1], db[3]))
    for i in range(len(texts)):
        for j in range(i + 1, len(texts)):
            if inter(texts[i][3], texts[j][3]) > 1:
                iss.append("TEKS-TEKS    '%s' x '%s'" % (texts[i][2][:22], texts[j][2][:22]))
    isi = [i[3] for i in items if not (i[0] == "rect" and "bg" in i[1])]
    cov = union_area(isi) / (W * H) * 100
    colmin = [9999.0] * int(H)
    for b in isi:
        for y in range(max(0, int(b[1])), min(int(H), int(b[3]))):
            colmin[y] = min(colmin[y], b[2] - b[0])
    bands, run = [], 0
    for y, v in enumerate(colmin + [9999.0]):
        if v > W * 0.70:
            run += 1
        else:
            if run >= 12:
                bands.append((y - run, y))
            run = 0
    return W, H, len(texts), len(cards), cov, bands, iss


names = sys.argv[1:] or sorted({f.name[: -len("-dark.svg")] for f in A.glob("*-dark.svg")})
n = 0
for name in names:
    W, H, nt, nc, cov, bands, iss = audit(name)
    n += len(iss)
    print("%-9s %dx%d  teks %2d  kartu %2d  cakupan %5.1f%%  pita kosong %s"
          % (name, W, H, nt, nc, cov, bands if bands else "-"))
    for i in iss:
        print("    " + i)
print("TOTAL TEMUAN %d" % n)
