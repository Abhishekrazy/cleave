# Security

## Reporting a vulnerability

Please do not open a public issue for a security problem. Email the maintainer
at the address on the GitHub profile, or use GitHub's private vulnerability
reporting on this repository. Include reproduction steps and the version you
tested.

## Token handling

Cleave talks to the GitHub REST API over HTTPS. The token is resolved from:

1. `GITHUB_TOKEN`, `GH_TOKEN` or `CLEAVE_GITHUB_TOKEN`
2. `gh auth token` (optional; requires the GitHub CLI)
3. `~/.cleave/token` / `%USERPROFILE%\.cleave\token`

Cleave keeps the token in process memory, sends it only to `api.github.com`,
and never writes it to logs or the repository. Use a fine-grained token limited
to the repositories you want to inspect. Revoke the token if you suspect it was
exposed.

## Git

The Git tab executes the system `git` binary with fixed argument vectors. User
input is never interpolated into a shell command. Prompts are disabled. Git
operations are read-only: Cleave does not stage, commit, reset or delete
repository data.

## Network

The only network feature is GitHub. There is no telemetry, analytics, crash
reporting or update check. The self-test performs network access only when
`--online` is passed.

## Files

Cleave reads files you point it at, including revision blobs from Git. Saving a
merge writes to the **ours** path shown in the merge toolbar. The path is
displayed before the save button; review it before writing.
