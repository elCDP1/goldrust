# patches/

Project-owned patches over the repositories in `vendor/`. Submodules are never
edited in place: patches are kept here to separate our changes from third-party
code and to rebase them on update.

Convention: `NNNN-area-description.patch`, generated with `git format-patch` or
`git diff` from the pinned commit.

State: empty (Phase 1 needs no vendor changes).
