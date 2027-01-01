"""tata.py — satu sistem tata letak untuk seluruh suite README.

Tujuh lembar ini dulu punya tujuh kebiasaan sendiri: margin kiri 8/10/12/14/16/40,
21 radius sudut, 16 ukuran huruf, 8 letter-spacing, dan `hero` 520 unit sementara
enam lembar lain 440. Diletakkan bertumpuk di README, tepi kartu tidak bertemu
satu sama lain dan halaman terbaca berantakan — walau tidak ada satu pun elemen
yang saling menabrak di dalam lembarannya sendiri. Modul ini menegakkan sistem:

    KANVAS  440 unit lebar untuk semua lembar
    KOLOM   konten duduk di 20..420 (400 unit), kiri = kanan
    GRID    posisi dan ukuran kelipatan 4
    SUDUT   rx hanya 4 (urat) / 8 (cap) / 12 (kartu) / 16 (bingkai); pil = t/2
    HURUF   font-size hanya 9 / 11 / 13 / 16 / 20 / 54
    SPASI   letter-spacing hanya 1,2 dan 2,4

Cara kerja: transform `translate` diratakan ke dalam koordinat anak (semua
koordinat jadi absolut), seluruh isi dipetakan affine supaya kolom konten pas
di 20..420, lalu tiap nilai dibulatkan ke token. Bentuk internal lembar tidak
diubah — hanya dipindahkan dan dikunci ke grid, jadi proporsi gambar tetap
seperti aslinya sementara tepinya sejajar dengan lembar lain.

    python3 tools/tata.py                 laporan, tidak menulis apa pun
    python3 tools/tata.py --terapkan      tulis lembar gelap (lalu jalankan derive.py)
    python3 tools/tata.py --terapkan arch flow
    python3 tools/tata.py --kunci         hanya tegakkan token huruf/sudut/spasi
"""
import re
import sys
import xml.etree.ElementTree as ET
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import geo

ASSETS = HERE.parents[3] / ".github" / "assets"
ET.register_namespace("", "http://www.w3.org/2000/svg")

K = 440.0
PAD_KARTU = 12.0   # batin teks terhadap tepi kartu
PAD_TEKS = 12.0    # jarak teks terhadap glif di kartunya
M = 20.0
G = 4.0
RX = (4.0, 8.0, 12.0, 16.0)
TYPE = (8.0, 9.0, 11.0, 13.0, 16.0, 20.0, 54.0)
KECIL = 8.0      # batas bawah khusus cap/pil sempit
BODY = 9.0       # batas bawah teks kartu
LS = (1.2, 2.4)
NAMES = ["hero", "arch", "flow", "divider", "formats", "layout", "trust"]
# Tahap yang dipakai per lembar. row_norm hanya aman bila barisnya memang deretan
# kartu sejenis; pada lembar yang kartunya berselang-seling (flow, arch) ia
# justru menimpa kartu ke atas bingkai tetangga — diukur, bukan diduga.
# urutan baku: kolom -> sambungan -> jangkar teks -> pita label -> muat isi ->
# pasang teks -> batin bawah -> ritme baris -> cetak kartu -> peluk pita -> kaki
URUT = ("col", "sambung", "tambat", "cap", "kapsyen", "pita", "muat", "muat2",
        "pasang", "bawah", "baris", "cetak", "peluk", "kaki")

TAHAP = {
    "hero":    ("col", "sambung", "tambat", "muat", "pasang", "bawah", "kaki"),
    "arch":    ("col", "sambung", "tambat", "muat", "pasang", "bawah", "baris", "peluk"),
    "flow":    ("col", "sambung", "tambat", "muat", "pasang", "bawah"),
    "divider": ("col", "sambung", "tambat", "muat", "kaki"),
    "formats": ("col", "sambung", "tambat", "muat", "pasang", "bawah", "baris",
                "pita", "cetak", "kaki"),
    "layout":  ("col", "sambung", "tambat", "muat", "pasang", "bawah", "baris"),
    "trust":   ("col", "sambung", "tambat", "muat", "pasang", "bawah", "baris"),
}


def s4(v, bias=0):
    """bulatkan ke kelipatan 4; bias<0 memaksa mengecil, bias>0 membesar"""
    q = v / G
    if bias < 0 and q > int(q):
        q = int(q)
    elif bias > 0 and q < int(q) + 1e-9 and abs(q - round(q)) > 1e-9:
        q = int(q) + 1
    else:
        q = round(q)
    return q * G


def snap_span(x0, x1):
    """awal dibulatkan ke grid 4; ukuran dipertahankan, tidak pernah runtuh"""
    w = x1 - x0
    if w >= G:
        a = s4(x0)
        return a, max(G, s4(w))
    a = round(x0 / 2.0) * 2.0 if w >= 2 else x0
    return a, w


def fmt(v):
    s = ("%.4f" % v).rstrip("0").rstrip(".")
    return s if s not in ("", "-") else "0"


def pick(v, table):
    return min(table, key=lambda t: (abs(t - v), -t if v > t else abs(t - v)))


def rx_token(rx, w, h):
    if rx >= min(w, h) / 2.0 - 0.6:
        return None                      # pil: rx = tinggi/2, bukan token
    for lim, tok in ((5.0, 4.0), (10.0, 8.0), (13.0, 12.0)):
        if rx <= lim:
            return tok
    return 16.0


def tagname(e):
    if not isinstance(e.tag, str):          # komentar / processing instruction
        return "#comment"
    return e.tag.split("}")[-1]


