use crate::pipewire;
use crate::state::{normalize_hex_color, State};

/// One-shot hardware CLI used by udev boot rules and compatible with the old
/// `nu-audio-ctl` flags. It updates state.json and applies the reports without
/// starting the GUI.
pub fn run(args: &[String]) -> i32 {
    let mut st = State::load();
    let mut i = 0;
    let mut linein_changed = false;
    let mut rate_changed = false;
    while i < args.len() {
        let arg = args[i].as_str();
        let next = |i: &mut usize| -> Option<String> {
            *i += 1;
            args.get(*i).cloned()
        };
        match arg {
            "--output" | "-o" => {
                if let Some(v) = next(&mut i) { st.output = v; }
            }
            "--hp-vol" | "-v" => {
                if let Some(v) = next(&mut i) {
                    if let Ok(n) = v.parse::<i32>() {
                        st.hp_vol_l = n.clamp(0, 100);
                        st.hp_vol_r = n.clamp(0, 100);
                    }
                }
            }
            "--hp-vol-l" => {
                if let Some(v) = next(&mut i) {
                    if let Ok(n) = v.parse::<i32>() { st.hp_vol_l = n.clamp(0, 100); }
                }
            }
            "--hp-vol-r" => {
                if let Some(v) = next(&mut i) {
                    if let Ok(n) = v.parse::<i32>() { st.hp_vol_r = n.clamp(0, 100); }
                }
            }
            "--hp-mute" => {
                if let Some(v) = next(&mut i) { st.hp_mute = v == "on"; }
            }
            "--line-mute" => {
                if let Some(v) = next(&mut i) { st.line_mute = v == "on"; }
            }
            "--mic" => {
                if let Some(v) = next(&mut i) { st.mic = v; }
            }
            "--mic-boost" => {
                if let Some(v) = next(&mut i) {
                    if let Ok(n) = v.parse::<i32>() { st.mic_boost = n; }
                }
            }
            "--pcm-filter-dac" => {
                if let Some(v) = next(&mut i) {
                    if let Ok(n) = v.parse::<i32>() { st.pcm_filter_dac = n.clamp(0, 5); }
                }
            }
            "--pcm-filter-adc" => {
                if let Some(v) = next(&mut i) {
                    if let Ok(n) = v.parse::<i32>() { st.pcm_filter_adc = n.clamp(0, 3); }
                }
            }
            "--linein-vol" => {
                if let Some(v) = next(&mut i) {
                    if let Ok(n) = v.parse::<i32>() {
                        st.linein_vol = n.clamp(0, 100);
                        linein_changed = true;
                    }
                }
            }
            "--linein-mute" => {
                if let Some(v) = next(&mut i) { st.linein_mute = v == "on"; linein_changed = true; }
            }
            "--led-mode" => {
                if let Some(v) = next(&mut i) { st.led_mode = v; }
            }
            "--led-brightness" => {
                if let Some(v) = next(&mut i) {
                    if let Ok(n) = v.parse::<i32>() { st.led_brightness = n.clamp(0, 100); }
                }
            }
            "--led-color" => {
                if let Some(v) = next(&mut i) {
                    if let Ok(hex) = normalize_hex_color(&v) {
                        st.led_a = hex.clone();
                        st.led_b = hex.clone();
                        st.led_c = hex;
                    }
                }
            }
            "--led-a" => {
                if let Some(v) = next(&mut i) {
                    if let Ok(hex) = normalize_hex_color(&v) { st.led_a = hex; }
                }
            }
            "--led-b" => {
                if let Some(v) = next(&mut i) {
                    if let Ok(hex) = normalize_hex_color(&v) { st.led_b = hex; }
                }
            }
            "--led-c" => {
                if let Some(v) = next(&mut i) {
                    if let Ok(hex) = normalize_hex_color(&v) { st.led_c = hex; }
                }
            }
            "--sample-rate" => {
                if let Some(v) = next(&mut i) {
                    if let Ok(n) = v.parse::<i32>() { st.sample_rate = n; rate_changed = true; }
                }
            }
            _ => {}
        }
        i += 1;
    }
    st.normalize();
    st.save();
    match crate::usb::apply_all(&st, true) {
        Ok(()) => {
            if linein_changed {
                pipewire::apply_linein(st.linein_vol, st.linein_mute);
            }
            if rate_changed {
                pipewire::apply_sample_rate(st.sample_rate);
            }
            println!("OK: out={} hp={}% / {}% mic={}(+{}dB) dac_flt={} led={}", st.output, st.hp_vol_l, st.hp_vol_r, st.mic, st.mic_boost, st.pcm_filter_dac, st.led_mode);
            0
        }
        Err(e) => {
            eprintln!("{e}");
            1
        }
    }
}

pub fn looks_like_legacy_cli(args: &[String]) -> bool {
    const FLAGS: [&str; 20] = [
        "--output", "-o", "--hp-vol", "-v", "--hp-vol-l", "--hp-vol-r", "--hp-mute", "--line-mute", "--mic", "--mic-boost",
        "--pcm-filter-dac", "--pcm-filter-adc", "--linein-vol", "--linein-mute", "--led-mode", "--led-brightness", "--led-color",
        "--led-a", "--led-b", "--led-c",
    ];
    args.iter().any(|a| FLAGS.contains(&a.as_str())) || args.iter().any(|a| a == "--sample-rate")
}
