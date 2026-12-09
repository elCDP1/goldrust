# parity/

Parity harness: runs the same input scenarios on the oracle (Steam original)
and on the project build, and compares them frame by frame.

- `run_reference.sh`: reproduces the baseline (Phase 2).
- `run_parity.sh`: compares the build against reference traces (Phase 3).
- `configs/`: clean, deterministic configuration (ADR-008).
- `escenarios/`: deterministic input scenarios.

State: not implemented (Phases 2–3). `run_parity.sh` exits with status 1 on
purpose so `just check` cannot report green without a real comparison.

See [`WORKSPACE.md`](../WORKSPACE.md) §8 for the planned trace fields and
tolerances.
