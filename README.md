# NU AUDIO CONTROL (`nu-audio-control`)

Native Linux userspace driver, control panel, background service, and agent interface for the **EVGA NU Audio** (`3842:3100`). Unlocks hardware features that `snd_usb_audio` does not expose: output relay switching, DS1882 analog volume/mute, mic boost, AK4493/AK5572 digital filters, 3-zone RGB LEDs, and a PipeWire DSP chain. Version 1.0.0 is a standalone **Rust + Slint** application, rewritten from the earlier Python/Qt tool.

> **Disclaimer:** NU AUDIO CONTROL is an unofficial community tool. It is not affiliated with, sponsored by, or endorsed by EVGA. Device names, capabilities, formats, and PipeWire node names are detected at runtime from the local system rather than hardcoded per user.

The tested baseline device is the EVGA NU Audio (`3842:3100`), but no chip name or per-user hardware setting is baked into the application logic. Detection reads sysfs, libusb, `/proc/asound`, and PipeWire; `NU_AUDIO_VID`, `NU_AUDIO_PID`, `NU_AUDIO_RAW_SINK`, and `NU_AUDIO_RAW_SOURCE` can override detection for development or another matching USB audio device.

## Why This Exists
Internally, the EVGA NU Audio uses an XMOS USB Audio Class 2.0 bridge (`3842:3100`). Key hardware features are controlled through proprietary HID `SET_REPORT` feature transfers:
- **Output Relay:** On a cold boot the relay sits on RCA Line-Out, leaving the rear 1/4" (6.35 mm) headphone jack nearly silent. The installed `udev` rule switches it to the rear headphone output automatically.
- **Maxim DS1882 Attenuator:** Hardware analog volume and mute registers require explicit USB HID commands.
- **Mic Preamp, AKM Digital Filters & RGB LEDs:** Mic boost (`0` to `+30 dB`), AK4493/AK5572 PCM roll-off filters, and 3-zone RGB lighting are also driven over USB HID.

## Features
- **Mixer / Output:** Output relay (`back`, `front`, `rca`/`auto`), independent DS1882 headphone L/R volume (`-63 dB` to `0 dB`) with stereo link, headphone and RCA line-out mutes, microphone routing (`auto`, `back`, `front`) and boost (`+0/+10/+20/+30 dB`).
- **Line-In Mixer:** Line-in source volume and mute through PipeWire/PulseAudio (`pactl`). This is a software source control, not a HID register.
- **Equalizer & Effects (PipeWire DSP):** 10-band EQ (`31 Hz`–`16 kHz`) with 6 presets, Bass/Voice/Treble boosts, Smart Loudness (`Softer`, `Balanced`, `Louder`), Volume Stabilizer, Virtual Surround, and 6 GVerb reverb rooms (`Studio`, `Theater`, `Live`, `Cave`, `Church`, `Stadium`). The stereo DSP graph uses ten built-in `bq_peaking` biquads per channel (`Q = 1.0`), `sc4_1882`, `matrix_spatialiser_1422`, and `gverb_1216` from `swh-plugins`, plus a final `fast_lookahead_limiter_1913` safety limiter at `-1 dBFS`. The graph stays loaded, all playback stays routed through it (flat settings are a transparent passthrough), and control changes are applied live.
- **Mic Noise Reduction:** Creates a 4-channel virtual source (`nuaudio_mic_nr`) backed by a PipeWire filter-chain `noisegate` on the detected capture channels. The level slider maps to an open threshold of `-60 dB` (0%) through `-20 dB` (100%), with a `-3 dB` close threshold. Enabling it switches the default PipeWire source to the virtual source.
- **RGB Lighting:** All 11 hardware effects from the Windows software — `off`, `static`, `pulse`, `breathing`, `rainbow`, `wave`, `mist`, `sonic`, `lightning`, `firework`, `frequency` — plus brightness, independent colors for Zones A (logo), B (edge), C (jacks), and an inline color picker.
- **Setup / System:** Dynamically detected hardware identity, formats, sample-rate range, USB path, and PipeWire nodes; DAC digital filter (6 options) and ADC digital filter (4 options); PipeWire sample-rate forcing from `44.1 kHz` to `384 kHz`; appearance themes (`Auto`, `Dark`, `Light`); and **Save Hardware & RGB Profile as Boot Default** (writes and reloads the udev rule using detected IDs and the current executable path).
- **Desktop UI:** Single **Rust + Slint** binary with no Qt or GTK dependencies. Native window decorations, custom purple/graphite dark theme and light theme, inline overlays, keyboard navigation (`Tab`/`Shift+Tab`, `Enter`/`Space`, arrow keys on sliders, `Escape` closes overlays) with a visible focus ring, and desktop text-scale support (read from `gsettings`/`GDK_DPI_SCALE` at startup, or `NU_AUDIO_TEXT_SCALE`, clamped 0.8–1.6).
- **Background Service & Agent Control:** `--hidden` background mode, user-only Unix socket (`$XDG_RUNTIME_DIR/nu-audio-control.sock`), `--send` JSON command client, and an optional stdio MCP server (`--mcp`). Every user-facing setting is an action and stays live in sync with the GUI.
- **Desktop Integration:** Desktop launcher (`NU AUDIO CONTROL`), hidden autostart entry (`--hidden`), per-user autostart install/remove (`--install-autostart`/`--uninstall-autostart`), and a `udev` rule for rootless `uaccess` permissions and boot-time output/volume.

