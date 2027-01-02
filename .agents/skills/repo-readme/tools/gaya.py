#!/usr/bin/env python3
"""gaya.py — penghitung register cakapan di README dan salinan SVG.

Fase 14 mengukur register, fase 15 mengukur dialek. Pemilik produk menolak
hasil v3.4 dengan "ga ada medan-medan nya kau buat, malah kek macam promosi":
slang Jakarta yang ditaburkan ke kalimat Indonesia memang terbaca longor,
tetap belum terbaca Medan. Alat ini menghitung penanda dialek Melayu Medan
(ko, gada, reti, cak lah, dah, belom, kek, ni/tu, mari, kalok, jan), menandai
blok prosa yang tidak membawa satu pun penanda dialek, dan mencari sisa tata
bahasa tulis. Supaya perubahan suara bisa dibuktikan, bukan dirasakan sendiri.

Skor = penanda cakapan / (penanda cakapan + penanda tulis). Target >= 0.60 di
zona suara. Zona tajam (blok kode, tabel, baris legal) tidak dinilai.

Pakai:  python3 .agents/skills/repo-readme/tools/gaya.py [--svg] [--json]
"""
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[4]
README = ROOT / "README.md"
ASSETS = ROOT / ".github/assets"

TULIS = [
    "tidak", "tak hanya", "hanya", "sangat", "jika", "akan", "agar", "melalui",
    "menyebabkan", "terdapat", "yakni", "yaitu", "serta", "namuan", "namun",
    "sehingga", "selain itu", "dengan demikian", "perlu diingat", "di antaranya",
    "apabila", "bahwa", "telah", "hal tersebut", "berfungsi sebagai",
    "juga", "belum", "masih", "sudah", "justru", "seluruh", "karena", "akan",
    "merupakan", "dapat", "selanjutnya", "secara umum", "pada dasarnya",
]
CAKAP = [
    # penanda khas Melayu Medan (v3.5) — bukan slang Jakarta
    "ko", "gada", "tak ado", "ado", "reti", "cak", "dah", "belom", "kek", "ni",
    "tu", "mari", "kalok", "kali", "pun", "lah", "jan", "bujang", "bang", "weh",
    "bah", "palak", "capang", "pening", "gerah", "kaco", "sepele", "kelewat",
    "sikat", "makannya", "tengok", "naruh", "nulis", "dibaca", "gampang",
    "cepet", "bareng", "longor", "enceng", "lamban", "suka ati", "tak", "aja",
    # slang umum masih dihitung, tapi tidak lagi jadi bukti dialek
    "gak", "bikin", "cuma", "doang", "soalnya", "biar", "buat", "udah",
]
PARTIKEL = ["lah", "pun", "kali", "kalok", "kek", "dah", "aja", "cuma", "doang",
            "makannya", "soalnya", "biar", "bareng", "bang", "kelen", "bah", "weh"]
LEGAL = ["LICENSE", "Apache", "MPL", "NOTICE", "clean-room", "redistribusi",
         "Natural Earth", "i18n-iso-countries", "world-atlas", "pihak ketiga",
         "UniFFI 0.32", "dibekukan pada tag"]


def prose_readme(teks):
    """Baris prosa zona suara: di luar fenced code, di luar tabel, tanpa kode inline."""
    baris, dlm = [], False
    for l in teks.split("\n"):
        if l.strip().startswith("```"):
            dlm = not dlm
            continue
        if dlm:
            continue
        if not l.strip():
            baris.append("")
            continue
        s = l.strip()
        if s.startswith(("<", "|", "![", "#", "> [")) or s.strip("- ") == "" or "alt=" in s:
            continue
        if "details>" in s or "summary>" in s:
            continue
        for k in LEGAL:
            if k in l:
                break
        else:
            baris.append(l)
    return baris


def bersih(l):
    l = re.sub(r"`[^`\n]*`", " ", l)
    l = re.sub(r"https?://\S+", " ", l)
    l = re.sub(r"\[[^\]]*\]", "x", l)
    l = re.sub(r"<[^>]+>", " ", l)
    return l


def hitung(lines):
    gab = "\n".join(bersih(l) for l in lines)
    t = {w: len(re.findall(r"(?<![\w-])" + re.escape(w) + r"(?![\w-])", gab, re.I))
         for w in TULIS}
    c = {w: len(re.findall(r"(?<![\w-])" + re.escape(w) + r"(?![\w-])", gab, re.I))
         for w in CAKAP}
    return {k: v for k, v in t.items() if v}, {k: v for k, v in c.items() if v}


