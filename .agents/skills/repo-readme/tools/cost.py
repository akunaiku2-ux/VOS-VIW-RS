"""Biaya gerak suite README, dihitung seperti browser menghitung gaya.

Konteks yang menentukan. Ketujuh lembar dibaca lewat `<img>`, dan untuk SVG di
dalam `<img>` Blink tidak bisa mengomposit elemen per lapisan: setiap elemen
beranimasi menuntut frame gambar diperbarui di thread utama, dan properti paint
(`stroke-dashoffset` di atas semuanya) memaksa vector di-raster ulang, bukan
digeser. Jadi dua hal yang membuat scroll patah:

  1. berapa banyak elemen yang nilainya benar-benar berubah pada satu frame,
  2. seberapa luas sapuan perubahan itu.

Alat ini mengukur keduanya, dengan tiga aturan yang selama ini salah:

  * cascade dihormati — satu elemen cuma punya satu `animation` aktif; kelas
    lain yang mendeklarasikannya kalah oleh urutan sumber dan dilaporkan sebagai
    deklarasi mati;
  * `<g>` ikut dihitung — animasi pada grup menyeret bbox seluruh subtree, dan
    geo.walk hanya mengembalikan daun, jadi grup tanpa perhitungan sendiri
    selalu terlihat lebih murah dari kenyataannya;
  * jeda dihitung — keyframe yang datar (nilai tidak berubah pada rentang
    persentase tertentu) tidak memicu invalidasi, jadi loop beristirahat murah
    sementara loop yang bergerak terus mahal.

Pemakaian: python3 cost.py [nama...]   (default semua lembar gelap)
"""
import re
import sys
import xml.etree.ElementTree as ET
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import geo

A = Path(__file__).resolve().parents[4] / ".github" / "assets"
NUM = re.compile(r"-?\d*\.?\d+")
PAINT = {"stroke-dashoffset", "stroke-dasharray", "stroke-width", "stroke-opacity",
         "cx", "cy", "r", "rx", "ry", "x", "y", "width", "height", "d", "points",
         "stop-color", "stop-opacity", "fill", "stroke", "font-size", "letter-spacing"}
BIG = 0.18         # sapuan di atas 18% kanvas tanpa jeda = berat
LOOP_CEILING = 60  # plafon waras; beban sesungguhnya dua angka di bawah ini
LOAD_CAP = 12.0    # elemen yang benar-benar berubah nilai tiap frame per lembar
SWEEP_CAP = 12.0   # % luas kanvas yang disentuh per frame, loop compositor-only
PAINT_SWEEP = 1.0  # % luas yang boleh disentuh loop berproperti paint: praktis nol
MINREST = 0.25  # loop lebar wajib beristirahat minimal 25% perioda


def strip_comments(s):
    return re.sub(r"/\*.*?\*/", "", s, flags=re.S)


def css_blocks(css):
    """[(selector, body, urutan)] aturan biasa di luar @media, plus isi @media."""
    css, out, media = strip_comments(css), [], []
    i = 0
    while i < len(css):
        m = re.compile(r"([^{]*)\{").search(css, i)
        if not m:
            break
        sel, j = m.group(1).strip(), m.end()
        if sel.startswith("@"):
            depth, k = 1, j
            while depth and k < len(css):
                depth += css[k] == "{"
                depth -= css[k] == "}"
                k += 1
            if sel.startswith("@media"):
                media.append(css[j:k - 1])
            i = k
            continue
        depth, k = 1, j
        while depth and k < len(css):
            depth += css[k] == "{"
            depth -= css[k] == "}"
            k += 1
        out.append((sel, css[j:k - 1], len(out)))
        i = k
    for inner in media:
        out.extend(css_blocks(inner))
    return out


