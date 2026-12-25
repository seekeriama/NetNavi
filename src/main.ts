import '@fontsource/be-vietnam-pro/400.css';
import '@fontsource/be-vietnam-pro/600.css';
import '@fontsource/be-vietnam-pro/700.css';
import './style.css';
import { call, on, phone, preview, tell, type Desk, type Model, type PocketState, type Provider, type Settings, type Snapshot, type Task } from './api';
import { Battle, CHIPS, GAUGE, PERKS, STAGES, type BattleEvent, type ChipId } from './battle';
import { explain, locale, setInterface, t, type Msg } from './i18n';
import { LEVEL, duck, music, musicOn, setMusicOn, step, stepLength } from './music';
import { clearLook, saveLook, savedLook } from './looks';
import { SHAPES, chibi, type Look } from './chibi';
import { EMOTIONS, type Emotion } from './rig';
import { ALL_SOUNDS, output, play, render, setSound, soundOn, type Sound } from './sound';
import { Stage } from './stage';
import { canListen, hasVoice, hush, isSpeaking, listenOnce, setLanguage, speak, whenSpeaking } from './voice';
import { createWarrior } from './warrior';

const $ = <T extends HTMLElement>(id: string) => document.getElementById(id) as T;
const speech = $('speech');
const message = $<HTMLInputElement>('message');
const sendButton = document.querySelector<HTMLButtonElement>('#say .main')!;
const form = $<HTMLFormElement>('settings-form');
const field = (name: string) => form.elements.namedItem(name) as HTMLInputElement;
const stage = new Stage($<HTMLCanvasElement>('stage'), createWarrior());

let snap!: Snapshot;
/** Đã khởi động xong, có thể nói chuyện. */
let ready = false;
let busy = false;
let streamed = '';
let battle: Battle | null = null;
let quiet: ReturnType<typeof setTimeout> | undefined;

/** Câu navi nói sẵn, theo ngôn ngữ navi nói. Chữ trên giao diện thì dùng `t`. */
const tr = (vi: string, en: string) => (snap.settings.language === 'en' ? en : vi);
/** Lỗi do navi nói ra. */
const sorry = (error: unknown) => explain(error, snap.settings.language);

const DOING: Record<string, Msg> = {
  load_model: 'Đang nạp model, chờ khoảng 10 giây…',
  add_task: 'Đang nhận nhiệm vụ…', list_tasks: 'Đang xem danh sách nhiệm vụ…', complete_task: 'Đang chốt nhiệm vụ…',
  remember: 'Đang ghi nhớ…', forget: 'Đang quên điều đó…', add_note: 'Đang ghi chú…', search_notes: 'Đang tìm ghi chú…',
  search_knowledge: 'Đang lục kho kiến thức…', read_knowledge: 'Đang đọc tài liệu…', open_link: 'Đang chờ cậu đồng ý…',
  play_music: 'Đang tìm nhạc…', open_app: 'Đang mở ứng dụng…', set_volume: 'Đang chỉnh âm lượng…', media: 'Đang gửi lệnh cho trình phát…', phone_status: 'Đang xem trạng thái máy…', set_alarm: 'Đang đặt báo thức…', set_timer: 'Đang hẹn giờ…', search: 'Đang mở kết quả tìm kiếm…', show_map: 'Đang mở bản đồ…', dial: 'Đang mở màn hình gọi…', draft_message: 'Đang soạn tin…',
};

function split(text: string): { emotion: Emotion; body: string } {
  const m = text.match(/^\s*\[([a-z_]*)(\]?)\s*/);
  if (!m) return { emotion: 'neutral', body: text };
  const emotion = EMOTIONS.find((e) => e === m[1]) ?? 'neutral';
  return { emotion, body: m[2] ? text.slice(m[0].length) : '' };
}

// Navi nhỏ trên màn hình Windows chỉ hiện lại những gì cửa sổ này báo sang.
const desktop = !phone && !preview;
const desk = { mode: 'idle' as Desk['mode'], text: '', mood: '' };
let frames: Record<string, string> | null = null;
function mirror(mode: Desk['mode'], text = desk.text, mood = '') {
  if (!desktop) return;
  Object.assign(desk, { mode, text, mood });
  const labels = { hello: tr('Cậu cần gì?', 'What do you need?'), talk: t('Nói'), stop: t('Dừng'), yes: t('Mở'), no: t('Không mở'), close: t('Đóng') };
  tell('desk', { ...desk, labels } satisfies Desk);
}
/** Kiểu navi nhỏ, nhớ riêng trên từng máy. */
const look = () => { const kept = localStorage.getItem('look') as Look | null; return kept && kept in SHAPES ? kept : 'head'; };
/** Ảnh của navi nhỏ. Mô hình 3D không chụp được giữa trận đấu. */
const smallNavi = async (kind = look()) => (kind === 'model' ? stage.portraits() : chibi(kind));
async function syncDesk() {
  frames = await smallNavi() ?? frames;
  await call('desk_shape', { shape: SHAPES[look()] });
  if (frames) tell('desk-frames', frames);
  mirror(desk.mode, desk.text, desk.mood); // nhãn nút có thể vừa đổi ngôn ngữ
}
/** Kết thúc câu đang nói; gọi sớm khi người dùng ngắt lời. */
let rested: () => void = () => {};
/** Đang ghi câu lệnh. */
let hearing = false;

