# Prometheus exporter

Under **Settings → Connection → Prometheus exporter**, enable **Enable /metrics endpoint** and choose a **Bind address (IP:port)**. The default is `127.0.0.1:9817` (local only; exporter disabled by default). To allow a Prometheus server on your LAN or in Docker to connect, explicitly bind a specific local-interface address such as `192.168.1.10:9817` or all IPv4 interfaces with `0.0.0.0:9817`. IPv6 literals are supported in bracketed notation, for example `[::1]:9817`. Changes apply without restarting the applet; the old listener is closed before rebinding, and invalid addresses never create an exposed listener. Prometheus text exposition includes FRITZ!Box/Tasmota device watts, temperatures, switches, separate input/output totals, selected and inactive device status; Hue lights/sensors; Blink camera temperature, battery and motion-detection configuration; Netatmo weather modules/CO₂ and alert thresholds; OpenWeatherMap conditions; WAN bandwidth/capacity; router uptime and integration availability. Missing measurements are omitted, not converted to 0. Each scrape reads a cached snapshot and **does not send any router, Hue, Blink, weather or Netatmo requests**. Labels include local device names and identifiers. The HTTP endpoint has **no authentication or TLS**; on non-loopback addresses, only allow trusted clients using your firewall. Example same-host Prometheus scrape config:

```yaml
scrape_configs:
  - job_name: cosmic_smartenergy_monitor
    static_configs:
      - targets: ['127.0.0.1:9817']
```

When Prometheus runs in Docker or on another machine, `127.0.0.1` refers to that service, not the desktop applet. For remote scraping, bind to the applet machine's trusted LAN IP (or `0.0.0.0`), then set the scrape target to that machine's **actual reachable IP and selected port**, not `0.0.0.0`. Limit inbound access to your Prometheus host through a firewall or authenticated proxy; never make this unauthenticated endpoint internet-facing. Prometheus stores historical samples itself; this endpoint exports only the latest applet readings, not locally saved history. The bind address is stored as `PROMETHEUS_BIND_ADDRESS` in `~/.config/cosmic_smartenergy_monitor.cfg`.

See [headless mode](headless.md) for unattended operation and [privacy and security](security.md) for security boundaries.

Blink metrics (when available): `fritz_monitor_blink_up`, `fritz_monitor_blink_online`, `fritz_monitor_blink_temperature_celsius`, `fritz_monitor_blink_battery_low`, `fritz_monitor_blink_battery_voltage` and `fritz_monitor_blink_motion_enabled`. These are last-reported cloud values, not live camera measurements. Unknown readings are omitted; motion enabled is a configuration flag, not a motion event.
