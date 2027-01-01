"""Geometri bersama untuk audit suite README.

Scanner path yang menghormati huruf besar-kecil perintah, jadi koordinat relatif
(l, v, c, m) dihitung dari titik berjalan, bukan dibaca sebagai pasangan absolut.
Ini penting karena lembar SVG banyak memakai path relatif, dan pembacaan naif
menghasilkan bbox yang salah sehingga tabrakan teks tidak pernah terlihat.
"""
import math
import re
import xml.etree.ElementTree as ET

SANS, MONO = 0.63, 0.60
POLY = True  # el_bbox memakai polyline sampling (lihat docstring modul)
NUM = re.compile(r"-?\d*\.?\d+(?:e-?\d+)?")


def spans(rows):
    """kembalikan (isi, daftar pita kosong) dari baris boolean"""
    out, run = [], None
    for i, v in enumerate(rows):
        if not v and run is None:
            run = i
        elif v and run is not None:
            out.append((run, i - 1))
            run = None
    if run is not None:
        out.append((run, len(rows) - 1))
    return sum(rows), [(a, b) for a, b in out if b - a >= 8]


def parse(path):
    return ET.parse(str(path)).getroot()


def viewbox(root):
    x, y, w, h = [float(v) for v in root.get("viewBox").split()]
    return x, y, w, h


def cls(el):
    return (el.get("class") or "").split()


def parse_transform(s):
    tx = ty = rot = 0.0
    sx = sy = 1.0
    for fn, arg in re.findall(r"(\w+)\(([^)]*)\)", s or ""):
        v = [float(x) for x in NUM.findall(arg)]
        if fn == "translate":
            tx += v[0]
            ty += v[1] if len(v) > 1 else 0.0
        elif fn == "rotate":
            rot += math.radians(v[0])
        elif fn == "scale":
            sx *= v[0]
            sy *= v[1] if len(v) > 1 else v[0]
    return (tx, ty, rot, sx, sy)


def compose(a, b):
    """a lalu b (b transform anak)."""
    tx, ty, r, sx, sy = b
    return (a[3] * tx + a[0], a[4] * ty + a[1], a[2] + r, a[3] * sx, a[4] * sy)


def mp(p, a):
    x, y = p[0] * a[3], p[1] * a[4]
    if a[2]:
        c, s = math.cos(a[2]), math.sin(a[2])
        x, y = x * c - y * s, x * s + y * c
    return (x + a[0], y + a[1])


CMD = re.compile(r"([MmLlHhVvCcSsQqTtAaZz])(([^MmLlHhVvCcSsQqTtAaZz])*)")
ARITY = {"M": 2, "L": 2, "H": 1, "V": 1, "C": 6, "S": 4, "Q": 4, "T": 2, "A": 7, "Z": 0}


def path_points(d):
    """Titik-titik yang membatasi sebuah path, termasuk titik kontrol (over-approx)."""
    pts = []
    cx = cy = 0.0
    sx = sy = 0.0
    if not d:
        return pts
    for m in CMD.finditer(d):
        cmd = m.group(1)
        rel = cmd.islower()
        c = cmd.upper()
        v = [float(x) for x in NUM.findall(m.group(2) or "")]
        i = 0
        n = ARITY[c]
        if n == 0:
            cx, cy = sx, sy
            pts.append((cx, cy))
            continue
        while i + n - 1 < len(v) or (i < len(v) and c in "MLCQSATVH"):
            if c in "HV":
                vals = v[i:i + 1]
                i += 1
            else:
                vals = v[i:i + n]
                i += n
            if len(vals) < (1 if c in "HV" else n):
                break
            if c == "H":
                nx = cx + vals[0] if rel else vals[0]
                cx, cy = nx, cy
            elif c == "V":
                ny = cy + vals[0] if rel else vals[0]
                cx, cy = cx, ny
            else:
                p = list(vals)
                for k in range(0, len(p), 2):
                    if k + 1 >= len(p):
                        break
                    x = p[k] + cx if rel else p[k]
                    y = p[k + 1] + cy if rel else p[k + 1]
                    pts.append((x, y))
                cx, cy = p[-2] + (cx if rel else 0), p[-1] + (cy if rel else 0)
                if c in "ML" or c == "M":
                    sx, sy = cx, cy
                if c in "ST":
                    pts.append((cx, cy))
            if c == "M":
                sx, sy = cx, cy
            if c in "LHVCQSAT" and i >= len(v):
                break
        if c == "M":
            sx, sy = cx, cy
    return pts


