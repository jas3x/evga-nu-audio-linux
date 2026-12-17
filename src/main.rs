mod agent;
mod backend;
mod hardware;
mod legacy;
mod pipewire;
mod state;
mod usb;

use backend::{parse_ui_command, Action, Request, Snapshot, UiEvent};
use hardware::DeviceInfo;
use slint::{ModelRc, SharedString, VecModel};
use state::{
    ADC_FILTERS, DAC_FILTERS, EQ_PRESET_NAMES, LED_MODE_LABELS, LED_MODE_NAMES, REVERB_ROOM_NAMES,
};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

slint::include_modules!();

/// Desktop text scale factor (gsettings text-scaling-factor, GDK_DPI_SCALE, or an explicit override).
fn text_scale() -> f32 {
    static CACHE: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
    *CACHE.get_or_init(|| {
        if let Ok(v) = std::env::var("NU_AUDIO_TEXT_SCALE") {
            if let Ok(f) = v.trim().parse::<f32>() {
                if f.is_finite() {
                    return f.clamp(0.8, 1.6);
                }
            }
        }
        let mut factor = 1.0f32;
        if let Ok(out) = std::process::Command::new("gsettings")
            .args(["get", "org.gnome.desktop.interface", "text-scaling-factor"])
            .output()
        {
            if out.status.success() {
                if let Ok(f) = String::from_utf8_lossy(&out.stdout).trim().parse::<f32>() {
                    if f > 0.0 && f.is_finite() {
                        factor = f;
                    }
                }
            }
        }
        if let Ok(v) = std::env::var("GDK_DPI_SCALE") {
            if let Ok(f) = v.trim().parse::<f32>() {
                if f > 0.0 && f.is_finite() {
                    factor *= f;
                }
            }
        }
        factor.clamp(0.8, 1.6)
    })
}

fn format_khz(rate: i32) -> String {
    format!("{:.1} kHz", rate as f64 / 1000.0)
}

fn format_eq_db(v: i32) -> String {
    format!("{:+}dB", v)
}

fn canonical_output(out: &str) -> &str {
    match out {
        "back" | "headphone" => "back",
        "front" => "front",
        _ => "rca",
    }
}

fn format_sample_rate_label(rate: i32) -> String {
    format_khz(rate)
}

fn format_bit_depth(info: &DeviceInfo) -> String {
    if !info.formats.is_empty() {
        format!("Hardware format: {}", info.formats.join(" / "))
    } else {
        "Hardware format: reported by PipeWire".into()
    }
}

/// Classify a status message for footer coloring: 0 neutral, 1 info, 2 success, 3 error.
fn message_tone(msg: &str) -> i32 {
    let m = msg.to_lowercase();
    if ["fail", "error", "denied", "unable", "cannot", "could not", "not detected", "not installed", "missing", "no such", "invalid", "unavailable"]
        .iter()
        .any(|w| m.contains(w))
    {
        return 3;
    }
    if ["saved", "installed", "removed", "updated", "applied", "refreshed", "enabled", "disabled", "connected", "ready", "ok", "set ", "selected"]
        .iter()
        .any(|w| m.contains(w))
    {
        return 2;
    }
    if !msg.is_empty() { 1 } else { 0 }
}

