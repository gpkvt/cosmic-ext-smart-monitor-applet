# Aktualisierungsintervalle

Konfigurieren Sie die automatische Abfrage unter **Einstellungen → Automatische Aktualisierung**.

Die Schieberegler rasten auf markierten Voreinstellungen ein. Für Feineinstellungen bewegen Sie den Mauszeiger über einen Regler und verwenden die Pfeiltasten: links/unten verringert, rechts/oben erhöht. Aktualisierungsintervalle behalten ihre vollständigen Einstellbereiche. Die folgenden Werte sind Standardwerte für neue Installationen.

| Integration / Messwerte | Standard | Einstellbereich |
|---|---:|---:|
| FRITZ! Smart Home: Leistung, Energiehistorie, Temperatur, Schalter und Thermostate | 60 s | 10 s–30 min |
| Tasmota: Leistung, Energiezähler und Schalterstatus | 60 s | 10 s–30 min |
| FRITZ! WAN-Bandbreite und Verbindungsstatus | 60 s | 10 s–30 min |
| FRITZ! Routermodell, Firmware und erfasste Laufzeit | 60 min | 5 min–24 h |
| Hue: Lampenstatus, Temperatur, Helligkeit, Bewegung und Verbindung | 60 s | 10 s–30 min |
| Blink: zuletzt gemeldeter Kamera-/Türklingelbestand | 15 min | 5 min–24 h |
| Netatmo: Temperatur, Feuchte, CO₂, Geräusch, Druck, Regen und Wind | 5 min | 5 min–24 h |
| OpenWeatherMap: aktuelles Wetter | 10 min | 5 min–24 h |
| Open-Meteo: 7-/14-Tage-Vorhersage (erweitertes Popup) | 60 min | 5 min–24 h |

FRITZ! und Tasmota teilen sich derzeit einen Abfragezyklus. Hue, Blink, Router-Metadaten, Netatmo, aktuelles Wetter und Vorhersage besitzen eigene Intervalle. Router-Metadaten werden im nächsten lokalen Gerätezyklus aktualisiert, sobald der Cache abläuft. Die Laufzeit ist ein erfasster Wert, keine kontinuierliche Schätzung. Vorhersagen sind eine grafische Funktion, kein Headless-Abfrageauftrag.

| Abgeleitete Werte / Wiederholung | Auslöser |
|---|---|
| Gruppen, Innen-/Außenmittelwerte, Solar-/Netzleistung | Zwischengespeicherte Messwerte und relevante Einstellungsänderungen |
| Tagesenergieübersichten | Lokales Intervall, sofern vom sichtbaren Popup benötigt |
| Prometheus | Cache-Snapshots, keine API-Anfragen beim Scrape |
| Inaktive FRITZ!-/Tasmota-Geräte | Lokaler Zyklus auf 60 s begrenzt, solange Geräte fehlen |
| Hue-/Blink-/Netatmo-Fehler | Deren eingestelltes Intervall |
| Fehler beim aktuellen Wetter | 60-s-Wiederholungsplanung, abhängig von API-Aktualisierungssperre |
| Manuelle Geräte-/Wetteraktualisierung | Umgeht normales Abfrageintervall |
| Vorhersage | Bei Bedarf und regelmäßig während der Anzeige |

