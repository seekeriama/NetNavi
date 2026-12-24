/** Giọng nói. Đọc: giọng của hệ điều hành. Nghe: máy tính nhận dạng ngay trong lõi Rust (`wake.rs`), điện thoại dùng dịch vụ Android. */
import { call, on, phone, preview } from './api';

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

let speaking = false;
let onSpeaking: () => void = () => {};
/** Navi có đang đọc thành tiếng không; `whenSpeaking` báo mỗi khi điều đó đổi. */
export const isSpeaking = () => speaking;
export const whenSpeaking = (run: () => void) => { onSpeaking = run; };
const setSpeaking = (now: boolean) => { if (now !== speaking) { speaking = now; onSpeaking(); } };

export function speak(text: string, onEnd: () => void): boolean {
  const words = plain(text);
  if (!hasVoice() || !words) return false;
  hush();
  // Câu cũ bị ngắt cũng báo xong; chỉ câu mới nhất được đổi trạng thái của navi.
  const mine = turn;
  const end = () => { if (mine === turn) { setSpeaking(false); onEnd(); } };
  setSpeaking(true);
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
  setSpeaking(false);
  if (phone) void call('voice_hush').catch(() => {});
  else synth?.cancel();
}

export const canListen = !preview;

let onPartial: ((text: string) => void) | null = null;
let onHeard: ((heard: string, error?: string) => void) | null = null;
if (phone) on<string>('voice-text', (text) => onPartial?.(text));
else on<{ text: string; error: string }>('wake-heard', ({ text, error }) => { const done = onHeard; onHeard = null; done?.(text, error); });

/** `onStop` nhận câu nghe được, hoặc chuỗi rỗng kèm mã lỗi. Trả về hàm dừng ghi âm.
 *  `started`: lõi đã tự ghi rồi vì nghe thấy "OK Navi". */
export function listenOnce(onText: (text: string) => void, onStop: (heard: string, error?: string) => void, started = false): () => void {
  if (phone) {
    onPartial = onText;
    const done = (heard: string, error?: string) => { onPartial = null; onStop(heard, error); };
    call<string>('voice_listen', { language: tag() }).then((heard) => done(heard), (error) => done('', String(error)));
    return () => void call('voice_stop').catch(() => {});
  }
  onHeard = onStop;
  if (!started) void call('wake_listen');
  return () => void call('wake_stop');
}
