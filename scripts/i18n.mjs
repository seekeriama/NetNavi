// Kiểm tra bản dịch: mọi câu tiếng Việt trong index.html và mọi lỗi tới tay người dùng đều có bản tiếng Anh.
// Chạy: node scripts/i18n.mjs
import { readFileSync } from 'node:fs';
import { explain, t, setInterface } from '../src/i18n.ts';

const VI = /[àáảãạăằắẳẵặâầấẩẫậèéẻẽẹêềếểễệìíỉĩịòóỏõọôồốổỗộơờớởỡợùúủũụưừứửữựỳýỷỹỵđ]/i;
const read = (path) => readFileSync(new URL(`../${path}`, import.meta.url), 'utf8');
globalThis.document = { body: null, documentElement: {}, createTreeWalker: () => ({ nextNode: () => null }), querySelectorAll: () => [] };
globalThis.NodeFilter = { SHOW_TEXT: 4 };
setInterface('en');
const missing = [];

const html = read('index.html');
const texts = [...html.matchAll(/>([^<>]+)</g), ...html.matchAll(/(?:aria-label|placeholder)="([^"]+)"/g)].map((m) => m[1].trim());
for (const text of new Set(texts)) {
  if (!VI.test(text) || text === 'Tiếng Việt') continue; // tên ngôn ngữ để nguyên
  try { if (!t(text)) throw 0; } catch { missing.push(`index.html: ${text}`); }
}

// Câu chỉ gửi cho model hoặc ghi ra nhật ký thì không cần dịch.
const INNER = [/^LỖI/, /^không khởi động được/, /^Đợi model/, /^Không có kỹ năng/, /^Thiếu '/];
const RUST = ['lib', 'agent', 'chat', 'keys', 'local_server', 'floating', 'phone', 'wake', 'speech', 'store', 'tray'];
const KOTLIN = ['FloatPlugin', 'KeysPlugin', 'PocketPlugin'];
const sources = [
  ...RUST.map((n) => [`src-tauri/src/${n}.rs`, /(?:Err\(|ok_or(?:_else)?\(|map_err\(|reject\(|offline|OFFLINE|error:|CallError|ApiErrorKind|_ =>|\d{3} =>|other =>|PermissionDenied|return Err|format!\("(?:Máy chủ|Model local)|Cuộc trò chuyện dài|unwrap_or\()/]),
  ...KOTLIN.map((n) => [`src-tauri/gen/android/app/src/main/java/vn/personal/netnavi/${n}.kt`, /reject\(|problem = |check(?:NotNull)?\(/]),
];
let count = 0;
for (const [path, wanted] of sources) {
  const body = read(path).split('#[cfg(test)]')[0];
  for (const line of body.split('\n')) {
    if (/^\s*(\/\/|\*)|eprintln!|starts_with\(/.test(line) || !wanted.test(line)) continue;
    for (const [, raw] of line.matchAll(/"((?:[^"\\]|\\.)*)"/g)) {
      if (!VI.test(raw) || INNER.some((r) => r.test(raw)) || path.endsWith('tray.rs') && !raw.startsWith('Không')) continue;
      count++;
      const sample = raw.replace(/^error:/, '').replace(/\$?\{[^}]*\}+/g, 'x1');
      if (VI.test(explain(sample, 'en'))) missing.push(`${path}: ${raw}`);
    }
  }
}
for (const [, , raw] of (read('src/api.ts') + read('src/vrm.ts') + read('src/main.ts')).matchAll(/throw (new Error\()?'([^']+)'/g)) {
  count++;
  if (VI.test(explain(raw, 'en'))) missing.push(`src: ${raw}`);
}
console.log(missing.length ? `THIẾU ${missing.length}:\n${missing.join('\n')}` : `Đủ: ${new Set(texts).size} chữ trong HTML, ${count} lỗi.`);
process.exitCode = missing.length ? 1 : 0;
