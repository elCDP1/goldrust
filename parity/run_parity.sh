#!/usr/bin/env bash
# Parity suite: compares the project build against reference traces.
#
# State: not implemented. It fails on purpose so `just check` cannot report
# green before a real comparison exists (see WORKFLOW.md §5.3).

set -u

echo "parity/run_parity.sh: parity suite not implemented yet." >&2
echo "It is specified in H2 and implemented in H3." >&2
echo "See WORKFLOW.md §5.3, WORKSPACE.md §8 and parity/README.md." >&2
exit 1
