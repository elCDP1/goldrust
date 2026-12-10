# patches/

Project patches over the sources in `vendor/`. Submodules are never edited in
place: a patch is applied to a **copy** of the tree, and every change is
opt-in at run time.

| Patch | Target | Purpose |
|---|---|---|
| `0001-oracle-pmove-trace.patch` | `pm_shared/pm_shared.c` | Records the server-side `PM_Move` (usercmd and resulting state) when `GOLDRUST_ORACLE_PATH` is set |
| `0002-oracle-cmd-injection.patch` | `dlls/client.cpp`, new `dlls/goldrust_inject.h` | Feeds scripted usercmds to the server-side movement when `GOLDRUST_ORACLE_SCRIPT` is set |

Apply to a copy, ignoring line endings:

```bash
patch -l -p1 < patches/0001-oracle-pmove-trace.patch
patch -l -p1 < patches/0002-oracle-cmd-injection.patch
```

`scripts/oracle/build_linux.sh` does the same with the idempotent scripts
`patch_pm_shared.py` and `patch_cmdstart.py` (both accept `--revert`). The
patch files and the scripts produce identical results; `scripts/oracle/selftest.sh`
exercises the scripts.

Naming: `NNNN-area-description.patch`, generated from the pinned vendor commit
listed in `docs/vendor-pins.md`.
