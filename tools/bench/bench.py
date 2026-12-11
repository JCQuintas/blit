#!/usr/bin/env python3
"""Measures Blit and Blitfin on this machine and writes what it found under docs/bench/.

Run from the repository root:

    python3 tools/bench/bench.py --folder <folder> --play <file> [--play <file> ...]
        [--server <address> --user <name> [--open "<keys>"] [--item <part of a name>]]
        [--other <part of a program's name>] [--seconds 20] [--debug]

Each measurement is a scripted run (`--check`) of the release build: a window on this
screen, which has to be unlocked, and no sound. Leave the machine alone meanwhile: a window
that is not in front is drawn less often, and one that is covered not at all, with every
frame of a film counted as left out. A run is measured over its second half,
when it has settled: the memory it holds (resident, the middle one of the samples), the
share of one processor it takes, and what the run itself says of its frames.

- `--folder`: Blit with its list of that folder, left alone.
- `--play`: Blit playing that file.
- `--server` and `--user`, the password in `BLITFIN_PASSWORD`: Blitfin signs in once, with
  settings of this run's own that are removed afterwards, and is then measured as somebody
  coming back: at home, left alone; at home, the window drawn anew for every frame of the
  display, which is what the next is held against; in a library, paging through it, drawn
  the same way (`--open` has the keys from home to that library; the default opens the
  last one); and, with `--item`, playing what the server has by that name.

Either program has run once just before it is measured, so what it loads is at hand.
- `--other`: any running program by its name, with the programs it started, as it is left
  for the time of a run. For the comparison of plan §6.7 with another client, which a
  person has to start and use meanwhile.

docs/decisions/0054 says what the numbers are and are not.
"""

import argparse
import datetime
import os
import pathlib
import platform
import re
import shutil
import statistics
import subprocess
import sys
import tempfile
import threading
import time


def said(*command):
    """What a command prints, or nothing where it cannot be run."""
    try:
        return subprocess.run(command, capture_output=True, text=True).stdout.strip()
    except OSError:
        return ""


def used(pids):
    """The memory these processes hold, in bytes, and the processor time they have taken,
    in seconds, together. None when none of them is left: one that has ended and is not
    yet done away with holds nothing, and counts for nothing."""
    memory, seconds, found = 0, 0.0, False
    if sys.platform == "linux":
        ticks, page = os.sysconf("SC_CLK_TCK"), os.sysconf("SC_PAGE_SIZE")
        for pid in pids:
            try:
                # After the name, which may have spaces in it: the third field onwards.
                fields = pathlib.Path("/proc/%d/stat" % pid).read_text().rsplit(")", 1)[1].split()
            except OSError:
                continue
            if int(fields[21]) == 0:
                continue
            found = True
            seconds += (int(fields[11]) + int(fields[12])) / ticks
            memory += int(fields[21]) * page
    else:
        listed = ",".join(str(pid) for pid in pids)
        for line in said("ps", "-o", "rss=", "-o", "time=", "-p", listed).splitlines():
            rss, taken = line.split()
            if int(rss) == 0:
                continue
            found = True
            memory += int(rss) * 1024
            # Minutes and seconds, with hours before them on a long day.
            seconds += sum(float(part) * 60**place for place, part in enumerate(reversed(taken.split(":"))))
    return (memory, seconds) if found else None


def settled(samples, since):
    """Of samples of (when, memory, processor time): the memory in the middle and the share
    of a processor taken, in percent, from `since` on."""
    late = [sample for sample in samples if sample[0] >= since]
    if len(late) < 2:
        return None, None
    (start, _, before), (end, _, after) = late[0], late[-1]
    share = 100 * (after - before) / (end - start)
    return statistics.median(sample[1] for sample in late) / 1e6, share


