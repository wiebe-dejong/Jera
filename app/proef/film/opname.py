"""Leest een opname van `film` in `app/src/testhulp.rs`."""
import struct
import numpy as np


class Venster:
    """De beelden van een venster, op tijd. Vraag ze in oplopende volgorde."""

    def __init__(self, pad):
        self.pad = pad
        self.data = np.memmap(pad, dtype=np.uint8, mode="r")
        self.plekken = []
        n = 0
        while n + 32 <= len(self.data):
            tijd, x, y, w, h, W, H = struct.unpack("<d6I", self.data[n : n + 32].tobytes())
            if n + 32 + w * h * 4 > len(self.data):
                break
            self.plekken.append((tijd, n + 32, x, y, w, h, W, H))
            n += 32 + w * h * 4
        self.terug()

    def terug(self):
        self.volgende = 0
        self.beeld = None

    def op(self, tijd):
        """Het beeld dat op `tijd` te zien was, en of het veranderde sinds de vorige vraag."""
        nieuw = False
        if self.volgende and self.plekken[self.volgende - 1][0] > tijd:
            self.terug()
        while self.volgende < len(self.plekken) and self.plekken[self.volgende][0] <= tijd:
            _, n, x, y, w, h, W, H = self.plekken[self.volgende]
            if self.beeld is None or self.beeld.shape[:2] != (H, W):
                self.beeld = np.zeros((H, W, 3), np.uint8)
            self.beeld[y : y + h, x : x + w] = self.data[n : n + w * h * 4].reshape(h, w, 4)[..., :3]
            self.volgende += 1
            nieuw = True
        return self.beeld, nieuw


def verloop(map_):
    """De plek van de muis per tijd, en de stappen met hun tijd."""
    muis, stappen = [], []
    for regel in open(f"{map_}/verloop"):
        soort, tijd, rest = regel.rstrip("\n").split(" ", 2)
        if soort == "muis":
            muis.append((float(tijd), *map(float, rest.split())))
        else:
            stappen.append((float(tijd), rest))
    return np.array(muis), stappen