class Sheet:
    def __init__(self, name):
        self.name = name
        self.path = ASSETS / ("%s-dark.svg" % name)
        self.text = self.path.read_text(encoding="utf-8")
        par = ET.XMLParser(target=ET.TreeBuilder(insert_comments=True))
        self.root = ET.fromstring(self.text, parser=par)
        self.vx, self.vy, self.W, self.H = geo.viewbox(self.root)
        self.stat = dict(rect=0, circ=0, line=0, path=0, text=0, fs=0, ls=0, rx=0,
                         fit=0, naik=0, baris=0, tambat=0, ikon=0, kolom=0,
                     reflow=0, kaki=0)
        self._moved = set()
        self._skip = set()
        self.grup = []
        self.skipped = []
        self.tepi = ([], [])
        self.jejak = False
        self._dimplot = set()
        self._glif = set()

    # ── pengukuran ────────────────────────────────────────────────────────
    def content_box(self):
        """kolom horizontal diukur dari bingkai (rect bersudut lebar dan panjang);

        titik hias, sapuan yang ter-clip, dan teks yang meluber tidak boleh
        menentukan kolom — yang harus sejajar antar lembar adalah tepi bingkai
        kartunya. Tinggi tetap dari gabungan semua isi yang terlihat.
        """
        items = []
        geo.walk(self.root, (0, 0, 0, 1, 1), items)
        vx, vy, W, H = self.vx, self.vy, self.W, self.H
        bs, frames = [], []
        for tag, cs, txt, b, el in items:
            if "bg" in cs:
                continue
            b = (max(b[0], vx), max(b[1], vy), min(b[2], vx + W), min(b[3], vy + H))
            if b[2] <= b[0] or b[3] <= b[1]:
                continue
            bs.append(b)
            if tag == "rect" and float(el.get("rx") or 0) >= 6 and b[2] - b[0] >= 120:
                frames.append(b)
        if not bs:
            return None
        if frames:
            l = min(b[0] for b in frames)
            r = max(b[2] for b in frames)
        else:
            l = min(b[0] for b in bs)
            r = max(b[2] for b in bs)
        return (l, min(b[1] for b in bs), r, max(b[3] for b in bs))

    # ── pemetaan ──────────────────────────────────────────────────────────
    def flatten(self, affine, kunci=True):
        """ratakan transform rantai + peta affine + bulatkan ke grid"""
        for c in list(self.root):
            t = tagname(c)
            if t in ("title", "desc", "style", "script"):
                continue
            if t == "defs":
                for d in list(c):
                    dt = tagname(d)
                    if dt == "#comment":
                        continue
                    if dt == "clipPath":
                        for k in list(d):
                            self.node(k, affine, kunci)
                    elif dt in ("linearGradient", "radialGradient"):
                        if d.get("gradientUnits") == "userSpaceOnUse":
                            for k in list(d):
                                self.node(k, affine, kunci)
                continue
            self.node(c, affine, kunci)

    def node(self, e, A, kunci):
        own = geo.parse_transform(e.get("transform"))
        if abs(own[2]) > 1e-9:
            self.skipped.append("rotate dipertahankan pada <%s>" % tagname(e))
            M = geo.compose(A, own)
            for c in list(e):
                self.node(c, M, kunci)
            return
        M = geo.compose(A, own)
        t = tagname(e)
        if t == "rect":
            x, y = float(e.get("x", 0)), float(e.get("y", 0))
            w, h = float(e.get("width", 0)), float(e.get("height", 0))
            x0, y0 = geo.mp((x, y), M)
            x1, y1 = geo.mp((x + w, y + h), M)
            if "bg" in geo.cls(e):
                e.set("x", fmt(self.vx)); e.set("y", fmt(self.vy))
                e.set("width", fmt(self.W)); e.set("height", fmt(self.H))
                e.attrib.pop("transform", None)
                return
            if kunci:
                a, cw = snap_span(x0, x1)
                b, ch = snap_span(y0, y1)
            else:
                a, cw, b, ch = x0, x1 - x0, y0, y1 - y0
            e.set("x", fmt(a)); e.set("y", fmt(b))
            e.set("width", fmt(cw)); e.set("height", fmt(ch))
            rx = e.get("rx")
            if rx is not None:
                if kunci:
                    tok = rx_token(float(rx) * M[3], cw, ch)
                    e.set("rx", fmt(ch / 2.0) if tok is None else fmt(tok))
                    self.stat["rx"] += 1
                else:
                    e.set("rx", fmt(float(rx) * M[3]))
            e.attrib.pop("ry", None)
            self.stat["rect"] += 1
        elif t in ("circle", "ellipse"):
            cx, cy = float(e.get("cx", 0)), float(e.get("cy", 0))
            px, py = geo.mp((cx, cy), M)
            e.set("cx", fmt(s4(px) if kunci else px))
            e.set("cy", fmt(s4(py) if kunci else py))
            for a in ("r", "rx", "ry"):
                if a in e.attrib:
                    v = float(e.get(a)) * M[3]
                    step = 0.5 if v < 6 else G
                    e.set(a, fmt(round(v / step) * step if kunci else v))
            self.stat["circ"] += 1
        elif t == "line":
            for a, b in (("x1", "y1"), ("x2", "y2")):
                if a in e.attrib:
                    px, py = geo.mp((float(e.get(a)), float(e.get(b))), M)
                    e.set(a, fmt(s4(px) if kunci else px))
                    e.set(b, fmt(s4(py) if kunci else py))
            self.stat["line"] += 1
        elif t == "text":
            if "x" in e.attrib or "y" in e.attrib:
                px, py = geo.mp((float(e.get("x", 0)), float(e.get("y", 0))), M)
                if "x" in e.attrib:
                    e.set("x", fmt(s4(px) if kunci else px))
                if "y" in e.attrib:
                    e.set("y", fmt(s4(py) if kunci else py))
            # ukuran huruf ikut dipetakan: kalau tidak, lembar yang dikecilkan
            # membuat teks relatif lebih lebar lalu menabrak kartunya sendiri
            fs = e.get("font-size")
            if fs:
                f = float(fs) * M[3]
                if kunci:
                    g = pick(f, TYPE)
                    if g != float(fs):
                        self.stat["fs"] += 1
                    e.set("font-size", fmt(g))
                else:
                    e.set("font-size", fmt(f))
            lsp = e.get("letter-spacing")
            if lsp:
                f = float(lsp) * M[3]
                if kunci:
                    g = pick(f, LS)
                    if g != float(lsp):
                        self.stat["ls"] += 1
                    e.set("letter-spacing", fmt(g))
                else:
                    e.set("letter-spacing", fmt(f))
            sw = e.get("stroke-width")
            if sw and abs(M[3] - 1) > 0.01:
                e.set("stroke-width", fmt(round(float(sw) * M[3] / 0.1) * 0.1))
            self.stat["text"] += 1
        elif t in ("path", "polygon", "polyline"):
            key = "d" if t == "path" else "points"
            src = e.get(key)
            if src:
                if t == "path":
                    e.set(key, self.path_map(src, M, kunci))
                else:
                    v = [float(x) for x in geo.NUM.findall(src)]
                    out = []
                    for i in range(0, len(v) - 1, 2):
                        px, py = geo.mp((v[i], v[i + 1]), M)
                        out += [s4(px) if kunci else px, s4(py) if kunci else py]
                    e.set(key, " ".join(fmt(x) for x in out))
                self.stat["path"] += 1
        e.attrib.pop("transform", None)
        for c in list(e):
            if tagname(c) == "#comment":
                continue
            self.node(c, M, kunci)

    def path_map(self, d, M, kunci):
        """data path: ratakan rantai transform, titik hasil dikunci ke grid"""
        s, tx, ty, rot = M[3], M[0], M[1], M[2]
        if abs(rot) > 1e-9:
            return geo.transform_path(d, s, s, tx, ty)
        if not kunci:
            return geo.transform_path(d, s, s, tx, ty)
        return geo.transform_path(d, s, s, tx, ty,
                                  snap=lambda x, y: (s4(x), s4(y)))

    # ── keluaran ──────────────────────────────────────────────────────────
    ID = (0, 0, 0, 1, 1)

    def bbox_of(self, el):
        return geo.el_bbox(el, self.ID)

    def write(self, newH):
        self.root.set("width", fmt(K))
        self.root.set("height", fmt(newH))
        self.root.set("viewBox", "0 0 %s %s" % (fmt(K), fmt(newH)))
        for c in list(self.root):
            if tagname(c) == "rect" and "bg" in geo.cls(c):
                c.set("width", fmt(K))
                c.set("height", fmt(newH))
        ET.indent(self.root, space="  ")
        body = ET.tostring(self.root, encoding="unicode")
        self.path.write_text('<?xml version="1.0" encoding="UTF-8"?>\n' + body + "\n",
                             encoding="utf-8")


