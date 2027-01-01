---
hide:
  - navigation
  - toc
---

# Alle Funktionen für Energie und Smart Home

COSMIC SmartEnergy Monitor vereint Stromzähler, Umweltsensoren, Smart-Home-Geräte und Wetterdaten in einem konfigurierbaren COSMIC-Panel-Applet. Nutzen Sie es als Desktop-Dashboard oder betreiben Sie Überwachung und Metrik-Exporter ohne grafische Sitzung.

## Energie, Solar und Netzfluss

- Aktuelle Leistung (W) und aufsummierte Energie (Wh) unterstützter Zähler überwachen.
- Verbrauch und Solarerzeugung getrennt darstellen; Netzbezug, Einspeisung, Eigenverbrauch und Energieautarkie schätzen, soweit die vorhandenen Zähler dies ermöglichen.
- Den aktuellen Energiefluss von Solar und Netz zum Haushalt verfolgen.
- Die letzten sieben Kalendertage in Übersichten, sortierbaren Tabellen und interaktiven Diagrammen vergleichen.
- Die Solarproduktion von bis zu 365 Tagen in einer Tages-Heatmap erkunden.
- Verschachtelte Zählerbeziehungen berücksichtigen, um doppelte Zählungen zu vermeiden.

[Details zu Energieberechnung, Diagrammen und Solar-Heatmap](energy.md)

<figure class="app-screenshot app-screenshot--crop app-screenshot--daily-energy" markdown>

[![Tagesenergie, Solarproduktions-Heatmap und Energieflussdiagramme](assets/screenshots/daily-energy-history.png)](assets/screenshots/daily-energy-history.png)

<figcaption>Echte Tagesenergieansicht mit 365-Tage-Solar-Heatmap, gestapeltem Energiefluss, Solar-Eingang, Haushaltsverbrauch und Energiequoten.</figcaption>
</figure>

## Konfigurierbares Panel und Dashboard

- Festlegen, welche Messwerte im Panel erscheinen, darunter Leistung, Temperatur und Luftfeuchtigkeit.
- Einzelne Sensoren auswählen oder Innen- und Außenmittelwerte anzeigen.
- Popup-Bereiche, Geräte und Diagramme organisieren, nicht benötigte Bereiche ausblenden und bevorzugte Reihenfolgen dauerhaft speichern.
- Eigene Diagramme pro Gerät für verfügbare Messwerte erstellen. Linien-, Balken-, Flächen-, Tacho- oder Einzelwertansichten wählen, kompatible Reihen vergleichen und Detaildiagramme mit Hover-Werten und Statistiken öffnen.
- Bis zu 72 Stunden aktuelle Sensorhistorie anzeigen. Fehlende Messungen bleiben Lücken und werden nicht als null dargestellt.

<figure class="app-screenshot" markdown>

[![Erweitertes Diagramm mit Zeitreihe, Statistiken und Diagrammeinstellungen](assets/screenshots/graph-details.png)](assets/screenshots/graph-details.png)

<figcaption>Diagramm-Detailansicht mit Zeitreihe, Statistiken je Messreihe, Messwertauswahl und Darstellungseinstellungen.</figcaption>
</figure>

[Panel, Popup und Benachrichtigungen](usage.md) · [Energie und Diagramme](energy.md)

## Geräte, Räume und Smart-Home-Steuerung

- Unterstützte Geräte in einer gemeinsamen Geräteliste zusammenführen und benannten Räumen oder Gruppen zuordnen.
- Verfügbare Raum-Leistungswerte und Umgebungs-Mittelwerte vergleichen sowie die enthaltenen Geräte anzeigen.
- Kompatible FRITZ!Box-, Tasmota-, Kasa-/Tapo- und Hue-Geräte schalten.
- Passende Hue-Raumszenen steuern und Raumleuchten gemeinsam schalten.
- Unterstützte lokale Geräte automatisch erkennen, sofern die jeweilige Integration dies ermöglicht.

Die Steuerungsmöglichkeiten hängen von Gerät, Firmware und Integration ab. Hue unterstützt Lampen und kompatible Sensoren; Dimmen, allgemeine Szenensteuerung und vollständige Raum-/Gruppenverwaltung sind nicht verfügbar.

[Unterstützte Integrationen und Einrichtung](integrations.de.md) · [Gerätekompatibilität](compatibility.de.md)

<figure class="app-screenshot app-screenshot--crop app-screenshot--devices" markdown>

[![Gerätediagramme und gemessene Leistungsvergleiche](assets/screenshots/device-monitoring.png)](assets/screenshots/device-monitoring.png)

<figcaption>Echtes Geräte-Dashboard mit Temperaturverlauf, Leistungsvergleich, Einzelmesswerten und Raumzuordnung.</figcaption>
</figure>

## Internet- und Routerüberwachung

Die FRITZ!Box-Integration stellt bei Verfügbarkeit auch Router- und WAN-Informationen bereit: Download- und Upload-Raten, Zugangsart, Verbindungsstatus, Routermodell und FRITZ!OS-Version. Bandbreitenanzeigen und Verlaufsdiagramme ergänzen Energie- und Smart-Home-Messwerte.

<figure class="app-screenshot app-screenshot--crop app-screenshot--internet" markdown>

[![Internetbandbreite und FRITZ!Box-WAN-Details](assets/screenshots/internet-bandwidth.png)](assets/screenshots/internet-bandwidth.png)

<figcaption>Routerdetails, aktuelle Download- und Upload-Raten sowie historische Bandbreitendiagramme.</figcaption>
</figure>

## Einstellungen und Verbindungsverwaltung