def keyframes(css):
    """nama -> [(persen, {prop: nilai})] dan set properti."""
    css, out = strip_comments(css), {}
    for m in re.finditer(r"@keyframes\s+([\w-]+)\s*\{", css):
        depth, k = 1, m.end()
        while depth and k < len(css):
            depth += css[k] == "{"
            depth -= css[k] == "}"
            k += 1
        body = css[m.end():k - 1]
        steps = []
        for sm in re.finditer(r"([^{}]+)\{([^{}]*)\}", body):
            pct = [float(x) for x in NUM.findall(sm.group(1).replace("from", "0").replace("to", "100"))]
            props = dict(re.findall(r"([a-z-]+)\s*:\s*([^;}]+)", sm.group(2)))
            for p in (pct or [0]):
                steps.append((p, props))
        steps.sort(key=lambda s: s[0])
        out[m.group(1)] = steps
    return out


def merge_stops(steps):
    """[(persen, {prop:nilai})] terurut, persentase ganda digabung."""
    out = {}
    for pct, props in steps:
        out.setdefault(pct, {}).update(props)
    return [(k, out[k]) for k in sorted(out)]


def active_fraction(steps):
    """bagian perioda yang setidaknya satu properti benar-benar berubah nilai.

    Dua henti dengan nilai berbeda diinterpolasi terus-menerus, jadi seluruh
    rentangnya aktif; dua henti dengan nilai sama adalah plateau dan tidak
    menuntut invalidasi. Angka inilah yang membedakan 'animasi beristirahat'
    dari 'animasi yang menyita thread utama tiap frame'.
    """
    stops = merge_stops(steps)
    if not stops:
        return 1.0
    props = set()
    for _, p in stops:
        props |= set(p)
    live, acc = {}, {}
    for pct, p in stops:
        acc.update(p)
        live[pct] = dict(acc)
    active = 0.0
    keys = sorted(live)
    for a, b in zip(keys, keys[1:]):
        if any(live[a].get(k, "") != live[b].get(k, "") for k in props):
            active += b - a
    if keys[0] > 0:                              # naik dari nilai dasar elemen
        active += keys[0]
    if keys[-1] < 100:                           # kembali ke nilai dasar
        active += 100 - keys[-1]
    if len(keys) == 1:
        active = 100.0
    return max(0.0, min(1.0, active / 100.0))


def anim_props(spec, kf):
    nm = re.match(r"([\w-]+)", spec)
    if not nm:
        return None, set()
    props = set()
    for pct, p in kf.get(nm.group(1), []):
        props |= set(p)
    return nm.group(1), props


def bbox_tree(el, acc):
    """bbox gabungan elemen + seluruh subtree, dalam koordinat viewBox."""
    a = geo.compose(acc, geo.parse_transform(el.get("transform")))
    tag = el.tag.split("}")[-1]
    b = geo.el_bbox(el, a) if tag in ("text", "rect", "circle", "ellipse", "path", "line") else None
    box = list(b) if b else None
    for c in list(el):
        if c.tag.split("}")[-1] in ("defs", "style", "title", "desc", "clipPath", "marker", "linearGradient"):
            continue
        kb = bbox_tree(c, a)
        if kb:
            box = kb if box is None else [min(box[0], kb[0]), min(box[1], kb[1]),
                                          max(box[2], kb[2]), max(box[3], kb[3])]
    return box


def union_area(el, vb):
    b = bbox_tree(el, (0, 0, 0, 1, 1))
    if not b:
        return 0.0
    w = max(0.0, min(b[2], vb[0] + vb[2]) - max(b[0], vb[0]))
    h = max(0.0, min(b[3], vb[1] + vb[3]) - max(b[1], vb[1]))
    return w * h / (vb[2] * vb[3])


def hot_loops(text, thresh=4.0):
    """loop yang menyumbang lebih dari `thresh`% raster lembar per frame.

    Sumbangan = jumlah elemen x luas bbox x bagian perioda yang benar-benar
    berubah nilai. Ini angka yang menentukan scroll terasa patah atau tidak,
    jadi alat pemakai (narrow.py) tidak perlu menebak lembar mana yang harus
    dikompresi.
    """
    rows = analyse("_", text, verbose=False)["table"]
    return [r for r in rows if r["share"] > thresh]


