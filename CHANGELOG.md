# Changelog

What changed in Jera, per version. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [0.6.2] - Unreleased

### Changed

- The spinner of a working session turns more smoothly.
- Files: a folder with thousands of files opens and scrolls at once.
- Jera uses less power in the background: the cursor of a terminal you cannot see no longer blinks.
- The app is smaller.

### Fixed

- Terminal: the text of a Claude session follows the width of the window and the git panel, narrower and wider again, also in the history. In a very long session, text more than about 1,700 lines back can stay narrow.
- Moving a session to the remote: when the connection drops after the session started there, it no longer runs in two places.
- Moving two sessions to the remote at the same time no longer loses one of them.
- Bringing a session back also finds Claude Code when it is not in the shell's PATH, like a normal start.
- Documents: a file that changes twice in quick succession always shows the last version.
- A PDF with an extremely long page no longer takes hundreds of MB of memory.
- Git: a commit that arrives while a merged branch is being deleted is no longer lost; the branch stays.

## [0.6.1] - 2026-12-28

### Changed

- Notifications name the session, next to the project. With several sessions, each has its own line.
- Commit message: after a Gebo session without internet in the same folder, Claude only writes it when you ask.

### Fixed

- Files: the "new" and "copy path" submenus open next to their own row, also for a file with "open in app".
- A crash is also reported when macOS has given the old process number to another program.
- Bringing a session back from the remote stops with an error when Claude's memory could not be copied, so you can try again.
- Programs are found when `.zshrc` or another startup file of your shell starts a background job.
- Git: when git cannot be read, Jera says so. Before, a failed read could look like an empty repository, or like parked changes that were put back.
- Git: in a repository with a submodule, changes parked on one branch could come back on another. They now stay with their own branch.
- Git: with a recent git, fetching works again when a branch such as `feat/x` on the remote made way for `feat`, or the other way round.
- Git: showing a repository from someone else no longer starts programs from that repository. Jera checks every worktree before reading it, and reading runs no hooks.

## [0.6.0] - 2026-12-27

### Added

- Notifications: macOS tells you when a session waits for you and Jera is not in front. Choose when under Jera › Notifications.
- First start: a list of what is still missing (Claude Code, login, git), each with a button that takes care of it.
- Render: the services of your project and their last deploy, above the terminal. Add your API key under Jera › Render key.
- Take over a Claude Code session that runs outside Jera.
- Two sessions side by side: "open beside" in the menu of a session.
- Report a Problem, in the Help menu: names, paths and addresses are replaced, and you read and edit the text before you post it yourself.
- Keyboard Shortcuts, in the Help menu.
- Everything works from the keyboard: Tab and the arrow keys reach every tab, session, file, menu, port and branch. ⌘J goes from the terminal to the sessions and back.
- VoiceOver: buttons, tabs, rows, fields and terminals have a name, and a session says its status.
- Terminal: find text with ⌘F.
- Terminal: change the size of the letters with ⌘+ and ⌘-, and back with ⌘0.
- Clone from any https or ssh address, also without `gh`.
- Updates download in the background. The window opens right away, a line at the bottom tells you when a new version is ready, and you choose when to restart. Without a click it is put in place the next time Jera starts.
- The previous version is kept. If a new one does not start, Jera goes back to it.
- What's new: these notes, after every update.
- A log of errors, on your Mac only, without passwords or tokens.
- An uninstall script.

### Changed

- Terminal: lines, blocks, braille and Powerline symbols are drawn by Jera, so they join without gaps.
- Terminal: a program that stops with an error stays in view, with a button to start it again.
- Faster with many sessions open.
- Quitting asks first when sessions are not done.
- A click on a file never runs it: scripts and apps are shown in Finder. Links in Markdown open only websites, mail and files.
- Jera finds `claude`, `git` and other tools through your own shell, also when you open it from Finder.
- The installer checks everything first and leaves the installed Jera in place until the new one is there.

### Fixed

- Terminal: accents typed with a dead key, such as é and ü.
- Cloning stops with an error when the connection stalls.
- A damaged settings or sessions file is set aside instead of overwritten.
- Jera no longer triggers the macOS installer for the command line tools.

## [0.5.10] - 2026-12-25

### Fixed

- Selecting text in Codex, Gebo and OpenCode scrolls along at the edge of the terminal.

## [0.5.9] - 2026-12-25

### Added

- Past Codex, Antigravity and Gebo conversations are listed with the old sessions.

## [0.5.8] - 2026-12-24

### Changed

- The menu of a session says "move to remote" instead of "move to laptop".

## [0.5.7] - 2026-12-24

### Added

- Tabs and sessions come back after a restart, each in its own conversation.
- The Dock icon counts the sessions that wait for you.
- Servers, agent browsers and artifacts are listed with the session that started them, also for Codex, Antigravity, Gebo and a terminal.

## [0.5.6] - 2026-12-24

### Fixed

- Closing a session really stops it, also with Codex, Antigravity and Gebo.

## [0.5.5] - 2026-12-22

### Fixed

- macOS asks for the microphone when a program in the terminal wants to use it.

## [0.5.4] - 2026-12-21

### Added

- Drag the line next to the left column or the git panel to resize it.
- The git panel scrolls down to the first commit.

### Changed

- Gebo takes the place of OpenCode.

## [0.5.3] - 2026-12-21

### Added

- OpenCode sessions, with their status and name.
- Update all: bring every branch of a project up to date in one go.
- Drag the columns of a table in Documents to resize them.

### Changed

- The scroll wheel goes to a program that asks for the mouse, and a selection scrolls along past the edge.
- An Antigravity session gets the name of its conversation.

## [0.5.2] - 2026-12-08

### Changed

- Drop a file from Finder anywhere in the window. Its path stays in view for five seconds.

## [0.5.1] - 2026-12-08

### Added

- A save button in Documents as soon as you change something.
- Drag sessions to reorder them, and mark one as unread.

### Fixed

- A session with only a background shell counts as done.
