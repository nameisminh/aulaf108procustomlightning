// Chép web app (đã build wasm) sang một thư mục để host tĩnh, ví dụ vào trang cá nhân:
//   wasm-pack build crates/aula-web --target web --out-dir ../../web/pkg
//   node tools/build-site.mjs ../steamapikey/aula
// Chỉ chép những file trang cần chạy; xóa bản cũ trong thư mục đích trước.
import { cpSync, existsSync, mkdirSync, rmSync } from "node:fs";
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
const dest = resolve(out);
rmSync(dest, { recursive: true, force: true });
for (const f of files) {
  mkdirSync(dirname(join(dest, f)), { recursive: true });
  cpSync(join(web, f), join(dest, f));
}
console.log(`Đã chép ${files.length} file vào ${dest}`);