/** Navi nói một câu: hiện chữ, đổi nét mặt, đọc thành tiếng nếu bật. */
function say(text: string, emotion: Emotion = 'neutral', problem = false, aloud = localStorage.getItem('voice') === 'on') {
  clearTimeout(quiet);
  hush();
  speech.textContent = text;
  speech.classList.toggle('problem', problem);
  speech.scrollTop = 0;
  if (battle) return;
  stage.emotion = emotion;
  stage.talking = true;
  stage.act(emotion === 'happy' ? 'cheer' : 'talk', emotion === 'happy' ? 1.8 : Infinity);
  mirror('talking', text, emotion);
  const rest = rested = () => {
    if (busy || battle || hearing) return;
    mirror('idle');
    stage.talking = false;
    stage.act('idle');
    quiet = setTimeout(() => { if (!battle) stage.emotion = 'neutral'; }, 4000);
  };
  if (!aloud || !speak(text, rest)) quiet = setTimeout(rest, Math.min(7000, 900 + text.length * 45));
}

/** Lúc navi nói, suy nghĩ hoặc đang đấu thì bỏ qua "OK Navi", để không tự nghe chính mình. */
let deaf = false;
function syncEars() {
  const next = busy || !!battle || isSpeaking();
  if (phone || preview || next === deaf) return;
  deaf = next;
  void call('wake_mute', { muted: deaf });
}
whenSpeaking(syncEars);

/** `spoken`: hỏi bằng giọng thì navi cũng trả lời bằng giọng. */
async function ask(text: string, spoken = false) {
  busy = true;
  syncEars();
  sendButton.disabled = true;
  streamed = '';
  clearTimeout(quiet);
  hush();
  stage.talking = false;
  stage.emotion = 'thinking';
  stage.act('think');
  speech.classList.remove('problem');
  speech.textContent = tr('Để tôi xem…', 'Let me see…');
  mirror('thinking', speech.textContent);
  try {
    const { emotion, body } = split(await call<string>('send', { message: text }));
    busy = false;
    say(body || tr('Xong rồi.', 'Done.'), emotion, false, spoken || undefined);
  } catch (error) {
    busy = false;
    if (!message.value) message.value = text;
    say(sorry(error), 'sad', true);
  } finally {
    busy = false;
    sendButton.disabled = false;
    $('ask').hidden = true;
    syncEars();
  }
}

$<HTMLFormElement>('say').addEventListener('submit', (e) => {
  e.preventDefault();
  const text = message.value.trim();
  if (!text || busy) return;
  message.value = '';
  void ask(text);
});

on('navi-step', () => { streamed = ''; });
on<string>('navi-text', (chunk) => {
  streamed += chunk;
  const { emotion, body } = split(streamed);
  if (!body) return;
  speech.textContent = body;
  if (battle) return;
  stage.emotion = emotion;
  stage.talking = true;
  stage.act('talk');
  mirror('talking', body, emotion);
});
on<{ name: string }>('navi-using', ({ name }) => {
  speech.textContent = t(DOING[name] ?? 'Đang xử lý…');
  mirror('thinking', speech.textContent);
  stage.talking = false;
  stage.act('think');
});
on<string>('navi-approve', (url) => {
  $('ask-url').textContent = url;
  $('ask').hidden = false;
  $('ask-no').focus();
  mirror('asking', `${tr('Mở liên kết này nhé?', 'Open this link?')}\n${url}`);
});
on('navi-approve-end', () => { $('ask').hidden = true; if (busy) mirror('thinking', tr('Để tôi xem…', 'Let me see…')); });
for (const [id, yes] of [['ask-yes', true], ['ask-no', false]] as const) {
  $(id).addEventListener('click', () => { $('ask').hidden = true; mirror('thinking', tr('Để tôi xem…', 'Let me see…')); void call('approve', { yes }); });
}
// Nhắc việc: trên máy tính thì đọc to, và chờ tới lúc rảnh chứ không bỏ qua.
const reminders: string[] = [];
let reminding: ReturnType<typeof setInterval> | undefined;
function remind() {
  if (busy || hearing || isSpeaking()) return;
  const text = reminders.shift();
  if (!text) { clearInterval(reminding); reminding = undefined; return; }
  const aloud = localStorage.getItem('remind') !== 'off';
  play('ready');
  if (!battle) say(text, 'surprised', false, aloud);
  else if (aloud) speak(text, () => {});
}
on<Task>('navi-reminder', (task) => {
  const text = tr(`Đến giờ rồi: ${task.title}.`, `It's time: ${task.title}.`);
  if (!desktop) { if (!busy) say(text, 'surprised'); return; }
  const user = snap.settings.user_name;
  reminders.push(user ? tr(`${user} ơi, đến giờ rồi: ${task.title}.`, `${user}, it's time: ${task.title}.`) : text);
  reminding ??= setInterval(remind, 1500);
  remind();
});
on('navi-state', () => void refresh().then(() => { if (history.open) showHistory(); }));
on('navi-battle', () => startBattle());

