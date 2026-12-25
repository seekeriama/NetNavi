import * as THREE from 'three';
import { SHOT_STEP, WAVE_STEP, type Battle, type BattleEvent, type ChipId, type Enemy, type VirusKind, CHIPS } from './battle';
import { t } from './i18n';
import { Effects } from './effects';
import type { BoneName, Emotion, Rig } from './rig';

export type Action = 'idle' | 'listen' | 'think' | 'talk' | 'cheer' | 'fight' | 'down';
type Pose = Partial<Record<BoneName, [number, number, number]>>;

const REST: Pose = {
  leftUpperArm: [0.08, -0.1, -1.24], rightUpperArm: [0.08, 0.1, 1.24],
  leftLowerArm: [0, -0.3, 0], rightLowerArm: [0, 0.3, 0],
  leftUpperLeg: [-0.04, 0.1, 0.07], rightUpperLeg: [0.02, -0.14, -0.08],
  leftLowerLeg: [0.05, 0, 0], rightLowerLeg: [0.05, 0, 0],
};
const POSES: Record<Action, Pose> = {
  idle: REST,
  listen: { ...REST, head: [0.06, 0, 0.14], chest: [0.05, 0, 0], rightUpperArm: [0.1, 0.35, 1.05], rightLowerArm: [0, 1.0, 0] },
  think: { ...REST, head: [0.1, -0.22, 0.08], rightUpperArm: [0.1, 0.95, 1.05], rightLowerArm: [0, 2.2, 0.35], leftUpperArm: [0.1, -0.75, -1.1], leftLowerArm: [0, -1.45, 0] },
  talk: { ...REST, leftUpperArm: [0.1, -0.5, -1.05], leftLowerArm: [0, -1.25, 0], rightUpperArm: [0.1, 0.15, 1.15] },
  cheer: { ...REST, rightUpperArm: [0, 0.4, -0.95], rightLowerArm: [0, 0.5, -0.4], chest: [-0.06, 0, 0], head: [-0.1, 0, -0.06], leftUpperArm: [0.1, 0.35, -0.95], leftLowerArm: [0, -1.5, 0] },
  fight: {
    hips: [0.05, 0.32, 0], chest: [0.12, -0.1, 0], head: [-0.05, -0.22, 0],
    rightUpperArm: [0.1, 0.85, 0.85], rightLowerArm: [0, 0.7, 0], leftUpperArm: [0.1, -0.4, -0.85], leftLowerArm: [0, -1.5, 0],
    leftUpperLeg: [-0.5, 0.1, 0.16], leftLowerLeg: [0.62, 0, 0], rightUpperLeg: [0.18, -0.3, -0.2], rightLowerLeg: [0.35, 0, 0],
  },
  down: { ...REST, spine: [0.3, 0, 0], head: [0.4, 0, 0], leftUpperLeg: [-0.9, 0, 0.05], leftLowerLeg: [1.5, 0, 0], rightUpperLeg: [0.1, 0, -0.05], rightLowerLeg: [1.5, 0, 0] },
};
/** Tư thế ba đòn chém: vung phải sang trái, trái sang phải, rồi bổ mạnh. */
const SWINGS: Pose[] = [
  { ...POSES.fight, chest: [0.15, 0.75, 0], hips: [0.1, 0.5, 0], rightUpperArm: [0, 1.9, 0.25], rightLowerArm: [0, 0.1, 0] },
  { ...POSES.fight, chest: [0.1, -0.75, 0], hips: [0.1, -0.2, 0], rightUpperArm: [0, -0.3, 0.1], rightLowerArm: [0, 0.1, 0] },
  { ...POSES.fight, chest: [0.4, 0.95, 0], hips: [0.2, 0.7, 0], rightUpperArm: [0, 1.7, -0.3], rightLowerArm: [0, 0, 0], leftUpperArm: [0.1, 0.4, -0.5] },
];
const BONES = Object.keys({ ...POSES.fight, ...REST, spine: 0, neck: 0 }) as BoneName[];

const CELL = 0.82;
const cellX = (col: number) => (col - 1) * CELL;
const cellZ = (row: number) => 1.5 - row * CELL;
const calm = matchMedia('(prefers-reduced-motion: reduce)');

