# Prometheus-Exporter

Aktivieren Sie unter **Einstellungen → Verbindung → Prometheus-Exporter** die Option **/metrics-Endpunkt aktivieren** und wählen Sie eine **Bind-Adresse (IP:Port)**. Standard ist `127.0.0.1:9817` (nur lokal; Exporter standardmäßig deaktiviert). Damit ein Prometheus-Server im LAN oder in Docker verbinden kann, binden Sie ausdrücklich eine lokale Schnittstellenadresse wie `192.168.1.10:9817` oder alle IPv4-Schnittstellen mit `0.0.0.0:9817`. IPv6-Adressen sind in Klammernotation möglich, etwa `[::1]:9817`. Änderungen gelten ohne Neustart; der alte Listener wird vor dem erneuten Binden geschlossen. Ungültige Adressen öffnen keinen Listener.

Die Prometheus-Textausgabe enthält FRITZ!Box-/Tasmota-Geräte-Wattwerte, Temperaturen, Schalter, getrennte Eingangs-/Ausgangssummen, ausgewählte und inaktive Gerätestatus; Hue-Lampen/Sensoren; Blink-Kameratemperatur, Batterie und Bewegungserkennungskonfiguration; Netatmo-Wettermodule/CO₂ und Warnschwellen; OpenWeatherMap-Werte; WAN-Bandbreite/-Kapazität; Router-Laufzeit und Integrationsverfügbarkeit. Fehlende Messwerte werden ausgelassen, nicht in 0 umgewandelt. Jeder Scrape liest einen zwischengespeicherten Snapshot und **sendet keine Router-, Hue-, Blink-, Wetter- oder Netatmo-Anfragen**. Labels enthalten lokale Gerätenamen und Kennungen.

Der HTTP-Endpunkt besitzt **keine Authentifizierung und kein TLS**. Bei Nicht-Loopback-Adressen dürfen nur vertrauenswürdige Clients per Firewall zugreifen. Beispiel für Prometheus auf demselben Host:

```yaml
scrape_configs:
  - job_name: cosmic_smartenergy_monitor
    static_configs:
      - targets: ['127.0.0.1:9817']
```

Wenn Prometheus in Docker oder auf einem anderen Rechner läuft, verweist `127.0.0.1` auf diesen Dienst, nicht auf das Desktop-Applet. Für entfernte Abfragen binden Sie die vertrauenswürdige LAN-IP des Applet-Rechners (oder `0.0.0.0`) und setzen das Scrape-Ziel auf dessen **tatsächlich erreichbare IP und den gewählten Port**, nicht auf `0.0.0.0`. Begrenzen Sie den Zugriff über Firewall oder authentifizierten Proxy; veröffentlichen Sie diesen unauthentifizierten Endpunkt niemals im Internet. Prometheus speichert historische Samples selbst; der Endpunkt liefert nur aktuelle Applet-Messwerte, nicht den lokalen Verlauf. Die Bind-Adresse wird als `PROMETHEUS_BIND_ADDRESS` in `~/.config/cosmic_smartenergy_monitor.cfg` gespeichert.

Siehe [Headless-Modus](headless.md) für unbeaufsichtigten Betrieb und [Datenschutz und Sicherheit](security.md) zu Sicherheitsgrenzen.

Blink-Metriken (sofern verfügbar): `fritz_monitor_blink_up`, `fritz_monitor_blink_online`, `fritz_monitor_blink_temperature_celsius`, `fritz_monitor_blink_battery_low`, `fritz_monitor_blink_battery_voltage` und `fritz_monitor_blink_motion_enabled`. Dies sind zuletzt gemeldete Cloud-Werte, keine Live-Kameramessungen. Unbekannte Werte werden ausgelassen; Bewegungserkennung ist ein Konfigurationsstatus, kein Bewegungsereignis.