def arc_points(x0, y0, rx, ry, phi_deg, fa, sf, x1, y1, steps=8):
    """titik busur elliptik lewat parameterisasi pusat.

    path_points hanya membaca pasangan koordinat, jadi busur `A` masuk sebagai
    titik kontrol dan bbox-nya kurang lebar. Fungsi ini dipakai ulang oleh
    peniru gerak yang butuh lintasan sebenarnya.
    """
    if rx == 0 or ry == 0:
        return [(x1, y1)]
    rx, ry = abs(rx), abs(ry)
    phi = math.radians(phi_deg)
    cp, sp = math.cos(phi), math.sin(phi)
    dx, dy = (x0 - x1) / 2.0, (y0 - y1) / 2.0
    x0p = cp * dx + sp * dy
    y0p = -sp * dx + cp * dy
    lam = (x0p / rx) ** 2 + (y0p / ry) ** 2
    if lam > 1:                       # radius terlalu kecil, perbesar sesuai paksaan
        rx *= math.sqrt(lam)
        ry *= math.sqrt(lam)
    num = max(0.0, rx ** 2 * ry ** 2 - rx ** 2 * y0p ** 2 - ry ** 2 * x0p ** 2)
    den = rx ** 2 * y0p ** 2 + ry ** 2 * x0p ** 2
    co = (1 if fa != sf else -1) * math.sqrt(num / den) if den else 0.0
    cxp = co * rx * y0p / ry
    cyp = -co * ry * x0p / rx
    cx = cp * cxp - sp * cyp + (x0 + x1) / 2.0
    cy = sp * cxp + cp * cyp + (y0 + y1) / 2.0

    def ang(ux, uy):
        return math.atan2(uy, ux)

    t0 = ang((x0p - cxp) / rx, (y0p - cyp) / ry)
    dt = ang((-x0p - cxp) / rx, (-y0p - cyp) / ry) - t0
    if not sf and dt > 0:
        dt -= 2 * math.pi
    if sf and dt < 0:
        dt += 2 * math.pi
    dt = max(-2 * math.pi, min(2 * math.pi, dt))
    out = []
    for i in range(steps + 1):
        t = t0 + dt * i / steps
        ux, uy = rx * math.cos(t), ry * math.sin(t)
        out.append((cp * ux - sp * uy + cx, sp * ux + cp * uy + cy))
    return out


def cubic_points(p0, p1, p2, p3, steps=6):
    out = []
    for i in range(steps + 1):
        t = i / steps
        u = 1 - t
        x = u ** 3 * p0[0] + 3 * u * u * t * p1[0] + 3 * u * t * t * p2[0] + t ** 3 * p3[0]
        y = u ** 3 * p0[1] + 3 * u * u * t * p1[1] + 3 * u * t * t * p2[1] + t ** 3 * p3[1]
        out.append((x, y))
    return out


def quad_points(p0, p1, p2, steps=6):
    out = []
    for i in range(steps + 1):
        t = i / steps
        u = 1 - t
        x = u * u * p0[0] + 2 * u * t * p1[0] + t * t * p2[0]
        y = u * u * p0[1] + 2 * u * t * p1[1] + t * t * p2[1]
        out.append((x, y))
    return out


