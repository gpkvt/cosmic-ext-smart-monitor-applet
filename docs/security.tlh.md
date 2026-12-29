# Privacy je security

**Power monitoring local-first.** FRITZ!Box, Tasmota, Hue local network Daq Qap. Blink, Netatmo, OpenWeatherMap integration enablelu'chugh neH external request poQ.

- Settings je secret user config (~/.config/cosmic_smartenergy_monitor.cfg) Daq save; daily energy aggregate (7–31 jaj; configured solar input meter minimum 30 jaj) ~/.local/share/cosmic-smartenergy-monitor/daily-energy.json Daq save. Raw power/sensor time-series retainbe'.
- FRITZ!Box HTTPS certificate default validate. **Allow invalid TLS certificates (FRITZ!Box only)** trusted CA field retlh Settings → Connection Daq tu'lu'. FRITZ!Box client neH affect; verification disable pagh trusted CA chel: trusted CA prefer.
- **Hue TLS caveat:** Hue-specific HTTPS client Bridge certificate chain/hostname validatebe'. Some older bridge pairing HTTP lo'laH. Trusted LAN Daq neH pair.
- Blink separate owner-only OAuth session file ~/.config/cosmic_smartenergy_monitor.blink.json; atomic rotate; diagnostic report Daq includeQo'. One-time helper account password/verification code persistbe'. TLS verification enabled; session file shareQo'.
- Netatmo developer client ID, client secret, refresh token, read_station permission poQ. Refresh token automatically rotate-laH. Credential private yIpol.
- Configuration, token, router password, unredacted diagnostic public issue Daq pasteQo'.

Security boundary, reporting guide, dependency advisory: [SECURITY.md](https://github.com/gpkvt/cosmic-ext-smart-monitor-applet/blob/main/SECURITY.md).

Vulnerability privately repository Security tab Daq report; public issue Daq Qo'. Credential/unredacted diagnostic attachQo'. Local checkout Daq SECURITY.md je tu'lu'.
