"""oles.py — kalibrasi akhir lembar setelah tata.py memangkas.

Tata.py menormalkan token, kolom, dan jangkar secara umum. Sebagian sisa temuan
bukan soal token melainkan keputusan bentuk per lembar: angka raksasa yang
menembus panel, baris legenda yang lebih lebar daripada folionya, pil kaki yang
labelnya melebihi wadah, dan catatan yang melebar keluar kanvas. Langkah di sini
sengaja eksplisit dan tiap langkah diberi alasan; hasilnya diperiksa ulang oleh
rapi.py dan audit2.py, bukan dipercaya begitu saja.

pakai:  python3 tools/oles.py [nama ...]      default semua lembar gelap
"""
import sys
import re
import xml.etree.ElementTree as ET
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import geo

ET.register_namespace('', 'http://www.w3.org/2000/svg')
NS = '{http://www.w3.org/2000/svg}'
ASSETS = Path(__file__).resolve().parents[4] / ".github" / "assets"
DIPAKAI = set()   # penanda teks yang sudah punya wadah, dipakai alur
BUANG = set()     # penanda elemen yang dipangkas dari alur
M = 20.0


# ── util geometri tingkat atribut ─────────────────────────────────────────
def geser(el, dx, dy=0.0):
    t = el.tag
    if t == NS + 'text':
        for k, d in (('x', dx), ('y', dy)):
            if el.get(k):
                el.set(k, str(round(float(el.get(k)) + d, 2)))
    elif t == NS + 'rect':
        if el.get('x') is not None:
            el.set('x', str(round(float(el.get('x')) + dx, 2)))
        if el.get('y') is not None:
            el.set('y', str(round(float(el.get('y')) + dy, 2)))
    elif t in (NS + 'circle', NS + 'ellipse'):
        if el.get('cx') is not None:
            el.set('cx', str(round(float(el.get('cx')) + dx, 2)))
        if el.get('cy') is not None:
            el.set('cy', str(round(float(el.get('cy')) + dy, 2)))
    elif t == NS + 'line':
        for k, d in (('x1', dx), ('x2', dx), ('y1', dy), ('y2', dy)):
            if el.get(k) is not None:
                el.set(k, str(round(float(el.get(k)) + d, 2)))
    elif t == NS + 'path':
        if el.get('d'):
            el.set('d', geo.transform_path(el.get('d'), 1, 1, dx, dy, snap=None))


def daun(r):
    items = []
    geo.walk(r, (0, 0, 0, 1, 1), items)
    return items


def tinggi(r, H):
    r.set('width', '440')
    r.set('height', str(round(H, 1)))
    r.set('viewBox', '0 0 440 %s' % round(H, 1))
    for el in r.iter(NS + 'rect'):
        if (el.get('class') or '').strip() == 'bg':
            el.set('x', '0')
            el.set('y', '0')
            el.set('width', '440')
            el.set('height', str(round(H, 1)))


def isi_teks(r, ganti):
    """pendekkan label sesuai tabel; hanya teks yang persis sama yang diganti"""
    n = 0
    for el in r.iter(NS + 'text'):
        s = ''.join(el.itertext())
        if s in ganti:
            baru = ganti[s]
            el.text = baru
            for c in list(el):
                el.remove(c)
            n += 1
    return n


def kunci_teks(r):
    """baseline & abscissa teks dibulatkan: geseran halus menyisakan y=160.08
    yang dibaca auditor sebagai jangkar lepas grid"""
    for el in r.iter(NS + 'text'):
        for k in ('x', 'y'):
            if el.get(k):
                el.set(k, str(round(float(el.get(k)))))


def tengah_pil(r, jurang=8.0):
    """label pil/cap ditegah secara tegak pada wadahnya; kalau label sedikit
    melewati dasar pil, ia ditarik masuk bukan dibiarkan menggantung"""
    items = daun(r)
    pil = [b for tag, cs, txt, b, el in items
           if tag == 'rect' and 14 <= b[3] - b[1] <= 44 and 36 <= b[2] - b[0] <= 200]
    for tag, cs, txt, b, el in items:
        if tag != 'text' or not txt.strip() or b[3] - b[1] > 18:
            continue
        for cb in pil:
            if not (cb[0] - 1 <= b[0] and b[2] <= cb[2] + 1):
                continue
            tengah_pil_y = (cb[1] + cb[3]) / 2.0
            tengah_teks = (b[1] + b[3]) / 2.0
            if abs(tengah_teks - tengah_pil_y) > (cb[3] - cb[1]) / 2.0 + 3:
                continue
            dy = tengah_pil_y - tengah_teks
            if abs(dy) > 0.4:
                geser(el, 0, dy)
            break


