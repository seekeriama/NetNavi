# Third-party components

[Tiếng Việt](THIRD_PARTY.md) | English

NetNavi is licensed under GPL-3.0-or-later (see [LICENSE](LICENSE)). The components below keep their own licenses.
This information was checked on each project's page on December 25, 2026. It is not legal advice.

## Included in the builds

| Component | Build | License |
|---|---|---|
| [sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx) | Windows | Apache-2.0 |
| [ONNX Runtime](https://github.com/microsoft/onnxruntime) | Windows | MIT |
| [OpenFst](https://www.openfst.org), [kaldifst](https://github.com/k2-fsa/kaldifst) | Windows | Apache-2.0 |
| [piper-phonemize](https://github.com/rhasspy/piper-phonemize) | Windows | MIT |
| [eSpeak NG](https://github.com/espeak-ng/espeak-ng) | Windows | GPL-3.0-or-later |
| [LiteRT-LM](https://github.com/google-ai-edge/LiteRT-LM), [LiteRT](https://github.com/google-ai-edge/LiteRT) | Android | Apache-2.0 |
| [AndroidX](https://github.com/androidx/androidx), [Material Components](https://github.com/material-components/material-components-android) | Android | Apache-2.0 |
| [Tauri](https://github.com/tauri-apps/tauri) | Both | MIT or Apache-2.0 |
| [three.js](https://github.com/mrdoob/three.js), [three-vrm](https://github.com/pixiv/three-vrm) | Both | MIT |
| [Be Vietnam Pro](https://github.com/bettergui/BeVietnamPro) | Both | OFL-1.1 |

Most of the other Rust libraries use MIT, Apache-2.0, Unicode-3.0 or MPL-2.0. For the full list, run this in `src-tauri`:

```powershell
cargo tree -e normal --prefix none --format "{p} {l}"
```

When you distribute the `.exe` or the APK, include the full license texts of the components in that build.

## Models downloaded separately

No model is included in the repo, the Windows installer or the APK. `models.ps1` and the Android app download them from their original sources.

| Model | Used for | Published license |
|---|---|---|
| [Gemma 4 E2B, LiteRT-LM version](https://huggingface.co/litert-community/gemma-4-E2B-it-litert-lm) | On-device AI on the phone | Apache-2.0 |
| [Vietnamese Zipformer](https://huggingface.co/zzasdf/viet_iter3_pseudo_label) | Recognizing spoken commands | Apache-2.0 |
| [Zipformer GigaSpeech 3.3M](https://www.modelscope.cn/models/pkufool/sherpa-onnx-kws-zipformer-gigaspeech-3.3M-2024-01-01) | Listening for "OK Navi" | Apache-2.0 |
| [Silero VAD](https://github.com/snakers4/silero-vad) | Detecting speech | MIT |
| [Piper `vi_VN-vais1000-medium`](https://huggingface.co/rhasspy/piper-voices) | Vietnamese voice | MIT, see the note below |

### Note on the Vietnamese voice

- The voice was trained on [VAIS-1000: A Vietnamese Speech Synthesis Corpus](https://ieee-dataport.org/documents/vais-1000-vietnamese-speech-synthesis-corpus)
  by Quoc Truong Do and Chi Mai Luong, DOI 10.21227/H2B887, under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).
- It was fine-tuned from the English "lessac" voice. [That voice's data](https://www.cstr.ed.ac.uk/projects/blizzard/2013/lessac_blizzard2013/license.html)
  may only be used for research, not for commercial speech products. It is unclear whether this term applies to fine-tuned models,
  so don't bundle this voice with the app, and switch to another voice for commercial use.

### Note on the "OK Navi" listening model

The [GigaSpeech data](https://huggingface.co/datasets/speechcolab/gigaspeech) is for non-commercial use only. The GigaSpeech team states that
a model's license is independent of the license of its data.
