use aula_core::{
    animation_from_gif, MapMode,
    build_packets, builtin_presets, f108_layout, frames_from_gif, parse_hex_bytes, perkey_packets,
    resolve, screen_commands, screen_payload, Fit, LightingConfig, Preset, Protocol, Rgb, Transport,
    CHUNK_ACK, CHUNK_LEN,
};
use clap::{Parser, Subcommand};
use hidapi::{DeviceInfo, HidApi, HidDevice};
use std::collections::HashMap;
use std::error::Error;
use std::io::Write;
use std::path::PathBuf;
use std::time::Duration;

/// F108Pro (USB): kênh lệnh và kênh dữ liệu màn hình.
const VID: u16 = 0x0C45;
const PID: u16 = 0x800A;
const CMD_USAGE_PAGE: u16 = 0xFF13;
const SCREEN_USAGE_PAGE: u16 = 0xFF68;

type Res<T = ()> = Result<T, Box<dyn Error>>;

#[derive(Parser)]
#[command(name = "aula", about = "Điều khiển đèn bàn phím AULA F108", version)]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Liệt kê thiết bị HID. Mặc định chỉ hiện interface vendor-defined (usage page >= 0xFF00),
    /// đó là nơi bàn phím RGB thường nhận lệnh đèn.
    List {
        /// Hiện tất cả interface HID
        #[arg(long)]
        all: bool,
    },
    /// Gửi một gói hex thô để thử nghiệm (byte đầu tiên KHÔNG phải report ID; dùng --report-id).
    Raw {
        #[command(flatten)]
        target: Target,
        #[arg(long, default_value_t = 0)]
        report_id: u8,
        /// Gửi dạng Output report thay vì Feature report
        #[arg(long)]
        output: bool,
        /// Ví dụ: "08 01 04 ff 00 00"
        hex: String,
    },
    /// Đọc Feature report (để xem trạng thái/phản hồi của bàn phím)
    GetFeature {
        #[command(flatten)]
        target: Target,
        #[arg(long, default_value_t = 0)]
        report_id: u8,
        #[arg(long, default_value_t = 64)]
        len: usize,
    },
    /// Đọc HID report descriptor (chỉ đọc) và liệt kê các report: ID, loại, độ dài
    Descriptor {
        #[command(flatten)]
        target: Target,
    },
    /// Liệt kê thư viện mẫu đèn có sẵn, theo nhóm
    Presets,
    /// Tô màu từng phím theo một mẫu (tên mẫu có sẵn hoặc đường dẫn file JSON)
    Perkey {
        /// Ví dụ: "WASD Gaming" hoặc presets/lap-trinh.json
        preset: String,
        /// Chỉ in kết quả ánh xạ, không gửi
        #[arg(long)]
        dry_run: bool,
        /// Gửi lặp lại liên tục trong N giây (như phần mềm gốc); 0 = gửi một lần
        #[arg(long, default_value_t = 0)]
        hold: u64,
    },
    /// Phát hoạt ảnh đèn từng phím từ GIF (ví dụ GIF xem trước hiệu ứng của bàn phím khác).
    /// Video thì dùng web app (trình duyệt giải mã video).
    Anim {
        gif: PathBuf,
        /// auto | keys (tìm ô phím trong ảnh) | stretch (kéo giãn cả ảnh)
        #[arg(long, default_value = "auto")]
        map: MapMode,
        /// Phát trong N giây (lặp lại hoạt ảnh)
        #[arg(long, default_value_t = 60)]
        hold: u64,
        /// Chỉ in kết quả ánh xạ, không gửi
        #[arg(long)]
        dry_run: bool,
    },
    /// Tải GIF lên màn hình 240×135 của bàn phím (tối đa 141 khung)
    Screen {
        gif: PathBuf,
        /// cover (phủ kín, cắt bớt) | contain (giữ trọn, viền đen) | stretch (kéo giãn)
        #[arg(long, default_value = "cover")]
        fit: Fit,
        /// Byte "slot" của lệnh tải lên (phần mềm gốc dùng 1 và 2)
        #[arg(long, default_value_t = 1)]
        slot: u8,
        /// Chỉ chuẩn bị dữ liệu, không gửi
        #[arg(long)]
        dry_run: bool,
    },
    /// Áp dụng hiệu ứng đèn dựa theo file giao thức JSON
    Apply {
        #[arg(long, default_value = "protocol/aula-f108.json")]
        protocol: PathBuf,
        /// Tên hiệu ứng trong mục "effects" của file giao thức, ví dụ:
        /// static, breathing, spectrum, rolling, ripples, flowing, off
        #[arg(long, default_value = "static")]
        effect: String,
        /// Chế độ nhiều màu thay vì một màu
        #[arg(long)]
        colorful: bool,
        #[arg(long, default_value = "#ffffff")]
        color: Rgb,
        /// 0..=5 (theo brightness_max của phần mềm gốc)
        #[arg(long, default_value_t = 5, value_parser = clap::value_parser!(u8).range(0..=5))]
        brightness: u8,
        /// 0..=5 (theo speed_max của phần mềm gốc)
        #[arg(long, default_value_t = 3, value_parser = clap::value_parser!(u8).range(0..=5))]
        speed: u8,
        #[arg(long, default_value_t = 0)]
        direction: u8,
        /// Chỉ in gói ra màn hình, không gửi
        #[arg(long)]
        dry_run: bool,
    },
}

