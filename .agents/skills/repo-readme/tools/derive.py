"""Turunkan berkas terang dari berkas gelap lalu buktikan paritas + roundtrip."""
import re, sys
from pathlib import Path

A = Path(__file__).resolve().parents[4] / ".github" / "assets"

# keputusan pemilik 2027-01-01: palet pastel lembut untuk mode gelap.
# mode terang memakai nada tengah dari keluarga hue yang sama supaya tetap terbaca
# di atas kertas terang (pastel murni hanya 1,2-1,7 terhadap #F5F7FB).
MAP = {
    "#20242C": "#F5F7FB",  # latar
    "#2C333E": "#E9EDF5",  # panel
    "#E9ECF3": "#363D4B",  # teks
    "#7A8492": "#7A8492",  # teks kabur, netral
    "#A9CBEB": "#3F6B99",  # cluster biru  -> biru lunak
    "#7FC6B2": "#3F8C79",  # cluster mint  -> hijau lunak
    "#A99BD0": "#7B6BA6",  # cluster lilac -> ungu lunak
    "#F0B87C": "#A9762F",  # cluster aprikot -> oker lunak
    "#EC9A90": "#C9736A",  # aksen mawar
    "#B3DE69": "#5E8C2E",  # cluster lime   -> hijau daun lunak
    "#9BD5E8": "#2E7F9E",  # cluster sky    -> biru langit lunak
    "#F4B6D2": "#A8557F",  # cluster pink   -> mawar tua lunak
}
INV = {v: k for k, v in MAP.items()}
assert len(INV) == len(MAP), "peta terang tidak invertibel"


def to_light(text):
    return re.sub(r"#[0-9A-Fa-f]{6}", lambda m: MAP.get(m.group(0).upper(), m.group(0)), text)


def to_dark(text):
    return re.sub(r"#[0-9A-Fa-f]{6}", lambda m: INV.get(m.group(0).upper(), m.group(0)), text)


def sig(text):
    """Sidik jari struktur: kelas, keyframe, referensi, dan bentuk."""
    return {
        "keyframes": sorted(re.findall(r"@keyframes\s+([\w-]+)", text)),
        "classes": sorted(set(re.findall(r"\.([A-Za-z][\w-]*)\s*\{", text))),
        "used": sorted(set(re.findall(r'class="([^"]+)"', text))),
        "refs": sorted(set(re.findall(r"url\(#([\w-]+)\)", text))),
        "ids": sorted(set(re.findall(r'\bid="([^"]+)"', text))),
        "tags": sorted(re.findall(r"<([a-zA-Z][\w-]*)[\s/>]", text)),
        "delays": sorted(re.findall(r"animation-delay:([\w.]+)s", text)),
    }


fail = 0
for name in sorted(f.name[: -len("-dark.svg")] for f in A.glob("*-dark.svg")):
    dark = (A / f"{name}-dark.svg").read_text(encoding="utf-8")
    light = to_light(dark)
    (A / f"{name}-light.svg").write_text(light, encoding="utf-8")
    back = to_dark(light)
    sd, sl = sig(dark), sig(light)
    parity = sd == sl
    roundtrip = back == dark
    hues = sorted(set(re.findall(r"#[0-9A-Fa-f]{6}", light)))
    unmapped = [h for h in set(re.findall(r"#[0-9A-Fa-f]{6}", dark)) if h.upper() not in MAP and h not in MAP]
    ok = parity and roundtrip and not unmapped
    fail += 0 if ok else 1
    print("%-8s paritas=%s roundtrip=%s hue=%d %s%s" % (
        name, parity, roundtrip, len(set(re.findall(r"#[0-9A-Fa-f]{6}", dark))),
        "" if ok else " <-- MASALAH",
        (" unmapped:" + str(unmapped)) if unmapped else ""))
    if not parity:
        for k in sd:
            if sd[k] != sl[k]:
                print("   beda", k, sd[k], sl[k])
print("OK" if not fail else "GAGAL %d" % fail)
sys.exit(1 if fail else 0)
