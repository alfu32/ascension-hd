# Copyright (c) 2026 alfu32. All rights reserved. See LICENSE in the repository root.
"""Make the HD recordings (HD-5): cut, fade, loop, level and encode the CC0 sources into
assets/sound/, and write assets/sound/map.txt, which names the game sounds each one replaces.

The sources are the files listed in assets/sound/SOURCES.md, saved as <freesound id>.ogg in one
folder (their pages' "HQ" Ogg previews). Run in a throwaway environment with numpy, scipy and
soundfile, and ffmpeg on the path:

    python -I tools/sound/make.py <sources-dir> <public-app-dir> [--out assets/sound]

<public-app-dir> is the public game's `app/` folder at the pinned tag: its sound plan
(tools/sounds/plan.json) says which recipe made each generated sound, and its generated files
(assets/sounds/) give the level each recording is brought to.

Levels follow the public tools/sounds/level.py: K-weighted loudness (ITU-R BS.1770, no gating),
one-shots by their loudest 400 ms and loops by their mean. Each recording is brought to the
median level of the generated sounds it replaces, so HD is no louder than the community mix,
with no sample above -4.5 dBFS before encoding (the files stay under -3 dBFS after it). A sound
whose peaks would keep it more than 1 dB below its level (footsteps, hooves, blows) first goes
through a short lookahead limiter that lowers its peaks by up to 8 dB.
"""
import argparse
import json
import subprocess
import tempfile
from pathlib import Path

import numpy as np
import soundfile as sf
from scipy import ndimage, signal

RATE = 48_000
PEAK = 10 ** (-4.5 / 20)
LOOP_PAD = 4096

# One-shots: (name, source id, start s, length s, fade-out s, options).
# Options: pitch (tape-style, <1 is lower and longer), gain_db, highpass Hz.
SHOTS = [
    ("rifle.1", 410552, 0.57, 1.25, 0.5, {}),
    ("rifle.2", 386842, 0.0, 1.3, 0.5, {}),
    ("rifle.3", 46655, 0.385, 1.2, 0.5, {"highpass": 120}),
    ("musket.1", 234869, 0.58, 1.3, 0.5, {}),
    ("musket.2", 538795, 0.15, 1.3, 0.5, {}),
    ("musket.3", 675617, 0.05, 1.4, 0.6, {}),
    ("machine_gun.1", 482122, 0.18, 1.4, 0.3, {}),
    ("machine_gun.2", 239138, 0.0, 1.1, 0.25, {}),
    ("machine_gun.3", 239138, 1.13, 1.5, 0.4, {}),
    ("autocannon.1", 854186, 0.0, 1.3, 0.5, {}),
    ("autocannon.2", 854186, 0.26, 1.1, 0.5, {"pitch": 0.88}),
    ("cannon.1", 187767, 6.37, 3.2, 1.5, {}),
    ("cannon.2", 187767, 0.0, 3.2, 1.5, {}),
    ("artillery.1", 239137, 3.06, 2.6, 1.2, {}),
    ("artillery.2", 529239, 0.0, 3.0, 1.5, {}),
    ("artillery.3", 239137, 5.09, 1.8, 1.0, {}),
    ("tank_gun.1", 239135, 3.47, 2.4, 1.2, {}),
    ("tank_gun.2", 239135, 8.57, 2.3, 1.2, {}),
    ("rocket.1", 184274, 9.98, 2.0, 1.0, {}),
    ("rocket.2", 182794, 0.55, 2.2, 1.0, {}),
    ("rocket.3", 521377, 0.0, 1.4, 0.6, {}),
    ("explosion.1", 182429, 0.0, 2.2, 0.8, {}),
    ("explosion.2", 438693, 14.12, 3.0, 1.2, {}),
    ("bow.1", 394179, 0.08, 0.22, 0.08, {}),
    ("bow.2", 384917, 0.30, 0.3, 0.12, {}),
    ("crossbow.1", 163453, 0.0, 0.2, 0.08, {}),
    ("crossbow.2", 249810, 0.27, 0.5, 0.15, {}),
    ("sword.1", 471095, 0.97, 0.8, 0.35, {}),
    ("sword.2", 568790, 0.66, 0.6, 0.25, {}),
    ("sword.3", 568790, 2.31, 0.6, 0.25, {}),
    ("stab.1", 179222, 0.12, 0.45, 0.15, {}),
    ("stab.2", 179222, 0.12, 0.45, 0.15, {"pitch": 0.85}),
    ("club.1", 118513, 0.02, 0.35, 0.12, {}),
    ("club.2", 118513, 0.02, 0.35, 0.12, {"pitch": 0.8}),
    ("laser.1", 187119, 12.05, 0.45, 0.15, {}),
    ("laser.2", 187119, 17.27, 0.4, 0.15, {}),
    ("laser.3", 187119, 20.74, 0.5, 0.2, {}),
    ("plasma.1", 480872, 2.98, 0.9, 0.4, {}),
    ("plasma.2", 480872, 11.98, 0.9, 0.4, {}),
    ("plasma.3", 193427, 0.0, 0.6, 0.3, {}),
    ("hammer.1", 204946, 1.33, 0.3, 0.1, {}),
    ("hammer.2", 204946, 5.35, 0.3, 0.1, {}),
    ("hammer.3", 204946, 8.24, 0.3, 0.1, {}),
]

