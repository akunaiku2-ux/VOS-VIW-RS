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
