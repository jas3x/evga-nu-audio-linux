# evga-nu-audio-linux (`nu-audio-ctl` + `nu-audio-gui`)

Native Linux userspace driver, CLI utility, and PyQt6 control panel for the **EVGA NU Audio** (`3842:3100`). Unlocks hardware features that `snd_usb_audio` does not expose: output relay switching, DS1882 analog volume/mute, mic boost, AK4493/AK5572 digital filters, 3-zone RGB LEDs, and a PipeWire DSP chain.

## Why This Exists
Internally, the EVGA NU Audio uses an XMOS USB Audio Class 2.0 bridge (`3842:3100`). Key hardware features are controlled through proprietary HID `SET_REPORT` feature transfers:
- **Output Relay:** On a cold boot the relay sits on RCA Line-Out, leaving the rear 1/4" (6.35 mm) headphone jack nearly silent. The installed `udev` rule switches it to the rear headphone output automatically.
- **Maxim DS1882 Attenuator:** Hardware analog volume and mute registers require explicit USB HID commands.
- **Mic Preamp, AKM Digital Filters & RGB LEDs:** Mic boost (`0` to `+30 dB`), AK4493/AK5572 PCM roll-off filters, and 3-zone RGB lighting are also driven over USB HID.

## Features
- **Hardware & Mixer (`nu-audio-ctl` + GUI):** Output relay (`back`, `rca`, `front`), independent headphone and RCA line-out mutes, independent L/R DS1882 attenuation (`-63 dB` to `0 dB`) with stereo link, mic routing (`auto`, `back`, `front`), mic boost (`+0/+10/+20/+30 dB`), and DAC/ADC PCM roll-off filters.
- **Line-In Mixer (CLI + GUI):** Line-in source volume and mute through PipeWire/PulseAudio (`pactl`). This is a software source control, not a HID register.
- **Equalizer & Effects (GUI, PipeWire DSP):** 10-band EQ (`31 Hz`–`16 kHz`) with 6 presets, Bass/Voice/Treble boost, Smart Loudness (`Softer`, `Balanced`, `Louder`), Volume Stabilizer, EQ-based Virtual Surround, and 6 reverb rooms (`Studio`–`Stadium`). The stereo DSP graph uses `mbeq_1197` (one instance per channel), `sc4_1882`, and `plate_1423` from `swh-plugins`, and keeps left/right dry audio while mixing in stereo reverb.
- **Mic Noise Reduction (GUI, PipeWire DSP):** Creates a 4-channel virtual source (`nuaudio_mic_nr`) backed by a PipeWire filter-chain `noisegate` on each EVGA capture channel. The level slider maps to an open threshold of `-60 dB` (0%) through `-20 dB` (100%), with a `-3 dB` close threshold. Enabling it switches the default PipeWire source to the virtual source.
- **3-Zone RGB (CLI + GUI):** Modes `Off`, `Static`, `Breathing`, `Rainbow`, `Cycle`, and `Music` (CLI name: `reactive`), brightness, and independent colors for Zones A/B/C. The CLI supports one color for all zones (`--led-color`) or per-zone colors (`--led-a`, `--led-b`, `--led-c`).
- **Audio Setup (CLI + GUI):** Hardware DAC/ADC filter selection and PipeWire clock-rate forcing from `44.1 kHz` to `384 kHz`. The EVGA USB interface only exposes 32-bit `S32_LE` PCM (and `DSD_U32_BE`) streams, so bit depth is fixed at 32-bit; the GUI shows that hardware limit and does not generate a software bit-depth override.
- **Desktop Integration:** Automatic dark/light theme detection (`Auto`, `Dark`, `Light`), desktop launcher (`EVGA NU Audio Control Panel`), and a `udev` rule for boot-time output/volume with `uaccess` rootless permissions. The GUI's boot-rule writer persists the full current hardware profile, mutes, and per-zone RGB colors.

## Feature Availability

| Feature | `nu-audio-ctl` | `nu-audio-gui` |
|---|:---:|:---:|
| Output relay, HP/RCA mutes | Yes | Yes |
| DS1882 L/R volume + stereo link | Yes | Yes |
| Mic routing + boost | Yes | Yes |
| DAC/ADC PCM filters | Yes | Yes |
| RGB mode + brightness | Yes | Yes |
| Independent Zone A/B/C colors | Yes (`--led-a/b/c`) | Yes |
| Line-in volume/mute | Yes (PipeWire source) | Yes (PipeWire source) |
| 10-band EQ / effects / reverb | No | Yes (PipeWire DSP) |
| Mic noise reduction | No | Yes (PipeWire virtual source) |
| Sample-rate forcing | Yes (`--sample-rate`) | Yes |
| Theme selection | No | Yes |
| Boot profile persistence | No (static installed rule) | Yes (writes `udev` rule) |

## Install
Arch Linux (uses the included `PKGBUILD`):
```bash
git clone https://github.com/jas3x/evga-nu-audio-linux.git
cd evga-nu-audio-linux
makepkg -si
```

Other distributions:
```bash
sudo make install
sudo udevadm control --reload-rules
sudo usermod -aG audio "$USER"   # log out and back in
```

Dependencies: Python 3 and `pyusb`; `PyQt6` for the GUI; `pipewire`, a session manager such as `wireplumber`, `pipewire-pulse` (or another `pactl` provider) and `swh-plugins` for the DSP/effects/mic-NR/line-in/sample-rate features; `polkit` for the GUI's boot-rule writer.