def polyline(d, steps=6):
    """Lintasan path sebagai patahan titik: kurva dan busur di-sampling nyata.

    Berbeda dari path_points yang hemat: hasil fungsi ini dipakai untuk
    menggerakkan titik sepanjang kabel, jadi jarak antar titik menentukan
    kelancaran dan arahnya menentukan kebenaran.
    """
    if not d:
        return []
    pts = []
    cx = cy = sx = sy = 0.0
    prev, c2, q2 = "", None, None

    def rel2(px, py):
        return (cx + px, cy + py)

    for m in CMD.finditer(d):
        rel = m.group(1).islower()
        c = m.group(1).upper()
        v = [float(x) for x in NUM.findall(m.group(2) or "")]
        i = 0
        while True:
            if c == "Z":
                cx, cy = sx, sy
                pts.append((cx, cy))
                break
            if c == "H":
                if i >= len(v):
                    break
                val = v[i]
                i += 1
                cx = cx + val if rel else val
                pts.append((cx, cy))
            elif c == "V":
                if i >= len(v):
                    break
                val = v[i]
                i += 1
                cy = cy + val if rel else val
                pts.append((cx, cy))
            elif c in "ML":
                if i + 1 >= len(v):
                    break
                x, y = v[i], v[i + 1]
                i += 2
                cx, cy = rel2(x, y) if rel else (x, y)
                pts.append((cx, cy))
            elif c == "C":
                if i + 5 >= len(v):
                    break
                p = v[i:i + 6]
                i += 6
                a = rel2(p[0], p[1]) if rel else (p[0], p[1])
                b = rel2(p[2], p[3]) if rel else (p[2], p[3])
                e = rel2(p[4], p[5]) if rel else (p[4], p[5])
                pts += cubic_points((cx, cy), a, b, e, steps)[1:]
                c2 = b
                cx, cy = e
            elif c == "S":
                if i + 3 >= len(v):
                    break
                p = v[i:i + 4]
                i += 4
                a = (2 * cx - c2[0], 2 * cy - c2[1]) if (c2 and prev in ("C", "S")) else (cx, cy)
                b = rel2(p[0], p[1]) if rel else (p[0], p[1])
                e = rel2(p[2], p[3]) if rel else (p[2], p[3])
                pts += cubic_points((cx, cy), a, b, e, steps)[1:]
                c2 = b
                cx, cy = e
            elif c == "Q":
                if i + 3 >= len(v):
                    break
                p = v[i:i + 4]
                i += 4
                a = rel2(p[0], p[1]) if rel else (p[0], p[1])
                e = rel2(p[2], p[3]) if rel else (p[2], p[3])
                pts += quad_points((cx, cy), a, e, steps)[1:]
                q2 = a
                cx, cy = e
            elif c == "T":
                if i + 1 >= len(v):
                    break
                x, y = v[i], v[i + 1]
                i += 2
                e = rel2(x, y) if rel else (x, y)
                a = (2 * cx - q2[0], 2 * cy - q2[1]) if (q2 and prev in ("Q", "T")) else (cx, cy)
                pts += quad_points((cx, cy), a, e, steps)[1:]
                q2 = a
                cx, cy = e
            elif c == "A":
                if i + 6 >= len(v):
                    break
                rx, ry, rot, fa, sf, x, y = v[i:i + 7]
                i += 7
                e = rel2(x, y) if rel else (x, y)
                seg = arc_points(cx, cy, rx, ry, rot, bool(fa), bool(sf), e[0], e[1],
                                 steps=max(2, int(round(steps * 1.5))))
                pts += seg[1:]
                cx, cy = e
                c2 = q2 = None
            if c == "M":
                sx, sy = cx, cy
                c2 = q2 = None
            prev = c
            if i >= len(v):
                break
        if c == "Z":
            prev = c
    out = [pts[0]] if pts else []
    for p in pts[1:]:
        if abs(p[0] - out[-1][0]) > 0.2 or abs(p[1] - out[-1][1]) > 0.2:
            out.append(p)
    return out


def el_bbox(el, acc):
    """bbox elemen tunggal, tanpa anak, dalam koordinat root."""
    tag = el.tag.split("}")[-1]
    pts = []
    if tag == "rect":
        x, y = float(el.get("x", 0)), float(el.get("y", 0))
        w, h = float(el.get("width", 0)), float(el.get("height", 0))
        pts = [(x, y), (x + w, y + h)]
    elif tag == "circle":
        cx, cy, r = float(el.get("cx", 0)), float(el.get("cy", 0)), float(el.get("r", 0))
        pts = [(cx - r, cy - r), (cx + r, cy + r)]
    elif tag == "ellipse":
        cx, cy = float(el.get("cx", 0)), float(el.get("cy", 0))
        rx, ry = float(el.get("rx", 0)), float(el.get("ry", 0))
        pts = [(cx - rx, cy - ry), (cx + rx, cy + ry)]
    elif tag == "line":
        pts = [(float(el.get("x1", 0)), float(el.get("y1", 0))),
               (float(el.get("x2", 0)), float(el.get("y2", 0)))]
    elif tag in ("path", "polygon", "polyline"):
        pts = path_points(el.get("d") or el.get("points") or "")
        if POLY:                      # sampling kurva/busan penuh: bbox lebih jujur
            pts = pts + polyline(el.get("d") or "", steps=8)
    elif tag == "text":
        s, b = text_metrics(el)
        return b
    if not pts:
        return None
    m = [mp(p, acc) for p in pts]
    return (min(p[0] for p in m), min(p[1] for p in m), max(p[0] for p in m), max(p[1] for p in m))


