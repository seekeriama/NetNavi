/** Giọng nói. Đọc: lõi Rust (dịch vụ Android, hoặc giọng tiếng Việt trong `speech.rs` trên Windows), không có thì dùng giọng của WebView. Nghe: máy tính nhận dạng ngay trong lõi Rust (`wake.rs`), điện thoại dùng dịch vụ Android. */
import { call, on, phone, preview } from './api';

let language = '';
let voice: SpeechSynthesisVoice | undefined;
/** Giọng đọc của lõi Rust đã sẵn sàng cho ngôn ngữ đang chọn. */
let native = false;
let turn = 0;
const synth = !phone && 'speechSynthesis' in window ? speechSynthesis : undefined;
const pick = () => { voice = synth?.getVoices().find((v) => v.lang.toLowerCase().startsWith(language)); };
const tag = () => (language === 'en' ? 'en-US' : 'vi-VN');

export function setLanguage(next: string) {
  const changed = next !== language;
  language = next;
  if (!phone) pick();
  if (!preview && (changed || !native)) void call<boolean>('voice_ready', { language: tag() }).then((ready) => { native = ready; }, () => { native = false; });
}

synth?.addEventListener('voiceschanged', pick);

export const hasVoice = () => native || voice !== undefined;

/** Bỏ ký hiệu Markdown và emoji để không bị đọc thành lời. */
const plain = (text: string) => text.replace(/https?:\/\/\S+/g, '').replace(/[*_#`~|>]|\p{Extended_Pictographic}|\uFE0F/gu, '')
  .replace(/\b(\d{1,2}):([0-5]\d)\b/g, (all, h, m) => (language === 'vi' ? `${+h} giờ${+m ? ` ${+m}` : ''}` : all)).trim();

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
  if (native) {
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
  if (native) void call('voice_hush').catch(() => {});
  synth?.cancel();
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