## Feature Availability

| Feature | GUI | Agent / CLI (`--send`) |
|---|:---:|:---:|
| Output relay, HP/RCA mutes | Yes | Yes |
| DS1882 L/R volume + stereo link | Yes | Yes |
| Mic routing + boost | Yes | Yes |
| DAC/ADC PCM filters | Yes | Yes |
| RGB mode (11 effects) + brightness | Yes | Yes |
| Independent Zone A/B/C colors | Yes | Yes |
| Line-in volume/mute | Yes (PipeWire source) | Yes |
| 10-band EQ / effects / reverb | Yes (PipeWire DSP) | Yes |
| Mic noise reduction | Yes (PipeWire virtual source) | Yes |
| Sample-rate forcing | Yes | Yes |
| Theme selection | Yes | Yes (`set_theme`) |
| Boot profile persistence | Yes (writes `udev` rule) | Yes (`save_boot_rule`) |
| Keyboard navigation + text scaling | Yes | — |
| Legacy one-shot hardware flags | — | Yes (`nu-audio-control --output ...`) |

## Install
Arch Linux (uses the included `PKGBUILD`):
```bash
git clone https://github.com/jas3x/nu-audio-control.git
cd nu-audio-control
makepkg -si
```

Other distributions:
```bash
cargo build --release
sudo make install
sudo udevadm control --reload-rules
sudo udevadm trigger --action=change --subsystem-match=usb --attr-match=idVendor=3842
```

The rule grants access through a `uaccess` ACL for the active desktop user, so no
logout is needed. It is installed as `69-evga-nu-audio.rules` so it is parsed before
`71-seat.rules`; a `99-*` rule is parsed too late for the seat pipeline to see the
tag, which is what caused `USB permission error on interface 1`. It also sets
`GROUP="audio"`; if you prefer group access instead, run
`sudo usermod -aG audio "$USER"` and log back in.

Build dependencies: Rust/Cargo, a C toolchain, and the usual Slint winit/femtovg runtime libraries (on Arch: `libusb libxkbcommon wayland libx11 fontconfig freetype2`). Runtime features need `pipewire`, a session manager such as WirePlumber, `pipewire-pulse`/`pactl`, `swh-plugins` for the DSP/effects/mic-NR, and `polkit` for the boot-rule writer.

