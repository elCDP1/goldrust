# traces/

Reference traces from the original Half-Life and from the Rust build.

- `reference/`: traces captured from the oracle (versioned once they exist).
- `goldrust/`: traces written by `hl-pmtrace` (versioned, small, auditable).
- `demos/`, `raw/`: ignored by Git (large or asset-derived).
- Format: [`FORMAT.md`](FORMAT.md), v1.

State: the format, the runner and the Rust traces exist. No oracle trace has
been captured yet, so `parity/run_parity.sh` reports every scenario as
`blocked` and exits 1. See `WORKSPACE.md` §8.3 for the remaining blocker.
