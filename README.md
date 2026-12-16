# evga-nu-audio-linux (`nu-audio-ctl`)

Native Linux userspace driver and CLI utility that unlocks full volume and output relay switching on the **EVGA NU Audio** (`3842:3100`) without Windows, dual-booting, or extra adapters.

## The Problem on Linux
When plugging headphones or studio monitors into the **1/4" (6.35mm) jack** on an EVGA NU Audio card under Linux, output is nearly silent (a faint whisper) even with all PipeWire, PulseAudio, and `alsamixer` sliders at 100%:
1. **USB Audio Bridge (`3842:3100`):** Internally, the card is an XMOS USB Audio Class 2.0 device, not a standard PCIe sound device.
2. **Mechanical Output Relay:** A physical relay switches analog output between the **Red/White RCA Line-Out** and the **1/4" Headphone Out**. On Linux, it stays latched to RCA by default, leaving only faint crosstalk on the 1/4" port.
3. **Maxim DS1882 Analog Attenuator:** The headphone amp uses a Maxim DS1882 digital potentiometer controlled via proprietary XMOS USB HID `SET_REPORT` commands unexposed to `snd_usb_audio`.

## What This Driver Does
- Flips the physical mechanical relay between **Rear 1/4" Headphone Out (`back`)**, **RCA Line-Out (`rca`)**, and **Front Panel (`front`)**.
- Unmutes and sets the **Maxim DS1882** analog attenuator (`0-100%`, up to `0 dB` full volume).
- Installs a `udev` rule to auto-configure the card on boot and grant rootless access to the `audio` group.

## Installation

### 1. Install Dependencies (`python3` + `pyusb`)
- **Arch / Omarchy / Manjaro (via included PKGBUILD):**
  ```bash
  git clone https://github.com - **Arch / Omarchy / Manjaro:** `sudo pacman -S --needed python python-pyusb`- **Arch / Omarchy / Manjaro:** `sudo pacman -S --needed python python-pyusb` cd evga-nu-audio-linux - **Arch / Omarchy / Manjaro:** `sudo pacman -S --needed python python-pyusb`- **Arch / Omarchy / Manjaro:** `sudo pacman -S --needed python python-pyusb` makepkg -si
  ```
- **Debian / Ubuntu / Mint / Pop!_OS:** `sudo apt update && sudo apt install -y python3 python3-usb libusb-1.0-0`
- **Fedora / Nobara:** `sudo dnf install -y python3 python3-pyusb libusb1`
- **openSUSE:** `sudo zypper install -y python3 python3-pyusb libusb-1_0-0`
- **Other Distros:** `pip install --user pyusb` (with `libusb-1.0` installed)

### 2. Install `nu-audio-ctl` & `udev` Rules
```bash
git clone https://github.com/jas3x/evga-nu-audio-linux.git
cd evga-nu-audio-linux
sudo make install
sudo udevadm control --reload-rules
sudo usermod -aG audio "$USER"
```

## Usage
**Turn your speaker/headphone volume knob down to ~25% before running this the first time!**

```bash
sudo nu-audio-ctl --output back --hp-vol 100   # Rear 1/4" jack at 100% (0 dB)
nu-audio-ctl --output back --hp-vol 75         # Rear 1/4" jack at 75%
nu-audio-ctl --output rca                      # Switch relay to Red/White RCA Line-Out
nu-audio-ctl --output front                    # Switch relay to Front Panel header
nu-audio-ctl --output back --hp-mute           # Mute DS1882 headphone output
```

## Reverse-Engineered USB Protocol (`3842:3100`)
- **Control Transfer:** `bmRequestType=0x21`, `bRequest=0x09` (`SET_REPORT`), `wValue=0x0300` (Feature Report 0), `wIndex=1`, `wLength=64`
- **Payload:**
  - `buf[0..2]`: `0xEA 0x01 0x11`
  - `buf[0x14]`: DS1882 Mute (`0x80` = unmuted, `0xC0` = muted)
  - `buf[0x15..0x16]`: DS1882 L/R Attenuation (`0x32 - (vol // 2)`, `0x00` = `0 dB`, `0x3F` = `-63 dB`)
  - `buf[0x1A]`: Output Relay (`0x80` = Auto/RCA, `0xC0` = Rear 1/4" Jack, `0xC1` = Front Panel)
