# Contributing to Jera

Jera is a Mac app, written in Rust with [GPUI](https://github.com/zed-industries/zed) through [GPUI Kit](https://github.com/longbridge/gpui-kit). It runs on Apple silicon.

Product decisions are recorded in [`SPEC.md`](SPEC.md) and technical ones in [`docs/adr/`](docs/adr/README.md) (both in Dutch), with the measurements behind them in [`docs/onderzoek/`](docs/onderzoek/) and the design system in [`docs/design-system/`](docs/design-system/). Please open an issue before changing one of those decisions.

## Build and test

You need [Rust through rustup](https://rustup.rs) and Apple's Command Line Tools (`xcode-select --install`). The Rust version is pinned in [`app/rust-toolchain.toml`](app/rust-toolchain.toml); rustup only reads it when you are inside `app/`.

```sh
cd app
cargo build
cargo test
cargo clippy --all-targets --all-features -- -D warnings
./commentaar.py
```

`app/controle.sh` runs the same and more: the syntax of the scripts, whether `app/LICENTIES.html` is up to date, `app/proef/test-installeren.sh` and `app/proef/test-updaten.sh` (these need `cargo install zipsign --version 0.3.0 --locked`). There is no CI on GitHub: run it before you open a pull request. A release does not go out unless it passes. The tests that open windows, `app/proef/lege-mac.sh` and `app/proef/test-sessies.sh`, run by hand.

A debug build keeps its data in `~/Library/Application Support/Jera-test`, shows `test` on its Dock icon and never updates itself. It still sees your real Claude Code sessions. `JERA_GEGEVENS=<absolute path>` moves the data of any build and turns its updater off; `--gegevens` prints where a build keeps its data. Only one Jera runs per data folder: a second start hands its folders to the first and quits.

`app/test.sh [folder ...]` restarts the debug build whenever the code changes. It needs [`watchexec`](https://github.com/watchexec/watchexec).

`app/bundel.sh <folder>` builds `Jera.app` in that folder; without one it replaces the app in `/Applications`. It signs with a code signing certificate named `Jera` if your keychain has one, and ad hoc otherwise. With a certificate, macOS remembers permissions across rebuilds. Releases (`app/uitbrengen.sh`) are made by the maintainer.

## Try it without touching your own data

`app/proef/` makes a sandbox: its own home folder, made-up projects, and stand-ins for `claude` and `gh` that need no account and no network.

```sh
cargo build --manifest-path app/Cargo.toml
app/proef/maak.sh /tmp/jera-sandbox              # --kaal: without claude, gh and projects
app/proef/start.sh /tmp/jera-sandbox /tmp/jera-sandbox/thuis/Projects/orbit-web
```

The folder you give `maak.sh` must be empty or new.

For a screenshot of the window, build with the `schermafdruk` feature and set `JERA_SHOT`. The app keeps running and rewrites the file every second, so close it when you are done.

```sh
cargo build --manifest-path app/Cargo.toml --features schermafdruk
JERA_SHOT=/tmp/jera.png JERA_THEMA=donker app/proef/start.sh /tmp/jera-sandbox
```

`JERA_THEMA` takes `donker` (dark) or `licht` (light). `JERA_TYPE='step|step'` plays input; the steps are described in [this ADR](docs/adr/0055-testhulp-stappen.md) (in Dutch).

The test scripts make their own temporary data and never touch your Jera:

| Script | Tests | Needs |
|---|---|---|
| `test-installeren.sh` | installing and uninstalling | `zipsign` |
| `test-updaten.sh` | the updater; `--venster` adds a real window | `zipsign`, the full git history |
| `lege-mac.sh <empty folder>` | the first start, in every state | a build with `schermafdruk`, opens windows |
| `test-sessies.sh <empty folder>` | quitting, crashing and restoring sessions | a build with `schermafdruk`, opens windows |

`zipsign` comes from `cargo install zipsign --version 0.3.0 --locked`.

## Code style

- **Names are in Dutch.** Jera started as a one-person tool and the code reads as its maker thinks. New code follows suit; an English pull request is welcome and we will help with the names.
- **No comments**, doc comments and docstrings included. A clear name says what; a reason that the code cannot show goes into an ADR in [`docs/adr/`](docs/adr/README.md). `app/commentaar.py` checks this.
- Every visible text goes through `taal::t("Nederlands", "English")`.
- No sentences that explain the interface. A fact is a label, a column, a state or a value.
- Colours and sizes come from `app/src/thema.rs` only.
- Nothing that can wait (git, ssh, network, `ps`, large files) on the main thread.
- No `unwrap`, `expect` or `panic` outside tests unless it cannot fail, with the reason in `expect` or in an ADR.
- No new dependency without need. After changing `Cargo.lock`, run `app/licenties.sh` and commit `app/LICENTIES.html`.

## Glossary

| Dutch | English |
|---|---|
| venster, kolom, paneel, lade | window, column, panel, drawer |
| sessie, gesprek | session, conversation |
| bestand, map, bestandsboom | file, folder, file tree |
| stand | state, or the selected view |
| gegevens, instellingen, opslag | data, settings, storage |
| thuis | home folder |
| lees, schrijf, bewaar | read, write, save |
| open, sluit, stop | open, close, stop |
| zet, wissel, toon | set, toggle, show |
| herstart, herstel | restart, restore |
| poorten, wees | ports, orphan |
| oud | past sessions |
| noteer, logboek | record, log |
| proef | sandbox, trial |
| uitbrengen, installeer | release, install |

## Pull requests

Keep them small and about one thing. Say what changes for the user, and add a screenshot in both themes if the window changes. Contributions are licensed under the [MIT License](LICENSE).

Security problems go through [`SECURITY.md`](SECURITY.md), not through issues.
