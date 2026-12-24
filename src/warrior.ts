import * as THREE from 'three';
import type { BoneName, Emotion, Rig } from './rig';

const C = {
  suit: 0x10235c, suitLight: 0x1c3d94, armor: 0x1454d1, white: 0xf6f7fb,
  gold: 0xf2b632, skin: 0xf6cfae, hair: 0x5a2f26,
};

const ramp = new THREE.DataTexture(new Uint8Array([120, 200, 255]), 3, 1, THREE.RedFormat);
ramp.minFilter = ramp.magFilter = THREE.NearestFilter;
ramp.needsUpdate = true;

const toon = (color: number, emissive = 0) =>
  new THREE.MeshToonMaterial({ color, gradientMap: ramp, emissive, emissiveIntensity: emissive ? 0.9 : 0 });

const mats = () => ({
  suit: toon(C.suit), suitLight: toon(C.suitLight), armor: toon(C.armor), white: toon(C.white),
  gold: toon(C.gold, 0x8a5200), skin: toon(C.skin), hair: toon(C.hair),
});

/** Viền mực: vỏ lật mặt, nở theo pháp tuyến. */
const ink = new THREE.MeshBasicMaterial({ color: 0x0a1330, side: THREE.BackSide });
ink.onBeforeCompile = (s) => {
  s.vertexShader = s.vertexShader.replace('#include <begin_vertex>', 'vec3 transformed = position + normalize(normal) * 0.0065;');
};

function part(parent: THREE.Object3D, geo: THREE.BufferGeometry, mat: THREE.Material, pos: [number, number, number] = [0, 0, 0], outline = true) {
  const mesh = new THREE.Mesh(geo, mat);
  mesh.position.set(...pos);
  mesh.castShadow = true;
  if (outline) mesh.add(new THREE.Mesh(geo, ink));
  parent.add(mesh);
  return mesh;
}

/** Khối tròn xoay từ các cặp [bán kính, y]; làm mượt bằng spline. */
function turned(profile: [number, number][], squash = 1, segments = 28) {
  const curve = new THREE.SplineCurve(profile.map(([r, y]) => new THREE.Vector2(Math.max(r, 0.0005), y)));
  const geo = new THREE.LatheGeometry(curve.getPoints(24).map((p) => new THREE.Vector2(Math.max(p.x, 0.0005), p.y)), segments);
  geo.scale(1, 1, squash);
  geo.computeVertexNormals();
  return geo;
}

function plate(points: [number, number][], depth: number, bevel = 0.008) {
  const geo = new THREE.ExtrudeGeometry(new THREE.Shape(points.map(([x, y]) => new THREE.Vector2(x, y))), {
    depth, bevelEnabled: true, bevelSize: bevel, bevelThickness: bevel, bevelSegments: 2,
  });
  geo.translate(0, 0, -depth / 2);
  return geo;
}

const FACE = 512;

