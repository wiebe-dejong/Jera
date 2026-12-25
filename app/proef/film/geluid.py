"""Maakt het geluid van de film, helemaal uit sinussen en ruis: een zachte grond van akkoorden met
losse tonen, en een geluid bij wat er gebeurt. Gebruik: geluid.py <map met ochtend/ en terug/> <uit.wav>"""
import sys, wave
import numpy as np

from opname import verloop
from regie import *

SR = 48000
N = round(DUUR * SR)
rng = np.random.default_rng(7)
mix = np.zeros((N + SR * 6, 2))


def toon(noot):
    return 440 * 2 ** ((noot - 69) / 12)


def leg(t, klank, sterkte, plek=0.0):
    """Legt een klank neer op tijd `t`; `plek` is links (-1) tot rechts (1)."""
    n = round(t * SR)
    hoek = (plek + 1) * np.pi / 4
    mix[n : n + len(klank)] += klank[: len(mix) - n, None] * [np.cos(hoek), np.sin(hoek)] * sterkte


def ruis(duur, laag, hoog):
    """Ruis tussen twee frequenties."""
    n = round(duur * SR)
    f = np.fft.rfft(rng.normal(size=n))
    hz = np.fft.rfftfreq(n, 1 / SR)
    f *= np.exp(-((np.log2(np.maximum(hz, 1)) - np.log2((laag * hoog) ** 0.5)) / np.log2(hoog / laag) * 2) ** 2)
    r = np.fft.irfft(f, n)
    return r / np.abs(r).max()


def tijd(duur):
    return np.arange(round(duur * SR)) / SR


def tok(noot, duur=0.9):
    """Een zachte aangeslagen toon."""
    t = tijd(duur)
    f = toon(noot)
    return (np.sin(2 * np.pi * f * t) * np.exp(-t * 6) + 0.25 * np.sin(2 * np.pi * 4 * f * t) * np.exp(-t * 26)) * np.minimum(t / 0.004, 1)


def bel(noot, duur=1.6):
    t = tijd(duur)
    f = toon(noot)
    delen = ((1, 1, 3.2), (2.0, 0.35, 5), (3.01, 0.16, 8))
    return sum(a * np.sin(2 * np.pi * f * m * t) * np.exp(-t * d) for m, a, d in delen) * np.minimum(t / 0.003, 1)


def klik():
    t = tijd(0.06)
    return ruis(0.06, 1500, 5000) * np.exp(-t * 130) + 0.5 * np.sin(2 * np.pi * 900 * t) * np.exp(-t * 110)


def toets():
    t = tijd(0.12)
    return 0.8 * ruis(0.12, 500, 2600) * np.exp(-t * 60) + np.sin(2 * np.pi * 170 * t) * np.exp(-t * 42)


def zucht(duur, omhoog):
    """Een venster dat schuift."""
    t = np.linspace(0, 1, round(duur * SR))
    laag, hoog = ruis(duur, 180, 700), ruis(duur, 600, 2200)
    d = t if omhoog else 1 - t
    return (laag * (1 - d) + 0.7 * hoog * d) * np.sin(np.pi * t) ** 1.6


# De grond: vier akkoorden, twee keer.
AKKOORDEN = [(38, 57, 61, 64, 66), (35, 54, 57, 62, 66), (43, 55, 59, 62, 66), (45, 52, 59, 62, 64)]
MAAT = DUUR / 8 - 0.35
for n in range(8):
    akkoord = AKKOORDEN[n % 4] if n < 7 else AKKOORDEN[0]
    begin, duur = n * MAAT, MAAT + 2.4 if n < 7 else DUUR - 7 * MAAT + 0.5
    t = tijd(duur)
    vorm = np.minimum(t / 1.8, 1) * np.minimum((duur - t) / 2.2, 1)
    vorm = np.sin(np.clip(vorm, 0, 1) * np.pi / 2) ** 2
    for k, noot in enumerate(akkoord):
        for zij, ontstemd in ((-0.6, -0.04), (0.6, 0.04)):
            f = toon(noot + ontstemd)
            fase = rng.uniform(0, 6.28)
            klank = np.sin(2 * np.pi * f * t + fase) + 0.22 * np.sin(4 * np.pi * f * t) + 0.07 * np.sin(6 * np.pi * f * t)
            klank *= 1 + 0.18 * np.sin(2 * np.pi * (0.11 + 0.03 * k) * t + fase)
            leg(begin, klank * vorm, 0.05 if k == 0 else 0.026, zij)
    # Losse tonen uit hetzelfde akkoord, om de halve tel.
    tel = MAAT / 16
    for stap in (0, 3, 6, 8, 11, 14):
        if n * MAAT + stap * tel < SLOT + 2:
            noot = akkoord[1 + (stap * 2 + n) % 4] + 12
            leg(n * MAAT + stap * tel, tok(noot), 0.030 if stap % 8 else 0.042, (-0.35, 0.35)[stap % 2])

# Wat er gebeurt.
for van, tot, naam, begin in CLIPS:
    for t, stap in verloop(f"{sys.argv[1]}/{naam}")[1]:
        if begin <= t < begin + tot - van and stap in ("neer", "op"):
            leg(van + t - begin, klik(), 0.11 if stap == "neer" else 0.05, 0.1)
leg(MELDING_KLIK, klik(), 0.11, 0.3)
for _, druk, *_ in TOETSEN:
    leg(druk, toets(), 0.20)
leg(WEG[0], zucht(0.8, False), 0.10)
leg(MELDING[0] + 0.1, bel(81), 0.075, 0.45)
leg(MELDING[0] + 0.26, bel(86), 0.085, 0.45)
leg(TERUG[0], zucht(0.8, True), 0.10)
leg(12.1, bel(78), 0.035)
leg(32.45, bel(74), 0.045, 0.3)
leg(32.6, bel(81), 0.045, 0.3)
leg(STOP, zucht(0.45, False), 0.08)
leg(START, zucht(0.5, True), 0.09)
for k, noot in enumerate((62, 69, 74, 78)):
    leg(SLOT + 0.25 + 0.11 * k, bel(noot, 3.5), 0.05, -0.3 + 0.2 * k)

# Een kleine ruimte eromheen, en zacht uit.
nagalm = np.stack([ruis(1.8, 300, 4000) * np.exp(-tijd(1.8) * 3.2) for _ in (0, 1)], 1)
nagalm /= np.sqrt((nagalm ** 2).sum(0))
M = len(mix) + len(nagalm)
nat = np.fft.irfft(np.fft.rfft(mix, M, axis=0) * np.fft.rfft(nagalm, M, axis=0), M, axis=0)[: len(mix)]
uit = (mix + 0.28 * nat)[:N]
t = np.arange(N) / SR
uit *= (np.minimum(t / 0.4, 1) * np.clip((DUUR - t) / 2.2, 0, 1))[:, None]
uit = np.tanh(uit * (0.5 / np.abs(uit).max()) * 1.2)
with wave.open(sys.argv[2], "wb") as f:
    f.setnchannels(2)
    f.setsampwidth(2)
    f.setframerate(SR)
    f.writeframes((uit * 32767).astype("<i2").tobytes())
