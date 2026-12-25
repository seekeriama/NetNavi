/** Luật trận chiến, tách khỏi phần vẽ. Lưới 3 cột × 6 hàng: hàng 0-2 của navi, 3-5 của virus. Ô = hàng × 3 + cột. */
import type { Msg } from './i18n';

export interface Shot { col: number; row: number; from: 'navi' | 'virus'; t: number; damage: number; charged?: boolean }
export type BattleEvent = 'shoot' | 'slash' | 'chip' | 'blocked' | 'guarded' | 'counter' | 'dodge' | 'hit-virus' | 'hit-navi' | 'kill' | 'cleared' | 'won' | 'lost';
export type ChipId = 'cannon' | 'sweep' | 'heal' | 'shield' | 'freeze' | 'storm';
export type VirusKind = 'wave' | 'quake' | 'mixed' | 'guard' | 'boss';
export type PerkId = 'heavy' | 'blade' | 'battery' | 'charge' | 'reflex' | 'repair';
/** `left`: số giây còn lại trước khi đòn nổ. `wave`: đòn chạy dọc các cột này thay vì nổ tại chỗ. */
export interface Warning { cells: number[]; wave: number[]; left: number }
export interface Enemy {
  id: number; kind: VirusKind; col: number; row: number; hp: number; max: number;
  warning: Warning | null; stun: number; ice: boolean; guard: boolean; guardIn: number; moveIn: number; attackIn: number;
}
/** Kết quả một đòn, để phần vẽ hiện số. id 0 là navi. */
export interface Hit { id: number; col: number; row: number; damage: number; kind: 'normal' | 'counter' | 'guard' | 'dodge' }

export const CHIPS: Record<ChipId, { name: Msg; hint: Msg; color: string }> = {
  cannon: { name: 'Pháo Hỏa Tinh', hint: 'Bắn mạnh thẳng cột', color: '#e2492f' },
  sweep: { name: 'Trảm Phong', hint: 'Chém mọi virus trong tầm 3 hàng', color: '#f5ae3d' },
  heal: { name: 'Hồi Giáp', hint: 'Hồi máu', color: '#7fc46b' },
  shield: { name: 'Khiên Lục Giác', hint: 'Chặn một đòn', color: '#5fc7c0' },
  freeze: { name: 'Đóng Băng', hint: 'Virus đứng im và chịu thêm 50% sát thương', color: '#8fb8ee' },
  storm: { name: 'Bão Sét', hint: 'Đánh trúng mọi virus', color: '#c39bea' },
};
export const PERKS: Record<PerkId, { name: Msg; hint: Msg }> = {
  heavy: { name: 'Đạn Nặng', hint: 'Đạn mạnh hơn 50%' },
  blade: { name: 'Kiếm Dài', hint: 'Chém mạnh hơn 30%, chạm mọi cột' },
  battery: { name: 'Pin Kép', hint: 'Năng lượng chip nạp nhanh hơn 50%' },
  charge: { name: 'Tụ Nhanh', hint: 'Tụ đạn nhanh gấp đôi' },
  reflex: { name: 'Phản Xạ', hint: 'Dễ phản đòn hơn, choáng lâu hơn' },
  repair: { name: 'Sửa Giáp', hint: 'Hồi nửa thanh máu' },
};
export const SHOT_STEP = 0.07;
export const WAVE_STEP = 0.16;
export const GAUGE = 5;
export const STAGES = 3;
const DODGE = 0.3;
const COMBO = [16, 18, 34];

