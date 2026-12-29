# Headless-Modus (kein COSMIC Desktop erforderlich)

Starten Sie das installierte Programm ohne Panel, Wayland-Sitzung oder grafische Anzeige. Der Headless-Modus fragt gespeicherte FRITZ!Box-/Tasmota-Geräte, verbundene Hue Bridge, Blink-Kameras, Netatmo-Stationen und optionale OpenWeatherMap-Daten unabhängig ab und stellt die jeweils neuesten verfügbaren Messwerte über denselben Prometheus-Exporter bereit. COSMIC wird nicht gestartet.

Führen Sie zuerst den **interaktiven Terminal-Einrichtungsassistenten** aus (kein Desktop erforderlich):

```bash
cosmic-smartenergy-monitor --headless --setup
```

Der Assistent führt durch optionale FRITZ!Box- und Tasmota-Verbindungen (einschließlich Gerätesuche und Auswahl), Hue-Bridge-Kopplung (physische Link-Taste drücken), Blink (nach dem [einmaligen Login-Helfer](integrations.de.md#blink-kameras-und-türklingeln-experimentell)), Netatmo, Wetter, Aktualisierungsintervall und Prometheus-Listener-Adresse. Vertrauliche Zugangsdaten werden ohne Terminal-Echo eingegeben, leere Antworten behalten gespeicherte Werte bei und **es wird nichts geschrieben, bevor Sie Speichern bestätigen**. Nicht-interaktive Eingaben werden abgelehnt, um unbeabsichtigte Änderungen zu vermeiden. Der alternative Befehl `cosmic-smartenergy-monitor --setup-headless` startet denselben Assistenten.

Der Assistent speichert die Konfiguration zusammen mit den normalen Applet-Einstellungen unter `~/.config/cosmic_smartenergy_monitor.cfg`. Sie können Geräte daher auch über das COSMIC-Applet konfigurieren. Starten Sie nach der Einrichtung den Headless-Exporter:

```bash
cosmic-smartenergy-monitor --headless --listen 127.0.0.1:9817
curl -fsS http://127.0.0.1:9817/metrics
```

Alternativ verwendet `cosmic-smartenergy-monitor --headless` den vom Assistenten oder unter **Einstellungen → Verbindung** aktivierten Exporter samt gespeicherter Bind-Adresse. `--listen IP:PORT` aktiviert den Exporter für diesen Lauf, ohne gespeicherte Einstellungen zu ändern. Ohne Optionen startet das Programm wie bisher das normale COSMIC-Applet. Mit `--help` sehen Sie alle Schalter.

Für unbeaufsichtigten Start auf einem systemd-Desktop installieren Sie ausdrücklich den **optionalen Benutzer-Service** mit `make install HEADLESS=1`. Ein normales `make install` installiert keinen neuen Headless-Dienst. Headless-Befehle verwenden dasselbe Programm und benötigen keinen Dienst. Anschließend:

```bash
systemctl --user daemon-reload
systemctl --user enable --now cosmic-smartenergy-monitor-headless.service
systemctl --user status cosmic-smartenergy-monitor-headless.service
```

Der Dienst ist **standardmäßig weder installiert noch aktiviert**. Bereits installierte Dienste bleiben bei Updates erhalten. Vermeiden Sie Panel- und Headless-Exporter auf derselben IP/Port-Kombination. Zum Stoppen: `systemctl --user disable --now cosmic-smartenergy-monitor-headless.service`. Zum Entfernen nur des Headless-Dienstes: `make uninstall-headless`; Applet, gemeinsames Programm und gespeicherte Daten bleiben erhalten. Headless-Überwachung benötigt eine laufende Benutzer-Service-Sitzung; `loginctl enable-linger "$USER"` ist optional, wenn sie nach dem Abmelden weiterlaufen soll.

**Sicherheit:** Der Exporter besitzt weder Authentifizierung noch TLS. Die Standardbindung `127.0.0.1` ist nur lokal erreichbar. Binden Sie nur dann an eine LAN-Schnittstelle, wenn der Zugriff eingeschränkt ist. Netatmo-OAuth-Refresh-Tokens können während des Headless-Betriebs in der gespeicherten Konfiguration aktualisiert werden. Der Prozess benötigt normale Benutzerrechte für Einstellungen und Netzwerk; Root ist nicht erforderlich. Headless-Modus exportiert aktuelle Messwerte, nicht die interaktive Panel-Oberfläche oder deren Benachrichtigungen.

## Desktop-Applet mit dieser Headless-Instanz verbinden

Starten Sie den Headless-Dienst einmal auf dem Rechner, der die Geräte erreichen kann. Unter derselben Adresse wie `/metrics` stellt er einen JSON-Snapshot unter `/snapshot` bereit. Starten Sie das Applet auf jedem Desktop- oder Panel-Rechner im Client-Modus:

```bash
cosmic-smartenergy-monitor --client http://192.168.1.10:9817
```

Ersetzen Sie die Adresse durch die LAN-Adresse des Headless-Rechners. Alternativ öffnen Sie **Einstellungen → Verbindungen → Headless-Client**, aktivieren die Option und tragen die Server-URL ein; starten Sie das Applet anschließend neu. Die Kommandozeilenoption hat Vorrang vor der gespeicherten Einstellung. Der Client-Modus fragt den zwischengespeicherten Snapshot alle 10 Sekunden ab und verbindet sich nicht selbst mit den konfigurierten Geräteintegrationen. Das lokale Applet behält seine eigenen Panel- und Popup-Einstellungen; Gerätebestand, Messwerte, Hue-Sensoren und -Leuchten, Netatmo-Sensoren, Blink-Status und aktuelles Wetter stammen von der Headless-Instanz. Der Client-Modus ist schreibgeschützt: Gerätesteuerung und lokale Suche sind nicht verfügbar. Tagesenergiehistorie und Wettervorhersagen bleiben lokal auf dem Desktop-Applet.

Der Endpunkt `/snapshot` verwendet dieselben Sicherheitseinstellungen wie der Prometheus-Listener und bietet weder Authentifizierung noch TLS. Binden Sie ihn nur an localhost oder ein vertrauenswürdiges, zugriffsbeschränktes LAN. Nicht direkt im Internet bereitstellen. Der Snapshot enthält Gerätenamen, Kennungen und aktuelle Messwerte, jedoch keine Integrationszugangsdaten.

Siehe auch [Prometheus-Exporter](prometheus.md).