def lewat_glif(r, pad=10.0):
    """teks digeser ke kanan glif mungil yang duduk di kartunya sendiri"""
    items = daun(r)
    kartu = [b for tag, cs, txt, b, el in items
             if tag == 'rect' and b[2] - b[0] >= 40 and b[3] - b[1] >= 20 and b[2] - b[0] < 300]
    glif = [b for tag, cs, txt, b, el in items
            if tag in ('circle', 'ellipse', 'path') and 4 <= b[2] - b[0] <= 20
            and 4 <= b[3] - b[1] <= 20]
    for tag, cs, txt, b, el in items:
        if tag != 'text' or not txt.strip() or el.get('text-anchor') in ('middle', 'end'):
            continue
        rumah = None
        for cb in kartu:
            if cb[0] - 1 <= b[0] and b[2] <= cb[2] + 1 and cb[1] - 1 <= b[1] and b[3] <= cb[3] + 1:
                rumah = cb
                break
        if rumah is None:
            continue
        kanan = b[0]
        for g in glif:
            if not (rumah[0] - 1 <= g[0] and g[2] <= rumah[2] + 1):
                continue
            if g[3] < b[1] - 1 or g[1] > b[3] + 1:
                continue
            if g[2] > kanan and g[0] < b[2]:
                kanan = g[2]
        if kanan > b[0]:
            dx = kanan + pad - b[0]
            if b[2] + dx <= rumah[2] - 6:
                geser(el, dx)


# ── hero ──────────────────────────────────────────────────────────────────
def hero(r):
    """Angka folio '1' masuk ke dalam panel, baris kunci klaster diratakan di
    dalam panel, lalu blok wordmark diturunkan supaya kaption tidak memotong
    dasar panel. Semua geseran tetap di dalam kolom 20..420."""
    for el in r.iter(NS + 'path'):
        if 'h1' not in (el.get('class') or ''):
            continue
        b = geo.el_bbox(el, (0, 0, 0, 1, 1))
        if b and b[0] < 4 and b[2] > 200 and b[3] > 200:
            el.set('transform', 'translate(20 32) scale(0.755)')
    titik = [36, 120, 176, 240, 332]
    label = [44, 128, 184, 248, 340]
    for g in r.iter(NS + 'g'):
        cs = [c for c in g if c.tag == NS + 'circle']
        ts = [c for c in g if c.tag == NS + 'text']
        if len(cs) == 5 and len(ts) == 5 and all(abs(float(c.get('cy') or 0) - 231) < 7
                                                 for c in cs):
            for i, c in enumerate(cs):
                c.set('cx', str(titik[i]))
            for i, c in enumerate(ts):
                c.set('x', str(label[i]))
    for el in daun(r):
        pass
    for tag, cs, txt, b, el in daun(r):
        if el.tag != NS + 'text' or not txt.strip():
            continue
        if txt.startswith('BIBLIOMETRIK'):
            geser(el, 0, 14)
        elif txt.strip() == 'BIBLIONEXA':
            geser(el, 0, 24)
        elif 'simpan' in txt or 'tetap utuh' in txt:
            geser(el, 0, 44)
        elif '·' in txt and b[1] > 344:
            geser(el, 0, 40)
    for el in r.iter():
        b = geo.el_bbox(el, (0, 0, 0, 1, 1))
        if not b:
            continue
        if el.tag == NS + 'rect' and abs(b[1] - 264) < 3 and b[2] - b[0] > 300:
            geser(el, 0, 24)
        elif el.tag == NS + 'path' and (abs(b[1] - 320) < 3 or abs(b[1] - 332) < 3) \
                and b[2] - b[0] < 360:
            geser(el, 0, 36)
        elif el.tag == NS + 'circle' and abs(b[1] - 317) < 4:
            geser(el, 0, 36)
    # ── beban gerak (bukan bentuk) ───────────────────────────────────────
    # Satu halo raksasa membuat ke-14 lingkaran cahaya dihitung pada nama
    # keyframes yang sama, dan lapisan .l2 bergerak hampir setengah perioda.
    # Halo besar dipindah ke nama animasi sendiri -- salinan keyframes yang
    # identik, jadi ritme dan wajahnya tidak berubah -- dan .l2 diberi jendela
    # diam seperti saudaranya. Loop tetap ada, bidang yang disapu tiap frame
    # yang mengecil sehingga gulir README tidak patah.
    gaya = next((s for s in r.iter(NS + 'style') if s.text), None)
    if gaya is not None:
        css = gaya.text

        def blok_kf(teks, nama):
            i = teks.find('@keyframes %s{' % nama)
            if i < 0:
                return None, None
            d = 0
            k = teks.index('{', i)
            while k < len(teks):
                if teks[k] == '{':
                    d += 1
                elif teks[k] == '}':
                    d -= 1
                    if d == 0:
                        return teks[i:k + 1], k + 1
                k += 1
            return None, None

        GANTI = {'glow': 'glowL', 'glow2': 'glowL2', 'glow3': 'glowL3'}
        ekstra = []
        for lama, baru in GANTI.items():
            kf, _ = blok_kf(css, lama)
            atur = re.search(r'\.%s\{animation:([^}\}]*)\}' % lama, css)
            if not kf or not atur:
                continue
            ekstra.append(kf.replace('@keyframes %s{' % lama, '@keyframes %s{' % baru, 1))
            spe = atur.group(1).strip().split()
            spe[0] = baru
            ekstra.append('.%s{animation:%s}' % (baru, ' '.join(spe)))
        if ekstra:
            # kelas baru harus ikut dinonaktifkan pada prefers-reduced-motion
            css = css.replace('.glow,.glow2,.glow3{transform-box',
                              '.glow,.glow2,.glow3,.glowL,.glowL2,.glowL3{transform-box', 1)
            css = re.sub(r'([^{}\n]*\.bloom[^{}\n]*)\{animation:none',
                         lambda m: (m.group(1) if '.glowL' in m.group(1)
                                    else m.group(1) + ',.glowL,.glowL2,.glowL3')
                         + '{animation:none', css, count=1)
            css = css.rstrip() + '\n' + '\n'.join(ekstra) + '\n'
            gaya.text = css
            for el in r.iter(NS + 'circle'):
                cs = (el.get('class') or '').split()
                try:
                    besar = float(el.get('r') or 0) >= 28
                except ValueError:
                    besar = False
                if not besar:
                    continue
                for i, c in enumerate(cs):
                    if c in GANTI:
                        cs[i] = GANTI[c]
                        el.set('class', ' '.join(cs))
                        break
            lama_baru = [
                ('  52%{transform:translate(0,0)}\n  76%{transform:translate(-4px,3px)}\n'
                 '  88%{transform:translate(-4px,3px)}',
                 '  88%{transform:translate(0,0)}\n  91.64%{transform:translate(-4px,3px)}\n'
                 '  94.16%{transform:translate(-4px,3px)}'),
            ]
            gaya2 = next((s for s in r.iter(NS + 'style') if s.text), None)
            if gaya2 is not None:
                isi = gaya2.text
                for lama, baru in lama_baru:
                    if lama in isi:
                        isi = isi.replace(lama, baru, 1)
                gaya2.text = isi
    items = daun(r)
    bawah = max(b[3] for tag, cs, txt, b, el in items)
    tinggi(r, round(bawah + M, 1))