# Bombs: a falling whistle, then an explosion (name, whistle start s, explosion).
BOMBS = [
    ("bomb.1", 2.0, "explosion.1"),
    ("bomb.2", 6.0, "explosion.2"),
]
WHISTLE = 479924
WHISTLE_SECONDS = 1.4

# Loops: (name, source id, start s, length s with the cross-fade, cross-fade s, options).
# Options: pitch, stereo (keep both channels), quality (Vorbis q).
LOOPS = [
    ("footsteps.1", 352870, 6.0, 6.3, 0.3, {}),
    ("footsteps.2", 521587, 0.0, 4.52, 0.02, {}),
    ("hooves.1", 175356, 1.0, 4.3, 0.3, {}),
    ("hooves.2", 182504, 8.0, 6.3, 0.3, {}),
    ("wagon.1", 437085, 10.0, 6.4, 0.4, {}),
    ("wagon.2", 653091, 3.0, 6.4, 0.4, {}),
    ("truck.1", 128160, 5.0, 4.4, 0.4, {}),
    ("truck.2", 187564, 2.0, 4.4, 0.4, {}),
    ("tracks.1", 329800, 3.0, 5.5, 0.5, {}),
    ("tracks.2", 438121, 30.0, 5.5, 0.5, {}),
    ("propeller", 648720, 3.0, 4.4, 0.4, {}),
    ("jet", 189446, 4.0, 4.4, 0.4, {}),
    ("rotor", 348991, 18.0, 4.4, 0.4, {}),
    ("sail", 195193, 100.0, 8.5, 0.5, {}),
    ("oars", 249707, 6.0, 8.5, 0.5, {}),
    ("ship_engine", 264864, 10.0, 4.4, 0.4, {"pitch": 0.75}),
    ("wind", 457318, 8.0, 21.0, 1.0, {"stereo": True, "quality": 3}),
    ("waves", 241824, 60.0, 21.0, 1.0, {"stereo": True, "quality": 3}),
    ("birds", 274175, 20.0, 21.0, 1.0, {"stereo": True, "quality": 3}),
    ("forest", 385280, 40.0, 21.0, 1.0, {"stereo": True, "quality": 3}),
    ("crickets", 129678, 0.0, 15.5, 1.0, {"stereo": True, "quality": 3}),
    ("field", 240914, 30.0, 21.0, 1.0, {"stereo": True, "quality": 3}),
]

