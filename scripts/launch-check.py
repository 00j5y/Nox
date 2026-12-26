#!/usr/bin/env python3
"""Counts the launches where the closed notch shows out of its place.

For the disposable Macs of the workflow only: it opens and closes Nox many
times. Two builds take turns in the same session, then a witness that is out of
place on purpose. No eye is involved: only black pixels are counted.

Usage: launch-check.py film|stills FFMPEG OUTPUT DEADLINE BEFORE.app AFTER.app WITNESS.app
DEADLINE is in seconds since 1970. No block of launches starts if it cannot end by then.
"""
import csv
import pathlib
import re
import statistics
import subprocess
import sys
import tempfile
import threading
import time

NAMES = ("before", "after", "witness")
PAIRS = 10  # per block, then one witness
GOAL = 100  # launches of each build
WATCH, CYCLE = 2.75, 3.25  # seconds from one opening to its end, and to the next one
LEAST = 1.75  # the panel shrinks about 1.5 s after the notch appears
AWAY = 0.35  # an empty place this long separates two launches
LOOPS = 3  # screenshots taken side by side
# The part of a 1024 x 768 screen under study. The closed notch is 104 x 22.
SCREEN = (1024, 768)
W, H = 560, 240
MID = W // 2
CROP = f"crop={W}:{H}:{SCREEN[0] // 2 - MID}:0,format=gray"
BLACK = bytes(level < 24 for level in range(256))
CORE = 80 * 12  # pixels in the middle of the closed notch
SHAPE = 1400  # black pixels, about two thirds of the closed notch