# ── arsitektur ────────────────────────────────────────────────────────────
def arch(r):
    """Baris pil di kaki dirata jarak: tiga pil sama lebar dengan selisih sama.
    Kapsul teknologi di tiap kartu diisi ulang (lihat catatan di bawah) dan
    daftar ekspor diringkas supaya tidak menyentuh kapsulnya; format lengkap
    tetap dirinci pada lembar formats."""
    isi_teks(r, {
        'XLSX · SVG · PDF': 'XLSX·SVG·PDF',
    })
    pil = sorted([el for el in r.iter(NS + 'rect') if (el.get('class') or '').startswith('chip')
                  and el.get('y') and abs(float(el.get('y')) - 424) < 3],
                 key=lambda e: float(e.get('x')))
    if len(pil) == 3:
        lebar = min(float(e.get('width')) for e in pil)
        x = M
        selisih = (440 - 2 * M - 3 * lebar) / 2.0
        for el in pil:
            lama = float(el.get('x'))
            geser(el, x - lama)
            for sib in r.iter(NS + 'circle'):
                if sib.get('cx') and sib.get('cy') and abs(float(sib.get('cy')) - 436) < 5 \
                        and float(sib.get('cx')) < lama + lebar + 2 \
                        and float(sib.get('cx')) >= lama - 2:
                    geser(sib, x - lama)
                    break
            for sib in r.iter(NS + 'text'):
                if sib.get('x') and sib.get('y') and abs(float(sib.get('y')) - 436) < 6 \
                        and float(sib.get('x')) >= lama - 2 and float(sib.get('x')) <= lama + lebar + 2:
                    geser(sib, x - lama)
            x += lebar + selisih
    # kapsul teknologi di kanan tiap kartu lapisan sempat ditinggalkan labelnya
    # (label pendek tertarik ke baris ketiga subjudul) sehingga kapsulnya tampil
    # kosong. Label pendek dipulanglan ke kapsul pada kartu yang sama, lalu
    # semua baris teks rata-kiri disamakan tepi kirinya dengan judul kartu.
    for _ in range(3):
        items = daun(r)
        waduh = []
        for tag, cs, txt, b, el in items:
            if tag != 'rect' or not (cs and 'tag' in cs):
                continue
            if not (40 <= b[2] - b[0] <= 90) or not (12 <= b[3] - b[1] <= 28):
                continue
            isi = [1 for t2, c2, x2, b2, e2 in items if t2 == 'text' and x2.strip()
                   and b[0] - 2 <= b2[0] and b2[2] <= b[2] + 2
                   and b[1] - 2 <= b2[1] and b2[3] <= b[3] + 2]
            if not isi:
                waduh.append(b)
        if not waduh:
            break
        gerak = 0
        for cb in waduh:
            dalam = [k for t2, c2, x2, k, e2 in items
                     if t2 == 'rect' and 'bg' not in (c2 or []) and k[0] - 1 <= cb[0]
                     and cb[2] <= k[2] + 1 and k[1] - 1 <= cb[1] and cb[3] <= k[3] + 1
                     and k[2] - k[0] >= 140 and k[3] - k[1] >= 40]
            if not dalam:
                continue
            kb = min(dalam, key=lambda k: (k[2] - k[0]) * (k[3] - k[1]))
            calon = [(b2, e2) for t2, c2, x2, b2, e2 in items
                     if t2 == 'text' and x2.strip() and e2.get('text-anchor') == 'middle'
                     and b2[2] - b2[0] <= cb[2] - cb[0] - 4
                     and kb[0] <= b2[0] and b2[2] <= kb[2] and kb[1] - 1 <= b2[1]
                     and b2[3] <= kb[3] + 1
                     and not any(cc[0] - 2 <= b2[0] and b2[2] <= cc[2] + 2
                                 and cc[1] - 2 <= b2[1] and b2[3] <= cc[3] + 2 for cc in waduh)]
            if not calon:
                continue
            b2, e2 = max(calon, key=lambda g: g[0][3])
            e2.set('x', str(round((cb[0] + cb[2]) / 2)))
            geser(e2, 0, (cb[1] + cb[3]) / 2 - (b2[1] + b2[3]) / 2)
            gerak += 1
        if not gerak:
            break
    # subtitle dirata ke tepi kiri judul kartu; pemetaan teks ke kartu memakai
    # kartu terdalam supaya kartu induk tidak ikut menarik teks kartu anak
    kartu = [b for tag, cs, txt, b, el in daun(r)
             if tag == 'rect' and cs and 'box' in cs and b[2] - b[0] >= 60]

    def induk(b):
        dalam = [k for k in kartu if k[0] - 1 <= b[0] and b[2] <= k[2] + 1
                 and k[1] - 1 <= b[1] and b[3] <= k[3] + 1]
        return min(dalam, key=lambda k: (k[2] - k[0]) * (k[3] - k[1])) if dalam else None

    per_kartu = {}
    for tag, cs, txt, b, el in daun(r):
        if tag != 'text' or not txt.strip() or el.get('text-anchor') is not None:
            continue
        k = induk(b)
        if k:
            per_kartu.setdefault(k, []).append((b, el))
    for k, baris in per_kartu.items():
        judul = [b for b, e in baris if b[3] - b[1] >= 12]
        if not judul or len(baris) < 2:
            continue
        tepi = min(j[0] for j in judul)
        for b, e in baris:
            if b[3] - b[1] < 12 and abs(b[0] - tepi) > 0.6:
                geser(e, tepi - b[0])


