---
hide:
  - navigation
  - toc
---

# Kompatibel mit Ihrem Smart Home

Nutzen Sie eine Integration oder kombinieren Sie mehrere. Verfügbare Messwerte und Steuerungen hängen von Hardware, Firmware und den jeweiligen APIs ab. Die folgenden Integrationen werden sowohl im Desktop- als auch im optionalen Headless-Betrieb unterstützt, sofern nicht anders angegeben.

| Integration | Funktionen | Verbindung |
| --- | --- | --- |
| FRITZ!Box Smart Home | Kompatible Stromzähler, Schalter, Temperatursensoren und Thermostate | Lokales Netzwerk |
| Tasmota | Kompatible Leistungswerte und Schaltfunktionen | Lokales Netzwerk |
| TP-Link Kasa | Kompatible Steckdosen, Schalter, Lampen und Steckdosenleisten-Ausgänge; Messwerte sofern unterstützt | Lokales Netzwerk, optionales Backend |
| Philips Hue | Kompatible Lampen sowie Umwelt- und Bewegungssensoren | Lokale Bridge |
| Netatmo | Wetterstation und unterstützte Modulwerte | Cloud |
| Blink | Zuletzt gemeldete Kamera-/Türklingeltemperatur, Batterie und Bewegungskonfiguration, sofern verfügbar | Experimentelle Cloud-Integration |
| Home Assistant | Mehrere Geräte mit zugeordneten Sensor-Entitäten für Leistungs- und Umgebungswerte; Einheitenumrechnung wird unterstützt | Home-Assistant-REST-API |
| MQTT | Mehrere Geräte mit Leistungs- und Umgebungswerten aus numerischen oder JSON-Nachrichten; QoS-1-Abonnements und TLS werden unterstützt | MQTT- oder MQTT-over-TLS-Broker |
| Generisches HTTP(S)-JSON | Mehrere unabhängige Endpunkte; JSON-Pointer-Zuordnung für Leistung, Temperatur, Luftfeuchtigkeit, CO₂, Druck, Geräuschpegel und Beleuchtungsstärke | HTTP- oder HTTPS-JSON-Endpunkt |
| OpenWeatherMap | Aktuelle Bedingungen, Vorhersagen und Außenluftbelastung | Internet-API |

## Flexible Quellen für DIY und Automatisierung

Mit **Home Assistant** wählen Sie Sensor-Entitäten aus und ordnen deren Zustände den Messwerten zu. Benötigt werden die Serveradresse und ein langlebiges Zugriffstoken. Die Integration funktioniert auch im Headless-Modus.

**MQTT** abonniert konfigurierte Broker-Topics und ordnet eingehende Sensorwerte den Messgrößen zu. Konfigurieren Sie Broker, optionale Zugangsdaten und Topic-Zuordnungen. Verwenden Sie `mqtts://`, wenn der Broker TLS erfordert. MQTT-Daten stehen ebenfalls dem Headless-Monitor und dem Prometheus-Exporter zur Verfügung.

**Generisches HTTP(S)-JSON** eignet sich für DIY-Geräte wie ESP32-basierte Sensoren und kleine eigene Dienste. Fügen Sie beliebig viele Endpunkte hinzu, aktivieren Sie jeden unabhängig und ordnen Sie Felder der JSON-Antwort über JSON-Pointer-Pfade zu. Unterstützt werden Leistung, Temperatur, Luftfeuchtigkeit, CO₂, Druck, Geräuschpegel und Beleuchtungsstärke. Diese Quellen verwenden denselben Überwachungspfad im Desktop- und Headless-Betrieb.

## Voraussetzungen

Das grafische Applet benötigt COSMIC Desktop. Aktuelle Releases bieten ein amd64-Debian-Paket, das auf Ubuntu 24.04 gebaut wurde. Andere Systeme können mit Rust und Cargo, GNU Make sowie den nativen libcosmic-Entwicklungsabhängigkeiten aus dem Quellcode bauen. Der optionale Headless-Modus benötigt COSMIC nicht.

## Wichtige Einschränkungen

Nicht jedes Gerät liefert Strommessungen. Hue und Netatmo sind keine Stromzähler. Messwerte aus Home Assistant und MQTT hängen von den konfigurierten Entitäten und Topics sowie den dort veröffentlichten Daten ab. Generische JSON-Geräte benötigen einen erreichbaren HTTP(S)-Endpunkt mit gültiger JSON-Antwort; die Zuordnungen müssen zur Struktur der Antwort passen. Blink bietet im Applet weder Video noch Kamerasteuerung; die inoffizielle API kann sich ändern. Einige Integrationen benötigen Zugangsdaten oder optionale Einrichtungstools.

[Integrationen einrichten](integrations.md){ .md-button }
[Installationsanforderungen](installation.md){ .md-button }
