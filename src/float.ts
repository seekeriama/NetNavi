/** Navi nhỏ trên màn hình Windows. Trang này dùng cho cả hai cửa sổ: `float` là nhân vật, `bubble` là bong bóng thoại. */
import '@fontsource/be-vietnam-pro/400.css';
import '@fontsource/be-vietnam-pro/600.css';
import './float.css';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { call, on, type Desk } from './api';

const $ = <T extends HTMLElement>(id: string) => document.getElementById(id) as T;
let desk: Desk = { mode: 'idle', text: '', mood: '', labels: { hello: '', talk: '', stop: '', yes: '', no: '', close: '' } };
addEventListener('contextmenu', (e) => e.preventDefault());
document.documentElement.addEventListener('pointerenter', () => void call('desk_near'));

function navi() {
  const image = $<HTMLImageElement>('navi');
  let frames: Record<string, string> = {};
  let tick = 0;
  let timer: ReturnType<typeof setTimeout> | undefined;
  image.hidden = false;

  /** Chỉ vẽ lại khi đổi dáng, để không tốn máy lúc đứng yên. */
  const draw = () => {
    clearTimeout(timer);
    tick++;
    const even = tick % 2 === 0;
    const { mode, mood } = desk;
    const name = mode === 'idle' ? (even ? 'blink' : 'idle') : mode === 'thinking' ? 'think' : mode === 'talking' ? `${mood === 'happy' ? 'happy' : 'talk'}${even ? '' : '2'}` : 'listen';
    const frame = frames[name] ?? frames.idle;
    if (frame) image.src = `data:image/png;base64,${frame}`;
    if (mode === 'talking') timer = setTimeout(draw, 150);
    else if (mode === 'idle') timer = setTimeout(draw, even ? 130 : 3600);
  };
  on<Record<string, string>>('desk-frames', (all) => { frames = all; draw(); });
  on<Desk>('desk', (next) => { const changed = next.mode !== desk.mode; desk = next; if (changed) draw(); });

  let from: { x: number; y: number } | null = null;
  let moved = false;
  let waiting = false;
  image.addEventListener('pointerdown', (e) => {
    if (e.button !== 0) return;
    image.setPointerCapture(e.pointerId);
    from = { x: e.screenX, y: e.screenY };
    moved = false;
    void call('desk_grab');
  });
  image.addEventListener('pointermove', (e) => {
    if (!from) return;
    if (!moved && Math.hypot(e.screenX - from.x, e.screenY - from.y) < 5) return;
    if (!moved) void call('desk_bubble', { height: 0 });
    moved = true;
    if (waiting) return;
    waiting = true;
    void call('desk_drag').finally(() => { waiting = false; });
  });
  image.addEventListener('pointerup', () => {
    if (!from) return;
    from = null;
    void call(moved ? 'desk_drop' : 'desk_tap');
  });
  image.addEventListener('pointercancel', () => { if (from && moved) void call('desk_drop'); from = null; });
  image.addEventListener('contextmenu', () => void call('desk_menu'));
}

function bubble() {
  const box = $('bubble');
  const line = $('line');
  const talk = $<HTMLButtonElement>('talk');
  let open = false;
  let over = false;
  let timer: ReturnType<typeof setTimeout> | undefined;
  box.hidden = false;

  const press = (kind: string) => void call('desk_press', { kind });
  const close = () => {
    clearTimeout(timer);
    open = false;
    void call('desk_bubble', { height: 0 });
  };
  /** Rảnh rồi thì tự cất, trừ khi chuột đang ở trong bong bóng. */
  const leave = (ms: number) => {
    clearTimeout(timer);
    timer = setTimeout(() => { if (over) leave(2000); else if (desk.mode === 'idle') close(); }, ms);
  };
  const show = async (text: string) => {
    open = true;
    line.textContent = text;
    talk.textContent = desk.mode === 'listening' ? desk.labels.stop : desk.mode === 'asking' ? desk.labels.yes : desk.labels.talk;
    talk.disabled = desk.mode === 'thinking';
    $('refuse').textContent = desk.labels.no;
    $('refuse').hidden = desk.mode !== 'asking';
    $('close').textContent = desk.labels.close;
    $('close').hidden = desk.mode === 'asking';
    const place = await call<{ left: boolean; tail: number } | null>('desk_bubble', { height: box.offsetHeight + 12 });
    open = place !== null;
    if (!place) return;
    box.classList.toggle('left', place.left);
    box.style.setProperty('--tail', `${Math.min(Math.max(place.tail - 6, 26), box.offsetHeight - 26)}px`);
    line.scrollTop = desk.mode === 'talking' ? 0 : line.scrollHeight;
  };

  on<Desk>('desk', (next) => {
    const quiet = next.mode === 'idle';
    desk = next;
    clearTimeout(timer);
    if (!quiet) void show(next.text);
    else if (open) { void show(line.textContent ?? ''); leave(Math.max(6000, (line.textContent ?? '').length * 60)); }
  });
  on('desk-away', () => { open = false; });
  // Kéo navi thì bong bóng tạm cất; đang có chuyện dở thì hiện lại ở chỗ mới.
  on('desk-drop', () => { if (desk.mode !== 'idle') void show(desk.text); });
  on('desk-tap', () => {
    if (desk.mode === 'talking' && open) press('hush');
    else if (open && desk.mode === 'idle') close();
    else if (desk.mode === 'idle') { void show(desk.labels.hello); leave(15000); }
    else void show(desk.text);
  });
  box.addEventListener('pointerenter', () => { over = true; });
  box.addEventListener('pointerleave', () => { over = false; });
  talk.addEventListener('click', () => press(desk.mode === 'listening' ? 'stop' : desk.mode === 'asking' ? 'yes' : 'talk'));
  $('refuse').addEventListener('click', () => press('no'));
  $('close').addEventListener('click', () => { if (desk.mode === 'talking') press('hush'); if (desk.mode === 'listening') press('stop'); close(); });
}

if (getCurrentWindow().label === 'bubble') bubble(); else navi();
// Xin cửa sổ chính gửi lại hình và trạng thái, vì các cửa sổ không mở xong cùng lúc.
void call('desk_press', { kind: 'hello' });