The Makefile/PKGBUILD install `nu-audio-control`, a desktop launcher, a hidden autostart entry, and the udev access rule.

## Usage

```bash
nu-audio-control                 # open the control panel
nu-audio-control --hidden        # run in background: re-apply DSP state, keep agent socket alive, no window
nu-audio-control --send '{"action":"get_state"}'
nu-audio-control --mcp           # optional stdio MCP server for agents
nu-audio-control --install-autostart
nu-audio-control --uninstall-autostart
nu-audio-control --dry-run       # no USB/PipeWire side effects (testing)
nu-audio-control --skip-apply    # do not apply DSP state on startup
nu-audio-control --help
```

Turn your speaker/headphone volume down before the first run; `--hp-vol 100` is `0 dB` (full output). State is stored in `~/.config/nu-audio-ctl/state.json` (override with `NU_AUDIO_STATE_PATH`), preserving the legacy schema and unknown extra fields.

The one-shot legacy hardware flags are also supported by `nu-audio-control` for udev boot rules and compatibility:
```bash
nu-audio-control --output back --hp-vol 100   # rear 1/4" jack, 0 dB
nu-audio-control --output rca                 # automatic relay (RCA with nothing plugged in)
nu-audio-control --output front               # front-panel header
nu-audio-control --hp-mute on --line-mute off
nu-audio-control --mic front --mic-boost 20
nu-audio-control --pcm-filter-dac 2 --pcm-filter-adc 0
nu-audio-control --linein-vol 80 --linein-mute off
nu-audio-control --led-mode static --led-brightness 80 --led-color '#ff0000'
nu-audio-control --led-a '#ff0000' --led-b '#00ff00' --led-c '#0066ff'
nu-audio-control --sample-rate 96000
```
These update `state.json` and apply the hardware without opening a window.

The package installs `/etc/xdg/autostart/nu-audio-control.desktop`, which runs `nu-audio-control --hidden` at login so the saved DSP state is re-applied and the agent socket stays available. Slint has no system tray API, so the background process + launcher + autostart entry are used instead of a tray icon.

## Agent Control

The app exposes a user-only Unix domain socket (mode `0600`) at:

```
$XDG_RUNTIME_DIR/nu-audio-control.sock
```

Send one JSON object per line. Every response includes `ok`, `status`, `message`, the full `state`, detected `device`, `effective_dark`, `active_tab`, and `sample_rates`. Use `{"action":"describe"}` to fetch the machine-readable action catalog. Actions can be flat (`{"action":"set_reverb_room","room":"Cave"}`) or nest parameters under `"params"`.

```bash
SOCK="$XDG_RUNTIME_DIR/nu-audio-control.sock"
printf '%s\n' '{"action":"get_state"}' | socat - UNIX-CONNECT:"$SOCK"
# or use the built-in CLI client:
nu-audio-control --send '{"action":"set_reverb_room","room":"Cave"}'
nu-audio-control --send '{"action":"describe"}'
```

Actions cover every user-facing control: `get_state`, `describe`, `set_output`, `set_hp_vol_l`, `set_hp_vol_r`, `set_hp_link`, `set_hp_mute`, `set_line_mute`, `set_mic`, `set_mic_boost`, `set_pcm_filter_dac`, `set_pcm_filter_adc`, `set_linein_vol`, `set_linein_mute`, `set_eq_enabled`, `set_eq_preset`, `set_eq_band`, `set_boost`, `set_comp_mode`, `set_stabilizer`, `set_surround`, `set_reverb_room`, `set_noise_on`, `set_noise_level`, `set_led_mode`, `set_led_brightness`, `set_zone_color`, `set_led_color`, `set_theme`, `apply_sample_rate`, `save_boot_rule`, `refresh_device`, `select_tab`, `show_window`, `hide_window`, `toggle_window`, and `quit`. Agent calls flush pending hardware/DSP work immediately and return the updated snapshot; the GUI receives the same snapshot and updates live.

