# Mandarin–English code-switching ASR: model survey — 2026-12-18

Web survey plus Hugging Face API checks. Vendor numbers are marked as such;
there is no public leaderboard for Mandarin–English code-switching (the Open
ASR Leaderboard multilingual track has no Chinese), so our own recordings
(`asr-bakeoff.md`) remain the deciding evidence.

## Candidates

| Model | Params / license | Runs in Hex? | Evidence for zh–en / Taiwan |
|---|---|---|---|
| **Qwen3-ASR 1.7B** (Alibaba, 2026-01) | 2.35 B, Apache-2.0 | yes, built in | Our bake-off: 0 CER on all 3 clips. Third-party Cantonese eval: best on Cantonese–English code-switching (15.38 vs SenseVoice 20.49). FireRed's table: Mandarin avg CER 3.76. |
| **Breeze-ASR-25** (MediaTek Research, 2025-07) | 1.54 B (Whisper large-v2 fine-tune), Apache-2.0 | likely: transcribe.cpp GGUF exists (`myflow-ai/Breeze-ASR-25-gguf`, Q5_K_M 1.16 GB), architecture `whisper` is importable | Built for Taiwanese Mandarin and zh–en code-switching. Model card: ML-lecture-2021 (code-switch) WER 4.98 vs Whisper-large-v2 6.13; ASCEND mixed 17.74 vs 21.14. Vendor figures. |
| Cohere Transcribe 2 | Hex built-in | yes | Our bake-off: runner-up (extra leading word, 30 for 三十). |
| SenseVoiceSmall (FunAudioLLM) | small, license "other" (FunASR model license) | likely: `handy-computer/SenseVoiceSmall-gguf`, architecture `sensevoice` is importable | Fast, older; behind Qwen3-ASR on Cantonese–English. |
| FireRedASR2-AED / -LLM (Xiaohongshu, 2026-03) | ~1.1 B (AED), Apache-2.0 | no (not a transcribe.cpp family) | Vendor: Mandarin avg CER 2.89 (LLM) / 3.05 (AED) vs Qwen3-ASR 3.76. Code-switching claimed but no dedicated test set. ONNX/GGUF community ports exist. |
| Fun-ASR-Nano-2512 (Alibaba) | Apache-2.0 | unclear: GGUF exists for transcribe.cpp, but Hex's import list does not name a FunASR architecture | Trained with synthetic zh–en code-switch text. Vendor: Mandarin avg CER 4.55 (FireRed's table). |
| MiMo-V2.5-ASR (Xiaomi, 2026-04) | 7.62 B, MIT | no (PyTorch/transformers only) | Explicitly targets zh–en code-switching, dialects, songs; no language tag needed. Too large for a resident dictation model next to the local LLM; latency on N1X unknown. |
| Qwen-Audio-3.1-ASR (Alibaba, 2026-10) | — | no | Trackers claim Apache-2.0 weights, but the Hugging Face API shows no ASR repo (only `FunAudioLLM/Qwen-Audio-3.1-Jev*`, audio classification, CC-BY-NC-SA). Treat as API-only. |

Hex's import accepts GGUF architectures `parakeet`, `whisper`, `qwen3_asr`,
`cohere_asr`, `cohere_v2`, `gigaam`, `sensevoice`, `granite_speech5_ctc`
(Hex `docs/cli.md`). Import of Breeze-ASR-25 and SenseVoiceSmall is
expected to work but has not been tried.

## Recommendation

1. Keep **Qwen3-ASR 1.7B** as the default: best evidence, native in Hex,
   Apache-2.0, actively maintained, already exact on our clips.
2. Add **Breeze-ASR-25** to the bake-off: the only model tuned for Taiwanese
   Mandarin accent and zh–en lecture-style code-switching. Risk: Whisper
   family (our Whisper large-v3-turbo run had unexplained ~17 s clips).
3. Optionally add **SenseVoiceSmall** as a fast fallback.
4. FireRedASR2 and MiMo-V2.5-ASR matter only if we leave Hex and run our own
   ASR runtime; revisit then.
