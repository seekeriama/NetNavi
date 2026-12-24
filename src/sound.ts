/** Âm thanh trận đấu, tổng hợp trực tiếp bằng Web Audio nên không cần file. */
import type { ChipId } from './battle';

export type Out = { ctx: BaseAudioContext; to: AudioNode; at: number };

function envelope({ ctx, to }: Out, at: number, length: number, volume: number) {
  const g = ctx.createGain();
  g.gain.setValueAtTime(0.0001, at);
  g.gain.exponentialRampToValueAtTime(volume, at + Math.min(0.012, length / 4));
  // Giữ thân tiếng rồi mới tắt, để tiếng ngắn vẫn nghe rõ.
  g.gain.exponentialRampToValueAtTime(volume * 0.4, at + length * 0.6);
  g.gain.exponentialRampToValueAtTime(0.0001, at + length);
  g.connect(to);
  return g;
}

/** Một nốt trượt từ tần số này sang tần số kia. */
export function tone(o: Out, type: OscillatorType, from: number, end: number, length: number, volume: number, delay = 0) {
  const at = o.at + delay;
  const osc = o.ctx.createOscillator();
  osc.type = type;
  osc.frequency.setValueAtTime(from, at);
  osc.frequency.exponentialRampToValueAtTime(end, at + length);
  osc.connect(envelope(o, at, length, volume));
  osc.start(at);
  osc.stop(at + length);
}

const hiss = new WeakMap<BaseAudioContext, AudioBuffer>();
/** Tiếng gió, tiếng nổ: nhiễu trắng qua bộ lọc. */
export function noise(o: Out, filter: BiquadFilterType, from: number, end: number, length: number, volume: number, delay = 0) {
  let buffer = hiss.get(o.ctx);
  if (!buffer) {
    buffer = o.ctx.createBuffer(1, o.ctx.sampleRate, o.ctx.sampleRate);
    const data = buffer.getChannelData(0);
    for (let i = 0; i < data.length; i++) data[i] = Math.random() * 2 - 1;
    hiss.set(o.ctx, buffer);
  }
  const at = o.at + delay;
  const source = new AudioBufferSourceNode(o.ctx, { buffer, loop: true });
  const band = new BiquadFilterNode(o.ctx, { type: filter, Q: filter === 'bandpass' ? 1.4 : 0.7 });
  band.frequency.setValueAtTime(from, at);
  band.frequency.exponentialRampToValueAtTime(end, at + length);
  source.connect(band).connect(envelope(o, at, length, volume));
  source.start(at, Math.random() * 0.5);
  source.stop(at + length);
}

const notes = (o: Out, type: OscillatorType, list: number[], gap: number, length: number, volume: number) =>
  list.forEach((f, i) => tone(o, type, f, f, length, volume, i * gap));

const SOUNDS = {
  jack: (o: Out) => { noise(o, 'bandpass', 200, 3800, 1.3, 0.5); tone(o, 'sawtooth', 70, 720, 1.3, 0.1); notes(o, 'square', [523, 659, 784, 1047], 0.08, 0.1, 0.07); },
  shoot: (o: Out) => tone(o, 'square', 1150, 320, 0.09, 0.09),
  charged: (o: Out) => { tone(o, 'sawtooth', 900, 90, 0.35, 0.26); noise(o, 'lowpass', 4000, 300, 0.3, 0.35); },
  ready: (o: Out) => notes(o, 'triangle', [880, 1320], 0.06, 0.12, 0.2),
  slash1: (o: Out) => { noise(o, 'bandpass', 1400, 5200, 0.15, 0.7); tone(o, 'triangle', 1900, 900, 0.1, 0.1); },
  slash2: (o: Out) => { noise(o, 'bandpass', 5200, 1500, 0.15, 0.7); tone(o, 'triangle', 1200, 2200, 0.1, 0.1); },
  slash3: (o: Out) => { noise(o, 'bandpass', 900, 6500, 0.28, 1); tone(o, 'sawtooth', 380, 70, 0.28, 0.2); },
  hit: (o: Out) => { noise(o, 'lowpass', 2600, 300, 0.1, 0.5); tone(o, 'square', 260, 80, 0.09, 0.14); },
  heavy: (o: Out) => { noise(o, 'lowpass', 3500, 120, 0.24, 0.8); tone(o, 'sine', 170, 42, 0.26, 0.6); },
  counter: (o: Out) => { tone(o, 'sine', 210, 38, 0.4, 0.6); noise(o, 'highpass', 2500, 6000, 0.22, 0.35); notes(o, 'triangle', [1568, 2093, 3136], 0.045, 0.3, 0.16); },
  alert: (o: Out) => notes(o, 'square', [1480, 1480], 0.07, 0.05, 0.06),
  guarded: (o: Out) => { tone(o, 'triangle', 2400, 2250, 0.16, 0.2); tone(o, 'square', 3270, 3100, 0.08, 0.05); },
  blocked: (o: Out) => { tone(o, 'triangle', 640, 1280, 0.25, 0.3); noise(o, 'highpass', 3000, 5000, 0.12, 0.2); },
  dodge: (o: Out) => { noise(o, 'bandpass', 900, 3200, 0.14, 0.4); notes(o, 'triangle', [988, 1319], 0.05, 0.12, 0.15); },
  hurt: (o: Out) => { tone(o, 'sawtooth', 320, 70, 0.26, 0.28); noise(o, 'lowpass', 1300, 200, 0.2, 0.6); },
  kill: (o: Out) => { noise(o, 'lowpass', 5000, 90, 0.5, 0.8); tone(o, 'square', 700, 50, 0.38, 0.14); },
  cleared: (o: Out) => notes(o, 'square', [659, 784, 988], 0.09, 0.16, 0.1),
  pick: (o: Out) => notes(o, 'triangle', [784, 1175], 0.07, 0.15, 0.25),
  won: (o: Out) => { notes(o, 'square', [523, 659, 784, 1047, 784, 1047], 0.12, 0.2, 0.11); notes(o, 'triangle', [131, 165, 196, 262], 0.18, 0.3, 0.3); },
  lost: (o: Out) => notes(o, 'triangle', [440, 370, 311, 220], 0.19, 0.32, 0.3),
  cannon: (o: Out) => { tone(o, 'sine', 140, 32, 0.55, 0.7); noise(o, 'lowpass', 6000, 100, 0.5, 0.8); },
  sweep: (o: Out) => { noise(o, 'bandpass', 500, 7000, 0.42, 1); tone(o, 'sawtooth', 200, 900, 0.3, 0.14); },
  heal: (o: Out) => notes(o, 'sine', [523, 659, 784, 1047, 1319], 0.07, 0.28, 0.2),
  shield: (o: Out) => { tone(o, 'triangle', 330, 880, 0.35, 0.28); tone(o, 'sine', 495, 1320, 0.4, 0.16); },
  freeze: (o: Out) => { notes(o, 'sine', [2637, 2093, 1760, 1397], 0.05, 0.3, 0.14); noise(o, 'highpass', 7000, 3000, 0.45, 0.2); },
  storm: (o: Out) => { for (const d of [0, 0.09, 0.2]) noise(o, 'bandpass', 5500, 350, 0.2, 0.9, d); tone(o, 'sawtooth', 95, 40, 0.5, 0.3); },
} satisfies Record<string, (o: Out) => void> & Record<ChipId, (o: Out) => void>;
export type Sound = keyof typeof SOUNDS;
export const ALL_SOUNDS = Object.keys(SOUNDS) as Sound[];

