/** Giọng nói của hệ điều hành: máy tính dùng WebView, điện thoại dùng dịch vụ Android qua lõi Rust. */
import { call, on, phone, preview } from './api';

interface Recognition {
  lang: string; interimResults: boolean;
  onresult: ((e: { results: ArrayLike<ArrayLike<{ transcript: string }> & { isFinal: boolean }> }) => void) | null;
  onend: (() => void) | null;
  onerror: ((e: { error: string }) => void) | null;
  start(): void; stop(): void;
}

let language = '';
let voice: SpeechSynthesisVoice | undefined;
let phoneVoice = false;
let turn = 0;
const synth = !phone && 'speechSynthesis' in window ? speechSynthesis : undefined;
const pick = () => { voice = synth?.getVoices().find((v) => v.lang.toLowerCase().startsWith(language)); };
const tag = () => (language === 'en' ? 'en-US' : 'vi-VN');

export function setLanguage(next: string) {
  const changed = next !== language;
  language = next;
  if (!phone) pick();
  else if (changed || !phoneVoice) void call<boolean>('voice_ready', { language: tag() }).then((ready) => { phoneVoice = ready; }, () => { phoneVoice = false; });
}

synth?.addEventListener('voiceschanged', pick);

export const hasVoice = () => (phone ? phoneVoice : voice !== undefined);

/** Bỏ ký hiệu Markdown và emoji để không bị đọc thành lời. */
const plain = (text: string) => text.replace(/https?:\/\/\S+/g, '').replace(/[*_#`~|>]|\p{Extended_Pictographic}|\uFE0F/gu, '').trim();

export function speak(text: string, onEnd: () => void): boolean {
  const words = plain(text);
  if (!hasVoice() || !words) return false;
  hush();
  // Câu cũ bị ngắt cũng báo xong; chỉ câu mới nhất được đổi trạng thái của navi.
  const mine = turn;
  const end = () => { if (mine === turn) onEnd(); };
  if (phone) {
    void call('voice_speak', { text: words, language: tag() }).then(end, end);
    return true;
  }
  const u = new SpeechSynthesisUtterance(words);
  u.voice = voice!;
  u.lang = voice!.lang;
  u.pitch = 0.95;
  u.rate = 1.08;
  u.onend = u.onerror = end;
  synth!.speak(u);
  return true;
}

export function hush() {
  turn++;
  if (phone) void call('voice_hush').catch(() => {});
  else synth?.cancel();
}

const Ctor = (window as unknown as Record<string, unknown>).webkitSpeechRecognition as (new () => Recognition) | undefined;
export const canListen = !preview && (phone || Ctor !== undefined);

let onPartial: ((text: string) => void) | null = null;
if (phone) on<string>('voice-text', (text) => onPartial?.(text));

/** `onStop` nhận câu nghe được, hoặc chuỗi rỗng kèm mã lỗi. Trả về hàm dừng ghi âm. */
export function listenOnce(onText: (text: string) => void, onStop: (heard: string, error?: string) => void): () => void {
  if (phone) {
    onPartial = onText;
    const done = (heard: string, error?: string) => { onPartial = null; onStop(heard, error); };
    call<string>('voice_listen', { language: tag() }).then((heard) => done(heard), (error) => done('', String(error)));
    return () => void call('voice_stop').catch(() => {});
  }
  const r = new Ctor!();
  r.lang = tag();
  r.interimResults = true;
  let heard = '';
  let failure: string | undefined;
  r.onresult = (e) => {
    const last = e.results[e.results.length - 1];
    onText(last[0].transcript);
    if (last.isFinal) heard = last[0].transcript;
  };
  r.onerror = (e) => { failure = e.error; };
  r.onend = () => onStop(heard, failure);
  r.start();
  return () => r.stop();
}
