# evga-nu-audio-linux (`nu-audio-ctl` + `nu-audio-gui`)

Native Linux userspace driver, CLI utility, and PyQt6 control panel for the **EVGA NU Audio** (`3842:3100`). Unlocks hardware features that `snd_usb_audio` does not expose: output relay switching, DS1882 analog volume/mute, mic boost, AK4493/AK5572 digital filters, 3-zone RGB LEDs, and a PipeWire DSP chain.

## Why This Exists
Internally, the EVGA NU Audio uses an XMOS USB Audio Class 2.0 bridge (`3842:3100`). Key hardware features are controlled through proprietary HID `SET_REPORT` feature transfers:
- **Output Relay:** On a cold boot the relay sits on RCA Line-Out, leaving the rear 1/4" (6.35 mm) headphone jack nearly silent. The installed `udev` rule switches it to the rear headphone output automatically.
- **Maxim DS1882 Attenuator:** Hardware analog volume and mute registers require explicit USB HID commands.
- **Mic Preamp, AKM Digital Filters & RGB LEDs:** Mic boost (`0` to `+30 dB`), AK4493/AK5572 PCM roll-off filters, and 3-zone RGB lighting are also driven over USB HID.

## Features
- **Hardware & Mixer (`nu-audio-ctl` + GUI):** Output relay (`auto`/`rca`, `back`, `front` — the Windows app calls these Auto, Back and Front), independent headphone and RCA line-out mutes, independent L/R DS1882 attenuation (`-63 dB` to `0 dB`) with stereo link, mic routing (`auto`, `back`, `front`), mic boost (`+0/+10/+20/+30 dB`), and DAC/ADC PCM roll-off filters.
- **Line-In Mixer (CLI + GUI):** Line-in source volume and mute through PipeWire/PulseAudio (`pactl`). This is a software source control, not a HID register.
- **Equalizer & Effects (GUI, PipeWire DSP):** 10-band EQ (`31 Hz`–`16 kHz`) with 6 presets, Bass/Voice/Treble boost, Smart Loudness (`Softer`, `Balanced`, `Louder`), Volume Stabilizer, Virtual Surround, and 6 reverb rooms (`Studio`–`Stadium`). The stereo DSP graph uses ten built-in `bq_peaking` biquads per channel (`Q = 1.0`), `sc4_1882`, `matrix_spatialiser_1422` and `gverb_1216` from `swh-plugins`, plus a final `fast_lookahead_limiter_1913` safety limiter at `-1 dBFS`. Virtual Surround uses stereo width/stage shaping plus a short reverb. The graph stays loaded, all playback stays routed through it (flat settings are a transparent passthrough), and control changes are applied live.
- **Mic Noise Reduction (GUI, PipeWire DSP):** Creates a 4-channel virtual source (`nuaudio_mic_nr`) backed by a PipeWire filter-chain `noisegate` on each EVGA capture channel. The level slider maps to an open threshold of `-60 dB` (0%) through `-20 dB` (100%), with a `-3 dB` close threshold. Enabling it switches the default PipeWire source to the virtual source.
- **3-Zone RGB (CLI + GUI):** All 11 hardware effects from the Windows software — `off`, `static`, `pulse`, `breathing`, `rainbow`, `wave`, `mist`, `sonic`, `lightning`, `firework`, `frequency` — plus brightness and independent colors for Zones A/B/C. The CLI supports one color for all zones (`--led-color`) or per-zone colors (`--led-a`, `--led-b`, `--led-c`).
- **Audio Setup (CLI + GUI):** Hardware DAC/ADC filter selection and PipeWire clock-rate forcing from `44.1 kHz` to `384 kHz`. The EVGA USB interface only exposes 32-bit `S32_LE` PCM (and `DSD_U32_BE`) streams, so bit depth is fixed at 32-bit; the GUI shows that hardware limit and does not generate a software bit-depth override.
- **Desktop Integration:** Automatic dark/light theme detection (`Auto`, `Dark`, `Light`), desktop launcher (`EVGA NU Audio Control Panel`), and a `udev` rule for boot-time output/volume with `uaccess` rootless permissions. The GUI's boot-rule writer persists the full current hardware profile, mutes, and per-zone RGB colors.

## Feature Availability

