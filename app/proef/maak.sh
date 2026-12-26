#!/bin/sh
# Maakt een proefomgeving in een lege map: een eigen thuismap, verzonnen projecten en nagespeelde
# programma's. Raakt niets buiten die map.
# Gebruik: app/proef/maak.sh <map> [--kaal]      --kaal: zonder claude, gh en projecten
# Daarna:  app/proef/start.sh <map> [map van een project ...]
set -e
hier="$(cd "$(dirname "$0")" && pwd)"
[ -n "$1" ] || { echo "Gebruik: app/proef/maak.sh <map> [--kaal]" >&2; exit 1; }
[ ! -e "$1" ] || [ -z "$(ls -A "$1")" ] || { echo "$1 is niet leeg." >&2; exit 1; }
mkdir -p "$1"
map="$(cd "$1" && pwd)"
thuis="$map/thuis"
mkdir -p "$thuis/.proef/scenario" "$thuis/.local/bin" "$thuis/.claude/sessions" "$thuis/.claude/projects"
printf 'export PATH="$HOME/.local/bin:/usr/bin:/bin:/usr/sbin:/sbin"\nPROMPT="%%1~ $ "\n' > "$thuis/.zshrc"
printf '[user]\n\tname = Sam Example\n\temail = sam@example.com\n[init]\n\tdefaultBranch = main\n' > "$thuis/.gitconfig"
# De knop Installeren draait `curl … | bash`: die haalt in een proef nooit iets op.
printf '#!/bin/sh\necho "curl: een proef haalt niets op" >&2\nexit 6\n' > "$thuis/.local/bin/curl"
chmod +x "$thuis/.local/bin/curl"
[ "$2" != --kaal ] || { echo "$map"; exit 0; }
cp "$hier/bin/claude" "$hier/bin/gh" "$thuis/.local/bin/"

export HOME="$thuis"
export GIT_CONFIG_NOSYSTEM=1
commit() { GIT_AUTHOR_DATE="$2" GIT_COMMITTER_DATE="$2" git commit -qam "$1"; }
project() {
  mkdir -p "$thuis/Projects/$1/src" && cd "$thuis/Projects/$1"
  git init -q
  printf '# %s\n\n%s\n' "$1" "$2" > README.md
  printf '{\n  "name": "%s",\n  "scripts": { "dev": "vite", "test": "vitest" }\n}\n' "$1" > package.json
  printf 'node_modules/\ndist/\n' > .gitignore
  printf 'export const name = "%s";\n' "$1" > src/index.ts
  git add README.md package.json .gitignore src
  commit "Start of $1" "2026-12-01T09:00:00"
  printf 'export async function retry<T>(run: () => Promise<T>, times = 3): Promise<T> {\n  try {\n    return await run();\n  } catch (error) {\n    if (times <= 1) throw error;\n    return retry(run, times - 1);\n  }\n}\n' > src/retry.ts
  git add src; commit "Add retry helper" "2026-12-03T11:20:00"
  git init -q --bare "$map/remotes/$1.git"
  git remote add origin "$map/remotes/$1.git"
  git push -q -u origin main
}
project orbit-web "Web shop for a fictional bike rental."
git checkout -q -b upload-queue
printf 'import { retry } from "./retry";\n\nexport const upload = (file: File) => retry(() => send(file));\n\nasync function send(file: File) {\n  await fetch("/upload", { method: "POST", body: file });\n}\n' > src/upload.ts
git add src; commit "Upload photos through a queue" "2026-12-04T10:05:00"
printf 'export const name = "orbit-web";\nexport const maxPhotos = 3;\n' > src/index.ts
project harbor-api "Booking API for fictional harbours."
project field-notes "Notes app that works offline."
echo "$map"