const LOOKS: Record<VirusKind, { color: number; horn: number; body: () => THREE.BufferGeometry }> = {
  wave: { color: 0x9a45b8, horn: 0xc9d86a, body: () => new THREE.IcosahedronGeometry(0.27, 0) },
  quake: { color: 0xc8663a, horn: 0xffd9a0, body: () => new THREE.DodecahedronGeometry(0.29, 0).scale(1.15, 0.85, 1) },
  mixed: { color: 0x2fa58f, horn: 0xe7fff6, body: () => new THREE.OctahedronGeometry(0.33, 0).scale(0.85, 1.15, 0.85) },
  guard: { color: 0x7484a8, horn: 0x3d4a6b, body: () => new THREE.BoxGeometry(0.44, 0.46, 0.4) },
  boss: { color: 0x5a2440, horn: 0xe2492f, body: () => new THREE.IcosahedronGeometry(0.29, 1) },
};
const flat = (color: number) => new THREE.SpriteMaterial({ color, depthTest: false });

function buildVirus(kind: VirusKind) {
  const look = LOOKS[kind];
  const g = new THREE.Group();
  const shell = new THREE.MeshToonMaterial({ color: look.color });
  const horn = new THREE.MeshToonMaterial({ color: look.horn });
  const body = new THREE.Mesh(look.body(), shell);
  body.position.y = 0.52;
  g.add(body);
  const spikes = [[1, 0.5, 0], [-1, 0.5, 0], [0, 1, 0], [0.7, -0.6, 0.3], [-0.7, -0.6, 0.3], [0, 0.1, -1]] as const;
  for (const v of kind === 'guard' ? spikes.slice(0, 2) : kind === 'mixed' ? spikes.slice(2, 3) : spikes) {
    const spike = new THREE.Mesh(new THREE.ConeGeometry(0.075, 0.26, 5), horn);
    const dir = new THREE.Vector3(...v).normalize();
    spike.position.copy(dir).multiplyScalar(0.33);
    spike.quaternion.setFromUnitVectors(new THREE.Vector3(0, 1, 0), dir);
    body.add(spike);
  }
  const eye = new THREE.Mesh(new THREE.SphereGeometry(0.12, 20, 14), new THREE.MeshBasicMaterial({ color: 0xfff6d8 }));
  eye.position.set(0, 0.04, 0.2);
  const pupil = new THREE.Mesh(new THREE.SphereGeometry(0.055, 14, 10), new THREE.MeshBasicMaterial({ color: 0xc22f1b }));
  pupil.position.z = 0.085;
  eye.add(pupil);
  body.add(eye);
  const plate = new THREE.Mesh(new THREE.CylinderGeometry(0.4, 0.4, 0.05, 6).rotateX(Math.PI / 2), new THREE.MeshToonMaterial({ color: 0xbfd0f5, transparent: true, opacity: 0.75 }));
  plate.position.set(0, 0.5, 0.42);
  plate.visible = false;
  g.add(plate);
  g.traverse((o) => { o.castShadow = true; });
  const back = new THREE.Sprite(flat(0x0b1a45)), bar = new THREE.Sprite(flat(0xe2492f));
  bar.center.set(0, 0.5);
  back.position.y = bar.position.y = 1.08;
  bar.position.x = -0.27;
  back.scale.set(0.6, 0.1, 1);
  back.renderOrder = 3;
  bar.renderOrder = 4;
  g.add(back, bar);
  g.scale.setScalar(kind === 'boss' ? 1.45 : 1);
  return { root: g, body, shell, plate, bar, color: look.color, flash: 0 };
}

