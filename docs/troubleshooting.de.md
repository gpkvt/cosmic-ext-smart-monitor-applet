# Fehlerbehebung

| Symptom | Erste Prüfung |
| --- | --- |
| Applet fehlt in den Panel-Einstellungen | Prüfen Sie, ob der Desktop-Eintrag unter `/usr/share/applications` liegt; öffnen Sie COSMIC Einstellungen erneut oder melden Sie sich ab und wieder an |
| Applet verschwindet nach dem Laden | Installieren Sie **Programm und Desktop-Eintrag** erneut; ein alter `X-CosmicHoverPopup`-Eintrag kann unerwartete synthetische Hover-Klicks auslösen |
| FRITZ!Box-Verbindungsfehler | URL, autorisiertes Smart-Home-Konto, Zertifikats-Hostname und konfigurierte CA prüfen |
| Tasmota-Geräte fehlen | Öffnen Sie Einstellungen → Diagnose → Tasmota → Tasmota-Geräte finden. Das aktiviert die Subnetzsuche, aktualisiert gespeicherte Adressen und lädt Messwerte neu, ohne Geräteauswahl zu ändern. Bei aktivierter Suche werden überwachte Geräte beim Start und ungefähr alle 15 Minuten während regulärer Aktualisierungen neu erkannt; fehlende Geräte lösen schnellere Wiederherstellungsversuche aus. Die Suche umfasst das private /24-Netz der konfigurierten FRITZ!Box-Adresse. Das Applet prüft die Hardware-MAC-Adresse bei jeder Messung und vor Strombefehlen, damit eine wiederverwendete IP nicht als anderes gespeichertes Gerät akzeptiert wird. Bestätigte Adressänderungen aktualisieren den Cache ohne Änderung von Auswahl oder Historie. Geräte müssen eine gültige MAC-Adresse im Tasmota-Status melden. |
| Watt- oder Temperaturwert fehlt | Prüfen Sie, ob das Gerät diese Messung tatsächlich bereitstellt; fehlend bedeutet nicht null |
| Hue Bridge nicht gefunden | Per mDNS erneut suchen oder private IP eingeben; beim Pairing die Link-Taste der Bridge drücken |
| Netatmo-Messwerte fehlen | Internetverbindung und OAuth-Berechtigung `read_station` prüfen |
| Wetter nicht verfügbar | OpenWeatherMap-API-Schlüssel und Standort prüfen; grundlegende Stromüberwachung bleibt unabhängig |

## Grafikdarstellung

Das grafische Applet aktiviert libcosmics GPU-beschleunigten Renderer neben dem Software-Renderer. Iced versucht normalerweise zuerst das GPU-Backend und wechselt bei Initialisierungsfehlern auf Software-Rendering. Das vermeidet CPU-Rasterung großer scrollbarer Popup-Flächen auf unterstützten Grafiktreibern. Wenn die Grafikinitialisierung Probleme verursacht, setzen Sie vor dem Start des Applet-Prozesses die Umgebungsvariable `ICED_BACKEND=tiny-skia`, um Software-Rendering zu wählen. Headless-Überwachung initialisiert keinen grafischen Renderer.

Journal-Diagnosen sind standardmäßig deaktiviert. Zur Fehlersuche verwenden Sie den Diagnosebericht in den Einstellungen oder starten Sie das Programm mit `--debug` (auch mit `--headless` möglich). Stoppen Sie die bestehende Instanz vor einem Debug-Start. Journal-Ausgaben ansehen:

```bash
journalctl -b -t cosmic-smartenergy-monitor -p debug -n 120 --no-pager
pgrep -af 'cosmic-smartenergy-monitor|cosmic-panel'
```

Ein veralteter lokaler Desktop-Eintrag kann eine neuere Systeminstallation überschreiben. Installieren Sie den aktuellen Desktop-Eintrag zusammen mit dem Programm erneut.

Updates und Hilfe: [Release Notes](https://github.com/gpkvt/cosmic-ext-smart-monitor-applet/blob/main/CHANGELOG.md) und [Issue melden](https://github.com/gpkvt/cosmic-ext-smart-monitor-applet/issues). Geben Sie relevante Versionen und geschwärzte Diagnosen an.