# ── alur ──────────────────────────────────────────────────────────────────
def flow(r):
    """Pil keluaran: label ditegah pada pilnya (bukan pada x warisan), titik
    warna naik ke tepi atas pil supaya tidak memakan batin label, dan titik
    status yang mengambang di tengah kartu dipindah ke dasar kartu."""
    sel = sorted([el for el in r.iter(NS + 'rect')
                  if (el.get('class') or '').startswith('cell')
                  and el.get('width') and abs(float(el.get('width')) - 60) < 2],
                 key=lambda e: float(e.get('x')))
    for el in sel:
        cb = geo.el_bbox(el, (0, 0, 0, 1, 1))
        if not cb:
            continue
        for tag, cs, txt, b, lain in daun(r):
            if tag != 'text' or not txt.strip():
                continue
            if not (cb[0] <= b[0] and b[2] <= cb[2] + 2 and cb[1] <= b[1] and b[3] <= cb[3]):
                continue
            if lain.get('text-anchor') == 'middle':
                lama = float(lain.get('x'))
                geser(lain, (cb[0] + cb[2]) / 2 - lama)
        for sib in r.iter(NS + 'circle'):
            sb = geo.el_bbox(sib, (0, 0, 0, 1, 1))
            if sb and sb[2] - sb[0] <= 9 and geo.contains(cb, sb, 0.5):
                geser(sib, cb[0] + 8 - (sb[0] + sb[2]) / 2, cb[1] + 4 - (sb[1] + sb[3]) / 2)
                sib.set('cx', str(int(round((cb[0] + 8) / 4.0) * 4)))
                sib.set('cy', str(int(round((cb[1] + 4) / 4.0) * 4)))
    # cap angka pulang ke kapsulnya sendiri (satu kapsul satu angka), lalu
    # seluruh teks kartu diratakan ke tepi kanan kapsul supaya satu garis kiri
    for tag, cs, txt, b, el in daun(r):
        if tag != 'rect' or not (16 <= b[2] - b[0] <= 26) or not (16 <= b[3] - b[1] <= 26):
            continue
        angka = []
        for tag2, cs2, t2, b2, el2 in daun(r):
            if tag2 != 'text' or not t2.strip() or 'num' not in ' '.join(cs2 or []):
                continue
            if abs((b2[1] + b2[3]) / 2 - (b[1] + b[3]) / 2) > 14:
                continue
            if id(el2) in DIPAKAI:
                continue
            angka.append((abs((b2[0] + b2[2]) / 2 - (b[0] + b[2]) / 2), el2, b2))
        if not angka:
            continue
        _, el2, b2 = min(angka, key=lambda g: g[0])
        DIPAKAI.add(id(el2))
        el2.set('text-anchor', 'middle')
        el2.set('x', str(int(round((b[0] + b[2]) / 2))))
        geser(el2, 0, (b[1] + b[3]) / 2 - (b2[1] + b2[3]) / 2)
    for tag, cs, txt, b, el in daun(r):
        if tag != 'rect' or not (120 <= b[2] - b[0] <= 0.6 * 440) or not (50 <= b[3] - b[1] <= 140):
            continue
        kapsul = [bb for t2, c2, x2, bb, e2 in daun(r)
                  if t2 == 'rect' and bb[0] >= b[0] - 2 and bb[2] <= b[2] + 2
                  and bb[1] >= b[1] - 2 and bb[3] <= b[3] + 2
                  and 16 <= bb[2] - bb[0] <= 26 and 16 <= bb[3] - bb[1] <= 26]
        if not kapsul:
            continue
        tepi = max(bb[2] for bb in kapsul) + 12
        for t2, c2, x2, bb, e2 in daun(r):
            if t2 != 'text' or not x2.strip() or e2.get('text-anchor') in ('middle', 'end'):
                continue
            if not (b[1] - 2 <= bb[1] and bb[3] <= b[3] + 2):
                continue
            if not (b[0] - 2 <= bb[0] and bb[2] <= b[2] + 2):
                continue        # teks harus benar-benar duduk di kartu ini
            if abs(bb[0] - tepi) > 0.6 and bb[0] < b[2] - 24:
                geser(e2, tepi - bb[0])


    # penanda status yang mengambang di tengah kartu diturunkan ke dasar kartu
    for tag, cs, txt, b, el in daun(r):
        if tag in ('circle', 'path', 'ellipse') and 172 <= b[0] <= 182 and 168 <= b[1] <= 180 \
                and b[2] - b[0] <= 16 and b[3] - b[1] <= 24:
            geser(el, 0, -12)


