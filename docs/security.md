# Privacy and security

**Local by default for power monitoring.** FRITZ!Box, Tasmota and Hue operate on the local network. Blink, Netatmo and OpenWeatherMap require external requests only when their respective integrations are enabled.

- Settings and secrets are kept in the user's configuration (`~/.config/cosmic_smartenergy_monitor.cfg`); daily energy aggregates (7–31 days, with at least 30 days for configured solar input meters) are stored in `~/.local/share/cosmic-smartenergy-monitor/daily-energy.json`. Raw power and sensor time series are not retained.
- FRITZ!Box HTTPS validates certificates by default. **Allow invalid TLS certificates (FRITZ!Box only)** appears beside the trusted CA certificate field in **Settings → Connection**. It affects only the FRITZ!Box client; prefer adding a trusted CA to disabling verification.
- **Hue TLS caveat:** The Hue-specific HTTPS client does not currently validate the Bridge's certificate chain or hostname, and some older bridges may use HTTP for pairing. Pair only on a trusted LAN.
- Blink uses a separate owner-only OAuth session file (`~/.config/cosmic_smartenergy_monitor.blink.json`), rotated atomically and never included in diagnostic reports. The one-time helper does not persist the account password or verification code. TLS verification remains enabled; do not share the session file.
- Netatmo requires a developer client ID, client secret and refresh token with `read_station` permission. Refresh tokens may rotate automatically. Treat credentials as private.
- Never paste configuration files, tokens, router passwords or unredacted diagnostics into a public issue.

Read [SECURITY.md](https://github.com/gpkvt/cosmic-ext-smart-monitor-applet/blob/main/SECURITY.md) for security boundaries, reporting guidance and current upstream dependency advisories.


Report vulnerabilities privately through the repository's Security tab, not through public issues. Never attach credentials or unredacted diagnostics. The repository's SECURITY.md is also available in your local checkout.
