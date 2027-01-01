# Unterstützte Integrationen

| Integration | Funktionen | Verbindung |
| --- | --- | --- |
| **FRITZ!Box Smart Home** | Gerätestatus, Leistung/Energie und Temperatur sofern unterstützt; Schalten kompatibler Geräte | Lokale FRITZ!Box-API |
| **Tasmota** | Leistungswerte, native tägliche Energiehistorie und unterstützte Schaltfunktionen; mDNS-Erkennung und gezielte LAN-Suche | Lokales HTTP |
| **TP-Link Kasa / Tapo** | Leistung und native tägliche Energiehistorie sofern unterstützt; lokale Erkennung und Schalten | Lokales Netzwerk über python-kasa |
| **Philips Hue Bridge** | Lampensteuerung; kompatible Sensorwerte zu Temperatur, Helligkeit und Bewegung | Lokale CLIP-v2-API |
| **Blink** | Zuletzt gemeldete Kamera-/Türklingeltemperatur, Batterie und Bewegungserkennungskonfiguration sofern verfügbar; kein Video oder Schalten | Inoffizielle Blink-Cloud-HTTPS-API, OAuth/2FA |
| **Netatmo Wetterstationen** | Nur Lesezugriff auf Stations-, Modul- und Sensorwerte; keine Stromdaten | Netatmo-Cloud-HTTPS-API, OAuth `read_station` |
| **Generisches HTTP(S)-JSON** | Frei zugeordnete Leistungs- und Umgebungswerte beliebig vieler JSON-Endpunkte | Konfigurierte HTTP(S)-GET-Endpunkte |
| **OpenWeatherMap** | Wetterbedingungen, Außenluft-Schadstoffwerte und Luftqualitätsindex von 1–5 sowie Vorhersage | Internet-API-Schlüssel |
| **Home Assistant** | Schreibgeschützte Leistungs- und Umgebungssensoren, Zuordnung über Entity-IDs | Home-Assistant-REST-API, langlebiger Zugriffstoken |
| **MQTT** | Aktuelle Leistungs- und Umgebungsmesswerte aus numerischen MQTT-Topics | MQTT-Broker-URL; optionaler Benutzername und Passwort; exaktes Topic je Messgröße |

Die tatsächlichen Messwerte hängen von Gerät, Firmware und API ab. Hue-Szenen, Dimmen, Räume und Gruppen werden nicht implementiert. Netatmo unterstützt Wetterstationen und deren Module, nicht Thermostate, Kameras oder andere Netatmo-Produktfamilien.

## Blink-Kameras und Türklingeln (experimentell)

Blink verwendet eine inoffizielle Cloud-API, die sich jederzeit ändern kann. Das Applet liest den zwischengespeicherten Cloud-Gerätebestand, keine Live-Kamerasensoren. Unterstützte Kameras und Türklingeln erscheinen unter Geräte und können Gruppen sowie Innen-/Außenbereichen zugeordnet werden. Gemeldete Temperaturen stehen im Panel und für Temperaturwarnungen zur Verfügung; Aktualität und Verfügbarkeit hängen vom Meldeintervall der Kamera ab. Fehlende Werte werden ausgeblendet. Bewegungserkennung zeigt, ob sie konfiguriert ist, nicht ob gerade Bewegung stattfindet. Live-Video, Snapshot-Download, Scharf-/Unscharfschaltung und Kamerasteuerung gibt es nicht.

Führen Sie den optionalen einmaligen OAuth-/2FA-Helfer aus dem Quellverzeichnis als derselbe Benutzer aus, der das Applet oder den Headless-Dienst betreibt:

```bash
python3 -m venv ~/.local/share/cosmic-smartenergy-monitor/blink-login
~/.local/share/cosmic-smartenergy-monitor/blink-login/bin/pip install 'blinkpy>=0.25.0,<0.26'
~/.local/share/cosmic-smartenergy-monitor/blink-login/bin/python packaging/blink-login.py
```

