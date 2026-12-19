#!/usr/bin/env python3
"""Compare Hex speech models on the RC003 clips.

For each model and device it times `hex model check` (load + prewarm) and
`hex model transcribe` per clip (load + inference), converts the transcript
with OpenCC s2twp (what Hex's "Traditional (Taiwan)" uses), and scores the
character error rate against the scripted reference.

Usage: python3 -I scripts/asr-bakeoff.py --models m1,m2 --devices gpu,cpu
"""

import argparse
import json
import os
import subprocess
import sys
import time
import unicodedata
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CLIPS = ROOT / "recordings" / "clips"
OUT = ROOT / "recordings" / "bakeoff"

# Sentences the speaker was asked to read in recordings/rc003-01.wav.
REFERENCE = {
    "u1": "今天天氣很好，我們來測試遙控器的語音輸入。",
    "u2": "幫我 review 一下這個 pull request，順便跑一下 unit test。",
    "u3": "把 config 裡的 timeout 改成三十秒，然後 commit。",
}

# Hide Vulkan so Hex can only see the CPU (verified with `hex model devices`).
CPU_ENV = {"VK_DRIVER_FILES": "/nonexistent.json", "VK_ICD_FILENAMES": "/nonexistent.json"}


def run(cmd, env_extra=None, stdin=None):
    env = dict(os.environ, LANG="C", **(env_extra or {}))
    start = time.monotonic()
    proc = subprocess.run(cmd, capture_output=True, text=True, env=env, input=stdin)
    return proc, time.monotonic() - start


def s2twp(text):
    proc, _ = run(["opencc", "-c", "s2twp.json"], stdin=text)
    if proc.returncode != 0:
        raise RuntimeError(f"opencc failed: {proc.stderr.strip()}")
    return proc.stdout.strip()


def normalise(text):
    text = unicodedata.normalize("NFKC", text).lower()
    return [c for c in text if not unicodedata.category(c).startswith(("P", "Z", "S"))]


def cer(ref, hyp):
    r, h = normalise(ref), normalise(hyp)
    prev = list(range(len(h) + 1))
    for i, rc in enumerate(r, 1):
        cur = [i]
        for j, hc in enumerate(h, 1):
            cur.append(min(prev[j] + 1, cur[j - 1] + 1, prev[j - 1] + (rc != hc)))
        prev = cur
    return prev[-1] / max(1, len(r))


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--models", required=True)
    ap.add_argument("--devices", default="gpu")
    ap.add_argument("--variants", default="raw,norm")
    args = ap.parse_args()

    OUT.mkdir(parents=True, exist_ok=True)
    results = OUT / "results.jsonl"
    with results.open("a", encoding="utf-8") as log:
        for model in args.models.split(","):
            for device in args.devices.split(","):
                env = CPU_ENV if device == "cpu" else None
                proc, load = run(["hex", "model", "check", model, "--language", "zh"], env)
                if proc.returncode != 0:
                    print(f"{model} {device}: check failed: {proc.stderr.strip() or proc.stdout.strip()}", file=sys.stderr)
                    continue
                for variant in args.variants.split(","):
                    for utt, ref in REFERENCE.items():
                        wav = CLIPS / f"{utt}-{variant}.wav"
                        proc, total = run(["hex", "model", "transcribe", "--model", model, "--language", "zh", str(wav)], env)
                        if proc.returncode != 0:
                            print(f"{model} {device} {wav.name}: {proc.stderr.strip() or proc.stdout.strip()}", file=sys.stderr)
                            continue
                        raw = proc.stdout.strip()
                        tw = s2twp(raw)
                        row = {
                            "model": model, "device": device, "clip": wav.name,
                            "load_s": round(load, 2), "total_s": round(total, 2),
                            "infer_s_est": round(max(0.0, total - load), 2),
                            "cer": round(cer(ref, tw), 3), "raw": raw, "s2twp": tw,
                        }
                        log.write(json.dumps(row, ensure_ascii=False) + "\n")
                        log.flush()
                        print(f"{model:26} {device:3} {wav.name:12} load={load:5.2f}s total={total:5.2f}s cer={row['cer']:.3f}  {tw}")


if __name__ == "__main__":
    main()