fn to_ui_state(sn: &Snapshot) -> UiState {
    let s = &sn.state;
    let dac_idx = s.pcm_filter_dac.clamp(0, 5) as usize;
    let adc_idx = s.pcm_filter_adc.clamp(0, 3) as usize;
    let bands = &s.eq_bands;
    let b = |i: usize| -> i32 { bands.get(i).copied().unwrap_or(0) };
    let e = |i: usize| -> SharedString { format_eq_db(b(i)).into() };
    let mut led_mode = s.led_mode.clone();
    if led_mode == "cycle" {
        led_mode = "rainbow".into();
    }
    if led_mode == "reactive" {
        led_mode = "lightning".into();
    }
    UiState {
        theme: match s.theme.as_str() {
            "dark" => "dark".into(),
            "light" => "light".into(),
            _ => "system".into(),
        },
        dark: sn.dark,
        text_scale: text_scale(),
        subtitle: sn.info.subtitle.clone().into(),
        device_found: sn.info.found,
        status: sn.status.clone().into(),
        message: sn.message.clone().into(),
        message_tone: if sn.message.is_empty() { 0 } else { message_tone(&sn.message) },
        active_tab: sn.active_tab,
        output: canonical_output(&s.output).into(),
        hp_vol_l: s.hp_vol_l,
        hp_vol_r: s.hp_vol_r,
        hp_link: s.hp_link,
        hp_mute: s.hp_mute,
        line_mute: s.line_mute,
        hp_db_l: state::State::fmt_db(s.hp_vol_l).into(),
        hp_db_r: state::State::fmt_db(s.hp_vol_r).into(),
        mic: s.mic.clone().into(),
        mic_boost: s.mic_boost,
        linein_vol: s.linein_vol,
        linein_label: format!("{}%", s.linein_vol).into(),
        linein_mute: s.linein_mute,
        dac_filter: s.pcm_filter_dac,
        adc_filter: s.pcm_filter_adc,
        dac_filter_label: DAC_FILTERS[dac_idx].into(),
        adc_filter_label: ADC_FILTERS[adc_idx].into(),
        sample_rate: s.sample_rate,
        sample_rate_label: format_sample_rate_label(s.sample_rate).into(),
        bit_depth_label: format_bit_depth(&sn.info).into(),
        eq_enabled: s.eq_enabled,
        eq_preset: s.eq_preset.clone().into(),
        eq_band_0: b(0),
        eq_band_1: b(1),
        eq_band_2: b(2),
        eq_band_3: b(3),
        eq_band_4: b(4),
        eq_band_5: b(5),
        eq_band_6: b(6),
        eq_band_7: b(7),
        eq_band_8: b(8),
        eq_band_9: b(9),
        eq_val_0: e(0),
        eq_val_1: e(1),
        eq_val_2: e(2),
        eq_val_3: e(3),
        eq_val_4: e(4),
        eq_val_5: e(5),
        eq_val_6: e(6),
        eq_val_7: e(7),
        eq_val_8: e(8),
        eq_val_9: e(9),
        bass_on: s.bass_on,
        bass_gain: s.bass_gain,
        bass_label: format!("+{} dB", s.bass_gain).into(),
        voice_on: s.voice_on,
        voice_gain: s.voice_gain,
        voice_label: format!("+{} dB", s.voice_gain).into(),
        treb_on: s.treb_on,
        treb_gain: s.treb_gain,
        treb_label: format!("+{} dB", s.treb_gain).into(),
        comp_mode: s.comp_mode.clone().into(),
        surround: s.surround,
        stabilizer: s.stabilizer,
        reverb_room: s.reverb_room.clone().into(),
        noise_on: s.noise_on,
        noise_level: s.noise_level,
        noise_label: format!("{}%", s.noise_level).into(),
        led_mode: led_mode.into(),
        led_brightness: s.led_brightness,
        led_brightness_label: format!("{}%", s.led_brightness).into(),
        led_a: s.led_a.clone().into(),
        led_b: s.led_b.clone().into(),
        led_c: s.led_c.clone().into(),
        led_a_color: {
            let (r, g, b) = state::hex_to_rgb(&s.led_a);
            slint::Color::from_rgb_u8(r, g, b)
        },
        led_b_color: {
            let (r, g, b) = state::hex_to_rgb(&s.led_b);
            slint::Color::from_rgb_u8(r, g, b)
        },
        led_c_color: {
            let (r, g, b) = state::hex_to_rgb(&s.led_c);
            slint::Color::from_rgb_u8(r, g, b)
        },
        start_minimized: s.start_minimized,
        autostart: sn.autostart,
    }
}

fn initial_snapshot() -> Snapshot {
    let mut st = state::State::load();
    st.normalize();
    let info = hardware::detect();
    let rates = hardware::sample_rate_choices(&info);
    Snapshot {
        dark: match st.theme.as_str() {
            "dark" => true,
            "light" => false,
            _ => true,
        },
        state: st,
        info,
        status: "Starting…".into(),
        message: String::new(),
        active_tab: 0,
        sample_rates: rates,
        autostart: false,
    }
}

struct OverlayCtx {
    kind: i32, // 1 selector, 2 color
    selector: String,
    zone: String,
    values: Vec<String>,
}

impl Default for OverlayCtx {
    fn default() -> Self {
        Self { kind: 0, selector: String::new(), zone: String::new(), values: Vec::new() }
    }
}

