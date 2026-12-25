"""De regie van de film: welke opname wanneer, waar de camera staat, en de tekst. Alle tijden zijn
seconden in de film. Plekken in het venster zijn punten van Jera, zoals in het draaiboek."""

DUUR = 57.6
TEMPO = 60
BREED, HOOG = 1920, 1080
VENSTER = (1152, 721)

# (begin, einde, opname, de tijd in de opname bij het begin)
CLIPS = [
    (0.0, 6.2, "ochtend", 9.0),
    (6.2, 23.2, "ochtend", 14.1),
    (23.2, 34.7, "ochtend", 33.05),
    (34.7, 45.0, "ochtend", 44.95),
    (45.0, 47.3, "ochtend", 56.6),
    (47.3, DUUR, "terug", 0.05),
]
# Zo lang loopt een clip over in de volgende. De andere wissels verbergt een beweging van het venster.
OVERGANG = 0.35
OVERGANGEN = (23.2, 34.7, 45.0)

# Het midden van het beeld en de vergroting.
HEEL = (576, 387.7, 1.3)
LIJST = (445, 245, 2.1)
CAMERA = [
    (0.0, 0.0, LIJST),
    (1.7, 3.0, HEEL),
    (7.3, 8.3, (468, 258, 2.0)),
    (12.9, 13.9, (520, 290, 1.75)),
    (17.0, 18.3, HEEL),
    (19.6, 20.8, (580, 351, 1.5)),
    (24.8, 25.8, (714, 240, 2.15)),
    (29.3, 30.2, (714, 527, 2.15)),
    (32.3, 33.2, (714, 240, 2.15)),
    (34.7, 34.7, (468, 258, 2.0)),
    (38.4, 39.4, (640, 385, 1.08)),
    (40.2, 41.4, (810, 173, 2.0)),
    (45.0, 45.0, HEEL),
    (48.4, 49.5, (520, 290, 1.75)),
]

TEKSTEN = [
    (0.3, 3.0, "Five Claude Code sessions. One window."),
    (3.5, 6.2, "Step away. Jera tells you when one waits."),
    (7.4, 12.7, "Answer, and it goes back to work."),
    (13.8, 17.0, "A check mark: this one just finished."),
    (17.6, 23.0, "Put two side by side."),
    (23.7, 28.1, "See every branch at a glance."),
    (28.7, 34.5, "Claude writes the message. You commit and push."),
    (35.0, 38.3, "Your files are right there."),
    (38.8, 44.8, "Read the plan without leaving Jera."),
    (45.3, 47.2, "Quit Jera."),
    (47.8, 51.3, "Open it again. Your sessions are back."),
]

# Het venster schuift weg als je iets anders gaat doen, en komt terug na de klik op de melding.
WEG = (3.2, 3.85)
MELDING = (4.1, 4.55)
MELDING_KLIK = 6.0
TERUG = (6.2, 6.85)
MELDING_TEKST = ("harbor-api", "waiting for permission")
# Documenten: vanaf wanneer, en waar het venster staat.
DOCUMENTEN = (38.45, 45.0, (330, -90))
STOP = 46.4
START = 47.3
SLOT = 51.6

TOETSEN = [(9.3, 9.9, 10.6, "enter", (1560, 560)), (45.6, 46.2, 46.9, "⌘ Q", (960, 850))]
OPDRACHT = "curl -fsSL https://github.com/wiebe-dejong/Jera/releases/latest/download/installeer.sh | sh"


def zacht(t, van, tot):
    """Van 0 naar 1 tussen twee tijden, rustig op gang en rustig tot stilstand."""
    if tot <= van:
        return float(t >= van)
    d = min(max((t - van) / (tot - van), 0.0), 1.0)
    return d * d * d * (d * (d * 6 - 15) + 10)


def camera(t):
    nu = CAMERA[0][2]
    for van, tot, doel in CAMERA[1:]:
        if t < van:
            break
        d = zacht(t, van, tot)
        # De maat verandert als factor, zodat inzoomen even snel oogt als uitzoomen.
        s = nu[2] * (doel[2] / nu[2]) ** d
        e = d if abs(doel[2] - nu[2]) < 1e-6 else (1 / nu[2] - 1 / s) / (1 / nu[2] - 1 / doel[2])
        nu = (nu[0] + (doel[0] - nu[0]) * e, nu[1] + (doel[1] - nu[1]) * e, s)
    return nu
