# Headless mode (COSMIC Desktop poQbe')

Installed binary panel, Wayland session, graphical display pagh Hutlh yIrun. Saved FRITZ!Box/Tasmota, Hue Bridge, Blink, Netatmo, optional OpenWeatherMap data independently poll; latest measurement same Prometheus exporter Daq yInob. COSMIC launchbe'.

## Terminal setup wizard

cosmic-smartenergy-monitor --headless --setup

Wizard optional FRITZ!Box/Tasmota connection and device discovery, Hue Bridge pairing (physical link button yIpress), Blink one-time helper, Netatmo, weather, refresh interval, Prometheus listen address yIconfigure. Sensitive credential terminal Daq echo-be'; blank answer saved value retain; Save confirm pa' De' writebe'. Non-interactive input refuse. Alternative cosmic-smartenergy-monitor --setup-headless.

Configuration regular applet preference retlh ~/.config/cosmic_smartenergy_monitor.cfg Daq save; COSMIC applet lo'laH je. Setup pIq exporter yIstart:

cosmic-smartenergy-monitor --headless --listen 127.0.0.1:9817
curl -fsS http://127.0.0.1:9817/metrics

Alternative cosmic-smartenergy-monitor --headless wizard/Settings enable exporter je saved bind address yIlo'. --listen IP:PORT current runvaD exporter enable; saved setting choHbe'. Option Hutlhchugh normal COSMIC applet yIstart. --help switch Hoch yIlegh.

## Optional systemd service

Unattended startup systemd desktop Daq optional user service yIinstall: make install HEADLESS=1. Normal make install headless service installbe'.

systemctl --user daemon-reload
systemctl --user enable --now cosmic-smartenergy-monitor-headless.service
systemctl --user status cosmic-smartenergy-monitor-headless.service

Service default install/enablebe'. Existing installed service update preserve. Panel exporter je headless exporter same IP/port lo'Qo'. Stop: systemctl --user disable --now cosmic-smartenergy-monitor-headless.service. Only service uninstall: make uninstall-headless; applet, executable, saved data retain. Running user service session poQ; logout pIq je continue 'e' needchugh loginctl enable-linger "$USER" optional.

**Security:** exporter authentication/TLS Hutlh. Default 127.0.0.1 local neH. LAN interface Daq bindchugh access restrict. Netatmo OAuth refresh token saved config Daq update-laH. Normal user settings/network access neH; root poQbe'. Headless current reading export; interactive panel UI/notification exportbe'.

## Desktop applet headless instance Daq connect

Device yIreachlaHbogh machine Daq headless service wa'logh yIrun. Same address Daq /metrics je /snapshot JSON snapshot qem. Desktop/panel host Daq client mode:

cosmic-smartenergy-monitor --client http://192.168.1.10:9817

Address headless host LAN address Daq yIchang. Alternative Settings → Connections → Headless client enable, server URL yIchel; restart applet. Command-line option saved setting override. Client cached snapshot 10 seconds poll; configured device integration connectbe'. Local applet panel/popup layout preference retain; live device, readings, Hue, Netatmo, Blink, weather headless host Daq qem. Read-only: device control/local discovery Hutlh. Daily energy history/weather forecast desktop local neH.

Snapshot endpoint Prometheus listener security setting same; authentication/TLS Hutlh. Loopback pagh trusted restricted LAN neH. Internet Daq exposeQo'. Snapshot device name, ID, current reading qem; integration credential Hutlh.

[Prometheus exporter](prometheus.tlh.md) yIlegh.