def text_metrics(el):
    s = "".join(el.itertext())
    fs = float(el.get("font-size", 12))
    fam = MONO if "mono" in cls(el) else SANS
    ls = float(el.get("letter-spacing") or 0)
    w = len(s) * fs * fam + max(0, len(s) - 1) * ls
    x, y = float(el.get("x", 0)), float(el.get("y", 0))
    if el.get("text-anchor") == "middle":
        x -= w / 2
    elif el.get("text-anchor") == "end":
        x -= w
    return s, (x, y - 0.74 * fs, x + w, y + 0.24 * fs)


def subtree_bbox(el, acc):
    a = compose(acc, parse_transform(el.get("transform")))
    own = el_bbox(el, a)
    kids = [subtree_bbox(c, a) for c in list(el)]
    kids = [k for k in kids if k]
    allb = ([own] if own else []) + kids
    if not allb:
        return None
    return (min(b[0] for b in allb), min(b[1] for b in allb),
            max(b[2] for b in allb), max(b[3] for b in allb))


def walk(el, acc, out):
    a = compose(acc, parse_transform(el.get("transform")))
    tag = el.tag.split("}")[-1]
    if tag in ("text", "rect", "circle", "ellipse", "path", "line"):
        b = el_bbox(el, a)
        if b:
            out.append((tag, cls(el), "".join(el.itertext()) if tag == "text" else "", b, el))
    for c in list(el):
        walk(c, a, out)


def inter(a, b):
    x0, y0 = max(a[0], b[0]), max(a[1], b[1])
    x1, y1 = min(a[2], b[2]), min(a[3], b[3])
    return max(0.0, x1 - x0) * max(0.0, y1 - y0)


def contains(o, i, tol=0.5):
    return o[0] - tol <= i[0] and i[2] <= o[2] + tol and o[1] - tol <= i[1] and i[3] <= o[3] + tol


# ── pemetaan affine untuk data path ────────────────────────────────────────
# Dipakai tata.py untuk memindahkan/menskalakan satu lembar utuh tanpa
# membungkusnya dalam <g transform>, supaya koordinat hasil bisa dibulatkan ke
# grid. Perintah relatif dihitung ulang terhadap titik berjalan, jadi
# "l 4 -2" tetap mendarat di tempat yang sama setelah diskalakan.
_ARITY = {"M": 2, "L": 2, "H": 1, "V": 1, "C": 6, "Q": 4, "S": 4, "T": 2,
          "A": 7, "Z": 0}
_TOK = re.compile(r"([MmLlHhVvCcSsQqTtAaZz])|(-?\d*\.?\d+(?:e-?\d+)?)")


def _fmt(v):
    s = ("%.3f" % v).rstrip("0").rstrip(".")
    return s if s not in ("", "-") else "0"