### Optional MCP server

`nu-audio-control --mcp` runs a newline-delimited JSON-RPC MCP server over stdio (protocol version `2024-11-05`). It exposes three tools: `nu_audio_control` (takes an `action` plus optional parameters), `nu_audio_state`, and `nu_audio_describe`. The MCP process talks to the running app through the same Unix socket, so start `nu-audio-control` (visible or `--hidden`) first. Example configuration:

```json
{
  "mcpServers": {
    "nu-audio-control": {
      "command": "nu-audio-control",
      "args": ["--mcp"]
    }
  }
}
```

## Boot Default Profile

**Save Hardware & RGB Profile as Boot Default** in Setup, or `{"action":"save_boot_rule"}`, writes `/etc/udev/rules.d/69-evga-nu-audio.rules` via `pkexec`, removes the old `/etc/udev/rules.d/99-evga-nu-audio.rules`, reloads udev rules, and triggers a change event for the detected vendor ID. The generated rule embeds the detected VID/PID, the running binary path, and the full current hardware/RGB profile (output, L/R volume, mutes, mic, boost, DAC/ADC filters, LED mode, brightness, zone colors). It is numbered `69-` so it is parsed before `71-seat.rules`, allowing `uaccess` ACLs to apply at boot.

## Reverse-Engineered Protocol (`3842:3100`)
Both reports are 64-byte HID feature reports sent to USB interface 1:
- `bmRequestType=0x21`, `bRequest=0x09` (`SET_REPORT`), `wValue=0x0300` (feature report 0), `wIndex=1`, `wLength=64`.
- The kernel driver is detached from interface 1 for the transfer and reattached afterwards.
- Sending a report while the USB audio stream is open stops playback (`endpoint not enabled`). The tools briefly unlink the PipeWire DSP output and suspend the raw EVGA sink during the transfer, then resume and relink it, so PipeWire and browser audio stay running.

