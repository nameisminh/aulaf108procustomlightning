// Kết nối WebHID tới AULA F108Pro: interface 3 (0xFF13, lệnh) và interface 2 (0xFF68, dữ liệu màn hình).
const VID = 0x0c45, PID = 0x800a;
const CMD_PAGE = 0xff13, SCREEN_PAGE = 0xff68;
const ACK = [0x01, 0x5a, 0x02];

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const hasPage = (d, page) => d.collections.some((c) => c.usagePage === page);

export class Keyboard {
  cmd = null;
  screen = null;
  busy = Promise.resolve();

  get connected() {
    return !!this.cmd;
  }

  /** Dùng thiết bị đã cấp quyền từ trước (không cần hỏi lại). */
  async reconnect() {
    if (!("hid" in navigator)) return false;
    return this.#use(await navigator.hid.getDevices());
  }

  async connect() {
    if (!("hid" in navigator)) throw new Error("Trình duyệt không hỗ trợ WebHID. Dùng Chrome hoặc Edge.");
    const filters = [CMD_PAGE, SCREEN_PAGE].map((usagePage) => ({ vendorId: VID, productId: PID, usagePage }));
    const picked = await navigator.hid.requestDevice({ filters });
    // Chrome có thể chỉ trả interface được chọn; gộp với các interface đã có quyền.
    const all = [...picked, ...(await navigator.hid.getDevices())];
    if (!(await this.#use(all))) throw new Error("Không tìm thấy interface lệnh (0xFF13) của F108Pro.");
  }

  async #use(devices) {
    const f108 = devices.filter((d) => d.vendorId === VID && d.productId === PID);
    this.cmd = f108.find((d) => hasPage(d, CMD_PAGE)) ?? null;
    this.screen = f108.find((d) => hasPage(d, SCREEN_PAGE)) ?? null;
    for (const d of [this.cmd, this.screen]) if (d && !d.opened) await d.open();
    return !!this.cmd;
  }

  get name() {
    return this.cmd?.productName ?? "";
  }

  /** Chạy tuần tự để các lệnh không chen nhau. */
  #queue(fn) {
    const run = this.busy.then(fn, fn);
    this.busy = run.catch(() => {});
    return run;
  }

  #need(dev, what) {
    if (!dev) throw new Error(`Chưa kết nối ${what}. Bấm "Kết nối bàn phím".`);
    return dev;
  }

  /** Gửi các Feature report (64 byte, report ID 0). */
  sendFeatures(packets, delayMs = 35) {
    return this.#queue(async () => {
      const dev = this.#need(this.cmd, "bàn phím");
      for (const p of packets) {
        await dev.sendFeatureReport(0, p);
        if (delayMs) await sleep(delayMs);
      }
    });
  }

  /** Màu từng phím: `04 02` + đọc lại, header `04 20` + đọc lại, rồi 8 gói dữ liệu (như phần mềm gốc). */
  sendPerkey(packets) {
    return this.#queue(async () => {
      const dev = this.#need(this.cmd, "bàn phím");
      const ping = new Uint8Array(64);
      ping.set([0x04, 0x02]);
      for (const p of [ping, packets[0]]) {
        await dev.sendFeatureReport(0, p);
        await sleep(5);
        await dev.receiveFeatureReport(0);
      }
      for (const p of packets.slice(1)) {
        await dev.sendFeatureReport(0, p);
        await sleep(2);
      }
    });
  }

  /** Tải dữ liệu màn hình: lệnh bắt tay trên 0xFF13, rồi từng khối 4096 byte trên 0xFF68 chờ xác nhận. */
  uploadScreen(commands, payload, onProgress) {
    return this.#queue(async () => {
      const cmd = this.#need(this.cmd, "bàn phím");
      const scr = this.#need(this.screen, "interface màn hình (0xFF68) – hãy kết nối lại và cho phép cả hai mục");
      for (const c of commands) {
        await cmd.sendFeatureReport(0, c);
        await sleep(35);
        await cmd.receiveFeatureReport(0); // bắt tay như phần mềm gốc
      }
      const total = payload.length / 4096;
      for (let i = 0; i < total; i++) {
        const ack = waitAck(scr, 5000);
        await scr.sendReport(0, payload.subarray(i * 4096, (i + 1) * 4096));
        await ack;
        onProgress?.(i + 1, total);
      }
    });
  }
}

function waitAck(dev, timeout) {
  return new Promise((resolve, reject) => {
    const t = setTimeout(() => {
      dev.removeEventListener("inputreport", on);
      reject(new Error("Bàn phím không xác nhận khối dữ liệu (hết thời gian chờ)."));
    }, timeout);
    function on(e) {
      const b = new Uint8Array(e.data.buffer, e.data.byteOffset, e.data.byteLength);
      if (ACK.every((v, i) => b[i] === v)) {
        clearTimeout(t);
        dev.removeEventListener("inputreport", on);
        resolve();
      }
    }
    dev.addEventListener("inputreport", on);
  });
}
