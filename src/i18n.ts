/** Ngôn ngữ giao diện. Câu tiếng Việt trong mã nguồn cũng là khóa tra bản dịch, nên thiếu bản tiếng Anh thì `tsc` báo lỗi. */
export type Lang = 'vi' | 'en';

const EN = {
  // Cửa sổ chính
  'Nhân vật navi': 'Navi character', 'Kinh nghiệm': 'Experience', 'Nhiệm vụ': 'Tasks', 'Hội thoại': 'Chat', 'Cài đặt': 'Settings',
  'Mở liên kết này trong trình duyệt?': 'Open this link in your browser?', 'Mở': 'Open', 'Không mở': "Don't open", 'Tin nhắn': 'Message',
  'Nói': 'Talk', 'Dừng': 'Stop', 'Gửi': 'Send', 'Đóng': 'Close', 'Lưu': 'Save', 'Mở app': 'Open app', 'Ẩn': 'Hide',
  'Cấp {level}, thắng {wins} trận': 'Level {level}, battles won: {wins}', 'Giao việc cho {name}': 'Give {name} a task', 'Nhiệm vụ ({n})': 'Tasks ({n})',
  'Tạm dừng nghe, micro đã tắt': 'Listening paused, microphone off', 'Đang chờ “OK Navi”': 'Waiting for “OK Navi”',
  'Đang xử lý…': 'Working on it…', 'Đang nạp model, chờ khoảng 10 giây…': 'Loading the model, about 10 seconds…',
  'Đang nhận nhiệm vụ…': 'Adding the task…', 'Đang xem danh sách nhiệm vụ…': 'Checking your tasks…', 'Đang chốt nhiệm vụ…': 'Completing the task…',
  'Đang ghi nhớ…': 'Remembering that…', 'Đang quên điều đó…': 'Forgetting that…', 'Đang ghi chú…': 'Writing a note…', 'Đang tìm ghi chú…': 'Searching your notes…',
  'Đang lục kho kiến thức…': 'Searching your knowledge base…', 'Đang đọc tài liệu…': 'Reading the document…', 'Đang chờ cậu đồng ý…': 'Waiting for your OK…',
  'Đang tìm nhạc…': 'Finding music…', 'Đang mở ứng dụng…': 'Opening the app…', 'Đang chỉnh âm lượng…': 'Changing the volume…', 'Đang gửi lệnh cho trình phát…': 'Controlling the player…',
  'Đang xem trạng thái máy…': 'Checking the device…', 'Đang đặt báo thức…': 'Setting the alarm…', 'Đang hẹn giờ…': 'Setting the timer…', 'Đang mở kết quả tìm kiếm…': 'Opening search results…',
  'Đang mở bản đồ…': 'Opening the map…', 'Đang mở màn hình gọi…': 'Opening the dialer…', 'Đang soạn tin…': 'Drafting the message…',

  // Hội thoại
  'Giữ 200 tin gần nhất, lưu trên máy này.': 'Keeps the last 200 messages, stored on this device.', 'Các tin đã trao đổi': 'Message history', 'Xóa lịch sử': 'Clear history',
  'Bấm lần nữa để xóa': 'Press again to delete', 'Chưa có tin nào.': 'No messages yet.', 'Cậu: ': 'You: ',
  'Xóa hẳn các tin này. {name} vẫn giữ nhiệm vụ, ghi chú và trí nhớ.': 'This permanently deletes these messages. {name} keeps your tasks, notes and memories.',

  // Nhiệm vụ
  'Việc cần làm': 'What needs doing', 'Nhắc lúc': 'Remind me at', 'Giao': 'Add', 'Xong': 'Done', 'Quên': 'Forget', 'Trí nhớ': 'Memories',
  'Mỗi nhiệm vụ hoàn thành cho một chip mới hoặc nâng cấp một chip.': 'Each completed task earns a new chip or upgrades one.',
  'Chưa có nhiệm vụ nào.': 'No tasks yet.', 'Navi chưa nhớ điều gì về bạn.': "Your navi doesn't remember anything about you yet.", 'Cấp {level}': 'Level {level}',

  // Cài đặt
  'Ngôn ngữ giao diện (Interface language)': 'Interface language (Ngôn ngữ giao diện)',
  'Tên navi': 'Navi name', 'Tên của bạn': 'Your name', 'Nhà cung cấp AI': 'AI provider', 'Bộ não': 'Brain',
  'OpenRouter (nhiều hãng, có model miễn phí)': 'OpenRouter (many vendors, some free models)', 'Model trên máy này (llama-server, LM Studio, Ollama)': 'Model on this computer (llama-server, LM Studio, Ollama)',
  'Claude Opus 5.6, giỏi nhất': 'Claude Opus 5.6, most capable', 'Claude Sonnet 5.6, cân bằng': 'Claude Sonnet 5.6, balanced', 'Claude Haiku 5.5, nhanh và rẻ': 'Claude Haiku 5.5, fast and cheap',
  'Tìm model': 'Find models', 'Chỉ hiện model miễn phí': 'Free models only', 'Model OpenRouter': 'OpenRouter models',
  'miễn phí': 'free', 'giá tùy model': 'price varies', 'Chưa chọn model.': 'No model selected.', 'Đang chọn {model}.': 'Selected: {model}.',
  'Đang chọn {model}, {price} cho 1 triệu token vào / ra.': 'Selected: {model}, {price} per 1M input / output tokens.',
  'Đang chọn {model}. Model miễn phí bị giới hạn lượt, không tra được web, và nhà cung cấp có thể lưu nội dung để huấn luyện.': 'Selected: {model}. Free models have usage limits, no web search, and the provider may keep your content for training.',
  'Đang tải danh sách model…': 'Loading models…', 'Địa chỉ máy chủ': 'Server address', 'Script bật máy chủ': 'Server start script', 'Để trống là không tự bật': 'Leave empty to start it yourself',
  'NetNavi chạy script này khi mở, và tắt máy chủ khi thoát.': 'NetNavi runs this script when it opens, and stops the server when it quits.',
  'Model trên máy': 'Local model', 'Đang tìm model…': 'Looking for models…',
  'Miễn phí, không cần mạng, dữ liệu không rời máy. Navi không tra web được khi dùng model này.': "Free, works offline, and your data stays on this computer. Your navi can't search the web with this model.",
  'Máy chủ đang chạy nhưng chưa có model nào.': 'The server is running but has no models.',
  'Key OpenRouter': 'OpenRouter key', 'API key Anthropic': 'Anthropic API key', 'Đã có key. Để trống nếu không đổi.': 'Key saved. Leave empty to keep it.',
  'Chưa có. Tạo key tại {site} rồi dán vào đây.': 'No key yet. Create one at {site} and paste it here.',
  'AI ngay trên điện thoại': 'On-device AI', 'Cách dùng': 'Use it', 'Tắt': 'Off', 'Thử trên máy trước, việc khó nhờ AI trên mạng': 'First, with online AI for hard tasks', 'Chỉ dùng AI trên máy': 'Always, never online AI',
  'Gemma 4 E2B hiểu lệnh nói tự nhiên và trò chuyện ngắn, không cần mạng. Lúc mất mạng nó tự trả lời câu hỏi, ngắn và đôi khi sai; hỏi tiếng Anh thì đúng hơn. Nó chiếm khoảng 2 GB RAM khi chạy và tự nghỉ sau 3 phút. Câu đầu tiên chờ khoảng 10 giây, riêng lần đầu sau khi tải khoảng 40 giây.':
    'Gemma 4 E2B understands everyday commands and short chats without a connection. Offline, it answers questions briefly and is sometimes wrong; English works better. It uses about 2 GB of RAM and unloads after 3 minutes. The first reply takes about 10 seconds, or about 40 right after downloading.',
  'Tải model': 'Download model', 'Hủy tải': 'Cancel download', 'Đang kiểm tra': 'Checking', 'Xóa model khỏi máy': 'Delete model from phone',
  'Chưa có model. Tải {total} GB từ Hugging Face, chỉ qua Wi-Fi.': 'No model yet. Downloads {total} GB from Hugging Face, over Wi-Fi only.',
  'Đã tải {done} / {total} GB. Điện thoại đang nóng, máy sẽ tự tải tiếp khi nguội.': 'Downloaded {done} / {total} GB. Your phone is hot; the download resumes when it cools down.',
  'Đã tải {done} / {total} GB. Đang chờ Wi-Fi hoặc chờ máy bắt đầu tải.': 'Downloaded {done} / {total} GB. Waiting for Wi-Fi or for the download to start.',
  'Đã tải {done} / {total} GB. Cậu có thể đóng app, máy vẫn tải tiếp.': 'Downloaded {done} / {total} GB. You can close the app; the download continues.',
  'Đang kiểm tra model…': 'Checking the model…', 'Model đã sẵn sàng.': 'The model is ready.',
  'Navi nói': 'Navi speaks', 'Kho kiến thức (thư mục Markdown)': 'Knowledge base (Markdown folder)', 'Để trống là tắt': 'Leave empty to turn off',
  'Khi bật, đoạn tài liệu navi đọc sẽ được gửi tới nhà cung cấp AI đang chọn.': 'When on, the passages your navi reads are sent to the selected AI provider.',
  'Đọc câu trả lời thành tiếng': 'Read replies aloud', 'Đọc to khi tới giờ nhắc việc': 'Read reminders aloud',
  'Điện thoại chưa có giọng đọc cho ngôn ngữ này. Thêm trong Cài đặt của máy, tìm “Chuyển văn bản sang lời nói”.': 'Your phone has no voice for this language. Add one in phone Settings: search for “Text-to-speech”.',
  'Chưa có giọng đọc. Chạy models.ps1 trong thư mục dự án để tải giọng tiếng Việt.': 'No voice installed. Run models.ps1 in the project folder to download the Vietnamese voice.',
  'Gọi bằng giọng nói': 'Voice activation', 'Luôn chờ “OK Navi”': 'Always wait for “OK Navi”',
  'Micro mở suốt nhưng âm thanh được xử lý ngay trên máy, không ghi file, không gửi đi. Chỉ câu nói sau “OK Navi” được chuyển thành chữ và gửi tới nhà cung cấp AI đang chọn. Hiện chỉ nghe được tiếng Việt.':
    'The microphone stays on, but audio is processed on this computer and never saved or sent. Only what you say after “OK Navi” is turned into text and sent to the selected AI provider. Voice commands are Vietnamese only for now.',
  'Micro': 'Microphone', 'Micro mặc định của Windows': 'Windows default microphone', 'Micro đã chọn (đang không cắm)': 'Selected microphone (unplugged)',
  'Độ nhạy': 'Sensitivity', 'Thấp, ít gọi nhầm': 'Low, fewer false triggers', 'Vừa': 'Medium', 'Cao, dễ gọi hơn': 'High, easier to trigger',
  'Mở cùng Windows, chỉ hiện navi nhỏ': 'Start with Windows, showing only the small navi', 'Navi nổi trên màn hình khi dùng ứng dụng khác': 'Show a floating navi over other apps',
  'Chưa có quyền. Bật “Xuất hiện trên cùng” cho NetNavi trong Cài đặt của máy.': 'Permission needed. Turn on “Appear on top” for NetNavi in phone Settings.',
  'Bật quyền cho NetNavi ở trang vừa mở, rồi quay lại đây bấm Lưu.': 'Allow NetNavi on the page that just opened, then come back and press Save.',
  'Navi nhỏ trên màn hình': 'Small on-screen navi', 'Chỉ đầu, đuôi lửa': 'Head with flame', 'Thân chibi': 'Chibi body', 'Bánh bao': 'Dumpling', 'Mô hình 3D': '3D model',
  'Ngoại hình (file .vrm)': 'Appearance (.vrm file)', 'Dùng chiến binh mặc định': 'Use the default warrior',

  // Chiến đấu
  'Chọn nâng cấp': 'Choose an upgrade', 'Năng lượng chip': 'Chip energy', 'Tiến': 'Forward', 'Trái': 'Left', 'Phải': 'Right', 'Lùi': 'Back', 'Rút lui': 'Retreat', 'Chém': 'Slash', 'Bắn': 'Shoot',
  'Tắt tiếng động': 'Sound off', 'Bật tiếng động': 'Sound on', 'Tắt nhạc': 'Music off', 'Bật nhạc': 'Music on',
  'Virus nháy đỏ là lúc sắp đánh. Chém đúng lúc đó để phản đòn.': 'A virus flashes red before it attacks. Slash right then to counter.',
  'Khiên chặn đạn thường. Chém hoặc giữ nút Bắn để phá khiên.': 'Shields block normal shots. Slash or hold Shoot to break them.',
  'Chém liền 3 đòn, đòn cuối mạnh nhất. Trùm nổi giận khi còn nửa máu.': 'Slash 3 times in a row; the last hit is strongest. The boss rages at half health.',
  'Trùm Hắc Lõi': 'Dark Core boss', 'Virus, đợt {n}/{all}': 'Viruses, wave {n}/{all}', 'Sạch đợt {n}! Chọn một nâng cấp cho trận này.': 'Wave {n} cleared! Choose an upgrade for this battle.',
  'Pháo Hỏa Tinh': 'Mars Cannon', 'Bắn mạnh thẳng cột': 'Heavy shot down the column', 'Trảm Phong': 'Wind Slash', 'Chém mọi virus trong tầm 3 hàng': 'Slashes every virus within 3 rows',
  'Hồi Giáp': 'Armor Heal', 'Hồi máu': 'Restores health', 'Khiên Lục Giác': 'Hex Shield', 'Chặn một đòn': 'Blocks one hit',
  'Đóng Băng': 'Freeze', 'Virus đứng im và chịu thêm 50% sát thương': 'Viruses stand still and take 50% more damage', 'Bão Sét': 'Thunderstorm', 'Đánh trúng mọi virus': 'Hits every virus',
  'Đạn Nặng': 'Heavy Rounds', 'Đạn mạnh hơn 50%': 'Shots do 50% more damage', 'Kiếm Dài': 'Long Sword', 'Chém mạnh hơn 30%, chạm mọi cột': 'Slashes do 30% more damage and reach every column',
  'Pin Kép': 'Dual Battery', 'Năng lượng chip nạp nhanh hơn 50%': 'Chip energy charges 50% faster', 'Tụ Nhanh': 'Quick Charge', 'Tụ đạn nhanh gấp đôi': 'Charge shots twice as fast',
  'Phản Xạ': 'Reflex', 'Dễ phản đòn hơn, choáng lâu hơn': 'Easier counters, longer stuns', 'Sửa Giáp': 'Armor Repair', 'Hồi nửa thanh máu': 'Restores half your health',
  'Né đẹp!': 'Nice dodge!', 'Chặn': 'Blocked', 'Phản đòn!': 'Counter!',
} as const;

