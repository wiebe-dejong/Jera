"""Tekent de film uit de opnames en geeft hem aan ffmpeg.
Gebruik: monteer.py <map met ochtend/ en terug/> <uit.mp4>     of met --beeld t [t ...] losse beelden."""
import json, math, multiprocessing, os, subprocess, sys
import numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageFont

from opname import Venster, verloop
from regie import *

app = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
with open(f"{app}/../stijl/design-system/tokens.json") as f:
    KLEUR = {t["name"]: t["value"]["dark"] for t in json.load(f)["color"]["tokens"]}
# De grond onder het venster: het groen van het app-icoon, donkerder naar de rand.
GROND, GROND_RAND = (0x24, 0x48, 0x35), (0x10, 0x20, 0x17)
RAND = (420, 280)  # Ruimte om het venster heen, in punten.
HOEK = 10
DUBBEL = 2  # De opname heeft twee pixels per punt.


def letter(maat, dikte="Regular"):
    return ImageFont.truetype(f"{app}/fonts/JetBrainsMono-{dikte}.ttf", maat)


def gladde(maat, teken):
    """Tekent vier keer zo groot en verkleint, voor gladde randen."""
    beeld = Image.new("RGBA", (maat[0] * 4, maat[1] * 4))
    teken(ImageDraw.Draw(beeld))
    return beeld.resize(maat, Image.LANCZOS)


def maak_grond(breed, hoog):
    y, x = np.mgrid[0:hoog, 0:breed].astype(np.float32)
    d = np.clip(np.hypot((x / breed - 0.5) * 1.25, y / hoog - 0.42) / 0.75, 0, 1)[..., None]
    ruis = np.random.default_rng(1).uniform(-0.5, 0.5, (hoog, breed, 1))
    return Image.fromarray(np.uint8(np.array(GROND) * (1 - d) + np.array(GROND_RAND) * d + ruis + 0.5))


class Laag:
    """Een venster met ronde hoeken, de drie knoppen van macOS, een rand en een schaduw."""

    def __init__(self, maat):
        self.maat = maat
        self.om = 80 * DUBBEL
        w, h = maat[0] * DUBBEL, maat[1] * DUBBEL
        self.masker = Image.new("L", (w * 2, h * 2))
        ImageDraw.Draw(self.masker).rounded_rectangle((0, 0, w * 2 - 1, h * 2 - 1), HOEK * DUBBEL * 2, fill=255)
        self.masker = self.masker.resize((w, h), Image.LANCZOS)
        schaduw = Image.new("L", (w + 2 * self.om, h + 2 * self.om))
        schaduw.paste(150, (self.om, self.om + 24, self.om + w, self.om + 24 + h))
        schaduw = schaduw.filter(ImageFilter.GaussianBlur(36))
        self.schaduw = Image.merge("RGBA", (*[Image.new("L", schaduw.size)] * 3, schaduw))
        self.rand = Image.new("RGBA", (w, h))
        ImageDraw.Draw(self.rand).rounded_rectangle((0, 0, w - 1, h - 1), HOEK * DUBBEL, outline=(255, 255, 255, 34), width=2)
        knoppen = gladde((70 * DUBBEL, 40 * DUBBEL), lambda d: [
            d.ellipse([(20 * n - 6) * 8, 14 * 8, (20 * n + 6) * 8, 26 * 8], fill=k) for n, k in ((1, "#ff5f57"), (2, "#febc2e"), (3, "#28c840"))])
        self.rand.alpha_composite(knoppen)

    def op(self, doel, beeld, x, y):
        """Zet het venster zelf neer, zonder schaduw. `x` en `y` in pixels van `doel`."""
        doel.paste(beeld, (x, y), self.masker)
        doel.paste(self.rand, (x, y), self.rand)

    def los(self, beeld):
        """Het venster met zijn schaduw als doorzichtig beeld, voor als het beweegt."""
        uit = self.schaduw.copy()
        venster = beeld.convert("RGBA")
        venster.putalpha(self.masker)
        venster.alpha_composite(self.rand)
        uit.alpha_composite(venster, (self.om, self.om))
        return uit