export class Stage {
  emotion: Emotion = 'neutral';
  talking = false;
  private action: Action = 'idle';
  private actionLeft = Infinity;
  private rig!: Rig;
  private readonly actor = new THREE.Group();
  private readonly scene = new THREE.Scene();
  private readonly camera = new THREE.PerspectiveCamera(28, 1, 0.1, 40);
  private readonly renderer: THREE.WebGLRenderer;
  private readonly timer = new THREE.Timer();
  private readonly look = new THREE.Vector3(0, 0.88, 0);
  private readonly dais: THREE.Group;
  private readonly arena = new THREE.Group();
  private readonly panels: THREE.Mesh<THREE.BufferGeometry, THREE.MeshToonMaterial>[] = [];
  private readonly viruses = new Map<number, ReturnType<typeof buildVirus>>();
  private readonly fx = new Effects(this.camera);
  private readonly orb = new THREE.Mesh(new THREE.IcosahedronGeometry(0.16, 1), new THREE.MeshBasicMaterial({ transparent: true, opacity: 0.85 }));
  /** Chỗ navi lao tới khi chém. */
  private readonly lunge = new THREE.Vector3();
  /** Khựng lại một nhịp khi trúng đòn mạnh. */
  private hold = 0;
  private shake = 0;
  private readonly shotMeshes: THREE.Mesh[] = [];
  private battle: Battle | null = null;
  private onBattle: (events: BattleEvent[], battle: Battle) => void = () => {};
  private blinkAt = 2;
  private swing = 0;
  private gaze = { x: 0, y: 0 };
  /** Đường hầm jack in: chạy từ 0 tới 1, đổi cảnh ở giữa. */
  private dive: { t: number; swap: () => void; done: () => void } | null = null;
  private readonly tunnel = new THREE.Group();
  private readonly bubble: THREE.Mesh;
  private readonly burst: THREE.Mesh<THREE.BufferGeometry, THREE.MeshBasicMaterial>;
  private burstLeft = 0;

  constructor(private readonly canvas: HTMLCanvasElement, rig: Rig) {
    this.renderer = new THREE.WebGLRenderer({ canvas, antialias: true, alpha: true });
    this.renderer.setPixelRatio(Math.min(devicePixelRatio, 2));
    this.renderer.shadowMap.enabled = true;
    const key = new THREE.DirectionalLight(0xfff3dc, 2.5);
    key.position.set(1.6, 3.4, 2.8);
    key.castShadow = true;
    key.shadow.mapSize.set(1024, 1024);
    Object.assign(key.shadow.camera, { left: -2.5, right: 2.5, top: 3, bottom: -3.5 });
    key.shadow.bias = -0.0008;
    key.shadow.normalBias = 0.02;
    const rim = new THREE.DirectionalLight(0x9cc4ff, 1.4);
    rim.position.set(-2.4, 2, -2.6);
    this.scene.add(key, rim, new THREE.HemisphereLight(0xeaf2ff, 0x3a4f86, 1.4), this.actor);

    this.dais = new THREE.Group();
    const tier = (r: number, h: number, y: number, color: number) => {
      const mesh = new THREE.Mesh(new THREE.CylinderGeometry(r, r + 0.03, h, 6), new THREE.MeshToonMaterial({ color }));
      mesh.position.y = y;
      mesh.receiveShadow = true;
      this.dais.add(mesh);
    };
    tier(0.4, 0.05, -0.025, 0x2a62d0);
    tier(0.45, 0.03, -0.065, 0xf2b632);
    tier(0.54, 0.06, -0.11, 0x14306f);
    this.scene.add(this.dais);

    for (let row = 0; row < 6; row++) for (let col = 0; col < 3; col++) {
      const mesh = new THREE.Mesh(new THREE.BoxGeometry(CELL - 0.06, 0.08, CELL - 0.06), new THREE.MeshToonMaterial());
      mesh.position.set(cellX(col), -0.04, cellZ(row));
      mesh.receiveShadow = true;
      this.panels.push(mesh);
      this.arena.add(mesh);
    }
    this.orb.visible = false;
    this.scene.add(this.fx.root, this.orb);
    this.arena.visible = false;
    this.scene.add(this.arena);
    this.setRig(rig);

    const ring = new THREE.TorusGeometry(1.5, 0.05, 4, 6);
    for (let i = 0; i < 22; i++) {
      const hoop = new THREE.Mesh(ring, new THREE.MeshBasicMaterial({ color: [0xf2b632, 0xffffff, 0x2f74f0][i % 3] }));
      hoop.position.z = -i * 1.3;
      hoop.rotation.z = i * 0.2;
      this.tunnel.add(hoop);
    }
    this.tunnel.visible = false;
    this.camera.add(this.tunnel);
    this.scene.add(this.camera);
    this.bubble = new THREE.Mesh(new THREE.IcosahedronGeometry(0.95, 1), new THREE.MeshBasicMaterial({ color: 0x5fc7c0, wireframe: true }));
    this.bubble.position.y = 0.85;
    this.bubble.visible = false;
    this.actor.add(this.bubble);
    this.burst = new THREE.Mesh(new THREE.TorusGeometry(1, 0.06, 6, 6), new THREE.MeshBasicMaterial({ transparent: true }));
    this.burst.rotation.x = Math.PI / 2;
    this.burst.visible = false;
    this.scene.add(this.burst);

    new ResizeObserver(() => this.resize()).observe(canvas);
    this.resize();
    this.place(1);
    addEventListener('pointermove', (e) => {
      this.gaze.x = (e.clientX / innerWidth - 0.5) * 0.6;
      this.gaze.y = (e.clientY / innerHeight - 0.4) * 0.3;
    });
    this.pause(false);
  }