// Nói bằng giọng
if (phone) {
  // Model trên máy và thư mục kho kiến thức chỉ có ở máy tính; trình chọn file Android không biết đuôi .vrm.
  document.querySelectorAll<HTMLElement>('[data-desktop]').forEach((e) => { e.hidden = true; });
  document.querySelector('option[value="local"]')!.remove();
  document.querySelector('[name="vrm"]')!.removeAttribute('accept');
}
/** Vẽ lại chữ của phần nghe, vì `refresh` có thể vừa đổi ngôn ngữ. */
let showEars = () => {};
if (canListen) {
  const mic = $<HTMLButtonElement>('mic');
  let stop: (() => void) | null = null;
  mic.hidden = false;
  let ears = 'off';
  showEars = () => {
    mic.textContent = t(hearing ? 'Dừng' : 'Nói');
    if (phone) return;
    const problem = ears.startsWith('error:');
    $('wake-state').hidden = ears === 'off' || ears === 'listening';
    $('wake-state').classList.toggle('problem', problem);
    $('wake-state').textContent = problem ? explain(ears.slice(6)) : t(ears === 'paused' ? 'Tạm dừng nghe, micro đã tắt' : 'Đang chờ “OK Navi”');
  };
  const listen = (started = false) => {
    clearTimeout(quiet);
    hush();
    hearing = true;
    showEars();
    speech.classList.remove('problem');
    speech.textContent = tr('Tôi đang nghe…', "I'm listening…");
    mirror('listening', speech.textContent);
    stage.talking = false;
    stage.act('listen');
    stop = listenOnce((text) => { message.value = text; }, (heard, error = '') => {
      stop = null;
      hearing = false;
      showEars();
      stage.act('idle');
      message.value = '';
      if (battle) return mirror('idle');
      if (error === 'mic') say(tr('Micro vừa mất kết nối. Cậu kiểm tra lại giúp tôi nhé.', 'I lost the microphone. Could you check it?'), 'sad', true);
      else if (error && !phone && error !== 'aborted') say(sorry(error), 'sad', true);
      else if (heard && !busy) void ask(heard, true);
      else if (error.includes('denied')) say(tr('Tôi cần quyền micro để nghe cậu. Bật trong Cài đặt của điện thoại, mục Ứng dụng, NetNavi, Quyền nhé.', 'I need microphone access to hear you. Turn it on in phone Settings, Apps, NetNavi, Permissions.'), 'sad', true);
      else if (error.includes('network')) say(tr('Mất mạng nên tôi chưa nghe được. Cậu thử lại nhé.', "I couldn't hear you without a connection. Try again?"), 'sad', true);
      else if (!error || error.includes('no-speech') || error.includes('aborted')) say(tr('Tôi chưa nghe rõ. Bấm Nói rồi thử lại nhé.', "I didn't catch that. Tap the button and try again."));
      else say(tr('Máy này chưa nhận giọng nói được, cậu gõ giúp tôi nhé.', "Voice input isn't working on this device. Type it for me?"), 'sad', true);
    }, started);
  };
  mic.addEventListener('click', () => {
    if (stop) return stop();
    if (!busy) listen();
  });
  on('wake-word', () => {
    if (busy || battle || stop) { if (!stop) void call('wake_stop'); return; }
    document.querySelectorAll('dialog').forEach((d) => d.close());
    play('ready');
    listen(true);
  });
  if (!phone) {
    // Nằm trong khay thì ngừng vẽ 3D; WebView không tự biết cửa sổ đã ẩn.
    on<boolean>('navi-shown', (shown) => stage.pause(!shown));
    void call<boolean>('window_shown').then((shown) => stage.pause(!shown));
    const show = (state: string) => {
      ears = state;
      showEars();
      // Cửa sổ này thường đang ẩn, nên lỗi micro phải nói ra ở bong bóng.
      if (state.startsWith('error:') && ready && !busy) say(sorry(state.slice(6)), 'sad', true);
    };
    on<string>('wake-state', show);
    void call<string>('wake_state').then(show);
  }
}

if (desktop) on<string>('desk-press', (kind) => {
  if (kind === 'hello') { if (ready) { if (frames) tell('desk-frames', frames); mirror(desk.mode); } }
  else if (kind === 'hush') { clearTimeout(quiet); hush(); rested(); }
  else if (kind === 'talk' || kind === 'stop') { if (hearing === (kind === 'stop')) $('mic').click(); }
  else if (!$('ask').hidden) $(kind === 'yes' ? 'ask-yes' : 'ask-no').click();
});