function drawFace(g: CanvasRenderingContext2D, emotion: Emotion, mouth: number, blink: number) {
  g.setTransform(1, 0, 0, 1, 0, 0);
  g.clearRect(0, 0, FACE, FACE);
  // Phóng nét mặt quanh tâm để mắt to kiểu anime.
  g.setTransform(1.42, 0, 0, 1.42, 256 * (1 - 1.42), 296 - 262 * 1.42);
  g.lineCap = 'round';
  g.lineJoin = 'round';
  const dark = '#2a1c1a';
  const smiling = emotion === 'happy' && blink < 0.5;
  for (const s of [-1, 1]) {
    const x = 256 + s * 88;
    const y = 236;
    const open = (emotion === 'surprised' ? 1.15 : emotion === 'angry' ? 0.8 : emotion === 'sad' ? 0.82 : 1) * (1 - blink);
    g.strokeStyle = dark;
    if (open < 0.18 || smiling) {
      g.lineWidth = 12;
      g.beginPath();
      if (smiling) g.arc(x, y + 24, 38, Math.PI * 1.12, Math.PI * 1.88);
      else g.arc(x, y - 14, 38, Math.PI * 0.18, Math.PI * 0.82);
      g.stroke();
    } else {
      const h = 50 * open;
      g.save();
      g.beginPath();
      g.moveTo(x - s * 36, y - h * 0.5);
      g.quadraticCurveTo(x - s * 4, y - h * 1.15, x + s * 42, y - h * 0.72);
      g.quadraticCurveTo(x + s * 44, y + h * 0.5, x + s * 14, y + h);
      g.quadraticCurveTo(x - s * 24, y + h, x - s * 36, y - h * 0.5);
      g.closePath();
      g.fillStyle = '#fffdf6';
      g.fill();
      g.clip();
      const look = emotion === 'thinking' ? { x: 12, y: -14 } : { x: 0, y: 0 };
      const iris = g.createLinearGradient(0, y - 40, 0, y + 44);
      iris.addColorStop(0, '#0c2a7a');
      iris.addColorStop(0.55, '#1f66d6');
      iris.addColorStop(1, '#8fd0ff');
      g.fillStyle = iris;
      g.beginPath();
      g.ellipse(x + look.x, y + look.y, 27, 42, 0, 0, 7);
      g.fill();
      g.fillStyle = '#081236';
      g.beginPath();
      g.ellipse(x + look.x, y + look.y - 2, 12, 20, 0, 0, 7);
      g.fill();
      g.fillStyle = '#fff';
      g.beginPath();
      g.ellipse(x + look.x - 11, y + look.y - 19, 9, 12, 0, 0, 7);
      g.fill();
      g.restore();
      g.lineWidth = 13;
      g.beginPath();
      g.moveTo(x - s * 38, y - h * 0.46);
      g.quadraticCurveTo(x - s * 4, y - h * 1.2, x + s * 48, y - h * 0.66);
      g.stroke();
    }
    const [inner, outer] = { neutral: [0, 0], happy: [-10, -4], sad: [-20, 12], angry: [22, -12], surprised: [-24, -20], thinking: s > 0 ? [-20, -16] : [8, 0] }[emotion] as [number, number];
    g.strokeStyle = '#5a2f26';
    g.lineWidth = 13;
    g.beginPath();
    g.moveTo(x - s * 34, y - 76 + inner);
    g.quadraticCurveTo(x + s * 8, y - 92 + (inner + outer) / 2, x + s * 46, y - 74 + outer);
    g.stroke();
  }
  if (emotion === 'happy') {
    g.fillStyle = 'rgba(226, 90, 60, .28)';
    for (const s of [-1, 1]) {
      g.beginPath();
      g.ellipse(256 + s * 122, 312, 30, 16, 0, 0, 7);
      g.fill();
    }
  }
  const my = 372;
  g.strokeStyle = dark;
  g.lineWidth = 9;
  if (mouth > 0.08 || emotion === 'surprised') {
    const o = Math.max(mouth, emotion === 'surprised' ? 0.45 : 0);
    g.fillStyle = '#8c2a22';
    g.beginPath();
    g.ellipse(256, my, 20 + 12 * o, 6 + 30 * o, 0, 0, 7);
    g.fill();
    g.stroke();
  } else {
    const c = { neutral: 9, happy: 26, sad: -18, angry: -12, thinking: 0, surprised: 0 }[emotion];
    g.beginPath();
    g.moveTo(226, my - c / 2);
    g.quadraticCurveTo(256, my + c, 286, my - c / 2 - (emotion === 'neutral' ? 4 : 0));
    g.stroke();
  }
}

