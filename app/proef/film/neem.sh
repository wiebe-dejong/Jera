#!/bin/sh
# Neemt een draaiboek op in een proefomgeving van `thuis.py`, zonder Jera naar voren te halen.
# Gebruik: neem.sh <proefmap> <draaiboek> <lege map voor de beelden>     JERA_BIN is de build.
set -e
map="$(cd "$1" && pwd)"
mkdir "$3"
uit="$(cd "$3" && pwd)"
cp "$2" "$uit/draaiboek"
exec env -i HOME="$map/thuis" USER=sam SHELL=/bin/zsh TMPDIR="$map" PATH=/usr/bin:/bin:/usr/sbin:/sbin LANG=en_US.UTF-8 \
  JERA_GEGEVENS="$map/gegevens" JERA_START=1152x720 JERA_THEMA=donker JERA_SHOT="$uit/laatste.png" JERA_FILM="$uit" "$JERA_BIN"