def paragraf(lines):
    """Blok paragraf seperti ditulis: dipisah baris kosong, boleh list bulleted."""
    out, cur = [], []
    for l in lines:
        if l.strip():
            cur.append(l)
        elif cur:
            out.append(cur)
            cur = []
    if cur:
        out.append(cur)
    return [b for b in out if any(not x.strip().startswith("- ") for x in b)]


def cek(baris):
    tulis, cakap = hitung(baris)
    nt, nc = sum(tulis.values()), sum(cakap.values())
    skor = nc / (nc + nt) if (nc + nt) else 1.0
    temuan = [f"register tulis: {k} x{v}" for k, v in sorted(tulis.items())]

    for i, pg in enumerate(paragraf(baris), 1):
        gab = " ".join(bersih(l).lower() for l in pg)
        seen = {}
        for w in PARTIKEL:
            n = len(re.findall(r"(?<![\w-])" + w + r"(?![\w-])", gab))
            if n:
                seen[w] = n
        ganda = [f"{w} x{n}" for w, n in seen.items() if n > 1]
        if ganda:
            temuan.append(f"paragraf {i}: partikel diulang dalam satu blok ({', '.join(ganda)})")
        kalimat = [s for s in re.split(r"(?<=[.!?]) ", " ".join(bersih(l) for l in pg))
                   if len(s.split()) > 1]
        if len(kalimat) >= 3:
            panjang = [len(s.split()) for s in kalimat]
            if max(panjang) - min(panjang) < 6:
                temuan.append(f"paragraf {i}: panjang kalimat seragam {panjang}")

    bullets, cur = [], []
    for l in baris:
        if l.strip().startswith("- "):
            cur.append(l)
        else:
            if len(cur) >= 3:
                bullets.append(cur)
            cur = []
    if len(cur) >= 3:
        bullets.append(cur)
    for bl in bullets:
        pola = [len(re.split(r"(?<=[.!?]) ", bersih(b).strip())) > 1 for b in bl]
        if len(set(pola)) == 1 and all(pola is False for p in pola) is False and len(bl) >= 3 \
                and len({len(b.split()) for b in bl}) <= 2:
            temuan.append("bullet berseragam: panjang butir nyaris sama, rombak")

    MEDAN = ["ko", "gada", "tak ado", "ado", "reti", "cak", "dah", "belom",
             "kek", "ni", "tu", "mari", "kalok", "jan", "bujang", "palak",
             "capang", "suka ati", "longor", "pun", "lah", "kali"]
    for i, pg in enumerate(paragraf(baris), 1):
        gab = " ".join(bersih(l).lower() for l in pg)
        if not any(re.search(r"(?<![\w-])" + w + r"(?![\w-])", gab) for w in MEDAN):
            temuan.append(f"blok {i}: gada penanda Medan, masih terasa tulis")

    return {"penanda_cakapan": cakap, "penanda_tulis": tulis,
            "skor_register": round(skor, 3), "temuan": temuan}


def svg_copy():
    out = []
    import xml.etree.ElementTree as ET
    for f in sorted(ASSETS.glob("*-dark.svg")):
        root = ET.parse(f).getroot()
        for el in root.iter():
            tag = el.tag.split("}")[-1]
            if tag == "text":
                s = "".join(el.itertext()).strip()
                if len(s.split()) >= 4:
                    out.append(s)
    return out


def main():
    json_out = "--json" in sys.argv
    hasil = {"readme_zona_suara": cek(prose_readme(README.read_text(encoding="utf-8")))}
    if "--svg" in sys.argv:
        hasil["svg_label_panjang"] = cek(svg_copy())
    if json_out:
        print(json.dumps(hasil, indent=2, ensure_ascii=False))
        return 0
    r = hasil["readme_zona_suara"]
    print(f"skor register README : {r['skor_register']}  (cakapan {sum(r['penanda_cakapan'].values())}"
          f" / tulis {sum(r['penanda_tulis'].values())})")
    print(f"penanda cakapan     : {r['penanda_cakapan']}")
    if r["penanda_tulis"]:
        print(f"penanda tulis       : {r['penanda_tulis']}")
    print(f"temuan              : {len(r['temuan'])}")
    for t in r["temuan"]:
        print("  -", t)
    if "--svg" in sys.argv:
        s = hasil["svg_label_panjang"]
        print(f"\nlabel SVG: skor register {s['skor_register']}, temuan {len(s['temuan'])}")
        for t in s["temuan"]:
            print("  -", t)
    ambang = 0.60
    ok = r["skor_register"] >= ambang and not r["temuan"]
    print(f"\nTOTAL TEMUAN GAYA {len(r['temuan'])} | skor {r['skor_register']} "
          f"{'>= 0.60 OK' if r['skor_register'] >= ambang else '< 0.60 REGISTER TERLALU TULIS'}")
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