Die Einstellungen sind in Oberfläche, Anzeige, Datenquellen, Layout und Support gegliedert. Für jede Integration gibt es einen eigenen Aktivierungsschalter und einen aufklappbaren Konfigurationsbereich. Dazu gehören generische HTTP(S)-JSON-Geräte, Home Assistant, MQTT, Prometheus und der Headless-Clientmodus.

<figure class="app-screenshot app-screenshot--crop app-screenshot--settings" markdown>

[![Übersicht der Anwendungseinstellungen](assets/screenshots/settings-overview.png)](assets/screenshots/settings-overview.png)

<figcaption>Die Einstellungsnavigation gruppiert Oberfläche, Aktualisierung, Benachrichtigungen, Integrationen, Layout und Diagnose.</figcaption>
</figure>

<figure class="app-screenshot app-screenshot--crop app-screenshot--connections" markdown>

[![Verbindungseinstellungen mit Integrationsschaltern](assets/screenshots/connection-settings.png)](assets/screenshots/connection-settings.png)

<figcaption>Nur benötigte Integrationen aktivieren und einzelne Verbindungen zur Konfiguration öffnen.</figcaption>
</figure>

## Sensoren, Wetter und Warnungen

- Innen- und Außentemperatur sowie Luftfeuchtigkeit unterstützter Geräte kombinieren.
- Netatmo-Sensorwerte wie CO₂, Geräuschpegel, Luftdruck und Regen anzeigen, sofern verfügbar.
- Aktuelles Wetter, Vorhersagen und standortbezogene Außenluftbelastung darstellen.
- Einen unterstützten Sensor als Quelle für die Außentemperatur auswählen.
- Konfigurierbare Temperatur- und CO₂-Grenzwertwarnungen sowie Batteriewarnungen für unterstützte Netatmo-Module erhalten.
- Eine kompakte Tageszusammenfassung aus dem Popup kopieren.

[Wetter- und Sensordetails](weather.de.md) · [Panel und Benachrichtigungen](usage.de.md)

## Integrationen

Verbinden Sie vorhandene Geräte und Dienste. Jede Integration lässt sich unabhängig konfigurieren; Messwerte und Steuerungsmöglichkeiten hängen von API und Hardware ab.

| Integration | Wichtigste Funktionen |
| --- | --- |
| FRITZ!Box Smart Home | Gerätestatus, Strom- und Energiemessung, Temperatur, kompatibles Schalten, Router- und WAN-Informationen |
| Tasmota | Strom- und Energiemessung, unterstütztes Schalten, lokale Erkennung |
| TP-Link Kasa / kompatibles Tapo | Lokale Erkennung, Leistung und native tägliche Energiehistorie sofern unterstützt, Schalten |
| Philips Hue | Lampensteuerung, kompatible Temperatur-, Helligkeits- und Bewegungssensoren |
| Netatmo Wetterstation | Wettermodul-Messwerte einschließlich Umweltsensoren und Batteriestatus |
| Blink *(experimentell)* | Zuletzt gemeldete Kamera-/Türklingeltemperatur, Batterie und Bewegungserkennungskonfiguration; kein Video oder Kamerasteuerung |
| Generisches HTTP(S)-JSON | Mehrere schreibgeschützte Endpunkte mit konfigurierbaren JSON-Pointer-Zuordnungen |
| Home Assistant | Schreibgeschützte Sensor-Entities über die REST-API |
| MQTT | Aktuelle Leistungs- und Umgebungswerte aus numerischen oder JSON-Nachrichten in konfigurierten Broker-Topics |
| OpenWeatherMap / Open-Meteo | Aktuelle Bedingungen, Luftbelastung und Wettervorhersagen |

[Integrationen einrichten und Einschränkungen](integrations.de.md) · [Unterstützte Geräte](compatibility.de.md)

## Headless-Überwachung und Prometheus

- Den Monitor ohne COSMIC Desktop, Panel oder grafische Sitzung betreiben.
- Verbindungen über einen interaktiven Terminal-Assistenten konfigurieren.
- Optional einen systemd-Benutzerdienst für den unbeaufsichtigten Betrieb installieren.
- Gespeicherte Messwerte über einen Prometheus-`/metrics`-Endpunkt für externe Dashboards und Überwachung bereitstellen.
- Dieselben Integrationen und Einstellungen im Desktop- und Headless-Modus verwenden.
- Mehrere Desktop-Applets im schreibgeschützten Client-Modus mit einer Headless-Instanz verbinden und deren zwischengespeicherte Messwerte gemeinsam nutzen, statt dieselben Geräte mehrfach abzufragen.

Der Exporter liest zwischengespeicherte Messwerte; ein Scrape löst keine neuen Geräteabfragen aus. Er ist standardmäßig deaktiviert und bindet nur an localhost, sofern keine andere Adresse konfiguriert wird.

[Headless einrichten](headless.de.md) · [Prometheus-Exporter](prometheus.de.md)

## Aktualisierung, Zuverlässigkeit und Messqualität

- Aktualisierungsintervalle für unterstützte Integrationen konfigurieren.
- Nicht erreichbare Geräte erneut versuchen und inaktive Integrationen melden, ohne fehlende Messwerte als null zu behandeln.
- Native Gerätezähler bevorzugen, sofern verfügbar; Schätzungen und unvollständige Summen kennzeichnen.
- Zwischengespeicherte Messwerte für Panel, Popup, Benachrichtigungen und Exporter gemeinsam nutzen.
- Den optionalen Headless-Betrieb unabhängig von der Desktop-Installation halten.

[Aktualisierungsintervalle](refresh.de.md) · [Datenschutz und Sicherheit](security.de.md)

[Unterstützte Geräte prüfen](compatibility.de.md){ .md-button }
[Benutzerhandbuch lesen](index.de.md){ .md-button }