# ── pemisah ───────────────────────────────────────────────────────────────
def divider(r):
    """Garis rambut duduk persis di kolom konten (20..420) dan di tengah
    tingginya; permata di titik tengah; kanvas cukup tinggi untuk napasnya."""
    for el in r.iter(NS + 'line'):
        el.set('x1', '20')
        el.set('y1', '24')
        el.set('x2', '420')
        el.set('y2', '24')
    induk = {c: o for o in r.iter() for c in o}
    for el in r.iter(NS + 'rect'):
        if (el.get('class') or '').strip() == 'bg':
            continue
        b = geo.el_bbox(el, (0, 0, 0, 1, 1))
        if b and b[2] - b[0] > 100:
            el.set('x', '20')
            el.set('y', '16')
            # pita kilau dipersempit: kanvas setinggi 48 membuat bidang geser
            # selebar kolom menyentuh 30% lembar tiap frame (batas 12%), jadi
            # kilau diringkas jadi garis tipis yang melintas, loopnya utuh
            ibu = induks.get(el) if (induks := induk).get(el) is not None else None
            kilau = ibu is not None and 'sheen' in (ibu.get('class') or '').split()
            el.set('width', '120' if kilau else '400')
            el.set('height', '16')
        elif b and b[2] - b[0] < 40:
            el.set('x', '212')
            el.set('y', '16')
    for el in r.iter(NS + 'path'):
        b = geo.el_bbox(el, (0, 0, 0, 1, 1))
        if b and b[2] - b[0] < 30 and b[3] - b[1] < 30:
            geser(el, 220 - (b[0] + b[2]) / 2, 24 - (b[1] + b[3]) / 2)
    tinggi(r, 48)


