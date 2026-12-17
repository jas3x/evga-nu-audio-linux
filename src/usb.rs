use crate::pipewire;
use crate::state::State;
use rusb::{Context, DeviceHandle, UsbContext};
use std::time::Duration;

pub const USB_VID: u16 = 0x3842;
pub const USB_PID: u16 = 0x3100;
const USB_INTERFACE: u8 = 1;

fn vid() -> u16 {
    std::env::var("NU_AUDIO_VID")
        .ok()
        .and_then(|s| u16::from_str_radix(s.trim_start_matches("0x"), 16).ok())
        .unwrap_or(USB_VID)
}

fn pid() -> u16 {
    std::env::var("NU_AUDIO_PID")
        .ok()
        .and_then(|s| u16::from_str_radix(s.trim_start_matches("0x"), 16).ok())
        .unwrap_or(USB_PID)
}

pub fn out_mode(s: &str) -> u8 {
    match s {
        "back" | "headphone" => 0xC0,
        "front" => 0xC1,
        _ => 0x80, // auto / rca / lineout
    }
}

pub fn mic_mode(s: &str) -> u8 {
    match s {
        "back" => 0xC0,
        "front" => 0xC1,
        _ => 0x80,
    }
}

pub fn mic_boost_code(db: i32) -> u8 {
    match db {
        10 => 0x08,
        20 => 0x10,
        30 => 0x18,
        _ => 0x00,
    }
}

pub fn led_mode_code(s: &str) -> u8 {
    match s {
        "off" => 0,
        "static" => 1,
        "pulse" => 2,
        "breathing" => 3,
        "rainbow" => 4,
        "wave" => 6,
        "mist" => 7,
        "sonic" => 8,
        "lightning" => 9,
        "firework" => 11,
        "frequency" => 12,
        "cycle" => 4,
        "reactive" => 9,
        _ => 1,
    }
}

/// Build the exact 64-byte audio hardware report (EA 01 11).
pub fn build_audio_pkt(st: &State) -> [u8; 64] {
    let mut buf = [0u8; 64];
    buf[0..3].copy_from_slice(&[0xEA, 0x01, 0x11]);
    buf[0x0C] = 0x80;
    buf[0x0E] = 0x80;
    buf[0x0D] = mic_boost_code(st.mic_boost);
    buf[0x0F] = mic_boost_code(st.mic_boost);
    buf[0x14] = if st.hp_mute { 0xC0 } else { 0x80 };
    buf[0x15] = State::vol_to_atten(st.hp_vol_l);
    buf[0x16] = if st.hp_mute { 0xC0 } else { 0x80 };
    buf[0x17] = State::vol_to_atten(st.hp_vol_r);
    buf[0x18] = mic_mode(&st.mic);
    buf[0x19] = if st.line_mute { 0x81 } else { 0x80 };
    buf[0x1A] = out_mode(&st.output);
    buf[0x1C] = 0x80 + st.pcm_filter_dac.clamp(0, 5) as u8;
    buf[0x21] = 0x80 + st.pcm_filter_adc.clamp(0, 3) as u8;
    buf
}

/// Build the exact 64-byte LED hardware report (EA 01 20).
pub fn build_led_pkt(st: &State) -> [u8; 64] {
    let mut buf = [0u8; 64];
    buf[0..3].copy_from_slice(&[0xEA, 0x01, 0x20]);
    buf[4] = led_mode_code(&st.led_mode);
    let bri = ((st.led_brightness.clamp(0, 100) as f64) * 255.0 / 100.0) as u8;
    let (ra, ga, ba) = crate::state::hex_to_rgb(&st.led_a);
    let (rb, gb, bb) = crate::state::hex_to_rgb(&st.led_b);
    let (rc, gc, bc) = crate::state::hex_to_rgb(&st.led_c);
    buf[0x21] = 1;
    buf[0x22] = bri;
    buf[0x23] = 1;
    buf[0x24] = ra;
    buf[0x25] = ga;
    buf[0x26] = ba;
    buf[0x27] = 1;
    buf[0x28] = bri;
    buf[0x29] = 1;
    buf[0x2A] = rb;
    buf[0x2B] = gb;
    buf[0x2C] = bb;
    buf[0x2D] = 1;
    buf[0x2E] = bri;
    buf[0x2F] = 1;
    buf[0x30] = rc;
    buf[0x31] = gc;
    buf[0x32] = bc;
    buf
}

