/** Navi nhỏ vẽ 2D cho màn hình Windows và điện thoại. Mỗi kiểu là một hàm trả về SVG theo nét mặt; tọa độ trong khung 240 × 280. */
export type Look = 'head' | 'body' | 'bun' | 'model';
/** Khung của navi nhỏ, tính bằng pixel logic (dp trên Android). `head`: độ cao đuôi bong bóng chỉ vào; `overlap`: phần bong bóng được lấn vào khung. */
export type Shape = { width: number; height: number; head: number; overlap: number };

export const SHAPES: Record<Look, Shape> = {
  head: { width: 104, height: 104, head: 77, overlap: 4 },
  body: { width: 104, height: 116, head: 56, overlap: 8 },
  bun: { width: 104, height: 116, head: 56, overlap: 8 },
  model: { width: 84, height: 140, head: 36, overlap: 20 },
};

type Face = 'idle' | 'blink' | 'listen' | 'think' | 'talk' | 'happy' | 'happy2';
const K = '#0a1330', B = '#1f5fe0', BD = '#1446ae', N = '#152c70', W = '#f8f9fd', WD = '#c9d6f2', G = '#f7bd3a', GD = '#d98f14', S = '#fbd9bb', SD = '#efb48f', F = '#59c3ff', FL = '#c9f0ff';

const p = (d: string, f = 'none', w = 4) => `<path d="${d}" fill="${f}" stroke="${K}" stroke-width="${w}" stroke-linejoin="round" stroke-linecap="round"/>`;
const n = (d: string, f: string) => `<path d="${d}" fill="${f}"/>`;
const el = (x: number, y: number, a: number, b: number, f: string, o = 1) => `<ellipse cx="${x}" cy="${y}" rx="${a}" ry="${b}" fill="${f}" opacity="${o}"/>`;
let id = 0;
const clip = (d: string, inner: string) => { const i = 'c' + (id++); return `<clipPath id="${i}"><path d="${d}"/></clipPath><g clip-path="url(#${i})">${inner}</g>`};
const shade = (d: string, f: string, inner: string) => `<path d="${d}" fill="${f}"/>` + clip(d, inner) + p(d);
const gem = (x: number, y: number, s: number) => p(`M${x} ${y-15*s}L${x+10*s} ${y}L${x} ${y+15*s}L${x-10*s} ${y}Z`, G, 3) + n(`M${x} ${y-11*s}L${x-6*s} ${y}L${x} ${y}Z`, '#fff1b8') + n(`M${x+7*s} ${y}L${x} ${y+11*s}L${x} ${y}Z`, GD);
const mouth = (e: Face, x: number, y: number, s = 1) => e === 'talk' ? p(`M${x-10*s} ${y-3*s}Q${x} ${y-7*s} ${x+10*s} ${y-3*s}Q${x+9*s} ${y+14*s} ${x} ${y+14*s}Q${x-9*s} ${y+14*s} ${x-10*s} ${y-3*s}Z`, '#8c2a22', 3) + el(x, y + 9*s, 5*s, 3*s, '#f0776a')
    : e === 'happy2' ? p(`M${x-13*s} ${y-2*s}Q${x} ${y+12*s} ${x+13*s} ${y-2*s}`, 'none', 4)
    : e === 'happy' ? p(`M${x-15*s} ${y-5*s}Q${x} ${y} ${x+15*s} ${y-5*s}Q${x+12*s} ${y+15*s} ${x} ${y+15*s}Q${x-12*s} ${y+15*s} ${x-15*s} ${y-5*s}Z`, '#8c2a22', 3) + el(x, y + 10*s, 8*s, 4*s, '#f0776a')
    : e === 'listen' ? p(`M${x-4*s} ${y+3*s}a${4.5*s} ${4.5*s} 0 1 0 ${9*s} 0a${4.5*s} ${4.5*s} 0 1 0 ${-9*s} 0Z`, '#8c2a22', 3)
    : e === 'think' ? p(`M${x-7*s} ${y+4*s}Q${x} ${y-2*s} ${x+8*s} ${y+2*s}`, 'none', 4)
    : p(`M${x-9*s} ${y}Q${x} ${y+8*s} ${x+9*s} ${y}`, 'none', 4);