# The generated sounds each recording family replaces, by the recipe that made them (the
# public plan). Each unit's or building's sounds take the recordings in turn, starting one
# further along for each type, so neighbouring types do not sound alike.
RECIPES = {
    "fire.rifle": ["rifle.1", "rifle.2", "rifle.3"],
    "fire.musket": ["musket.1", "musket.2", "musket.3"],
    "fire.machine_gun": ["machine_gun.1", "machine_gun.2", "machine_gun.3"],
    "fire.autocannon": ["autocannon.1", "autocannon.2"],
    "fire.flak": ["autocannon.2", "autocannon.1"],
    "fire.cannon": ["cannon.1", "cannon.2"],
    "fire.artillery": ["artillery.1", "artillery.2", "artillery.3"],
    "fire.tank_gun": ["tank_gun.1", "tank_gun.2"],
    "fire.rocket": ["rocket.1", "rocket.2"],
    "fire.missile": ["rocket.2", "rocket.3", "rocket.1"],
    "fire.bomb_drop": ["bomb.1", "bomb.2"],
    "fire.bow": ["bow.1", "bow.2"],
    "fire.crossbow": ["crossbow.1", "crossbow.2"],
    "fire.laser": ["laser.1", "laser.2", "laser.3"],
    "fire.plasma": ["plasma.1", "plasma.2", "plasma.3"],
    "fight.sword_clash": ["sword.1", "sword.2", "sword.3"],
    "fight.cavalry_charge": ["sword.2", "sword.3", "sword.1"],
    "fight.spear_thrust": ["stab.1", "stab.2"],
    "fight.bayonet": ["stab.2", "stab.1"],
    "fight.club_blow": ["club.1", "club.2"],
    "move.footsteps": ["footsteps.1", "footsteps.2"],
    "move.hoofbeats": ["hooves.1", "hooves.2"],
    "move.wheels_earth": ["wagon.1", "wagon.2"],
    "move.engine_wheeled": ["truck.1", "truck.2"],
    "move.engine_tracked": ["tracks.1", "tracks.2"],
    "move.propeller": ["propeller"],
    "move.jet": ["jet"],
    "move.rotor": ["rotor"],
    "move.ship_sail": ["sail"],
    "move.ship_oars": ["oars"],
    "move.ship_engine": ["ship_engine"],
}

# Sounds outside the plan (shared activity and ambience), named directly.
DIRECT = {
    "act.hammer_wood.1": "hammer.1",
    "act.hammer_wood.2": "hammer.2",
    "act.hammer_wood.3": "hammer.3",
    "act.drop_impact.1": "explosion.1",
    "act.drop_impact.2": "explosion.2",
    "ambient.wind": "wind",
    "ambient.waves": "waves",
    "ambient.birds": "birds",
    "ambient.forest": "forest",
    "ambient.crickets": "crickets",
    "ambient.field_rustle": "field",
}


def biquad_shelf(fs, f0=1681.974, gain_db=3.999843, q=0.7071752):
    a = 10 ** (gain_db / 40)
    w = 2 * np.pi * f0 / fs
    alpha = np.sin(w) / (2 * q)
    c = np.cos(w)
    b = [a * ((a + 1) + (a - 1) * c + 2 * np.sqrt(a) * alpha), -2 * a * ((a - 1) + (a + 1) * c),
         a * ((a + 1) + (a - 1) * c - 2 * np.sqrt(a) * alpha)]
    d = [(a + 1) - (a - 1) * c + 2 * np.sqrt(a) * alpha, 2 * ((a - 1) - (a + 1) * c),
         (a + 1) - (a - 1) * c - 2 * np.sqrt(a) * alpha]
    return np.array(b) / d[0], np.array(d) / d[0]


def biquad_highpass(fs, f0=38.13547, q=0.5003270):
    w = 2 * np.pi * f0 / fs
    alpha = np.sin(w) / (2 * q)
    c = np.cos(w)
    b = [(1 + c) / 2, -(1 + c), (1 + c) / 2]
    d = [1 + alpha, -2 * c, 1 - alpha]
    return np.array(b) / d[0], np.array(d) / d[0]


def loudness(x, fs, loop):
    """K-weighted loudness, LUFS without gating: a loop's mean, a one-shot's loudest 400 ms.
    x: (channels, samples)."""
    p = np.zeros(x.shape[1])
    for ch in x:
        y = signal.lfilter(*biquad_shelf(fs), ch)
        y = signal.lfilter(*biquad_highpass(fs), y)
        p += y * y
    if loop or len(p) <= int(0.4 * fs):
        mean = float(np.mean(p))
    else:
        w, hop = int(0.4 * fs), int(0.1 * fs)
        c = np.concatenate([[0.0], np.cumsum(p)])
        mean = max(float(c[i + w] - c[i]) / w for i in range(0, len(p) - w + 1, hop))
    return -0.691 + 10 * np.log10(mean + 1e-20)


