# Supported integrations

| Integration | What it provides | Connection |
| --- | --- | --- |
| **FRITZ!Box Smart Home** | Device state, power/energy and temperature where supported; switching for compatible devices | Local FRITZ!Box API |
| **Tasmota** | Power readings and supported switching; mDNS discovery and targeted LAN scanning | Local HTTP |
| **Philips Hue Bridge** | Light switching; motion detection switching; compatible sensor temperature, illuminance and motion | Local CLIP v2 API |
| **Blink** | Last-reported camera/doorbell temperature, battery and motion-detection configuration where available; no video or switching | Unofficial Blink cloud HTTPS API, OAuth/2FA |
| **Netatmo Weather Stations** | Read-only station/module readings and sensor readings; no power data | Netatmo cloud HTTPS API, OAuth `read_station` |
| **OpenWeatherMap** | Conditions, outdoor pollutant concentrations and 1–5 air pollution index, plus forecast | Internet API key |

Actual measurements depend on each device and its firmware/API. Hue scenes, dimming, rooms and groups are not implemented. The Netatmo integration is limited to Weather Stations and their supported modules, not thermostats, cameras or other Netatmo product families.


## Blink cameras and doorbells (experimental)

Blink uses an unofficial cloud API which can change without notice. The applet reads the cloud's cached inventory (not live camera sensors). Supported cameras and doorbells appear in Devices and can be assigned to groups and indoor/outdoor locations. Reported temperatures are available for the panel and temperature alerts; availability and freshness depend on the camera's own reporting schedule. Missing readings are omitted. Motion detection indicates whether detection is configured, not whether motion is occurring. There is no live video, snapshot download, arming/disarming or camera switching.

Run the optional one-time OAuth/2FA helper from the source checkout as the same user who runs the applet or headless service:

```bash
python3 -m venv ~/.local/share/cosmic-smartenergy-monitor/blink-login
~/.local/share/cosmic-smartenergy-monitor/blink-login/bin/pip install 'blinkpy>=0.25.0,<0.26'
~/.local/share/cosmic-smartenergy-monitor/blink-login/bin/python packaging/blink-login.py
```

Enter your Blink email, password and verification code in the terminal. The helper does not save the password or verification code. It saves only the renewable session in the owner-only file `~/.config/cosmic_smartenergy_monitor.blink.json`. Python and BlinkPy are not used by the running applet. Keep the session file private.

Then enable **Settings → Connection → Blink → Enable Blink** (or enable Blink in the headless setup wizard). The default refresh is 15 minutes; the minimum automatic interval is five minutes. The applet only requests the inventory when needed by its visible UI, temperature alerts or exporter and does not request images or wake cameras explicitly. If a cloud or authentication error persists, rerun the helper, then choose **Connect / Refresh Blink**. Blink may reject third-party authentication; there is no supported workaround in the applet. Disabling Blink stops polling without deleting the session. To remove the locally stored credentials, disable Blink, stop any headless monitor and delete the session file; revoke the session in your Blink account if appropriate.
