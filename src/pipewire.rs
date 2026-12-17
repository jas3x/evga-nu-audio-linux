use std::fs;
use std::path::Path;

pub const DSP_CONF_MARKER: &str =
    "# nu-audio-dsp-v4: static graph with GVerb reverb, spatializer, live control updates via pw-cli Props";

pub fn dry_run() -> bool {
    std::env::var("NU_AUDIO_DRY_RUN").map(|v| v == "1" || v.eq_ignore_ascii_case("true")).unwrap_or(false)
}

pub fn conf_dir() -> std::path::PathBuf {
    if let Ok(p) = std::env::var("NU_AUDIO_PIPEWIRE_CONF_DIR") {
        return std::path::PathBuf::from(p);
    }
    dirs::config_dir()
        .unwrap_or_else(|| std::path::PathBuf::from("."))
        .join("pipewire")
        .join("pipewire.conf.d")
}

pub fn dsp_conf_path() -> std::path::PathBuf {
    conf_dir().join("99-nuaudio-dsp.conf")
}

pub fn mic_nr_conf_path() -> std::path::PathBuf {
    conf_dir().join("99-nuaudio-mic-nr.conf")
}

#[derive(Clone, Debug, Default)]
pub struct CmdOutput {
    pub success: bool,
    pub stdout: String,
    pub stderr: String,
}

pub fn run_with_timeout(program: &str, args: &[&str], timeout_secs: u64) -> Option<CmdOutput> {
    use std::io::Read;
    use std::process::{Command, Stdio};
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .ok()?;
    // Drain pipes concurrently so large outputs (pw-dump, pactl list) cannot
    // fill the pipe buffer and block the child while we poll for exit.
    let stdout_pipe = child.stdout.take();
    let stderr_pipe = child.stderr.take();
    let out_thread = std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(mut pipe) = stdout_pipe {
            let _ = pipe.read_to_end(&mut buf);
        }
        buf
    });
    let err_thread = std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(mut pipe) = stderr_pipe {
            let _ = pipe.read_to_end(&mut buf);
        }
        buf
    });
    let start = std::time::Instant::now();
    let mut timed_out = false;
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) => {
                if start.elapsed().as_secs() >= timeout_secs {
                    let _ = child.kill();
                    let _ = child.wait();
                    timed_out = true;
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            Err(_) => return None,
        }
    }
    let status = child.wait().ok()?;
    let stdout = out_thread.join().unwrap_or_default();
    let stderr = err_thread.join().unwrap_or_default();
    Some(CmdOutput {
        success: status.success() && !timed_out,
        stdout: String::from_utf8_lossy(&stdout).to_string(),
        stderr: if timed_out { "timeout".into() } else { String::from_utf8_lossy(&stderr).to_string() },
    })
}

pub fn run_cmd(program: &str, args: &[&str], timeout_secs: u64) -> bool {
    if dry_run() {
        return true;
    }
    run_with_timeout(program, args, timeout_secs).map(|o| o.success).unwrap_or(false)
}

pub fn pactl_lines(args: &[&str]) -> Vec<String> {
    run_with_timeout("pactl", args, 3)
        .map(|o| o.stdout.lines().map(|s| s.to_string()).collect())
        .unwrap_or_default()
}

pub fn find_raw_sink() -> Option<String> {
    if let Ok(v) = std::env::var("NU_AUDIO_RAW_SINK") {
        if !v.is_empty() {
            return Some(v);
        }
    }
    find_raw_node("sinks", "alsa_output.")
}

pub fn find_raw_source() -> Option<String> {
    if let Ok(v) = std::env::var("NU_AUDIO_RAW_SOURCE") {
        if !v.is_empty() {
            return Some(v);
        }
    }
    find_raw_node("sources", "alsa_input.")
}