def analyse(name, text, verbose=True):
    root = ET.fromstring(text)
    vb = geo.viewbox(root)
    css = "\n".join(re.findall(r"<style>(.*?)</style>", text, re.S))
    kf, blocks = keyframes(css), css_blocks(css)
    byclass = {}
    for sel, body, order in blocks:
        m = re.search(r"animation\s*:\s*([^;}]+)", body)
        if not m or not re.match(r"(?!none)[\w-]", m.group(1).strip()):
            continue
        for s in sel.split(","):
            key = s.strip().lstrip(".")
            if key and "%" not in key and not key.startswith("@"):
                byclass.setdefault(key, []).append((order, m.group(1).strip()))
    used = set(re.findall(r'class="([^"]*)"', text))
    used = {c for grp in used for c in grp.split()}
    dead = sorted({c for c, v in byclass.items()
                   if c not in used and any("infinite" in spec for _, spec in v)})
    loops, painted, wide = {}, [], []
    for el in root.iter():
        cl = (el.get("class") or "").split()
        cands = [max(byclass[c], key=lambda v: v[0]) for c in cl if c in byclass]
        inline = re.search(r"animation\s*:\s*([^;}]+)", el.get("style") or "")
        if inline and re.match(r"(?!none)", inline.group(1).strip()):
            cands.append((10 ** 6, inline.group(1).strip()))
        if not cands:
            continue
        _, spec = max(cands, key=lambda v: v[0])
        for _o, s in cands[:-1]:
            if "infinite" in s:
                loops.setdefault("tertutup:" + s.split()[0], [0, 0.0, 0.0, set()])
                loops["tertutup:" + s.split()[0]][0] += 1
        if "infinite" not in spec:
            continue
        nm, props = anim_props(spec, kf)
        per = [float(x) for x in NUM.findall(spec) if NUM.match(x) and float(x) > 1]
        per = per[0] if per else 0.0
        tag = el.tag.split("}")[-1]
        a = union_area(el, vb)
        rest = 1.0 - active_fraction(kf.get(nm, []))
        ent = loops.setdefault(nm, [0, 0.0, per, props, tag, rest])
        ent[0] += 1
        if a > ent[1]:
            ent[1] = a
            ent[4] = tag
        ent[5] = min(ent[5], rest)
        act = 1.0 - rest
        while len(ent) <= 6:
            ent.append(0.0)
        ent[6] = act
        bad = sorted(props & PAINT)
        if bad:
            painted.append((a, nm, tag, bad, per, rest))
        if a > BIG:
            wide.append((a, nm, tag, per, rest))
    table = [dict(name=nm, count=v[0], area=v[1], active=v[6] if len(v) > 6 else 1.0,
                  paint=v[3], period=v[2], tag=v[4],
                  share=v[0] * v[1] * (v[6] if len(v) > 6 else 1.0) * 100.0)
             for nm, v in loops.items() if not nm.startswith("tertutup:")]
    n = sum(v[0] for k, v in loops.items() if not k.startswith("tertutup:"))
    load = sum(v[0] * v[6] for k, v in loops.items() if not k.startswith("tertutup:"))
    sweep = sum(v[0] * v[1] * v[6] for k, v in loops.items() if not k.startswith("tertutup:")) * 100.0
    psweep = sum(v[0] * v[1] * v[6] for k, v in loops.items()
                 if not k.startswith("tertutup:") and (v[3] & PAINT)) * 100.0
    deadloops = sum(v[0] for k, v in loops.items() if k.startswith("tertutup:"))
    if verbose:
        print("%-8s loop %2d | aktif/frame %5.1f | sapuan/frame %5.1f%% | paint %d | mati %d | kelas mati %d"
              % (name, n, load, sweep, len(painted), deadloops, len(dead)))
        for a, nm, tag, bad, per, rest in sorted(painted, reverse=True):
            if a > 0.004:
                print("   PAINT %-13s %-8s area %5.1f%% %5.1fs jeda %3.0f%%  %s"
                      % (tag, nm, 100 * a, per, 100 * rest, ",".join(bad)[:26]))
        for a, nm, tag, per, rest in sorted(wide, reverse=True):
            print("   LEBAR %-13s %-8s area %5.1f%% %5.1fs jeda %3.0f%%"
                  % (tag, nm, 100 * a, per, 100 * rest))
        for k, v in sorted(loops.items()):
            if not k.startswith("tertutup:") and verbose:
                print("   loop  %-13s %-8s x%-2d area %5.1f%% %5.1fs jeda %3.0f%% %s"
                      % (v[4], k, v[0], 100 * v[1], v[2], 100 * v[5],
                         ",".join(sorted(v[3] & PAINT)) or "compositor"))
        for k, v in sorted(loops.items()):
            if k.startswith("tertutup:"):
                print("   MATI  loop %s tertutup kelas lain %dx, tidak pernah jalan" % (k[9:], v[0]))
        for c in dead:
            print("   SISA  .%s dideklarasikan loop tapi tidak dipakai markup" % c)
    return dict(loops=n, paint=painted, wide=wide, dead=dead, shadow=deadloops,
                load=load, sweep=sweep, psweep=psweep, table=table)