# ── tahap dua: baris kartu dan teks yang bertambat ke kartunya ─────────────
def shift(el, dx, dy, dalam=0):
    """geser subtree dengan delta bulat (koordinat sudah absolut, tanpa transform)"""
    t = tagname(el)
    if t == "rect":
        for a in ("x", "y"):
            if a in el.attrib:
                el.set(a, fmt(float(el.get(a)) + dx if a == "x" else float(el.get(a)) + dy))
    elif t in ("circle", "ellipse"):
        for a in ("cx", "cy"):
            if a in el.attrib:
                el.set(a, fmt(float(el.get(a)) + (dx if a == "cx" else dy)))
    elif t == "line":
        for a in ("x1", "x2"):
            if a in el.attrib:
                el.set(a, fmt(float(el.get(a)) + dx))
        for a in ("y1", "y2"):
            if a in el.attrib:
                el.set(a, fmt(float(el.get(a)) + dy))
    elif t == "text":
        if "x" in el.attrib:
            el.set("x", fmt(float(el.get("x")) + dx))
        if "y" in el.attrib:
            el.set("y", fmt(float(el.get("y")) + dy))
    elif t in ("path", "polygon", "polyline"):
        key = "d" if t == "path" else "points"
        if el.get(key):
            el.set(key, geo.transform_path(el.get(key), 1, 1, dx, dy))
    for c in list(el):
        if tagname(c) != "#comment":
            shift(c, dx, dy, dalam + 1)


def row_norm(sh, gap=8.0, pad=12.0):
    """samakan lebar dan jarak kartu dalam satu baris, kunci ke kolom bingkainya"""
    items = []
    geo.walk(sh.root, (0, 0, 0, 1, 1), items)
    frames = [b for tag, cs, txt, b, el in items
              if tag == "rect" and float(el.get("rx") or 0) >= 12 and b[2] - b[0] >= 200]
    cards = [(el, b) for tag, cs, txt, b, el in items
             if tag == "rect" and 40 <= b[2] - b[0] < 200 and b[3] - b[1] >= 30]
    rows = {}
    for el, b in cards:
        k = None
        for kk in rows:
            if abs(kk - b[1]) <= 8:
                k = kk
                break
        if k is None:
            k = b[1]
        rows.setdefault(k, []).append((el, b))
    ubah = 0
    for k in sorted(rows):
        grp = sorted(rows[k], key=lambda g: g[1][0])
        n = len(grp)
        if n < 2:
            continue
        lw = [b[2] - b[0] for _, b in grp]
        lh = [b[3] - b[1] for _, b in grp]
        # baris hanya kalau ukurannya memang sebaya: pencampuran pil sempel dengan
        # kartu lebar pernah membuat semua menyusut jadi 56 unit
        if max(lw) - min(lw) > 0.25 * min(lw) or max(lh) - min(lh) > 0.25 * min(lh):
            continue
        y0 = s4(sum(g[1][1] for g in grp) / n)
        h = s4(sum(g[1][3] - g[1][1] for g in grp) / n, -1)
        top = grp[0][1]
        inb = [f for f in frames if f[0] - 2 <= top[0] and top[2] <= f[2] + 2]
        if inb:
            f = min(inb, key=lambda f: (f[2] - f[0]))
            a, b = f[0] + pad, f[2] - pad
        else:
            a, b = M + pad, K - M - pad
        w = ((b - a) - (n - 1) * gap) / n
        w = s4(w, -1)
        x0 = s4((a + b - (n * w + (n - 1) * gap)) / 2.0)
        if sh.jejak:
            print("   baris y=%g n=%d a=%g b=%g w=%g gap=%g x0=%g -> %s"
                  % (y0, n, a, b, w, gap, x0, [x0 + i * (w + gap) for i in range(n)]))
        for i, (el, ob) in enumerate(grp):
            nx, nw = x0 + i * (w + gap), w
            dx = nx - ob[0]
            dy = y0 - ob[1]
            el.set("x", fmt(nx)); el.set("y", fmt(y0))
            el.set("width", fmt(nw)); el.set("height", fmt(h))
            new = (nx, y0, nx + nw, y0 + h)
            sh.stat["baris"] = sh.stat.get("baris", 0) + 1
            ubah += 1
            rebasin(sh, ob, new, dx, dy, sendiri=el)
    return ubah


def rebasin(sh, lama, baru, dx, dy, sendiri=None):
    """geser isi kartu (teks + ikon) bersama kartunya; kartunya sendiri jangan"""
    k = 0.5
    xs = (lama[0] - k, lama[2] + k, lama[1] - k, lama[3] + k)
    for el in sh.root.iter():
        if tagname(el) == "#comment":
            continue
        if el is sendiri or latar(el, sh):
            continue
        if tagname(el) not in ("text", "path", "circle", "ellipse", "rect", "line"):
            continue
        if el in sh._moved:
            continue
        b = sh.bbox_of(el)
        if not b:
            continue
        if b[0] >= xs[0] and b[2] <= xs[1] and b[1] >= xs[2] and b[3] <= xs[3]:
            if id(el) in sh._dimplot:
                continue
            sh._dimplot.add(id(el))
            shift(el, dx, dy)
            sh._moved.add(el)


def home_of(tb, rects):
    """kartu terkecil yang memuat SELURUH bbox teks; kalau tidak ada, None"""
    best = None
    for cb in rects:
        if cb[0] - 1 <= tb[0] and tb[2] <= cb[2] + 1 and cb[1] - 1 <= tb[1] and tb[3] <= cb[3] + 1:
            if best is None or (cb[2] - cb[0]) * (cb[3] - cb[1]) < \
                    (best[2] - best[0]) * (best[3] - best[1]):
                best = cb
    return best


def tw(el, s, fs):
    """lebar teks pada ukuran fs, memakai estimator metric sheet"""
    fam = geo.MONO if "mono" in geo.cls(el) else geo.SANS
    ls = float(el.get("letter-spacing") or 0)
    return len(s) * fs * fam + max(0, len(s) - 1) * ls