  setRig(rig: Rig) {
    if (this.rig) {
      this.actor.remove(this.rig.root);
      this.rig.dispose();
    }
    this.rig = rig;
    this.actor.add(rig.root);
  }

  act(action: Action, seconds = Infinity) {
    if (this.battle) return;
    this.action = action;
    this.actionLeft = seconds;
  }

  /** Lao qua đường hầm mạng; `swap` đổi cảnh lúc màn hình đang ở trong hầm. */
  jack(swap: () => void, done: () => void = () => {}) {
    if (calm.matches) { swap(); done(); return; }
    this.dive = { t: 0, swap, done };
    this.tunnel.visible = true;
  }

  /** Hiệu ứng riêng của từng chip. Gọi trước khi áp sát thương để còn thấy virus. */
  flare(id: ChipId) {
    const at = this.actor.position.clone().setY(0.7);
    const color = CHIPS[id].color;
    this.burst.material.color.set(color);
    this.burst.position.copy(at).setY(0.1);
    this.burstLeft = 0.45;
    if (id === 'cannon') this.fx.beam(at, at.clone().setZ(cellZ(6)), color, 0.5);
    if (id === 'sweep') this.fx.slash(new THREE.Vector3(0, 0.6, cellZ(3)), 3, true);
    if (id === 'heal') this.fx.sparks(at, 0x7fc46b, 18, 2);
    if (id === 'storm') for (const v of this.viruses.values()) this.fx.beam(v.root.position.clone().setY(4), v.root.position.clone(), color, 0.22);
    if (id === 'freeze') for (const v of this.viruses.values()) this.fx.sparks(v.root.position.clone().setY(0.5), 0x8fb8ee, 10, 2);
  }

  startBattle(battle: Battle, onEvents: (events: BattleEvent[], battle: Battle) => void) {
    this.battle = battle;
    this.onBattle = onEvents;
    this.action = 'fight';
    this.emotion = 'angry';
    this.arena.visible = true;
    this.dais.visible = false;
    this.rig.setArmed(true);
  }

  endBattle() {
    this.battle = null;
    this.viruses.forEach((v) => this.arena.remove(v.root));
    this.viruses.clear();
    this.fx.clear();
    this.orb.visible = false;
    this.bubble.visible = false;
    this.arena.visible = false;
    this.dais.visible = true;
    this.shotMeshes.forEach((m) => { m.visible = false; });
    this.rig.setArmed(false);
    this.act('idle');
  }

  react(events: BattleEvent[]) {
    const b = this.battle;
    if (!b) return;
    if (events.includes('slash')) {
      const { step, target } = b.last;
      this.swing = 0.26;
      this.lunge.set(cellX(target?.col ?? b.navi.col), 0, target ? cellZ(target.row) + 0.7 : cellZ(b.navi.row) - 0.5);
      this.fx.slash(this.lunge.clone().add(new THREE.Vector3(0, 0.72, -0.4)), step);
    }
    for (const hit of b.hits.splice(0)) this.showHit(hit);
    if (events.includes('counter')) { this.hold = 0.12; this.shake = 0.12; }
    else if (events.includes('slash') && events.includes('hit-virus')) { this.hold = b.last.step === 3 ? 0.09 : 0.045; this.shake = b.last.step === 3 ? 0.09 : 0.03; }
    if (events.includes('hit-navi')) this.shake = 0.12;
    if (events.includes('won')) this.action = 'cheer';
    if (events.includes('lost')) this.action = 'down';
  }