class Frame:
    """Where the notch is in one picture: home, shifted or gone."""

    def __init__(self, pixels, empty):
        dots = pixels.translate(BLACK)
        core = sum(dots[y * W + MID - 40 : y * W + MID + 40].count(1) for y in range(2, 14))
        self.shift = None
        self.state = "home"
        if core >= 0.9 * CORE:
            return
        self.state = "gone"
        new = int.from_bytes(dots, "big") & ~int.from_bytes(empty or bytes(W * H), "big")
        dots = new.to_bytes(W * H, "big")
        if empty and dots.count(1) >= SHAPE:
            rows = [y for y in range(H) if dots[y * W : (y + 1) * W].count(1) > 8]
            columns = [x for x in range(W) if dots[x::W].count(1) > 8]
            if rows and columns:
                self.state = "shifted"
                self.shift = ((columns[0] + columns[-1] + 1) // 2 - MID, rows[0])


def decode(ffmpeg, source, options=()):
    """Yields the time and the pixels of each picture, without adding or dropping any."""
    with tempfile.TemporaryFile() as log:
        run = subprocess.Popen(
            [ffmpeg, "-hide_banner", "-nostdin", *options, "-i", source, "-vf", f"showinfo,{CROP}",
             "-fps_mode", "passthrough", "-f", "rawvideo", "-"],
            stdout=subprocess.PIPE, stderr=log)
        frames = []
        while len(pixels := run.stdout.read(W * H)) == W * H:
            frames.append(pixels)
            if len(frames) == 1:
                empty = pixels.translate(BLACK)
            frames[-1] = Frame(pixels, empty)
        code = run.wait()
        log.seek(0)
        text = log.read().decode(errors="replace")
    times = [float(t) for t in re.findall(r"showinfo.* pts_time:\s*([\d.]+)", text)]
    size = f"s:{SCREEN[0]}x{SCREEN[1]}"
    if code or not frames or len(times) != len(frames) or size not in text:
        raise SystemExit(f"Cannot read {source}: exit {code}, {len(frames)} pictures\n{text[-800:]}")
    return times, frames


def launches(times, frames):
    """Cuts a film into launches. Only an empty place for a while ends one."""
    found, last = [], None
    for i, (now, frame) in enumerate(zip(times, frames)):
        if frame.state == "gone":
            continue
        if last is None or now - last_end(times, frames, last) >= AWAY:
            found.append([i, i])
        found[-1][1] = last = i
    return found


def last_end(times, frames, i):
    """A picture stays on screen until the next one: a still screen films nothing."""
    return times[i + 1] if i + 1 < len(times) else times[i]


def study(times, frames, first, last):
    """One launch in a film."""
    start, end = times[first], last_end(times, frames, last)
    # Cadence while something moves, from the first picture to the shrunken panel.
    moving = [t for t in times[first : last + 1] if t - start <= LEAST]
    gaps = [b - a for a, b in zip(moving, moving[1:])]
    return {
        "valid": end - start >= LEAST,
        "watched": round(end - start, 3),
        "pictures": last + 1 - first,
        "median_gap_ms": round(1000 * statistics.median(gaps), 1) if gaps else "",
        "longest_gap_ms": round(1000 * max(gaps), 1) if gaps else "",
        "cases": [i for i in range(first, last + 1) if frames[i].state != "home"],
    }


def command(*args):
    subprocess.run(args, check=True, stdout=subprocess.DEVNULL)


def running():
    return subprocess.run(["pgrep", "-x", "Nox"], stdout=subprocess.DEVNULL).returncode == 0


def close():
    subprocess.run(["pkill", "-x", "Nox"], check=False)
    limit = time.monotonic() + 5
    while running():
        if time.monotonic() > limit:
            raise SystemExit("Nox does not close")
        time.sleep(0.02)


def pause(until):
    time.sleep(max(0, until - time.monotonic()))


def cycle(app, during=None):
    """Opens the app as a user does, waits, then closes it."""
    start = time.monotonic()
    command("open", app)
    if during:
        during(start)
    pause(start + WATCH)
    if not running():
        raise SystemExit(f"{app} is not running")
    close()
    pause(max(start + CYCLE, time.monotonic() + AWAY + 0.1))


class Check:
    def __init__(self, view, ffmpeg, out, apps):
        self.view, self.ffmpeg, self.out = view, ffmpeg, pathlib.Path(out)
        self.apps = dict(zip(NAMES, apps))
        self.rows, self.void, self.block = [], 0, 0
        self.out.mkdir(parents=True, exist_ok=True)
        self.work = pathlib.Path(tempfile.mkdtemp())

    def keep(self, row, source, at):
        """The picture of a case, with the one before and the one after."""
        saved = sum(r["build"] == row["build"] and bool(r["cases"]) for r in self.rows)
        if saved > (3 if row["build"] == "witness" else 60):
            return
        for i in at:
            name = f"{row['build']}-{row['block']:02}-{row['launch']:02}-{i:05}.png"
            if self.view == "stills":
                (self.out / name).write_bytes((source / f"{i:05}.png").read_bytes())
            else:
                command(self.ffmpeg, "-v", "error", "-nostdin", "-i", source, "-vf",
                        f"select=eq(n\\,{i})", "-frames:v", "1", self.out / name)

    def add(self, place, build, row, frames, source):
        row = {"block": self.block, "launch": place, "build": build, **row}
        cases = row["cases"]
        row["shifted"] = sum(frames[i].state == "shifted" for i in cases)
        row["gone"] = len(cases) - row["shifted"]
        row["shift"] = " ".join(sorted({"%d,%d" % frames[i].shift for i in cases if frames[i].shift}))
        self.rows.append(row)
        if cases:
            around = {i + d for i in cases[:2] for d in (-1, 0, 1)}
            self.keep(row, source, sorted(i for i in around if 0 <= i < len(frames)))

    def film(self, order):
        path = self.work / "launches.mov"
        path.unlink(missing_ok=True)
        length = int(2.5 + CYCLE * len(order) + 4)
        camera = subprocess.Popen(["screencapture", "-v", "-V", str(length), path])
        time.sleep(2.5)
        for build in order:
            cycle(self.apps[build])
        if camera.wait(timeout=length + 30):
            raise SystemExit("The film failed")
        times, frames = decode(self.ffmpeg, path)
        found = launches(times, frames)
        if len(found) != len(order):
            # Nothing tells which launch is missing, so none of them counts.
            print(f"block {self.block}: {len(found)} launches on film, not {len(order)}, left out")
            self.void += 1
            path.rename(self.out / f"left-out-{self.block:02}.mov")
            return
        for place, (build, (first, last)) in enumerate(zip(order, found), 1):
            self.add(place, build, study(times, frames, first, last), frames, path)

    def stills(self, order):
        folder = pathlib.Path(tempfile.mkdtemp(dir=self.work))
        command("screencapture", "-x", folder / "empty.png")
        shots = []  # launch, start, end, path

        def shoot(place, start, loop):
            pause(start + 0.8 + loop * 0.05)
            while time.monotonic() < start + WATCH - 0.1:
                path, at = folder / f"{place}-{loop}-{len(shots)}.png", time.monotonic()
                code = subprocess.run(["screencapture", "-x", path], check=False).returncode
                shots.append((place, at, time.monotonic(), path if code == 0 else None))

        for place, build in enumerate(order, 1):
            def during(start, place=place):
                loops = [threading.Thread(target=shoot, args=(place, start, n)) for n in range(LOOPS)]
                for loop in loops:
                    loop.start()
                for loop in loops:
                    loop.join()

            cycle(self.apps[build], during)
        if any(shot[3] is None for shot in shots):
            raise SystemExit("A screenshot failed")
        shots.sort(key=lambda shot: shot[:2])
        (folder / "empty.png").rename(folder / "00000.png")
        for i, shot in enumerate(shots, 1):
            shot[3].rename(folder / f"{i:05}.png")
        frames = decode(self.ffmpeg, folder / "%05d.png")[1]
        if len(frames) != len(shots) + 1:
            raise SystemExit("A screenshot is missing")
        for place, build in enumerate(order, 1):
            mine = [i for i, shot in enumerate(shots, 1) if shot[0] == place]
            home = [i for i in mine if frames[i].state == "home"]
            seen = min((shots[i - 1][2] for i in home), default=float("inf"))
            cases = [i for i in mine if frames[i].state == "shifted"
                     or frames[i].state == "gone" and shots[i - 1][1] > seen]
            starts = [shots[i - 1][1] for i in mine]
            gaps = [b - a for a, b in zip(starts, starts[1:])]
            self.add(place, build, {
                "valid": bool(home) and home[-1] == mine[-1] and len(mine) >= 3,
                "watched": round(starts[-1] - starts[0], 3) if mine else 0,
                "pictures": len(mine),
                "median_gap_ms": round(1000 * statistics.median(gaps), 1) if gaps else "",
                "longest_gap_ms": round(1000 * max(gaps), 1) if gaps else "",
                "cases": sorted(cases),
            }, frames, folder)
        for path in folder.iterdir():
            path.unlink()

    def run(self, deadline):
        close()
        for app in self.apps.values():
            cycle(app)  # the first opening of a new app is slower, and not counted
        spent = CYCLE * (2 * PAIRS + 1) + 25
        while (self.block - self.void) * PAIRS < GOAL and time.time() + spent < deadline:
            begin = time.time()
            self.block += 1
            pair = NAMES[:2] if self.block % 2 else NAMES[1::-1]
            getattr(self, self.view)([*pair] * PAIRS + ["witness"])
            spent = time.time() - begin + 5
            self.report()
        return self.report(True)

    def report(self, last=False):
        fields = ["block", "launch", "build", "valid", "watched", "pictures", "median_gap_ms",
                  "longest_gap_ms", "shifted", "gone", "shift"]
        with open(self.out / "launches.csv", "w", newline="") as file:
            table = csv.DictWriter(file, fields, extrasaction="ignore")
            table.writeheader()
            table.writerows(self.rows)
        lines = [f"view: {self.view}, blocks: {self.block}, left out: {self.void}", "",
                 "| build | launches | counted | pictures | launches out of place | launches gone "
                 "| median gap | longest gap |", "|---|---|---|---|---|---|---|---|"]
        good = {}
        for build in NAMES:
            every = [r for r in self.rows if r["build"] == build]
            rows = good[build] = [r for r in every if r["valid"]]
            gaps = [r["median_gap_ms"] for r in rows if r["median_gap_ms"] != ""]
            longest = [r["longest_gap_ms"] for r in rows if r["longest_gap_ms"] != ""]
            lines.append("| {} | {} | {} | {} | {} | {} | {} ms | {} ms |".format(
                build, len(every), len(rows), sum(r["pictures"] for r in rows),
                sum(r["shifted"] > 0 for r in rows), sum(r["gone"] > 0 for r in rows),
                round(statistics.median(gaps), 1) if gaps else "?", max(longest, default="?")))
        odd = [r for r in self.rows if not r["valid"] and r["build"] != "witness" and r["cases"]]
        if odd:
            lines += ["", f"{len(odd)} launches that do not count also show a case, see launches.csv."]
        caught = sum(r["shifted"] > 0 for r in good["witness"])
        proven = bool(good["witness"]) and caught >= 0.9 * len(good["witness"])
        proven = proven and bool(good["before"]) and bool(good["after"])
        lines += ["", f"Witness caught in {caught} launches out of {len(good['witness'])}. "
                  + ("The measure can be read." if proven else "THE MEASURE PROVES NOTHING.")]
        text = "\n".join(lines) + "\n"
        (self.out / "summary.md").write_text(text)
        if last:
            print(text)
        return proven


if __name__ == "__main__":
    if len(sys.argv) != 8 or sys.argv[1] not in ("film", "stills"):
        raise SystemExit(__doc__)
    check = Check(*sys.argv[1:4], sys.argv[5:])
    raise SystemExit(0 if check.run(float(sys.argv[4])) else 1)
