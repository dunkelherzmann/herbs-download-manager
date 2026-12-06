#!/usr/bin/env python3
"""One chunk of scripts/mutants.sh on the Windows worker, where the script's shell watchdog can't run.

    python scripts/mutants-job.py --mem-gb N --chunk DIR -- cargo mutants ARGS...

Runs the command with `--output DIR` added and its output in DIR/run.log. On Windows every process it starts is held
to N GB of memory by a job object, as the watchdog holds them on the Mac and Linux (a mutant can make a test allocate
without end: one took the Mac past 139 GB, 2026-12-05). A process that asks for more is refused it and fails, so the
mutant counts as caught (a refused request shows in run.log; DIR/memory.log notes a process that came within 2% of
the cap). Without the cap nothing runs: the worker has 16 GB. Then it packs DIR into DIR.tar for the Mac to fetch and exits with the command's status. Elsewhere (tests) it
runs without a cap.
"""
import argparse
import os
import subprocess
import sys
import tarfile
import time

JOB_OBJECT_LIMIT_PROCESS_MEMORY = 0x100
JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE = 0x2000
JOB_OBJECT_EXTENDED_LIMIT_INFORMATION = 9


def memory_cap(gb):
    """Puts this process, and so everything it starts, in a job object capping each process at GB. Returns a
    function giving the largest any process of the job has committed, in bytes."""
    import ctypes
    from ctypes import wintypes

    class Basic(ctypes.Structure):
        _fields_ = [("PerProcessUserTimeLimit", ctypes.c_int64), ("PerJobUserTimeLimit", ctypes.c_int64),
                    ("LimitFlags", wintypes.DWORD), ("MinimumWorkingSetSize", ctypes.c_size_t),
                    ("MaximumWorkingSetSize", ctypes.c_size_t), ("ActiveProcessLimit", wintypes.DWORD),
                    ("Affinity", ctypes.c_size_t), ("PriorityClass", wintypes.DWORD),
                    ("SchedulingClass", wintypes.DWORD)]

    class Extended(ctypes.Structure):
        _fields_ = [("BasicLimitInformation", Basic), ("IoInfo", ctypes.c_ulonglong * 6),
                    ("ProcessMemoryLimit", ctypes.c_size_t), ("JobMemoryLimit", ctypes.c_size_t),
                    ("PeakProcessMemoryUsed", ctypes.c_size_t), ("PeakJobMemoryUsed", ctypes.c_size_t)]

    k32 = ctypes.WinDLL("kernel32", use_last_error=True)
    k32.CreateJobObjectW.restype = wintypes.HANDLE
    k32.GetCurrentProcess.restype = wintypes.HANDLE
    k32.SetInformationJobObject.argtypes = [wintypes.HANDLE, ctypes.c_int, ctypes.c_void_p, wintypes.DWORD]
    k32.QueryInformationJobObject.argtypes = [wintypes.HANDLE, ctypes.c_int, ctypes.c_void_p, wintypes.DWORD,
                                              ctypes.c_void_p]
    k32.AssignProcessToJobObject.argtypes = [wintypes.HANDLE, wintypes.HANDLE]
    job = k32.CreateJobObjectW(None, None)
    if not job:
        raise OSError(ctypes.get_last_error(), "CreateJobObject")
    info = Extended()
    # Killed with the job: a chunk stopped from the Mac leaves no test running.
    info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_PROCESS_MEMORY | JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE
    info.ProcessMemoryLimit = gb * 1024 ** 3
    if not k32.SetInformationJobObject(job, JOB_OBJECT_EXTENDED_LIMIT_INFORMATION, ctypes.byref(info),
                                       ctypes.sizeof(info)):
        raise OSError(ctypes.get_last_error(), "SetInformationJobObject")
    if not k32.AssignProcessToJobObject(job, k32.GetCurrentProcess()):
        raise OSError(ctypes.get_last_error(), "AssignProcessToJobObject")

    def peak():
        now = Extended()
        k32.QueryInformationJobObject(job, JOB_OBJECT_EXTENDED_LIMIT_INFORMATION, ctypes.byref(now),
                                      ctypes.sizeof(now), None)
        return now.PeakProcessMemoryUsed

    return peak


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--mem-gb", type=int, required=True)
    parser.add_argument("--chunk", required=True)
    parser.add_argument("command", nargs=argparse.REMAINDER)
    args = parser.parse_args()
    command = args.command[1:] if args.command[:1] == ["--"] else args.command
    if not command or args.mem_gb < 1:
        parser.error("a cap of 1 GB or more and a command are needed")
    os.makedirs(args.chunk, exist_ok=True)
    memory_log = os.path.join(args.chunk, "memory.log")
    open(memory_log, "w").close()
    peak = None
    if os.name == "nt":
        try:
            peak = memory_cap(args.mem_gb)
        except OSError as error:
            print(f"mutants-job: no memory cap ({error}); not running without one", file=sys.stderr)
            return 5
    with open(os.path.join(args.chunk, "run.log"), "wb") as log:
        code = subprocess.call(command + ["--output", args.chunk], stdout=log, stderr=subprocess.STDOUT)
    if peak and peak() >= args.mem_gb * 1024 ** 3 * 0.98:
        with open(memory_log, "a") as notes:
            notes.write(f"{time.strftime('%H:%M:%S')} a process came within 2% of the {args.mem_gb} GB cap\n")
    with tarfile.open(args.chunk.rstrip("\\/") + ".tar", "w") as tar:
        tar.add(args.chunk, arcname=".")
    return code


if __name__ == "__main__":
    sys.exit(main())