# ── tata letak & kepercayaan ──────────────────────────────────────────────
def layout(r):
    """Catatan kaki determinisme dipadatkan lalu diletakkan di bawah kartu
    terakhir (bukan di atas kartu), supaya tetap satu baris dan tidak memotong
    bidang mana pun."""
    isi_teks(r, {
        'satu seed u64 eksplisit, hasil identik pada mesin yang sama':
            'seed u64 eksplisit · hasil identik di mesin yang sama',
    })
    items = daun(r)
    kartu = [b for tag, cs, txt, b, el in items
             if tag == 'rect' and b[2] - b[0] >= 100 and b[3] - b[1] >= 40 and b[3] < 470]
    dasar = max([b[3] for b in kartu] + [0])
    for tag, cs, txt, b, el in daun(r):
        if tag == 'text' and txt.startswith('seed u64 eksplisit'):
            el.set('x', '220')
            el.set('text-anchor', 'middle')
            el.set('font-size', '9')
            lama = geo.el_bbox(el, (0, 0, 0, 1, 1)) or b
            geser(el, 0, dasar + 18 - lama[1])
            break
    # jendela kanan: glifnya ditulis berpusat di sumbu x=212 (di atas seam)
    # sehingga gambar kecilnya menindih kartu kiri. Glif + pil perangkat satu
    # grup dipindah ke pusat kartu kanannya sendiri supaya tiap kartu membawa
    # gambarnya sendiri, sesuai alt text README. Pemindahan memakai pembungkus
    # <g transform>: kunci animasi memakai transform, sehingga menumpangkan
    # translate pada elemen beranimasi akan ditimpa kembali oleh keyframenya.
    for g in list(r.iter(NS + 'g')):
        if 'rise' not in (g.get('class') or '').split():
            continue
        kotak = [el for el in g.findall(NS + 'rect')
                 if 'box' in (el.get('class') or '').split()]
        if len(kotak) != 1:
            continue
        cb = geo.el_bbox(kotak[0], (0, 0, 0, 1, 1))
        if not cb or cb[0] < 200:
            continue
        anak = list(g)
        pindah = [el for el in anak if el is not kotak[0] and el.tag != NS + 'text']
        glif = [b for tag, cs, txt, b, el in daun(g) if tag in ('circle', 'ellipse', 'path')]
        if not glif or not pindah:
            continue
        jarak = (cb[0] + cb[2]) / 2 - (min(b[0] for b in glif) + max(b[2] for b in glif)) / 2
        if abs(jarak) < 20:
            continue
        geser_x = round(jarak / 4.0) * 4
        # pembungkus tanpa kelas: guard menuntut tiap kelas markup punya aturan
        # CSS, dan pembungkus ini hanya memikul transform statis
        bung = ET.Element(NS + 'g', {'transform': 'translate(%d 0)' % geser_x})
        g.insert(anak.index(pindah[0]), bung)
        for el in pindah:
            g.remove(el)
            bung.append(el)
        # pil perangkat yang ikut pindah harus mendarat di bawah glifnya, sama
        # seperti di kartu kiri, supaya tidak meninggalkan kapsul kosong
        glif2 = [b2 for tag, cs, txt, b2, el in daun(bung) if tag in ('circle', 'ellipse', 'path')]
        if glif2:
            tengah = (min(b2[0] for b2 in glif2) + max(b2[2] for b2 in glif2)) / 2
            for el in list(bung):
                if el.tag != NS + 'rect' or el.get('x') is None:
                    continue
                leb = float(el.get('width') or 0)
                if leb > 60:
                    continue
                # bbox di dalam <g transform> dibaca geo tanpa mewarisi matriks
                # induk, jadi posisi pil dihitung dari atribut + geseran bungkus
                perlu = round((tengah - (float(el.get('x')) + geser_x + leb / 2)) / 4.0) * 4
                if abs(perlu) > 1:
                    geser(el, perlu, 0)
    # sisa jembatan lama: satu simpul lepas plus segmen garisnya masih menunjuk
    # ke bintang yang sudah pindah, jadi dipangkas (keduanya dicocokkan per
    # identitas, bukan per wilayah, supaya aman dari jilid ulang)
    for el in list(r.iter(NS + 'path')):
        d = (el.get('d') or '').replace(',', ' ')
        if 'edge' in (el.get('class') or '').split() and 'L 204 68' in d:
            el.getparent().remove(el) if hasattr(el, 'getparent') else BUANG.add(id(el))
    for el in list(r.iter(NS + 'circle')):
        if (el.get('class') or '').split() == ['g1'] and el.get('cx') == '168' and el.get('cy') == '76':
            BUANG.add(id(el))
    for parent in list(r.iter(NS + 'g')):
        for el in list(parent):
            if id(el) in BUANG:
                parent.remove(el)
    BUANG.clear()
    # kartu yang dasar dalamnya kurang lapang diperlebar, bukan teksnya digeser
    teks = [b for tag, cs, txt, b, el in daun(r) if tag == 'text' and txt.strip()]
    for el in r.iter(NS + 'rect'):
        cb = geo.el_bbox(el, (0, 0, 0, 1, 1))
        if not cb or cb[2] - cb[0] < 120 or cb[3] - cb[1] < 40:
            continue
        sempit = [b2 for b2 in teks if cb[0] - 1 <= b2[0] and b2[2] <= cb[2] + 1
                  and cb[1] - 1 <= b2[1] and b2[3] <= cb[3] + 1 and b2[3] > cb[3] - 8]
        if sempit:
            perlu = max(b2[3] for b2 in sempit) + 8 - cb[3]
            if 0 < perlu < 24:
                el.set('height', str(round((float(el.get('height')) + perlu) / 4.0 + 0.5) * 4))
    items = daun(r)
    atas = min(b[1] for tag, cs, txt, b, el in items if 'bg' not in cs)
    bawah = max(b[3] for tag, cs, txt, b, el in items if 'bg' not in cs)
    tinggi(r, round(bawah + atas, 1))