if __name__ == "__main__":
    only = sys.argv[1:]
    tot = dict(loops=0, paint=0, wide=0, dead=0, shadow=0, over=0, load=0.0,
               sweep=0.0, psweep=0.0, quiet=0)
    for f in sorted(A.glob("*-dark.svg")):
        nm = f.name.replace("-dark.svg", "")
        if only and nm not in only:
            continue
        r = analyse(nm, f.read_text(encoding="utf-8"))
        tot["loops"] += r["loops"]
        tot["paint"] += len(r["paint"])
        tot["wide"] += len(r["wide"])
        tot["shadow"] += r["shadow"]
        tot["dead"] += len(r["dead"])
        tot["load"] += r["load"]
        tot["sweep"] += r["sweep"]
        tot["psweep"] += r["psweep"]
        if r["loops"] > LOOP_CEILING:
            print("   BANYAK %s memuat %d loop (> %d)" % (nm, r["loops"], LOOP_CEILING))
            tot["over"] += 1
        for a, nm2, tag, per, rest in r["wide"]:
            if a > BIG and rest < MINREST:
                print("   TANPA JEDA %-8s %-13s area %.1f%% jeda %.0f%%" % (nm2, tag, 100 * a, 100 * rest))
                tot["quiet"] += 1
        if r["load"] > LOAD_CAP:
            print("   RAMAI %s: %.1f elemen berubah tiap frame (> %.1f)" % (nm, r["load"], LOAD_CAP))
            tot["over"] += 1
        if r["psweep"] > PAINT_SWEEP:
            print("   PAINT-SAPUAN %s: %.1f%% lewat properti yang tidak bisa dikomposit" % (nm, r["psweep"]))
            tot["over"] += 1
        if r["sweep"] > SWEEP_CAP:
            print("   SAPUAN %s: %.1f%% piksel lembar disentuh tiap frame (> %.1f%%)"
                  % (nm, r["sweep"], SWEEP_CAP))
            tot["over"] += 1
    print("TOTAL loop %d | aktif/frame %.1f | sapuan/frame %.1f%% | sapuan-paint %.1f%% | paint %d (0) "
          "| tanpa jeda %d (0) | tertutup %d (0) | kelas mati %d (0) | melewati batas %d (0)"
          % (tot["loops"], tot["load"], tot["sweep"], tot["psweep"], tot["paint"],
             tot["quiet"], tot["shadow"], tot["dead"], tot["over"]))
    sys.exit(1 if tot["paint"] or tot["quiet"] or tot["shadow"] or tot["dead"] or tot["over"] else 0)