Geben Sie Blink-E-Mail, Passwort und Bestätigungscode im Terminal ein. Der Helfer speichert weder Passwort noch Bestätigungscode, sondern nur die erneuerbare Sitzung in der nur für den Besitzer lesbaren Datei `~/.config/cosmic_smartenergy_monitor.blink.json`. Python und BlinkPy werden vom laufenden Applet nicht verwendet. Halten Sie die Sitzungsdatei geheim.

Aktivieren Sie anschließend **Einstellungen → Verbindung → Blink → Blink aktivieren** (oder Blink im Headless-Assistenten). Standardintervall sind 15 Minuten, das automatische Minimum beträgt fünf Minuten. Das Applet fragt den Gerätebestand nur ab, wenn ihn UI, Temperaturwarnungen oder Exporter benötigen, und fordert keine Bilder an oder weckt Kameras gezielt. Bei anhaltenden Cloud- oder Authentifizierungsfehlern führen Sie den Helfer erneut aus und wählen **Verbinden / Blink aktualisieren**. Blink kann Drittanbieter-Authentifizierung ablehnen; es gibt im Applet keinen unterstützten Workaround. Deaktivieren stoppt die Abfrage, löscht aber die Sitzung nicht. Zum Entfernen lokal gespeicherter Zugangsdaten Blink deaktivieren, Headless-Monitor stoppen und die Sitzungsdatei löschen; widerrufen Sie die Sitzung bei Bedarf auch im Blink-Konto.

## TP-Link Kasa (optional)