def trust(r):
    """Label pil privasi dipadatkan sampai muat di wadahnya; pil dirata ke grid
    4 dengan selisih sama; label tidak menutupi ikon centangnya."""
    isi_teks(r, {
        'tanpa entitas eksternal': 'tanpa entitas luar',
        'sel beracuan di-prefix': 'sel di-prefix',
        'label diganti Anonymizer': 'label → Anonymizer',
    })
    pil = sorted([el for el in r.iter(NS + 'rect')
                  if el.get('y') and abs(float(el.get('y')) - 400) < 4
                  and float(el.get('width') or 0) > 100],
                 key=lambda e: float(e.get('x')))
    if len(pil) == 3:
        leb = 128.0
        for i, el in enumerate(pil):
            lama = geo.el_bbox(el, (0, 0, 0, 1, 1))
            baru = M + i * (leb + 8)
            lama_w = float(el.get('width'))
            dx = baru - lama[0]
            dw = leb - lama_w
            el.set('x', str(round(baru)))
            el.set('width', str(round(leb)))
            for tag, cs, txt, b, lain in daun(r):
                if lain is el or b[1] < 396 or b[3] > 428:
                    continue
                if lama[0] - 3 <= b[0] and b[2] <= lama[2] + 3:
                    geser(lain, dx + (dw / 2 if lain.get('text-anchor') == 'middle' else 0))
    lewat_glif(r)