pub fn install_autostart() -> Result<String, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let dir = dirs::config_dir().ok_or("no config dir")?.join("autostart");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join("nu-audio-control.desktop");
    let minimized = state::State::load().start_minimized;
    let exec = if minimized {
        format!("{} --hidden", exe.to_string_lossy())
    } else {
        exe.to_string_lossy().to_string()
    };
    let content = format!(
        "[Desktop Entry]\nName=NU AUDIO CONTROL\nComment=Background control service for EVGA NU Audio\nExec={}\nIcon=nu-audio-control\nTerminal=false\nType=Application\nX-GNOME-Autostart-enabled=true\n",
        exec
    );
    std::fs::write(&path, content).map_err(|e| e.to_string())?;
    Ok(format!("Installed autostart entry at {}", path.display()))
}

pub fn uninstall_autostart() -> Result<String, String> {
    let dir = dirs::config_dir().ok_or("no config dir")?.join("autostart");
    let path = dir.join("nu-audio-control.desktop");
    match std::fs::remove_file(&path) {
        Ok(()) => Ok(format!("Removed autostart entry at {}", path.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok("Autostart entry was not installed".into()),
        Err(e) => Err(e.to_string()),
    }
}

fn print_help() {
    println!(
        "NU AUDIO CONTROL {}\n\nUsage:\n  nu-audio-control                 Open the control panel\n  nu-audio-control --hidden        Start in background (autostart, no window)\n  nu-audio-control --send JSON     Send one agent command to the running app\n  nu-audio-control --mcp           Run an MCP stdio server for agents\n  nu-audio-control --install-autostart / --uninstall-autostart\n  nu-audio-control --dry-run       Suppress real USB/PipeWire side effects\n  nu-audio-control --skip-apply    Do not apply DSP state on startup\n  nu-audio-control --output back --hp-vol-l 100 ...   Legacy one-shot hardware flags\n\nAgent socket: $XDG_RUNTIME_DIR/nu-audio-control.sock\nExample: nu-audio-control --send '{{\"action\":\"get_state\"}}'\n",
        env!("CARGO_PKG_VERSION")
    );
}

fn run_gui(hidden: bool) -> i32 {
    let initial = initial_snapshot();
    let ui = match MainWindow::new() {
        Ok(ui) => ui,
        Err(e) => {
            eprintln!("Failed to create window: {e}");
            return 1;
        }
    };
    if let Err(e) = slint::set_xdg_app_id("nu-audio-control") {
        eprintln!("Could not set XDG application id: {e}");
    }
    let latest = Arc::new(Mutex::new(initial.clone()));
    let visible = Arc::new(AtomicBool::new(!hidden));
    let overlay_ctx = Arc::new(Mutex::new(OverlayCtx::default()));
    let rates_for_overlay = Arc::new(Mutex::new(initial.sample_rates.clone()));

    ui.set_s(to_ui_state(&initial));
    ui.set_overlay_open(false);
    ui.set_overlay_options(ModelRc::new(VecModel::from(Vec::<SharedString>::new())));
    ui.set_overlay_title("".into());
    ui.set_overlay_hex("#ff0000".into());
    ui.set_overlay_zone("led_a".into());
    ui.set_overlay_kind(0);
    ui.set_overlay_selected(-1);
    ui.set_overlay_r(255);
    ui.set_overlay_g(0);
    ui.set_overlay_b(0);
    ui.set_overlay_color(slint::Color::from_rgb_u8(255, 0, 0));

    let ui_weak = ui.as_weak();
    let latest_emit = latest.clone();
    let visible_emit = visible.clone();
    let emit = move |ev: UiEvent| {
        let ui_weak = ui_weak.clone();
        let latest = latest_emit.clone();
        let visible = visible_emit.clone();
        let _ = slint::invoke_from_event_loop(move || {
            let Some(ui) = ui_weak.upgrade() else { return; };
            match ev {
                UiEvent::Snapshot(sn) => {
                    if let Ok(mut guard) = latest.lock() {
                        *guard = (*sn).clone();
                    }
                    ui.set_s(to_ui_state(&sn));
                }
                UiEvent::ShowWindow => {
                    visible.store(true, Ordering::SeqCst);
                    ui.show().ok();
                }
                UiEvent::HideWindow => {
                    visible.store(false, Ordering::SeqCst);
                    let _ = ui.hide();
                }
                UiEvent::ToggleWindow => {
                    if visible.swap(!visible.load(Ordering::SeqCst), Ordering::SeqCst) {
                        let _ = ui.hide();
                    } else {
                        ui.show().ok();
                    }
                }
                UiEvent::Quit => {
                    let _ = slint::quit_event_loop();
                }
            }
        });
    };

    let tx = backend::spawn_backend(emit);
    let tx_for_server = tx.clone();
    match agent::start_server(tx_for_server) {
        Ok(path) => eprintln!("Agent control socket: {}", path.display()),
        Err(e) => eprintln!("Warning: agent socket unavailable: {e}"),
    }

    // UI -> backend
    let tx_cmd = tx.clone();
    ui.on_command(move |cmd| {
        match parse_ui_command(cmd.as_str()) {
            Ok(action) => {
                let _ = tx_cmd.send(Request::Ui(action));
            }
            Err(e) => eprintln!("UI command error: {e}"),
        }
    });

    let tx_int = tx.clone();
    ui.on_set_int(move |name, value| {
        let name = name.as_str();
        let action = if let Some(idx) = name.strip_prefix("eq_band_") {
            match idx.parse::<i32>() {
                Ok(index) => Action::SetEqBand { index, value },
                Err(_) => return,
            }
        } else {
            match name {
                "hp_vol_l" => Action::SetHpVolL { value },
                "hp_vol_r" => Action::SetHpVolR { value },
                "linein_vol" => Action::SetLineinVol { value },
                "noise_level" => Action::SetNoiseLevel { value },
                "led_brightness" => Action::SetLedBrightness { value },
                "bass_gain" => Action::SetBoost { band: "bass".into(), on: None, gain: Some(value) },
                "voice_gain" => Action::SetBoost { band: "voice".into(), on: None, gain: Some(value) },
                "treb_gain" => Action::SetBoost { band: "treble".into(), on: None, gain: Some(value) },
                _ => return,
            }
        };
        let _ = tx_int.send(Request::Ui(action));
    });

    let tx_bool = tx.clone();
    ui.on_set_bool(move |name, value| {
        let action = match name.as_str() {
            "hp_link" => Action::SetHpLink { value },
            "hp_mute" => Action::SetHpMute { value },
            "line_mute" => Action::SetLineMute { value },
            "linein_mute" => Action::SetLineinMute { value },
            "eq_enabled" => Action::SetEqEnabled { value },
            "bass_on" => Action::SetBoost { band: "bass".into(), on: Some(value), gain: None },
            "voice_on" => Action::SetBoost { band: "voice".into(), on: Some(value), gain: None },
            "treb_on" => Action::SetBoost { band: "treble".into(), on: Some(value), gain: None },
            "surround" => Action::SetSurround { value },
            "stabilizer" => Action::SetStabilizer { value },
            "noise_on" => Action::SetNoiseOn { value },
            _ => return,
        };
        let _ = tx_bool.send(Request::Ui(action));
    });

    // In-window selector dropdowns.
    let ctx_sel = overlay_ctx.clone();
    let rates_sel = rates_for_overlay.clone();
    let latest_sel = latest.clone();
    let ui_sel = ui.as_weak();
    ui.on_open_selector(move |selector| {
        let Some(ui) = ui_sel.upgrade() else { return; };
        let selector = selector.to_string();
        let snap = latest_sel.lock().ok().map(|s| (*s).clone());
        let (title, labels, values): (String, Vec<String>, Vec<String>) = match selector.as_str() {
            "preset" => (
                "EQ PRESET".into(),
                EQ_PRESET_NAMES.iter().map(|s| s.to_string()).collect(),
                EQ_PRESET_NAMES.iter().map(|s| s.to_string()).collect(),
            ),
            "reverb" => (
                "REVERB ROOM".into(),
                REVERB_ROOM_NAMES.iter().map(|s| s.to_string()).collect(),
                REVERB_ROOM_NAMES.iter().map(|s| s.to_string()).collect(),
            ),
            "dac" => (
                "DAC DIGITAL FILTER".into(),
                DAC_FILTERS.iter().map(|s| s.to_string()).collect(),
                (0..DAC_FILTERS.len()).map(|i| i.to_string()).collect(),
            ),
            "adc" => (
                "ADC DIGITAL FILTER".into(),
                ADC_FILTERS.iter().map(|s| s.to_string()).collect(),
                (0..ADC_FILTERS.len()).map(|i| i.to_string()).collect(),
            ),
            "rate" => {
                let rates = rates_sel.lock().map(|r| r.clone()).unwrap_or_default();
                let rates = if rates.is_empty() { state::SAMPLE_RATES.to_vec() } else { rates };
                (
                    "SAMPLE RATE".into(),
                    rates.iter().map(|r| format_khz(*r)).collect(),
                    rates.iter().map(|r| r.to_string()).collect(),
                )
            }
            _ => return,
        };
        let selected: i32 = match (&snap, selector.as_str()) {
            (Some(sn), "preset") => EQ_PRESET_NAMES.iter().position(|&n| n == sn.state.eq_preset).map(|i| i as i32).unwrap_or(-1),
            (Some(sn), "reverb") => REVERB_ROOM_NAMES.iter().position(|&n| n == sn.state.reverb_room).map(|i| i as i32).unwrap_or(-1),
            (Some(sn), "dac") => sn.state.pcm_filter_dac as i32,
            (Some(sn), "adc") => sn.state.pcm_filter_adc as i32,
            (Some(sn), "rate") => rates_sel.lock().ok().and_then(|r| r.iter().position(|&x| x == sn.state.sample_rate)).map(|i| i as i32).unwrap_or(-1),
            _ => -1,
        };
        if let Ok(mut ctx) = ctx_sel.lock() {
            *ctx = OverlayCtx { kind: 1, selector: selector.clone(), zone: String::new(), values };
        }
        ui.set_overlay_selected(selected);
        ui.set_overlay_title(title.into());
        ui.set_overlay_kind(1);
        ui.set_overlay_options(ModelRc::new(VecModel::from(
            labels.into_iter().map(SharedString::from).collect::<Vec<_>>(),
        )));
        ui.set_overlay_open(true);
    });

    // Selector choose by index.
    let tx_choose = tx.clone();
    let ctx_choose = overlay_ctx.clone();
    let ui_choose = ui.as_weak();
    ui.on_overlay_choose(move |index| {
        let Some(ui) = ui_choose.upgrade() else { return; };
        ui.set_overlay_open(false);
        let ctx = match ctx_choose.lock() {
            Ok(c) => c,
            Err(_) => return,
        };
        if ctx.kind != 1 {
            return;
        }
        let Some(value) = ctx.values.get(index as usize).cloned() else { return; };
        let action = match ctx.selector.as_str() {
            "preset" => Action::SetEqPreset { preset: value },
            "reverb" => Action::SetReverbRoom { room: value },
            "dac" => match value.parse::<i32>() {
                Ok(i) => Action::SetPcmFilterDac { index: i },
                Err(_) => return,
            },
            "adc" => match value.parse::<i32>() {
                Ok(i) => Action::SetPcmFilterAdc { index: i },
                Err(_) => return,
            },
            "rate" => match value.parse::<i32>() {
                Ok(r) => Action::ApplySampleRate { rate: r },
                Err(_) => return,
            },
            _ => return,
        };
        let _ = tx_choose.send(Request::Ui(action));
    });

    let ui_close = ui.as_weak();
    ui.on_overlay_close(move || {
        if let Some(ui) = ui_close.upgrade() {
            ui.set_overlay_open(false);
        }
    });

    // Inline color picker.
    let ctx_color = overlay_ctx.clone();
    let latest_color = latest.clone();
    let ui_color = ui.as_weak();
    ui.on_open_color(move |zone| {
        let Some(ui) = ui_color.upgrade() else { return; };
        let zone = zone.to_string();
        let color = latest_color
            .lock()
            .ok()
            .map(|sn| match zone.as_str() {
                "led_b" => sn.state.led_b.clone(),
                "led_c" => sn.state.led_c.clone(),
                _ => sn.state.led_a.clone(),
            })
            .unwrap_or_else(|| "#ff0000".into());
        let (r, g, b) = state::hex_to_rgb(&color);
        if let Ok(mut ctx) = ctx_color.lock() {
            *ctx = OverlayCtx { kind: 2, selector: String::new(), zone: zone.clone(), values: Vec::new() };
        }
        let title = match zone.as_str() {
            "led_b" => "ZONE B (EDGE) COLOR",
            "led_c" => "ZONE C (JACKS) COLOR",
            _ => "ZONE A (LOGO) COLOR",
        };
        ui.set_overlay_title(title.into());
        ui.set_overlay_zone(zone.into());
        ui.set_overlay_kind(2);
        ui.set_overlay_r(r as i32);
        ui.set_overlay_g(g as i32);
        ui.set_overlay_b(b as i32);
        ui.set_overlay_hex(color.into());
        ui.set_overlay_color(slint::Color::from_rgb_u8(r, g, b));
        ui.set_overlay_open(true);
    });

    let ui_preview = ui.as_weak();
    ui.on_color_preview(move |r, g, b| {
        let Some(ui) = ui_preview.upgrade() else { return; };
        let (r, g, b) = (r.clamp(0, 255) as u8, g.clamp(0, 255) as u8, b.clamp(0, 255) as u8);
        ui.set_overlay_hex(state::rgb_to_hex(r, g, b).into());
        ui.set_overlay_color(slint::Color::from_rgb_u8(r, g, b));
    });

    let tx_color_apply = tx.clone();
    let ctx_apply = overlay_ctx.clone();
    let ui_apply = ui.as_weak();
    ui.on_color_apply(move || {
        let Some(ui) = ui_apply.upgrade() else { return; };
        let zone = match ctx_apply.lock() {
            Ok(c) if c.kind == 2 => c.zone.clone(),
            _ => "led_a".into(),
        };
        let hex = ui.get_overlay_hex().to_string();
        ui.set_overlay_open(false);
        let _ = tx_color_apply.send(Request::Ui(Action::SetZoneColor { zone, color: hex }));
    });

    if !hidden {
        ui.show().ok();
    }
    let _ = LED_MODE_LABELS;
    let _ = LED_MODE_NAMES;
    let _ = REVERB_ROOM_NAMES;
    let _ = Rc::new(RefCell::new(()));

    slint::run_event_loop().ok();
    0
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--help" || a == "-h") {
        print_help();
        return;
    }
    if args.iter().any(|a| a == "--version" || a == "-V") {
        println!("nu-audio-control {}", env!("CARGO_PKG_VERSION"));
        return;
    }
    if args.iter().any(|a| a == "--dry-run") {
        std::env::set_var("NU_AUDIO_DRY_RUN", "1");
    }
    if args.iter().any(|a| a == "--skip-apply") {
        std::env::set_var("NU_AUDIO_SKIP_APPLY", "1");
    }
    if let Some(pos) = args.iter().position(|a| a == "--send") {
        let payload = args.get(pos + 1).cloned().unwrap_or_else(|| "{\"action\":\"get_state\"}".into());
        match agent::send_cli(&payload) {
            Ok(resp) => {
                println!("{}", serde_json::to_string_pretty(&resp).unwrap_or_else(|_| resp.to_string()));
                if resp.get("ok").and_then(|v| v.as_bool()) == Some(true) { std::process::exit(0); } else { std::process::exit(1); }
            }
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
    }
    if args.iter().any(|a| a == "--mcp") {
        std::process::exit(agent::run_mcp());
    }
    if args.iter().any(|a| a == "--install-autostart") {
        match install_autostart() {
            Ok(msg) => println!("{msg}"),
            Err(e) => { eprintln!("{e}"); std::process::exit(1); }
        }
        return;
    }
    if args.iter().any(|a| a == "--uninstall-autostart") {
        match uninstall_autostart() {
            Ok(msg) => println!("{msg}"),
            Err(e) => { eprintln!("{e}"); std::process::exit(1); }
        }
        return;
    }
    if legacy::looks_like_legacy_cli(&args) {
        std::process::exit(legacy::run(&args));
    }
    let explicit_hidden = args.iter().any(|a| a == "--hidden" || a == "--daemon");
    // If an instance is already running, reuse it instead of starting a second one.
    if agent::send_cli("{\"action\":\"get_state\"}").is_ok() {
        if !explicit_hidden {
            let _ = agent::send_cli("{\"action\":\"show_window\"}");
        }
        return;
    }
    // Explicit launches (launcher, dock, terminal) always show the window.
    // "Start minimized" only affects the autostart entry written by install_autostart().
    let hidden = explicit_hidden;
    let code = run_gui(hidden);
    std::process::exit(code);
}
