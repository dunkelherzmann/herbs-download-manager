#!/usr/bin/env python3
"""Stops check runs still going on a worker machine, through Master Control (its jobs and kill tools; kill ends the
job's whole process tree). scripts/check-worker.sh uses it: killing a check on the Mac leaves its run going there.

    scripts/stop-check-jobs.py MACHINE                  every running check build or test (the shared build folder's)
    scripts/stop-check-jobs.py MACHINE --command TEXT   only the running job whose command is exactly TEXT

Prints a line per job stopped. Exits 1 when Master Control doesn't answer or a job is still running afterwards.
"""
import json
import os
import shutil
import subprocess
import sys

MCTL = next((p for p in (os.environ.get("MCTL"), os.path.expanduser("~/.local/opt/master-control/mctl"),
                         shutil.which("mctl")) if p and os.path.isfile(p)), None)


def call(machine, tool, args):
    if not MCTL:
        sys.exit("stop-check-jobs: Master Control (mctl) isn't installed here")
    out = subprocess.run([MCTL, "call", machine, tool, json.dumps(args)], capture_output=True, text=True,
                         encoding="utf-8", errors="replace", timeout=60)
    try:
        if out.returncode == 0:
            return json.loads(out.stdout)
    except ValueError:
        pass
    sys.exit(f"stop-check-jobs: {machine}: {tool} failed: {(out.stderr or out.stdout).strip()[:300]}")


def main(argv):
    if len(argv) == 1:
        # check.sh's runs on both systems: cargo, building into the folder every check shares.
        wanted = lambda command: "hdm-check-target" in command and "cargo test" in command
    elif len(argv) == 3 and argv[1] == "--command":
        wanted = lambda command: command == argv[2]
    else:
        sys.exit(__doc__)
    machine = argv[0]
    for job in call(machine, "jobs", {})["jobs"]:
        if job["state"] == "running" and wanted(job["command"]):
            if call(machine, "kill", {"id": job["id"]})["state"] == "running":
                sys.exit(f"stop-check-jobs: job {job['id']} on {machine} is still running")
            print(f"stop-check-jobs: stopped job {job['id']} on {machine}, a check run that was left going", flush=True)


if __name__ == "__main__":
    main(sys.argv[1:])