def fit(sh, pad=8.0, floor=BODY, kec=KECIL):
    """perkecil font-size sampai teks muat di kartunya, lalu renggangkan
    baseline yang bertabrakan; kembalikan daftar teks yang tetap tidak muat"""
    root = sh.root
    items = []
    geo.walk(root, (0, 0, 0, 1, 1), items)
    rects = [b for tag, cs, txt, b, el in items
             if tag == "rect" and b[2] - b[0] >= 40 and b[3] - b[1] >= 30]
    texts = [(el, b, "".join(el.itertext())) for tag, cs, txt, b, el in items if tag == "text"]
    per_card = {}
    for el, b, s in texts:
        per_card.setdefault(home_of(b, rects), []).append((el, b, s))
    rapuh = []
    for card, grp in per_card.items():
        if card is None:
            continue                      # teks tingkat lembar ditangani di bawah
        lo, hi = card[0] + pad, card[2] - pad
        ambang = floor if (hi - lo) >= 72 else kec
        for el, b, s in grp:
            fs = float(el.get("font-size") or 12)
            while tw(el, s, fs) > (hi - lo) and fs > ambang:
                kecil = [x for x in TYPE if x < fs and x >= floor]
                if not kecil:
                    break
                fs = max(kecil)
                el.set("font-size", fmt(fs))
                sh.stat["fit"] = sh.stat.get("fit", 0) + 1
            if tw(el, s, fs) > (hi - lo):
                rapuh.append((s, round(tw(el, s, fs), 1), round(hi - lo, 1)))
        # renggangkan baseline yang bertumpuk
        grp.sort(key=lambda g: float(g[0].get("y")))
        for i in range(1, len(grp)):
            prev, cur = grp[i - 1], grp[i]
            # kotak dihitung ulang: font-size barusan dikecilkan, kotak lama
            # akan mendorong teks ke bawah tanpa perlu
            pb = geo.el_bbox(prev[0], (0, 0, 0, 1, 1)) or prev[1]
            cb = geo.el_bbox(cur[0], (0, 0, 0, 1, 1)) or cur[1]
            cur = (cur[0], cb, cur[2])
            grp[i] = cur
            need = pb[3] + 2
            sekamar = min(pb[2], cb[2]) - max(pb[0], cb[0]) > 2
            if sekamar and cb[1] < need:
                dy = need - cb[1]
                y = float(cur[0].get("y")) + dy
                cur[0].set("y", fmt(s4(y, 1)))
                sh.stat["naik"] = sh.stat.get("naik", 0) + 1
                cb = geo.el_bbox(cur[0], (0, 0, 0, 1, 1)) or cb
                cur = (cur[0], cb, cur[2])
                grp[i] = cur
                if cur[1][3] > card[3] - pad / 2:
                    rapuh.append(("tumpuk-ke-bawah", cur[2][:16], round(cur[1][3], 1)))
    # teks tingkat lembar: ruang yang tersedia adalah kolom konten, bukan kartu
    for el, b, s in per_card.get(None, []):
        fs = float(el.get("font-size") or 12)
        while tw(el, s, fs) > (K - 2 * M - 2 * pad) and fs > floor:
            kecil = [x for x in TYPE if x < fs and x >= floor]
            if not kecil:
                break
            fs = max(kecil)
            el.set("font-size", fmt(fs))
            sh.stat["fit"] = sh.stat.get("fit", 0) + 1
        if tw(el, s, fs) > (K - 2 * M - 2 * pad):
            rapuh.append((s, round(tw(el, s, fs), 1), round(K - 2 * M - 2 * pad, 1)))
    return rapuh


def tambat(sh, pad=12.0):
    """tambat teks dan ikon ke kartunya: teks tengah ke titik tengah kartu,
    teks kiri ke tepi dalam kartu, ikon ikut titik tengah kartu"""
    items = []
    geo.walk(sh.root, (0, 0, 0, 1, 1), items)
    cards = [(el, b) for tag, cs, txt, b, el in items
             if tag == "rect" and 40 <= b[2] - b[0] < 220 and b[3] - b[1] >= 30]
    teks = [(el, b) for tag, cs, txt, b, el in items if tag == "text"]
    items_box = [(b, el) for tag, cs, txt, b, el in items
                 if tag in ("path", "circle", "ellipse", "rect") and txt == ""]
    ikon = [(el, b) for tag, cs, txt, b, el in items
            if tag in ("path", "circle", "ellipse", "line", "polygon", "polyline")
            and b[2] - b[0] <= 66 and b[3] - b[1] <= 66]
    for cel, cb in cards:
        cx = (cb[0] + cb[2]) / 2.0
        isi = [(e, b) for e, b in teks
               if cb[0] - 1 < (b[0] + b[2]) / 2.0 < cb[2] + 1
               and cb[1] - 1 < (b[1] + b[3]) / 2.0 < cb[3] + 1]
        if not isi:
            continue
        tengah = sum(1 for e, b in isi if e.get("text-anchor") == "middle") >= len(isi) / 2.0
        # rail glif: judul/kaption tidak boleh ditarik ke kiri glif yang duduk
        # di kartunya sendiri, tetapi juga tidak boleh didorong keluar kartu
        daun = [b2 for b2, e2 in items_box
                if cb[0] - 1 <= b2[0] and b2[2] <= cb[2] + 1
                and cb[1] - 1 <= b2[1] and b2[3] <= cb[3] + 1
                and 6.0 <= b2[2] - b2[0] <= 40 and 6.0 <= b2[3] - b2[1] <= 44]
        for e, b in isi:
            a = e.get("text-anchor")
            if a == "middle":
                e.set("x", fmt(cx))
            elif a == "end":
                e.set("x", fmt(s4(cb[2] - pad, -1)))
            else:
                rail = cb[0] + pad
                for b2 in daun:
                    if b2[3] < b[1] - 1 or b2[1] > b[3] + 1:
                        continue        # glif tidak sebaris dengan teks ini
                    rail = max(rail, b2[2] + PAD_TEKS)
                w = b[2] - b[0]
                kanan = cb[2] - pad - w
                x = max(s4(cb[0] + pad, 1), s4(rail, 1), b[0])
                if kanan >= cb[0] + pad:
                    x = min(x, s4(kanan, 1))
                e.set("x", fmt(x))
            sh.stat["tambat"] = sh.stat.get("tambat", 0) + 1
        if tengah:
            atas = min((float(e.get("y")) for e, b in isi
                        if cb[0] <= (b[0] + b[2]) / 2.0 <= cb[2]), default=cb[3])
            dlm = [(e, b) for e, b in ikon
                   if cb[0] <= b[0] and b[2] <= cb[2] and cb[1] <= b[1] and b[3] <= cb[3]
                   and b[2] - b[0] <= 34 and b[3] - b[1] <= 34
                   and (b[1] + b[3]) / 2.0 < atas - 4
                   and e not in sh._skip]
            if dlm:
                l = min(b[0] for e, b in dlm)
                r = max(b[2] for e, b in dlm)
                dx = s4(cx - (l + r) / 2.0)
                if abs(dx) >= 1:
                    for e, b in dlm:
                        shift(e, dx, 0)
                        sh._skip.add(e)
                    sh.stat["ikon"] = sh.stat.get("ikon", 0) + 1


def latar(el, sh):
    """rect yang menutupi hampir seluruh kanvas: itu latar, bukan isi"""
    if tagname(el) != "rect":
        return False
    if "bg" in geo.cls(el):
        return True
    b = sh.bbox_of(el)
    return bool(b) and (b[2] - b[0]) >= 0.9 * sh.W and (b[3] - b[1]) >= 0.9 * sh.H