// Navi nổi trên ứng dụng khác
const floating = () => phone && localStorage.getItem('float') === 'on';
async function syncFloat(redraw = true) {
  if (!phone) return desktop ? syncDesk() : undefined;
  const labels = {
    running: tr(`${snap.settings.navi_name} đang ở cạnh cậu`, `${snap.settings.navi_name} is with you`),
    hello: tr('Cậu cần gì?', 'What do you need?'), talk: t('Nói'), stop: t('Dừng'), open: t('Mở app'), hide: t('Ẩn'),
    listening: tr('Tôi đang nghe…', "I'm listening…"), thinking: tr('Để tôi xem…', 'Let me see…'),
    ask: tr('Mở liên kết này nhé?', 'Open this link?'), yes: t('Mở'), no: t('Không mở'),
    unheard: tr('Tôi chưa nghe rõ. Bấm Nói rồi thử lại nhé.', "I didn't catch that. Tap Talk and try again."),
    denied: tr('Tôi cần quyền micro. Mở app rồi bấm Nói một lần để cho phép nhé.', 'I need microphone access. Open the app and tap the talk button once to allow it.'),
    network: tr('Mất mạng nên tôi chưa nghe được.', "I couldn't hear you without a connection."),
    unavailable: tr('Máy này chưa nhận giọng nói được.', "Voice input isn't working on this device."),
  };
  const frames = redraw && floating() ? await smallNavi() : null;
  const on = await call<boolean>('float_set', { enabled: floating(), language: snap.settings.language === 'en' ? 'en-US' : 'vi-VN', labels, frames, shape: SHAPES[look()] });
  $('float-state').textContent = floating() && !on ? t('Chưa có quyền. Bật “Xuất hiện trên cùng” cho NetNavi trong Cài đặt của máy.') : '';
}
if (phone) {
  $('float-row').hidden = false;
  $('pocket-box').hidden = false;
  field('float').addEventListener('change', async () => {
    if (!field('float').checked) return;
    // Trang cấp quyền của hệ thống tự mở nếu chưa có quyền.
    if (!await call<boolean>('float_permission')) $('float-state').textContent = t('Bật quyền cho NetNavi ở trang vừa mở, rồi quay lại đây bấm Lưu.');
  });
  document.addEventListener('visibilitychange', () => { if (!document.hidden && floating()) void syncFloat(false).catch(console.error); });
}
on<{ text: string; problem: boolean }>('navi-said', ({ text, problem }) => {
  const { emotion, body } = split(text);
  if (!busy) say(problem ? sorry(body || text) : body || text, problem ? 'sad' : emotion, problem, false); // navi nổi đã đọc rồi
});

// Trạng thái
function item(text: string, detail: string, action: string, run: () => Promise<unknown>) {
  const li = document.createElement('li');
  const span = document.createElement('span');
  span.textContent = text;
  if (detail) span.append(Object.assign(document.createElement('small'), { textContent: detail }));
  const button = Object.assign(document.createElement('button'), { type: 'button', textContent: action });
  button.addEventListener('click', () => void run());
  li.append(span, button);
  return li;
}

const empty = (text: string) => Object.assign(document.createElement('li'), { textContent: text });

async function refresh() {
  snap = await call<Snapshot>('snapshot');
  const { settings: s, level, xp } = snap;
  setInterface(s.ui_language);
  setLanguage(s.language);
  showEars();
  showMute();
  const floor = 50 * level * (level - 1);
  $('name').textContent = s.navi_name;
  $('rank').textContent = t('Cấp {level}, thắng {wins} trận', { level, wins: snap.wins });
  $<HTMLProgressElement>('xp').value = (xp - floor) / (100 * level);
  message.placeholder = t('Giao việc cho {name}', { name: s.navi_name });
  const open = snap.tasks.filter((t) => !t.done);
  $('open-tasks').textContent = open.length ? t('Nhiệm vụ ({n})', { n: open.length }) : t('Nhiệm vụ');
  $('task-list').replaceChildren(...(open.length
    ? open.map((task) => item(task.title, task.due ? new Date(task.due).toLocaleString(locale(), { dateStyle: 'short', timeStyle: 'short' }) : '', t('Xong'), async () => {
        const reward = await call<string>('complete_task', { id: task.id });
        if (!busy) say(tr(`Xong "${task.title}"! Mình nhận được ${reward ?? 'thưởng'}!`, `"${task.title}" is done! We earned a battle chip!`), 'happy');
      }))
    : [empty(t('Chưa có nhiệm vụ nào.'))]));
  $('chip-list').replaceChildren(...(Object.keys(CHIPS) as ChipId[]).filter((id) => snap.chips[id]).map((id) => {
    const li = empty('');
    const span = Object.assign(document.createElement('span'), { textContent: t(CHIPS[id].name) });
    span.append(Object.assign(document.createElement('small'), { textContent: t(CHIPS[id].hint) }));
    li.append(span, t('Cấp {level}', { level: snap.chips[id]! }));
    return li;
  }));
  $('memory-list').replaceChildren(...(snap.memories.length
    ? snap.memories.map((m) => item(m.text, m.at, t('Quên'), () => call('forget', { id: m.id })))
    : [empty(t('Navi chưa nhớ điều gì về bạn.'))]));
}

$<HTMLFormElement>('new-task').addEventListener('submit', async (e) => {
  e.preventDefault();
  const form = e.currentTarget as HTMLFormElement;
  const data = new FormData(form);
  await call('add_task', { title: data.get('title'), due: data.get('due') || null });
  form.reset();
});

// Cài đặt
const fail = (error: unknown) => { $('settings-error').textContent = explain(error); };

let models: Model[] = [];
let picked = '';
const price = (m: Model) => m.free ? t('miễn phí') : m.input === null || m.output === null ? t('giá tùy model') : `$${+m.input.toFixed(2)} / $${+m.output.toFixed(2)}`;

function showModels() {
  const words = $<HTMLInputElement>('model-search').value.toLowerCase().split(/\s+/).filter(Boolean);
  const freeOnly = $<HTMLInputElement>('model-free').checked;
  const found = models.filter((m) => (!freeOnly || m.free) && words.every((w) => `${m.name} ${m.id}`.toLowerCase().includes(w)));
  $('model-list').replaceChildren(...found.map((m) => new Option(`${m.name}, ${price(m)}`, m.id, false, m.id === picked)));
  const now = models.find((m) => m.id === picked);
  $('model-picked').textContent = !picked ? t('Chưa chọn model.')
    : now?.free ? t('Đang chọn {model}. Model miễn phí bị giới hạn lượt, không tra được web, và nhà cung cấp có thể lưu nội dung để huấn luyện.', { model: picked })
    : now ? t('Đang chọn {model}, {price} cho 1 triệu token vào / ra.', { model: picked, price: price(now) })
    : t('Đang chọn {model}.', { model: picked });
}

