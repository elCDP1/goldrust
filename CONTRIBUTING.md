# Contributing

## Branches

`main` always builds and passes its tests. Work happens on short-lived branches
and reaches `main` only when the checks below are green.

| Branch | Purpose |
|---|---|
| `main` | Verified code only |
| `feat/<area>-<change>` | One new translation or feature (for example `feat/hl-formats-dem`) |
| `fix/<area>-<change>` | A bug fix with a regression test |
| `wip/<topic>` | An experiment that may be discarded |

Cycle for one change:

```bash
git switch main && git switch -c feat/hl-physics-checkstuck
# ... implement, test, commit in small steps ...
just check                                   # format, lint, tests, deny, parity
git switch main && git merge --no-ff feat/hl-physics-checkstuck
git branch -d feat/hl-physics-checkstuck     # or reuse the branch for the next change
```

A branch that does not work is deleted (`git branch -D wip/<topic>`) and `main`
is untouched. Nothing is merged with a failing test, and no test is weakened to
make a change pass.

## Commits

Small, atomic, one logical change each; the tree builds and tests pass at every
commit. Format: `type(scope): summary`, for example
`feat(hl-formats): parse DEM headers`. Types: `feat`, `fix`, `test`, `perf`,
`refactor`, `docs`, `chore`, `build`.

Going back:

```bash
git restore --source=<commit> -- path/to/file.rs   # restore only some files
git revert <commit>                                 # undo one commit, keep history
git tag -a checkpoint/<name> -m "<what is stable>"  # mark a verified state
```

## Checks

```bash
just fmt-check   # formatting
just lint        # clippy, warnings are errors
just test        # unit and integration tests
just deny        # licences and advisories
just parity      # physics against the oracle traces
just check       # all of the above
```

Asset-dependent tests skip (and say so) when `HL_ASSETS_DIR` is not set. A
skipped test is not a pass: parity results come from `just parity` with assets.

## Rules that do not bend

- Never commit Valve assets or original binaries. Never copy decompiler output
  into the repository.
- Do not change gameplay mechanics (bunny hop, strafing, friction and
  acceleration, weapon behaviour, AI). When unsure whether something is a bug
  or a mechanic, ask.
- Third-party sources in `vendor/` are never edited in place; changes live in
  `patches/`.
