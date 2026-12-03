// Chép web app (đã build wasm) sang một thư mục để host tĩnh, ví dụ vào trang cá nhân:
//   wasm-pack build crates/aula-web --target web --out-dir ../../web/pkg
//   node tools/build-site.mjs ../steamapikey/aula
// Chỉ chép những file trang cần chạy; xóa bản cũ trong thư mục đích trước.
// Các đường dẫn giữa các file được gắn `?v=<mã nội dung>`: host (Cloudflare) cho trình duyệt giữ file 4 giờ,
// nếu không thì người đã mở trang có thể chạy main.js mới với pkg cũ (lỗi import) cho tới khi hết hạn.
import { createHash } from "node:crypto";
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const out = process.argv[2];
if (!out) {
  console.error("Cách dùng: node tools/build-site.mjs <thư mục đích>");
  process.exit(1);
}
const web = join(root, "web");
const files = [
  "index.html", "main.js", "hid.js", "board.js", "style.css",
  "pkg/aula_web.js", "pkg/aula_web_bg.wasm",
];
for (const f of files) {
  if (!existsSync(join(web, f))) {
    console.error(`Thiếu web/${f}. Hãy build wasm trước (wasm-pack build …).`);
    process.exit(1);
  }
}
const hash = createHash("sha256");
for (const f of files) hash.update(readFileSync(join(web, f)));
const v = hash.digest("hex").slice(0, 10);

// [file, chuỗi gốc, chuỗi thay]; thiếu chuỗi gốc thì dừng, để không lặng lẽ bỏ sót
const stamp = [
  ["index.html", 'href="style.css"', `href="style.css?v=${v}"`],
  ["index.html", 'src="main.js"', `src="main.js?v=${v}"`],
  ["main.js", '"./pkg/aula_web.js"', `"./pkg/aula_web.js?v=${v}"`],
  ["main.js", '"./hid.js"', `"./hid.js?v=${v}"`],
  ["main.js", '"./board.js"', `"./board.js?v=${v}"`],
  ["pkg/aula_web.js", "'aula_web_bg.wasm'", `'aula_web_bg.wasm?v=${v}'`],
];

const dest = resolve(out);
rmSync(dest, { recursive: true, force: true });
for (const f of files) {
  let data = readFileSync(join(web, f));
  for (const [file, from, to] of stamp.filter(([file]) => file === f)) {
    const text = data.toString("utf8");
    if (!text.includes(from)) {
      console.error(`Không thấy ${from} trong web/${file}: cập nhật danh sách stamp trong build-site.mjs.`);
      process.exit(1);
    }
    data = Buffer.from(text.replaceAll(from, to), "utf8");
  }
  mkdirSync(dirname(join(dest, f)), { recursive: true });
  writeFileSync(join(dest, f), data);
}
console.log(`Đã chép ${files.length} file vào ${dest} (phiên bản ${v})`);