async function showProvider() {
  const provider = field('provider').value as Provider;
  form.querySelectorAll<HTMLElement>('[data-for]').forEach((el) => { el.hidden = !el.dataset.for!.split(' ').includes(provider); });
  if (provider === 'local') return void findLocal();
  const router = provider === 'openrouter';
  $('key-label').textContent = t(router ? 'Key OpenRouter' : 'API key Anthropic');
  $('key-state').textContent = snap.has_key[provider] ? t('Đã có key. Để trống nếu không đổi.')
    : t('Chưa có. Tạo key tại {site} rồi dán vào đây.', { site: router ? 'openrouter.ai/keys' : 'platform.claude.com' });
  if (!router) return;
  showModels();
  if (models.length) return;
  $('model-picked').textContent = t('Đang tải danh sách model…');
  try {
    models = await call<Model[]>('list_models', { provider, url: '', script: '' });
    const now = models.find((m) => m.id === picked);
    if (now) $<HTMLInputElement>('model-free').checked = now.free;
    showModels();
  } catch (error) { $('model-picked').textContent = explain(error); }
}

async function findLocal() {
  const list = $<HTMLSelectElement>('local-list');
  const chosen = list.value || snap.settings.local_model;
  $('local-state').textContent = t('Đang tìm model…');
  try {
    const found = await call<Model[]>('list_models', { provider: 'local', url: field('local_url').value, script: field('server_script').value });
    list.replaceChildren(...found.map((m) => new Option(m.name, m.id, false, m.id === chosen)));
    $('local-state').textContent = t(found.length ? 'Miễn phí, không cần mạng, dữ liệu không rời máy. Navi không tra web được khi dùng model này.' : 'Máy chủ đang chạy nhưng chưa có model nào.');
  } catch (error) {
    list.replaceChildren(...(chosen ? [new Option(chosen, chosen)] : []));
    $('local-state').textContent = explain(error);
  }
}

async function showWake() {
  const { wake, mic, sensitivity } = snap.settings;
  field('wake').checked = wake;
  field('sensitivity').value = sensitivity;
  const list = field('mic') as unknown as HTMLSelectElement;
  list.replaceChildren(new Option(t('Micro mặc định của Windows'), ''), ...(mic ? [new Option(t('Micro đã chọn (đang không cắm)'), mic, false, true)] : []));
  if (preview) return;
  field('autostart').checked = await call<boolean>('autostart');
  const mics = await call<{ id: string; name: string }[]>('wake_mics');
  if (mics.some((m) => m.id === mic)) list.options[1].remove();
  list.append(...mics.map((m) => new Option(m.name, m.id, false, m.id === mic)));
}

// AI ngay trên điện thoại
let pocket: PocketState['status'] = 'none';
let pocketTimer: ReturnType<typeof setTimeout> | undefined;
async function showPocket() {
  clearTimeout(pocketTimer);
  if (!phone) return;
  const button = $<HTMLButtonElement>('pocket-model');
  try {
    const now = await call<PocketState>('pocket_state');
    pocket = now.status;
    const gb = (n: number) => (n / 1e9).toLocaleString(locale(), { minimumFractionDigits: 1, maximumFractionDigits: 1 });
    const size = { done: gb(now.done), total: gb(now.total) };
    $('pocket-state').textContent = explain(now.problem) || {
      none: t('Chưa có model. Tải {total} GB từ Hugging Face, chỉ qua Wi-Fi.', size),
      waiting: t(now.hot ? 'Đã tải {done} / {total} GB. Điện thoại đang nóng, máy sẽ tự tải tiếp khi nguội.' : 'Đã tải {done} / {total} GB. Đang chờ Wi-Fi hoặc chờ máy bắt đầu tải.', size),
      downloading: t('Đã tải {done} / {total} GB. Cậu có thể đóng app, máy vẫn tải tiếp.', size),
      checking: t('Đang kiểm tra model…'),
      ready: t('Model đã sẵn sàng.'),
    }[now.status];
    button.textContent = t(({ none: 'Tải model', waiting: 'Hủy tải', downloading: 'Hủy tải', checking: 'Đang kiểm tra', ready: 'Xóa model khỏi máy' } as const)[now.status]);
    button.disabled = now.status === 'checking';
    $('pocket-progress').hidden = now.status !== 'downloading' && now.status !== 'waiting';
    Object.assign($<HTMLProgressElement>('pocket-progress'), { max: now.total, value: now.done });
  } catch (error) { $('pocket-state').textContent = explain(error); }
  if ($<HTMLDialogElement>('settings').open && pocket !== 'none' && pocket !== 'ready') pocketTimer = setTimeout(() => void showPocket(), 1500);
}
$('pocket-model').addEventListener('click', async () => {
  const button = $<HTMLButtonElement>('pocket-model');
  // Bấm hai lần mới xóa, vì tải lại rất lâu.
  if (pocket === 'ready' && button.textContent !== t('Bấm lần nữa để xóa')) { button.textContent = t('Bấm lần nữa để xóa'); return; }
  button.disabled = true;
  try {
    await call(pocket === 'none' ? 'pocket_download' : 'pocket_remove');
    await showPocket();
  } catch (error) { $('pocket-state').textContent = explain(error); }
  button.disabled = false;
});