  private showHit({ id, col, row, damage, kind }: Battle['hits'][number]) {
    const at = new THREE.Vector3(cellX(col), 0.6, cellZ(row));
    const above = at.clone().setY(id ? 1.25 : 1.75);
    const v = this.viruses.get(id);
    if (v && damage) v.flash = 0.14;
    if (kind === 'dodge') return this.fx.text(above, t('Né đẹp!'), '#8fe3ff');
    if (kind === 'guard') { this.fx.text(above, t('Chặn'), '#bccbec', 0.85); return this.fx.sparks(at.setZ(at.z + 0.4), 0xbfd0f5, 5); }
    if (kind === 'counter') this.fx.text(above.clone().setY(above.y + 0.4), t('Phản đòn!'), '#ffd34d', 1.35);
    this.fx.text(above, String(damage), id ? (damage >= 30 ? '#ffd34d' : '#ffffff') : '#ff8a73', damage >= 30 ? 1.25 : 0.95);
    this.fx.sparks(at, id ? 0xffc83d : 0xe2492f, damage >= 30 ? 14 : 5);
  }

  private resize() {
    const { clientWidth: w, clientHeight: h } = this.canvas;
    if (!w || !h) return;
    this.renderer.setSize(w, h, false);
    this.camera.aspect = w / h;
    this.camera.updateProjectionMatrix();
  }

  private place(k: number) {
    const tan = Math.tan((28 * Math.PI) / 360);
    const target = new THREE.Vector3();
    const eye = new THREE.Vector3();
    if (this.battle) {
      const dist = Math.max(4.6, 1.75 / (tan * this.camera.aspect));
      target.set(0, 0.35, -0.5);
      eye.set(0, 0.35 + dist * 0.62, -0.5 + dist * 0.88);
    } else {
      const dist = Math.max(1.02 / tan, 0.6 / (tan * this.camera.aspect));
      target.set(0, 0.76, 0);
      eye.set(0, 0.98, dist);
    }
    this.camera.position.lerp(eye, k);
    this.look.lerp(target, k);
    this.camera.lookAt(this.look);
    if (this.shake > 0.004 && !calm.matches) {
      this.camera.position.x += (Math.random() - 0.5) * this.shake;
      this.camera.position.y += (Math.random() - 0.5) * this.shake;
    }
  }

  /** Chụp vài dáng của nhân vật trên nền trong suốt, dùng cho navi nổi. */
  portraits(): Record<string, string> | null {
    if (this.battle || this.dive) return null;
    const shots: [name: string, action: Action, emotion: Emotion, mouth: number, blink: number][] = [
      ['idle', 'idle', 'neutral', 0, 0], ['blink', 'idle', 'neutral', 0, 1], ['listen', 'listen', 'neutral', 0, 0], ['think', 'think', 'thinking', 0, 0],
      ['talk', 'talk', 'neutral', 0.8, 0], ['talk2', 'talk', 'neutral', 0.1, 0], ['happy', 'cheer', 'happy', 0.8, 0], ['happy2', 'cheer', 'happy', 0.1, 0],
    ];
    const { action, gaze } = this;
    const half = 0.98, width = 300, height = 500;
    const camera = new THREE.PerspectiveCamera(16, width / height, 0.1, 40);
    camera.position.set(0, 0.92, half / Math.tan((8 * Math.PI) / 180));
    const ratio = this.renderer.getPixelRatio();
    this.renderer.setPixelRatio(1);
    this.renderer.setSize(width, height, false);
    this.dais.visible = this.burst.visible = false;
    this.gaze = { x: 0, y: 0 };
    const frames: Record<string, string> = {};
    for (const [name, pose, emotion, mouth, blink] of shots) {
      this.action = pose;
      this.pose(10, 0); // thời gian dài để vào hẳn dáng
      this.rig.setFace(emotion, mouth, blink);
      this.rig.update(0.016, 0);
      this.renderer.render(this.scene, camera);
      frames[name] = this.canvas.toDataURL('image/png').split(',')[1];
    }
    this.action = action;
    this.gaze = gaze;
    this.pose(10, 0);
    this.dais.visible = true;
    this.renderer.setPixelRatio(ratio);
    this.resize();
    this.renderer.render(this.scene, this.camera);
    return frames;
  }

  /** Ngừng vẽ khi không ai nhìn thấy. */
  pause(paused: boolean) {
    this.renderer.setAnimationLoop(paused ? null : (t) => this.frame(t));
  }