/** Nối một tiếng vào ngõ ra chung; bộ nén và bộ bo đỉnh giữ cho nhiều tiếng chồng nhau không bị rè. */
export function output(ctx: BaseAudioContext) {
  const gain = new GainNode(ctx, { gain: 0.55 });
  const squeeze = new DynamicsCompressorNode(ctx, { threshold: -14, ratio: 8, attack: 0.002, release: 0.12 });
  // Bo đỉnh mềm: đỉnh không bao giờ vượt 0,95 dù nhiều tiếng nổ cùng lúc.
  const curve = Float32Array.from({ length: 1025 }, (_, i) => 0.95 * Math.tanh(((i / 512 - 1) * 2) / 0.95));
  gain.connect(squeeze).connect(new GainNode(ctx, { gain: 0.5 })).connect(new WaveShaperNode(ctx, { curve })).connect(ctx.destination);
  return gain;
}
/** Hệ số cân âm lượng, chỉnh theo đỉnh đo được của từng tiếng. */
const TRIM: Partial<Record<Sound, number>> = {
  shoot: 5, slash1: 5, slash2: 4, slash3: 4, hit: 4, alert: 9, guarded: 5, dodge: 3, hurt: 4, blocked: 3, sweep: 4, charged: 3.5,
  jack: 2.5, cleared: 3, shield: 2.5, heavy: 1.8, counter: 1.8, kill: 1.8, ready: 2, pick: 1.5, freeze: 1.8, heal: 1.7, won: 1.3, lost: 1.5,
};
export function render(name: Sound, ctx: BaseAudioContext, to: AudioNode, at: number) {
  const trim = new GainNode(ctx, { gain: TRIM[name] ?? 1 });
  trim.connect(to);
  SOUNDS[name]({ ctx, to: trim, at });
}

let live: { ctx: AudioContext; to: AudioNode } | null = null;
export const soundOn = () => localStorage.getItem('sound') !== 'off';
export const setSound = (on: boolean) => localStorage.setItem('sound', on ? 'on' : 'off');

/** Ngõ ra dùng chung cho tiếng động và nhạc. */
export function engine() {
  if (!live) {
    const ctx = new AudioContext({ latencyHint: 'interactive' });
    live = { ctx, to: output(ctx) };
  }
  // Chưa được phép phát thì xin lại ở lần thao tác này.
  if (live.ctx.state !== 'running') void live.ctx.resume();
  return live;
}

/** Lỗi âm thanh không bao giờ được làm dừng trận đấu. */
export function play(...names: Sound[]) {
  if (!names.length || !soundOn()) return;
  try {
    const { ctx, to } = engine();
    // Chưa được phép phát thì bỏ qua, tránh dồn tiếng rồi nổ ra cùng lúc.
    if (ctx.state === 'running' || ctx.currentTime === 0) for (const name of new Set(names)) render(name, ctx, to, ctx.currentTime);
  } catch (error) { console.error('Không phát được âm thanh', error); }
}