function openSettings() {
  picked = snap.settings.openrouter_model;
  for (const name of ['provider', 'navi_name', 'user_name', 'model', 'local_url', 'server_script', 'ui_language', 'language', 'knowledge_dir'] as const) field(name).value = snap.settings[name];
  field('key').value = '';
  field('voice').checked = localStorage.getItem('voice') === 'on';
  field('remind').checked = localStorage.getItem('remind') !== 'off';
  field('float').checked = floating();
  field('pocket').value = snap.settings.pocket;
  field('look').value = look();
  void showLook();
  if (!phone) void showWake();
  void showProvider();
  $('voice-state').textContent = hasVoice() ? '' : t(phone ? 'Điện thoại chưa có giọng đọc cho ngôn ngữ này. Thêm trong Cài đặt của máy, tìm “Chuyển văn bản sang lời nói”.' : 'Chưa có giọng đọc. Chạy models.ps1 trong thư mục dự án để tải giọng tiếng Việt.');
  $('settings-error').textContent = '';
  $<HTMLDialogElement>('settings').showModal();
  void showPocket();
}

/** Hình xem trước của kiểu đang chọn. */
async function showLook() {
  const all = await smallNavi(field('look').value as Look);
  if (all) $<HTMLImageElement>('look-image').src = `data:image/png;base64,${all.idle}`;
}
field('look').addEventListener('change', () => void showLook());
field('provider').addEventListener('change', () => { field('key').value = ''; void showProvider(); });
$('local-refresh').addEventListener('click', () => void findLocal());
$('model-search').addEventListener('input', showModels);
$('model-search').addEventListener('keydown', (e) => { if (e.key === 'Enter') e.preventDefault(); });
$('model-free').addEventListener('change', showModels);
$('model-list').addEventListener('change', () => { picked = $<HTMLSelectElement>('model-list').value; showModels(); });

form.addEventListener('submit', async (e) => {
  e.preventDefault();
  try {
    const values = Object.fromEntries(['provider', 'navi_name', 'user_name', 'model', 'local_url', 'server_script', 'ui_language', 'language', 'knowledge_dir'].map((n) => [n, field(n).value.trim()]));
    const settings = { ...values, openrouter_model: picked, local_model: $<HTMLSelectElement>('local-list').value || snap.settings.local_model, wake: field('wake').checked, mic: field('mic').value, sensitivity: field('sensitivity').value, pocket: field('pocket').value } as unknown as Settings;
    if (phone && settings.pocket !== 'off' && pocket !== 'ready') throw new Error('Tải model xong rồi hãy bật AI trên điện thoại nhé.');
    await call('save_settings', { settings });
    if (!phone && !preview) await call('set_autostart', { on: field('autostart').checked });
    if (settings.provider !== 'local' && field('key').value) await call('save_key', { provider: settings.provider, key: field('key').value });
    localStorage.setItem('voice', field('voice').checked ? 'on' : 'off');
    localStorage.setItem('remind', field('remind').checked ? 'on' : 'off');
    localStorage.setItem('look', field('look').value);
    localStorage.setItem('float', field('float').checked ? 'on' : 'off');
    const file = field('vrm').files?.[0];
    if (file) {
      const data = await file.arrayBuffer();
      const { loadVrm } = await import('./vrm');
      stage.setRig(await loadVrm(data));
      await saveLook(data);
      field('vrm').value = '';
    }
    field('key').value = '';
    await refresh();
    await syncFloat();
    $<HTMLDialogElement>('settings').close();
  } catch (error) { fail(error); }
});
$('default-look').addEventListener('click', async () => {
  try { await clearLook(); stage.setRig(createWarrior()); await syncFloat(); } catch (error) { fail(error); }
});

$('open-settings').addEventListener('click', openSettings);
// Hội thoại
const history = $<HTMLDialogElement>('history');
function showHistory() {
  $('chat-list').replaceChildren(...snap.chat.map(({ who, text }) => {
    const li = document.createElement('li');
    li.className = who;
    const name = document.createElement('span');
    name.className = 'sr';
    name.textContent = who === 'user' ? t('Cậu: ') : `${snap.settings.navi_name}: `;
    li.append(name, who === 'user' ? text : split(text).body || text);
    return li;
  }));
  $('history-state').textContent = snap.chat.length ? '' : t('Chưa có tin nào.');
  $<HTMLButtonElement>('clear-chat').disabled = !snap.chat.length;
  $('clear-chat').textContent = t('Xóa lịch sử');
  $('chat-list').scrollTop = $('chat-list').scrollHeight;
}
$('open-history').addEventListener('click', () => { history.showModal(); showHistory(); });
$('clear-chat').addEventListener('click', async () => {
  // Bấm hai lần mới xóa, vì không khôi phục được.
  if ($('clear-chat').textContent === t('Xóa lịch sử')) {
    $('clear-chat').textContent = t('Bấm lần nữa để xóa');
    $('history-state').textContent = t('Xóa hẳn các tin này. {name} vẫn giữ nhiệm vụ, ghi chú và trí nhớ.', { name: snap.settings.navi_name });
    return;
  }
  try {
    await call('clear_chat');
    await refresh();
    showHistory();
  } catch (error) { $('history-state').textContent = explain(error); }
});

