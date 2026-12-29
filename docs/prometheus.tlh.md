# Prometheus exporter

Settings → Connection → Prometheus exporter Daq Enable /metrics endpoint yIenable; Bind address (IP:port) yIwIv. Default 127.0.0.1:9817 (local only; exporter disabled). LAN/Docker Prometheus connectmeH local interface address (e.g. 192.168.1.10:9817) pagh IPv4 Hoch interface 0.0.0.0:9817 yIbind. IPv6 bracket notation [::1]:9817. Restart applet poQbe'; old listener close pIq rebind; invalid address exposed listener chenmoHbe'.

Prometheus text exposition FRITZ!Box/Tasmota watts, temperature, switch, separate input/output totals, selected/inactive device status; Hue lights/sensors; Blink temperature/battery/motion configuration; Netatmo weather/CO₂/alert thresholds; OpenWeatherMap conditions; WAN bandwidth/capacity; router uptime/integration availability yIinclude. Missing measurement omit, zero Daq convertbe'. Scrape cached snapshot neH yIread; router/Hue/Blink/weather/Netatmo request Qapbe'. Label local device name/ID. HTTP endpoint authentication/TLS Hutlh. Non-loopback address Daq firewall trusted client neH yIallow.

Same-host scrape config:

    scrape_configs:
      - job_name: cosmic_smartenergy_monitor
        static_configs:
          - targets: ['127.0.0.1:9817']

Prometheus Docker pagh latlh machine Daq 127.0.0.1 service machine ngu', desktop applet 'oHbe'. Remote scrape: applet machine trusted LAN IP pagh 0.0.0.0 Daq bind; scrape target applet machine actual reachable IP je selected port; 0.0.0.0 'oHbe'. Firewall/authenticated proxy Daq inbound access Prometheus host neH yIlimit; unauthenticated endpoint Internet Daq exposeQo'. Prometheus historical sample Daq store; endpoint latest applet reading neH export, local saved history exportbe'. Bind address PROMETHEUS_BIND_ADDRESS key ~/.config/cosmic_smartenergy_monitor.cfg Daq save.

[Headless mode](headless.tlh.md) je [privacy/security](security.tlh.md) yIlegh.

Blink metric availablechugh: smartmon_blink_up, smartmon_blink_online, smartmon_blink_temperature_celsius, smartmon_blink_battery_low, smartmon_blink_battery_voltage, smartmon_blink_motion_enabled. Cloud last-reported value 'oH; live camera measurement 'oHbe'. Unknown reading omit. Motion enabled configuration flag 'oH, motion event 'oHbe'.
