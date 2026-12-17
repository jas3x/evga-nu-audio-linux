use crate::pipewire;
use rusb::UsbContext;
use serde::Serialize;
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

#[derive(Clone, Debug, Default, Serialize)]
pub struct DeviceInfo {
    pub found: bool,
    pub product: String,
    pub manufacturer: String,
    pub serial: String,
    pub vid: u16,
    pub pid: u16,
    pub usb_path: String,
    pub formats: Vec<String>,
    pub sample_rates: Vec<i32>,
    pub raw_sink: String,
    pub raw_source: String,
    pub subtitle: String,
}

fn read_trim(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_default().trim().to_string()
}

fn configured_ids() -> (u16, u16) {
    let vid = std::env::var("NU_AUDIO_VID")
        .ok()
        .and_then(|s| u16::from_str_radix(s.trim().trim_start_matches("0x"), 16).ok())
        .unwrap_or(0x3842);
    let pid = std::env::var("NU_AUDIO_PID")
        .ok()
        .and_then(|s| u16::from_str_radix(s.trim().trim_start_matches("0x"), 16).ok())
        .unwrap_or(0x3100);
    (vid, pid)
}

/// Read USB identity from sysfs, then enrich with ALSA stream formats/rates
/// and PipeWire node names. Nothing about a specific board revision is assumed.
pub fn detect() -> DeviceInfo {
    let (vid, pid) = configured_ids();
    let mut info = DeviceInfo { vid, pid, ..Default::default() };
    if let Ok(entries) = fs::read_dir("/sys/bus/usb/devices") {
        for entry in entries.flatten() {
            let path = entry.path();
            let v = read_trim(&path.join("idVendor"));
            let p = read_trim(&path.join("idProduct"));
            let v_ok = u16::from_str_radix(&v, 16).map(|x| x == vid).unwrap_or(false);
            let p_ok = u16::from_str_radix(&p, 16).map(|x| x == pid).unwrap_or(false);
            if v_ok && p_ok {
                info.found = true;
                info.product = read_trim(&path.join("product"));
                info.manufacturer = read_trim(&path.join("manufacturer"));
                info.serial = read_trim(&path.join("serial"));
                info.usb_path = path.to_string_lossy().to_string();
                break;
            }
        }
    }
    if !info.found {
        // Fallback to libusb string descriptors when sysfs is unavailable.
        if let Ok(ctx) = rusb::Context::new() {
            if let Ok(devices) = ctx.devices() {
                for dev in devices.iter() {
                    let Ok(desc) = dev.device_descriptor() else { continue; };
                    if desc.vendor_id() == vid && desc.product_id() == pid {
                        info.found = true;
                        if let Ok(handle) = dev.open() {
                            info.product = handle.read_product_string_ascii(&desc).unwrap_or_default();
                            info.manufacturer = handle.read_manufacturer_string_ascii(&desc).unwrap_or_default();
                            info.serial = handle.read_serial_number_string_ascii(&desc).unwrap_or_default();
                        }
                        break;
                    }
                }
            }
        }
    }
    detect_alsa_streams(&mut info);
    info.raw_sink = pipewire::find_raw_sink().unwrap_or_default();
    info.raw_source = pipewire::find_raw_source().unwrap_or_default();
    info.subtitle = build_subtitle(&info);
    info
}

fn detect_alsa_streams(info: &mut DeviceInfo) {
    let cards = fs::read_to_string("/proc/asound/cards").unwrap_or_default();
    let wanted_tokens: Vec<String> = format!("{} {}", info.product, info.manufacturer)
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| t.len() >= 3)
        .map(|s| s.to_string())
        .collect();
    let mut card_num: Option<String> = None;
    for line in cards.lines() {
        let lower = line.to_lowercase();
        if wanted_tokens.iter().any(|t| lower.contains(t)) || lower.contains("nu_audio") || lower.contains("nuaudio") {
            // /proc/asound/cards lines start with the PCM card index, e.g. " 2 [Audio ]: USB-Audio - ..."
            if let Some(bracket) = line.find('[') {
                let num = line[..bracket].trim();
                if !num.is_empty() && num.chars().all(|c| c.is_ascii_digit()) {
                    card_num = Some(num.to_string());
                    break;
                }
            }
        }
    }
    let Some(num) = card_num else { return; };
    let mut formats = Vec::new();
    let mut rates = BTreeSet::new();
    for idx in 0..8 {
        let path = format!("/proc/asound/card{num}/stream{idx}");
        let Ok(stream) = fs::read_to_string(&path) else {
            if idx == 0 { continue; } else { break; }
        };
        for line in stream.lines() {
            let line = line.trim();
            if let Some(rest) = line.strip_prefix("Format:") {
                let fmt = rest.trim().to_string();
                if !fmt.is_empty() && !formats.contains(&fmt) {
                    formats.push(fmt);
                }
            } else if let Some(rest) = line.strip_prefix("Rates:") {
                let nums: Vec<i32> = rest
                    .split(|c: char| !c.is_ascii_digit())
                    .filter_map(|s| s.parse::<i32>().ok())
                    .filter(|n| (8000..=768000).contains(n))
                    .collect();
                if rest.contains('-') && nums.len() >= 2 {
                    rates.insert(nums[0]);
                    rates.insert(nums[1]);
                } else {
                    for n in nums {
                        rates.insert(n);
                    }
                }
            }
        }
    }
    info.formats = formats;
    info.sample_rates = rates.into_iter().collect();
}

fn build_subtitle(info: &DeviceInfo) -> String {
    let mut parts = Vec::new();
    if !info.product.is_empty() {
        parts.push(info.product.clone());
    } else if info.found {
        parts.push("USB audio device".into());
    } else {
        parts.push("No matching USB audio device found".into());
    }
    if info.found {
        parts.push(format!("USB {:04x}:{:04x}", info.vid, info.pid));
    }
    if !info.formats.is_empty() {
        parts.push(info.formats.join("/"));
    }
    if !info.sample_rates.is_empty() {
        let lo = info.sample_rates.iter().min().copied().unwrap_or(0);
        let hi = info.sample_rates.iter().max().copied().unwrap_or(0);
        if lo > 0 && hi > 0 {
            parts.push(format!("{:.1}–{:.1} kHz", lo as f64 / 1000.0, hi as f64 / 1000.0));
        }
    }
    parts.join("  •  ")
}

/// Sample-rate choices come from the detected hardware stream when available;
/// otherwise the standard PipeWire clock choices are offered.
pub fn sample_rate_choices(info: &DeviceInfo) -> Vec<i32> {
    if info.sample_rates.is_empty() {
        crate::state::SAMPLE_RATES.to_vec()
    } else {
        info.sample_rates.clone()
    }
}
