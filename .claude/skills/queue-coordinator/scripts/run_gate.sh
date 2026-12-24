#!/bin/bash
# Five-lane gate over HEAD while agent queues share the boxes: run the
# pre-push-validation skill's gate.sh, whose script holds each Linux box's
# ~/.badc-heavy.lock and ~/.badc-kernel.lock, the locks the queues honor, for
# as long as that box's lane runs. Logs and status go to .claude/queues/gate/
# (git-ignored).
# usage: run_gate.sh [extra validate_local_boxes.py arguments]
set -u
root=$(git rev-parse --show-toplevel) || exit 1
cd "$root"
G=.claude/queues/gate; mkdir -p "$G"
sha=$(git rev-parse --short HEAD)
log=$G/validate_$sha.log; status=$G/gate_status_$sha.txt
echo "$(date '+%H:%M:%S') gate running on $sha" > "$status"
# Unbuffered, so each lane line reaches the log when the lane prints it.
PYTHONUNBUFFERED=1 bash .claude/skills/pre-push-validation/scripts/gate.sh "$@" > "$log" 2>&1
rc=$?
echo "$(date '+%H:%M:%S') gate rc=$rc on $sha; log $log" >> "$status"
exit $rc