def maak_pijl():
    punten = [(0, 0), (0, 17), (4, 13.2), (6.7, 19.4), (9.6, 18.2), (6.9, 12.1), (12.4, 12.1)]
    s = 2.0
    pijl = Image.new("RGBA", (48 * 4, 60 * 4))
    ImageDraw.Draw(pijl).polygon([((x * s + 6) * 4, (y * s + 6) * 4) for x, y in punten], fill="black", outline="white", width=9)
    schaduw = Image.new("RGBA", pijl.size)
    schaduw.paste((0, 0, 0, 110), (0, 10), pijl.getchannel("A"))
    return Image.alpha_composite(schaduw.filter(ImageFilter.GaussianBlur(10)), pijl)


class Film:
    def __init__(self, map_):
        self.clips = [(van, tot, Venster(f"{map_}/{naam}/0.beelden"), *verloop(f"{map_}/{naam}"), begin) for van, tot, naam, begin in CLIPS]
        self.docs = Venster(f"{map_}/ochtend/1.beelden")
        W, H = [(VENSTER[n] + 2 * RAND[n]) * DUBBEL for n in (0, 1)]
        self.grond = maak_grond(W, H)
        self.laag = Laag(VENSTER)
        self.docmaat = tuple(n // DUBBEL for n in self.docs.plekken[0][6:])
        self.doclaag = Laag(self.docmaat)
        self.plek = (RAND[0] * DUBBEL, RAND[1] * DUBBEL)
        self.podium = self.grond.copy()
        self.podium.paste(self.laag.schaduw, (self.plek[0] - self.laag.om, self.plek[1] - self.laag.om), self.laag.schaduw)
        self.icoon = Image.open(f"{app}/iconen/dock.png").convert("RGBA")
        self.pijl = maak_pijl()
        self.teksten = {tekst: self.maak_tekst(tekst) for *_, tekst in TEKSTEN}
        self.andere = self.maak_andere()
        self.melding = self.maak_melding()
        self.slot = self.maak_slot()
        self.donker = Image.new("RGB", (BREED, 200), KLEUR["bg"])
        self.schaduw = Image.fromarray(np.uint8(250 * np.clip(np.linspace(0, 1.7, 200), 0, 1) ** 1.3)[:, None].repeat(BREED, 1))

    # Wat er los getekend is

    def maak_tekst(self, tekst):
        l = letter(34, "SemiBold")
        breed = int(l.getlength(tekst)) + 72
        vak = Image.new("RGBA", (breed, 68), KLEUR["bar"])
        d = ImageDraw.Draw(vak)
        d.rectangle((0, 0, breed - 1, 67), outline=KLEUR["line-strong"], width=2)
        d.rectangle((0, 0, 4, 67), fill=KLEUR["accent"])
        d.text((36, 34), tekst, font=l, fill=KLEUR["ink"], anchor="lm")
        return vak

    def maak_andere(self):
        """Een getekend venster van iets anders: alleen lijnen en vlakken, geen echte app."""
        W, H = 1320, 800
        def teken(d):
            k = lambda *p: [n * 4 for n in p]
            d.rectangle(k(0, 0, W - 1, H - 1), fill=(20, 38, 28, 255), outline=(70, 104, 84, 255), width=8)
            d.line(k(0, 64, W, 64), fill=(70, 104, 84, 255), width=8)
            for n in range(3):
                d.ellipse(k(24 + 30 * n, 24, 40 + 30 * n, 40), outline=(70, 104, 84, 255), width=8)
            d.rectangle(k(100, 130, 620, 162), fill=(52, 82, 65, 255))
            for n, b in enumerate((1010, 1080, 940, 1040, 620)):
                d.rectangle(k(100, 214 + 44 * n, 100 + b, 230 + 44 * n), fill=(38, 62, 49, 255))
            d.rectangle(k(100, 470, 620, 720), fill=(32, 54, 42, 255))
            d.rectangle(k(660, 470, 1180, 720), fill=(32, 54, 42, 255))
        return gladde((W, H), teken)

    def maak_melding(self):
        """De melding, nagetekend in de letter en kleuren van Jera."""
        W, H = 640, 136
        vak = Image.new("RGBA", (W, H), KLEUR["bar"])
        d = ImageDraw.Draw(vak)
        d.rectangle((0, 0, W - 1, H - 1), outline=KLEUR["line-strong"], width=2)
        vak.alpha_composite(self.icoon.resize((92, 92), Image.LANCZOS), (22, 22))
        d.text((138, 48), MELDING_TEKST[0], font=letter(31, "Bold"), fill=KLEUR["ink"], anchor="lm")
        d.text((138, 91), MELDING_TEKST[1], font=letter(29), fill=KLEUR["ink"], anchor="lm")
        d.text((W - 24, 48), "now", font=letter(24), fill=KLEUR["mute"], anchor="rm")
        return vak

    def maak_slot(self):
        beeld = maak_grond(BREED, HOOG).convert("RGBA")
        d = ImageDraw.Draw(beeld)
        beeld.alpha_composite(self.icoon.resize((220, 220), Image.LANCZOS), ((BREED - 220) // 2, 170))
        d.text((BREED // 2, 470), "Jera", font=letter(104, "Bold"), fill="#f4f5f0", anchor="mm")
        d.text((BREED // 2, 575), "All your Claude Code sessions in one Mac window.", font=letter(38), fill="#f4f5f0", anchor="mm")
        l = letter(29)
        breed = int(l.getlength("$ " + OPDRACHT)) + 80
        x = (BREED - breed) // 2
        d.rectangle((x, 680, x + breed, 772), fill=KLEUR["bg"], outline=KLEUR["line-strong"], width=2)
        d.text((x + 40, 726), "$ ", font=l, fill=KLEUR["mute"], anchor="lm")
        d.text((x + 40 + l.getlength("$ "), 726), OPDRACHT, font=l, fill=KLEUR["ink"], anchor="lm")
        d.text((BREED // 2, 850), "macOS on Apple silicon · open source, MIT", font=letter(28), fill="#a9b8ae", anchor="mm")
        return beeld.convert("RGB")

    # Een beeld

    def venster(self, clip, t):
        van, tot, opname, _, _, begin = self.clips[clip]
        return Image.fromarray(opname.op(begin + min(t, tot + OVERGANG) - van)[0])

    def beweging(self, t):
        """Hoe ver het venster weg is (0 tot 1), zijn vergroting en hoe dekkend het is."""
        if WEG[0] < t < TERUG[1]:
            return (zacht(t, *WEG) if t < TERUG[0] else 1 - zacht(t, *TERUG)), 1.0, 1.0
        if STOP < t < START + 0.3:
            d = zacht(t, STOP, STOP + 0.22) if t < START else 1 - zacht(t, START, START + 0.3)
            return 0.0, 1 - 0.05 * d, 1 - d
        return 0.0, 1.0, 1.0

    def tafereel(self, clip, t, cam):
        """De grond met de vensters erop, door de camera gezien."""
        weg, maat, dekking = self.beweging(t)
        bewogen = weg or maat != 1 or dekking != 1
        podium = (self.grond if bewogen else self.podium).copy()
        if bewogen:
            if weg < 1 and dekking > 0:
                laag = self.laag.los(self.venster(clip, t))
                if dekking < 1:
                    laag.putalpha(laag.getchannel("A").point(lambda a: int(a * dekking)))
                nieuw = (round(laag.width * maat), round(laag.height * maat))
                if maat != 1:
                    laag = laag.resize(nieuw, Image.BICUBIC)
                x = self.plek[0] - self.laag.om + (self.laag.schaduw.width - nieuw[0]) // 2
                y = self.plek[1] - self.laag.om + (self.laag.schaduw.height - nieuw[1]) // 2 + round(weg * 1000 * DUBBEL)
                podium.paste(laag, (x, y), laag)
        else:
            self.laag.op(podium, self.venster(clip, t), *self.plek)
        if DOCUMENTEN[0] <= t and clip == 3:
            x, y = [self.plek[n] + DOCUMENTEN[2][n] * DUBBEL for n in (0, 1)]
            beeld, _ = self.docs.op(1e9)
            laag = self.doclaag.los(Image.fromarray(beeld))
            d = zacht(t, DOCUMENTEN[0], DOCUMENTEN[0] + 0.25)
            if d < 1:
                laag.putalpha(laag.getchannel("A").point(lambda a: int(a * d)))
            podium.paste(laag, (x - self.doclaag.om, y - self.doclaag.om), laag)
        cx, cy, s = cam
        b, h = BREED / s / 2, HOOG / s / 2
        vak = [(cx - b + RAND[0]) * DUBBEL, (cy - h + RAND[1]) * DUBBEL, (cx + b + RAND[0]) * DUBBEL, (cy + h + RAND[1]) * DUBBEL]
        return podium.resize((BREED, HOOG), Image.LANCZOS if s < DUBBEL else Image.BICUBIC, box=vak)

    def muis_in(self, clip, t):
        """De plek van de muis in beeld, uit de opname."""
        van, _, _, muis, _, begin = self.clips[clip]
        nu = begin + t - van
        x, y = np.interp(nu, muis[:, 0], muis[:, 1]), np.interp(nu, muis[:, 0], muis[:, 2])
        cx, cy, s = camera(t)
        return (x - cx) * s + BREED / 2, (y - cy) * s + HOOG / 2

    def muis(self, t):
        """De plek van de muis en hoe dekkend hij is."""
        klik = (1800, 146)
        if t < TERUG[0]:
            d = zacht(t, 4.75, 5.75)
            return 1060 + (klik[0] - 1060) * d, 720 + (klik[1] - 720) * d, zacht(t, 4.5, 4.8)
        clip = max(n for n, c in enumerate(self.clips) if c[0] <= t)
        x, y = self.muis_in(clip, t)
        # Aan het begin van een clip komt de muis van waar hij in de vorige was.
        van = self.clips[clip][0]
        if clip < 5 and t < van + 0.8:
            vx, vy = klik if clip == 1 else self.muis_in(clip - 1, van - 1e-3)
            d = 1 - zacht(t, van, van + 0.8)
            x, y = x + (vx - x) * d, y + (vy - y) * d
        dekking = 1 - zacht(t, 38.9, 39.2) if clip == 3 else 0.0 if clip > 3 else 1.0
        return x, y, dekking

    def kliks(self):
        """Wanneer er in de film geklikt wordt."""
        uit = [MELDING_KLIK]
        for van, tot, _, _, stappen, begin in self.clips:
            uit += [van + tijd - begin for tijd, stap in stappen if stap == "neer" and begin <= tijd < begin + tot - van]
        return uit

    def beeld(self, t):
        if t >= SLOT + 0.4:
            return self.slot
        clip = max(n for n, c in enumerate(self.clips) if c[0] <= t)
        beeld = self.tafereel(clip, t, camera(t))
        van = self.clips[clip][0]
        if van in OVERGANGEN and t < van + OVERGANG:
            # De vorige clip loopt nog even door, met de camera waar die toen stond.
            beeld = Image.blend(self.tafereel(clip - 1, t, camera(van - 1e-6)), beeld, zacht(t, van, van + OVERGANG))
        if WEG[0] < t < TERUG[1]:
            d = zacht(t, WEG[0] + 0.25, WEG[1] + 0.1) * (1 - zacht(t, TERUG[0], TERUG[0] + 0.3))
            if d > 0:
                onder = beeld.copy()
                laag = self.andere
                onder.paste(laag, ((BREED - laag.width) // 2, 100), laag)
                # Het venster van Jera blijft erboven: waar dat ligt, komt de tekening er niet overheen.
                weg = self.beweging(t)[0]
                boven = round((weg * 1000 - HEEL[1]) * HEEL[2] + HOOG / 2)
                gemengd = Image.blend(beeld, onder, d)
                if boven < HOOG:
                    x0, x1 = [round((x - HEEL[0]) * HEEL[2] + BREED / 2) for x in (0, VENSTER[0])]
                    gemengd.paste(beeld.crop((x0, max(boven, 0), x1, HOOG)), (x0, max(boven, 0)))
                beeld = gemengd
            d = zacht(t, *MELDING) * (1 - zacht(t, MELDING_KLIK + 0.12, MELDING_KLIK + 0.4))
            if d > 0:
                x = round(BREED - (self.melding.width + 48) * d)
                beeld.paste(self.melding, (x, 48), self.melding)
        self.toetsen(beeld, t)
        # Dichtbij loopt het venster onder de tekst door: dan wordt het daar donker.
        d = min(max((camera(t)[2] - 1.35) / 0.15, 0), 1)
        if d > 0:
            beeld.paste(self.donker, (0, HOOG - self.schaduw.height), self.schaduw.point(lambda a: int(a * d)))
        for van, tot, tekst in TEKSTEN:
            d = zacht(t, van, van + 0.35) * (1 - zacht(t, tot - 0.25, tot))
            if d > 0:
                vak = self.teksten[tekst].copy()
                vak.putalpha(vak.getchannel("A").point(lambda a: int(a * d)))
                beeld.paste(vak, ((BREED - vak.width) // 2, round(988 + 14 * (1 - d))), vak)
        self.teken_muis(beeld, t)
        if t > SLOT:
            beeld = Image.blend(beeld, self.slot, zacht(t, SLOT, SLOT + 0.4))
        return beeld

    def toetsen(self, beeld, t):
        for van, druk, tot, naam, (x, y) in TOETSEN:
            d = zacht(t, van, van + 0.25) * (1 - zacht(t, tot - 0.25, tot))
            if d <= 0:
                continue
            in_ = druk <= t < druk + 0.16
            l = letter(40, "SemiBold")
            b = int(l.getlength(naam)) + 64
            vak = Image.new("RGBA", (b, 94))
            teken = ImageDraw.Draw(vak)
            diep = 6 if in_ else 0
            teken.rectangle((0, 8, b - 1, 93), fill=KLEUR["line-strong"])
            teken.rectangle((0, diep, b - 1, 83 + diep), fill=KLEUR["sel"], outline=KLEUR["accent"] if in_ else KLEUR["mute"], width=2)
            teken.text((b / 2, 42 + diep), naam, font=l, fill=KLEUR["ink"], anchor="mm")
            vak.putalpha(vak.getchannel("A").point(lambda a: int(a * d)))
            beeld.paste(vak, (x - b // 2, y - 47), vak)

    def teken_muis(self, beeld, t):
        x, y, dekking = self.muis(t)
        if dekking <= 0:
            return
        for klik in self.klik_tijden:
            d = (t - klik) / 0.45
            if 0 <= d < 1:
                r = 12 + 30 * (1 - (1 - d) ** 3)
                ring = gladde((100, 100), lambda teken: teken.ellipse([(50 - r) * 4, (50 - r) * 4, (50 + r) * 4, (50 + r) * 4], outline=(0xA8, 0xD5, 0xE5, int(255 * (1 - d))), width=14))
                beeld.paste(ring, (round(x) - 50, round(y) - 50), ring)
        # Op delen van een pixel, zodat de muis vloeiend beweegt.
        fx, fy = x - 6 - math.floor(x - 6), y - 6 - math.floor(y - 6)
        pijl = self.pijl.transform((50, 62), Image.AFFINE, (4, 0, -fx * 4, 0, 4, -fy * 4), Image.BICUBIC)
        if dekking < 1:
            pijl.putalpha(pijl.getchannel("A").point(lambda a: int(a * dekking)))
        beeld.paste(pijl, (math.floor(x - 6), math.floor(y - 6)), pijl)

    @property
    def klik_tijden(self):
        if not hasattr(self, "_kliks"):
            self._kliks = self.kliks()
        return self._kliks


def begin_werker(map_):
    global film
    film = Film(map_)


def werk(n):
    return film.beeld(n / TEMPO).tobytes()


if __name__ == "__main__":
    map_ = sys.argv[1]
    if sys.argv[2] == "--beeld":
        film = Film(map_)
        for t in sys.argv[3:]:
            film.beeld(float(t)).save(f"{map_}/beeld-{float(t):05.2f}.png")
        sys.exit()
    ffmpeg = subprocess.Popen(
        ["ffmpeg", "-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", f"{BREED}x{HOOG}", "-r", str(TEMPO), "-i", "-",
         "-vf", "scale=out_color_matrix=bt709:out_range=tv,format=yuv420p", "-c:v", "libx264", "-preset", "slow", "-crf", "16", "-threads", "4",
         "-colorspace", "bt709", "-color_primaries", "bt709", "-color_trc", "bt709", "-movflags", "+faststart", sys.argv[2]],
        stdin=subprocess.PIPE)
    with multiprocessing.get_context("spawn").Pool(3, begin_werker, (map_,)) as pool:
        for beeld in pool.imap(werk, range(round(DUUR * TEMPO)), chunksize=20):
            ffmpeg.stdin.write(beeld)
    ffmpeg.stdin.close()
    sys.exit(ffmpeg.wait())