export class Battle {
  navi = { col: 1, row: 1, hp: 100, max: 100 };
  enemies: Enemy[] = [];
  shots: Shot[] = [];
  hits: Hit[] = [];
  stage = 0;
  /** Nâng cấp đang mời chọn giữa hai đợt; rỗng khi đang đánh. */
  offers: PerkId[] = [];
  perks = new Set<PerkId>();
  slashWait = 0;
  /** Đòn chém gần nhất: bước 1-3 và ô mục tiêu (nếu có). */
  last: { step: number; target: { col: number; row: number } | null } = { step: 0, target: null };
  gauge = 2;
  /** 0-1; đủ 1 thì thả nút sẽ bắn đạn xuyên. */
  charge = 0;
  hand: ChipId[];
  shield = false;
  over = false;
  private charging = false;
  private shootWait = 0;
  private comboLeft = 0;
  private time = 0;
  private left = { cell: -1, at: -9 };
  private nextId = 1;
  private summoned = false;
  private deck: ChipId[];
  private readonly power: number;

  constructor(readonly level: number, private readonly wins: number, private readonly owned: Partial<Record<ChipId, number>>, private readonly random: () => number = Math.random) {
    this.power = Math.round(17 + level * 1.5);
    this.navi.hp = this.navi.max = 125 + level * 15;
    const ids = this.shuffle((Object.keys(owned) as ChipId[]).filter((id) => id in CHIPS));
    this.hand = ids.slice(0, 3);
    this.deck = ids.slice(3);
    this.nextStage();
  }

  get counterWindow() { return this.perks.has('reflex') ? 0.55 : 0.36; }

  move(dc: number, dr: number) {
    if (this.over || this.offers.length) return;
    const cell = this.cell();
    this.navi.col = Math.min(2, Math.max(0, this.navi.col + dc));
    this.navi.row = Math.min(2, Math.max(0, this.navi.row + dr));
    if (this.cell() !== cell) this.left = { cell, at: this.time };
  }

  /** Nhấn nút bắn: bắn ngay một viên và bắt đầu tụ. */
  press(): BattleEvent[] {
    if (this.over || this.offers.length) return [];
    this.charging = true;
    if (this.shootWait > 0) return [];
    this.shootWait = 0.2;
    return this.fire(8, false);
  }

  release(): BattleEvent[] {
    const full = this.charge >= 1;
    this.charging = false;
    this.charge = 0;
    return full && !this.over && !this.offers.length ? this.fire(42, true) : [];
  }

  /** Combo ba đòn; đòn cuối quét mọi cột. Chém ngay trước khi virus ra đòn là phản đòn. */
  slash(): BattleEvent[] {
    if (this.over || this.offers.length || this.slashWait > 0) return [];
    const step = this.comboLeft > 0 ? this.last.step % 3 + 1 : 1;
    this.slashWait = step === 3 ? 0.95 : 0.24;
    this.comboLeft = step === 3 ? 0 : 0.8;
    const wide = step === 3 || this.perks.has('blade') ? 2 : 1;
    const { col, row } = this.navi;
    const found = this.enemies.filter((e) => e.row - row <= 3 && Math.abs(e.col - col) <= wide)
      .sort((a, b) => Math.abs(a.col - col) - Math.abs(b.col - col) || a.row - b.row);
    this.last = { step, target: found[0] ? { col: found[0].col, row: found[0].row } : null };
    const events: BattleEvent[] = ['slash'];
    for (const e of found) {
      let damage = COMBO[step - 1] * (this.perks.has('blade') ? 1.3 : 1);
      const counter = !!e.warning && e.warning.left <= this.counterWindow;
      if (counter) {
        damage *= 2;
        e.warning = null;
        e.stun = this.perks.has('reflex') ? 2.2 : 1.5;
        this.gauge = Math.min(GAUGE, this.gauge + 1);
        events.push('counter');
      }
      events.push(...this.damage(e, damage, counter ? 'counter' : 'normal'));
      if (this.over || this.offers.length) break;
    }
    return events;
  }