export function createWarrior(): Rig {
  const m = mats();
  const root = new THREE.Group();
  const bones = {} as Record<BoneName, THREE.Group>;
  const bone = (name: BoneName, parent: THREE.Object3D, x: number, y: number, z = 0) => {
    const g = new THREE.Group();
    g.position.set(x, y, z);
    parent.add(g);
    bones[name] = g;
    return g;
  };

  const hips = bone('hips', root, 0, 0.86);
  const spine = bone('spine', hips, 0, 0.09);
  const chest = bone('chest', spine, 0, 0.13);
  const neck = bone('neck', chest, 0, 0.25);
  const head = bone('head', neck, 0, 0.07);

  // Thân
  part(hips, turned([[0.0, -0.1], [0.09, -0.08], [0.125, 0], [0.105, 0.09], [0, 0.1]], 0.78), m.suit);
  part(hips, turned([[0.112, 0.03], [0.136, 0.045], [0.13, 0.08], [0.108, 0.09]], 0.82), m.white);
  part(hips, plate([[-0.035, 0.03], [0.035, 0.03], [0.045, -0.02], [0, -0.075], [-0.045, -0.02]], 0.02), m.gold, [0, 0.05, 0.112]);
  for (const s of [-1, 1]) {
    const tasset = part(hips, plate([[-0.05, 0.05], [0.05, 0.05], [0.062, -0.08], [0, -0.13], [-0.055, -0.08]], 0.014), m.armor, [s * 0.152, 0.0, 0.012]);
    tasset.rotation.set(0, s * 1.25, s * 0.16);
  }
  part(spine, turned([[0.1, -0.03], [0.096, 0.05], [0.115, 0.15], [0, 0.16]], 0.76), m.suitLight);
  part(chest, turned([[0.0, -0.045], [0.112, -0.03], [0.158, 0.09], [0.148, 0.19], [0.06, 0.25], [0, 0.255]], 0.74), m.suit);
  const plateGeo = plate([[-0.13, 0.17], [-0.05, 0.2], [0.05, 0.2], [0.13, 0.17], [0.125, 0.06], [0, -0.03], [-0.125, 0.06]], 0.03, 0.012);
  const p = plateGeo.attributes.position;
  for (let i = 0; i < p.count; i++) p.setZ(i, p.getZ(i) - Math.pow(p.getX(i) / 0.14, 2) * 0.062);
  plateGeo.computeVertexNormals();
  part(chest, plateGeo, m.armor, [0, 0, 0.112]);
  const backGeo = plateGeo.clone().rotateY(Math.PI);
  part(chest, backGeo, m.armor, [0, 0, -0.1]);
  const core = part(chest, new THREE.OctahedronGeometry(0.036, 0).scale(0.85, 1.2, 0.5), m.gold, [0, 0.095, 0.15]);

  // Khăn quàng: vòng cổ và hai dải bay
  part(chest, turned([[0.085, 0.2], [0.122, 0.212], [0.126, 0.226]], 0.86), m.armor);
  part(chest, turned([[0.126, 0.226], [0.129, 0.238], [0.125, 0.252]], 0.86), m.white);
  part(chest, turned([[0.125, 0.252], [0.114, 0.27], [0.086, 0.285]], 0.86), m.armor);
  const tails: THREE.Object3D[][] = [];
  for (const s of [-1, 1]) {
    const chain: THREE.Object3D[] = [];
    let parent: THREE.Object3D = chest;
    for (let i = 0; i < 5; i++) {
      const link = new THREE.Group();
      link.position.set(i ? 0 : s * 0.045, i ? -0.1 : 0.225, i ? 0 : -0.1);
      parent.add(link);
      const w = 0.036 + i * 0.006;
      const w2 = i === 4 ? 0.012 : w + 0.006;
      part(link, plate([[-w, 0.006], [w, 0.006], [w2, -0.1], [-w2, i === 4 ? -0.15 : -0.1]], 0.004, 0.003), i % 2 ? m.white : m.armor);
      chain.push(link);
      parent = link;
    }
    tails.push(chain);
  }

  // Đầu
  part(neck, new THREE.CylinderGeometry(0.036, 0.042, 0.1, 16), m.skin, [0, 0.03, 0], false);
  const skull = new THREE.SphereGeometry(0.125, 40, 32);
  const sp = skull.attributes.position;
  for (let i = 0; i < sp.count; i++) {
    const y = sp.getY(i);
    if (y < 0) {
      const t = -y / 0.125;
      sp.setX(i, sp.getX(i) * (1 - 0.34 * t * t));
      sp.setZ(i, sp.getZ(i) * (1 - 0.12 * t) + 0.014 * t);
    }
  }
  skull.computeVertexNormals();
  part(head, skull, m.skin, [0, 0.105, 0]);

  const canvas = document.createElement('canvas');
  canvas.width = canvas.height = FACE;
  const g2d = canvas.getContext('2d')!;
  const faceTex = new THREE.CanvasTexture(canvas);
  faceTex.colorSpace = THREE.SRGBColorSpace;
  faceTex.anisotropy = 4;
  const faceGeo = new THREE.PlaneGeometry(0.2, 0.2, 24, 24);
  const fp = faceGeo.attributes.position;
  for (let i = 0; i < fp.count; i++) {
    const x = fp.getX(i);
    const y = fp.getY(i) - 0.012;
    const t = Math.max(0, -y / 0.125);
    const wide = 1 - 0.34 * t * t;
    const inside = Math.max(0, 0.0157 - (x / wide) ** 2 - y * y);
    fp.setXYZ(i, x, y, Math.sqrt(inside) * (1 - 0.12 * t) + 0.014 * t + 0.002);
  }
  faceGeo.computeVertexNormals();
  part(head, faceGeo, new THREE.MeshBasicMaterial({ map: faceTex, transparent: true, depthWrite: false }), [0, 0.105, 0], false).castShadow = false;

  // Mũ: vỏ ôm sau đầu, để hở mặt; mào vây hai bên
  const shell = new THREE.SphereGeometry(0.143, 40, 28, 0, Math.PI * 2, 0, Math.PI * 0.64);
  shell.rotateX(-0.62);
  part(head, shell, m.armor, [0, 0.112, -0.01]);
  const brow = plate([[-0.078, 0.02], [0, 0.052], [0.078, 0.02], [0.05, 0.0], [0, -0.03], [-0.05, 0.0]], 0.016, 0.006);
  const bp = brow.attributes.position;
  for (let i = 0; i < bp.count; i++) bp.setZ(i, bp.getZ(i) - Math.pow(bp.getX(i) / 0.13, 2) * 0.1);
  brow.computeVertexNormals();
  part(head, brow, m.white, [0, 0.202, 0.105]).rotation.x = -0.5;
  part(head, new THREE.OctahedronGeometry(0.018, 0).scale(1, 1.3, 0.6), m.gold, [0, 0.206, 0.122]);
  for (const s of [-1, 1]) {
    part(head, new THREE.CylinderGeometry(0.042, 0.048, 0.03, 24).rotateZ(Math.PI / 2), m.suit, [s * 0.138, 0.098, -0.008]);
    part(head, new THREE.CylinderGeometry(0.022, 0.022, 0.012, 18).rotateZ(Math.PI / 2), m.gold, [s * 0.158, 0.098, -0.008]);
    const fin = part(head, plate([[0, -0.018], [0.03, 0.035], [-0.09, 0.17], [-0.06, 0.05], [-0.04, -0.02]], 0.01, 0.004), m.white, [s * 0.152, 0.13, -0.02]);
    fin.rotation.set(0, -Math.PI / 2 + s * 0.28, 0);
    // Tóc mai
    const lock = part(head, new THREE.ConeGeometry(0.019, 0.1, 10), m.hair, [s * 0.108, 0.085, 0.066]);
    lock.rotation.set(Math.PI, 0, s * -0.12);
  }

  // Tay
  const blade = new THREE.Group();
  for (const [side, s] of [['left', 1], ['right', -1]] as const) {
    const upper = bone(`${side}UpperArm`, chest, s * 0.178, 0.175);
    const lower = bone(`${side}LowerArm`, upper, s * 0.215, 0);
    const hand = bone(`${side}Hand`, lower, s * 0.205, 0);
    const along = (geo: THREE.BufferGeometry) => geo.rotateZ(-s * Math.PI / 2);
    part(upper, along(turned([[0, -0.03], [0.044, 0], [0.04, 0.12], [0.034, 0.215], [0, 0.235]])), m.suit);
    part(upper, new THREE.SphereGeometry(0.076, 28, 18, 0, Math.PI * 2, 0, Math.PI * 0.6).scale(1, 0.86, 1), m.armor, [s * 0.012, 0.004, 0]).rotation.z = -s * 0.55;
    part(upper, along(turned([[0.043, 0.105], [0.048, 0.112], [0.046, 0.128], [0.041, 0.134]])), m.gold);
    part(lower, along(turned([[0, -0.03], [0.038, 0], [0.036, 0.05], [0, 0.06]])), m.suitLight);
    part(lower, along(turned([[0.04, 0.03], [0.058, 0.06], [0.064, 0.15], [0.05, 0.19], [0.03, 0.195]])), m.white);
    part(lower, plate([[-0.06, 0], [0.05, 0], [0.02, 0.034], [-0.085, 0.044]].map(([x, y]) => [x * -s, y]) as [number, number][], 0.012, 0.004), m.armor, [s * 0.115, 0.056, 0]);
    part(hand, new THREE.SphereGeometry(0.036, 20, 16).scale(1.15, 0.72, 0.95), m.suit, [s * 0.038, 0, 0]);
    part(hand, new THREE.CapsuleGeometry(0.0125, 0.026, 4, 8).rotateZ(Math.PI / 2), m.suit, [s * 0.036, -0.004, 0.036]).rotation.y = -s * 0.5;
    for (let i = 0; i < 4; i++) part(hand, new THREE.CapsuleGeometry(0.0105, 0.03, 4, 8).rotateZ(Math.PI / 2), m.suit, [s * 0.078, -0.004, 0.024 - i * 0.016]);
    hand.scale.setScalar(1.35);
    if (side === 'right') hand.add(blade);
  }
  const bladeMat = new THREE.MeshBasicMaterial({ color: 0x6fd0ff });
  part(blade, new THREE.CylinderGeometry(0.014, 0.014, 0.15, 12).rotateX(Math.PI / 2), m.white);
  part(blade, plate([[-0.024, 0], [0.024, 0], [0.018, 0.5], [0, 0.62], [-0.018, 0.5]], 0.006, 0.004).rotateX(Math.PI / 2), bladeMat, [0, 0, 0.08], false);
  part(blade, plate([[-0.06, -0.012], [0.06, -0.012], [0.035, 0.022], [-0.035, 0.022]], 0.02, 0.004).rotateX(Math.PI / 2), m.gold, [0, 0, 0.07]);
  blade.position.set(-0.062, -0.018, 0);
  blade.scale.set(2.2, 1.8, 1.35);
  blade.visible = false;

  // Chân
  for (const [side, s] of [['left', 1], ['right', -1]] as const) {
    const upper = bone(`${side}UpperLeg`, hips, s * 0.074, -0.05);
    const lower = bone(`${side}LowerLeg`, upper, 0, -0.36);
    const foot = bone(`${side}Foot`, lower, 0, -0.37);
    part(upper, turned([[0, -0.38], [0.048, -0.36], [0.064, -0.16], [0.07, -0.02], [0, 0.03]]), m.suit);
    part(upper, turned([[0.064, -0.215], [0.069, -0.205], [0.071, -0.185], [0.066, -0.175]]), m.gold);
    part(lower, turned([[0.045, -0.37], [0.066, -0.33], [0.079, -0.2], [0.07, -0.08], [0.056, -0.05]]), m.white);
    part(lower, plate([[-0.036, 0.055], [0.036, 0.055], [0.044, 0], [0, -0.06], [-0.044, 0]], 0.022, 0.008), m.armor, [0, -0.012, 0.052]);
    part(lower, turned([[0.07, -0.338], [0.078, -0.325], [0.075, -0.3]]), m.armor);
    part(lower, turned([[0.0755, -0.118], [0.0785, -0.128], [0.08, -0.145]]), m.armor);
    const boot = new THREE.SphereGeometry(0.07, 28, 18, 0, Math.PI * 2, 0, Math.PI / 2).scale(0.92, 1.08, 1.75);
    part(foot, boot, m.armor, [0, -0.068, 0.04]);
    part(foot, new THREE.CylinderGeometry(0.066, 0.07, 0.022, 28).scale(1, 1, 1.75), m.gold, [0, -0.074, 0.04]);
  }

  let drawn = '';
  return {
    root,
    bone: (name) => bones[name] ?? null,
    setFace(emotion, mouth, blink) {
      const key = `${emotion}|${mouth.toFixed(1)}|${blink.toFixed(1)}`;
      if (key === drawn) return;
      drawn = key;
      drawFace(g2d, emotion, mouth, blink);
      faceTex.needsUpdate = true;
    },
    setArmed(armed) { blade.visible = armed; },
    update(_dt, t) {
      core.rotation.y = t * 0.8;
      tails.forEach((chain, k) => chain.forEach((link, i) => {
        link.rotation.x = (i ? 0.06 : 0.5) + Math.sin(t * 1.9 - i * 0.75 + k * 0.6) * (0.05 + i * 0.022);
        link.rotation.z = (i ? 0 : (k ? 1 : -1) * 0.16) + Math.sin(t * 1.2 - i * 0.5 + k) * 0.045;
      }));
    },
    dispose() {
      root.traverse((o) => {
        if (o instanceof THREE.Mesh) {
          o.geometry.dispose();
          if (o.material !== ink) (o.material as THREE.Material).dispose();
        }
      });
      faceTex.dispose();
    },
  };
}