| Feature | `nu-audio-ctl` | `nu-audio-gui` |
|---|:---:|:---:|
| Output relay, HP/RCA mutes | Yes | Yes |
| DS1882 L/R volume + stereo link | Yes | Yes |
| Mic routing + boost | Yes | Yes |
| DAC/ADC PCM filters | Yes | Yes |
| RGB mode (11 effects) + brightness | Yes (`--led-mode`) | Yes |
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
sudo udevadm trigger --action=change --subsystem-match=usb --attr-match=idVendor=3842
```

The rule grants access through a `uaccess` ACL for the active desktop user, so no
logout is needed. It is installed as `69-evga-nu-audio.rules` so it is parsed before
`71-seat.rules`; a `99-*` rule is parsed too late for the seat pipeline to see the
tag, which is what caused `USB permission error on interface 1`. It also sets
`GROUP="audio"`; if you prefer group access instead, run
`sudo usermod -aG audio "$USER"` and log back in.

Dependencies: Python 3 and `pyusb`; `PyQt6` for the GUI; `pipewire`, a session manager such as `wireplumber`, `pipewire-pulse` (or another `pactl` provider) and `swh-plugins` for the DSP/effects/mic-NR/line-in/sample-rate features; `polkit` for the GUI's boot-rule writer.

## Usage
Turn your speaker/headphone volume down before the first run; `--hp-vol 100` is `0 dB` (full output). The CLI stores state in `~/.config/nu-audio-ctl/state.json`, so omitted flags keep their previous values. The flags mirror the hardware controls:
```bash
nu-audio-ctl --output back --hp-vol 100   # rear 1/4" jack, 0 dB
nu-audio-ctl --output rca                 # automatic relay (RCA with nothing plugged in)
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
| Output relay `Auto` / `Back` / `Front` | USB byte `0x1A` (`0x80`/`0xC0`/`0xC1`) | Yes (`--output auto|back|front`; `rca`/`lineout`/`headphone` accepted as aliases) |
| Headphone DS1882 L/R volume, link, mute | USB bytes `0x14`–`0x17` | Yes |
| RCA line-out mute | USB byte `0x19` | Yes |
| Microphone `Auto` / `Back` / `Front` | USB byte `0x18` | Yes (`--mic`) |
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
| Auto-update / language / start minimised | Windows app settings | Not applicable |

## Current Limitations
- **Bit depth is fixed by the USB hardware at 32-bit `S32_LE`.** PipeWire processes audio in `float32`; 16-bit/24-bit output formats are not configurable, and no bit-depth override is written. (The legacy `bit_depth` field may still appear in `state.json`.)
- **DSP and mic noise reduction require PipeWire with `swh-plugins` and a running session manager.** The GUI writes `99-nuaudio-dsp.conf` and `99-nuaudio-mic-nr.conf` under `~/.config/pipewire/pipewire.conf.d/`. Both filter chains stay loaded. Slider, checkbox, drop-down and mode changes are debounced (`80 ms`) and pushed live to the running nodes with `pw-cli`; they do not rewrite the config, restart PipeWire, switch the default sink, or move app streams. Turning every effect off keeps audio on `nuaudio_dsp` as a flat passthrough. Toggling mic noise reduction only switches the default source. PipeWire is restarted (clean stop/start of the user audio stack) only when a graph file is first installed or migrated, or its target device changes. The generated modules use `nofail`, so a missing plugin will disable that chain instead of taking down PipeWire.
- **Mic Noise Reduction gates all four channels of the EVGA capture source** (`FL/FR/RL/RR`) rather than selecting a single physical microphone channel, and it relies on PipeWire's built-in `noisegate` (threshold/attack/hold/release only).
- **The DSP sink targets the EVGA sink discovered through `pactl`**, falling back to `alsa_output.usb-EVGA_Corporation_EVGA_NU_Audio-00.analog-surround-40`. If PipeWire/PulseAudio does not expose a node named with `EVGA_NU_Audio`, or `pactl` is unavailable, the chain cannot route automatically.
- **The 10-band GUI EQ uses one built-in `bq_peaking` filter per band per channel with `Q = 1.0`**, so adjacent bands overlap like a 1-octave graphic EQ. The reverb send is a mono L+R sum into `gverb_1216` (GVerb), whose stereo room tail is mixed back into the stereo dry path. Each room preset changes room size, decay time, damping, and wet level. Virtual Surround enables the `matrix_spatialiser_1422` stereo widener together with low/high tone lifts and, when no room is selected, a short reverb. `fast_lookahead_limiter_1913` limits the final output to `-1 dBFS`; its stereo-linked gain reduction can lower one channel when the other is boosted hard.
- **The Nahimic-style effects are PipeWire/LADSPA approximations, not exact copies of the Windows Nahimic APO DSP algorithms.** The reverse-engineered protocol covers the hardware controls (relay, DS1882, PCM filters, mic boost, RGB, etc.); it does not contain the Windows surround, reverb, compressor or stabilizer signal processing. The Linux effects are tuned for similar behavior only.
- **Line-in, EQ/effects, mic noise reduction, and sample-rate forcing are PipeWire/PulseAudio integration features**, not EVGA HID registers; they only apply while PipeWire and `pactl`/`pw-metadata` are running.
- **The installed `udev` rule sets the relay to `back` and headphone volume to 100% at boot.** The GUI's "Save Hardware & RGB Profile as Boot Default" writes a fuller `/etc/udev/rules.d/69-evga-nu-audio.rules` (including mutes, filters, and per-zone colors) using the resolved `nu-audio-ctl` path; the CLI itself does not update the boot rule. The rule is numbered `69-` so it is parsed before `71-seat.rules`, which is what makes the `uaccess` ACL survive a cold boot.
- **The hardware's `DSD_U32_BE` USB mode is not controlled by these tools**; playback is configured as PCM.
- **RGB effect timing/direction/filter are not exposed.** The reports leave those fields at the firmware defaults; only mode, brightness and the three zone colours are written. The Windows app stored a separate set of timings per effect.
- **The XMOS hardware equalizer (`EA 01 30`) is intentionally left flat**; the 10-band EQ, boosts and Nahimic-style effects run in the PipeWire filter chain so they apply to every PipeWire client. Sending both would equalize twice.
- **Per-channel level meters, the ASIO driver, and firmware flashing are not implemented.** Firmware flashing in particular is a destructive DFU operation that the Windows tool performs with a bundled image through `dfucons.exe`.