#[derive(clap::Args, Clone)]
struct Target {
    /// Vendor ID, ví dụ 0x258A
    #[arg(long, value_parser = parse_u16)]
    vid: u16,
    /// Product ID
    #[arg(long, value_parser = parse_u16)]
    pid: u16,
    /// Usage page của interface cần mở (ví dụ 0xFF00)
    #[arg(long, value_parser = parse_u16)]
    usage_page: Option<u16>,
    #[arg(long)]
    interface: Option<i32>,
}

fn parse_u16(s: &str) -> Result<u16, String> {
    let r = match s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        Some(h) => u16::from_str_radix(h, 16),
        None => s.parse(),
    };
    r.map_err(|e| format!("'{s}': {e}"))
}

fn main() {
    if let Err(e) = run(Cli::parse()) {
        eprintln!("Lỗi: {e}");
        std::process::exit(1);
    }
}

fn run(cli: Cli) -> Res {
    match cli.cmd {
        Cmd::List { all } => list(all),
        Cmd::Raw { target, report_id, output, hex } => {
            let data = parse_hex_bytes(&hex)?;
            let dev = open(&HidApi::new()?, &target)?;
            let t = if output { Transport::Output } else { Transport::Feature };
            send(&dev, t, report_id, &data)?;
            println!("Đã gửi {} byte.", data.len());
            Ok(())
        }
        Cmd::GetFeature { target, report_id, len } => {
            let dev = open(&HidApi::new()?, &target)?;
            let mut buf = vec![0u8; len + 1];
            buf[0] = report_id;
            let n = dev.get_feature_report(&mut buf)?;
            println!("{}", hex(&buf[..n]));
            Ok(())
        }
        Cmd::Descriptor { target } => {
            let dev = open(&HidApi::new()?, &target)?;
            let mut buf = vec![0u8; 4096];
            let n = dev.get_report_descriptor(&mut buf)?;
            println!("Descriptor ({n} byte): {}", hex(&buf[..n]));
            for line in summarize_descriptor(&buf[..n]) {
                println!("  {line}");
            }
            Ok(())
        }
        Cmd::Presets => {
            let mut all = builtin_presets();
            all.sort_by(|a, b| (&a.category, &a.name).cmp(&(&b.category, &b.name)));
            let mut last = String::new();
            for p in all {
                if p.category != last {
                    println!("\n[{}]", p.category);
                    last = p.category.clone();
                }
                println!("  {:<38} {}", p.name, p.description);
            }
            Ok(())
        }
        Cmd::Perkey { preset, dry_run, hold } => {
            let p = load_preset(&preset)?;
            let r = resolve(&p);
            println!("Mẫu: {} (nguồn: {})", p.name, p.source);
            println!("Khớp {} tên phím", r.matched.len());
            if !r.unknown.is_empty() {
                println!("Không có trên F108Pro: {}", r.unknown.join(", "));
            }
            let layout = f108_layout();
            let colors: HashMap<u8, Rgb> =
                layout.iter().zip(&r.colors).map(|(k, c)| (k.led, *c)).collect();
            if dry_run {
                return Ok(());
            }
            let (ok, failed) = stream_perkey(hold, |_| &colors)?;
            println!("Đã gửi màu cho {} phím ({ok} lượt thành công, {failed} lượt lỗi).", layout.len());
            Ok(())
        }
        Cmd::Anim { gif, map, hold, dry_run } => {
            let a = animation_from_gif(&std::fs::read(&gif)?, map)?;
            let total: u32 = a.frames.iter().map(|f| f.delay_ms.max(1)).sum();
            println!(
                "{} khung (GIF có {}), dài {:.1} s, {}",
                a.frames.len(),
                a.source_frames,
                total as f32 / 1000.0,
                if a.mode == MapMode::Keys {
                    format!("ghép theo {} ô phím tìm thấy", a.source_keys)
                } else {
                    "kéo giãn cả ảnh".into()
                }
            );
            if dry_run {
                return Ok(());
            }
            let layout = f108_layout();
            let frames: Vec<HashMap<u8, Rgb>> = a
                .frames
                .iter()
                .map(|f| layout.iter().zip(&f.colors).map(|(k, c)| (k.led, *c)).collect())
                .collect();
            let ends: Vec<u32> = a.frames.iter().scan(0, |t, f| { *t += f.delay_ms.max(1); Some(*t) }).collect();
            let (ok, failed) = stream_perkey(hold, |elapsed| {
                let t = (elapsed.as_millis() % total as u128) as u32;
                &frames[ends.iter().position(|&e| e > t).unwrap_or(0)]
            })?;
            println!("Đã phát hoạt ảnh ({ok} lượt thành công, {failed} lượt lỗi).");
            Ok(())
        }
        Cmd::Screen { gif, fit, slot, dry_run } => {
            let frames = frames_from_gif(&std::fs::read(&gif)?, fit)?;
            let total: u32 = frames.iter().map(|f| f.delay_ms).sum();
            let payload = screen_payload(&frames)?;
            let chunks = payload.len() / CHUNK_LEN;
            println!("{} khung, tổng {:.1} s, {} khối 4 KB", frames.len(), total as f32 / 1000.0, chunks);
            if dry_run {
                return Ok(());
            }
            let api = HidApi::new()?;
            let cmd = open(&api, &f108_target(CMD_USAGE_PAGE))?;
            let data = open(&api, &f108_target(SCREEN_USAGE_PAGE))?;
            // Như phần mềm gốc: sau mỗi lệnh đọc lại Feature report (bắt tay với firmware).
            let mut reply = [0u8; 65];
            for c in screen_commands(payload.len(), slot) {
                send(&cmd, Transport::Feature, 0, &c)?;
                std::thread::sleep(Duration::from_millis(35));
                reply[0] = 0;
                cmd.get_feature_report(&mut reply)?;
            }
            let mut ack = [0u8; 65];
            for (i, chunk) in payload.chunks(CHUNK_LEN).enumerate() {
                send(&data, Transport::Output, 0, chunk)?;
                let n = data.read_timeout(&mut ack, 5000)?;
                // hidapi có thể giữ hoặc bỏ byte report ID 0 ở đầu
                let got = &ack[..n];
                if !(got.starts_with(&CHUNK_ACK) || got.get(1..4) == Some(&CHUNK_ACK[..])) {
                    return Err(format!("khối {}: bàn phím không xác nhận ({})", i + 1, hex(got)).into());
                }
                print!("\rĐang tải: {}/{} ({}%)", i + 1, chunks, (i + 1) * 100 / chunks);
                std::io::stdout().flush()?;
            }
            println!("\nXong.");
            Ok(())
        }
        Cmd::Apply { protocol, effect, colorful, color, brightness, speed, direction, dry_run } => {
            let proto = Protocol::from_json(&std::fs::read_to_string(&protocol)?)?;
            let cfg = LightingConfig { effect, color, brightness, speed, direction, colorful };
            let packets = build_packets(&proto, &cfg)?;
            for p in &packets {
                println!("[{:02x}] {}", proto.report_id, hex(p));
            }
            if dry_run {
                return Ok(());
            }
            if !proto.verified {
                return Err("file giao thức chưa được xác minh (\"verified\": false). Đối chiếu gói ở trên \
                    với gói sniff được rồi mới đặt \"verified\": true. Xem docs/SNIFFING.md."
                    .into());
            }
            let (Some(vid), Some(pid)) = (proto.vendor_id, proto.product_id) else {
                return Err("file giao thức chưa có vendor_id / product_id. Chạy `aula list` để tìm.".into());
            };
            let target = Target { vid, pid, usage_page: proto.usage_page, interface: proto.interface };
            let dev = open(&HidApi::new()?, &target)?;
            for p in &packets {
                send(&dev, proto.transport, proto.report_id, p)?;
                std::thread::sleep(std::time::Duration::from_millis(proto.delay_ms));
            }
            println!("Đã gửi {} gói tới {}.", packets.len(), proto.name);
            Ok(())
        }
    }
}