def read(sources, sid, stereo, pitch):
    """A source at RATE / pitch, so that played at RATE it is `pitch` times higher and faster;
    (channels, samples), mono unless `stereo`."""
    x, fs = sf.read(sources / f"{sid}.ogg", always_2d=True)
    x = x.T
    if not stereo or x.shape[0] == 1:
        x = x.mean(axis=0, keepdims=True)
    if stereo and x.shape[0] == 1:
        x = np.repeat(x, 2, axis=0)
    target = int(round(RATE / pitch))
    g = np.gcd(target, fs)
    return signal.resample_poly(x, target // g, fs // g, axis=1)


def cut(x, start, length, pitch):
    a = int(round(start / pitch * RATE))
    n = int(round(length / pitch * RATE))
    y = x[:, a:a + n]
    if y.shape[1] < n:
        y = np.pad(y, ((0, 0), (0, n - y.shape[1])))
    return y.copy()


def fade(x, fade_in, fade_out):
    n = x.shape[1]
    i = max(1, int(fade_in * RATE))
    o = min(n, max(1, int(fade_out * RATE)))
    x[:, :i] *= np.sin(np.linspace(0, np.pi / 2, i)) ** 2
    x[:, n - o:] *= np.cos(np.linspace(0, np.pi / 2, o)) ** 2
    return x


def highpass(x, hz):
    b, a = signal.butter(2, hz / (RATE / 2), "highpass")
    return signal.lfilter(b, a, x, axis=1)


def make_loop(x, xfade):
    """A seamless loop from x: its last `xfade` seconds cross-fade (equal power) into its first."""
    n = int(round(xfade * RATE))
    if n < 2:
        return fade(x, 0.002, 0.002)
    body = x[:, n:].copy()
    w = np.sin(np.linspace(0, np.pi / 2, n)) ** 2
    body[:, -n:] = x[:, -n:] * np.sqrt(1 - w) + x[:, :n] * np.sqrt(w)
    return body


def community_level(community, names, loop):
    levels = []
    for name in names:
        y, fs = sf.read(community / f"{name}.ogg", always_2d=True)
        levels.append(loudness(y.T, fs, loop))
    return float(np.median(levels))


def build_map(plan_path, community):
    plan = json.load(open(plan_path))
    groups = {}
    for entry in plan:
        if entry.get("kind") != "synth" or entry["recipe"] not in RECIPES:
            continue
        name = entry["name"]
        parts = name.split(".")
        owner = ".".join(parts[:2])
        event = parts[2]
        groups.setdefault((entry["recipe"], event), {}).setdefault(owner, []).append(name)
    mapping = {}
    for (recipe, _event), owners in sorted(groups.items()):
        recordings = RECIPES[recipe]
        for turn, owner in enumerate(sorted(owners)):
            for k, name in enumerate(sorted(owners[owner])):
                mapping[name] = recordings[(turn + k) % len(recordings)]
    mapping.update(DIRECT)
    known = {p.stem for p in community.glob("*.ogg")}
    missing = sorted(set(mapping) - known)
    assert not missing, f"not sounds of the game: {missing}"
    return dict(sorted(mapping.items()))


def encode(x, out, loop_points, quality):
    with tempfile.TemporaryDirectory() as tmp:
        wav = Path(tmp) / "x.wav"
        sf.write(wav, np.round(x.T * 32767).astype("<i2"), RATE, subtype="PCM_16")
        tags = []
        if loop_points:
            tags = ["-metadata", f"LOOPSTART={loop_points[0]}",
                    "-metadata", f"LOOPLENGTH={loop_points[1]}"]
        subprocess.run(["ffmpeg", "-nostdin", "-loglevel", "error", "-y", "-i", str(wav),
                        "-ac", str(x.shape[0]), "-ar", str(RATE), "-c:a", "libvorbis",
                        "-q:a", str(quality), "-fflags", "+bitexact", "-flags:a", "+bitexact",
                        "-map_metadata", "-1", *tags, str(out)], check=True)


def limit(x, reduce_db):
    """Lowers the peaks of x by `reduce_db`: a 2 ms lookahead, 60 ms release peak limiter."""
    level = np.max(np.abs(x), axis=0)
    threshold = np.max(level) * 10 ** (-reduce_db / 20)
    look = int(0.002 * RATE)
    need = ndimage.minimum_filter1d(np.minimum(1.0, threshold / np.maximum(level, 1e-12)),
                                    size=2 * look + 1)
    release = 1 - np.exp(-1 / (0.06 * RATE))
    gain = np.empty_like(need)
    g = 1.0
    for i, n in enumerate(need):
        g = n if n < g else g + (n - g) * release
        gain[i] = g
    gain = ndimage.uniform_filter1d(gain, size=look)
    return x * gain


def peak_limited(x, loop, target):
    """The gain that brings x to `target`, or as near as its peaks allow; and its level then."""
    before = loudness(x, RATE, loop)
    gain = min(10 ** ((target - before) / 20), PEAK / (np.max(np.abs(x)) or 1))
    return gain, before + 20 * np.log10(gain)


def level_and_write(x, name, loop, target, out_dir, quality):
    gain, after = peak_limited(x, loop, target)
    if target - after > 1.0:
        x = limit(x, min(target - after + 0.5, 8.0))
        gain, after = peak_limited(x, loop, target)
    y = x * gain
    points = None
    if loop:
        n = y.shape[1]
        y = np.concatenate([y[:, n - LOOP_PAD:], y, y[:, :LOOP_PAD]], axis=1)
        points = (LOOP_PAD, n)
    encode(y, out_dir / f"{name}.ogg", points, quality)
    return after


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("sources", type=Path)
    ap.add_argument("public", type=Path)
    ap.add_argument("--out", type=Path, default=Path("assets/sound"))
    args = ap.parse_args()
    community = args.public / "assets/sounds"
    mapping = build_map(args.public / "tools/sounds/plan.json", community)
    serves = {}
    for name, rec in mapping.items():
        serves.setdefault(rec, []).append(name)
    args.out.mkdir(parents=True, exist_ok=True)
    for old in args.out.glob("*.ogg"):
        old.unlink()
    report = []
    made = {}
    for name, sid, start, length, fade_out, opt in SHOTS:
        pitch = opt.get("pitch", 1.0)
        x = cut(read(args.sources, sid, False, pitch), start, length, pitch)
        x = highpass(x, opt.get("highpass", 30))
        made[name] = fade(x, 0.003, fade_out / pitch)
    for name, whistle_start, boom in BOMBS:
        w = cut(read(args.sources, WHISTLE, False, 1.0), whistle_start, WHISTLE_SECONDS, 1.0)
        w = fade(highpass(w, 30), 0.4, 0.15)
        b = made[boom]
        w *= 0.35 * np.max(np.abs(b)) / (np.max(np.abs(w)) or 1)
        lead = int((WHISTLE_SECONDS - 0.1) * RATE)
        x = np.zeros((1, lead + b.shape[1]))
        x[:, :w.shape[1]] += w
        x[:, lead:] += b
        made[name] = x
    for name, x in made.items():
        if name not in serves:
            continue
        target = community_level(community, serves[name], False)
        after = level_and_write(x, name, False, target, args.out, 4)
        report.append((name, "once", target, after, len(serves[name])))
    for name, sid, start, length, xfade, opt in LOOPS:
        pitch = opt.get("pitch", 1.0)
        stereo = opt.get("stereo", False)
        x = cut(read(args.sources, sid, stereo, pitch), start, length, pitch)
        x = make_loop(highpass(x, 30), xfade / pitch)
        target = community_level(community, serves[name], True)
        after = level_and_write(x, name, True, target, args.out, opt.get("quality", 4))
        report.append((name, "loop", target, after, len(serves[name])))
    with open(args.out / "map.txt", "w") as f:
        f.write("# Which HD recording plays in place of which generated sound (HD-5).\n")
        f.write("# Made by tools/sound/make.py from the public sound plan at the pinned tag.\n")
        f.write("# <game sound name> <recording in assets/sound/, without .ogg>\n")
        for name, rec in mapping.items():
            f.write(f"{name} {rec}\n")
    print(f"{'recording':16} {'kind':5} {'community':>9} {'HD':>7}  names")
    for name, kind, target, after, count in report:
        print(f"{name:16} {kind:5} {target:9.1f} {after:7.1f}  {count}")
    print(f"{len(mapping)} sounds replaced by {len(report)} recordings")


if __name__ == "__main__":
    main()