## Usage
Turn your speaker/headphone volume down before the first run; `--hp-vol 100` is `0 dB` (full output). The CLI stores state in `~/.config/nu-audio-ctl/state.json`, so omitted flags keep their previous values. The flags mirror the hardware controls:
```bash
nu-audio-ctl --output back --hp-vol 100   # rear 1/4" jack, 0 dB
nu-audio-ctl --output rca                 # RCA line-out
nu-audio-ctl --output front               # front-panel header
nu-audio-ctl --hp-mute on --line-mute off
nu-audio-ctl --mic front --mic-boost 20
nu-audio-ctl --pcm-filter-dac 2 --pcm-filter-adc 0
nu-audio-ctl --linein-vol 80 --linein-mute off
nu-audio-ctl --led-mode static --led-brightness 80 --led-color '#ff0000'
nu-audio-ctl --led-a '#ff0000' --led-b '#00ff00' --led-c '#0066ff'
nu-audio-ctl --sample-rate 96000
```

Run `nu-audio-gui` for the full control panel, including per-zone RGB, EQ/effects, mic noise reduction, line-in, and sample-rate settings. If the `udev` rule is not installed yet, run `nu-audio-ctl` with `sudo`.

## Reverse-Engineered Protocol (`3842:3100`)
Both reports are 64-byte HID feature reports sent to USB interface 1:
- `bmRequestType=0x21`, `bRequest=0x09` (`SET_REPORT`), `wValue=0x0300` (feature report 0), `wIndex=1`, `wLength=64`.
- The kernel driver is detached from interface 1 for the transfer and reattached afterwards.

**Audio report (`EA 01 11`):**
- `0x0C`/`0x0E`: `0x80`; `0x0D`/`0x0F`: mic boost code (`0x00`, `0x08`, `0x10`, `0x18` for `0`, `+10`, `+20`, `+30 dB`).
- `0x14`: headphone mute (`0x80` unmuted, `0xC0` muted).
- `0x15`/`0x16`: L/R DS1882 attenuation, `0x00` = `0 dB`, `0x3F` = `-63 dB` (`0x32 - vol // 2`).
- `0x18`: mic routing (`0x80` auto, `0xC0` rear, `0xC1` front).
- `0x19`: RCA line-out mute (`0x80` unmuted, `0x81` muted).
- `0x1A`: output relay (`0x80` auto/RCA, `0xC0` rear 1/4", `0xC1` front panel).
- `0x1C`: DAC filter `0x80 + index` (`0`–`5`).
- `0x21`: ADC filter `0x80 + index` (`0`–`3`).

**LED report (`EA 01 20`):**
- `0x04`: mode (`0` off, `1` static, `2` breathing, `3` rainbow, `4` cycle, `9` reactive/Music).
- Zone A: `0x21`/`0x23` = `1`, `0x22` = brightness (`0`–`255`), `0x24`–`0x26` = R/G/B.
- Zone B: `0x27`/`0x29` = `1`, `0x28` = brightness, `0x2A`–`0x2C` = R/G/B.
- Zone C: `0x2D`/`0x2F` = `1`, `0x2E` = brightness, `0x30`–`0x32` = R/G/B.

## Current Limitations
- **Bit depth is fixed by the USB hardware at 32-bit `S32_LE`.** PipeWire processes audio in `float32`; 16-bit/24-bit output formats are not configurable, and no bit-depth override is written. (The legacy `bit_depth` field may still appear in `state.json`.)
- **DSP and mic noise reduction require PipeWire with `swh-plugins` and a running session manager.** The GUI writes `99-nuaudio-dsp.conf` and `99-nuaudio-mic-nr.conf` under `~/.config/pipewire/pipewire.conf.d/` and restarts `pipewire`/`wireplumber`, briefly interrupting audio on effect changes. The generated modules use `nofail`, so a missing plugin will disable that chain instead of taking down PipeWire.
- **Mic Noise Reduction gates all four channels of the EVGA capture source** (`FL/FR/RL/RR`) rather than selecting a single physical microphone channel, and it relies on PipeWire's built-in `noisegate` (threshold/attack/hold/release only).
- **The DSP sink targets the EVGA sink discovered through `pactl`**, falling back to `alsa_output.usb-EVGA_Corporation_EVGA_NU_Audio-00.analog-surround-40`. If PipeWire/PulseAudio does not expose a node named with `EVGA_NU_Audio`, or `pactl` is unavailable, the chain cannot route automatically.
- **The 10-band GUI EQ maps onto the 15 LADSPA bands of `mbeq_1197`**, grouping some adjacent bands together, and the reverb send is a mono L+R sum into `plate_1423` whose stereo wet output is mixed back into the stereo dry path.
- **Line-in, EQ/effects, mic noise reduction, and sample-rate forcing are PipeWire/PulseAudio integration features**, not EVGA HID registers; they only apply while PipeWire and `pactl`/`pw-metadata` are running.
- **The installed `udev` rule sets the relay to `back` and headphone volume to 100% at boot.** The GUI's "Save Hardware & RGB Profile as Boot Default" writes a fuller `/etc/udev/rules.d/99-evga-nu-audio.rules` (including mutes, filters, and per-zone colors) using the resolved `nu-audio-ctl` path; the CLI itself does not update the boot rule.
- **The hardware's `DSD_U32_BE` USB mode is not controlled by these tools**; playback is configured as PCM.