const waves = (x: number, y: number) => [0, 1].map(i => `<path d="M${x+i*9} ${y-11-i*5}Q${x+7+i*10} ${y} ${x+i*9} ${y+13+i*6}" fill="none" stroke="${G}" stroke-width="5" stroke-linecap="round"/>`).join('');
const dots = (x: number, y: number) => [0, 1, 2].map(i => `<circle cx="${x+i*11}" cy="${y-i*11}" r="${3.5+i*1.8}" fill="${W}" stroke="${K}" stroke-width="3"/>`).join('');
const roundEyes = (e: Face, cx: number, y: number, gap: number) => [-1, 1].map(s => { const x = cx + s*gap;
  if (e.startsWith('happy')) return p(`M${x-13} ${y+6}Q${x} ${y-14} ${x+13} ${y+6}`, 'none', 6);
  if (e === 'blink') return p(`M${x-13} ${y}Q${x} ${y+9} ${x+13} ${y}`, 'none', 5.5);
  const lx = e === 'think' ? 4:0, ly = e === 'think' ? -5:0, k = e === 'listen' ? 1.1:1;
  return el(x, y, 15*k, 20*k, K) + el(x + lx*.5, y + 4 + ly*.4, 11.5*k, 14.5*k, '#1f5fe0') + el(x + lx*.5, y + 10 + ly*.4, 8*k, 7*k, '#7cc6ff') + el(x + lx, y + 1 + ly, 5, 7, '#07102f') + el(x-5 + lx, y-8 + ly, 5.5, 6.5, '#fff') + el(x + 6 + lx, y + 9 + ly*.4, 2.5, 2.5, '#fff')}).join('');
const blush = (cx: number, y: number, g: number, o = .55) => el(cx-g, y, 9, 5, '#f08a72', o) + el(cx + g, y, 9, 5, '#f08a72', o);

/** Thân chibi. */
function body(e: Face) {
  const up = e.startsWith('happy'), tilt = e === 'think' ? -5:e === 'listen' ? 6:0;
  const helm = 'M40 118C36 52 74 24 120 24S204 52 200 118C198 158 168 176 120 176S42 158 40 118Z';
  const face = 'M58 122C58 92 88 84 120 88C152 84 182 92 182 122C182 154 154 168 120 168S58 154 58 122Z';
  const trunk = 'M92 172C84 200 84 226 92 236H148C156 226 156 200 148 172Z';
  const tail = (d: string) => shade(d, B, n('M165 190L215 230L200 240L150 205Z', W));
  return tail('M136 182C168 176 188 188 206 182C200 204 178 208 160 204C152 202 144 196 136 190Z')
    + [-1, 1].map(s => { const x = (v: number) => 120 + s*v; return shade(`M${x(4)} 226V262Q${x(4)} 268 ${x(12)} 268H${x(32)}Q${x(40)} 266 ${x(36)} 254Q${x(32)} 246 ${x(28)} 244V226Z`, W, n(`M${x(0)} 250H${x(44)}V272H${x(0)}Z`, B) + n(`M${x(0)} 262H${x(44)}V272H${x(0)}Z`, G))}).join('')
    + shade(trunk, N, n('M128 170H160V240H134Z', '#0e1e52'))
    + shade('M96 176H144L140 204L120 218L100 204Z', B, n('M122 170H150V220H122Z', BD)) + gem(120, 196, .8)
    + (up ? shade('M92 182C74 178 58 164 50 148Q40 140 34 150Q30 162 42 172C54 188 72 200 88 200Z', W, '') + shade('M148 182C166 178 182 164 190 148Q200 140 206 150Q210 162 198 172C186 188 168 200 152 200Z', W, '')
    : e === 'think' ? shade('M92 182C70 186 60 204 64 216Q72 226 84 216L94 200Z', W, '') + shade('M148 184C172 190 178 202 160 200C150 196 146 186 146 176Q142 164 152 162Q164 164 162 176Z', W, '')
    : shade('M92 182C70 186 60 204 64 216Q72 226 84 216L94 200Z', W, n('M60 214L90 200V230H60Z', WD)) + shade('M148 182C170 186 180 204 176 216Q168 226 156 216L146 200Z', W, n('M150 214L180 200V230H150Z', WD)))
  +`<g transform="rotate(${tilt} 120 170)">`
    + shade('M50 92L22 14Q50 30 76 58Z', W, n('M22 14L50 92L58 80Z', WD)) + shade('M190 92L218 14Q190 30 164 58Z', W, n('M218 14L190 92L200 92Z', WD))
    + shade(helm, B, n('M150 20C190 40 196 100 176 176H220V20Z', BD) + n('M62 62Q78 38 104 34Q80 48 72 72Z', '#8db6ff'))
    + shade(face, S, n('M58 122C58 92 88 84 120 88C152 84 182 92 182 122V112C170 98 150 100 120 104C90 100 70 98 58 116Z', SD))
    + shade('M66 86C84 78 104 66 120 54C136 66 156 78 174 86C156 92 136 96 120 110C104 96 84 92 66 86Z', W, n('M120 54L180 86L120 112Z', WD)) + gem(120, 82, 1.05)
    + [-1, 1].map(s => `<circle cx="${120+s*80}" cy="124" r="16" fill="${N}" stroke="${K}" stroke-width="4"/><circle cx="${120+s*80}" cy="124" r="7" fill="${G}"/>`).join('')
    + roundEyes(e, 120, 128, 30) + blush(120, 148, 46) + mouth(e, 120, 152, .85)
    + (e === 'listen' ? waves(222, 124):'') + (e === 'think' ? dots(211, 97):'') + '</g>';
}