def shift_inside(sh, box, dx, dy, exclude=(), tol=3.0):
    """geser semua elemen yang duduk di dalam sebuah bingkai"""
    for el in sh.root.iter():
        t = tagname(el)
        if latar(el, sh):
            continue
        if t in ("#comment",) or t not in ("text", "path", "circle", "ellipse",
                                           "rect", "line", "polygon", "polyline", "g"):
            continue
        if any(el is x for x in exclude):
            continue
        b = sh.bbox_of(el)
        if not b:
            continue
        cx, cy = (b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0
        if box[0] - tol <= cx <= box[2] + tol and box[1] - tol <= cy <= box[3] + tol:
            shift(el, dx, dy)


def col_norm(sh, gap=16.0, pad=12.0):
    """samakan tinggi dan jarak bingkai sejenis yang bertumpuk dalam satu kolom"""
    items = []
    geo.walk(sh.root, (0, 0, 0, 1, 1), items)
    frames = [(el, b) for tag, cs, txt, b, el in items
              if tag == "rect" and float(el.get("rx") or 0) >= 12 and b[2] - b[0] >= 200
              and b[3] - b[1] < 0.8 * (sh.H - 2 * M)]
    kolom = {}
    for el, b in frames:
        k = kolom.setdefault((s4(b[0]), s4(b[2]), s4((b[3] - b[1]) / 24.0)), [])
        k.append((el, b))
    rencana = []
    for key in sorted(kolom):
        grp = sorted(kolom[key], key=lambda g: g[1][1])
        if len(grp) < 2:
            continue
        h = s4(sum(b[3] - b[1] for _, b in grp) / len(grp), -1)
        top = s4(min(b[1] for _, b in grp))
        for i, (el, ob) in enumerate(grp):
            ny = top + i * (h + gap)
            dy = (ny - ob[1]) + (h - (ob[3] - ob[1])) / 2.0
            el.set("y", fmt(ny))
            el.set("height", fmt(h))
            sh.stat["kolom"] = sh.stat.get("kolom", 0) + 1
            rencana.append((el, ob, dy))
    if not rencana:
        return 0
    cand = []
    for k in sh.root.iter():
        if tagname(k) not in ("text", "path", "circle", "ellipse", "rect", "line",
                              "polygon", "polyline") or latar(k, sh):
            continue
        b2 = sh.bbox_of(k)
        if b2:
            cand.append((k, b2))
    for k, b2 in cand:
        cx, cy = (b2[0] + b2[2]) / 2.0, (b2[1] + b2[3]) / 2.0
        # ikut bingkai TERKECIL yang memuatnya: bingkai yang pernah saling
        # menimpa membuat satu elemen pindah dua kali kalau tidak begitu
        ikut = [r for r in rencana
                if r[1][0] - 3 <= cx <= r[1][2] + 3 and r[1][1] - 3 <= cy <= r[1][3] + 3]
        if not ikut:
            continue
        # pengikat: bingkai yang paling dekat dengan TEPI ATAS-nya — penggaris
        # dan label pita duduk tepat di tepi atas, dan bingkai yang dulu saling
        # menimpa membuat tepi itu dimiliki dua bingkai sekaligus
        fel, ob, dy = min(ikut, key=lambda c: (abs(cy - c[1][1]),
                                               (c[1][2] - c[1][0]) * (c[1][3] - c[1][1])))
        if fel is k or abs(dy) < 0.4:
            continue
        shift(k, 0, dy)
    return len(rencana)


def reflow(sh, newH=None):
    """geser isi supaya margin atas = M, lalu turunkan tinggi dari isi"""
    box = sh.content_box()
    if not box:
        return sh.H
    l, t, r, b = box
    dy = s4(M - t)
    if abs(dy) > 0.4:
        for el in sh.root.iter():
            if tagname(el) in ("text", "path", "circle", "ellipse", "rect", "line",
                               "polygon", "polyline"):
                shift(el, 0, dy)
        sh.stat["reflow"] = sh.stat.get("reflow", 0) + 1
    box = sh.content_box()
    return s4(box[3] + M, 1)


def _lazis(grp, tol=6.0):
    """kelompokkan teks ke dalam lajur baris: dua teks pada tinggi yang sama
    (kiri dan kanan) adalah satu baris, bukan dua baris"""
    out = []
    for el, b in sorted(grp, key=lambda g: float(g[0].get("y"))):
        y = float(el.get("y"))
        for lajur in out:
            if abs(float(lajur[0].get("y")) - y) <= tol:
                lajur.append(el)
                break
        else:
            out.append([el])
    return out


KEPALA = 28.0      # baseline baris judul lembar
JATUH = 24.0       # jarak bingkai terakhir ke baris kaki pertama
BARIS = 18.0       # jarak antar baris kaki


def mark_tepi(sh):
    """ingat teks baris judul dan baris kaki sebelum bingkai ditata ulang"""
    items = []
    geo.walk(sh.root, (0, 0, 0, 1, 1), items)
    frames = [b for tag, cs, txt, b, el in items
              if tag == "rect" and float(el.get("rx") or 0) >= 12 and b[2] - b[0] >= 200
              and b[3] - b[1] < 0.8 * (sh.H - 2 * M)]
    if not frames:
        sh.tepi = ([], [])
        return
    F0, F1 = min(b[1] for b in frames), max(b[3] for b in frames)
    teks = [(el, b) for tag, cs, txt, b, el in items if tag == "text" and txt.strip()]
    sh.tepi = (sorted([p for p in teks if p[1][3] <= F0 + 1], key=lambda p: p[1][1]),
               sorted([p for p in teks if p[1][1] >= F1 - 1], key=lambda p: p[1][1]))


def kepala_kaki(sh):
    """letakkan baris judul di atas dan baris kaki di bawah tumpukan bingkai"""
    items = []
    geo.walk(sh.root, (0, 0, 0, 1, 1), items)
    frames = [b for tag, cs, txt, b, el in items
              if tag == "rect" and float(el.get("rx") or 0) >= 12 and b[2] - b[0] >= 200
              and b[3] - b[1] < 0.8 * (sh.H - 2 * M)]
    if not frames:
        return None
    F1 = max(b[3] for b in frames)
    if not hasattr(sh, "tepi") or not any(sh.tepi):
        mark_tepi(sh)
    hdr, ftr = sh.tepi
    for i, baris in enumerate(_lazis(hdr)):
        for el in baris:
            el.set("y", fmt(s4(KEPALA + i * BARIS, 0)))
        sh.stat["kaki"] = sh.stat.get("kaki", 0) + 1
    laz = _lazis(ftr)
    for i, baris in enumerate(laz):
        for el in baris:
            el.set("y", fmt(s4(F1 + JATUH + i * BARIS, 0)))
            sh.stat["kaki"] = sh.stat.get("kaki", 0) + 1
    akhir = (F1 + JATUH + (len(laz) - 1) * BARIS) if ftr else F1
    return s4(akhir + 8 + M, 1)


def bingkai_teks(sh, pad=12.0):
    """label kiri dan catatan kanan sebuah pita duduk di lajur label yang sama"""
    items = []
    geo.walk(sh.root, (0, 0, 0, 1, 1), items)
    frames = [(el, b) for tag, cs, txt, b, el in items
              if tag == "rect" and float(el.get("rx") or 0) >= 12 and b[2] - b[0] >= 200]
    cards = [b for tag, cs, txt, b, el in items
             if tag == "rect" and 40 <= b[2] - b[0] < 200 and b[3] - b[1] >= 30]
    teks = [(el, b) for tag, cs, txt, b, el in items if tag == "text" and txt.strip()]
    for fel, fb in frames:
        pilih = []
        for el, b in teks:
            cx, cy = (b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0
            if not (fb[0] <= cx <= fb[2] and fb[1] <= cy <= fb[3]):
                continue
            if cy > fb[1] + 34:      # hanya lajur label, bukan isi pita
                continue
            if any(cb[0] - 1 <= cx <= cb[2] + 1 and cb[1] - 1 <= cy <= cb[3] + 1
                   for cb in cards):
                continue
            pilih.append((el, b))
        if not pilih:
            continue
        fs = max(float(el.get("font-size") or 12) for el, b in pilih)
        y = s4(fb[1] + pad + 0.74 * fs)
        for el, b in pilih:
            if el.get("text-anchor") == "end":
                el.set("x", fmt(s4(fb[2] - pad, -1)))
            else:
                el.set("x", fmt(s4(fb[0] + pad, 1)))
            el.set("y", fmt(y))
            sh.stat["pita"] = sh.stat.get("pita", 0) + 1


def napas(sh, atas=8.0, bawah=8.0):
    """desak baseline dalam kartu supaya bernapas: tidak menempel tepi kartu"""
    items = []
    geo.walk(sh.root, (0, 0, 0, 1, 1), items)
    cards = [b for tag, cs, txt, b, el in items
             if tag == "rect" and 40 <= b[2] - b[0] < 220 and b[3] - b[1] >= 40]
    teks = [(el, b) for tag, cs, txt, b, el in items if tag == "text" and txt.strip()]
    for el, b in teks:
        cx, cy = (b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0
        rumah = [c for c in cards if c[0] <= cx <= c[2] and c[1] <= cy <= c[3]]
        if not rumah:
            continue
        c = min(rumah, key=lambda c: (c[2] - c[0]) * (c[3] - c[1]))
        y = float(el.get("y"))
        if b[1] < c[1] + atas:
            y = s4(c[1] + atas + 0.74 * float(el.get("font-size") or 12), 1)
        if b[3] > c[3] - bawah:
            y = min(y, s4(c[3] - bawah - 0.24 * float(el.get("font-size") or 12), -1))
            y = float(el.get("y")) - (b[3] - (c[3] - bawah))
            y = s4(y, -1)
        if abs(y - float(el.get("y"))) > 0.4:
            el.set("y", fmt(y))
            sh.stat["napas"] = sh.stat.get("napas", 0) + 1


def template(sh, atas=38.0, langkah=16.0, ikon=16.0, bawah=6.0):
    """cetakan kartu: glif di atas, lalu baris judul dan sub berjarak tetap"""
    items = []
    geo.walk(sh.root, (0, 0, 0, 1, 1), items)
    cards = [b for tag, cs, txt, b, el in items
             if tag == "rect" and 40 <= b[2] - b[0] < 220 and b[3] - b[1] >= 40]
    teks = [(el, b) for tag, cs, txt, b, el in items if tag == "text" and txt.strip()]
    rupa = [(el, b) for tag, cs, txt, b, el in items
            if tag in ("path", "circle", "ellipse", "line", "polygon", "polyline")
            and b[2] - b[0] <= 66 and b[3] - b[1] <= 66]
    for c in cards:
        isi = sorted([(e, b) for e, b in teks
                      if c[0] <= (b[0] + b[2]) / 2.0 <= c[2]
                      and c[1] <= (b[1] + b[3]) / 2.0 <= c[3]],
                     key=lambda p: float(p[0].get("y")))
        if not isi:
            continue
        h = c[3] - c[1]
        glif = [(e, b) for e, b in rupa
                if c[0] <= b[0] and b[2] <= c[2] and c[1] <= b[1] and b[3] <= c[3]
                and b[2] - b[0] <= 34 and b[3] - b[1] <= 34
                and id(e) not in sh._glif]
        if len(glif) < 1 or len(isi) > 3:
            continue          # kartu ini bukan kartu glif+judul: jangan diganggu
        for e, b in glif:
            if "stamp" in " ".join(geo.cls(e)) and float(e.get("r") or 0) > 13:
                e.set("r", "12")          # lencana tidak boleh menyentuh baris judul
        if glif and len(isi) >= 2:
            ty = c[1] + ikon
            cy = sum((b[1] + b[3]) / 2.0 for _, b in glif) / len(glif)
            dy = s4(ty - cy)
            if abs(dy) > 0.4:
                for e, b in glif:
                    shift(e, 0, dy)
                    sh._glif.add(id(e))
                sh.stat["glif"] = sh.stat.get("glif", 0) + 1
        n = len(isi)
        if n == 1:
            el, b = isi[0]
            fs = float(el.get("font-size") or 12)
            el.set("y", fmt(s4(c[1] + h / 2.0 + 0.34 * fs)))
        else:
            for i, (el, b) in enumerate(isi):
                fs = float(el.get("font-size") or 12)
                y = c[1] + atas + i * langkah
                if y + 0.24 * fs > c[3] - bawah:
                    y = s4(c[3] - bawah - 0.24 * fs, -1)
                el.set("y", fmt(y))
        sh.stat["cetak"] = sh.stat.get("cetak", 0) + n


def sambung(sh):
    """jalur lurus pendek di antara dua bingkai direntang sampai menyentuh keduanya"""
    items = []
    geo.walk(sh.root, (0, 0, 0, 1, 1), items)
    frames = sorted([bb for tag, cs, txt, bb, el in items
                     if tag == "rect" and float(el.get("rx") or 0) >= 12
                     and bb[2] - bb[0] >= 200 and bb[3] - bb[1] < 0.8 * sh.H],
                        key=lambda bb: bb[1])
    for tag, cs, txt, b, el in items:
        if tag != "path":
            continue
        d = el.get("d") or ""
        m = re.match(r"^M\s*([\d.,-]+)[\s,]+([\d.,-]+)\s+V\s*([\d.,-]+)$", d.strip())
        if not m:
            continue
        x, y0, y1 = [float(g) for g in m.groups()]
        if abs(y1 - y0) > 24:
            continue
        atas = [f for f in frames if f[3] <= max(y0, y1) + 2 and f[0] - 2 <= x <= f[2] + 2]
        bawah = [f for f in frames if f[1] >= min(y0, y1) - 2 and f[0] - 2 <= x <= f[2] + 2]
        if not atas or not bawah:
            continue
        a = max(atas, key=lambda f: f[3])           # bingkai sebelumnya di atasnya
        n = min(bawah, key=lambda f: f[1])          # bingkai berikutnya di bawahnya
        if n is a or n[1] - a[3] > 40 or n[1] <= a[3]:
            continue
        el.set("d", "M %s %s V %s" % (fmt(x), fmt(a[3]), fmt(n[1])))
        sh.stat["sambung"] = sh.stat.get("sambung", 0) + 1


def cap_bebas(sh):
    """cap angka / glif ikon yang ditimpa teks dibebaskan. Teks rata-kiri maju
    ke kanan penanda; teks rata-tengah maju ke tengah ruang sisa lalu kartunya
    dimekarkan. Teks yang puncaknya di bawah penanda adalah kaption: biarkan."""
    vx, vy, W, H = geo.viewbox(sh.root)
    items = []
    geo.walk(sh.root, (0, 0, 0, 1, 1), items)
    mark = []
    for tag, cs, txt, b, el in items:
        if el.tag == "defs":
            continue
        for d in list(el):
            if d.tag in ("rect", "circle", "ellipse"):
                bb = geo.el_bbox(d, (0, 0, 0, 1, 1))
                if bb and 6.0 <= bb[2] - bb[0] <= 34 and 6.0 <= bb[3] - bb[1] <= 34 \
                        and bb[0] > 0 and bb[2] < W and bb[1] > 0 and bb[3] < H:
                    mark.append(bb)
    teks = [(el, geo.el_bbox(el, (0, 0, 0, 1, 1))) for tag, cs, txt, b, el in items
            if tag == "text" and b and b[3] - b[1] <= 22 and b[2] - b[0] >= 8.0]
    for el, b in teks:
        if not b:
            continue
        for (mx0, my0, mx1, my1) in mark:
            if b[1] >= my1 - 1.5 or b[3] <= my0 + 1.5:
                continue        # kaption di bawah / teks di atas penanda
            if not (mx0 < b[2] - 0.5 and b[0] + 0.5 < mx1):
                continue        # tidak bersentuhan horizontal
            if el.get("text-anchor") in ("middle", "end"):
                w = b[2] - b[0]
                tengah = (b[0] + b[2]) / 2.0
                if mx0 < tengah - w / 2.0 + 2:
                    continue    # penanda sudah di ujung yang dikehendaki
                el.set("x", fmt(s4(mx1 + PAD_KARTU + w / 2.0, 0)))
                nb = geo.el_bbox(el, (0, 0, 0, 1, 1))
                if nb:
                    mekarkan(sh, nb)
            else:
                dx = s4(mx1 + PAD_KARTU - b[0], 1)
                if abs(dx) >= 1:
                    shift(el, dx, 0)
            sh.stat["tambat"] = sh.stat.get("tambat", 0) + 1
            b = geo.el_bbox(el, (0, 0, 0, 1, 1)) or b
            break


def kapsyen(sh):
    """dua teks yang bertumpuk di kartu yang sama: yang di bawah diturunkan satu
    baris di bawah yang di atas; kartunya ikut dimekarkan bila perlu"""
    items = []
    geo.walk(sh.root, (0, 0, 0, 1, 1), items)
    rects = [b for tag, cs, txt, b, el in items
             if tag == "rect" and b[2] - b[0] >= 40 and b[3] - b[1] >= 24]
    teks = [(el, b) for tag, cs, txt, b, el in items
            if tag == "text" and b and b[3] - b[1] <= 22]
    for i in range(len(teks)):
        for j in range(i + 1, len(teks)):
            (e1, b1), (e2, b2) = teks[i], teks[j]
            if not geo.inter(b1, b2):
                continue
            gab = (min(b1[0], b2[0]), min(b1[1], b2[1]), max(b1[2], b2[2]), max(b1[3], b2[3]))
            if home_of(gab, rects) is None:
                continue        # teks di atas graf: jangan digeser sekenanya
            if b2[1] < b1[1]:
                (e1, b1), (e2, b2) = (e2, b2), (e1, b1)
            turun = s4(b1[3] + 6.0, 0)
            if b2[1] >= turun - 0.5:
                continue
            shift(e2, 0, turun - b2[1])
            sh.stat["naik"] = sh.stat.get("naik", 0) + 1
            nb = geo.el_bbox(e2, (0, 0, 0, 1, 1))
            if nb:
                mekarkan(sh, nb)


def mekarkan(sh, tb, pad=None):
    """lebarkan kartu tempat teks tb berada sampai batin kiri-kanan tercapai;
    kalau tepi kanvas menghalangi, kartunya digeser ke dalam kolom"""
    pad = PAD_KARTU if pad is None else pad
    perlu = (tb[2] - tb[0]) + 2 * pad
    items = []
    geo.walk(sh.root, (0, 0, 0, 1, 1), items)
    rects = [(el, b) for tag, cs, txt, b, el in items
             if tag == "rect" and b[2] - b[0] >= 40 and b[3] - b[1] >= 24]
    home = None
    for el, b in rects:
        if home_of(tb, [b]) is None:
            continue
        if home is None or area(b) < area(home[1]):
            home = (el, b)
    if home is None:
        return
    el, b = home
    if (b[2] - b[0]) >= perlu:
        return
    lebih = perlu - (b[2] - b[0])
    x0, x1 = max(K - M, b[0] - lebih), min(M * 1.0 + K - M, b[2] + lebih)
    if x1 - x0 < perlu:               # desak dari sisi yang longgar
        if b[0] - M >= perlu - (b[2] - b[0]):
            x0, x1 = b[2] - perlu, b[2]
        else:
            x0, x1 = b[0], b[0] + perlu
    nx, nw = s4(x0 - lebih / 2.0, 1), s4(x1 - x0 + 0, 1)
    nx, nw = s4(b[0] - (b[0] - x0), 1), s4(x1 - x0, 1)
    el.set("x", fmt(min(nx, b[0])))
    el.set("width", fmt(max(nw, b[2] - b[0])))
    sh.stat["mekar"] = sh.stat.get("mekar", 0) + 1


def area(b):
    return max(0.0, b[2] - b[0]) * max(0.0, b[3] - b[1])


def bawah(sh, jurang=6.0):
    """naikkan teks yang mepet dasar kartunya; kalau naik membuatnya menindih
    teks di atasnya, kedua teks dinaikkan bersama-sama"""
    items = []
    geo.walk(sh.root, (0, 0, 0, 1, 1), items)
    rects = [b for tag, cs, txt, b, el in items
             if tag == "rect" and b[2] - b[0] >= 40 and b[3] - b[1] >= 24]
    teks = [(el, b) for tag, cs, txt, b, el in items
            if tag == "text" and b and b[3] - b[1] <= 24]
    for _ in range(3):
        ubah = False
        for el, b in teks:
            home = home_of(b, rects)
            if home is None:
                continue
            kurang = b[3] - (home[3] - jurang)
            if kurang <= 0:
                continue
            nb = (b[0], b[1] - kurang, b[2], b[3] - kurang)
            if any(home_of(nb, rects) == home and geo.inter(nb, b2) > 1.5
                   for e2, b2 in teks if e2 is not el):
                continue
            shift(el, 0, -kurang)
            ubah = True
        if not ubah:
            break


def peluk(sh, batin=12.0):
    """pita/panel selebar kolom yang memotong kartu lain diperlebar tegak sampai
    memeluk kartu itu; panel yang sudah hampir setinggi lembar dibiarkan"""
    items = []
    geo.walk(sh.root, (0, 0, 0, 1, 1), items)
    lebar = K - 2 * M
    pita = [(el, b) for tag, cs, txt, b, el in items
            if tag == "rect" and b[2] - b[0] >= 0.6 * lebar and b[3] - b[1] < 0.6 * sh.H]
    kartu = [b for tag, cs, txt, b, el in items
             if tag == "rect" and b[3] - b[1] >= 24 and b[2] - b[0] >= 40]
    for el, b in pita:
        lis = [c for c in kartu if c is not b and c[2] - c[0] < b[2] - b[0] - 8
               and geo.inter(b, c) > 1 and not geo.contains(b, c, 1.0)]
        if not lis:
            continue
        y0 = min(b[1], min(c[1] for c in lis)) - 6.0
        y1 = max(b[3], max(c[3] for c in lis)) + batin
        if y1 - y0 > 0.62 * sh.H:
            continue
        el.set("y", fmt(s4(y0, 1)))
        el.set("height", fmt(s4(y1 - y0, 1)))
        sh.stat["peluk"] = sh.stat.get("peluk", 0) + 1


def pasang(sh, pad=10.0):
    """teks yang melewati kartunya sendiri digeser supaya duduk di dalamnya;
    kalau kartunya memang lebih sempit dari teksnya, teks dibiarkan (nanti
    dilaporkan oleh fit supaya isinya dipendekkan, bukan digeser sekenanya)"""
    items = []
    geo.walk(sh.root, (0, 0, 0, 1, 1), items)
    rects = [b for tag, cs, txt, b, el in items
             if tag == "rect" and b[2] - b[0] >= 40 and b[3] - b[1] >= 24
             and (b[2] - b[0]) < 0.95 * K]
    teks = [(el, b) for tag, cs, txt, b, el in items
            if tag == "text" and b and b[3] - b[1] <= 26 and txt.strip()]
    for el, b in teks:
        w, h = b[2] - b[0], b[3] - b[1]
        home = None
        for cb in rects:
            a = geo.inter(cb, b)
            if a < 0.6 * w * h:
                continue
            if home is None or area(cb) < area(home):
                home = cb
        if home is None:
            continue
        if geo.contains(home, b, 1.0):
            continue
        dx = 0.0
        kiri, kanan = home[0] + pad, home[2] - pad - w
        if b[0] < kiri - 0.5 or b[2] > home[2] - pad + 0.5:
            if kanan >= kiri:
                dx = s4(min(0.0, home[2] - pad - b[2]) if b[2] > home[2] - pad
                        else (kiri - b[0]), 1)
        dy = 0.0
        if b[3] > home[3] - 6.0 and b[1] >= home[1]:
            dy = s4(home[3] - 6.0 - b[3], 1)
        if abs(dx) > 0.4 or abs(dy) > 0.4:
            shift(el, dx, dy)
            sh.stat["pasang"] = sh.stat.get("pasang", 0) + 1


def plan(name):
    sh = Sheet(name)
    box = sh.content_box()
    if not box:
        return None
    l, t, r, b = box
    sh.box = box
    s = (K - 2 * M) / (r - l)
    ty = t - t * s
    atas = t * s + ty
    baru = s4(b * s + ty + M, 1)
    if t <= 2 or b >= sh.H - 2:      # isi yang menyentuh tepi: tinggi dipertahankan
        baru = s4(sh.H, 0)
    return sh, (l, r, b, s, M - l * s, ty, baru)


def main():
    args = sys.argv[1:]
    go = "--terapkan" in args
    kunci = not "--lewat" in args
    names = [a for a in args if not a.startswith("--")] or NAMES
    for n in names:
        got = plan(n)
        if not got:
            print("%-9s tidak ada konten" % n)
            continue
        sh, (l, r, b, s, tx, ty, newH) = got
        print("%-9s kanvas %gx%g  kolom %g..%g  vertikal %g..%g  skala %.4f  tinggi -> %g"
              % (n, sh.W, sh.H, l, r, sh.box[1], sh.box[3], s, newH))
        if not go:
            continue
        TH = TAHAP.get(n, ("col", "sambung", "tambat", "muat", "baris", "pita",
                           "cetak", "kaki"))
        sh.flatten((tx, ty, 0, s, s), kunci=kunci)
        mark_tepi(sh)
        rapuh = []
        # urut: rata kolom -> pisah titel/kaption -> longgarkan glif -> muat isi
        # -> rata baris (karena kartu bisa melebar saat dimuat) -> cetak kartu
        for tahap in [x for x in URUT if x in TH]:
            if tahap == "col":
                col_norm(sh)
            elif tahap == "sambung":
                sambung(sh)
            elif tahap == "baris":
                row_norm(sh)
            elif tahap == "tambat":
                tambat(sh)
            elif tahap == "cap":
                cap_bebas(sh)
            elif tahap == "kapsyen":
                kapsyen(sh)
            elif tahap == "pita":
                bingkai_teks(sh)
            elif tahap in ("muat", "muat2"):
                rapuh = fit(sh) or rapuh
            elif tahap == "cetak":
                template(sh)
            elif tahap == "pasang":
                pasang(sh)
            elif tahap == "peluk":
                peluk(sh)
            elif tahap == "bawah":
                bawah(sh)
            elif tahap == "kaki":
                tinggi = kepala_kaki(sh)
        tinggi = (kepala_kaki(sh) if "kaki" in TH else None) or reflow(sh)
        kotak = sh.content_box()
        if kotak and tinggi - kotak[3] > M + 2:
            tinggi = s4(kotak[3] + M, 1)
        sh.write(tinggi)
        for a, b_, c_ in rapuh:
            print("           TIDAK MUAT: %r lebar %s sedia %s" % (a, b_, c_))
        print("           peta: %(rect)d rect %(circ)d bulat %(line)d garis %(path)d jalur |"
              " token: fs %(fs)d rx %(rx)d spasi %(ls)d | baris %(baris)d teks %(tambat)d"
              " ikon %(ikon)d kolom %(kolom)d | muat %(fit)d naik %(naik)d" % dict(sh.stat))
    if not go:
        print("(laporan kering — tambah --terapkan; derive.py untuk menurun varian terang)")


if __name__ == "__main__":
    main()
