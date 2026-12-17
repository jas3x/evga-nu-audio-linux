use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::fs;
use std::path::PathBuf;

pub const DEFAULT_EQ_PRESET: &str = "Flat";
pub const EQ_PRESET_NAMES: [&str; 6] = ["Flat", "Music", "Gaming", "Cinema", "Bass Boost", "Voice Clarity"];
pub const MIC_BOOST_STEPS: [i32; 4] = [0, 10, 20, 30];
pub const SAMPLE_RATES: [i32; 8] = [44100, 48000, 88200, 96000, 176400, 192000, 352800, 384000];

pub const EQ_FREQS_HZ: [i32; 10] = [31, 63, 125, 250, 500, 1000, 2000, 4000, 8000, 16000];

pub const DAC_FILTERS: [&str; 6] = [
    "Sharp Roll-Off",
    "Slow Roll-Off",
    "Short Delay Sharp (Default)",
    "Short Delay Slow",
    "Super Slow Roll-Off",
    "Low Dispersion Short Delay",
];
pub const ADC_FILTERS: [&str; 4] = [
    "Sharp Roll-Off (Default)",
    "Slow Roll-Off",
    "Short Delay Sharp",
    "Short Delay Slow",
];

/// Reverb room: (roomsize metres, reverb time seconds, damping, wet mix)
pub const REVERB_ROOM_NAMES: [&str; 7] = ["Off", "Studio", "Theater", "Live", "Cave", "Church", "Stadium"];
pub const REVERB_ROOMS: [(&str, Option<(f64, f64, f64, f64)>); 7] = [
    ("Off", None),
    ("Studio", Some((12.0, 0.6, 0.55, 0.16))),
    ("Theater", Some((35.0, 1.6, 0.45, 0.22))),
    ("Live", Some((25.0, 1.3, 0.30, 0.26))),
    ("Cave", Some((150.0, 4.5, 0.20, 0.34))),
    ("Church", Some((90.0, 4.0, 0.35, 0.32))),
    ("Stadium", Some((250.0, 6.0, 0.28, 0.28))),
];
pub const COMP_MODES: [&str; 4] = ["Off", "Softer", "Balanced", "Louder"];
pub const SURROUND_WIDTH: f64 = 96.0;

pub const LED_MODE_NAMES: [&str; 11] = [
    "off", "static", "pulse", "breathing", "rainbow", "wave", "mist", "sonic", "lightning", "firework", "frequency",
];
pub const LED_MODE_LABELS: [&str; 11] = [
    "Off", "Static", "Pulse", "Breathe", "Rainbow", "Wave", "Mist", "Sonic", "Lightning", "Fireworks", "Frequency",
];

pub fn eq_preset(name: &str) -> [i32; 10] {
    match name {
        "Music" => [4, 3, 1, 0, -1, 0, 2, 3, 4, 4],
        "Gaming" => [-2, -1, 0, 1, 2, 4, 6, 6, 4, 2],
        "Cinema" => [5, 4, 2, 0, -1, 1, 2, 3, 4, 3],
        "Bass Boost" => [7, 6, 4, 2, 0, 0, 0, 0, 0, 0],
        "Voice Clarity" => [-3, -2, 0, 2, 4, 5, 4, 2, 0, -1],
        _ => [0; 10],
    }
}

pub fn comp_values(mode: &str) -> (f64, f64, f64) {
    match mode {
        "Softer" => (-12.0, 2.0, 4.0),
        "Balanced" => (-15.0, 3.0, 8.0),
        "Louder" => (-18.0, 4.0, 12.0),
        _ => (0.0, 1.0, 0.0),
    }
}

pub fn reverb_values(room: &str) -> Option<(f64, f64, f64, f64)> {
    REVERB_ROOMS.iter().find(|(name, _)| *name == room).and_then(|(_, v)| *v)
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    pub output: String,
    pub hp_vol_l: i32,
    pub hp_vol_r: i32,
    pub hp_link: bool,
    pub hp_mute: bool,
    pub line_mute: bool,
    pub mic: String,
    pub mic_boost: i32,
    pub linein_vol: i32,
    pub linein_mute: bool,
    pub pcm_filter_dac: i32,
    pub pcm_filter_adc: i32,
    pub sample_rate: i32,
    pub bit_depth: i32,
    pub theme: String,
    pub eq_enabled: bool,
    pub eq_preset: String,
    pub eq_bands: Vec<i32>,
    pub bass_on: bool,
    pub bass_gain: i32,
    pub voice_on: bool,
    pub voice_gain: i32,
    pub treb_on: bool,
    pub treb_gain: i32,
    pub comp_mode: String,
    pub stabilizer: bool,
    pub surround: bool,
    pub reverb_room: String,
    pub noise_on: bool,
    pub noise_level: i32,
    pub led_mode: String,
    pub led_brightness: i32,
    pub led_a: String,
    pub led_b: String,
    pub led_c: String,
    pub start_minimized: bool,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            output: "back".into(),
            hp_vol_l: 100,
            hp_vol_r: 100,
            hp_link: true,
            hp_mute: false,
            line_mute: false,
            mic: "auto".into(),
            mic_boost: 0,
            linein_vol: 100,
            linein_mute: false,
            pcm_filter_dac: 2,
            pcm_filter_adc: 0,
            sample_rate: 48000,
            bit_depth: 32,
            theme: "system".into(),
            eq_enabled: false,
            eq_preset: DEFAULT_EQ_PRESET.into(),
            eq_bands: vec![0; 10],
            bass_on: false,
            bass_gain: 4,
            voice_on: false,
            voice_gain: 4,
            treb_on: false,
            treb_gain: 4,
            comp_mode: "Off".into(),
            stabilizer: false,
            surround: false,
            reverb_room: "Off".into(),
            noise_on: false,
            noise_level: 50,
            led_mode: "static".into(),
            led_brightness: 100,
            led_a: "#ff0000".into(),
            led_b: "#00ff00".into(),
            led_c: "#0066ff".into(),
            start_minimized: false,
            extra: Map::new(),
        }
    }
}