/** Lỗi từ lõi Rust, từ Android và từ JavaScript. `scripts/i18n.mjs` kiểm tra bảng này có đủ không. */
const ERRORS: Record<string, string> = {
  'Đây là bản xem trước trong trình duyệt. Mở ứng dụng NetNavi để trò chuyện thật.': 'This is a browser preview. Open the NetNavi app to chat for real.',
  'Mở ứng dụng NetNavi để tải danh sách model.': 'Open the NetNavi app to load the model list.',
  'File này không phải model VRM.': 'This file is not a VRM model.',
  'Tải model xong rồi hãy bật AI trên điện thoại nhé.': 'Download the model before turning on on-device AI.',
  'Không lưu được dữ liệu: {e}': "Couldn't save your data: {e}", 'Người dùng không đồng ý mở liên kết': "You chose not to open the link", 'Chỉ mở được địa chỉ trang web': 'Only web addresses can be opened',
  'Tin nhắn trống': 'The message is empty', 'Chọn một model OpenRouter trong Cài đặt trước nhé.': 'Choose an OpenRouter model in Settings first.', 'Chọn một model trên máy trong Cài đặt trước nhé.': 'Choose a local model in Settings first.',
  'Tôi chưa được kết nối. Thêm API key trong Cài đặt trước nhé.': "I'm not connected yet. Add an API key in Settings first.", 'Tôi đang xử lý việc trước đó.': "I'm still working on the last request.",
  'Model trên máy chưa tải xong. Xem trong Cài đặt nhé.': "The on-device model hasn't finished downloading. Check Settings.", 'Câu này dài quá sức AI trên máy. Cậu chia nhỏ ra giúp tôi nhé.': 'That is too long for the on-device AI. Could you split it up?',
  'AI trên máy chưa trả lời được câu này. Cậu hỏi lại cách khác nhé.': "The on-device AI couldn't answer that. Try asking another way.",
  'Navi cần có tên': 'Your navi needs a name', 'Model không hợp lệ': 'Invalid model', 'Hãy chọn một model trong danh sách OpenRouter': 'Choose a model from the OpenRouter list', 'Hãy chọn một model trên máy': 'Choose a local model',
  'Không tìm thấy thư mục kho kiến thức': 'Knowledge base folder not found', 'Đợi tôi trả lời xong rồi đổi cài đặt.': 'Wait for me to finish replying, then change the settings.', 'Đợi tôi trả lời xong rồi xóa nhé.': 'Wait for me to finish replying, then delete.',
  'Cửa sổ này không được dùng lệnh đó': "This window isn't allowed to do that",
  'Nhiệm vụ phải có tên': 'The task needs a title', "Thời hạn '{due}' sai định dạng, cần YYYY-MM-DDTHH:MM": "The due time '{due}' is invalid; use YYYY-MM-DDTHH:MM", 'Không có nhiệm vụ số {id}': 'There is no task {id}', "Nhiệm vụ '{title}' đã hoàn thành trước đó": "The task '{title}' is already done",
  'Bản mã hóa không đọc lại được': "The encrypted copy couldn't be read back",
  'Model local không cần key': "Local models don't need a key", 'Kho khóa chưa sẵn sàng': "Key storage isn't ready", 'Kho khóa không trả về dữ liệu': 'Key storage returned no data', 'Chưa hỗ trợ lưu API key an toàn trên nền tảng này': "Secure API key storage isn't supported on this platform",
  'Không ghi được API key': "Couldn't write the API key", 'Không lưu được API key: {e}': "Couldn't save the API key: {e}", 'Android Keystore báo lỗi: {e}': 'Android Keystore error: {e}',
  'API key không hợp lệ. Kiểm tra lại trong Cài đặt.': 'Invalid API key. Check it in Settings.', 'Đang gửi quá nhanh, thử lại sau ít phút.': 'Too many requests. Try again in a few minutes.', 'Claude API báo lỗi: {e}': 'Claude API error: {e}',
  'Claude phản hồi quá lâu. Thử lại nhé.': 'Claude took too long to respond. Try again.', 'Không kết nối được với Claude: {e}': "Couldn't connect to Claude: {e}", 'Nhà cung cấp vừa đổi, cậu gửi lại giúp tôi.': 'The provider just changed. Please send that again.',
  'Tham số không phải JSON hợp lệ': 'The arguments are not valid JSON', 'Mất kết nối giữa chừng: {e}': 'Connection lost: {e}', 'Navi không thể trả lời yêu cầu này.': "Your navi can't answer that request.", 'Câu trả lời quá dài nên bị cắt. Thử hỏi hẹp hơn.': 'The reply was too long and got cut off. Try a narrower question.', 'Claude dừng bất thường: {e}': 'Claude stopped unexpectedly: {e}',
  'Không tải được danh sách model: {e}': "Couldn't load the model list: {e}", 'Địa chỉ máy chủ local không hợp lệ': 'Invalid local server address', 'Máy chủ local phải có dạng http://localhost:cổng/v1': 'The local server address must look like http://localhost:port/v1',
  'Chưa thấy máy chủ AI trên máy này. Bật llama-server, LM Studio hoặc Ollama rồi thử lại nhé.': 'No AI server found on this computer. Start llama-server, LM Studio or Ollama and try again.',
  'LM Studio không nạp được model này, có thể do thiếu VRAM hoặc RAM.': "LM Studio couldn't load this model, possibly because of low VRAM or RAM.", 'Không kết nối được với OpenRouter: {e}': "Couldn't connect to OpenRouter: {e}", 'không rõ lý do': 'unknown reason',
  'Cuộc trò chuyện dài hơn sức nhớ của model local. Lưu lại Cài đặt để bắt đầu mới, hoặc nạp model với context lớn hơn.': "This chat no longer fits the local model's context. Save Settings to start fresh, or load the model with a larger context.",
  'Model local báo lỗi: {e}': 'Local model error: {e}', 'dữ liệu trả về không đọc được': 'unreadable response', 'Model từ chối trả lời yêu cầu này.': 'The model refused this request.', 'Model dừng giữa chừng. Thử lại hoặc đổi model nhé.': 'The model stopped midway. Try again or switch models.', 'Model không trả lời gì. Thử lại hoặc đổi model nhé.': 'The model returned nothing. Try again or switch models.',
  'Key OpenRouter không hợp lệ. Kiểm tra lại trong Cài đặt.': 'Invalid OpenRouter key. Check it in Settings.', 'Tài khoản OpenRouter không đủ số dư cho model này. Nạp thêm hoặc chọn model miễn phí.': 'Not enough OpenRouter credit for this model. Top up or choose a free model.',
  'Model này hiện không dùng được, hãy chọn model khác ({e}).': 'This model is unavailable. Choose another one ({e}).', 'Model này đang hết lượt. Đợi một lát hoặc đổi model khác nhé.': 'This model has hit its limit. Wait a moment or switch models.', 'OpenRouter báo lỗi {status}: {e}': 'OpenRouter error {status}: {e}',
  'Không tìm thấy script bật máy chủ AI (file .ps1)': 'Server start script not found (.ps1 file)', 'Máy chủ AI tắt ngay khi bật. Xem nhật ký: {log}': 'The AI server quit right after starting. See the log: {log}', 'Máy chủ AI chưa sẵn sàng sau {n} giây. Xem nhật ký: {log}': "The AI server wasn't ready after {n} seconds. See the log: {log}",
  'Không bật được máy chủ AI: {e}': "Couldn't start the AI server: {e}", 'chỉ hỗ trợ Windows': 'Windows only',
  'Không đổi được mục mở cùng Windows: {e}': "Couldn't change the start-with-Windows setting: {e}", 'Navi nổi chưa sẵn sàng': "The floating navi isn't ready", 'Không bật được navi nổi: {e}': "Couldn't turn on the floating navi: {e}",
  'Chưa có model nghe. Chạy models.ps1 trong thư mục dự án để tải.': 'No listening model installed. Run models.ps1 in the project folder to download it.', 'File model {name} không đúng bản gốc nên tôi không dùng. Chạy lại models.ps1.': "The model file {name} doesn't match the original, so I won't use it. Run models.ps1 again.",
  'Không nạp được bộ dò từ khóa': "Couldn't load the wake word detector", 'Không nạp được bộ nhận dạng tiếng Việt': "Couldn't load Vietnamese speech recognition", 'Không nạp được bộ phát hiện tiếng nói': "Couldn't load the voice detector",
  'Không tìm thấy micro nào': 'No microphone found', 'Không dùng được micro: {e}': "Couldn't use the microphone: {e}", 'Micro dùng định dạng {f} chưa hỗ trợ': 'The microphone uses an unsupported format ({f})', 'Windows đang chặn micro. Bật trong Settings, Privacy & security, Microphone.': 'Windows is blocking the microphone. Turn it on in Settings, Privacy & security, Microphone.',
  'Không mở được micro: {e}': "Couldn't open the microphone: {e}", 'Không đổi được tần số micro': "Couldn't convert the microphone sample rate", 'Mất kết nối micro, tôi đang thử lại.': "Microphone disconnected. I'm trying again.",
  'Chưa có giọng đọc': 'No voice installed', 'Giọng đọc đã dừng': 'The voice has stopped', 'Không nạp được giọng đọc. Chạy lại models.ps1.': "Couldn't load the voice. Run models.ps1 again.", 'Không đọc được giọng {name}: {e}': "Couldn't read the voice file {name}: {e}", 'Giọng đọc {name} không đúng bản gốc nên tôi không dùng.': "The voice file {name} doesn't match the original, so I won't use it.",
  'Không nạp được giọng đọc': "Couldn't load the voice", 'Không tìm thấy loa': 'No speaker found', 'Không đổi được tần số loa': "Couldn't convert the speaker sample rate", 'Loa dùng định dạng {f} chưa hỗ trợ': 'The speaker uses an unsupported format ({f})', 'Loa vừa mất kết nối': 'The speaker was disconnected',
  'Điện thoại chưa sẵn sàng': "The phone isn't ready", "'{name}' chưa dùng được trên thiết bị này": "'{name}' isn't available on this device",
  'Tải không thành công (mã {code}). Thử lại nhé.': 'Download failed (code {code}). Try again.', 'File tải về bị hỏng nên tôi đã bỏ. Tải lại nhé.': 'The download was corrupted, so I discarded it. Download it again.', 'Không lưu được model. Bấm Tải model để thử lại.': "Couldn't save the model. Press Download model to try again.",
  'Không kiểm tra được model: {e}. Bấm Tải model để thử lại.': "Couldn't check the model: {e}. Press Download model to try again.", 'Bộ nhớ máy chưa sẵn sàng': "Phone storage isn't ready", 'Cần trống khoảng 4 GB để tải model': 'You need about 4 GB of free space to download the model', 'Đang kiểm tra model, đợi một lát nhé': 'Checking the model, just a moment',
  'Chưa tải model trên máy': 'The on-device model is not downloaded', 'Điện thoại đang thiếu RAM trống nên chưa bật được AI trên máy. Đóng bớt ứng dụng rồi thử lại nhé.': 'Not enough free RAM to start the on-device AI. Close some apps and try again.', 'Điện thoại đang nóng nên tôi tạm nghỉ AI trên máy.': "Your phone is hot, so I'm resting the on-device AI.",
};