  /** Dùng chip khi thanh năng lượng đầy; chip khác thế chỗ. */
  useChip(slot: number): BattleEvent[] {
    const id = this.hand[slot];
    if (this.over || this.offers.length || !id || this.gauge < GAUGE) return [];
    this.gauge = 0;
    this.deck.push(id);
    this.hand[slot] = this.deck.shift()!;
    const power = 1 + ((this.owned[id] ?? 1) - 1) * 0.15;
    const strike = (damage: number, hit: (e: Enemy) => boolean): BattleEvent[] => {
      const events: BattleEvent[] = ['chip'];
      for (const e of this.enemies.filter(hit)) if (!this.over && !this.offers.length) events.push(...this.damage(e, damage * power, 'normal'));
      return events;
    };
    switch (id) {
      case 'cannon': return strike(85, (e) => e.col === this.navi.col);
      case 'sweep': return strike(60, (e) => e.row - this.navi.row <= 3);
      case 'storm': return strike(45, () => true);
      case 'heal': this.navi.hp = Math.min(this.navi.max, this.navi.hp + Math.round(35 * power)); return ['chip'];
      case 'shield': this.shield = true; return ['chip'];
      case 'freeze':
        for (const e of this.enemies) Object.assign(e, { stun: 2.4 * power, ice: true, warning: null });
        return ['chip'];
    }
  }

  choose(index: number) {
    const perk = this.offers[index];
    if (!perk) return;
    if (perk === 'repair') this.navi.hp = Math.min(this.navi.max, this.navi.hp + Math.round(this.navi.max / 2));
    else this.perks.add(perk);
    this.offers = [];
    this.nextStage();
  }

  tick(dt: number): BattleEvent[] {
    if (this.over || this.offers.length) return [];
    const events: BattleEvent[] = [];
    this.time += dt;
    this.shootWait = Math.max(0, this.shootWait - dt);
    this.slashWait = Math.max(0, this.slashWait - dt);
    this.comboLeft = Math.max(0, this.comboLeft - dt);
    this.gauge = Math.min(GAUGE, this.gauge + dt * (this.perks.has('battery') ? 1.5 : 1));
    if (this.charging) this.charge = Math.min(1, this.charge + dt / (this.perks.has('charge') ? 0.5 : 1));
    for (const e of [...this.enemies]) if (!this.over) events.push(...this.think(e, dt));

    for (const shot of [...this.shots]) {
      const step = shot.from === 'navi' ? SHOT_STEP : WAVE_STEP;
      shot.t += dt;
      while (shot.t >= step && this.shots.includes(shot)) {
        shot.t -= step;
        shot.row += shot.from === 'navi' ? 1 : -1;
        if (shot.row < 0 || shot.row > 5) this.drop(shot);
        else if (shot.from === 'virus') {
          const result = this.strike(shot.row * 3 + shot.col);
          if (result.length && result[0] !== 'dodge') this.drop(shot);
          events.push(...result);
        } else {
          const e = this.enemies.find((x) => x.row === shot.row && x.col === shot.col);
          if (!e) continue;
          if (!shot.charged) this.drop(shot);
          events.push(...(e.guard && !shot.charged ? this.bounce(e) : this.damage(e, shot.damage, 'normal')));
        }
      }
    }
    return events;
  }

  /** Các ô đang hoặc sắp bị đánh. */
  danger(): Set<number> {
    const cells = new Set(this.enemies.flatMap((e) => e.warning?.cells ?? []));
    for (const s of this.shots) if (s.from === 'virus') for (let r = 0; r <= Math.min(2, s.row); r++) cells.add(r * 3 + s.col);
    return cells;
  }

  private cell() { return this.navi.row * 3 + this.navi.col; }

  private shuffle<T>(list: T[]): T[] {
    for (let i = list.length - 1; i > 0; i--) {
      const j = Math.floor(this.random() * (i + 1));
      [list[i], list[j]] = [list[j], list[i]];
    }
    return list;
  }