def run(what, command, seconds, env=None):
    """One scripted run, watched from outside. Returns what goes into its row."""
    print("…", what, file=sys.stderr)
    lines, first, samples = [], {}, []
    with tempfile.TemporaryFile("w+") as log:
        started = time.monotonic()
        program = subprocess.Popen(
            [*command, "--check", str(seconds)],
            env={**os.environ, "BLIT_LOG": "info", "BLITFIN_LOG": "info", **(env or {})},
            stdout=subprocess.PIPE,
            stderr=log,
            text=True,
        )

        def read():
            for line in program.stdout:
                if line.startswith("check: first "):
                    first.setdefault(line.split()[2], time.monotonic() - started)
                elif line.startswith("check: "):
                    lines.append(line.strip())

        reader = threading.Thread(target=read)
        reader.start()
        while program.poll() is None:
            now = used([program.pid])
            if now:
                samples.append((time.monotonic() - started, *now))
            time.sleep(0.25)
        reader.join()
        log.seek(0)
        decoder = re.search(r"Using hardware decoding \((\w+)\)", log.read())

    text = "\n".join(lines)
    number = lambda name: (re.search(r"\b%s=([0-9.]+)" % name, text) or [None, None])[1]
    memory, share = settled(samples, seconds / 2 + 1)
    row = {
        "what": what,
        "frame": first.get("frame"),
        "items": first.get("items"),
        "memory": memory,
        "most": max((sample[1] for sample in samples), default=0) / 1e6,
        "share": share,
        "passed": program.returncode == 0,
    }
    if number("frames"):
        how = "by %s" % decoder[1] if decoder else "in software"
        row["played"] = "%s, decoded %s; %s left out, %s late" % (
            number("frames"),
            how,
            number("dropped") or "?",
            number("delayed") or "?",
        )
    if number("drawn"):
        row["drawn"] = "%s ms, at worst %s ms; %s of %s late" % (
            number("usual"),
            number("longest"),
            number("late"),
            number("drawn"),
        )
    return row


def watch(name, seconds):
    """A program that is running already, with those it started: found by its name."""
    print("…", name, "as it is left, for %d s" % seconds, file=sys.stderr)
    mine = str(os.getpid())
    # ponytail: one of them ending meanwhile takes its processor time out of the sum;
    # count each process by itself if a program that does that is ever measured.
    pids = [int(pid) for pid in said("pgrep", "-f", name).split() if pid != mine]
    samples, started = [], time.monotonic()
    while pids and time.monotonic() - started < seconds:
        now = used(pids)
        if now:
            samples.append((time.monotonic() - started, *now))
        time.sleep(0.25)
    memory, share = settled(samples, 0)
    return {
        "what": "%s, as it was left (%d processes)" % (name, len(pids)),
        "memory": memory,
        "most": max((sample[1] for sample in samples), default=0) / 1e6,
        "share": share,
        "passed": bool(samples),
    }


def machine():
    """The system, the processor and the memory, as the system names them."""
    if sys.platform == "darwin":
        system = "macOS " + platform.mac_ver()[0]
        processor = said("sysctl", "-n", "machdep.cpu.brand_string")
        memory = int(said("sysctl", "-n", "hw.memsize") or 0)
    else:
        system = platform.system() + " " + platform.release()
        named = re.search(r"model name\s*:\s*(.+)", pathlib.Path("/proc/cpuinfo").read_text())
        processor = named[1] if named else platform.machine()
        memory = os.sysconf("SC_PHYS_PAGES") * os.sysconf("SC_PAGE_SIZE")
    return "%s, %s, %.0f GB" % (system, processor or platform.machine(), memory / 2**30)