pub fn state_path() -> PathBuf {
    if let Ok(p) = std::env::var("NU_AUDIO_STATE_PATH") {
        return PathBuf::from(p);
    }
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("nu-audio-ctl")
        .join("state.json")
}

impl State {
    pub fn load() -> Self {
        let path = state_path();
        let mut st = match fs::read_to_string(&path) {
            Ok(txt) => serde_json::from_str::<State>(&txt).unwrap_or_default(),
            Err(_) => State::default(),
        };
        st.normalize();
        st
    }

    pub fn normalize(&mut self) {
        // Preserve legacy aliases / values from older state files.
        self.led_mode = match self.led_mode.as_str() {
            "cycle" => "rainbow".into(),
            "reactive" => "lightning".into(),
            other if LED_MODE_NAMES.contains(&other) => other.into(),
            _ => "static".into(),
        };
        if !REVERB_ROOM_NAMES.contains(&self.reverb_room.as_str()) {
            self.reverb_room = "Off".into();
        }
        if !COMP_MODES.contains(&self.comp_mode.as_str()) {
            self.comp_mode = "Off".into();
        }
        if !EQ_PRESET_NAMES.contains(&self.eq_preset.as_str()) {
            self.eq_preset = DEFAULT_EQ_PRESET.into();
        }
        if !["system", "auto", "dark", "light"].contains(&self.theme.as_str()) {
            self.theme = "system".into();
        }
        if self.eq_bands.len() < 10 {
            self.eq_bands.resize(10, 0);
        }
        self.eq_bands.truncate(10);
        for b in &mut self.eq_bands {
            *b = (*b).clamp(-12, 12);
        }
        self.hp_vol_l = self.hp_vol_l.clamp(0, 100);
        self.hp_vol_r = self.hp_vol_r.clamp(0, 100);
        self.linein_vol = self.linein_vol.clamp(0, 100);
        self.noise_level = self.noise_level.clamp(0, 100);
        self.led_brightness = self.led_brightness.clamp(0, 100);
        self.bass_gain = self.bass_gain.clamp(0, 12);
        self.voice_gain = self.voice_gain.clamp(0, 12);
        self.treb_gain = self.treb_gain.clamp(0, 12);
        self.pcm_filter_dac = self.pcm_filter_dac.clamp(0, 5);
        self.pcm_filter_adc = self.pcm_filter_adc.clamp(0, 3);
        if !MIC_BOOST_STEPS.contains(&self.mic_boost) {
            self.mic_boost = 0;
        }
        self.led_a = normalize_hex_color(&self.led_a).unwrap_or_else(|_| "#ff0000".into());
        self.led_b = normalize_hex_color(&self.led_b).unwrap_or_else(|_| "#00ff00".into());
        self.led_c = normalize_hex_color(&self.led_c).unwrap_or_else(|_| "#0066ff".into());
    }

    pub fn save(&self) {
        let path = state_path();
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(txt) = serde_json::to_string_pretty(self) {
            let _ = fs::write(path, txt);
        }
    }

    pub fn vol_to_atten(vol: i32) -> u8 {
        let v = vol.clamp(0, 100);
        if v > 0 {
            (0x32 - (v / 2)).clamp(0, 0x3F) as u8
        } else {
            0x3F
        }
    }

    pub fn fmt_db(vol: i32) -> String {
        let a = Self::vol_to_atten(vol);
        if a > 0 {
            format!("-{} dB ({}%)", a, vol.clamp(0, 100))
        } else {
            format!("0 dB ({}%)", vol.clamp(0, 100))
        }
    }
}

pub fn normalize_hex_color(s: &str) -> Result<String, String> {
    let mut s = s.trim().to_string();
    if !s.starts_with('#') {
        s.insert(0, '#');
    }
    if s.len() == 4 {
        let chars: Vec<char> = s.chars().skip(1).collect();
        s = format!("#{}{}{}{}{}{}", chars[0], chars[0], chars[1], chars[1], chars[2], chars[2]);
    }
    if s.len() != 7 || !s[1..].chars().all(|c| c.is_ascii_hexdigit()) {
        return Err("expected a hex color like #ff0000".into());
    }
    Ok(s.to_lowercase())
}

pub fn hex_to_rgb(h: &str) -> (u8, u8, u8) {
    let h = h.trim_start_matches('#');
    if h.len() == 6 {
        if let (Ok(r), Ok(g), Ok(b)) = (
            u8::from_str_radix(&h[0..2], 16),
            u8::from_str_radix(&h[2..4], 16),
            u8::from_str_radix(&h[4..6], 16),
        ) {
            return (r, g, b);
        }
    }
    (255, 0, 0)
}

pub fn rgb_to_hex(r: u8, g: u8, b: u8) -> String {
    format!("#{:02x}{:02x}{:02x}", r, g, b)
}
