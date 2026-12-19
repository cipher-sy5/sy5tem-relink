# ASR bake-off — 2026-12-18

Hex 3.8.1 (`hex-bin`, aarch64), `hex model transcribe --language zh`, one
process per clip, output converted with OpenCC `s2twp` (what Hex's
"Traditional (Taiwan)" setting uses). Script: `scripts/asr-bakeoff.py`; raw
rows: `recordings/bakeoff/results.jsonl`.

Input: the three RC003 utterances from `recordings/rc003-01.wav`
(see `hardware-log.md`), cut to `recordings/clips/u{1,2,3}-raw.wav`.
GPU = Vulkan on the RTX Spark N1X; CPU = Vulkan hidden from Hex
(`VK_DRIVER_FILES=/nonexistent.json`).

Reference (assumed read verbatim):
1. 今天天氣很好，我們來測試遙控器的語音輸入。
2. 幫我 review 一下這個 pull request，順便跑一下 unit test。
3. 把 config 裡的 timeout 改成三十秒，然後 commit。

## Results

CER ignores punctuation, spaces and case. Time is wall-clock per clip and
**includes process start and model load**, so it is an upper bound; a
resident model (Hex running) is faster.

| Model | Download | CER u1 / u2 / u3 | GPU s/clip | CPU s/clip |
|---|---|---|---|---|
| **Qwen3-ASR 1.7B** (`qwen3_asr_1_7b`) | 2.19 GB | **0 / 0 / 0** | 1.2–1.3 | 2.0–2.1 |
| Cohere Transcribe 2 (`cohere_transcribe_2`) | 2.35 GB | 0.11 / 0 / 0.07 | 1.0–2.2 | 1.3–1.5 |
| Qwen3-ASR 0.6B (`qwen3_asr06_b`) | 0.85 GB | 0.16 / 0 / 0.28 | 0.9 | 1.0–1.1 |
| Whisper large-v3-turbo (`whisper_large_v3_turbo`) | 0.89 GB | 0.16 / 0 / 0.07–0.17 | 1.4–17.8 | 16.8–16.9 |
| Cohere Transcribe 2 Nano (`cohere_transcribe_2_nano`) | 0.53 GB | 0.11 / 0 / 0.66 | 0.5–1.6 | 0.5 |
| Nemotron 3.5 ASR (`nemotron_3_5_asr`) | 0.75 GB | 0.16 / 0.31 / 0.69 | 0.9–1.3 | 0.5 |

Typical errors:
- 遙控器 -> 有空氣 / 要空氣 (Qwen 0.6B, Whisper, Nemotron).
- Code-switched English in u3: timeout -> time / Tanout / 貪傲,
  commit -> 扛 meat / 扛蜜特 / count meet.
- Cohere adds a leading word (因為 / 即使) on u1 and writes 30 for 三十
  (the latter is scored as an error but is acceptable output).

Notes:
- All models emit Simplified Chinese; `s2twp` is required (Hex applies it
  when `chinese_script` is Traditional (Taiwan); it is `simplified` now).
- Peak-normalising the clips (+11 to +17 dB) changed nothing for Qwen3-ASR
  0.6B, so the RC003's low level is not limiting accuracy.
- Whisper's ~17 s on two clips is unexplained (no GPU failure recorded in
  Hex settings); not investigated since Whisper is not a front-runner.
- The first Vulkan use compiles shaders (4.3 s once).

## Conclusion and limits

Qwen3-ASR 1.7B is the clear front-runner: exact on all three clips, including
the code-switched coding terms, within the 2 s target even on CPU with load
included. Cohere Transcribe 2 is the runner-up.

Limits: one speaker, one quiet room, three scripted utterances. Confirm on a
larger and less scripted set (short commands, fast speech, file names,
English-heavy sentences) during the end-to-end test.

## Decision (2026-12-18)

The owner chose **Qwen3-ASR 1.7B as the single model**; no second model is
kept. Hex's selected model is `qwen3_asr_1_7b` with language `zh`; the other
five bake-off models were removed (`hex model remove`). Breeze-ASR-25 and
SenseVoiceSmall (see `asr-models-survey.md`) were not tried.