$('open-tasks').addEventListener('click', () => $<HTMLDialogElement>('tasks').showModal());
document.querySelectorAll<HTMLButtonElement>('.close').forEach((b) => b.addEventListener('click', () => b.closest('dialog')!.close()));

// Chiến đấu
function startBattle() {
  if (battle) return;
  document.querySelectorAll('dialog').forEach((d) => d.close());
  hush();
  clearTimeout(quiet);
  stage.talking = false;
  mirror('idle');
  const b = battle = new Battle(snap.level, snap.wins, snap.chips);
  syncEars();
  (document.activeElement as HTMLElement | null)?.blur();
  $('app').classList.add('diving');
  $('talk').hidden = true;
  alerted.clear();
  leaving = false;
  play('jack');
  stage.jack(() => {
    $('app').classList.add('fighting');
    showStage(b);
    drawn = '';
    stage.startBattle(b, onBattle);
    if (import.meta.env.MODE === 'shot') Object.assign(window, { battle: b, sounds: { ALL_SOUNDS, output, render, step, stepLength, LEVEL } });
  }, () => {
    $('app').classList.remove('diving');
    $('fight').hidden = false;
  });
}

const TIPS: Msg[] = [
  'Virus nháy đỏ là lúc sắp đánh. Chém đúng lúc đó để phản đòn.',
  'Khiên chặn đạn thường. Chém hoặc giữ nút Bắn để phá khiên.',
  'Chém liền 3 đòn, đòn cuối mạnh nhất. Trùm nổi giận khi còn nửa máu.',
];
let total = 1;
function showStage(b: Battle) {
  total = b.enemies.reduce((sum, e) => sum + e.max, 0);
  $('virus-name').textContent = b.stage === STAGES ? t('Trùm Hắc Lõi') : t('Virus, đợt {n}/{all}', { n: b.stage, all: STAGES });
  $('tip').textContent = t(TIPS[b.stage - 1]);
  $('tip').hidden = false;
  $('perks').hidden = true;
  $('fight').classList.remove('choosing');
}

function offerPerks(b: Battle) {
  $('tip').textContent = t('Sạch đợt {n}! Chọn một nâng cấp cho trận này.', { n: b.stage });
  $('perks').replaceChildren(...b.offers.map((id, i) => {
    const button = Object.assign(document.createElement('button'), { type: 'button', textContent: t(PERKS[id].name) });
    button.append(Object.assign(document.createElement('small'), { textContent: t(PERKS[id].hint) }));
    button.addEventListener('click', () => pick(i));
    return button;
  }));
  $('perks').hidden = false;
  $('fight').classList.add('choosing');
}

function pick(i: number) {
  if (!battle?.offers[i]) return;
  battle.choose(i);
  play('pick');
  showStage(battle);
}

/** Chip đang vẽ, để chỉ dựng lại nút khi bài trên tay đổi. */
let drawn = '';
function drawChips(b: Battle) {
  if (drawn !== b.hand.join()) {
    drawn = b.hand.join();
    $('chips').replaceChildren(...b.hand.map((id, slot) => {
      const button = Object.assign(document.createElement('button'), { type: 'button', textContent: t(CHIPS[id].name), title: t(CHIPS[id].hint) });
      button.style.setProperty('--chip', CHIPS[id].color);
      button.addEventListener('pointerdown', () => chip(slot));
      return button;
    }));
  }
  $('chips').querySelectorAll('button').forEach((el) => { el.disabled = b.gauge < GAUGE; });
  Object.assign($<HTMLProgressElement>('gauge'), { max: GAUGE, value: b.gauge });
}

function chip(slot: number) {
  if (!battle || $('fight').hidden) return;
  const id = battle.hand[slot];
  if (battle.over || battle.offers.length || battle.gauge < GAUGE) return;
  stage.flare(id);
  play(id);
  const events = battle.useChip(slot);
  stage.react(events);
  onBattle(events, battle);
}

/** Virus đã được báo "sắp đánh", để mỗi đòn chỉ kêu một lần. */
const alerted = new Set<number>();
let charged = false;
let leaving = false;
function sound(events: BattleEvent[], b: Battle) {
  const has = (e: BattleEvent) => events.includes(e);
  const names: Sound[] = [];
  if (has('slash')) names.push(`slash${b.last.step as 1 | 2 | 3}`);
  if (has('counter')) names.push('counter');
  else if (has('hit-virus') && !has('chip')) names.push(has('slash') && b.last.step === 3 ? 'heavy' : 'hit');
  if (has('hit-navi')) names.push('hurt');
  for (const e of ['guarded', 'blocked', 'dodge', 'kill', 'cleared', 'won', 'lost'] as const) if (has(e)) names.push(e);
  for (const e of b.enemies) {
    const open = !!e.warning && e.warning.left <= b.counterWindow;
    if (open && !alerted.has(e.id)) names.push('alert');
    if (open) alerted.add(e.id); else alerted.delete(e.id);
  }
  if (b.charge >= 1 && !charged) names.push('ready');
  charged = b.charge >= 1;
  if (names.includes('alert') && soundOn()) duck();
  play(...names);
  const boss = b.enemies.find((e) => e.kind === 'boss');
  music(b.over || leaving ? null : !boss ? 'fight' : boss.hp < boss.max / 2 ? 'rage' : 'boss', b.offers.length > 0);
}