def table(rows):
    """The rows as a table of Markdown; a cell for what was not measured stays empty."""
    columns = [
        ("what", "What", "%s"),
        ("frame", "Window drawn after", "%.2f s"),
        ("items", "Something to pick after", "%.2f s"),
        ("memory", "Memory", "%.0f MB"),
        ("most", "At most", "%.0f MB"),
        ("share", "Of a processor", "%.1f %%"),
        ("played", "Frames played", "%s"),
        ("drawn", "Between frames of the window", "%s"),
    ]
    out = ["| " + " | ".join(title for _, title, _ in columns) + " |", "|" + "---|" * len(columns)]
    for row in rows:
        cells = [form % row[key] if row.get(key) is not None else "" for key, _, form in columns]
        if not row["passed"]:
            cells[0] += " (the run failed)"
        out.append("| " + " | ".join(cells) + " |")
    return "\n".join(out)


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--folder", help="a folder for Blit to list")
    parser.add_argument("--play", action="append", default=[], help="a file for Blit to play")
    parser.add_argument("--server", help="a Jellyfin server's address, for Blitfin")
    parser.add_argument("--user", help="who signs in there; the password in BLITFIN_PASSWORD")
    parser.add_argument("--open", default="end left enter", help="keys from home to a library")
    parser.add_argument("--item", help="part of the name of something there to play")
    parser.add_argument("--other", help="part of the name of another program, running")
    parser.add_argument("--seconds", type=int, default=20, help="how long a run takes")
    parser.add_argument("--debug", action="store_true", help="take the debug builds")
    args = parser.parse_args()
    if bool(args.server) != bool(args.user):
        sys.exit("--server and --user go together")

    seconds = args.seconds
    built = pathlib.Path("target", "debug" if args.debug else "release")
    build = ["cargo", "build", "-q", "-p", "blit", "-p", "blitfin"]
    subprocess.run(build if args.debug else [*build, "--release"], check=True)
    blit, blitfin = str(built / "blit"), str(built / "blitfin")

    rows = []
    if args.other:
        rows.append(watch(args.other, seconds))
    if args.folder or args.play:
        # Not measured: what the program loads is at hand afterwards.
        run("Blit, once", [blit, args.folder or args.play[0]], 2)
    if args.folder:
        rows.append(run("Blit, its list, left alone", [blit, args.folder], seconds))
    for file in args.play:
        rows.append(run("Blit playing %s" % pathlib.Path(file).name, [blit, file], seconds))
    if args.server:
        scratch = tempfile.mkdtemp(prefix="blitfin-bench-")
        env = {
            "BLITFIN_SECRETS": "file",
            "BLITFIN_CONFIG_DIR": scratch + "/settings",
            "BLITFIN_CACHE_DIR": scratch + "/cache",
        }
        try:
            # Not measured: signs in, and fetches the pictures of home once.
            run("Blitfin signing in", [blitfin, "--server", args.server, "--user", args.user], 6, env)
            rows.append(run("Blitfin at home, left alone", [blitfin], seconds, env))
            anew = "Blitfin at home, drawn anew for every frame"
            rows.append(run(anew, [blitfin, "--frames"], seconds, env))
            # Down a page and up again, four times a second, for as long as the run lasts
            # after the library has opened.
            pages = max(1, int((seconds / 2 - 2.5) / 0.5))
            keys = " ".join([args.open, "wait:1.5", *["pagedown wait:0.25"] * pages, *["pageup wait:0.25"] * pages])
            paging = [blitfin, "--frames", "--keys", keys]
            rows.append(run("Blitfin paging through a library, drawn the same", paging, seconds, env))
            if args.item:
                playing = [blitfin, "--item", args.item]
                rows.append(run("Blitfin playing %s" % args.item, playing, seconds, env))
        finally:
            # The sign-in is among the settings.
            shutil.rmtree(scratch, ignore_errors=True)
    if not rows:
        sys.exit("nothing to measure: see --help")

    commit = said("git", "rev-parse", "--short", "HEAD") or "no commit"
    changed = " with changes not committed" if said("git", "status", "--porcelain") else ""
    today = datetime.date.today().isoformat()
    text = "\n".join([
        "# %s: %s" % (today, machine()),
        "",
        "`tools/bench/bench.py` at `%s`%s, the %s builds. Each row is one scripted run of"
        % (commit, changed, "debug" if args.debug else "release"),
        "%d seconds without sound, measured over its second half; docs/decisions/0054 says" % seconds,
        "what the columns are.",
        "",
        table(rows),
        "",
    ])
    out = pathlib.Path("docs", "bench")
    out.mkdir(parents=True, exist_ok=True)
    name = "%s-%s-%s" % (today, "macos" if sys.platform == "darwin" else sys.platform, platform.machine())
    file, again = out / (name + ".md"), 1
    while file.exists():
        again += 1
        file = out / ("%s-%d.md" % (name, again))
    file.write_text(text)
    print(text)
    print("written to", file, file=sys.stderr)


if __name__ == "__main__":
    main()
