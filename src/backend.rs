use crate::hardware::{DeviceInfo, sample_rate_choices};
use crate::pipewire::{self, DspRuntime};
use crate::state::{
    self, State, EQ_PRESET_NAMES, LED_MODE_NAMES, MIC_BOOST_STEPS, REVERB_ROOM_NAMES,
};
use crate::usb;
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::mpsc::{Receiver, Sender, SyncSender};
use std::time::{Duration, Instant};

#[derive(Clone, Debug)]
pub struct Snapshot {
    pub state: State,
    pub info: DeviceInfo,
    pub dark: bool,
    pub status: String,
    pub message: String,
    pub active_tab: i32,
    pub sample_rates: Vec<i32>,
    pub autostart: bool,
}

#[derive(Debug, Clone)]
pub enum UiEvent {
    Snapshot(Box<Snapshot>),
    ShowWindow,
    HideWindow,
    ToggleWindow,
    Quit,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum Action {
    GetState,
    Describe,
    SetOutput { value: String },
    SetHpVolL { value: i32 },
    SetHpVolR { value: i32 },
    SetHpLink { value: bool },
    SetHpMute { value: bool },
    SetLineMute { value: bool },
    SetMic { value: String },
    SetMicBoost { value: i32 },
    SetPcmFilterDac { index: i32 },
    SetPcmFilterAdc { index: i32 },
    SetLineinVol { value: i32 },
    SetLineinMute { value: bool },
    SetEqEnabled { value: bool },
    SetEqPreset { preset: String },
    SetEqBand { index: i32, value: i32 },
    SetBoost { band: String, #[serde(default)] on: Option<bool>, #[serde(default)] gain: Option<i32> },
    SetCompMode { mode: String },
    SetStabilizer { value: bool },
    SetSurround { value: bool },
    SetReverbRoom { room: String },
    SetNoiseOn { value: bool },
    SetNoiseLevel { value: i32 },
    SetLedMode { mode: String },
    SetLedBrightness { value: i32 },
    SetZoneColor { zone: String, color: String },
    SetLedColor { color: String },
    SetTheme { mode: String },
    SetStartMinimized { value: bool },
    SetAutostart { value: bool },
    ApplySampleRate { rate: i32 },
    SaveBootRule,
    RefreshDevice,
    SelectTab { index: i32 },
    ShowWindow,
    HideWindow,
    ToggleWindow,
    Quit,
}

pub enum Request {
    Ui(Action),
    Agent { action: Action, reply: SyncSender<Value> },
}

pub fn action_catalog() -> Value {
    json!([
        {"action":"get_state","description":"Return current settings, hardware info, status, and active tab."},
        {"action":"describe","description":"Return this list of every supported action and its parameters."},
        {"action":"set_output","params":{"value":"back | rca | front (aliases: headphone, auto, lineout)"}},
        {"action":"set_hp_vol_l","params":{"value":"0..100"}},
        {"action":"set_hp_vol_r","params":{"value":"0..100"}},
        {"action":"set_hp_link","params":{"value":"bool"}},
        {"action":"set_hp_mute","params":{"value":"bool"}},
        {"action":"set_line_mute","params":{"value":"bool"}},
        {"action":"set_mic","params":{"value":"auto | back | front"}},
        {"action":"set_mic_boost","params":{"value":"0 | 10 | 20 | 30"}},
        {"action":"set_pcm_filter_dac","params":{"index":"0..5"}},
        {"action":"set_pcm_filter_adc","params":{"index":"0..3"}},
        {"action":"set_linein_vol","params":{"value":"0..100"}},
        {"action":"set_linein_mute","params":{"value":"bool"}},
        {"action":"set_eq_enabled","params":{"value":"bool"}},
        {"action":"set_eq_preset","params":{"preset":"Flat | Music | Gaming | Cinema | Bass Boost | Voice Clarity"}},
        {"action":"set_eq_band","params":{"index":"0..9","value":"-12..12; auto-enables EQ"}},
        {"action":"set_boost","params":{"band":"bass | voice | treble","on":"optional bool","gain":"optional 0..12; auto-enables"}},
        {"action":"set_comp_mode","params":{"mode":"Off | Softer | Balanced | Louder"}},
        {"action":"set_stabilizer","params":{"value":"bool"}},
        {"action":"set_surround","params":{"value":"bool"}},
        {"action":"set_reverb_room","params":{"room":"Off | Studio | Theater | Live | Cave | Church | Stadium"}},
        {"action":"set_noise_on","params":{"value":"bool"}},
        {"action":"set_noise_level","params":{"value":"0..100"}},
        {"action":"set_led_mode","params":{"mode":"off | static | pulse | breathing | rainbow | wave | mist | sonic | lightning | firework | frequency"}},
        {"action":"set_led_brightness","params":{"value":"0..100"}},
        {"action":"set_zone_color","params":{"zone":"led_a | led_b | led_c","color":"hex color"}},
        {"action":"set_led_color","params":{"color":"hex color for all zones"}},
        {"action":"set_theme","params":{"mode":"system | dark | light"}},
        {"action":"set_start_minimized","params":{"value":"bool"}},
        {"action":"set_autostart","params":{"value":"bool"}},
        {"action":"apply_sample_rate","params":{"rate":"Hz, e.g. 48000"}},
        {"action":"save_boot_rule","description":"Write and apply the hardware boot-default udev rule through pkexec."},
        {"action":"refresh_device","description":"Re-detect USB, ALSA, and PipeWire device information."},
        {"action":"select_tab","params":{"index":"0..3"}},
        {"action":"show_window"},
        {"action":"hide_window"},
        {"action":"toggle_window"},
        {"action":"quit","description":"Close the control panel process."}
    ])
}

/// Parse the compact pipe-delimited commands sent by the Slint UI.
pub fn parse_ui_command(cmd: &str) -> Result<Action, String> {
    let parts: Vec<&str> = cmd.split('|').collect();
    let need = |n: usize| -> Result<(), String> {
        if parts.len() < n {
            Err(format!("bad UI command: {cmd}"))
        } else {
            Ok(())
        }
    };
    let parse_bool = |s: &str| -> Result<bool, String> {
        match s {
            "true" | "1" | "on" => Ok(true),
            "false" | "0" | "off" => Ok(false),
            _ => Err(format!("invalid bool: {s}")),
        }
    };
    let parse_i = |s: &str| -> Result<i32, String> { s.parse::<i32>().map_err(|_| format!("invalid number: {s}")) };
    match parts[0] {
        "set_output" => { need(2)?; Ok(Action::SetOutput { value: parts[1].into() }) }
        "set_hp_vol_l" => { need(2)?; Ok(Action::SetHpVolL { value: parse_i(parts[1])? }) }
        "set_hp_vol_r" => { need(2)?; Ok(Action::SetHpVolR { value: parse_i(parts[1])? }) }
        "set_hp_link" => { need(2)?; Ok(Action::SetHpLink { value: parse_bool(parts[1])? }) }
        "set_hp_mute" => { need(2)?; Ok(Action::SetHpMute { value: parse_bool(parts[1])? }) }
        "set_line_mute" => { need(2)?; Ok(Action::SetLineMute { value: parse_bool(parts[1])? }) }
        "set_mic" => { need(2)?; Ok(Action::SetMic { value: parts[1].into() }) }
        "set_mic_boost" => { need(2)?; Ok(Action::SetMicBoost { value: parse_i(parts[1])? }) }
        "set_pcm_filter_dac" => { need(2)?; Ok(Action::SetPcmFilterDac { index: parse_i(parts[1])? }) }
        "set_pcm_filter_adc" => { need(2)?; Ok(Action::SetPcmFilterAdc { index: parse_i(parts[1])? }) }
        "set_linein_vol" => { need(2)?; Ok(Action::SetLineinVol { value: parse_i(parts[1])? }) }
        "set_linein_mute" => { need(2)?; Ok(Action::SetLineinMute { value: parse_bool(parts[1])? }) }
        "set_eq_enabled" => { need(2)?; Ok(Action::SetEqEnabled { value: parse_bool(parts[1])? }) }
        "set_eq_band" => { need(3)?; Ok(Action::SetEqBand { index: parse_i(parts[1])?, value: parse_i(parts[2])? }) }
        "set_boost" => {
            need(4)?;
            let band = parts[1].to_string();
            match parts[2] {
                "on" => Ok(Action::SetBoost { band, on: Some(parse_bool(parts[3])?), gain: None }),
                "gain" => Ok(Action::SetBoost { band, on: None, gain: Some(parse_i(parts[3])?) }),
                _ => Err(format!("bad boost command: {cmd}")),
            }
        }
        "set_comp_mode" => { need(2)?; Ok(Action::SetCompMode { mode: parts[1].into() }) }
        "set_stabilizer" => { need(2)?; Ok(Action::SetStabilizer { value: parse_bool(parts[1])? }) }
        "set_surround" => { need(2)?; Ok(Action::SetSurround { value: parse_bool(parts[1])? }) }
        "set_noise_on" => { need(2)?; Ok(Action::SetNoiseOn { value: parse_bool(parts[1])? }) }
        "set_noise_level" => { need(2)?; Ok(Action::SetNoiseLevel { value: parse_i(parts[1])? }) }
        "set_led_mode" => { need(2)?; Ok(Action::SetLedMode { mode: parts[1].into() }) }
        "set_led_brightness" => { need(2)?; Ok(Action::SetLedBrightness { value: parse_i(parts[1])? }) }
        "set_zone_color" => { need(3)?; Ok(Action::SetZoneColor { zone: parts[1].into(), color: parts[2].into() }) }
        "set_led_color" => { need(2)?; Ok(Action::SetLedColor { color: parts[1].into() }) }
        "set_theme" => { need(2)?; Ok(Action::SetTheme { mode: parts[1].into() }) }
        "set_start_minimized" => { need(2)?; Ok(Action::SetStartMinimized { value: parse_bool(parts[1])? }) }
        "set_autostart" => { need(2)?; Ok(Action::SetAutostart { value: parse_bool(parts[1])? }) }
        "apply_sample_rate" => { need(2)?; Ok(Action::ApplySampleRate { rate: parse_i(parts[1])? }) }
        "save_boot_rule" => Ok(Action::SaveBootRule),
        "refresh_device" => Ok(Action::RefreshDevice),
        "select_tab" => { need(2)?; Ok(Action::SelectTab { index: parse_i(parts[1])? }) }
        "show_window" => Ok(Action::ShowWindow),
        "hide_window" => Ok(Action::HideWindow),
        "toggle_window" => Ok(Action::ToggleWindow),
        "quit" => Ok(Action::Quit),
        _ => Err(format!("unknown UI command: {cmd}")),
    }
}

fn system_dark() -> bool {
    if let Some(out) = pipewire::run_with_timeout(
        "gsettings",
        &["get", "org.gnome.desktop.interface", "color-scheme"],
        1,
    ) {
        let s = out.stdout.to_lowercase();
        if s.contains("prefer-dark") {
            return true;
        }
        if s.contains("prefer-light") || s.contains("default") {
            return false;
        }
    }
    if let Ok(gtk) = std::fs::read_to_string(dirs::config_dir().unwrap_or_default().join("gtk-3.0/settings.ini")) {
        if gtk.contains("gtk-application-prefer-dark-theme=1") || gtk.contains("gtk-application-prefer-dark-theme=true") {
            return true;
        }
    }
    if let Ok(theme) = std::env::var("GTK_THEME") {
        if theme.to_lowercase().contains("dark") {
            return true;
        }
    }
    if let Ok(cfg) = std::fs::read_to_string(dirs::config_dir().unwrap_or_default().join("gtk-4.0/settings.ini")) {
        if cfg.contains("gtk-application-prefer-dark-theme=1") || cfg.contains("gtk-application-prefer-dark-theme=true") {
            return true;
        }
    }
    true
}

fn effective_dark(st: &State) -> bool {
    match st.theme.as_str() {
        "dark" => true,
        "light" => false,
        _ => system_dark(),
    }
}

fn autostart_enabled() -> bool {
    dirs::config_dir()
        .map(|d| d.join("autostart").join("nu-audio-control.desktop").exists())
        .unwrap_or(false)
}

fn sh_single_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

fn build_boot_rule(st: &State, info: &DeviceInfo) -> String {
    let vid = info.vid;
    let pid = info.pid;
    let exe = std::env::current_exe()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|_| "nu-audio-control".into());
    let yesno = |b: bool| if b { "on" } else { "off" };
    let cmd = format!(
        "{} --output {} --hp-vol-l {} --hp-vol-r {} --hp-mute {} --line-mute {} --mic {} --mic-boost {} --pcm-filter-dac {} --pcm-filter-adc {} --led-mode {} --led-brightness {} --led-a {} --led-b {} --led-c {}",
        exe,
        st.output,
        st.hp_vol_l,
        st.hp_vol_r,
        yesno(st.hp_mute),
        yesno(st.line_mute),
        st.mic,
        st.mic_boost,
        st.pcm_filter_dac,
        st.pcm_filter_adc,
        st.led_mode,
        st.led_brightness,
        st.led_a.trim_start_matches('#'),
        st.led_b.trim_start_matches('#'),
        st.led_c.trim_start_matches('#'),
    );
    format!(
        "SUBSYSTEM==\"usb\", ATTR{{idVendor}}==\"{vid:04x}\", ATTR{{idProduct}}==\"{pid:04x}\", MODE=\"0660\", GROUP=\"audio\", TAG+=\"uaccess\", TAG+=\"seat\", RUN{{builtin}}+=\"uaccess\"\nACTION==\"add\", SUBSYSTEM==\"usb\", ATTR{{idVendor}}==\"{vid:04x}\", ATTR{{idProduct}}==\"{pid:04x}\", RUN+=\"{cmd}\"\n"
    )
}

fn save_boot_rule(st: &State, info: &DeviceInfo) -> String {
    let rule = build_boot_rule(st, info);
    if pipewire::dry_run() {
        return format!("Dry run: boot rule prepared ({} bytes), not written.", rule.len());
    }
    let vid = info.vid;
    let shell = format!(
        "printf '%s' {} > /etc/udev/rules.d/69-evga-nu-audio.rules && rm -f /etc/udev/rules.d/99-evga-nu-audio.rules && udevadm control --reload-rules && udevadm trigger --action=change --subsystem-match=usb --attr-match=idVendor={vid:04x}",
        sh_single_quote(&rule)
    );
    match pipewire::run_with_timeout("pkexec", &["sh", "-c", &shell], 120) {
        Some(out) if out.success => "Boot udev rule updated and re-applied.".into(),
        Some(out) => format!("Failed to save boot rule: {}", if out.stderr.trim().is_empty() { "polkit/pkexec failed" } else { out.stderr.trim() }),
        None => "Failed to save boot rule: pkexec is unavailable.".into(),
    }
}

struct PendingState {
    hw_due: Option<(Instant, bool)>,
    dsp_due: Option<Instant>,
    linein_due: Option<Instant>,
}

pub struct Backend {
    pub state: State,
    pub info: DeviceInfo,
    dsp_rt: DspRuntime,
    pending: PendingState,
    status: String,
    message: String,
    active_tab: i32,
    quit_requested: bool,
    window_action: Option<UiEvent>,
}

impl Backend {
    pub fn new() -> Self {
        let mut state = State::load();
        let info = crate::hardware::detect();
        state.normalize();
        let mut backend = Self {
            state,
            info,
            dsp_rt: DspRuntime::default(),
            pending: PendingState { hw_due: None, dsp_due: None, linein_due: None },
            status: "Ready".into(),
            message: String::new(),
            active_tab: 0,
            quit_requested: false,
            window_action: None,
        };
        if std::env::var("NU_AUDIO_SKIP_APPLY").map(|v| v == "1").unwrap_or(false) {
            backend.status = "Ready (startup apply skipped)".into();
        } else {
            match pipewire::apply_dsp(&mut backend.state, &mut backend.dsp_rt) {
                Ok(()) => {
                    backend.state.save();
                    backend.status = "Ready".into();
                }
                Err(w) => {
                    backend.state.save();
                    backend.status = w;
                }
            }
        }
        backend
    }