/** Chỉ đầu, đuôi lửa. */
function head(e: Face) {
  const tilt = e === 'think' ? -4:e === 'listen' ? 5:0, big = e.startsWith('happy');
  const helm = 'M24 176C16 116 52 82 106 82S194 116 188 176C184 226 152 250 106 250S30 226 24 176Z';
  const face = 'M42 184C40 154 70 142 104 146C140 142 168 154 166 184C164 222 138 240 104 240S46 222 42 184Z';
  const sharp = [-1, 1].map(s => { const x = (v: number) => 104 + s*v;
  if (e.startsWith('happy')) return p(`M${x(16)} 194Q${x(32)} 170 ${x(50)} 190`, 'none', 7);
  if (e === 'blink') return p(`M${x(15)} 192Q${x(32)} 200 ${x(50)} 186`, 'none', 7);
  const lx = e === 'think' ? 4:0, ly = e === 'think' ? -4:0;
  return shade(`M${x(12)} 184L${x(54)} 170Q${x(58)} 204 ${x(36)} 206Q${x(16)} 206 ${x(12)} 184Z`, '#fff', el(x(32) + lx, 190 + ly, 11, 14, '#1f5fe0') + el(x(32) + lx, 196 + ly, 8, 7, '#7cc6ff') + el(x(32) + lx, 190 + ly, 5, 7, '#07102f') + el(x(32)-4 + lx, 184 + ly, 4, 4.5, '#fff'))
   +p(e === 'listen' ? `M${x(10)} 176Q${x(30)} 164 ${x(58)} 164` : e === 'think' && s>0?`M${x(8)} 172Q${x(30)} 158 ${x(58)} 160`:`M${x(8)} 183L${x(60)} 165`, 'none', 8)}).join('');
  const flame = big?'M120 96C150 70 142 42 120 8C158 18 178 38 180 62C192 48 194 30 186 14C226 48 236 88 216 118C228 118 234 110 238 100C238 156 204 186 168 194Z':'M124 98C150 74 144 48 126 22C160 30 176 48 178 68C190 56 192 42 186 26C222 56 230 92 212 120C224 120 230 112 234 104C232 156 200 184 166 192Z';
  return shade(flame, F, n('M140 110C166 88 168 74 160 52C184 72 190 92 184 112C196 112 202 106 206 100C206 140 184 160 160 168Z', FL) + n('M124 98C150 74 144 48 126 22C134 60 124 80 110 92Z', '#2f93e6'))
    + n('M206 60q6 -14 2 -26q12 10 8 24z', F)
  +`<g transform="translate(${e==='think'?6:0} 0) rotate(${tilt} 106 240)">`
    + shade('M42 150L4 66Q44 78 74 104Z', W, n('M4 66L42 150L52 132Z', WD)) + shade('M168 124L176 48Q150 66 138 96Z', W, n('M176 48L168 124L158 110Z', WD))
    + shade(helm, B, n('M140 78C186 100 184 200 142 252H200V78Z', BD) + n('M46 128Q62 100 92 94Q66 108 58 134Z', '#8db6ff'))
    + shade(face, S, n('M40 184C40 150 70 142 104 146C140 142 168 150 166 184V172C150 156 130 158 104 164C78 158 56 156 42 176Z', SD))
    + shade('M46 142C68 134 88 122 104 106C122 122 142 134 164 142C142 150 122 154 104 170C88 154 68 150 46 142Z', W, n('M104 106L168 142L104 172Z', WD)) + gem(104, 138, 1.2)
  +`<circle cx="184" cy="184" r="19" fill="${N}" stroke="${K}" stroke-width="4"/><circle cx="184" cy="184" r="8.5" fill="${G}"/>`
    + sharp + (big ? blush(104, 212, 50):'') + mouth(e, 104, 220, 1)
    + (e === 'listen' ? waves(212, 184):'') + (e === 'think' ? dots(62, 68):'') + '</g>';
}

