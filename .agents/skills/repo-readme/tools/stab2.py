"""Audit ampuh gerak suite README.

Untuk tiap elemen yang memakai kelas ber-animasi transform, hitung bukaan
sapuan (bbox statis digabung semua offset/skala/rotasi keyframe, dengan
transform-origin fill-box) lalu pastikan tetap di dalam viewBox, atau di dalam
clipPath yang itself di dalam viewBox.
"""
import math
import re
import sys
import xml.etree.ElementTree as ET
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import geo

A = Path(__file__).resolve().parents[4] / ".github" / "assets"
NUM = re.compile(r"-?\d*\.?\d+")
SVG = "{http://www.w3.org/2000/svg}"


def keyframes(css):
    kf = {}
    for m in re.finditer(r"@keyframes\s+([\w-]+)\s*\{", css):
        name = m.group(1)
        i, depth = m.end(), 1
        while depth:
            if css[i] == "{":
                depth += 1
            elif css[i] == "}":
                depth -= 1
            i += 1
        body = css[m.end():i - 1]
        offs, scales, rots = [], [], []
        for mm in re.finditer(r"transform\s*:\s*([^;}]+)", body):
            for f in re.finditer(r"(translateX|translateY|translate|scale|scaleX|scaleY|rotate)\s*\(([^)]*)\)",
                                 mm.group(1)):
                nm, arg = f.group(1), f.group(2)
                nums = [float(x) for x in NUM.findall(arg)]
                if not nums:
                    continue
                if nm == "translateX":
                    offs.append((nums[0], 0.0))
                elif nm == "translateY":
                    offs.append((0.0, nums[0]))
                elif nm == "translate":
                    offs.append((nums[0], nums[1] if len(nums) > 1 else 0.0))
                elif nm.startswith("scale"):
                    scales.append(max(nums))
                elif nm == "rotate":
                    rots.append(nums[0])
        kf[name] = (offs, scales, rots)
    return kf


INLINE = "__inline__"


def animated(css):
    """kelas -> (nama keyframe, transform-origin), termasuk aturan di dalam @media."""
    out = {}
    blocks = [(m.group(1), m.group(2)) for m in
              re.finditer(r"([^{}]+)\{([^{}]*)\}", re.sub(r"/\*.*?\*/", "", css, flags=re.S))]
    for sel, body in blocks:
        am = re.search(r"animation\s*:\s*([\w-]+)", body)
        if not am or am.group(1) == "none":
            continue  # blok prefers-reduced-motion bukan definisi gerak
        to = re.search(r"transform-origin\s*:\s*([^;}]+)", body)
        for s in sel.split(","):
            key = s.strip().lstrip(".")
            if key:
                out[key] = (am.group(1), (to.group(1).strip() if to else ""))
    return out


def inline_anim(el):
    """animation shorthand pada atribut style, kalau ada."""
    st = el.get("style") or ""
    m = re.search(r"animation\s*:\s*([\w-]+)", st)
    if not m or m.group(1) == "none":
        return None
    to = re.search(r"transform-origin\s*:\s*([^;}]+)", st)
    return (m.group(1), to.group(1).strip() if to else "")


def envelope(bb, offs, scales, rots, origin):
    x0, y0, x1, y1 = bb
    cx, cy = (x0 + x1) / 2, (y0 + y1) / 2
    ox, oy = cx, cy
    if origin:
        parts = origin.replace("%", " ").split()
        if len(parts) >= 2:
            fx, fy = float(parts[0]) / 100.0, float(parts[1]) / 100.0
            ox, oy = x0 + fx * (x1 - x0), y0 + fy * (y1 - y0)
        elif len(parts) == 1 and parts[0] in ("left", "right", "center"):
            ox = {"left": x0, "right": x1, "center": cx}[parts[0]]
    lo = [x0, y0, x1, y1]
    for dx, dy in offs:
        lo = [min(lo[0], x0 + dx), min(lo[1], y0 + dy), max(lo[2], x1 + dx), max(lo[3], y1 + dy)]
    for s in scales:
        if s <= 1:
            continue
        for px, py in [(x0 - ox, y0 - oy), (x1 - ox, y1 - oy)]:
            lo = [min(lo[0], ox + px * s), min(lo[1], oy + py * s),
                  max(lo[2], ox + px * s), max(lo[3], oy + py * s)]
    for r in rots:
        rad = math.radians(abs(r))
        c, sn = math.cos(rad), math.sin(rad)
        for px, py in [(x0 - ox, y0 - oy), (x1 - ox, y1 - oy), (x0 - ox, y1 - oy), (x1 - ox, y0 - oy)]:
            qx, qy = px * c - py * sn, px * sn + py * c
            lo = [min(lo[0], ox + qx), min(lo[1], oy + qy), max(lo[2], ox + qx), max(lo[3], oy + qy)]
    return tuple(lo)


total = 0
for f in sorted(A.glob("*-dark.svg")):
    t = f.read_text(encoding="utf-8")
    css = "\n".join(re.findall(r"<style>(.*?)</style>", t, re.S))
    root = ET.fromstring(t)
    vb = geo.viewbox(root)
    kf, an = keyframes(css), animated(css)
    clips = {}
    for cp in root.iter(SVG + "clipPath"):
        kids = list(cp)
        if kids:
            clips[cp.get("id")] = geo.el_bbox(kids[0], (0, 0, 0, 1, 1))
    hits = []

    def rec(el, acc, clip):
        u = el.get("clip-path") or ""
        m = re.search(r"url\(#([\w-]+)\)", u)
        if m and m.group(1) in clips:
            clip = clips[m.group(1)]
        a = geo.compose(acc, geo.parse_transform(el.get("transform")))
        cand = [(c, an[c]) for c in sorted(set(geo.cls(el)) & set(an))]
        ia = inline_anim(el)
        if ia:
            cand.append(("style", ia))
        for tag, (name, origin) in cand:
            if name not in kf or not any(kf[name]):
                continue
            bb = geo.el_bbox(el, a)
            if not bb:
                continue
            sub = geo.subtree_bbox(el, a)
            lo = envelope(sub, *[x for x in kf[name][:2]] + [kf[name][2]], origin)
            lim = clip or (0, 0, vb[2], vb[3])
            if lo[0] < lim[0] - 1 or lo[1] < lim[1] - 1 or lo[2] > lim[2] + 1 or lo[3] > lim[3] + 1:
                hits.append(".%s %s%.0f,%.0f..%.0f,%.0f vs %s" % (
                    tag, "elem " if not clip else "", lo[0], lo[1], lo[2], lo[3],
                    "clip" if clip else "viewBox"))
        for k in list(el):
            rec(k, a, clip)

    rec(root, (0, 0, 0, 1, 1), None)
    seen = sorted(set(hits))
    total += len(seen)
    print("%-16s %s" % (f.name, "stabil" if not seen else "\n    " + "\n    ".join(seen)))
print("TOTAL SAPUAN KELUAR", total)