fn product_tokens() -> Vec<String> {
    let vid = std::env::var("NU_AUDIO_VID").ok().and_then(|s| u16::from_str_radix(s.trim().trim_start_matches("0x"), 16).ok()).unwrap_or(0x3842);
    let pid = std::env::var("NU_AUDIO_PID").ok().and_then(|s| u16::from_str_radix(s.trim().trim_start_matches("0x"), 16).ok()).unwrap_or(0x3100);
    let mut text = std::env::var("NU_AUDIO_PRODUCT").unwrap_or_default().to_lowercase();
    if let Ok(entries) = std::fs::read_dir("/sys/bus/usb/devices") {
        for entry in entries.flatten() {
            let path = entry.path();
            let v = std::fs::read_to_string(path.join("idVendor")).unwrap_or_default();
            let p = std::fs::read_to_string(path.join("idProduct")).unwrap_or_default();
            let v_ok = u16::from_str_radix(v.trim(), 16).map(|x| x == vid).unwrap_or(false);
            let p_ok = u16::from_str_radix(p.trim(), 16).map(|x| x == pid).unwrap_or(false);
            if v_ok && p_ok {
                let prod = std::fs::read_to_string(path.join("product")).unwrap_or_default();
                let man = std::fs::read_to_string(path.join("manufacturer")).unwrap_or_default();
                text = format!("{} {} {}", text, prod.trim(), man.trim());
                break;
            }
        }
    }
    let mut tokens = Vec::new();
    for tok in text.to_lowercase().split(|c: char| !c.is_alphanumeric()) {
        if tok.len() >= 3 && !tokens.iter().any(|t| t == tok) {
            tokens.push(tok.to_string());
        }
    }
    if tokens.is_empty() {
        tokens.push("nuaudio".into());
    }
    tokens
}

fn find_raw_node(kind: &str, prefix: &str) -> Option<String> {
    let lines = pactl_lines(&["list", "short", kind]);
    let tokens = product_tokens();
    let mut candidates: Vec<String> = Vec::new();
    for ln in &lines {
        let parts: Vec<&str> = ln.split_whitespace().collect();
        if parts.len() < 2 {
            continue;
        }
        let name = parts[1];
        if name.ends_with(".monitor") || !name.starts_with(prefix) {
            continue;
        }
        candidates.push(name.to_string());
        let lower = name.to_lowercase();
        if tokens.iter().all(|t| lower.contains(t)) {
            return Some(name.to_string());
        }
    }
    // Do not guess another card; only fall back when a single USB device matches.
    if candidates.len() == 1 {
        candidates.pop()
    } else {
        None
    }
}

pub fn node_exists(kind: &str, name: &str) -> bool {
    pactl_lines(&["list", "short", kind]).iter().any(|ln| {
        let parts: Vec<&str> = ln.split_whitespace().collect();
        parts.len() >= 2 && parts[1] == name
    })
}

pub fn get_default(kind: &str) -> Option<String> {
    let arg = format!("get-default-{kind}");
    let out = run_with_timeout("pactl", &[&arg], 2)?;
    let val = out.stdout.trim().to_string();
    if val.is_empty() || val.starts_with('@') {
        None
    } else {
        Some(val)
    }
}

