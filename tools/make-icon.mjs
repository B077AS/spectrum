// Draws the app icon (a spectrum-colored folder) to assets/icon.png, with no dependencies.
// Then `npx tauri icon assets/icon.png` makes every size and the .ico from it.
import { deflateSync, crc32 } from 'node:zlib';
import { mkdirSync, writeFileSync } from 'node:fs';

const N = 1024;
const SS = 3; // samples per axis, for smooth edges

function hslToRgb(h, s, l) {
  h = ((h % 360) + 360) % 360 / 360;
  const q = l < 0.5 ? l * (1 + s) : l + s - l * s;
  const p = 2 * l - q;
  const f = (t) => {
    if (t < 0) t += 1;
    if (t > 1) t -= 1;
    if (t < 1 / 6) return p + (q - p) * 6 * t;
    if (t < 1 / 2) return q;
    if (t < 2 / 3) return p + (q - p) * (2 / 3 - t) * 6;
    return p;
  };
  return [f(h + 1 / 3), f(h), f(h - 1 / 3)].map((v) => Math.round(v * 255));
}

const inside = (x, y, x0, y0, x1, y1, r) => {
  if (x < x0 || x > x1 || y < y0 || y > y1) return false;
  const cx = Math.min(Math.max(x, x0 + r), x1 - r);
  const cy = Math.min(Math.max(y, y0 + r), y1 - r);
  return (x - cx) ** 2 + (y - cy) ** 2 <= r * r;
};

// The folder is drawn in a 64x52 box, scaled to fill 88% of the icon.
const scale = (N * 0.88) / 64;
const ox = (N - 64 * scale) / 2;
const oy = (N - 52 * scale) / 2;
const raw = Buffer.alloc(N * (N * 4 + 1));

for (let py = 0; py < N; py++) {
  const row = py * (N * 4 + 1);
  raw[row] = 0;
  for (let px = 0; px < N; px++) {
    let back = 0, front = 0;
    for (let sy = 0; sy < SS; sy++) {
      for (let sx = 0; sx < SS; sx++) {
        const x = (px + (sx + 0.5) / SS - ox) / scale;
        const y = (py + (sy + 0.5) / SS - oy) / scale;
        if (inside(x, y, 2, 16, 62, 50, 4)) front++;
        else if (inside(x, y, 4, 4, 60, 48, 4) || inside(x, y, 4, 2, 28, 12, 3)) back++;
      }
    }
    const total = back + front;
    const i = row + 1 + px * 4;
    if (!total) continue;
    // Hue runs red -> yellow -> green -> blue along the diagonal.
    const hue = 350 - 270 * Math.min(Math.max((px + py) / (2 * N), 0), 1) * 1.15;
    const cb = hslToRgb(hue, 0.78, 0.4);
    const cf = hslToRgb(hue, 0.85, 0.58);
    for (let c = 0; c < 3; c++) raw[i + c] = Math.round((cb[c] * back + cf[c] * front) / total);
    raw[i + 3] = Math.round((total * 255) / (SS * SS));
  }
}

function chunk(type, data) {
  const len = Buffer.alloc(4);
  len.writeUInt32BE(data.length);
  const body = Buffer.concat([Buffer.from(type), data]);
  const crc = Buffer.alloc(4);
  crc.writeUInt32BE(crc32(body) >>> 0);
  return Buffer.concat([len, body, crc]);
}
const ihdr = Buffer.alloc(13);
ihdr.writeUInt32BE(N, 0);
ihdr.writeUInt32BE(N, 4);
ihdr[8] = 8; // bit depth
ihdr[9] = 6; // RGBA
const png = Buffer.concat([
  Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
  chunk('IHDR', ihdr),
  chunk('IDAT', deflateSync(raw, { level: 9 })),
  chunk('IEND', Buffer.alloc(0)),
]);
mkdirSync('assets', { recursive: true });
writeFileSync('assets/icon.png', png);
console.log('assets/icon.png written (' + png.length + ' bytes)');
