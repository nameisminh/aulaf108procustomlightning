// Tạo GIF thử nghiệm 240x135, 4 khung có nội dung biết trước, để giải mã định dạng ảnh của màn hình F108Pro.
//   khung 1: đỏ   khung 2: xanh lá   khung 3: xanh dương
//   khung 4: nền đen, ô trắng 16x8 ở góc trên-trái (để biết chiều quét)
// Chạy: node tools/make-test-gif.mjs out.gif
import { writeFileSync } from "node:fs";

// Tham số thứ 2 (tùy chọn): danh sách màu, ví dụ "ffff00,00ffff,ff00ff" → mỗi màu một khung (tối đa 7).
const W = 240, H = 135;
let palette = [[0, 0, 0], [255, 0, 0], [0, 255, 0], [0, 0, 255], [255, 255, 255], [0, 0, 0], [0, 0, 0], [0, 0, 0]];
let frames = [
  () => 1,
  () => 2,
  () => 3,
  (x, y) => (x < 16 && y < 8 ? 4 : 0),
];
if (process.argv[3]) {
  const cols = process.argv[3].split(",").slice(0, 7).map((h) => [0, 2, 4].map((i) => parseInt(h.slice(i, i + 2), 16)));
  palette = [[0, 0, 0], ...cols];
  while (palette.length < 8) palette.push([0, 0, 0]);
  frames = cols.map((_, i) => () => i + 1);
}

const bytes = [];
const push = (...b) => bytes.push(...b);
const u16 = (n) => push(n & 0xff, n >> 8);

push(..."GIF89a".split("").map((c) => c.charCodeAt(0)));
u16(W); u16(H);
push(0xf2, 0, 0); // global color table, 8 màu
for (const c of palette) push(...c);
// lặp vô hạn
push(0x21, 0xff, 0x0b, ..."NETSCAPE2.0".split("").map((c) => c.charCodeAt(0)), 3, 1, 0, 0, 0);

// LZW "không nén": phát mã literal 4 bit, chèn mã clear thường xuyên để độ rộng mã không tăng.
function lzw(pixels) {
  const CLEAR = 8, EOI = 9;
  const codes = [CLEAR];
  let n = 0;
  for (const p of pixels) {
    codes.push(p);
    if (++n === 5) { codes.push(CLEAR); n = 0; }
  }
  codes.push(EOI);
  const out = [];
  let acc = 0, bits = 0;
  for (const c of codes) {
    acc |= c << bits; bits += 4;
    while (bits >= 8) { out.push(acc & 0xff); acc >>= 8; bits -= 8; }
  }
  if (bits) out.push(acc & 0xff);
  return out;
}

for (const f of frames) {
  push(0x21, 0xf9, 4, 0x00); u16(50); push(0, 0); // trễ 0,5 s
  push(0x2c); u16(0); u16(0); u16(W); u16(H); push(0);
  const px = [];
  for (let y = 0; y < H; y++) for (let x = 0; x < W; x++) px.push(f(x, y));
  push(3); // LZW min code size
  const data = lzw(px);
  for (let i = 0; i < data.length; i += 255) {
    const chunk = data.slice(i, i + 255);
    push(chunk.length, ...chunk);
  }
  push(0);
}
push(0x3b);
writeFileSync(process.argv[2] ?? "test.gif", Buffer.from(bytes));
console.log(`đã ghi ${bytes.length} byte`);