pub fn wait_for_node(kind: &str, name: &str, timeout_secs: f64) -> bool {
    let start = std::time::Instant::now();
    loop {
        if node_exists(kind, name) {
            return true;
        }
        if start.elapsed().as_secs_f64() >= timeout_secs {
            return false;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}

pub fn get_node_id(kind: &str, name: &str) -> Option<i64> {
    if name.is_empty() {
        return None;
    }
    for ln in pactl_lines(&["list", "short", kind]) {
        let parts: Vec<&str> = ln.split_whitespace().collect();
        if parts.len() >= 2 && parts[1] == name {
            return parts[0].parse::<i64>().ok();
        }
    }
    None
}

pub fn apply_linein(vol: i32, muted: bool) -> bool {
    let Some(src) = find_raw_source() else { return false; };
    let v = vol.clamp(0, 100);
    let vol_arg = format!("{v}%");
    let mute_arg = if muted { "1" } else { "0" };
    let a = run_cmd("pactl", &["set-source-volume", &src, &vol_arg], 3);
    let b = run_cmd("pactl", &["set-source-mute", &src, mute_arg], 3);
    a && b
}

pub fn apply_sample_rate(sr: i32) -> bool {
    let sr_s = sr.to_string();
    run_cmd("pw-metadata", &["-n", "settings", "0", "clock.force-rate", &sr_s], 3)
}

pub fn restart_pipewire() {
    if dry_run() {
        return;
    }
    // Clean stop/start of the user audio stack; a bare restart can freeze the graph.
    let units = [
        "pipewire.socket",
        "pipewire-pulse.socket",
        "wireplumber.service",
        "pipewire-pulse.service",
        "pipewire.service",
    ];
    for action in ["stop", "start"] {
        let mut args = vec!["--user", action];
        args.extend(units);
        run_cmd("systemctl", &args, 15);
        if action == "stop" {
            std::thread::sleep(std::time::Duration::from_millis(300));
        }
    }
}

pub fn set_sink_suspended(name: &str, suspended: bool) {
    let target = if suspended { "1" } else { "0" };
    run_cmd("pactl", &["suspend-sink", name, target], 2);
    let start = std::time::Instant::now();
    while start.elapsed().as_secs_f64() < 1.0 {
        let state = pactl_lines(&["list", "short", "sinks"]).into_iter().find_map(|ln| {
            let parts: Vec<&str> = ln.split_whitespace().collect();
            if parts.len() >= 2 && parts[1] == name {
                parts.last().map(|s| s.to_string())
            } else {
                None
            }
        });
        if suspended {
            if state.as_deref() == Some("SUSPENDED") {
                break;
            }
        } else if state.is_some() && state.as_deref() != Some("SUSPENDED") {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(30));
    }
}

pub fn find_dsp_links(sink: &str) -> Vec<(String, String)> {
    let Some(out) = run_with_timeout("pw-link", &["-l"], 2) else { return Vec::new(); };
    let mut links = Vec::new();
    let mut src: Option<String> = None;
    for raw in out.stdout.lines() {
        let line = raw.trim();
        if line.is_empty() {
            continue;
        }
        if !raw.starts_with(char::is_whitespace) && !line.contains("->") {
            src = Some(line.to_string());
        } else if let Some(s) = &src {
            if let Some((_, dst)) = line.split_once("->") {
                let dst = dst.trim();
                if s.starts_with("nuaudio_dsp_out:") && dst.starts_with(&format!("{sink}:playback_")) {
                    links.push((s.clone(), dst.to_string()));
                }
            }
        }
    }
    links
}

pub fn run_pw_link(args: &[&str]) {
    run_cmd("pw-link", args, 2);
}

#[derive(Clone, Debug)]
pub struct DspValues {
    pub gains: [f64; 10],
    pub thr: f64,
    pub rat: f64,
    pub mkp: f64,
    pub r_size: f64,
    pub r_time: f64,
    pub r_damp: f64,
    pub r_wet: f64,
    pub spatial_width: f64,
}

pub fn dsp_values(st: &crate::state::State) -> DspValues {
    let mut gains = [0.0f64; 10];
    if st.eq_enabled {
        for (i, g) in st.eq_bands.iter().take(10).enumerate() {
            gains[i] = *g as f64;
        }
    }
    if st.bass_on {
        for g in gains.iter_mut().take(4) {
            *g += st.bass_gain as f64;
        }
    }
    if st.voice_on {
        gains[5] += st.voice_gain as f64;
        gains[6] += st.voice_gain as f64;
    }
    if st.treb_on {
        for g in gains.iter_mut().skip(7).take(3) {
            *g += st.treb_gain as f64;
        }
    }
    if st.surround {
        gains[1] += 2.0;
        gains[7] += 3.0;
        gains[8] += 3.5;
    }
    for g in &mut gains {
        *g = g.clamp(-24.0, 24.0);
    }

    let (mut thr, mut rat, mut mkp) = crate::state::comp_values(&st.comp_mode);
    if st.stabilizer {
        if st.comp_mode == "Off" {
            thr = -16.0;
            rat = 3.0;
            mkp = 7.0;
        } else {
            thr -= 2.0;
            rat += 1.0;
            mkp = (mkp + 2.0).min(16.0);
        }
    }
    let (mut r_size, mut r_time, mut r_damp, mut r_wet) =
        crate::state::reverb_values(&st.reverb_room).unwrap_or((12.0, 0.5, 0.5, 0.0));
    if st.surround && st.reverb_room == "Off" {
        r_size = 22.0;
        r_time = 0.5;
        r_damp = 0.70;
        r_wet = 0.15;
    }
    DspValues {
        gains,
        thr,
        rat,
        mkp,
        r_size,
        r_time,
        r_damp,
        r_wet,
        spatial_width: if st.surround { crate::state::SURROUND_WIDTH } else { 0.0 },
    }
}

pub fn dsp_live_pairs(v: &DspValues) -> Vec<(String, f64)> {
    let mut pairs = Vec::with_capacity(40);
    for i in 0..10 {
        pairs.push((format!("eqL{i}:Gain"), v.gains[i]));
        pairs.push((format!("eqR{i}:Gain"), v.gains[i]));
    }
    pairs.extend([
        ("comp:Threshold level (dB)".into(), v.thr),
        ("comp:Ratio (1:n)".into(), v.rat),
        ("comp:Makeup gain (dB)".into(), v.mkp),
        ("spatial:Width".into(), v.spatial_width),
        ("rev:Roomsize (m)".into(), v.r_size),
        ("rev:Reverb time (s)".into(), v.r_time),
        ("rev:Damping".into(), v.r_damp),
        ("mixL:Gain 2".into(), v.r_wet),
        ("mixR:Gain 2".into(), v.r_wet),
    ]);
    pairs
}

pub fn mic_live_pairs(level: i32) -> Vec<(String, f64)> {
    let level = level.clamp(0, 100) as f64;
    let open_db = -60.0 + (level / 100.0) * 40.0;
    let close_db = open_db - 3.0;
    let open_thr = 10f64.powf(open_db / 20.0);
    let close_thr = 10f64.powf(close_db / 20.0);
    let mut pairs = Vec::with_capacity(8);
    for i in 0..4 {
        pairs.push((format!("gate{i}:Open Threshold"), open_thr));
        pairs.push((format!("gate{i}:Close Threshold"), close_thr));
    }
    pairs
}

pub fn build_dsp_config(st: &crate::state::State, vals: &DspValues, raw_sink: &str) -> String {
    let mut nodes = Vec::new();
    let mut links = Vec::new();
    for (ch, comp_in) in [("L", "Left input"), ("R", "Right input")] {
        for (i, fq) in crate::state::EQ_FREQS_HZ.iter().enumerate() {
            let name = format!("eq{ch}{i}");
            nodes.push(format!(
                "        {{ type = builtin name = {name} plugin = builtin label = bq_peaking control = {{ \"Freq\" = {:.1} \"Q\" = 1.0 \"Gain\" = {:.4} }} }}",
                *fq as f64, vals.gains[i]
            ));
            if i > 0 {
                links.push(format!(
                    "        {{ output = \"eq{ch}{}:Out\" input = \"{name}:In\" }}",
                    i - 1
                ));
            }
        }
        links.push(format!("        {{ output = \"eq{ch}9:Out\" input = \"comp:{comp_in}\" }}"));
    }
    nodes.push(format!(
        "        {{ type = ladspa name = comp plugin = sc4_1882 label = sc4 control = {{ \"RMS/peak\" = 0.0 \"Attack time (ms)\" = 15.0 \"Release time (ms)\" = 400.0 \"Threshold level (dB)\" = {} \"Ratio (1:n)\" = {} \"Knee radius (dB)\" = 6.0 \"Makeup gain (dB)\" = {} }} }}",
        vals.thr, vals.rat, vals.mkp
    ));
    nodes.push(format!(
        "        {{ type = ladspa name = spatial plugin = matrix_spatialiser_1422 label = matrixSpatialiser control = {{ \"Width\" = {:.1} }} }}",
        vals.spatial_width
    ));
    nodes.push(
        "        { type = builtin name = send plugin = builtin label = mixer control = { \"Gain 1\" = 0.5 \"Gain 2\" = 0.5 } }".into(),
    );
    nodes.push(format!(
        "        {{ type = ladspa name = rev plugin = gverb_1216 label = gverb control = {{ \"Roomsize (m)\" = {} \"Reverb time (s)\" = {} \"Damping\" = {} \"Input bandwidth\" = 0.75 \"Dry signal level (dB)\" = -70.0 \"Early reflection level (dB)\" = -6.0 \"Tail level (dB)\" = 0.0 }} }}",
        vals.r_size, vals.r_time, vals.r_damp
    ));
    nodes.push(format!(
        "        {{ type = builtin name = mixL plugin = builtin label = mixer control = {{ \"Gain 1\" = 1.0 \"Gain 2\" = {:.4} }} }}",
        vals.r_wet
    ));
    nodes.push(format!(
        "        {{ type = builtin name = mixR plugin = builtin label = mixer control = {{ \"Gain 1\" = 1.0 \"Gain 2\" = {:.4} }} }}",
        vals.r_wet
    ));
    nodes.push(
        "        { type = ladspa name = lim plugin = fast_lookahead_limiter_1913 label = fastLookaheadLimiter control = { \"Input gain (dB)\" = 0.0 \"Limit (dB)\" = -1.0 \"Release time (s)\" = 0.1 } }".into(),
    );
    links.extend([
        "        { output = \"comp:Left output\" input = \"spatial:Input L\" }".to_string(),
        "        { output = \"comp:Right output\" input = \"spatial:Input R\" }".to_string(),
        "        { output = \"spatial:Output L\" input = \"send:In 1\" }".to_string(),
        "        { output = \"spatial:Output R\" input = \"send:In 2\" }".to_string(),
        "        { output = \"send:Out\" input = \"rev:Input\" }".to_string(),
        "        { output = \"spatial:Output L\" input = \"mixL:In 1\" }".to_string(),
        "        { output = \"rev:Left output\" input = \"mixL:In 2\" }".to_string(),
        "        { output = \"spatial:Output R\" input = \"mixR:In 1\" }".to_string(),
        "        { output = \"rev:Right output\" input = \"mixR:In 2\" }".to_string(),
        "        { output = \"mixL:Out\" input = \"lim:Input 1\" }".to_string(),
        "        { output = \"mixR:Out\" input = \"lim:Input 2\" }".to_string(),
    ]);
    let _ = st;
    format!(
        "{DSP_CONF_MARKER}
context.modules = [
{{ name = libpipewire-module-filter-chain
  flags = [ nofail ]
  args = {{
    node.description = \"EVGA NU Audio DSP\"
    media.name       = \"EVGA NU Audio DSP\"
    filter.graph = {{
      nodes = [
{nodes}
      ]
      links = [
{links}
      ]
      inputs = [ \"eqL0:In\" \"eqR0:In\" ]
      outputs = [ \"lim:Output 1\" \"lim:Output 2\" ]
    }}
    capture.props = {{ node.name = \"nuaudio_dsp\" media.class = Audio/Sink audio.channels = 2 audio.position = [ FL FR ] }}
    playback.props = {{ node.name = \"nuaudio_dsp_out\" node.passive = true target.object = \"{raw_sink}\" }}
  }}
}}
]",
        nodes = nodes.join("\n"),
        links = links.join("\n"),
        raw_sink = raw_sink
    )
}

pub fn build_mic_nr_config(level: i32, source: &str) -> String {
    let level = level.clamp(0, 100) as f64;
    let open_db = -60.0 + (level / 100.0) * 40.0;
    let close_db = open_db - 3.0;
    let open_thr = 10f64.powf(open_db / 20.0);
    let close_thr = 10f64.powf(close_db / 20.0);
    let mut nodes = Vec::new();
    for i in 0..4 {
        nodes.push(format!(
            "        {{ type = builtin name = gate{i} label = noisegate control = {{ \"Open Threshold\" = {:.8} \"Close Threshold\" = {:.8} \"Attack (s)\" = 0.01 \"Hold (s)\" = 0.15 \"Release (s)\" = 0.20 }} }}",
            open_thr, close_thr
        ));
    }
    let inputs: Vec<String> = (0..4).map(|i| format!("\"gate{i}:In\"")).collect();
    let outputs: Vec<String> = (0..4).map(|i| format!("\"gate{i}:Out\"")).collect();
    format!(
        "context.modules = [
{{ name = libpipewire-module-filter-chain
  flags = [ nofail ]
  args = {{
    node.description = \"EVGA NU Audio Mic (Noise Reduced)\"
    media.name       = \"EVGA NU Audio Mic (Noise Reduced)\"
    filter.graph = {{
      nodes = [
{nodes}
      ]
      inputs = [ {inputs} ]
      outputs = [ {outputs} ]
    }}
    capture.props = {{
      node.name = \"capture.nuaudio_mic_nr\"
      node.passive = true
      target.object = \"{source}\"
      audio.channels = 4
      audio.position = [ FL FR RL RR ]
    }}
    playback.props = {{
      node.name = \"nuaudio_mic_nr\"
      node.description = \"EVGA NU Audio Mic (Noise Reduced)\"
      media.class = Audio/Source
      audio.channels = 4
      audio.position = [ FL FR RL RR ]
    }}
  }}
}}
]",
        nodes = nodes.join("\n"),
        inputs = inputs.join(" "),
        outputs = outputs.join(" "),
        source = source
    )
}

pub fn read_if_exists(path: &Path) -> Option<String> {
    fs::read_to_string(path).ok()
}

pub fn write_if_changed(path: &Path, content: &str) -> bool {
    if dry_run() {
        return false;
    }
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(old) = fs::read_to_string(path) {
        if old == content {
            return false;
        }
    }
    fs::write(path, content).is_ok()
}

fn extract_target(text: &str) -> Option<String> {
    for line in text.lines() {
        if let Some(pos) = line.find("target.object") {
            let rest = &line[pos..];
            if let Some(first) = rest.find('"') {
                let after = &rest[first + 1..];
                if let Some(end) = after.find('"') {
                    return Some(after[..end].to_string());
                }
            }
        }
    }
    None
}

pub struct DspRuntime {
    pub dsp_pw_id: Option<i64>,
    pub mic_pw_id: Option<i64>,
    pub dsp_reload_tried: bool,
    pub mic_reload_tried: bool,
    pub dsp_warned: bool,
    pub mic_warned: bool,
}

impl Default for DspRuntime {
    fn default() -> Self {
        Self {
            dsp_pw_id: None,
            mic_pw_id: None,
            dsp_reload_tried: false,
            mic_reload_tried: false,
            dsp_warned: false,
            mic_warned: false,
        }
    }
}

fn find_control_node_id(marker: &str) -> Option<i64> {
    let out = run_with_timeout("pw-dump", &[], 4)?;
    let data: serde_json::Value = serde_json::from_str(&out.stdout).ok()?;
    for obj in data.as_array()? {
        if obj.get("type").and_then(|v| v.as_str()) != Some("PipeWire:Interface:Node") {
            continue;
        }
        if let Some(props) = obj
            .pointer("/info/params/Props")
            .and_then(|v| v.as_array())
        {
            for pv in props {
                if let Some(arr) = pv.get("params").and_then(|v| v.as_array()) {
                    if arr.iter().any(|x| x.as_str() == Some(marker)) {
                        return obj.get("id").and_then(|v| v.as_i64());
                    }
                }
            }
        }
    }
    None
}

fn push_live(runtime_id: Option<i64>, marker: &str, pairs: &[(String, f64)]) -> Option<i64> {
    let params: Vec<String> = pairs
        .iter()
        .map(|(k, v)| format!("{}, {:?}", serde_json::to_string(k).unwrap(), v))
        .collect();
    let pod = format!("{{ \"params\": [ {} ] }}", params.join(", "));
    let send = |node: i64| -> bool {
        let node_s = node.to_string();
        run_cmd("pw-cli", &["s", &node_s, "Props", &pod], 4)
    };
    if let Some(nid) = runtime_id {
        if send(nid) {
            return Some(nid);
        }
    }
    if let Some(other) = find_control_node_id(marker) {
        if Some(other) != runtime_id && send(other) {
            return Some(other);
        }
    }
    None
}

fn list_blocks(text: &str, head: &str) -> Vec<String> {
    text.split(head).skip(1).map(|s| s.to_string()).collect()
}

fn move_streams(kind: &str, from_ids: &[i64], to_name: &str) {
    if from_ids.is_empty() || to_name.is_empty() {
        return;
    }
    let Some(out) = run_with_timeout("pactl", &["list", kind], 3) else { return; };
    let (head, verb, owner_prefix) = if kind == "sink-inputs" {
        ("Sink Input #", "move-sink-input", "Sink:")
    } else {
        ("Source Output #", "move-source-output", "Source:")
    };
    for blk in list_blocks(&out.stdout, head) {
        let Some(first_line) = blk.lines().next() else { continue; };
        let Ok(idx) = first_line.trim().parse::<i64>() else { continue; };
        let mut owner: Option<i64> = None;
        let mut node_name = String::new();
        for line in blk.lines() {
            let trimmed = line.trim();
            if trimmed.starts_with(owner_prefix) {
                if let Some(rest) = trimmed.strip_prefix(owner_prefix) {
                    owner = rest.trim().parse::<i64>().ok();
                }
            }
            if let Some(pos) = line.find("node.name = \"") {
                let after = &line[pos + "node.name = \"".len()..];
                if let Some(end) = after.find('"') {
                    node_name = after[..end].to_string();
                }
            }
        }
        if node_name == "nuaudio_dsp_out" || node_name == "capture.nuaudio_mic_nr" {
            continue;
        }
        if owner.map(|o| from_ids.contains(&o)).unwrap_or(false) {
            let idx_s = idx.to_string();
            run_cmd("pactl", &[verb, &idx_s, to_name], 3);
        }
    }
}

/// Apply the saved DSP state live. Only reloads PipeWire when a graph file is
/// first installed/migrated or its target device changes.
pub fn apply_dsp(st: &mut crate::state::State, rt: &mut DspRuntime) -> Result<(), String> {
    if dry_run() {
        return Ok(());
    }
    let old_dsp = read_if_exists(&dsp_conf_path());
    let old_target = old_dsp.as_deref().and_then(extract_target);
    let raw_sink = find_raw_sink().or_else(|| old_target.clone());
    let raw_source = find_raw_source();
    let old_mic = read_if_exists(&mic_nr_conf_path());
    let old_src = old_mic.as_deref().and_then(extract_target);

    let vals = dsp_values(st);
    let mut rewrite_dsp = false;
    if let Some(sink) = &raw_sink {
        rewrite_dsp = match &old_dsp {
            None => true,
            Some(old) => !old.contains(DSP_CONF_MARKER) || old_target.as_deref() != Some(sink.as_str()),
        };
        if rewrite_dsp {
            let cfg = build_dsp_config(st, &vals, sink);
            write_if_changed(&dsp_conf_path(), &cfg);
            rt.dsp_reload_tried = false;
            rt.dsp_warned = false;
            rt.dsp_pw_id = None;
            rt.mic_pw_id = None;
        }
    }

    let mut rewrite_mic = false;
    let mic_source = raw_source.clone().or(old_src.clone());
    if let Some(src) = &mic_source {
        rewrite_mic = match &old_mic {
            None => true,
            Some(_old) => old_src.as_deref() != Some(src.as_str()),
        };
        if rewrite_mic {
            let cfg = build_mic_nr_config(st.noise_level, src);
            rewrite_mic = write_if_changed(&mic_nr_conf_path(), &cfg);
            rt.mic_warned = false;
            rt.mic_pw_id = None;
            rt.mic_reload_tried = false;
        }
    }

    let mut dsp_id = get_node_id("sinks", "nuaudio_dsp");
    let mic_id = get_node_id("sources", "nuaudio_mic_nr");
    let mut need_restart = rewrite_dsp || rewrite_mic;
    if dsp_id.is_none() && !rt.dsp_reload_tried {
        need_restart = true;
        rt.dsp_reload_tried = true;
    }
    if mic_id.is_none() && !rt.mic_reload_tried && mic_source.is_some() {
        need_restart = true;
        rt.mic_reload_tried = true;
    }
    if need_restart {
        restart_pipewire();
        wait_for_node("sinks", "nuaudio_dsp", 2.0);
        wait_for_node("sources", "nuaudio_mic_nr", 2.0);
        rt.dsp_reload_tried = true;
        rt.mic_reload_tried = true;
        dsp_id = get_node_id("sinks", "nuaudio_dsp");
        let mic_id2 = get_node_id("sources", "nuaudio_mic_nr");
        rt.dsp_pw_id = None;
        rt.mic_pw_id = None;
        return finish_apply(st, rt, dsp_id, mic_id2, raw_sink.as_deref(), raw_source.as_deref(), &vals);
    }
    finish_apply(st, rt, dsp_id, mic_id, raw_sink.as_deref(), raw_source.as_deref(), &vals)
}

fn finish_apply(
    st: &mut crate::state::State,
    rt: &mut DspRuntime,
    dsp_id: Option<i64>,
    mic_id: Option<i64>,
    raw_sink: Option<&str>,
    raw_source: Option<&str>,
    vals: &DspValues,
) -> Result<(), String> {
    let mut warnings = Vec::new();
    if dsp_id.is_some() {
        let used = push_live(rt.dsp_pw_id, "eqL0:Gain", &dsp_live_pairs(vals));
        if let Some(u) = used {
            rt.dsp_pw_id = Some(u);
        } else {
            if !rt.dsp_warned {
                rt.dsp_warned = true;
                warnings.push("DSP filter-chain sink is unavailable; audio stays on the hardware sink.");
            }
        }
    } else if !rt.dsp_warned && !dry_run() {
        rt.dsp_warned = true;
        warnings.push("DSP filter-chain sink is unavailable; audio stays on the hardware sink.");
    }

    if let Some(_mic) = mic_id {
        if st.noise_on || rt.mic_pw_id.is_none() {
            let used = push_live(rt.mic_pw_id, "gate0:Open Threshold", &mic_live_pairs(st.noise_level));
            if let Some(u) = used {
                rt.mic_pw_id = Some(u);
            } else if !rt.mic_warned {
                rt.mic_warned = true;
                warnings.push("Mic noise-reduction source is unavailable.");
            }
        }
    } else if !rt.mic_warned && !dry_run() {
        rt.mic_warned = true;
        warnings.push("Mic noise-reduction source is unavailable.");
    }

    // Always keep playback on the DSP sink (flat chain is a transparent passthrough).
    let cur_sink = get_default("sink");
    let raw_sink_id = raw_sink.and_then(|s| get_node_id("sinks", s));
    let dsp_sink_id = get_node_id("sinks", "nuaudio_dsp");
    if get_node_id("sinks", "nuaudio_dsp").is_some() {
        if cur_sink.as_deref() != Some("nuaudio_dsp") {
            if let Some(cur) = cur_sink {
                if cur != "nuaudio_dsp" {
                    st.extra.insert("prev_default_sink".into(), serde_json::Value::String(cur));
                }
            }
            run_cmd("pactl", &["set-default-sink", "nuaudio_dsp"], 3);
        }
        if let Some(rid) = raw_sink_id {
            move_streams("sink-inputs", &[rid], "nuaudio_dsp");
        }
    } else {
        let target = match cur_sink.as_deref() {
            Some(cur) if cur != "nuaudio_dsp" && node_exists("sinks", cur) => cur.to_string(),
            _ => st
                .extra
                .get("prev_default_sink")
                .and_then(|v| v.as_str())
                .filter(|p| *p != "nuaudio_dsp" && node_exists("sinks", p))
                .map(|s| s.to_string())
                .or_else(|| raw_sink.map(|s| s.to_string()))
                .unwrap_or_default(),
        };
        if cur_sink.as_deref() == Some("nuaudio_dsp") && !target.is_empty() {
            run_cmd("pactl", &["set-default-sink", &target], 3);
        }
        if let Some(did) = dsp_sink_id {
            if !target.is_empty() {
                move_streams("sink-inputs", &[did], &target);
            }
        }
    }

    let cur_src = get_default("source");
    let raw_src_id = raw_source.and_then(|s| get_node_id("sources", s));
    let mic_src_id = get_node_id("sources", "nuaudio_mic_nr");
    if st.noise_on && get_node_id("sources", "nuaudio_mic_nr").is_some() {
        if cur_src.as_deref() != Some("nuaudio_mic_nr") {
            if let Some(cur) = cur_src {
                if cur != "nuaudio_mic_nr" {
                    st.extra.insert("prev_default_source".into(), serde_json::Value::String(cur));
                }
            }
            run_cmd("pactl", &["set-default-source", "nuaudio_mic_nr"], 3);
        }
        if let Some(rid) = raw_src_id {
            move_streams("source-outputs", &[rid], "nuaudio_mic_nr");
        }
    } else if !st.noise_on {
        let target_src = match cur_src.as_deref() {
            Some(cur) if cur != "nuaudio_mic_nr" && node_exists("sources", cur) => cur.to_string(),
            _ => st
                .extra
                .get("prev_default_source")
                .and_then(|v| v.as_str())
                .filter(|p| *p != "nuaudio_mic_nr" && node_exists("sources", p))
                .map(|s| s.to_string())
                .or_else(|| raw_source.map(|s| s.to_string()))
                .unwrap_or_default(),
        };
        if cur_src.as_deref() == Some("nuaudio_mic_nr") && !target_src.is_empty() {
            run_cmd("pactl", &["set-default-source", &target_src], 3);
        }
        if let Some(mid) = mic_src_id {
            if !target_src.is_empty() {
                move_streams("source-outputs", &[mid], &target_src);
            }
        }
    }

    if warnings.is_empty() {
        Ok(())
    } else {
        Err(warnings.join(" "))
    }
}