**Audio report (`EA 01 11`):**
- `0x0C`/`0x0E`: `0x80`; `0x0D`/`0x0F`: mic boost code (`0x00`, `0x08`, `0x10`, `0x18` for `0`, `+10`, `+20`, `+30 dB`).
- `0x14`/`0x16`: left/right headphone mute (`0x80` unmuted, `0xC0` muted).
- `0x15`/`0x17`: left/right DS1882 attenuation, `0x00` = `0 dB`, `0x3F` = `-63 dB` (`0x32 - vol // 2`, volume `0` → `0x3F`). Verified against a `GET_REPORT` read-back of `0x14`–`0x17`.
- `0x18`: mic routing (`0x80` auto, `0xC0` rear, `0xC1` front).
- `0x19`: RCA line-out mute (`0x80` unmuted, `0x81` muted).
- `0x1A`: output relay (`0x80` auto/RCA, `0xC0` rear 1/4", `0xC1` front panel).
- `0x1C`: DAC filter `0x80 + index` (`0`–`5`).
- `0x21`: ADC filter `0x80 + index` (`0`–`3`).

**LED report (`EA 01 20`):**
- `0x04`: mode (`0` off, `1` static, `2` pulse, `3` breathing, `4` rainbow, `6` wave, `7` mist, `8` sonic, `9` lightning, `11` firework, `12` frequency). Values `5`, `10` and any other number are unused by the firmware.
- Zone A: `0x21`/`0x23` = `1`, `0x22` = brightness (`0`–`255`), `0x24`–`0x26` = R/G/B.
- Zone B: `0x27`/`0x29` = `1`, `0x28` = brightness, `0x2A`–`0x2C` = R/G/B.
- Zone C: `0x2D`/`0x2F` = `1`, `0x2E` = brightness, `0x30`–`0x32` = R/G/B.

## Windows Software Parity

Parity was checked against the official **EVGA NU Audio 0.2.1.14 (Win10)** installer
(sha256 `2477d7bf30273b136709596dc77e0fb5e52c0f95ad449da865b4cd1077a2158c`). The
installer's `Library.dll` (assembly version `0.2.1.14`) contains the actual USB
report layout used above (`AudioLibModel`, `AudioEqModel`, `AudioLedModel`,
`AudioPcmModel`, `SoundDeviceVM`), so the byte offsets are taken from the binary
rather than from the earlier third-party write-up. The Windows software only ever
sends three vendor report families — `EA 01 11` (audio), `EA 01 20` (LED) and
`EA 01 30` (hardware EQ) — so the hardware control surface listed below is complete.

| Windows control | Windows transport | Linux status |
|---|---|---|
| Output relay `Auto` / `Back` / `Front` | USB byte `0x1A` (`0x80`/`0xC0`/`0xC1`) | Yes |
| Headphone DS1882 L/R volume, link, mute | USB bytes `0x14`–`0x17` | Yes |
| RCA line-out mute | USB byte `0x19` | Yes |
| Microphone `Auto` / `Back` / `Front` | USB byte `0x18` | Yes |
| Mic boost `0`/`+10`/`+20`/`+30 dB` | USB bytes `0x0C`–`0x0F` | Yes |
| AK4493 DAC filter (`0`–`5`), AK5572 ADC filter (`0`–`3`) | USB bytes `0x1C`, `0x21` | Yes |
| RGB: 11 effects, brightness, 3 zones, per-zone colour | USB byte `0x04`, `0x21`–`0x32` | Yes |
| RGB per-effect timing, direction, filter | USB bytes `0x08`–`0x1D` | Not exposed; firmware defaults are used |
| 10-band EQ (`31 Hz`–`16 kHz`) | USB command `EA 01 30` (hardware DSP) | PipeWire built-in `bq_peaking` biquads (software, per channel) |
| Per-application EQ profiles / groups | Windows app profiles (`EQGroup0`–`10`) | Global DSP chain only |
| Nahimic: Surround, Reverb ×6, Compressor ×3, Volume Stabilizer, Noise Reduction, Bass Boost, Voice Clarity, Treble Boost | Nahimic APO (`EVGA_NahimicAPI.dll`) | PipeWire DSP equivalents (`bq_peaking`, `sc4_1882`, `gverb_1216`, `fast_lookahead_limiter_1913`, `noisegate`) |
| Level meters (Speaker/SPDIF/Line/Mic) | Windows app peak meters | Not implemented (`pw-top` in PipeWire 1.6 has no peak column) |
| Sample rate `44.1`–`384 kHz`, `16/24/32-bit` | Thesycon driver | Clock forced via `pw-metadata`; hardware exposes only `S32_LE`, so bit depth is fixed |
| ASIO buffer size / DSD mode | Thesycon ASIO driver | Not applicable on Linux (use PipeWire/JACK) |
| Default render/capture device switching | Windows audio endpoints | PipeWire default sink/source |
| Firmware update | `dfucons.exe` + bundled `EVGA_Audio_XMOS_20200205_Ver0x032_DFU_IS25LP016D.bin` | Not implemented (device already reports firmware `0.32`, the version in that image) |
| Auto-update / language / start minimised | Windows app settings | Start minimized via autostart (`--hidden`); no tray icon API in Slint |

## Current Limitations
- **Bit depth is fixed by the USB hardware at 32-bit `S32_LE`.** PipeWire processes audio in `float32`; 16-bit/24-bit output formats are not configurable, and no bit-depth override is written. (The legacy `bit_depth` field may still appear in `state.json`.)
- **DSP and mic noise reduction require PipeWire with `swh-plugins` and a running session manager.** The app writes `99-nuaudio-dsp.conf` and `99-nuaudio-mic-nr.conf` under `~/.config/pipewire/pipewire.conf.d/` (override the directory with `NU_AUDIO_PIPEWIRE_CONF_DIR`). Both filter chains stay loaded. Slider, checkbox, drop-down and mode changes are debounced (`80 ms`) and pushed live to the running nodes with `pw-cli`; they do not rewrite the config, restart PipeWire, switch the default sink, or move app streams. Turning every effect off keeps audio on `nuaudio_dsp` as a flat passthrough. Toggling mic noise reduction only switches the default source. PipeWire is restarted (clean stop/start of the user audio stack) only when a graph file is first installed or migrated, or its target device changes. The generated modules use `nofail`, so a missing plugin will disable that chain instead of taking down PipeWire.
- **Mic Noise Reduction gates all four channels of the detected EVGA capture source** (`FL/FR/RL/RR`) rather than selecting a single physical microphone channel, and it relies on PipeWire's built-in `noisegate` (threshold/attack/hold/release only).
- **The DSP sink targets the raw sink discovered through `pactl`** using tokens from the detected USB product/manufacturer (or `NU_AUDIO_VID`/`NU_AUDIO_PID` overrides), falling back to `alsa_output.usb-EVGA_Corporation_EVGA_NU_Audio-00.analog-surround-40`. If `pactl` is unavailable or no matching node exists, the chain cannot route automatically.
- **The 10-band GUI EQ uses one built-in `bq_peaking` filter per band per channel with `Q = 1.0`**, so adjacent bands overlap like a 1-octave graphic EQ. The reverb send is a mono L+R sum into `gverb_1216` (GVerb), whose stereo room tail is mixed back into the stereo dry path. Each room preset changes room size, decay time, damping, and wet level. Virtual Surround enables the `matrix_spatialiser_1422` stereo widener together with low/high tone lifts and, when no room is selected, a short reverb. `fast_lookahead_limiter_1913` limits the final output to `-1 dBFS`; its stereo-linked gain reduction can lower one channel when the other is boosted hard.
- **The Nahimic-style effects are PipeWire/LADSPA approximations, not exact copies of the Windows Nahimic APO DSP algorithms.** The reverse-engineered protocol covers the hardware controls (relay, DS1882, PCM filters, mic boost, RGB, etc.); it does not contain the Windows surround, reverb, compressor or stabilizer signal processing. The Linux effects are tuned for similar behavior only.
- **Line-in, EQ/effects, mic noise reduction, and sample-rate forcing are PipeWire/PulseAudio integration features**, not EVGA HID registers; they only apply while PipeWire and `pactl`/`pw-metadata` are running.
- **The installed `udev` rule sets the relay to `back` and headphone volume to 100% at boot.** The GUI's "Save Hardware & RGB Profile as Boot Default" button writes a fuller `/etc/udev/rules.d/69-evga-nu-audio.rules` (including mutes, filters, and per-zone colors) using the resolved binary path and requires polkit (`pkexec`); the legacy CLI flags do not update the boot rule. The rule is numbered `69-` so it is parsed before `71-seat.rules`, which is what makes the `uaccess` ACL survive a cold boot.
- **The hardware's `DSD_U32_BE` USB mode is not controlled by these tools**; playback is configured as PCM.
- **RGB effect timing/direction/filter are not exposed.** The reports leave those fields at the firmware defaults; only mode, brightness and the three zone colours are written. The Windows app stored a separate set of timings per effect.
- **The XMOS hardware equalizer (`EA 01 30`) is intentionally left flat**; the 10-band EQ, boosts and Nahimic-style effects run in the PipeWire filter chain so they apply to every PipeWire client. Sending both would equalize twice.
- **Per-channel level meters, the ASIO driver, and firmware flashing are not implemented.** Firmware flashing in particular is a destructive DFU operation that the Windows tool performs with a bundled image through `dfucons.exe`.

## License

This project is source-available under the **PolyForm Noncommercial License 1.0.0**. Personal and other noncommercial use is allowed. Selling the software or using it commercially is not allowed. See [LICENSE](LICENSE) for the full terms.
