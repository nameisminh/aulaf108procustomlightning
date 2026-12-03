use aula_core::{build_packets, parse_hex_bytes, LightingConfig, Protocol, Rgb, Transport};
use clap::{Parser, Subcommand};
use hidapi::{DeviceInfo, HidApi, HidDevice};
use std::error::Error;
use std::path::PathBuf;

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