def transform_path(d, sx, sy=None, tx=0.0, ty=0.0, snap=None):
    """Terapkan affine (skala lalu geser) pada string path `d`.

    `snap` opsional: fungsi pembulatur yang dipanggil pada setiap TITIK hasil
    (bukan pada delta relatif, dan bukan pada parameter busur rx/ry/rot/flag),
    sehingga semua titik mendarat di grid sementara bentuk kurvanya tetap benar.
    """
    if sy is None:
        sy = sx

    def Q(x, y):
        x, y = x * sx + tx, y * sy + ty
        if snap:
            x, y = snap(x, y)
        return x, y

    toks = []
    for m in _TOK.finditer(d or ""):
        toks.append(("c", m.group(1)) if m.group(1) else ("n", float(m.group(2))))
    out = []
    i = 0
    px = py = 0.0          # titik berjalan, ruang asli
    nx = ny = 0.0          # titik berjalan, ruang hasil
    stx = sty = 0.0        # awal subpath, ruang asli
    while i < len(toks):
        if toks[i][0] != "c":
            i += 1
            continue
        cmd = toks[i][1]
        i += 1
        U = cmd.upper()
        rel = cmd.islower()
        if U == "Z":
            out.append(cmd)
            px, py = stx, sty
            nx, ny = Q(px, py)
            continue
        nums = []
        while i < len(toks) and toks[i][0] == "n":
            nums.append(toks[i][1])
            i += 1
        ar = _ARITY[U]
        groups = [nums[k:k + ar] for k in range(0, len(nums) - ar + 1, ar)] if ar else []
        parts = []
        for g in groups:
            if U == "H":
                ax = (px + g[0]) if rel else g[0]
                axx = Q(ax, ny)[0]
                parts.append(_fmt(axx - nx) if rel else _fmt(axx))
                px, nx = ax, axx
            elif U == "V":
                ay = (py + g[0]) if rel else g[0]
                ayy = Q(nx, ay)[1]
                parts.append(_fmt(ayy - ny) if rel else _fmt(ayy))
                py, ny = ay, ayy
            elif U == "A":
                rx, ry, rot, fa, sf, ex, ey = g
                ax = (px + ex) if rel else ex
                ay = (py + ey) if rel else ey
                axx, ayy = Q(ax, ay)
                parts.append("%s %s %s %d %d %s %s"
                             % (_fmt(rx * sx), _fmt(ry * sy), _fmt(rot), fa, sf,
                                _fmt(axx - nx) if rel else _fmt(axx),
                                _fmt(ayy - ny) if rel else _fmt(ayy)))
                px, py, nx, ny = ax, ay, axx, ayy
            else:
                seg = []
                for k in range(0, len(g), 2):
                    vx, vy = g[k], g[k + 1]
                    ax = (px + vx) if rel else vx
                    ay = (py + vy) if rel else vy
                    axx, ayy = Q(ax, ay)
                    seg.append(_fmt(axx - nx) if rel else _fmt(axx))
                    seg.append(_fmt(ayy - ny) if rel else _fmt(ayy))
                    px, py, nx, ny = ax, ay, axx, ayy
                parts.append(" ".join(seg))
            if U == "M" and parts:
                stx, sty = px, py
        out.append(cmd + " " + " ".join(parts))
    return " ".join(out)


def clip_boxes(root):
    """peta id -> bbox gabungan rect dalam <clipPath>, dalam koordinat root"""
    out = {}
    for d in root.iter():
        if d.tag.split("}")[-1] != "clipPath":
            continue
        cid = d.get("id")
        if not cid:
            continue
        acc = parse_transform(d.get("transform"))
        bs = [el_bbox(c, acc) for c in list(d) if c.tag.split("}")[-1] in
              ("rect", "circle", "ellipse", "path", "polygon", "polyline")]
        bs = [b for b in bs if b]
        if bs:
            out[cid.lstrip("#")] = (min(b[0] for b in bs), min(b[1] for b in bs),
                                    max(b[2] for b in bs), max(b[3] for b in bs))
    return out


def walk_clipped(el, acc=None, out=None, clip=None, clips=None):
    """seperti walk(), tapi bbox setiap daun dipotong ke clipPath leluhurnya.

    Elemen di dalam <g clip-path="url(#fld)"> genuinely tidak bisa menggambar di
    luar klip itu, jadi tabrakan teks-vs-garis yang seluruhnya terpotong bukan
    temuan nyata. Ini yang membuat audit teks-di-atas-graf bisa dipercaya pada
    lembar dengan panel ber-clip.
    """
    if acc is None:
        acc = (0, 0, 0, 1, 1)
        clips = clip_boxes(el)
        out = [] if out is None else out
    m = compose(acc, parse_transform(el.get("transform")))
    ref = el.get("clip-path") or ""
    if ref:
        cid = ref.strip()[5:-1] if ref.startswith("url(") else ref
        c = clips.get(cid.lstrip("#"))
        if c:
            clip = c if clip is None else (max(clip[0], c[0]), max(clip[1], c[1]),
                                           min(clip[2], c[2]), min(clip[3], c[3]))
    t = el.tag.split("}")[-1]
    if t in ("text", "rect", "circle", "ellipse", "path", "line", "polygon", "polyline"):
        b = el_bbox(el, m)
        if b:
            if clip:
                b = (max(b[0], clip[0]), max(b[1], clip[1]),
                     min(b[2], clip[2]), min(b[3], clip[3]))
                if b[2] <= b[0] or b[3] <= b[1]:
                    b = None
        if b:
            out.append((t, cls(el), "".join(el.itertext()) if t == "text" else "", b, el))
    for c in list(el):
        walk_clipped(c, m, out, clip, clips)
    return out