  private nextStage() {
    this.stage++;
    this.shots = [];
    this.charge = 0;
    const [a, b] = this.shuffle<VirusKind>(['wave', 'quake', 'mixed']);
    const lineup: VirusKind[] = this.stage === 1 ? [a, b] : this.stage === 2 ? ['guard', a, b] : ['boss'];
    lineup.forEach((kind) => this.spawn(kind));
  }

  private spawn(kind: VirusKind) {
    const base = { wave: 170, quake: 200, mixed: 150, guard: 190, boss: 900 }[kind];
    const hp = Math.round(base * (1 + (this.level - 1) * 0.1));
    const e: Enemy = {
      id: this.nextId++, kind, col: 1, row: 4, hp, max: hp, warning: null, stun: 0, ice: false, guard: kind === 'guard', guardIn: 0,
      moveIn: 0.8 + this.random() * 0.6, attackIn: 1.2 + this.random() * 1.2,
    };
    this.place(e);
    this.enemies.push(e);
  }

  private place(e: Enemy) {
    const rows = e.kind === 'guard' ? [3] : [3, 4, 5];
    const free = rows.flatMap((row) => [0, 1, 2].map((col) => ({ row, col }))).filter((c) => !this.enemies.some((o) => o !== e && o.row === c.row && o.col === c.col));
    if (free.length) Object.assign(e, free[Math.floor(this.random() * free.length)]);
  }

  private think(e: Enemy, dt: number): BattleEvent[] {
    if (e.stun > 0) {
      e.stun = Math.max(0, e.stun - dt);
      if (!e.stun) e.ice = false;
      return [];
    }
    if (e.kind === 'guard' && !e.guard && (e.guardIn -= dt) <= 0) e.guard = true;
    if (e.warning) {
      e.warning.left -= dt;
      if (e.warning.left > 0) return [];
      const { cells, wave } = e.warning;
      e.warning = null;
      for (const col of wave) this.shots.push({ col, row: 3, from: 'virus', t: 0, damage: this.power });
      return wave.length ? [] : cells.flatMap((cell) => this.strike(cell));
    }
    const angry = e.kind === 'boss' && e.hp < e.max / 2;
    if ((e.moveIn -= dt) <= 0) {
      e.moveIn = Math.max(0.7, 1.5 - this.level * 0.05) * (angry ? 0.7 : 1);
      this.place(e);
    }
    if ((e.attackIn -= dt) > 0) return [];
    const warning = this.plan(e, angry);
    // Không bao giờ dồn navi vào thế không còn ô an toàn trong hai bước.
    const danger = new Set([...this.danger(), ...warning.cells]);
    const { col, row } = this.navi;
    const escape = Array.from({ length: 9 }, (_, i) => i).some((i) => !danger.has(i) && Math.abs(i % 3 - col) + Math.abs(Math.floor(i / 3) - row) <= 2);
    if (!escape) {
      e.attackIn = 0.25;
      return [];
    }
    e.warning = warning;
    e.attackIn = e.kind === 'boss' ? (angry ? 0.25 : 0.5) : Math.max(0.6, 1.25 - this.level * 0.05) + this.random() * 0.5;
    return [];
  }

  private plan(e: Enemy, angry: boolean): Warning {
    const { col, row } = this.navi;
    const all = Array.from({ length: 9 }, (_, i) => i);
    const other = (at: number) => (at + 1 + Math.floor(this.random() * 2)) % 3;
    const left = Math.max(0.55, 0.76 - this.level * 0.015) * (angry ? 0.88 : 1);
    const styles = ['wave', 'quake', 'mixed', 'guard', 'checker'] as const;
    // Trùm đổi chiêu sở trường theo số trận đã thắng.
    const style = e.kind !== 'boss' ? e.kind : this.random() < 0.3 ? styles[this.wins % 3] : styles[Math.floor(this.random() * (angry ? 5 : 4))];
    const two = e.kind === 'boss' || this.random() < 0.3;
    switch (style) {
      case 'wave': {
        const wave = two ? [col, other(col)] : [col];
        return { wave, cells: all.filter((i) => wave.includes(i % 3)), left };
      }
      case 'quake': {
        const rows = two ? [row, other(row)] : [row];
        return { wave: [], cells: all.filter((i) => rows.includes(Math.floor(i / 3))), left };
      }
      case 'mixed': return { wave: [], cells: all.filter((i) => Math.abs(i % 3 - col) + Math.abs(Math.floor(i / 3) - row) <= 1), left: left + 0.1 };
      case 'checker': return { wave: [], cells: all.filter((i) => i % 2 === (row * 3 + col) % 2), left };
      default: {
        const c = Math.min(col, 1), r = Math.min(row, 1);
        return { wave: [], cells: [r * 3 + c, r * 3 + c + 1, r * 3 + c + 3, r * 3 + c + 4], left };
      }
    }
  }