  private frame(ms: number) {
    this.timer.update(ms);
    const real = Math.min(this.timer.getDelta(), 0.05);
    const dt = this.hold > 0 ? real * 0.05 : real;
    this.hold = Math.max(0, this.hold - real);
    this.shake *= Math.exp(-9 * real);
    this.fx.update(real);
    const t = this.timer.getElapsed();
    if (this.battle) this.frameBattle(this.battle, dt, t);
    else {
      this.actor.position.lerp(new THREE.Vector3(), 1 - Math.exp(-8 * dt));
      this.actor.rotation.y += (0 - this.actor.rotation.y) * (1 - Math.exp(-6 * dt));
    }
    if ((this.actionLeft -= dt) <= 0) this.act('idle');
    this.pose(dt, t);
    if (this.dive) this.frameDive(this.dive, dt);
    this.burstLeft = Math.max(0, this.burstLeft - dt);
    this.burst.visible = this.burstLeft > 0;
    this.burst.scale.setScalar(0.3 + (0.45 - this.burstLeft) * 4);
    this.burst.material.opacity = this.burstLeft / 0.45;

    this.blinkAt -= dt;
    if (this.blinkAt < -0.14) this.blinkAt = 2 + Math.random() * 3.5;
    const blink = this.blinkAt < 0 ? 1 - Math.abs(this.blinkAt + 0.07) / 0.07 : 0;
    const mouth = this.talking ? Math.max(0, Math.sin(t * 17) * 0.5 + Math.sin(t * 9.3) * 0.4 + 0.15) : 0;
    this.rig.setFace(this.emotion, Math.min(mouth, 1), Math.max(0, blink));
    this.rig.update(dt, t);
    this.place(1 - Math.exp(-4.5 * dt));
    this.renderer.render(this.scene, this.camera);
  }

  private frameDive(d: NonNullable<Stage['dive']>, dt: number) {
    const before = d.t;
    d.t += dt / 1.7;
    // Vòng áp sát, bao kín khung hình ở giữa rồi lùi xa phía sau camera.
    this.tunnel.position.z = -16 + d.t * 46;
    this.tunnel.rotation.z += dt * 1.4;
    this.camera.fov = 28 + Math.sin(Math.min(d.t, 1) * Math.PI) * 62;
    this.camera.updateProjectionMatrix();
    if (before < 0.5 && d.t >= 0.5) d.swap();
    if (d.t < 1) return;
    this.tunnel.visible = false;
    this.camera.fov = 28;
    this.camera.updateProjectionMatrix();
    this.dive = null;
    this.place(1);
    d.done();
  }

  private pose(dt: number, t: number) {
    this.swing = Math.max(0, this.swing - dt);
    const pose = this.swing > 0 && this.battle ? SWINGS[this.battle.last.step - 1] : POSES[this.action];
    const k = 1 - Math.exp(-(this.swing > 0 ? 34 : 9) * dt);
    const breath = calm.matches ? 0 : Math.sin(t * 1.9);
    for (const name of BONES) {
      const bone = this.rig.bone(name);
      if (!bone) continue;
      let [x, y, z] = pose[name] ?? [0, 0, 0];
      if (name === 'chest') x += breath * 0.018;
      if (name === 'leftUpperArm') z += breath * 0.022;
      if (name === 'rightUpperArm') z -= breath * 0.022;
      if (name === 'spine') z += Math.sin(t * 0.7) * 0.014;
      if (name === 'head' && !this.battle) { x += this.gaze.y; y += this.gaze.x; }
      if (this.action === 'talk' && name === 'leftLowerArm') y += Math.sin(t * 3.1) * 0.16;
      bone.rotation.x += (x - bone.rotation.x) * k;
      bone.rotation.y += (y - bone.rotation.y) * k;
      bone.rotation.z += (z - bone.rotation.z) * k;
    }
    const drop = this.action === 'down' ? -0.36 : this.action === 'fight' ? -0.05 : 0;
    this.actor.position.y += (drop - this.actor.position.y) * k;
  }