    pub fn snapshot(&self) -> Snapshot {
        Snapshot {
            state: self.state.clone(),
            info: self.info.clone(),
            dark: effective_dark(&self.state),
            status: self.status.clone(),
            message: self.message.clone(),
            active_tab: self.active_tab,
            sample_rates: sample_rate_choices(&self.info),
            autostart: autostart_enabled(),
        }
    }

    pub fn snapshot_json(&self) -> Value {
        json!({
            "ok": true,
            "status": self.status,
            "message": self.message,
            "state": self.state,
            "device": self.info,
            "effective_dark": effective_dark(&self.state),
            "active_tab": self.active_tab,
            "sample_rates": sample_rate_choices(&self.info),
            "autostart": autostart_enabled(),
        })
    }

    pub fn take_window_action(&mut self) -> Option<UiEvent> {
        self.window_action.take()
    }

    fn mark_hw(&mut self, send_led: bool, immediate: bool) {
        if immediate {
            self.pending.hw_due = Some((Instant::now(), send_led));
            self.flush_hw();
        } else {
            let now = Instant::now();
            let delay = if send_led { 120 } else { 200 };
            self.pending.hw_due = Some((now + Duration::from_millis(delay), send_led));
        }
    }

    fn mark_dsp(&mut self, immediate: bool) {
        if immediate {
            self.pending.dsp_due = Some(Instant::now());
            self.flush_dsp();
        } else {
            self.pending.dsp_due = Some(Instant::now() + Duration::from_millis(80));
        }
    }

