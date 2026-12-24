/** Nhạc nền trận đấu: bản nhạc gốc, xếp từng nốt móc kép và phát bằng Web Audio. */
import { engine, noise, tone, type Out } from './sound';

export type Mood = 'fight' | 'boss' | 'rage';
const BPM: Record<Mood, number> = { fight: 140, boss: 168, rage: 186 };
const hz = (note: number) => 440 * 2 ** ((note - 69) / 12);

/** Một dàn guitar qua "ampli": méo tiếng rồi lọc như thùng loa. Mỗi ngõ ra dùng lại một dàn. */
interface Amps { chord: AudioNode; mute: AudioNode; lead: AudioNode; bass: AudioNode }
const racks = new WeakMap<AudioNode, Amps>();
function amps({ ctx, to }: Out): Amps {
  let rack = racks.get(to);
  if (rack) return rack;
  const amp = (drive: number, low: number, high: number, mid: number, volume: number) => {
    const input = new GainNode(ctx, { gain: drive });
    const curve = Float32Array.from({ length: 2049 }, (_, i) => Math.tanh((i / 1024 - 1) * 3.2));
    input.connect(new WaveShaperNode(ctx, { curve, oversample: '4x' }))
      .connect(new BiquadFilterNode(ctx, { type: 'highpass', frequency: low }))
      .connect(new BiquadFilterNode(ctx, { type: 'peaking', frequency: mid, gain: 5, Q: 0.9 }))
      .connect(new BiquadFilterNode(ctx, { type: 'lowpass', frequency: high, Q: 0.9 }))
      .connect(new BiquadFilterNode(ctx, { type: 'lowpass', frequency: high * 1.25 }))
      .connect(new GainNode(ctx, { gain: volume })).connect(to);
    return input;
  };
  rack = { chord: amp(2.4, 95, 3600, 750, 0.2), mute: amp(2.6, 85, 1300, 320, 0.27), lead: amp(2, 260, 4200, 1100, 0.13), bass: amp(1.1, 40, 750, 160, 0.26) };
  racks.set(to, rack);
  return rack;
}

const through = (o: Out, to: AudioNode): Out => ({ ...o, to });
/** Power chord: gốc, quãng năm, quãng tám; hai dây lệch tông nhẹ cho dày. */
function chord(o: Out, note: number, length: number, muted: boolean) {
  const rack = amps(o), g = through(o, muted ? rack.mute : rack.chord);
  for (const [up, volume] of muted ? [[0, 0.5], [7, 0.25]] : [[0, 0.32], [7, 0.26], [12, 0.18]]) {
    const f = hz(note + up);
    tone(g, 'sawtooth', f * 1.004, f * 1.004, length, volume);
    tone(g, 'sawtooth', f * 0.996, f * 0.996, length, volume);
  }
}
/** Guitar solo: vuốt nhẹ lên nốt rồi ngân. */
function solo(o: Out, note: number, length: number) {
  const g = through(o, amps(o).lead);
  tone(g, 'sawtooth', hz(note - 0.6), hz(note), 0.05, 0.4);
  tone(g, 'sawtooth', hz(note), hz(note) * 1.002, length, 0.5, 0.03);
  tone(g, 'square', hz(note) * 0.997, hz(note), length, 0.18, 0.03);
}

function kick(o: Out) { tone(o, 'sine', 190, 44, 0.16, 0.95); noise(o, 'highpass', 2500, 1800, 0.018, 0.3); }
function snare(o: Out) { noise(o, 'bandpass', 2600, 1700, 0.17, 0.85); noise(o, 'highpass', 4500, 3500, 0.1, 0.25); tone(o, 'triangle', 240, 150, 0.12, 0.5); }
const hat = (o: Out, volume: number) => noise(o, 'highpass', 8000, 9000, 0.045, volume);
const crash = (o: Out) => { noise(o, 'highpass', 5200, 3800, 1.1, 0.3); noise(o, 'bandpass', 7500, 6000, 0.7, 0.2); };
const tom = (o: Out, f: number) => { tone(o, 'sine', f, f * 0.55, 0.2, 0.8); noise(o, 'lowpass', 900, 300, 0.06, 0.3); };

// Mỗi ô nhịp 16 nốt móc kép. Đoạn riff: [vị trí, lệch so với gốc, độ dài, chặn dây].
type Riff = [number, number, number, boolean][];
const X = true, O = false;
const FIGHT = {
  roots: [45, 41, 43, 40],
  riff: [[0, 0, 3, O], [3, 0, 1, X], [4, 0, 1, X], [5, 0, 1, X], [6, 0, 2, O], [8, 0, 1, X], [9, 0, 1, X], [10, 3, 2, O], [12, 0, 1, X], [13, 0, 1, X], [14, 5, 2, O]] as Riff,
  kicks: [0, 3, 6, 8, 10],
  lead: [
    [69, 0, 0, 72, 0, 0, 76, 0, 74, 0, 72, 0, 74, 0, 0, 0], [72, 0, 0, 69, 0, 0, 65, 0, 69, 0, 72, 0, 77, 0, 76, 0],
    [74, 0, 0, 71, 0, 0, 67, 0, 71, 0, 74, 0, 79, 0, 77, 0], [76, 0, 0, 0, 71, 0, 76, 0, 79, 0, 76, 0, 71, 0, 0, 0],
  ],
};
// Trùm: phi ngựa trên dây Mi trầm, nhấn quãng hai thứ và quãng giảm cho dữ.
const BOSS = {
  roots: [40, 40, 41, 40, 40, 40, 43, 46],
  riff: [[0, 0, 1, X], [2, 0, 1, X], [3, 0, 1, X], [4, 0, 1, X], [6, 0, 1, X], [7, 0, 1, X], [8, 1, 2, O], [10, 0, 1, X], [11, 0, 1, X], [12, 6, 2, O], [14, 5, 2, O]] as Riff,
  kicks: [0, 2, 3, 4, 6, 7, 8, 10, 11, 12, 14, 15],
  lead: [
    [76, 0, 77, 76, 0, 0, 71, 0, 0, 0, 70, 0, 71, 0, 0, 0], [77, 0, 79, 77, 0, 0, 72, 0, 0, 0, 71, 0, 72, 0, 74, 0],
    [76, 0, 77, 76, 0, 0, 82, 0, 0, 0, 81, 0, 79, 0, 77, 0], [79, 0, 77, 0, 76, 0, 74, 0, 71, 0, 74, 0, 76, 0, 0, 0],
  ],
};