/// RAII wrapper for interface 1: releases it and reattaches the kernel driver on drop.
struct UsbGuard {
    handle: Option<DeviceHandle<Context>>,
    reattach: bool,
}

impl Drop for UsbGuard {
    fn drop(&mut self) {
        if let Some(handle) = self.handle.take() {
            let _ = handle.release_interface(USB_INTERFACE);
            if self.reattach {
                let _ = handle.attach_kernel_driver(USB_INTERFACE);
            }
        }
    }
}

pub fn send_packets(packets: &[[u8; 64]]) -> Result<(), String> {
    if crate::pipewire::dry_run() {
        return Ok(());
    }
    let context = Context::new().map_err(|e| format!("USB context error: {e}"))?;
    let device = context
        .devices()
        .map_err(|e| format!("USB devices error: {e}"))?
        .iter()
        .find(|d| {
            d.device_descriptor()
                .map(|desc| desc.vendor_id() == vid() && desc.product_id() == pid())
                .unwrap_or(false)
        })
        .ok_or_else(|| format!("USB audio device ({:04x}:{:04x}) not found.", vid(), pid()))?;

    let handle = device
        .open()
        .map_err(|e| format!("USB permission error on interface {USB_INTERFACE}: {e}\nRun with sudo or install udev rules."))?;
    let reattach = match handle.kernel_driver_active(USB_INTERFACE) {
        Ok(true) => {
            handle
                .detach_kernel_driver(USB_INTERFACE)
                .map_err(|e| format!("Could not detach kernel driver on interface {USB_INTERFACE}: {e}"))?;
            true
        }
        Ok(false) => false,
        Err(e) => return Err(format!("USB permission error on interface {USB_INTERFACE}: {e}")),
    };
    let guard = UsbGuard { handle: Some(handle), reattach };
    let h = guard.handle.as_ref().unwrap();
    h.claim_interface(USB_INTERFACE)
        .map_err(|e| format!("Could not claim USB interface {USB_INTERFACE}: {e}"))?;
    for pkt in packets {
        h.write_control(
            0x21,
            0x09,
            0x0300,
            USB_INTERFACE as u16,
            pkt,
            Duration::from_millis(2000),
        )
        .map_err(|e| format!("USB control transfer failed: {e}"))?;
    }
    drop(guard);
    Ok(())
}

/// Pause the DSP link and raw EVGA sink while a vendor report is sent, then restore.
struct PauseGuard {
    sink: Option<String>,
    links: Vec<(String, String)>,
    prev_sink: Option<String>,
}

impl PauseGuard {
    fn new() -> Self {
        let mut guard = Self { sink: None, links: Vec::new(), prev_sink: None };
        if crate::pipewire::dry_run() || std::env::var("XDG_RUNTIME_DIR").is_err() {
            return guard;
        }
        let Some(sink) = pipewire::find_raw_sink() else { return guard; };
        guard.prev_sink = pipewire::get_default("sink");
        guard.links = pipewire::find_dsp_links(&sink);
        for (src, dst) in &guard.links {
            pipewire::run_pw_link(&["-d", src, dst]);
        }
        pipewire::set_sink_suspended(&sink, true);
        guard.sink = Some(sink);
        guard
    }
}

impl Drop for PauseGuard {
    fn drop(&mut self) {
        if let Some(sink) = &self.sink {
            pipewire::set_sink_suspended(sink, false);
            for (src, dst) in &self.links {
                pipewire::run_pw_link(&[src.as_str(), dst.as_str()]);
            }
            if let Some(prev) = &self.prev_sink {
                if pipewire::node_exists("sinks", prev) && pipewire::get_default("sink").as_deref() != Some(prev) {
                    pipewire::run_cmd("pactl", &["set-default-sink", prev], 3);
                }
            }
        }
    }
}

/// Send the audio and/or LED reports, preserving playback through the pause guard.
pub fn apply_all(st: &State, send_led: bool) -> Result<(), String> {
    let mut packets = vec![build_audio_pkt(st)];
    if send_led {
        packets.push(build_led_pkt(st));
    }
    let _guard = PauseGuard::new();
    send_packets(&packets)
}
