# NetNavi

Tiếng Việt | [English](README.en.md)

Một navi sống trong thiết bị: nhân vật chiến binh 3D (phối màu xanh, trắng, vàng), trò chuyện tiếng Việt, nhận nhiệm vụ, có trí nhớ, và đấu virus.
Lõi viết bằng Rust (Tauri 2), giao diện bằng Three.js. Cùng mã nguồn dùng cho Windows và Android.

## Chạy trên Windows

    npm install
    npm run tauri dev

Mở **Cài đặt**, chọn nhà cung cấp rồi dán key: Anthropic (https://platform.claude.com) hoặc OpenRouter (https://openrouter.ai/keys).
Chọn **Model trên máy này** để dùng LM Studio (bật Local Server) hoặc Ollama (`http://localhost:11434/v1`), không cần key.
Trên Windows, điền **Script bật máy chủ** (file `.ps1` nhận `-Port`) để NetNavi tự bật llama-server khi mở và tắt khi thoát.
Mỗi bên có key riêng, lưu trong Windows Credential Manager. Với OpenRouter, chọn model bất kỳ trong danh sách, có lọc miễn phí.
Nếu có sẵn biến môi trường `ANTHROPIC_API_KEY` thì không cần dán.

Phím khi chiến đấu: mũi tên để di chuyển, Space để bắn (giữ để tụ đạn), X để chém (3 đòn liền), 1-3 để dùng chip.
Mỗi nhiệm vụ hoàn thành ngoài đời cho một Battle Chip mới hoặc nâng cấp chip.

## Gọi bằng "OK Navi" (Windows)

1. Chạy `.\models.ps1` một lần để tải model nghe và giọng đọc tiếng Việt (khoảng 145 MB, có kiểm mã SHA-256).
2. Mở **Cài đặt**, bật **Luôn chờ "OK Navi"**, chọn micro rồi bấm Lưu.
3. Nói "OK Navi", chờ tiếng báo hoặc nói liền câu lệnh. Navi chờ tối đa 7 giây, và ghi tối đa 15 giây.

Khi bật mục này, app chạy ở chế độ trợ lý: màn hình chỉ có một navi nhỏ. Bấm trái để mở hộp thoại nói chuyện, kéo để dời chỗ,
bấm phải để mở chương trình đầy đủ, tạm dừng nghe (micro tắt hẳn), giấu navi hoặc thoát. Bấm X hay thu nhỏ cửa sổ lớn thì navi nhỏ trở lại.
Hình navi nhỏ chọn trong **Cài đặt**, mục **Navi nhỏ trên màn hình**: chỉ đầu với đuôi lửa, thân chibi, bánh bao hoặc mô hình 3D. Điện thoại cũng có mục này.
Tới giờ nhắc việc, navi đọc to bằng giọng Piper chạy ngay trên máy (tắt được trong Cài đặt).
Navi không nghe "OK Navi" trong lúc đang nói, đang xử lý hoặc đang chiến đấu. Hiện chỉ nhận dạng câu lệnh tiếng Việt.

## Ngôn ngữ

Trong **Cài đặt**, **Ngôn ngữ giao diện** đổi nút, menu, trò chơi và thông báo sang tiếng Anh; **Navi nói** chọn riêng ngôn ngữ navi trả lời.
Câu mới trên giao diện viết bằng `t('…')` và thêm bản tiếng Anh vào `src/i18n.ts`. Chạy `node scripts/i18n.mjs` để tìm câu còn thiếu.

## Cấu trúc

| File | Vai trò |
|---|---|
| `src-tauri/src/agent.rs` | Tính cách, vòng lặp hội thoại với Claude |
| `src-tauri/src/chat.rs` | Kết nối OpenRouter và model local |
| `src-tauri/src/local_server.rs` | Bật máy chủ AI local khi mở app, tắt khi thoát |
| `src-tauri/src/wake.rs` | Chờ "OK Navi", ghi và nhận dạng câu lệnh ngay trên máy (sherpa-onnx) |
| `src-tauri/src/speech.rs` | Đọc tiếng Việt ngay trên máy |
| `src-tauri/src/desk.rs`, `src/float.ts` | Navi nhỏ và bong bóng thoại trên màn hình Windows |
| `src/chibi.ts` | Hình vẽ và khung của navi nhỏ, dùng chung cho Windows và Android |
| `src-tauri/src/tray.rs` | Khay hệ thống, mở cùng Windows |
| `src-tauri/src/tools.rs` | Kỹ năng: nhiệm vụ, trí nhớ, ghi chú, kho kiến thức |
| `src-tauri/src/store.rs` | Dữ liệu lâu dài (`navi.json` trong thư mục dữ liệu ứng dụng), cấp độ |
| `src/warrior.ts` | Chiến binh mặc định, dựng bằng code |
| `src/vrm.ts` | Nạp model VRM của bạn |
| `src/stage.ts` | Cảnh 3D, tư thế, vẽ trận chiến |
| `src/battle.ts` | Luật trận chiến |
| `src/i18n.ts` | Bản dịch tiếng Anh của giao diện và thông báo lỗi |

## Dữ liệu gửi đi

Tin nhắn, điều navi đã nhớ và kết quả kỹ năng được gửi tới nhà cung cấp AI đang chọn (qua OpenRouter thì còn tới hãng của model).
Với model trên máy này, nội dung trò chuyện không rời máy. Kho kiến thức tắt mặc định;
khi bật, các đoạn tài liệu navi đọc cũng được gửi.

Trên Windows, âm thanh từ micro không rời máy và không ghi ra file. Chỉ phần chữ của câu lệnh sau "OK Navi" được gửi như tin nhắn gõ tay.
Ai nói "OK Navi" gần micro cũng gọi được, vì app chưa phân biệt giọng. Hội thoại lưu trong `navi.json` ở dạng chữ thường trên Windows.

Cửa sổ navi nhỏ và bong bóng chỉ nhận chữ để hiện và báo nút bấm; lõi Rust từ chối mọi lệnh khác từ hai cửa sổ này. WebView không
tra được tên miền nào ngoài máy, mọi kết nối AI đi qua lõi Rust.

Giọng đọc: `vi_VN-vais1000-medium` của Piper, dữ liệu VAIS-1000 (CC BY 4.0). Xem lưu ý trong [THIRD_PARTY.md](THIRD_PARTY.md)
trước khi dùng giọng này cho mục đích thương mại.

## Điều khiển máy tính

Nói hoặc gõ: "Mở Excel", "Tăng âm lượng", "Âm lượng 30%", "Tắt tiếng", "Tạm dừng nhạc", "Bài tiếp theo", "Tìm nhạc Trịnh trên YouTube",
"Mở bản đồ Vũng Tàu". Câu quen thuộc (`src-tauri/src/quick.rs`) được làm ngay trên máy, câu khác mới gửi tới AI.
`src-tauri/src/pc.rs` chỉ mở ứng dụng có trong Start menu, không nhận đường dẫn hay lệnh, không tắt máy, không xóa file, không gõ phím thay.

## Chưa có

- Đọc thông báo: cần lọc mã OTP và cho chọn từng ứng dụng.

## Bản Android

Cắm điện thoại (đã bật Gỡ lỗi USB) rồi chạy `.\android.ps1` để build và cài. Cần Android SDK, NDK và JDK 21.

- `src-tauri/gen/android/.../KeysPlugin.kt`: API key mã hóa bằng Android Keystore.
- `src-tauri/src/reminders.rs`: giao lịch nhắc cho hệ thống, nên vẫn báo khi app đã đóng.
- `VoicePlugin.kt`, `src-tauri/src/voice.rs`: nghe và nói bằng dịch vụ giọng nói của điện thoại.
- `FloatService.kt`, `FloatPlugin.kt`, `src-tauri/src/floating.rs`: navi nổi trên ứng dụng khác, dùng ảnh vẽ sẵn từ `src/chibi.ts` (hoặc `Stage.portraits()` khi chọn mô hình 3D) cho nhẹ pin.
- `PhonePlugin.kt`, `src-tauri/src/phone.rs`: mở ứng dụng, báo thức, đèn pin, âm lượng, nhạc, bản đồ. Gọi và nhắn tin chỉ soạn sẵn.
- `src-tauri/src/quick.rs`: lệnh thường ngày làm ngay, không cần AI.
- `PocketPlugin.kt`, `src-tauri/src/pocket.rs`: AI chạy ngay trên điện thoại.
- Chưa có trên điện thoại: kho kiến thức.

### AI ngay trên điện thoại

Tắt sẵn. Trong **Cài đặt**, bấm **Tải model** (Gemma 4 E2B, 2,5 GB, Apache 2.0, chỉ tải qua Wi-Fi, có kiểm mã SHA-256) rồi chọn cách dùng:

- **Thử trên máy trước**: lệnh nói tự nhiên và trò chuyện ngắn làm trên máy; câu hỏi kiến thức, câu dài, câu ghép và lệnh không chắc thì gửi tới AI trên mạng.
- **Chỉ dùng AI trên máy**: tin nhắn không bao giờ gửi tới AI trên mạng, kể cả sau khi đổi lại cách dùng khác. Điều đã ghi nhớ và nhiệm vụ đã lưu thì vẫn dùng chung. Câu hỏi kiến thức được trả lời ngắn từ những gì model tự biết, có thể sai; tiếng Anh tốt hơn tiếng Việt rõ rệt.
- Khi mất mạng, cách **Thử trên máy trước** cũng tự làm như vậy. Thời tiết, tin tức và giá cả thì navi nói thẳng là cần mạng.

Model nhỏ chỉ chọn lệnh. `pocket.rs` kiểm lại từng lệnh trước khi chạy (số điện thoại và địa chỉ web phải có trong câu của người dùng, giờ phải rõ sáng hay chiều…)
và tự soạn câu báo kết quả, nên navi không nói đã làm khi chưa làm.

Đo trên Galaxy A56: khoảng 2 GB RAM, nạp 6 giây (lần đầu 35 giây), mỗi câu 1 đến 4 giây. Model tự rời RAM sau 3 phút rảnh, hoặc khi máy thiếu RAM.
Chỉ chạy bằng GPU. Phải tắt giải mã suy đoán (speculative decoding), nếu không GPU Xclipse treo khi nạp. LiteRT-LM cần Kotlin 2.3 trở lên.

`android.ps1` build bản release và ký bằng khóa riêng trong `%USERPROFILE%\.netnavi` (tự tạo lần đầu, nằm ngoài dự án). Mất khóa này thì
không cập nhật đè được nữa, phải gỡ app và mất dữ liệu. Mật khẩu trong `release.pass` chỉ mở được bằng đúng tài khoản Windows đã tạo.

Bảo mật trên điện thoại: API key, hội thoại, trí nhớ, ghi chú và nhiệm vụ được mã hóa AES-GCM bằng khóa trong Android Keystore;
không sao lưu ra ngoài; tắt gỡ lỗi; chặn cửa sổ lạ che lên app. Tên việc đang chờ nhắc vẫn nằm dạng chữ thường trong vùng riêng của app,
vì hệ thống cần đọc khi app đã đóng. Máy đã bị chiếm quyền root thì mã hóa này không bảo vệ được.

## Giấy phép

GPL-3.0-or-later, xem [LICENSE](LICENSE). Bản Windows chứa eSpeak NG (GPLv3) để phiên âm giọng đọc tiếng Việt. Thư viện và model của bên thứ ba: [THIRD_PARTY.md](THIRD_PARTY.md).