    fn mark_linein(&mut self, immediate: bool) {
        if immediate {
            self.pending.linein_due = Some(Instant::now());
            self.flush_linein();
        } else {
            self.pending.linein_due = Some(Instant::now() + Duration::from_millis(80));
        }
    }

    pub fn flush_hw(&mut self) {
        let Some((_, send_led)) = self.pending.hw_due.take() else { return; };
        let _ = self.state.save();
        match usb::apply_all(&self.state, send_led) {
            Ok(()) => self.status = "Hardware updated".into(),
            Err(e) => self.status = e,
        }
    }

    pub fn flush_dsp(&mut self) {
        if self.pending.dsp_due.take().is_none() {
            return;
        }
        match pipewire::apply_dsp(&mut self.state, &mut self.dsp_rt) {
            Ok(()) => self.status = "Effects updated live".into(),
            Err(w) => self.status = w,
        }
        let _ = self.state.save();
    }

    pub fn flush_linein(&mut self) {
        if self.pending.linein_due.take().is_none() {
            return;
        }
        let ok = pipewire::apply_linein(self.state.linein_vol, self.state.linein_mute);
        self.status = if ok { "Line-in updated".into() } else { "Line-in control unavailable".into() };
    }

    pub fn flush_all_pending(&mut self) {
        if self.pending.hw_due.is_some() {
            self.flush_hw();
        }
        if self.pending.dsp_due.is_some() {
            self.flush_dsp();
        }
        if self.pending.linein_due.is_some() {
            self.flush_linein();
        }
    }

