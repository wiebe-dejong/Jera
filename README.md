<p align="center">
  <img src="app/iconen/dock.png" width="96" alt="Jera icon">
</p>

<h1 align="center">Jera</h1>

<p align="center">
  Jera is a Mac app for running several Claude Code sessions side by side.<br>
  It shows which session is working and which one waits for you, with the files, ports and git of the project next to it.
</p>

<p align="center">
  <img src="docs/jera.webp" width="100%" alt="Short film of Jera: a session asks for permission, another one finishes, and the work is committed and pushed">
</p>

## Install

You need a Mac with Apple silicon and macOS 12 or later.

```sh
curl -fsSL https://github.com/wiebe-dejong/Jera/releases/latest/download/installeer.sh | sh
```

This puts `Jera.app` in `/Applications`, or in `~/Applications` if you cannot write there, and opens it. The script checks the download against its checksum before it replaces anything. To use another folder, end the command with `| sh -s -- ~/Tools`.

Jera is not signed with an Apple Developer ID. If macOS stops it, see [Troubleshooting](#troubleshooting).

## What you get

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/jera-dark.png">
  <img src="docs/jera-light.png" alt="The Jera window: sessions with their status on the left, a Claude Code session in the middle, the git panel on the right">
</picture>

**Sessions with a status.** Each project folder is a tab, and its sessions are grouped by folder. A session has the title Claude Code gives it, and an icon:

| Icon | Status |
|---|---|
| green spinner | working |
| yellow question mark | waits for an answer |
| red lock | waits for permission |
| green check | just finished |
| grey dash | idle |

- The Dock icon counts the sessions that wait for you. macOS can send a notification, with the project and the session, when one starts waiting and Jera is not in front.
- The subagents of a session are listed below it, with what they are doing.
- Tabs and sessions come back after a restart, each in its own conversation. Past sessions are under `old`, by day; a click continues one.
- A Claude Code session that runs in another terminal is listed too, and you can take it over.
- Two sessions fit side by side: `open beside` in the menu of a session.
- The first tab, ᛃ, is a session in your home folder.

**A terminal.** Sessions run in your own shell, in a terminal based on [`alacritty_terminal`](https://crates.io/crates/alacritty_terminal). You can search it, and ⌘-click a path or link to open it. Right-click the `+` of a folder to start a plain terminal instead, or Codex, Antigravity or [Gebo](https://github.com/wiebe-dejong/gebo) (a fork of OpenCode) if you have them.

**Git.** A panel with the branches of the repo: what is not committed, what is not pushed and how far GitHub is. From there you commit, push, pull, check out and delete merged branches. Claude can write the commit message, for the files you ticked.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/commit-dark.png">
  <img src="docs/commit-light.png" width="820" alt="The git panel while committing: four ticked files, a message written by Claude, and the buttons commit and commit and push">
</picture>

**Ports.** The servers of the project, with the session that started them, and buttons to open or stop them. Running [`agent-browser`](https://github.com/vercel-labs/agent-browser) windows and published artifacts are in the same list.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/ports-dark.png">
  <img src="docs/ports-light.png" width="720" alt="The list of ports, open above the terminal: two servers with the session that started them">
</picture>

**Files.** A file tree where you can copy, rename and trash files, and drop files from Finder. Markdown, spreadsheets, JSON, images and PDF open in a window of Jera; Markdown, JSON and `.env` files can be edited there. Everything else opens in its own app.

**Render.** With an API key, the services of the project and their last deploy are above the terminal.

Jera follows the light or dark appearance of macOS, and speaks English and Dutch (Jera › Language). It can be used with the keyboard alone and has labels for VoiceOver.

## First start

Jera checks what it needs. If something is missing, it is in a list with a button that takes care of it. The commands run in view, in a terminal below the list.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/first-start-dark.png">
  <img src="docs/first-start-light.png" width="720" alt="The first start: Claude Code is being installed, login and git are still missing">
</picture>

- **Claude Code**, installed and logged in. `Install` runs Anthropic's own script.
- **git**, from Apple's Command Line Tools or Homebrew.

Then open a folder with ⌘O, or make a new project with ⌘N. Jera starts a Claude Code session in it. The first time, Claude Code asks whether you trust the folder.

Optional: the [GitHub CLI](https://cli.github.com) (`gh`), to pick from your GitHub repos when you clone and to publish a project. Cloning from a pasted URL works without it.

## Keyboard shortcuts

Help › Keyboard Shortcuts lists most of them.

| Keys | |
|---|---|
| ⌘O, ⌘N | open a folder, new project |
| ⌘J | from the terminal to the sessions, and back |
| ⇧⌘E, ⇧⌘G, ⇧⌘P | files, git, ports |
| ⌃⌘F | full screen |
| ⌘C, ⌘V, ⌘A | copy, paste and select all in the terminal |
| ⌘F, ⌘K | find in the terminal, clear its history |
| ⌘+, ⌘-, ⌘0 | larger, smaller and normal text |
| ⇧↩ | new line in Claude Code |
| ⇧PageUp, ⇧PageDown | scroll the terminal |

Inside the terminal, Tab and the arrow keys belong to the program that runs there. Press ⌘J first, and then:

| Keys | |
|---|---|
| ⇥, ⇧⇥ | next and previous part of the window |
| ↑, ↓, ←, → | through a list, collapse and expand |
| ↩, ⌃↩ | choose, open the menu of a row |
| ⌥↑, ⌥↓ | move a session |
| ⌫ | close the tab of a project |
| esc | close, or back to the terminal |

While committing: ↩ commits, ⇧↩ starts a new line, and esc closes.

In the window with documents: ⌘S saves, ⌘E switches between reading and editing, ⌘W closes a tab, and ⇧⌘[ and ⇧⌘] go to the previous and next tab.

## Where your data is

Everything Jera keeps is on your Mac, in `~/Library/Application Support/Jera`:

| File | |
|---|---|
| `sessies.json`, `recent.json` | your tabs and sessions, and the folders you opened |
| `instellingen.json` | your settings |
| `github.json` | your GitHub name, organizations and repos, once Jera has read them through `gh` |
| `laptop.json` | the sessions that are on your [second Mac](#a-second-mac) |
| `logboek/` | the log, with errors and starts, in at most two files of about 1 MB |
| `crash.txt` | what went wrong if Jera crashed |
| `update/` | an update that is ready |

The folder also has a few small files for its own bookkeeping. Outside it, Jera keeps the previous version in `.Jera-update`, next to `Jera.app`, and your Render key in the macOS keychain. Conversations stay where Claude Code keeps them, in `~/.claude`.

## What Jera reads and sends

Jera has no account, no server of its own, and no analytics or telemetry.

### It reads

- The session files and conversations of Claude Code, in `~/.claude` or `CLAUDE_CONFIG_DIR`: for the status, titles, subagents, artifacts and past sessions. It also looks in `~/.claude.json` to see if you trust a folder.
- The same for the other programs, if you have them: `~/.codex`, `~/.gemini/antigravity-cli`, `~/.local/share/opencode` (Gebo) and `~/.agent-browser`.
- The files and git data of the projects you open.
- Which programs of yours listen on a port, with their command, folder and the variables that say which session started them. If Docker has ports open, it asks `docker ps`.
- `PATH` and `CLAUDE_CONFIG_DIR`, by starting your shell in the background.

### It changes

Only when you ask for it:

- Files in your projects, from the file tree and the document window.
- Your repos, from the git panel. If you fill in your name and email while committing, they go in your global git config.
- With a second Mac: the conversation of a session you move is renamed in `~/.claude` while it is there. When you bring it back, the conversation and what Claude added to its memory of the project are put in `~/.claude`.

### It sends

| To | When | What |
|---|---|---|
| GitHub | after the start and every 4 hours | a question for the latest version of Jera, and the download if there is one. There is no setting for this |
| The remote of your repo | when you open the git panel, and every 5 minutes while it is open | `git fetch` |
| The remote of your repo | when you choose to push, pull, delete a branch or clone | git |
| GitHub, through `gh` | when you choose from your repos, publish a project, or open the git panel of a repo without a remote | a login check, a request for your repos and owners, or a new private repo |
| Anthropic, through `claude -p` | when you open the commit view, and when you change the ticks | see below |
| Render | only with an API key: after the start, and then every minute while Jera is in front, or every 10 seconds during a deploy | questions about your services and deploys, with your key. Jera changes nothing there |
| Your second Mac | only if you [set one up](#a-second-mac) | the sessions you move there, with their code and Claude's memory of the project |

Links open in your browser. The install buttons download from Anthropic, Homebrew or Apple. Claude Code and everything else you run in a session has its own traffic, and Jera does not change that.

### Commit messages by Claude

When you open the commit view, Jera asks Claude (Haiku, on your own Claude Code login) for a commit message. It sends:

- the names of the files you ticked, up to 200;
- the changes in them, up to 40 kB. Of new files, only the name;
- the subjects of the last 8 commits, for the style.

Of files that look like they hold secrets, such as `.env`, `*.pem` or `id_rsa`, only the name is sent. Keys and passwords that Jera recognises in other files are replaced with `***`. That is a filter based on patterns, so it can miss one.

To turn it off, untick **Jera › Claude writes commit messages**. Nothing is sent then, unless you click `Ask Claude`.

### Repos from someone else

The config of a git repo can start programs. If it does, the git panel reads that repo only after you click `Trust`, or if you already trusted the folder in Claude Code. A click on a file never runs it: scripts and apps are shown in Finder.

[SECURITY.md](SECURITY.md) has more, and tells you how to report a vulnerability.

## Updating

Jera downloads a new version in the background and checks its signature. A line at the bottom of the window says when it is ready. Click `restart`, or do nothing: it is put in place the next time Jera starts. If the new version does not start, Jera goes back to the previous one.

[CHANGELOG.md](CHANGELOG.md) lists what changed. You can also run the install command again.

## Uninstalling

Quit Jera, and run:

```sh
curl -fsSL https://github.com/wiebe-dejong/Jera/releases/latest/download/verwijder.sh | sh
```

It asks before it moves the app to the Trash, and asks separately about your tabs, settings, log and Render key. It never touches `~/.claude` or your projects.

By hand: move `Jera.app` and `~/Library/Application Support/Jera` to the Trash. Delete the hidden folder `.Jera-update` next to where `Jera.app` was, and `~/Library/Preferences/local.jera.plist`. If you used a Render key, delete `Jera: Render` in Keychain Access.

## Troubleshooting

**macOS says Apple could not verify Jera, or that the developer cannot be verified.** Jera is not notarized by Apple. The install command avoids this message, because macOS shows it for apps that a browser downloaded. If you see it, close it, go to System Settings › Privacy & Security, and click `Open Anyway` next to Jera. Do that only if you got Jera from this repo.

**Claude Code is missing, but it works in my terminal.** Jera looks in the `PATH` your shell sets, in Homebrew's folders and in `~/.local/bin`. Check what your shell finds:

```sh
$SHELL -ilc 'command -v claude'
```

If that prints nothing, your shell sets `PATH` in a place it does not read here; for zsh, put that line in `~/.zshrc`. If your shell takes longer than 10 seconds to start, Jera stops waiting for it. Jera looks again by itself every few seconds while the list is open.

**I use another shell.** Jera uses `$SHELL`, or else the shell of your account. zsh, bash, fish, sh, dash and ksh work directly. With others, such as Nushell, a plain terminal is your own shell, and `claude` starts through zsh.

**There are no notifications.** They come only while Jera is not in front. macOS asks for permission at the first one. If you refused, Jera › Notifications shows `macOS blocks notifications…`, which opens the right page in System Settings. In the same menu you choose when you want one.

**macOS asks if Jera may use a folder or the microphone.** For macOS, everything that runs in a terminal of Jera is Jera. The question comes from the program in your session.

**Something else went wrong.** Choose Help › Report a Problem. It shows a text with the versions you use and the last lines of the log. Names of projects and branches, paths and addresses are replaced. You can read and edit the text, copy it, and post it [as an issue](https://github.com/wiebe-dejong/Jera/issues) yourself; Jera sends nothing. The log never has the contents of a terminal, a file or a prompt. You can open and clear it in the same window.

## A second Mac

If you have another Mac that is always on, a session can continue there while this one sleeps. Add its name in ssh to `instellingen.json`:

```json
{ "laptop": "my-other-mac" }
```

The menu of a Claude Code session in a git repo then has `move to remote`, and later `bring back`. The repo needs at least one commit. The conversation, Claude's memory of the project, the commits and the uncommitted work go along over ssh. Files that git ignores stay here, and so do new `.env` files and changes in them; a `.env` file that is committed goes along as it was committed. On the other Mac the session runs with Claude Code's Remote Control on, so you can also follow it from the Claude app.

The other Mac needs git, a logged-in Claude Code and a running tmux. Set `laptop_tmux` to the full path of tmux if it is not `/opt/homebrew/bin/tmux`, and `laptop_map` to the folder for the work, relative to the home folder there, instead of `jera-remote`.

## Building it yourself

You need [Rust through rustup](https://rustup.rs) and Apple's Command Line Tools (`xcode-select --install`).

```sh
git clone https://github.com/wiebe-dejong/Jera.git
cd Jera/app
cargo run -- ~/code/my-project
```

That is a debug build. It has its own data folder and never updates itself, so it can run next to the Jera you use. `./bundel.sh <folder>` makes a `Jera.app` in a folder that exists; without one it replaces the one in `/Applications`.

## What Jera is not

- **Not an IDE.** There is no code editor and no debugger. Keep yours.
- **Not a browser.** Links open in the one you use.
- **Not a layer on top of Claude Code.** It starts `claude` in a terminal and reads the files Claude Code writes. There are no hooks and no changes to your Claude Code settings. Those files are not a public interface, so a new version of Claude Code can break a status until Jera catches up. How it works is in [`docs/onderzoek/`](docs/onderzoek/) (in Dutch).
- **Not a sandbox.** Sessions have the same rights as you.
- **Not for Windows, Linux or Intel Macs.**

Jera is an independent project, not made or endorsed by Anthropic.

## Contributing

Bugs and ideas are welcome as [issues](https://github.com/wiebe-dejong/Jera/issues). [CONTRIBUTING.md](CONTRIBUTING.md) explains how to build and test, and how to try Jera with made-up projects. The code and the design decisions in [SPEC.md](SPEC.md) are in Dutch; there is a glossary, and pull requests in English are fine.

## License

[MIT](LICENSE). Jera is built with [GPUI](https://github.com/zed-industries/zed), [GPUI Kit](https://github.com/longbridge/gpui-kit) and `alacritty_terminal`. The licenses of these and all other parts, fonts and icons are in [`app/LICENTIES.html`](app/LICENTIES.html).