Kasa-Steckdosen, Schalter, Lampen und einzelne Steckdosenleisten-Ausgänge werden über das lokale Netzwerk mit dem optionalen [python-kasa](https://python-kasa.readthedocs.io/) Backend erkannt und gesteuert. Kompatible Tapo-Geräte können ebenfalls gefunden werden. Funktionen hängen von Hardware und Firmware ab; Geräte ohne Energiemessung liefern keine künstlichen Null-Watt-Werte für die Energiebilanz.

Installieren Sie das Backend für denselben Benutzer, der Applet oder Headless-Dienst ausführt (Python 3.11 oder neuer):

```sh
python3 -m venv ~/.local/share/cosmic-smartenergy-monitor/kasa-venv
~/.local/share/cosmic-smartenergy-monitor/kasa-venv/bin/pip install 'python-kasa==0.13.0'
```

Aktivieren Sie Kasa unter **Einstellungen → Verbindung**. Wählen Sie **Einstellungen → Geräte → Erkennen** und die zu überwachenden Geräte aus. Für Headless-Betrieb aktivieren Sie Kasa im üblichen Headless-Konfigurationsbefehl. Die Integration nutzt lokalen Zugriff ohne Anmeldung; Zugangsdaten werden weder benötigt noch gespeichert. Geräte mit Firmware, die authentifizierten lokalen Zugriff verlangt, sind möglicherweise inkompatibel. Starten Sie die Suche erneut, wenn sich IP-Adressen ändern.

Kasa verwendet das vorhandene Geräte-Aktualisierungsintervall und Energie-Ledger. Bei der ersten erfolgreichen Abfrage und danach einmal täglich werden unterstützte Zähler nach ihrer nativen Tageshistorie der letzten sieben Tage gefragt; manuelles Aktualisieren erzwingt einen weiteren Abruf. Der heutige Gesamtwert wird mit jeder Messung aktualisiert. Fehlgeschlagene Historienabfragen werden regelmäßig erneut versucht, ohne die Historie bei jedem Poll anzufragen. Das Prometheus-Quelllabel lautet `kasa`. Einzelne Steckdosen werden statt des Gesamtwerts der Steckdosenleiste verwendet, um Doppelzählung zu vermeiden. Es sind keine zusätzlichen Rust-Abhängigkeiten oder Cloud-Abfragen nötig.

## Generische HTTP(S)-JSON-Geräte

Die generische schreibgeschützte HTTP-Integration kann mehrere Sensoren oder Zähler abfragen, die JSON bereitstellen, beispielsweise ESP32-Geräte. Wählen Sie unter **Einstellungen → Verbindung → Generisches HTTP(S)-JSON-Gerät** für jeden Endpunkt **HTTP-Gerät hinzufügen**.

Konfigurieren Sie für jedes Gerät unabhängig Aktivierung, Namen, HTTP(S)-Endpunkt-URL und JSON-Pointer-Pfade (RFC 6901) für die bereitgestellten Messwerte. Bei einer Antwort wie `{"sensor":{"watts":42.5,"temp":21.8,"rh":48}}` lauten die Pfade für Leistung, Temperatur und Luftfeuchtigkeit beispielsweise `/sensor/watts`, `/sensor/temp` und `/sensor/rh`. Nicht unterstützte Felder bleiben leer. Mit **JSON-Zuordnung testen** innerhalb des jeweiligen Geräteabschnitts können Sie den Endpunkt abrufen und die zugeordneten Werte prüfen. Jedes Gerät erscheint separat in der normalen Geräteliste und kann unabhängig ausgewählt werden.

Unterstützt werden Leistung in W, Temperatur in °C, relative Luftfeuchtigkeit in %, CO₂ in ppm, Luftdruck in hPa, Geräuschpegel in dB und Beleuchtungsstärke in lx. Zugeordnete Leistungswerte fließen in die normalen Leistungs- und Energieberechnungen ein; Umgebungswerte erscheinen zusammen mit den anderen Sensorwerten. Alle Geräte verwenden das normale Aktualisierungsintervall und denselben Überwachungspfad einschließlich Headless-Betrieb und Prometheus.

Anfragen verwenden ausschließlich GET, prüfen TLS-Zertifikate regulär, haben ein Zeitlimit von 10 Sekunden und lehnen Antworten über 256 KiB ab. Authentifizierungs-Header und Schreibzugriffe werden nicht unterstützt. Verwenden Sie vertrauenswürdige lokale Netzwerke und schreibgeschützte Endpunkte. Eine bestehende Einzelgeräte-Konfiguration wird beim ersten Speichern der neuen Geräteliste automatisch in ein Gerät migriert.


## Home Assistant

Die Home-Assistant-Integration liest konfigurierte Entities über den schreibgeschützten REST-Endpunkt `GET /api/states`. Erstellen Sie in Ihrem Home-Assistant-Benutzerprofil einen langlebigen Zugriffstoken und tragen Sie anschließend Instanz-URL, Token und Entity-IDs unter **Einstellungen → Verbindung → Home Assistant** ein. Nur die angegebenen Entity-IDs werden zugeordnet; andere Home-Assistant-Zustände werden ignoriert.

Wählen Sie **Home-Assistant-Gerät hinzufügen** für jedes Gerät, das Sie überwachen möchten. Je Gerät können optional Entities für Leistung, Temperatur, Luftfeuchtigkeit, CO₂, Luftdruck, Geräuschpegel und Beleuchtungsstärke zugeordnet werden. Mit **Home-Assistant-Entities abrufen** wählen Sie sie aus einer Liste. Die Integration verwendet das Attribut `unit_of_measurement` und konvertiert unterstützte Werte in die Einheiten des Applets (unter anderem kW in W, °F in °C, Pa in hPa und K in °C). Nicht verfügbare, unbekannte, nicht numerische Werte oder Werte mit nicht unterstützten Einheiten werden ausgelassen. Zugeordnete Leistungssensoren fließen in die normalen Leistungs- und Energieberechnungen ein; Umgebungswerte erscheinen zusammen mit den anderen Gerätesensoren. Jedes Gerät erscheint einzeln in der Geräteliste und kann einer Gruppe zugewiesen, als Eingangsgerät markiert oder einem übergeordneten Zähler zugeordnet werden. Eine Zuordnung aus einer Version vor 1.15 wird zum ersten Gerät und behält ihren Verlauf.

Home Assistant wird ausschließlich lesend verwendet: Das Applet ruft keine Service- oder Steuerungsendpunkte auf. Die Zustandsliste wird unabhängig von der Anzahl der Geräte einmal pro normaler Geräteaktualisierung abgerufen, mit 10 Sekunden Zeitlimit und einer Antwortbegrenzung von 4 MiB. TLS-Zertifikate werden regulär geprüft und Weiterleitungen deaktiviert, damit der Bearer-Token nicht weitergegeben wird. Verwenden Sie HTTPS in nicht vertrauenswürdigen Netzwerken. Der langlebige Token wird in der nur für den Besitzer lesbaren Einstellungsdatei gespeichert.

Für eine Headless-Installation konfigurieren Sie Home Assistant mit `cosmic-smartenergy-monitor --headless --setup`; der Assistent fragt URL, Token und Entity-IDs ab, ohne den Token im Terminal anzuzeigen. Dieselbe gespeicherte Konfiguration wird von `cosmic-smartenergy-monitor --headless` verwendet, ein Desktop ist nicht erforderlich. Aktivieren Sie im Headless-Assistenten auch den Prometheus-Exporter, um die zwischengespeicherten Home-Assistant-Messwerte bereitzustellen.

## MQTT

Die MQTT-Integration hält ein dauerhaftes, schreibgeschütztes Abonnement zu einem Broker aufrecht. Konfigurieren Sie es unter **Einstellungen → Verbindung → MQTT-Sensorintegration** oder über die reine Terminal-Konfiguration für Headless-Systeme. Verwenden Sie `mqtt://broker:1883` für unverschlüsseltes TCP oder `mqtts://broker:8883` für TLS mit Zertifikatsprüfung. Broker-Zugangsdaten werden in der nur für den Besitzer lesbaren Einstellungsdatei gespeichert. Verwenden Sie `mqtts://`, sobald Zugangsdaten oder Messwerte ein nicht vertrauenswürdiges Netzwerk durchqueren. Bei einfachem `mqtt://` werden Zugangsdaten und Payloads nicht verschlüsselt.

Wählen Sie **MQTT-Gerät hinzufügen** für jedes Gerät, das Sie überwachen möchten, und vergeben Sie einen Namen. Tragen Sie für jede gewünschte Messgröße ein exaktes Topic ein: Leistung (W), Temperatur (°C), Luftfeuchtigkeit (%), CO₂ (ppm), Druck (hPa), Geräuschpegel (dB) und Beleuchtungsstärke (lx). Die Werte müssen numerisch sein und die angegebene Einheit verwenden. Nicht verwendete Topic-Felder bleiben leer. Wildcard-Topicfilter werden nicht unterstützt.

Hängen Sie bei JSON-Nachrichten `#` und einen JSON-Pointer (RFC 6901) an das Topic an. Mehrere Messgrößen können dasselbe Topic verwenden:

| Quelle | Beispiel |
| --- | --- |
| Einfache Zahl | `home/power` |
| Zigbee2MQTT | `zigbee2mqtt/plug#/power` |
| Tasmota-Telemetrie | `tele/plug/SENSOR#/ENERGY/Power` |

Fehlt das zugeordnete Feld in einer JSON-Nachricht, bleibt der vorherige Wert erhalten, bis er veraltet ist.

Der Client fordert MQTT-Abonnements mit QoS 1 an und bestätigt empfangene Nachrichten. MQTT-Nachrichten mit Retain-Flag werden empfohlen, damit der letzte Messwert direkt nach dem Abonnement übermittelt wird.

Jedes Gerät erscheint einzeln in der Geräteliste. Das einzelne Gerät aus einer Version vor 1.15 bleibt samt Verlauf erhalten. Eingehende Nachrichten aktualisieren die zwischengespeicherten Messwerte unmittelbar; Werte, die älter als fünf Minuten sind, gelten als nicht verfügbar. Die dauerhafte Verbindung stellt sich automatisch wieder her und verwendet dieselben Geräte-, Energie- und Prometheus-Datenpfade wie das Desktop-Applet. Der Headless-Prozess veröffentlicht eingehende MQTT-Aktualisierungen ebenfalls direkt an Prometheus, ohne auf das nächste Polling-Intervall zu warten.

Für den Headless-Betrieb starten Sie `cosmic-smartenergy-monitor --headless --setup` und aktivieren MQTT während der Abfrage. Geben Sie Broker-URL, optionale Zugangsdaten und Topic-Zuordnungen ein. Starten Sie den Dienst anschließend mit `cosmic-smartenergy-monitor --headless`; eine grafische Sitzung ist nicht erforderlich.