    fn tick(&mut self) -> bool {
        let now = Instant::now();
        let mut changed = false;
        if let Some((due, _)) = self.pending.hw_due {
            if now >= due {
                self.flush_hw();
                changed = true;
            }
        }
        if let Some(due) = self.pending.dsp_due {
            if now >= due {
                self.flush_dsp();
                changed = true;
            }
        }
        if let Some(due) = self.pending.linein_due {
            if now >= due {
                self.flush_linein();
                changed = true;
            }
        }
        changed
    }

    /// Returns (changed, extra details for Describe).
    pub fn handle_action(&mut self, action: Action, immediate: bool) -> (bool, Option<Value>) {
        let mut changed = true;
        let mut extra: Option<Value> = None;
        match action {
            Action::GetState => changed = false,
            Action::Describe => {
                changed = false;
                extra = Some(json!({"actions": action_catalog()}));
            }
            Action::SetOutput { value } => {
                let canonical = match value.as_str() {
                    "back" | "headphone" => "back",
                    "front" => "front",
                    "auto" | "rca" | "lineout" => "rca",
                    _ => { self.status = "Invalid output value".into(); return (false, None); }
                };
                self.state.output = canonical.into();
                self.state.save();
                self.mark_hw(false, true);
            }
            Action::SetHpVolL { value } => {
                let v = value.clamp(0, 100);
                self.state.hp_vol_l = v;
                if self.state.hp_link {
                    self.state.hp_vol_r = v;
                }
                self.state.save();
                self.mark_hw(false, immediate);
            }
            Action::SetHpVolR { value } => {
                let v = value.clamp(0, 100);
                self.state.hp_vol_r = v;
                if self.state.hp_link {
                    self.state.hp_vol_l = v;
                }
                self.state.save();
                self.mark_hw(false, immediate);
            }
            Action::SetHpLink { value } => {
                self.state.hp_link = value;
                if value {
                    self.state.hp_vol_r = self.state.hp_vol_l;
                    self.state.save();
                    self.mark_hw(false, true);
                } else {
                    self.state.save();
                }
            }
            Action::SetHpMute { value } => {
                self.state.hp_mute = value;
                self.state.save();
                self.mark_hw(false, true);
            }
            Action::SetLineMute { value } => {
                self.state.line_mute = value;
                self.state.save();
                self.mark_hw(false, true);
            }
            Action::SetMic { value } => {
                if !["auto", "back", "front"].contains(&value.as_str()) {
                    self.status = "Invalid mic source".into();
                    return (false, None);
                }
                self.state.mic = value;
                self.state.save();
                self.mark_hw(false, true);
            }
            Action::SetMicBoost { value } => {
                if !MIC_BOOST_STEPS.contains(&value) {
                    self.status = "Invalid mic boost; use 0, 10, 20, or 30".into();
                    return (false, None);
                }
                self.state.mic_boost = value;
                self.state.save();
                self.mark_hw(false, true);
            }
            Action::SetPcmFilterDac { index } => {
                self.state.pcm_filter_dac = index.clamp(0, 5);
                self.state.save();
                self.mark_hw(false, true);
            }
            Action::SetPcmFilterAdc { index } => {
                self.state.pcm_filter_adc = index.clamp(0, 3);
                self.state.save();
                self.mark_hw(false, true);
            }
            Action::SetLineinVol { value } => {
                self.state.linein_vol = value.clamp(0, 100);
                self.state.save();
                self.mark_linein(immediate);
            }
            Action::SetLineinMute { value } => {
                self.state.linein_mute = value;
                self.state.save();
                self.mark_linein(immediate);
            }
            Action::SetEqEnabled { value } => {
                self.state.eq_enabled = value;
                self.state.save();
                self.mark_dsp(immediate);
            }
            Action::SetEqPreset { preset } => {
                if !EQ_PRESET_NAMES.contains(&preset.as_str()) {
                    self.status = "Invalid EQ preset".into();
                    return (false, None);
                }
                self.state.eq_preset = preset.clone();
                self.state.eq_bands = state::eq_preset(&preset).to_vec();
                if preset != "Flat" {
                    self.state.eq_enabled = true;
                }
                self.state.save();
                self.mark_dsp(immediate);
            }
            Action::SetEqBand { index, value } => {
                if !(0..10).contains(&index) {
                    self.status = "EQ band index must be 0..9".into();
                    return (false, None);
                }
                if self.state.eq_bands.len() < 10 {
                    self.state.eq_bands.resize(10, 0);
                }
                self.state.eq_bands[index as usize] = value.clamp(-12, 12);
                self.state.eq_enabled = true;
                self.state.save();
                self.mark_dsp(immediate);
            }
            Action::SetBoost { band, on, gain } => {
                if on.is_none() && gain.is_none() {
                    self.status = "set_boost requires on and/or gain".into();
                    return (false, None);
                }
                let band_name = band.to_lowercase();
                match band_name.as_str() {
                    "bass" => {
                        if let Some(v) = on { self.state.bass_on = v; }
                        if let Some(v) = gain { self.state.bass_gain = v.clamp(0, 12); self.state.bass_on = true; }
                    }
                    "voice" => {
                        if let Some(v) = on { self.state.voice_on = v; }
                        if let Some(v) = gain { self.state.voice_gain = v.clamp(0, 12); self.state.voice_on = true; }
                    }
                    "treble" => {
                        if let Some(v) = on { self.state.treb_on = v; }
                        if let Some(v) = gain { self.state.treb_gain = v.clamp(0, 12); self.state.treb_on = true; }
                    }
                    _ => { self.status = "Invalid boost band; use bass, voice, or treble".into(); return (false, None); }
                }
                self.state.save();
                self.mark_dsp(immediate);
            }
            Action::SetCompMode { mode } => {
                if !state::COMP_MODES.contains(&mode.as_str()) {
                    self.status = "Invalid Smart Loudness mode".into();
                    return (false, None);
                }
                self.state.comp_mode = mode;
                self.state.save();
                self.mark_dsp(immediate);
            }
            Action::SetStabilizer { value } => {
                self.state.stabilizer = value;
                self.state.save();
                self.mark_dsp(immediate);
            }
            Action::SetSurround { value } => {
                self.state.surround = value;
                self.state.save();
                self.mark_dsp(immediate);
            }
            Action::SetReverbRoom { room } => {
                if !REVERB_ROOM_NAMES.contains(&room.as_str()) {
                    self.status = "Invalid reverb room".into();
                    return (false, None);
                }
                self.state.reverb_room = room;
                self.state.save();
                self.mark_dsp(immediate);
            }
            Action::SetNoiseOn { value } => {
                self.state.noise_on = value;
                self.state.save();
                self.mark_dsp(immediate);
            }
            Action::SetNoiseLevel { value } => {
                self.state.noise_level = value.clamp(0, 100);
                self.state.save();
                self.mark_dsp(immediate);
            }
            Action::SetLedMode { mode } => {
                let normalized = match mode.as_str() {
                    "cycle" => "rainbow",
                    "reactive" => "lightning",
                    other if LED_MODE_NAMES.contains(&other) => other,
                    _ => { self.status = "Invalid LED mode".into(); return (false, None); }
                };
                self.state.led_mode = normalized.into();
                self.state.save();
                self.mark_hw(true, true);
            }
            Action::SetLedBrightness { value } => {
                self.state.led_brightness = value.clamp(0, 100);
                self.state.save();
                self.mark_hw(true, immediate);
            }
            Action::SetZoneColor { zone, color } => {
                let Ok(hex) = state::normalize_hex_color(&color) else {
                    self.status = "Invalid color; use a hex color like #ff0000".into();
                    return (false, None);
                };
                match zone.as_str() {
                    "led_a" => self.state.led_a = hex,
                    "led_b" => self.state.led_b = hex,
                    "led_c" => self.state.led_c = hex,
                    _ => { self.status = "Invalid zone; use led_a, led_b, or led_c".into(); return (false, None); }
                }
                self.state.save();
                self.mark_hw(true, true);
            }
            Action::SetLedColor { color } => {
                let Ok(hex) = state::normalize_hex_color(&color) else {
                    self.status = "Invalid color; use a hex color like #ff0000".into();
                    return (false, None);
                };
                self.state.led_a = hex.clone();
                self.state.led_b = hex.clone();
                self.state.led_c = hex;
                self.state.save();
                self.mark_hw(true, true);
            }
            Action::SetTheme { mode } => {
                let normalized = match mode.as_str() {
                    "auto" | "system" => "system",
                    "dark" => "dark",
                    "light" => "light",
                    _ => { self.status = "Invalid theme; use system, dark, or light".into(); return (false, None); }
                };
                self.state.theme = normalized.into();
                self.state.save();
                self.status = if normalized == "system" {
                    format!("Theme: Auto ({})", if effective_dark(&self.state) { "dark" } else { "light" })
                } else if normalized == "dark" {
                    "Theme: Dark".into()
                } else {
                    "Theme: Light".into()
                };
            }
            Action::SetStartMinimized { value } => {
                self.state.start_minimized = value;
                self.state.save();
                if autostart_enabled() {
                    let _ = crate::install_autostart();
                }
                self.status = if value { "Start minimized enabled".into() } else { "Start minimized disabled".into() };
            }
            Action::SetAutostart { value } => {
                let result = if value { crate::install_autostart() } else { crate::uninstall_autostart() };
                match result {
                    Ok(msg) => {
                        self.status = msg.clone();
                        self.message = msg;
                    }
                    Err(e) => {
                        let msg = format!("Autostart update failed: {e}");
                        self.status = msg.clone();
                        self.message = msg;
                    }
                }
            }
            Action::ApplySampleRate { rate } => {
                if rate <= 0 {
                    self.status = "Invalid sample rate".into();
                    return (false, None);
                }
                self.state.sample_rate = rate;
                self.state.save();
                let ok = pipewire::apply_sample_rate(rate);
                self.message = if ok {
                    format!("PipeWire clock forced to {:.1} kHz. Hardware format is set by the device.", rate as f64 / 1000.0)
                } else {
                    "Sample-rate control unavailable (pw-metadata failed).".into()
                };
                self.status = self.message.clone();
            }
            Action::SaveBootRule => {
                self.message = save_boot_rule(&self.state, &self.info);
                self.status = self.message.clone();
            }
            Action::RefreshDevice => {
                self.info = crate::hardware::detect();
                self.status = "Device information refreshed".into();
            }
            Action::SelectTab { index } => {
                self.active_tab = index.clamp(0, 3);
                changed = true;
            }
            Action::ShowWindow => {
                self.window_action = Some(UiEvent::ShowWindow);
                self.status = "Window shown".into();
            }
            Action::HideWindow => {
                self.window_action = Some(UiEvent::HideWindow);
                self.status = "Window hidden".into();
            }
            Action::ToggleWindow => {
                self.window_action = Some(UiEvent::ToggleWindow);
                self.status = "Window toggled".into();
            }
            Action::Quit => {
                self.quit_requested = true;
                self.status = "Quit requested".into();
            }
        }
        (changed, extra)
    }