/** Một nốt móc kép thứ `n` của bản nhạc. */
export function step(mood: Mood, n: number, o: Out, length: number) {
  const at = n % 16, bar = Math.floor(n / 16);
  const song = mood === 'fight' ? FIGHT : BOSS, rage = mood === 'rage';
  const root = song.roots[bar % song.roots.length];
  const fill = bar % 4 === 3 && at >= 12;

  if (at === 0 && bar % 4 === 0) crash(o);
  if (rage || song.kicks.includes(at)) kick(o);
  if (fill) tom(o, [210, 180, 140, 105][at - 12]);
  else if (at % 8 === 4) snare(o);
  if (at % 2 === 0) hat(o, at % 4 === 0 ? 0.24 : 0.14);

  let hit = song.riff.find(([when]) => when === at);
  // Nổi giận: vê dây kín mọi nốt móc kép.
  if (rage && !hit && !song.riff.some(([when, , long]) => at > when && at < when + long)) hit = [at, 0, 1, X];
  if (hit) {
    const [, up, long, muted] = hit;
    chord(o, root + up, length * long * (muted ? 0.85 : 0.97), muted);
    tone(through(o, amps(o).bass), 'sawtooth', hz(root + up - 12), hz(root + up - 12), length * long * 0.95, 0.8);
  }

  const singing = rage || bar % 8 >= 4;
  const line = song.lead[bar % 4], note = singing ? line[at] : 0;
  if (note) {
    let long = 1;
    while (at + long < 16 && !line[at + long]) long++;
    solo(o, note, length * Math.min(long, 4) * 0.95);
    if (rage) solo(o, note + 12, length * Math.min(long, 4) * 0.95);
  }
}
export const stepLength = (mood: Mood) => 15 / BPM[mood];
export const LEVEL = 0.62;

export const musicOn = () => localStorage.getItem('music') !== 'off';
export const setMusicOn = (on: boolean) => localStorage.setItem('music', on ? 'on' : 'off');

let bus: { gain: GainNode; filter: BiquadFilterNode } | null = null;
let mood: Mood | null = null;
let soft = false;
let timer: ReturnType<typeof setInterval> | undefined;
let n = 0;
let next = 0;

/** Đặt nhạc theo tình huống; gọi mỗi khung hình cũng được. `muffled`: nhạc lùi ra sau lúc chọn nâng cấp. */
export function music(want: Mood | null, muffled = false) {
  if (want && !musicOn()) want = null;
  if (want === mood && muffled === soft) return;
  try {
    const live = want || bus ? engine() : null;
    if (!live) return;
    const { ctx, to } = live;
    if (!bus) {
      bus = { gain: new GainNode(ctx, { gain: 0 }), filter: new BiquadFilterNode(ctx, { type: 'lowpass', frequency: 18000 }) };
      bus.gain.connect(bus.filter).connect(to);
    }
    // Vào trận hoặc gặp trùm thì bắt đầu lại từ đầu; nổi giận thì giữ mạch, chỉ nhanh lên.
    if (want && want !== mood && want !== 'rage') { n = 0; next = ctx.currentTime + 0.06; }
    mood = want;
    soft = muffled;
    bus.gain.gain.setTargetAtTime(want ? LEVEL * (muffled ? 0.7 : 1) : 0, ctx.currentTime, want ? 0.04 : 0.12);
    bus.filter.frequency.setTargetAtTime(muffled ? 480 : 18000, ctx.currentTime, 0.12);
    if (!want) { clearInterval(timer); timer = undefined; }
    else timer ??= setInterval(schedule, 25);
  } catch (error) { console.error('Không phát được nhạc', error); }
}

/** Nhạc nhún xuống chốc lát để nghe rõ tiếng báo virus sắp đánh. */
export function duck() {
  if (!bus || !mood || soft) return;
  const g = bus.gain.gain, now = bus.gain.context.currentTime;
  g.setTargetAtTime(LEVEL * 0.3, now, 0.012);
  g.setTargetAtTime(LEVEL, now + 0.24, 0.07);
}

/** Xếp nốt trước một đoạn ngắn để nhịp không phụ thuộc tốc độ khung hình. */
function schedule() {
  const live = engine();
  if (!live || !bus || !mood || document.hidden || live.ctx.state !== 'running') return;
  const { ctx } = live;
  if (next < ctx.currentTime) next = ctx.currentTime + 0.03;
  while (next < ctx.currentTime + 0.14) {
    step(mood, n++, { ctx, to: bus.gain, at: next }, stepLength(mood));
    next += stepLength(mood);
  }
}
