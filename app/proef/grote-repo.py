#!/usr/bin/env python3
"""Maakt een nagemaakte grote repo: grote-repo.py <map> [commits] [branches] [bestanden]

Een hoofdbranch met merges, branches die er overal van aftakken, waarvan de helft ook op de remote
staat, en een remote ernaast in <map>.git."""
import os, subprocess, sys

map_ = os.path.abspath(sys.argv[1])
commits, branches, bestanden = [int(n) for n in (sys.argv[2:] + ["20000", "200", "20000"][len(sys.argv) - 2:])]
subprocess.run(["git", "init", "-q", "-b", "main", map_], check=True)
git = subprocess.Popen(["git", "-C", map_, "fast-import", "--quiet"], stdin=subprocess.PIPE)
uit = git.stdin
merk = 0


def commit(ref, wat, nr, ouder=None, merge=None):
    global merk
    merk += 1
    wie = f"Sam Example <sam{nr % 9}@example.com> {1700000000 + nr * 900} +0000"
    tekst = f"{wat} {nr}".encode()
    uit.write(f"commit {ref}\nmark :{merk}\nauthor {wie}\ncommitter {wie}\ndata {len(tekst)}\n".encode() + tekst + b"\n")
    if ouder:
        uit.write(f"from :{ouder}\n".encode())
    if merge:
        uit.write(f"merge :{merge}\n".encode())
    return merk


def pad(n):
    return f"src/deel{n % 200:03}/bestand{n:05}.ts"


def schrijf(n, tekst):
    tekst = tekst.encode()
    uit.write(f"M 100644 inline {pad(n)}\ndata {len(tekst)}\n".encode() + tekst + b"\n")


hoofd = commit("refs/heads/main", "Begin", 0)
for n in range(bestanden):
    schrijf(n, f"export const waarde{n} = {n};\n")
eigen = 5
gewoon = commits - branches * eigen
elke = gewoon // branches
gedaan = 0
for nr in range(1, gewoon):
    hoofd = commit("refs/heads/main", "Change", nr, hoofd)
    schrijf(nr * 7 % bestanden, f"export const waarde = {nr};\n")
    if nr % elke == 0 and gedaan < branches:
        ref, top = f"refs/heads/feat/onderdeel-{gedaan}", hoofd
        for i in range(eigen):
            top = commit(ref, "Work", nr + i, top)
            schrijf((nr * 11 + i) % bestanden, f"export const werk = {nr + i};\n")
        if gedaan % 2:
            uit.write(f"reset refs/remotes/origin/feat/onderdeel-{gedaan}\nfrom :{top}\n\n".encode())
        # Een op de drie is gemerged.
        if gedaan % 3 == 0:
            hoofd = commit("refs/heads/main", "Merge", nr, hoofd, top)
        gedaan += 1
uit.write(f"reset refs/remotes/origin/main\nfrom :{hoofd}\n\n".encode())
uit.close()
if git.wait():
    sys.exit("fast-import mislukt")
subprocess.run(["git", "-C", map_, "checkout", "-q", "main", "--", "."], check=True)
subprocess.run(["git", "clone", "-q", "--bare", "--shared", map_, map_ + ".git"], check=True)
subprocess.run(["git", "-C", map_, "remote", "add", "origin", map_ + ".git"], check=True)
