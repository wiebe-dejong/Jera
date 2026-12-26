# Security policy

## Reporting a vulnerability

Please report it privately through GitHub: [**Security › Report a vulnerability**](https://github.com/wiebe-dejong/Jera/security/advisories/new). Do not open a public issue, pull request or discussion for it.

Say which version of Jera and macOS you use, what an attacker can do, and how to reproduce it. Leave tokens, passwords and private project content out of the report.

Jera is maintained by one person, so there is no guaranteed response time.

## Supported versions

Only the [latest release](https://github.com/wiebe-dejong/Jera/releases/latest) gets fixes.

## Good to know

- Jera runs the programs you use (your shell, `claude`, `git`, `gh` and others) with your own permissions. It is not a sandbox.
- The updater accepts a release only if it is signed with the key that belongs to [`app/update.pub`](app/update.pub).
- Your Render API key is in the macOS keychain, stored through `/usr/bin/security`, so other programs that run as you can read it without macOS asking.
- Jera is not signed with an Apple Developer ID and is not notarized by Apple.