  private fire(damage: number, charged: boolean): BattleEvent[] {
    this.shots.push({ col: this.navi.col, row: this.navi.row, from: 'navi', t: 0, damage: damage * (this.perks.has('heavy') ? 1.5 : 1), charged });
    return ['shoot'];
  }

  /** Đòn của virus nổ ở một ô. Vừa rời ô đó là né sát nút, được thêm năng lượng. */
  private strike(cell: number): BattleEvent[] {
    if (this.over) return [];
    const { col, row } = this.navi;
    if (cell !== this.cell()) {
      if (cell !== this.left.cell || this.time - this.left.at > DODGE) return [];
      this.left.cell = -1;
      this.gauge = Math.min(GAUGE, this.gauge + 1);
      this.hits.push({ id: 0, col, row, damage: 0, kind: 'dodge' });
      return ['dodge'];
    }
    if (this.shield) {
      this.shield = false;
      this.hits.push({ id: 0, col, row, damage: 0, kind: 'guard' });
      return ['blocked'];
    }
    this.navi.hp = Math.max(0, this.navi.hp - this.power);
    this.hits.push({ id: 0, col, row, damage: this.power, kind: 'normal' });
    return this.navi.hp ? ['hit-navi'] : ['hit-navi', this.finish('lost')];
  }

  private bounce(e: Enemy): BattleEvent[] {
    this.hits.push({ id: e.id, col: e.col, row: e.row, damage: 0, kind: 'guard' });
    return ['guarded'];
  }

  private damage(e: Enemy, amount: number, kind: 'normal' | 'counter'): BattleEvent[] {
    if (e.guard) Object.assign(e, { guard: false, guardIn: 4 });
    const damage = Math.round(amount * (e.stun > 0 && kind !== 'counter' ? 1.5 : 1));
    e.hp = Math.max(0, e.hp - damage);
    this.hits.push({ id: e.id, col: e.col, row: e.row, damage, kind });
    if (e.kind === 'boss' && e.hp > 0 && e.hp < e.max / 2 && !this.summoned) {
      this.summoned = true;
      this.spawn('wave');
    }
    if (e.hp > 0) return ['hit-virus'];
    this.enemies = e.kind === 'boss' ? [] : this.enemies.filter((o) => o !== e);
    if (this.enemies.length) return ['hit-virus', 'kill'];
    if (this.stage === STAGES) return ['hit-virus', 'kill', this.finish('won')];
    this.shots = [];
    this.charging = false;
    this.charge = 0;
    this.offers = this.shuffle((Object.keys(PERKS) as PerkId[]).filter((p) => !this.perks.has(p) && (p !== 'repair' || this.navi.hp < this.navi.max))).slice(0, 3);
    return ['hit-virus', 'kill', 'cleared'];
  }

  private finish(how: 'won' | 'lost') {
    this.over = true;
    this.shots = [];
    for (const e of this.enemies) e.warning = null;
    return how;
  }

  private drop(shot: Shot) {
    this.shots = this.shots.filter((s) => s !== shot);
  }
}