/** Bánh bao. */
function bun(e: Face) {
  const tilt = e === 'think' ? -6:e === 'listen' ? 7:0, up = e.startsWith('happy');
  const skull = 'M34 126C30 70 68 44 120 40S210 70 206 126C202 168 168 184 120 184S38 168 34 126Z';
  const trunk = 'M84 176C66 206 66 246 90 254H150C174 246 174 206 156 176Z';
  const eyes = [-1, 1].map(s => { const x = 120 + s*36; return e === 'listen' ? el(x, 124, 6, 8, K) + el(x-2, 121, 2.2, 2.6, '#fff')
    : up ? p(`M${x-15} 128Q${x} 110 ${x+15} 128`, 'none', 5.5):e === 'blink' ? p(`M${x-14} 126H${x+14}`, 'none', 5):e === 'think' ? p(`M${x-14} ${124+s*3}Q${x} ${116+s*3} ${x+14} ${122+s*3}`, 'none', 5.5):p(`M${x-15} 127Q${x} 118 ${x+15} 126`, 'none', 5.5)}).join('');
  return shade('M148 188C176 180 196 194 214 186C208 208 188 212 170 208C160 206 152 200 146 194Z', B, n('M176 180L200 220H222V180Z', W))
    + p('M94 250V262Q94 270 103 270T112 262V250', W) + p('M128 250V262Q128 270 137 270T146 262V250', W)
    + shade(trunk, W, n('M140 176C160 200 154 244 136 256H180V176Z', WD))
    + (up ? p('M80 206Q56 198 50 180Q58 170 68 180L88 192', W) + p('M160 206Q184 198 190 180Q182 170 172 180L152 192', W)
    : e === 'think' ? p('M92 206Q88 226 102 224', "none") + p('M154 212Q136 212 134 198Q138 188 146 194', W):p('M90 204Q84 226 100 224') + p('M150 204Q156 226 140 224'))
    + shade('M82 178C104 196 136 196 158 178Q168 190 156 200C134 212 106 212 84 200Q72 190 82 178Z', B, n('M124 180H170V214H124Z', BD))
  +`<g transform="rotate(${tilt} 120 180)">`
    + shade('M50 88L18 30Q52 38 78 62Z', B, n('M18 30L50 88L60 76Z', BD)) + shade('M190 88L222 30Q188 38 162 62Z', B, n('M222 30L190 88L200 90Z', BD))
    + shade(skull, W, n('M160 40C206 70 196 160 142 186H214V40Z', WD))
    + shade('M42 96C54 58 84 42 120 40S186 58 198 96C170 84 142 86 120 106C98 86 70 84 42 96Z', B, n('M150 38C176 54 180 84 178 100H210V38Z', BD) + n('M66 72Q80 56 100 52Q82 62 76 78Z', '#8db6ff')) + gem(120, 72, 1.05)
    + eyes + blush(120, 144, 54, .5) + mouth(e, 120, 146, 1.05)
    + (e === 'listen' ? waves(214, 128):'') + (e === 'think' ? dots(213, 104):'') + '</g>';
}

const DRAW = { head, body, bun };
/** Dáng mà `float.ts` và `FloatService.kt` dùng, và nét mặt tương ứng. */
const FRAMES: Record<string, Face> = { idle: 'idle', blink: 'blink', listen: 'listen', think: 'think', talk: 'talk', talk2: 'idle', happy: 'happy', happy2: 'happy2' };
/** Ảnh lớn gấp 4 khung để vẫn nét trên màn hình mật độ cao. */
const SCALE = 4;

const svg = (look: keyof typeof DRAW, face: Face) => {
  const { width, height } = SHAPES[look];
  const view = look === 'head' ? '-6 4 252 252' : '-6 0 252 280';
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="${view}" width="${width * SCALE}" height="${height * SCALE}">${DRAW[look](face)}</svg>`;
};

const done = new Map<Look, Promise<Record<string, string>>>();

/** Ảnh PNG dạng base64 cho từng dáng. */
export function chibi(look: keyof typeof DRAW): Promise<Record<string, string>> {
  const kept = done.get(look);
  if (kept) return kept;
  const work = Promise.all(Object.entries(FRAMES).map(async ([name, face]) => {
    const image = new Image();
    image.src = `data:image/svg+xml,${encodeURIComponent(svg(look, face))}`;
    await image.decode();
    const canvas = document.createElement('canvas');
    canvas.width = image.width;
    canvas.height = image.height;
    canvas.getContext('2d')!.drawImage(image, 0, 0);
    return [name, canvas.toDataURL('image/png').split(',')[1]];
  })).then((all) => Object.fromEntries(all) as Record<string, string>);
  done.set(look, work);
  work.catch(() => done.delete(look));
  return work;
}