  private frameBattle(b: Battle, dt: number, t: number) {
    const events = this.dive ? [] : b.tick(dt);
    this.react(events);
    const k = 1 - Math.exp(-20 * dt);
    const p = this.actor.position;
    const lunging = this.swing > 0.07;
    const reach = lunging ? 1 - Math.exp(-38 * dt) : k;
    p.x += ((lunging ? this.lunge.x : cellX(b.navi.col)) - p.x) * reach;
    p.z += ((lunging ? this.lunge.z : cellZ(b.navi.row)) - p.z) * reach;
    const facing = this.action === 'cheer' ? 0 : Math.PI;
    this.actor.rotation.y += (facing - this.actor.rotation.y) * (1 - Math.exp(-9 * dt));

    for (const e of b.enemies) this.drawEnemy(e, b, dt, t, k);
    for (const [id, v] of this.viruses) if (!b.enemies.some((e) => e.id === id)) {
      this.fx.sparks(v.root.position.clone().setY(0.55), v.color, 26, 4);
      this.arena.remove(v.root);
      this.viruses.delete(id);
    }
    this.orb.visible = b.charge > 0.15;
    this.orb.position.copy(p).add(new THREE.Vector3(0.32, 0.95, -0.35));
    this.orb.scale.setScalar(0.3 + b.charge * (1 + (b.charge >= 1 ? Math.sin(t * 24) * 0.15 : 0)));
    (this.orb.material as THREE.MeshBasicMaterial).color.set(b.charge >= 1 ? 0xffd34d : 0x9fe0ff);
    this.bubble.visible = b.shield;
    this.bubble.rotation.y = t;

    const urgent = new Set(b.enemies.flatMap((e) => (e.warning && e.warning.left < 0.22 ? e.warning.cells : [])));
    const danger = new Set(b.enemies.flatMap((e) => e.warning?.cells ?? []));
    this.panels.forEach((panel, i) => panel.material.color.set(urgent.has(i) ? 0xff5a3c : danger.has(i) ? 0xf2b632 : i < 9 ? 0x2a62d0 : 0x8b4a6b));

    b.shots.forEach((shot, i) => {
      const mesh = (this.shotMeshes[i] ??= this.addShotMesh());
      const mine = shot.from === 'navi';
      mesh.visible = true;
      const big = shot.charged ? 2.6 : 1;
      mesh.scale.set(mine ? 0.07 * big : 0.24, mine ? 0.07 * big : 0.2, mine ? 0.2 * big : 0.1);
      (mesh.material as THREE.MeshBasicMaterial).color.set(shot.charged ? 0xffd34d : mine ? 0x9fe0ff : 0xe2492f);
      const step = mine ? shot.t / SHOT_STEP : -shot.t / WAVE_STEP;
      mesh.position.set(cellX(shot.col), mine ? 0.75 : 0.24, cellZ(shot.row + step));
    });
    for (let i = b.shots.length; i < this.shotMeshes.length; i++) this.shotMeshes[i].visible = false;
    this.onBattle(events, b);
  }

  private drawEnemy(e: Enemy, b: Battle, dt: number, t: number, k: number) {
    let v = this.viruses.get(e.id);
    if (!v) {
      v = buildVirus(e.kind);
      v.root.position.set(cellX(e.col), 2.5, cellZ(e.row));
      this.viruses.set(e.id, v);
      this.arena.add(v.root);
    }
    const p = v.root.position;
    p.x += (cellX(e.col) - p.x) * k;
    p.y += (0 - p.y) * k * 0.5;
    p.z += (cellZ(e.row) - p.z) * k;
    const stunned = e.stun > 0;
    v.body.position.y = stunned ? 0.42 : 0.52 + Math.sin(t * 3 + e.id) * 0.05;
    v.body.rotation.z = stunned && !e.ice ? Math.sin(t * 22) * 0.2 : Math.sin(t * 2.2 + e.id) * 0.12;
    // Phồng lên và nháy đỏ đúng lúc có thể phản đòn.
    const open = !!e.warning && e.warning.left <= b.counterWindow;
    v.body.scale.setScalar(e.warning ? (open ? 1.28 : 1.1) : 1);
    v.flash = Math.max(0, v.flash - dt);
    v.shell.color.set(v.flash > 0 ? 0xffffff : e.ice ? 0x9fd0ff : open && Math.sin(t * 45) > -0.3 ? 0xff3b1f : v.color);
    v.plate.visible = e.guard;
    v.bar.scale.set(Math.max(0.001, 0.54 * e.hp / e.max), 0.055, 1);
  }

  private addShotMesh() {
    const mesh = new THREE.Mesh(new THREE.SphereGeometry(1, 16, 12), new THREE.MeshBasicMaterial());
    this.scene.add(mesh);
    return mesh;
  }
}
