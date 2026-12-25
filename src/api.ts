import { invoke, isTauri } from '@tauri-apps/api/core';
import { emit, listen } from '@tauri-apps/api/event';
import type { ChipId } from './battle';
import type { Lang } from './i18n';

export interface Task { id: number; title: string; due: string | null; done: boolean }
export interface Entry { id: number; text: string; at: string }
export type Provider = 'anthropic' | 'openrouter' | 'local';
export interface Settings { provider: Provider; navi_name: string; user_name: string; model: string; openrouter_model: string; local_model: string; local_url: string; server_script: string; ui_language: Lang; language: Lang; knowledge_dir: string; wake: boolean; mic: string; sensitivity: 'low' | 'medium' | 'high'; pocket: 'off' | 'first' | 'only' }
/** Model AI chạy trên điện thoại. */
export interface PocketState { status: 'none' | 'waiting' | 'downloading' | 'checking' | 'ready'; done: number; total: number; problem: string; hot: boolean }
export interface Model { id: string; name: string; input: number | null; output: number | null; free: boolean }
export interface Snapshot {
  settings: Settings; memories: Entry[]; notes: Entry[]; tasks: Task[];
  chat: { who: 'user' | 'navi'; text: string }[];
  xp: number; wins: number; chips: Partial<Record<ChipId, number>>; level: number; has_key: Record<'anthropic' | 'openrouter', boolean>;
}

/** Trạng thái gửi cho navi nhỏ trên màn hình Windows. */
export interface Desk {
  mode: 'idle' | 'listening' | 'thinking' | 'talking' | 'asking'; text: string; mood: string;
  labels: Record<'hello' | 'talk' | 'stop' | 'yes' | 'no' | 'close', string>;
}

/** Mở bằng trình duyệt thường (không có lõi Rust): giao diện chạy với dữ liệu tạm, navi không suy nghĩ thật. */
export const preview = !isTauri();
export const phone = !preview && /android/i.test(navigator.userAgent);

const temp: Snapshot = {
  settings: { provider: 'anthropic', navi_name: 'Astra', user_name: '', model: 'claude-opus-5-6', openrouter_model: '', local_model: '', local_url: 'http://localhost:1234/v1', server_script: '', ui_language: 'vi', language: 'vi', knowledge_dir: '', wake: false, mic: '', sensitivity: 'medium', pocket: 'off' },
  memories: [], notes: [], tasks: [],
  chat: [{ who: 'user', text: 'Search YouTube for Linkin Park' }, { who: 'navi', text: '[happy] Đang tìm Linkin Park trong YouTube, cậu chọn video nhé!' }],
  chips: { cannon: 1, sweep: 1, heal: 1 }, xp: 0, wins: 0, level: 1, has_key: { anthropic: false, openrouter: false },
};
const handlers = new Map<string, ((p: never) => void)[]>();

function fire(event: string) {
  handlers.get(event)?.forEach((h) => h(undefined as never));
}

function fake(command: string, args: Record<string, unknown>): unknown {
  switch (command) {
    case 'snapshot': return structuredClone(temp);
    case 'send': throw 'Đây là bản xem trước trong trình duyệt. Mở ứng dụng NetNavi để trò chuyện thật.';
    case 'list_models': throw 'Mở ứng dụng NetNavi để tải danh sách model.';
    case 'add_task': temp.tasks.push({ id: Date.now(), title: String(args.title), due: (args.due as string) || null, done: false }); break;
    case 'complete_task': temp.tasks.find((t) => t.id === args.id)!.done = true; temp.xp += 20; break;
    case 'save_settings': temp.settings = args.settings as Settings; break;
    case 'clear_chat': temp.chat = []; break;
    case 'battle_won': temp.wins++; temp.xp += 15; break;
  }
  temp.level = Math.floor((1 + Math.sqrt(1 + (4 * temp.xp) / 50)) / 2);
  fire('navi-state');
  return null;
}

export async function call<T = void>(command: string, args: Record<string, unknown> = {}): Promise<T> {
  return preview ? (fake(command, args) as T) : invoke<T>(command, args);
}

/** Gửi cho các cửa sổ khác của app. */
export function tell(event: string, payload: unknown) {
  if (!preview) void emit(event, payload);
}

export function on<T>(event: string, handler: (payload: T) => void) {
  if (preview) handlers.set(event, [...(handlers.get(event) ?? []), handler as (p: never) => void]);
  else void listen<T>(event, (e) => handler(e.payload));
}