let ui: Lang = 'vi';
export type Msg = keyof typeof EN;
type Values = Record<string, string | number>;
const fill = (text: string, values: Values) => text.replace(/\{(\w+)\}/g, (all, name) => String(values[name] ?? all));

/** Câu trên giao diện theo ngôn ngữ đang chọn. `{tên}` được thay bằng giá trị. */
export const t = (text: Msg, values: Values = {}) => fill(ui === 'en' ? EN[text] : text, values);
export const locale = () => (ui === 'en' ? 'en-GB' : 'vi-VN');

/** Mẫu có `{…}` thành biểu thức khớp; mẫu nhiều chữ cố định hơn được thử trước. */
const patterns = Object.entries(ERRORS).filter(([vi]) => vi.includes('{'))
  .sort(([a], [b]) => b.replace(/\{\w+\}/g, '').length - a.replace(/\{\w+\}/g, '').length)
  .map(([vi, en]) => ({
    en, names: [...vi.matchAll(/\{(\w+)\}/g)].map((m) => m[1]),
    match: new RegExp(`^${vi.split(/\{\w+\}/).map((s) => s.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')).join('([\\s\\S]*?)')}$`),
  }));

/** Dịch một lỗi. Lỗi lạ, ví dụ lỗi của Windows hay nhà cung cấp AI, giữ nguyên. */
export function explain(error: unknown, lang: Lang = ui): string {
  const text = error instanceof Error ? error.message : String(error);
  if (lang === 'vi') return text;
  if (Object.hasOwn(ERRORS, text)) return ERRORS[text];
  for (const { match, names, en } of patterns) {
    const found = text.match(match);
    if (found) return fill(en, Object.fromEntries(names.map((name, i) => [name, explain(found[i + 1], lang)])));
  }
  return text;
}

/** Chữ viết sẵn trong HTML, nhớ bản tiếng Việt để đổi qua lại. */
const fixed: ((lang: Lang) => void)[] = [];
function collect() {
  const known = (text: string): text is Msg => Object.hasOwn(EN, text);
  const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
  for (let node = walker.nextNode() as Text | null; node; node = walker.nextNode() as Text | null) {
    const [vi, at] = [node.data, node], text = vi.trim();
    if (known(text)) fixed.push((lang) => { at.data = lang === 'en' ? vi.replace(text, () => EN[text]) : vi; });
  }
  for (const name of ['aria-label', 'placeholder']) {
    document.querySelectorAll(`[${name}]`).forEach((el) => {
      const text = el.getAttribute(name)!;
      if (known(text)) fixed.push((lang) => el.setAttribute(name, lang === 'en' ? EN[text] : text));
    });
  }
}

/** Đổi ngôn ngữ giao diện. Phải gọi lần đầu trước khi giao diện tự ghi chữ vào trang. */
export function setInterface(lang: Lang) {
  if (!fixed.length) collect();
  if (lang === ui) return;
  ui = lang;
  document.documentElement.lang = lang;
  fixed.forEach((apply) => apply(lang));
}