def longgar_pil(r, batin=7.0):
    """cap/pil yang labelnya tidak menyisakan batin tegak sebesar yang disyaratkan
    dilebarkan secara tegak; pusatnya dipertahankan supaya baris tidak bergeser"""
    items = daun(r)
    teks = [(b, el) for tag, cs, txt, b, el in items if tag == 'text' and txt.strip()]
    for el in r.iter(NS + 'rect'):
        cb = geo.el_bbox(el, (0, 0, 0, 1, 1))
        if not cb or not (12 <= cb[3] - cb[1] <= 44) or not (30 <= cb[2] - cb[0] <= 220):
            continue
        isi = [b for b, e2 in teks if cb[0] - 1 <= b[0] and b[2] <= cb[2] + 1
               and cb[1] - 6 <= b[1] and b[3] <= cb[3] + 6]
        if not isi:
            continue
        perlu = max(b[3] - b[1] for b in isi) + 2 * batin
        if perlu <= cb[3] - cb[1] + 0.4:
            continue
        tinggi_baru = int(-(-perlu // 4.0) * 4)
        tengah = (cb[1] + cb[3]) / 2.0
        el.set('y', str(int(round((tengah - tinggi_baru / 2.0) / 4.0) * 4)))
        el.set('height', str(tinggi_baru))


def tegak_cap(r):
    """label cap (kapsul kecil di sudut kartu) dikembalikan ke kapsulnya yang
    paling dekat: ditegah tegak-datardatar. Satu kapsul hanya menerima satu
    label supaya dua label tidak berpindah ke wadahnya yang sama."""
    kapsul = [b for tag, cs, txt, b, el in daun(r)
              if tag == 'rect' and cs and ('tag' in cs or 'chip' in cs or 'cell' in cs)
              and 30 <= b[2] - b[0] <= 220 and 12 <= b[3] - b[1] <= 44]
    rencana = []
    dipakai = set()
    for tag, cs, txt, b, el in daun(r):
        if tag != 'text' or not txt.strip() or not cs:
            continue
        if not ({'mono', 'dim', 'txt'} & set(cs)) or b[3] - b[1] > 16:
            continue
        calon = []
        for cb in kapsul:
            key = (cb[0], cb[1], cb[2], cb[3])
            if key in dipakai:
                continue
            if abs((b[1] + b[3]) / 2 - (cb[1] + cb[3]) / 2) > 10:
                continue
            if b[2] - b[0] > cb[2] - cb[0] - 4:
                continue
            jarak_x = max(cb[0] - b[2], b[0] - cb[2], 0.0)
            if jarak_x > 40:
                continue
            calon.append((abs((b[0] + b[2]) / 2 - (cb[0] + cb[2]) / 2), cb))
        if not calon:
            continue
        jrk, cb = min(calon, key=lambda g: g[0])
        if jrk > 44:
            continue
        if geo.contains(cb, b, 1.5):
            continue
        dipakai.add((cb[0], cb[1], cb[2], cb[3]))
        rencana.append((el, cb, b))
    for el, cb, b in rencana:
        el.set('text-anchor', 'middle')
        el.set('x', str(int(round((cb[0] + cb[2]) / 2))))
        geser(el, 0, (cb[1] + cb[3]) / 2 - (b[1] + b[3]) / 2)


def hindari_kapsul(r, jarak=4.0):
    """teks yang dipotong tepi atas kapsul (cap/label) di bawahnya dinaikkan
    sampai bersih; kapsulnya dibiarkan karena ia memang menempel dasar kartu"""
    for _ in range(3):
        ubah = False
        items = daun(r)
        kapsul = [b for tag, cs, txt, b, el in items if tag == 'rect' and cs and
                  ('tag' in cs or 'chip' in cs) and b[2] - b[0] <= 220]
        for tag, cs, txt, b, el in items:
            if tag != 'text' or not txt.strip() or b[3] - b[1] > 16:
                continue
            for cb in kapsul:
                if b[2] <= cb[0] or cb[2] <= b[0]:
                    continue
                if not (cb[1] < b[3] - 0.6 and b[1] < cb[1]):
                    continue
                naik = b[3] - (cb[1] - jarak)
                kartu = [k for k2, c2, x2, k, e2 in items
                         if k2 == 'rect' and k[0] - 1 <= b[0] and b[2] <= k[2] + 1
                         and k[1] - 1 <= b[1] - naik and b[3] - naik <= k[3] + 1
                         and k[3] - k[1] >= 40]
                if not kartu:
                    continue
                geser(el, 0, -naik)
                ubah = True
                break
        if not ubah:
            break


PILIH = {'hero': hero, 'arch': arch, 'flow': flow, 'divider': divider,
         'layout': layout, 'trust': trust}


def main():
    DIPAKAI.clear()
    names = [a for a in sys.argv[1:] if not a.startswith('--')] or sorted(PILIH)
    for n in names:
        jalan = PILIH.get(n)
        if not jalan:
            continue
        path = ASSETS / ('%s-dark.svg' % n)
        root = ET.fromstring(path.read_text(encoding='utf-8'))
        jalan(root)
        tegak_cap(root)
        longgar_pil(root)
        tengah_pil(root)
        hindari_kapsul(root)
        tegak_cap(root)
        kunci_teks(root)
        path.write_text('<?xml version="1.0" encoding="UTF-8"?>\n'
                        + ET.tostring(root, encoding='unicode') + '\n', encoding='utf-8')
        ET.parse(path)
        print('%-9s dioles' % n)
    return 0


if __name__ == '__main__':
    sys.exit(main())
