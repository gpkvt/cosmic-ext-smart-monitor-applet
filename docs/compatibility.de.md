---
hide:
  - navigation
  - toc
---

# Kompatibel mit Ihrem Smart Home

Nutzen Sie eine Integration oder kombinieren Sie mehrere. Verfügbare Messwerte und Steuerungen hängen von Hardware, Firmware und den jeweiligen APIs ab.

| Integration | Funktionen | Verbindung |
| --- | --- | --- |
| FRITZ!Box Smart Home | Kompatible Stromzähler, Schalter, Temperatursensoren und Thermostate | Lokales Netzwerk |
| Tasmota | Kompatible Leistungswerte und Schaltfunktionen | Lokales Netzwerk |
| TP-Link Kasa | Kompatible Steckdosen, Schalter, Lampen und Steckdosenleisten-Ausgänge; Messwerte sofern unterstützt | Lokales Netzwerk, optionales Backend |
| Philips Hue | Kompatible Lampen sowie Umwelt- und Bewegungssensoren | Lokale Bridge |
| Netatmo | Wetterstation und unterstützte Modulwerte | Cloud |
| Blink | Zuletzt gemeldete Kamera-/Türklingeltemperatur, Batterie und Bewegungskonfiguration, sofern verfügbar | Experimentelle Cloud-Integration |
| OpenWeatherMap | Aktuelle Bedingungen, Vorhersagen und Außenluftbelastung | Internet-API |

## Voraussetzungen

Das grafische Applet benötigt COSMIC Desktop. Aktuelle Releases bieten ein amd64-Debian-Paket, das auf Ubuntu 24.04 gebaut wurde. Andere Systeme können mit Rust und Cargo, GNU Make sowie den nativen libcosmic-Entwicklungsabhängigkeiten aus dem Quellcode bauen. Der optionale Headless-Modus benötigt COSMIC nicht.

## Wichtige Einschränkungen

Nicht jedes Gerät liefert Strommessungen. Hue und Netatmo sind keine Stromzähler. Blink bietet im Applet weder Video noch Kamerasteuerung; die inoffizielle API kann sich ändern. Einige Integrationen benötigen Zugangsdaten oder optionale Einrichtungstools.

[Integrationen einrichten](integrations.md){ .md-button }
[Installationsanforderungen](installation.md){ .md-button }
