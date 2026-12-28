# Datenschutz und Sicherheit

**Stromüberwachung standardmäßig lokal.** FRITZ!Box, Tasmota und Hue arbeiten im lokalen Netzwerk. Blink, Netatmo und OpenWeatherMap benötigen externe Anfragen nur, wenn die jeweilige Integration aktiviert ist.

- Einstellungen und Geheimnisse liegen in der Benutzerkonfiguration (`~/.config/cosmic_smartenergy_monitor.cfg`); tägliche Energieaggregate (7–31 Tage, mindestens 30 Tage für konfigurierte Solar-Eingangszähler) werden in `~/.local/share/cosmic-smartenergy-monitor/daily-energy.json` gespeichert. Rohdaten-Zeitreihen von Leistung und Sensoren werden nicht dauerhaft gespeichert.
- FRITZ!Box-HTTPS prüft Zertifikate standardmäßig. **Ungültige TLS-Zertifikate zulassen (nur FRITZ!Box)** befindet sich neben dem Feld für vertrauenswürdige CA-Zertifikate unter **Einstellungen → Verbindung**. Die Option betrifft nur den FRITZ!Box-Client; bevorzugen Sie eine vertrauenswürdige CA gegenüber deaktivierter Prüfung.
- **Hue-TLS-Hinweis:** Der Hue-spezifische HTTPS-Client prüft derzeit weder Zertifikatskette noch Hostnamen der Bridge; einige ältere Bridges verwenden beim Pairing HTTP. Koppeln Sie nur in einem vertrauenswürdigen LAN.
- Blink nutzt eine separate OAuth-Sitzungsdatei mit Besitzerrechten (`~/.config/cosmic_smartenergy_monitor.blink.json`), die atomar erneuert und nie in Diagnoseberichte aufgenommen wird. Der einmalige Helfer speichert weder Konto-Passwort noch Bestätigungscode. TLS-Prüfung bleibt aktiviert; geben Sie die Sitzungsdatei nicht weiter.
- Netatmo benötigt eine Entwickler-Client-ID, ein Client-Secret und einen Refresh-Token mit Berechtigung `read_station`. Refresh-Tokens können automatisch wechseln. Zugangsdaten sind vertraulich.
- Fügen Sie niemals Konfigurationsdateien, Tokens, Router-Passwörter oder ungeschwärzte Diagnosen in öffentliche Issues ein.

Lesen Sie [SECURITY.md](https://github.com/gpkvt/cosmic-ext-smart-monitor-applet/blob/main/SECURITY.md) zu Sicherheitsgrenzen, Meldungen und aktuellen Upstream-Hinweisen.

Melden Sie Sicherheitslücken privat über den Security-Tab des Repositorys, nicht über öffentliche Issues. Hängen Sie niemals Zugangsdaten oder ungeschwärzte Diagnosen an. Die SECURITY.md des Repositorys ist auch im lokalen Checkout verfügbar.
