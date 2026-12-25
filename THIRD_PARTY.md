# Thành phần của bên thứ ba

Tiếng Việt | [English](THIRD_PARTY.en.md)

NetNavi theo GPL-3.0-or-later (xem [LICENSE](LICENSE)). Các thành phần dưới đây giữ giấy phép riêng của chúng.
Thông tin tra tại trang của từng dự án ngày 25/12/2026. Đây không phải tư vấn pháp lý.

## Nằm trong bản build

| Thành phần | Bản | Giấy phép |
|---|---|---|
| [sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx) | Windows | Apache-2.0 |
| [ONNX Runtime](https://github.com/microsoft/onnxruntime) | Windows | MIT |
| [OpenFst](https://www.openfst.org), [kaldifst](https://github.com/k2-fsa/kaldifst) | Windows | Apache-2.0 |
| [piper-phonemize](https://github.com/rhasspy/piper-phonemize) | Windows | MIT |
| [eSpeak NG](https://github.com/espeak-ng/espeak-ng) | Windows | GPL-3.0-or-later |
| [LiteRT-LM](https://github.com/google-ai-edge/LiteRT-LM), [LiteRT](https://github.com/google-ai-edge/LiteRT) | Android | Apache-2.0 |
| [AndroidX](https://github.com/androidx/androidx), [Material Components](https://github.com/material-components/material-components-android) | Android | Apache-2.0 |
| [Tauri](https://github.com/tauri-apps/tauri) | Cả hai | MIT hoặc Apache-2.0 |
| [three.js](https://github.com/mrdoob/three.js), [three-vrm](https://github.com/pixiv/three-vrm) | Cả hai | MIT |
| [Be Vietnam Pro](https://github.com/bettergui/BeVietnamPro) | Cả hai | OFL-1.1 |

Các thư viện Rust còn lại chủ yếu theo MIT, Apache-2.0, Unicode-3.0 và MPL-2.0. Xem danh sách đầy đủ, chạy trong `src-tauri`:

```powershell
cargo tree -e normal --prefix none --format "{p} {l}"
```

Khi phát hành file `.exe` hoặc APK, kèm toàn văn giấy phép của các thành phần có trong bản đó.

## Model tải riêng

Không model nào nằm trong repo, bộ cài Windows hay APK. `models.ps1` và ứng dụng Android tải chúng từ nguồn gốc.

| Model | Dùng để | Giấy phép công bố |
|---|---|---|
| [Gemma 4 E2B, bản LiteRT-LM](https://huggingface.co/litert-community/gemma-4-E2B-it-litert-lm) | AI trên điện thoại | Apache-2.0 |
| [Zipformer tiếng Việt](https://huggingface.co/zzasdf/viet_iter3_pseudo_label) | Nhận dạng câu lệnh | Apache-2.0 |
| [Zipformer GigaSpeech 3.3M](https://www.modelscope.cn/models/pkufool/sherpa-onnx-kws-zipformer-gigaspeech-3.3M-2024-01-01) | Nghe "OK Navi" | Apache-2.0 |
| [Silero VAD](https://github.com/snakers4/silero-vad) | Phát hiện tiếng nói | MIT |
| [Piper `vi_VN-vais1000-medium`](https://huggingface.co/rhasspy/piper-voices) | Giọng đọc tiếng Việt | MIT, xem lưu ý bên dưới |

### Lưu ý về giọng đọc tiếng Việt

- Giọng được huấn luyện từ [VAIS-1000: A Vietnamese Speech Synthesis Corpus](https://ieee-dataport.org/documents/vais-1000-vietnamese-speech-synthesis-corpus)
  của Quoc Truong Do và Chi Mai Luong, DOI 10.21227/H2B887, theo [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).
- Giọng được tinh chỉnh từ giọng tiếng Anh "lessac". [Dữ liệu của giọng đó](https://www.cstr.ed.ac.uk/projects/blizzard/2013/lessac_blizzard2013/license.html)
  chỉ được dùng cho nghiên cứu, không dùng cho sản phẩm giọng nói thương mại. Chưa rõ điều khoản này có áp dụng cho model tinh chỉnh hay không,
  nên đừng đóng gói giọng này kèm ứng dụng, và hãy đổi giọng khác nếu dùng cho mục đích thương mại.

### Lưu ý về model nghe "OK Navi"

[Dữ liệu GigaSpeech](https://huggingface.co/datasets/speechcolab/gigaspeech) chỉ được dùng phi thương mại. Nhóm GigaSpeech cho biết
giấy phép của model độc lập với giấy phép của dữ liệu.