/// Gửi màu từng phím liên tục trong `hold` giây (0 = một lần), như phần mềm gốc (~20 lần/giây).
/// `colors_at(thời gian đã chạy)` cho màu của lượt gửi đó. Trả về (lượt thành công, lượt lỗi).
fn stream_perkey<'a>(hold: u64, mut colors_at: impl FnMut(Duration) -> &'a HashMap<u8, Rgb>) -> Res<(u32, u32)> {
    let dev = open(&HidApi::new()?, &f108_target(CMD_USAGE_PAGE))?;
    // Như phần mềm gốc: `04 02` + đọc lại, header `04 20` + đọc lại, rồi 8 gói dữ liệu.
    let mut reply = [0u8; 65];
    let mut handshake = |pk: &[u8]| -> Res {
        send(&dev, Transport::Feature, 0, pk)?;
        std::thread::sleep(Duration::from_millis(5));
        reply[0] = 0;
        dev.get_feature_report(&mut reply)?;
        Ok(())
    };
    let mut ping = vec![0u8; 64];
    ping[..2].copy_from_slice(&[0x04, 0x02]);
    let t0 = std::time::Instant::now();
    let until = t0 + Duration::from_secs(hold);
    let (mut ok, mut failed) = (0u32, 0u32);
    loop {
        let packets = perkey_packets(colors_at(t0.elapsed()));
        let mut frame = || -> Res {
            handshake(&ping)?;
            handshake(&packets[0])?;
            for pk in &packets[1..] {
                send(&dev, Transport::Feature, 0, pk)?;
                std::thread::sleep(Duration::from_millis(3));
            }
            Ok(())
        };
        match frame() {
            Ok(()) => ok += 1,
            // lần gửi một lần thì báo lỗi luôn; khi gửi liên tục thì bỏ qua lượt hỏng
            Err(e) if hold == 0 => return Err(e),
            Err(e) => {
                failed += 1;
                eprintln!("lượt {} lỗi: {e}", ok + failed);
            }
        }
        if std::time::Instant::now() >= until {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    Ok((ok, failed))
}

fn list(all: bool) -> Res {
    let api = HidApi::new()?;
    let mut n = 0;
    for d in api.device_list() {
        if !all && d.usage_page() < 0xFF00 {
            continue;
        }
        n += 1;
        println!(
            "VID 0x{:04X}  PID 0x{:04X}  usage_page 0x{:04X}  usage 0x{:04X}  if {:>2}  {} {}",
            d.vendor_id(),
            d.product_id(),
            d.usage_page(),
            d.usage(),
            d.interface_number(),
            d.manufacturer_string().unwrap_or("?"),
            d.product_string().unwrap_or("?"),
        );
    }
    if n == 0 {
        println!("Không thấy interface nào. Thử `aula list --all`.");
    }
    Ok(())
}

fn f108_target(usage_page: u16) -> Target {
    Target { vid: VID, pid: PID, usage_page: Some(usage_page), interface: None }
}

/// Tên mẫu có sẵn (không phân biệt hoa thường) hoặc đường dẫn file JSON.
fn load_preset(s: &str) -> Res<Preset> {
    let all = builtin_presets();
    if let Some(p) = all.iter().find(|p| p.name.eq_ignore_ascii_case(s)) {
        return Ok(p.clone());
    }
    if std::path::Path::new(s).exists() {
        return Ok(Preset::from_json(&std::fs::read_to_string(s)?)?);
    }
    Err(format!("không có mẫu '{s}'. Chạy `aula presets` để xem danh sách.").into())
}

fn matches(d: &DeviceInfo, t: &Target) -> bool {
    d.vendor_id() == t.vid
        && d.product_id() == t.pid
        && t.usage_page.map_or(true, |u| d.usage_page() == u)
        && t.interface.map_or(true, |i| d.interface_number() == i)
}

fn open(api: &HidApi, t: &Target) -> Res<HidDevice> {
    let info = api
        .device_list()
        .find(|d| matches(d, t))
        .ok_or_else(|| format!("không tìm thấy thiết bị VID 0x{:04X} PID 0x{:04X} phù hợp", t.vid, t.pid))?;
    Ok(info.open_device(api)?)
}

/// hidapi yêu cầu byte đầu tiên là report ID (0 nếu không dùng).
fn send(dev: &HidDevice, t: Transport, report_id: u8, data: &[u8]) -> Res {
    let mut buf = Vec::with_capacity(data.len() + 1);
    buf.push(report_id);
    buf.extend_from_slice(data);
    match t {
        Transport::Feature => dev.send_feature_report(&buf)?,
        Transport::Output => {
            dev.write(&buf)?;
        }
    }
    Ok(())
}

/// Duyệt descriptor, cộng dồn số bit cho từng (loại report, report ID).
fn summarize_descriptor(d: &[u8]) -> Vec<String> {
    use std::collections::BTreeMap;
    let (mut id, mut size, mut count, mut page) = (0u8, 0u32, 0u32, 0u32);
    let mut bits: BTreeMap<(&str, u8), (u32, u32)> = BTreeMap::new(); // -> (bit, usage page)
    let mut i = 0;
    while i < d.len() {
        let prefix = d[i];
        let len = match prefix & 0x03 { 3 => 4, n => n as usize };
        let data = d.get(i + 1..i + 1 + len).unwrap_or(&[]);
        let val = data.iter().rev().fold(0u32, |a, b| (a << 8) | *b as u32);
        match prefix & 0xFC {
            0x04 => page = val,
            0x84 => id = val as u8,
            0x74 => size = val,
            0x94 => count = val,
            0x80 | 0x90 | 0xB0 => {
                let kind = match prefix & 0xFC { 0x80 => "Input", 0x90 => "Output", _ => "Feature" };
                let e = bits.entry((kind, id)).or_insert((0, page));
                e.0 += size * count;
            }
            _ => {}
        }
        i += 1 + len;
    }
    bits.into_iter()
        .map(|((kind, id), (b, page))| {
            format!("{kind:<7} report_id 0x{id:02X}: {} byte dữ liệu (usage page 0x{page:04X})", b.div_ceil(8))
        })
        .collect()
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect::<Vec<_>>().join(" ")
}