    /// Run the background worker loop. Delivers snapshots through `emit`.
    pub fn run(mut self, rx: Receiver<Request>, emit: impl Fn(UiEvent)) {
        emit(UiEvent::Snapshot(Box::new(self.snapshot())));
        loop {
            match rx.recv_timeout(Duration::from_millis(25)) {
                Ok(Request::Ui(action)) => {
                    let is_quit = matches!(action, Action::Quit);
                    let (changed, _) = self.handle_action(action, false);
                    if let Some(ev) = self.take_window_action() {
                        emit(ev);
                    }
                    if self.quit_requested {
                        emit(UiEvent::Quit);
                        break;
                    }
                    if changed {
                        // Snapshot immediately for responsiveness; pending work flushes later.
                        emit(UiEvent::Snapshot(Box::new(self.snapshot())));
                    }
                    if is_quit { break; }
                }
                Ok(Request::Agent { action, reply }) => {
                    let is_describe = matches!(action, Action::Describe);
                    let (_changed, extra) = self.handle_action(action, true);
                    self.flush_all_pending();
                    let mut resp = self.snapshot_json();
                    if is_describe {
                        if let Some(Value::Object(map)) = extra {
                            for (k, v) in map {
                                resp[k] = v;
                            }
                        }
                    }
                    if let Some(ev) = self.take_window_action() {
                        emit(ev);
                    }
                    let _ = reply.send(resp);
                    emit(UiEvent::Snapshot(Box::new(self.snapshot())));
                    if self.quit_requested {
                        emit(UiEvent::Quit);
                        break;
                    }
                }
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
            }
            if self.tick() {
                emit(UiEvent::Snapshot(Box::new(self.snapshot())));
            }
            if self.quit_requested {
                emit(UiEvent::Quit);
                break;
            }
        }
    }
}

pub fn spawn_backend(emit: impl Fn(UiEvent) + Send + 'static) -> Sender<Request> {
    let (tx, rx) = std::sync::mpsc::channel::<Request>();
    std::thread::Builder::new()
        .name("nu-audio-backend".into())
        .spawn(move || {
            let backend = Backend::new();
            backend.run(rx, emit);
        })
        .expect("failed to spawn backend worker");
    tx
}

