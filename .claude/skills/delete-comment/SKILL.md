---
name: delete-comment
description: Remove code comments from Jera without losing what they knew. Judges each comment (tautology, stale, excuse, decision record), then deletes it, files an issue or moves it into an ADR in docs/adr/, and lowers the ratchet. Use when asked to delete or clean up comments, or when app/commentaar.py fails.
argument-hint: "[file ...] (default: everything that still has comments)"
---

# Delete comments

Code in this repo has no comments. `app/commentaar.py` enforces that in CI, with the number still allowed per file in `app/commentaar.json`. That number only goes down.

Never raise a number in `commentaar.json` by hand, and never hide a comment in a string, a name or an attribute such as `#[doc = "…"]`.

## 1. List

```sh
app/commentaar.py --lijst [file ...]
```

Without files it lists everything. XML comments inside a heredoc (`app/bundel.sh`) are not seen by the script; look for those yourself.

## 2. Judge each comment next to its code

Read the code around it, not only the list. Give each comment one category:

| Category | Test | Action |
|---|---|---|
| Tautology | Names, types, the body or the callers already say it | Delete |
| Stale | It contradicts the code, or names something `grep` cannot find | Delete |
| Excuse | It defends a hack in our own code that should be fixed | File an issue, then delete |
| Decision record | It holds a reason, limit, measurement, safety invariant or outside behaviour that the code does not show | Move to an ADR, then delete |

- If deleting it loses a fact that is nowhere else in the repo, it is a decision record.
- A workaround forced by macOS, git, Claude Code or a library is a decision record, not an excuse.
- If a better name would replace the comment, use the better name.
- If a comment mixes categories, keep only the valuable part.

## 3. Save what is valuable, before deleting

**Decision record:** add a bullet to the ADR in `docs/adr/` on that subject. Make a new one, with the next number and a line in `docs/adr/README.md`, only if none fits. Write in Dutch, name the file and the function or type, and keep every number, version and error text. Do not invent reasons.

**Excuse:** confirm the defect in the code and check `gh issue list --search` for a duplicate. Then `gh issue create` in English: what the code does, why it is a problem, a suggested fix. The repo is public, so no personal data or local paths. A security weakness never becomes an issue: report it to the user and follow `SECURITY.md`.

## 4. Delete

One comment: edit the file. Every comment in a file, once all of them are judged:

```sh
app/commentaar.py --verwijder <file ...>
```

## 5. Lock it in

```sh
app/commentaar.py --bijwerken
cd app && cargo test --locked && cargo clippy --locked --all-targets --all-features -- -D warnings
```

Report the count per category, the lines removed, the ADRs touched and the issues filed.
