# Headless mode (no COSMIC desktop required)

Run the installed binary without a panel, Wayland session or graphical display. Headless mode polls the saved FRITZ!Box/Tasmota devices, connected Hue Bridge, Blink cameras, Netatmo stations and optional OpenWeatherMap data independently, and serves their latest available measurements through the same Prometheus exporter. It does not launch COSMIC.

Run the **interactive terminal setup wizard** first (no desktop required):

```bash
cosmic-smartenergy-monitor --headless --setup
```

The wizard guides you through optional FRITZ!Box and Tasmota connections (including device discovery and selection), Hue Bridge pairing (press its physical link button), Blink (after the [one-time login helper](integrations.md#blink-cameras-and-doorbells-experimental)), Netatmo, weather, refresh interval, and the Prometheus listening address. Sensitive credentials are entered without terminal echo, blank answers retain saved values, and **nothing is written until you confirm Save**. It refuses non-interactive input to avoid accidental configuration changes. The alternative command `cosmic-smartenergy-monitor --setup-headless` starts the same wizard.

The wizard stores the configuration alongside regular applet preferences at `~/.config/cosmic_smartenergy_monitor.cfg`, so you may also configure devices using the COSMIC applet if you prefer. After setup, start the headless exporter:

```bash
cosmic-smartenergy-monitor --headless --listen 127.0.0.1:9817
curl -fsS http://127.0.0.1:9817/metrics
```

Alternatively, `cosmic-smartenergy-monitor --headless` uses the exporter enabled by the wizard or in **Settings → Connection**, together with its saved bind address. The `--listen IP:PORT` option enables the exporter for that run without changing saved settings. With no options, the executable starts the normal COSMIC applet as before. Use `--help` to see all switches.

For unattended startup on a systemd-based desktop, explicitly install the **optional user service** with `make install HEADLESS=1`. A normal `make install` does not install a new headless service. Headless commands use the same executable and do not require a service. Then:

```bash
systemctl --user daemon-reload
systemctl --user enable --now cosmic-smartenergy-monitor-headless.service
systemctl --user status cosmic-smartenergy-monitor-headless.service
```

The service is **not installed or enabled by default**. Existing installed services are preserved on updates. Avoid running the panel exporter and the headless exporter on the same IP/port. To stop it, run `systemctl --user disable --now cosmic-smartenergy-monitor-headless.service`. To uninstall only the headless service, run `make uninstall-headless`; this keeps the applet, shared executable and saved data intact. Headless monitoring requires a running user service session; `loginctl enable-linger "$USER"` is optional if you need it to continue after logout.

**Security:** The exporter has no authentication or TLS. The default `127.0.0.1` binding is local only. Bind to a LAN interface only if access is restricted. Netatmo OAuth refresh tokens may be updated in the saved configuration during headless operation. The process needs normal user access to its settings and network; root is not required. Headless mode exports current readings, not the interactive panel UI or its notifications.

## Connect a desktop applet to this headless instance

Run the headless service once on the machine that can reach your devices. It serves a JSON snapshot at `/snapshot` on the same address as `/metrics`. On each desktop or panel host, launch the applet in client mode:

```bash
cosmic-smartenergy-monitor --client http://192.168.1.10:9817
```

Replace the address with the headless host's LAN address. Alternatively, open **Settings → Connections → Headless client** in the applet, enable the option and enter the server URL; restart the applet for the setting to take effect. The command-line option overrides the saved setting. Client mode polls the cached snapshot every 10 seconds and does not connect to the configured device integrations itself. The local applet keeps its own panel and popup layout preferences; live device inventory, readings, Hue sensors/lights, Netatmo sensors, Blink status and current weather come from the headless host. Client mode is read-only: device controls and local discovery are not available. Daily energy history and weather forecasts remain local to the desktop applet.

The `/snapshot` endpoint shares the Prometheus listener's security settings and has no authentication or TLS. Bind it only to loopback or a trusted, access-restricted LAN. Do not expose it directly to the Internet. The snapshot contains device names, identifiers and current readings, but no integration credentials.

See also [Prometheus exporter](prometheus.md).
