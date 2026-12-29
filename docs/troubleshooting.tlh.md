# Troubleshooting

| Symptom | First check |
|---|---|
| Applet panel settings Daq missing | desktop entry /usr/share/applications Daq tu'; COSMIC Settings reopen pagh relog |
| Applet loading pIq disappear | binary je desktop entry both reinstall; old X-CosmicHoverPopup entry synthetic hover click chenmoHlaH |
| FRITZ!Box connection error | URL, authorized Smart Home account, certificate hostname, configured CA yIcheck |
| Tasmota device missing | Settings → Diagnostics → Tasmota → Find Tasmota devices. Subnet scan enable; cached address refresh; reading reload; device selection choHbe'. Enabled scan startup je normal refresh Daq ~15 min rediscover; missing device faster retry. Configured FRITZ!Box address private /24 scan. Applet each reading je power command pa' hardware MAC check; reused IP latlh saved device 'oH 'e' acceptbe'. Confirmed address change cache update; selection/history choHbe'. Tasmota status response valid MAC poQ. |
| Wattage/temperature missing | physical device measurement nob'a' yIcheck; missing zero 'oHbe' |
| Hue bridge not found | mDNS rescan pagh private IP yIchel; pairing Daq bridge link button press |
| Netatmo reading missing | Internet je OAuth read_station scope yIverify |
| Weather unavailable | OpenWeatherMap API key/location yIcheck; core power monitoring pIm taH |

## Graphics rendering

Graphical applet libcosmic GPU-accelerated renderer je software renderer enable. Iced wa'DIch GPU backend try; initialization failchugh software fallback. Supported graphics driver Daq large scrolling popup surface CPU rasterization yIavoid. Graphics initialization problemchugh applet process environment Daq start pa' ICED_BACKEND=tiny-skia yIset; software renderer select. Headless monitoring graphical renderer initializebe'.

Journal diagnostics default disabled. Troubleshooting: settings diagnostics report yIlo' pagh executable --debug (headless je supported) yIstart. Debug instance start pa' existing instance yIstop. Journal output:

    journalctl -b -t cosmic-smartenergy-monitor -p debug -n 120 --no-pager
    pgrep -af 'cosmic-smartenergy-monitor|cosmic-panel'

Old local desktop entry new system install overridelaH. Current desktop entry binary je reinstall.

Update/help: [release notes](https://github.com/gpkvt/cosmic-ext-smart-monitor-applet/blob/main/CHANGELOG.md), [report issue](https://github.com/gpkvt/cosmic-ext-smart-monitor-applet/issues). Relevant version je redacted diagnostic yIchel.
