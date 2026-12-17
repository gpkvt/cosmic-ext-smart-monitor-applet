# Troubleshooting

| Symptom | First check |
| --- | --- |
| Applet missing from panel settings | Confirm the desktop entry is in `/usr/share/applications`; reopen COSMIC Settings or relog |
| Applet disappears after loading | Reinstall **both** the binary and desktop entry; an old `X-CosmicHoverPopup` entry can cause unexpected synthetic hover clicks |
| FRITZ!Box connection error | Check URL, authorized Smart Home account, certificate hostname and configured CA |
| Tasmota devices missing | Open Settings → Diagnostics → Tasmota → Find Tasmota devices. This enables subnet scanning, refreshes cached addresses and reloads readings without changing device selections. With subnet scanning enabled, monitored Tasmota devices are rediscovered on startup and approximately every 15 minutes during normal refreshes; missing devices trigger faster recovery attempts. The scan covers the private /24 of the configured FRITZ!Box address. The applet checks the hardware MAC address on each reading and before power commands, so a reused IP cannot be accepted as a different saved device. Confirmed address changes update the cache without changing device selections or history. Devices must report a valid MAC address in their Tasmota status response. |
| Missing wattage or temperature | Check whether the physical device exposes that measurement; missing is not zero |
| Hue bridge not found | Rescan via mDNS or enter its private IP; press the bridge link button during pairing |
| Netatmo readings missing | Verify Internet connectivity and OAuth `read_station` scope |
| Weather unavailable | Check OpenWeatherMap API key and location; core power monitoring remains independent |

## Graphics rendering

The graphical applet enables libcosmic's GPU-accelerated renderer alongside its software renderer. Iced normally tries the GPU backend first and falls back to software rendering if initialization fails. This avoids CPU rasterization of large scrolling popup surfaces on supported graphics drivers. If graphics initialization causes problems, set `ICED_BACKEND=tiny-skia` in the environment of the applet process before it starts to select the software renderer. Headless monitoring does not initialize a graphical renderer.

Journal diagnostics are disabled by default. For troubleshooting, use the diagnostics report in settings or start the executable with `--debug` (also supported with `--headless`). Stop the existing instance before starting a debug instance. To inspect its journal output:

```bash
journalctl -b -t cosmic-smartenergy-monitor -p debug -n 120 --no-pager
pgrep -af 'cosmic-smartenergy-monitor|cosmic-panel'
```

An outdated local desktop entry can override a newer system installation. Reinstall the current desktop entry together with the binary.

For updates and help, see [release notes](https://github.com/gpkvt/cosmic-ext-smart-monitor-applet/blob/main/CHANGELOG.md) and [report an issue](https://github.com/gpkvt/cosmic-ext-smart-monitor-applet/issues). Include relevant versions and redacted diagnostics when reporting a problem.