function onBattle(events: BattleEvent[], b: Battle) {
  sound(events, b);
  const bar = (id: string, f: { hp: number; max: number }) => Object.assign($<HTMLProgressElement>(id), { max: f.max, value: f.hp });
  bar('hp-navi', b.navi);
  bar('hp-virus', { hp: b.enemies.reduce((sum, e) => sum + e.hp, 0), max: Math.max(total, 1) });
  drawChips(b);
  $<HTMLButtonElement>('slash').disabled = b.slashWait > 0;
  if (events.includes('cleared')) offerPerks(b);
  if (events.includes('won')) {
    void call('battle_won');
    setTimeout(() => leaveBattle(tr('Virus bị xóa sổ! Hai ta phối hợp quá đỉnh!', 'Virus deleted! We crushed it together!'), 'happy'), 1500);
  } else if (events.includes('lost')) setTimeout(() => leaveBattle(tr('Chưa xong đâu! Sửa giáp xong mình quay lại thắng nó!', "This isn't over! Patch my armor and we'll beat it!"), 'sad'), 1500);
}

function leaveBattle(text: string, emotion: Emotion) {
  if (!battle || $('fight').hidden) return;
  $('fight').hidden = true;
  $('tip').hidden = true;
  leaving = true;
  music(null);
  play('jack');
  $('app').classList.add('diving');
  stage.jack(() => {
    battle = null;
    syncEars();
    $('app').classList.remove('fighting');
    stage.endBattle();
  }, () => {
    $('app').classList.remove('diving');
    $('talk').hidden = false;
    say(text, emotion);
  });
}

const attack = (kind: 'press' | 'release' | 'slash') => {
  if (!battle || $('fight').hidden) return;
  const events = battle[kind]();
  if (events.includes('shoot')) play(kind === 'release' ? 'charged' : 'shoot');
  stage.react(events);
  onBattle(events, battle);
};
const showMute = () => {
  $('mute').textContent = t(soundOn() ? 'Tắt tiếng động' : 'Bật tiếng động');
  $('mute-music').textContent = t(musicOn() ? 'Tắt nhạc' : 'Bật nhạc');
};
$('mute-music').addEventListener('click', () => { setMusicOn(!musicOn()); showMute(); });
$('mute').addEventListener('click', () => { setSound(!soundOn()); showMute(); play('pick'); });
showMute();
$('open-battle').addEventListener('click', startBattle);
$('leave').addEventListener('click', () => leaveBattle(tr('Rút lui an toàn.', 'Safely logged out.'), 'neutral'));
$('shoot').addEventListener('pointerdown', () => attack('press'));
for (const end of ['pointerup', 'pointercancel', 'blur']) addEventListener(end, () => attack('release'));
$('slash').addEventListener('pointerdown', () => attack('slash'));
document.querySelectorAll<HTMLButtonElement>('[data-move]').forEach((b) => b.addEventListener('pointerdown', () => {
  const [dc, dr] = b.dataset.move!.split(',').map(Number);
  battle?.move(dc, dr);
}));
addEventListener('keydown', (e) => {
  if (!battle) return;
  const move = ({ ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, 1], ArrowDown: [0, -1] } as Record<string, [number, number]>)[e.key];
  if (move) battle.move(...move);
  else if (e.code === 'Space' || e.key === 'z') { if (!e.repeat) attack('press'); }
  else if (e.key === 'x') attack('slash');
  else if ('123'.includes(e.key)) { const i = Number(e.key) - 1; if (battle.offers.length) pick(i); else chip(i); }
  else return;
  e.preventDefault();
});

addEventListener('keyup', (e) => { if (e.code === 'Space' || e.key === 'z') attack('release'); });

// Khởi động
if (import.meta.env.MODE === 'shot') Object.assign(window, { stage });
await refresh();
try {
  const look = await savedLook();
  if (look) {
    const { loadVrm } = await import('./vrm');
    stage.setRig(await loadVrm(look));
  }
} catch (error) { console.error('Không tải được ngoại hình đã lưu', error); }
if (floating()) await syncFloat().catch(console.error);
if (desktop) await syncDesk().catch(console.error);
ready = true;
const deafness = desktop ? await call<string>('wake_state') : '';
if (preview) say(tr('Đây là bản xem trước giao diện, tôi chưa có bộ não. Cậu vẫn đấu với virus được.', 'This is a preview, so I have no brain yet. You can still battle viruses.'));
else if (deafness.startsWith('error:')) say(sorry(deafness.slice(6)), 'sad', true);
else if (snap.settings.pocket !== 'only' && snap.settings.provider !== 'local' && !snap.has_key[snap.settings.provider]) say(tr(`Tôi là ${snap.settings.navi_name}. Mở Cài đặt, thêm API key${phone ? '' : ' hoặc chọn model trên máy'} để đánh thức tôi nhé.`, `I'm ${snap.settings.navi_name}. Open Settings and add an API key${phone ? '' : ' or choose a local model'} to wake me up.`));
else say(snap.settings.user_name ? tr(`${snap.settings.user_name}, tôi sẵn sàng rồi.`, `${snap.settings.user_name}, I'm ready.`) : tr('Tôi sẵn sàng rồi! Cậu tên gì?', "I'm fired up and ready! What's your name?"), 'happy');