5. Grow the test set (about 20 natural utterances: short commands, fast
   speech, file and function names, English-heavy sentences) before
   locking the choice.

## Qwen line check (2026-12-18)

Hugging Face API (`author=Qwen`) and ModelScope API, checked directly:
- Newest open-weight Qwen ASR is still **Qwen3-ASR 0.6B / 1.7B** (2026-01-28).
  `Qwen3-ASR-{0.6B,1.7B}-hf` (2026-06-26) is the transformers-native
  packaging of the same model family (`library_name: transformers`), not a new
  model.
- **Qwen-Audio-3.1** (ASR, TTS, Realtime; announced 2026-09) is hosted only
  (Alibaba Cloud Model Studio); no repo on Hugging Face or ModelScope.
  Conflicts with the offline goal.
- Qwen3-Omni-30B-A3B (2025-09) can transcribe but is a 30B any-to-any model,
  older, and not suited to a resident dictation engine.

## Model file provenance (2026-12-18)

Verified for the files in use:
- `hex-bin` 3.8.1: signed Omarchy package (`Validated By: Signature`,
  pacman `SigLevel = Required`), `pacman -Qkk` shows 0 altered files.
- Hex pins every catalog model by repository, revision and SHA-256
  (`src/transcription/artifacts.rs`, `models.rs`).
- `Qwen3-ASR-1.7B-Q8_0.gguf`: local `sha256sum` = Hex pin = Hugging Face LFS
  oid at `handy-computer/Qwen3-ASR-1.7B-gguf@0e0a596e`
  (`9a0d8179…26b7`, 2,185,030,624 bytes). Card `base_model: Qwen/Qwen3-ASR-1.7B`.
- `silero-vad-v6.2-F32.gguf`: local hash = Hex pin (`0d871a80…88e6`).
- `handy-computer` is the transcribe.cpp maintainer (GitHub org, 2.3k stars;
  Hex credits its conversions in THIRD_PARTY_NOTICES.md). Its Hugging Face org
  is not "verified" and has one member.

Not verified: that the GGUF conversion is faithful to Qwen's official
weights (would require re-converting from `Qwen/Qwen3-ASR-1.7B`). GGUF holds
only tensors and metadata, so loading it does not run embedded code.

Unverified community uploads mentioned above, not to be used without the
same checks: `myflow-ai/Breeze-ASR-25-gguf` (10 downloads), MLX/ONNX/CT2
re-uploads, `*/Qwen-Audio-3.1-*` mirrors.

## Sources

- Qwen3-ASR Technical Report: https://arxiv.org/abs/2601.21337
- FireRedASR2S repo and comparison tables: https://github.com/FireRedTeam/FireRedASR2S ; paper https://arxiv.org/pdf/2603.10420
- Cantonese ASR evaluation (code-switch figures): https://github.com/AlienKevin/cantonese_asr_eval
- Fun-ASR Technical Report: https://arxiv.org/pdf/2509.12508
- Breeze-ASR-25 model card: https://huggingface.co/MediaTek-Research/Breeze-ASR-25 ; GGUF: https://huggingface.co/myflow-ai/Breeze-ASR-25-gguf ; Digitimes: https://www.digitimes.com/news/a20250701PD240.html
- MiMo-V2.5-ASR: https://github.com/XiaomiMiMo/MiMo-V2.5-ASR ; https://mimo.xiaomi.com/mimo-v2-5-asr
- Qwen-Audio-3.1-ASR report: https://arxiv.org/pdf/2610.28711 ; weights status: https://thakicloud.com/tech-blog/en/research/qwen-audio-3-1-multilingual-expansion/ ; https://theopenweights.com/news/qwen-audio-3-1-asr-u6lx
- transcribe.cpp: https://github.com/handy-computer/transcribe.cpp
- Open ASR Leaderboard: https://huggingface.co/blog/open-asr-leaderboard
