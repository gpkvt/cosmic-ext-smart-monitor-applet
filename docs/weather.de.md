# Wetter und Sensoren

## Außenluftbelastung

Der Wetterbereich zeigt, sofern der konfigurierte Standort dies unterstützt, auch Luftqualitätsdaten von OpenWeatherMap: AQI auf der OpenWeatherMap-Skala von 1–5 sowie PM2.5, PM10, NO₂ und O₃ in µg/m³. Das sind standortbasierte Schätzungen der Luftbelastung, **keine Messungen von Netatmo-Hardware und keine CO₂-Konzentrationen in ppm**. Die Netatmo-App bezieht ihren Außen-AQI von einem separaten Drittanbieter; diese Daten sind nicht über die Stationssensor-API `read_station` verfügbar. Ist der Luftbelastungsdienst nicht erreichbar, funktioniert das normale Wetter weiterhin.

## Zusätzliche Netatmo-Messwerte

Aktivieren Sie unter **Einstellungen → Wetter** die Option **Zusätzliche Netatmo-Wetterwerte anzeigen**, um CO₂-basierte Luftqualität (Gut / Mittel / Erhöht / Sehr hoch, mit gemessenen ppm), Geräuschpegel (dB) und Regenmenge (mm) in den Wetterdetails anzuzeigen. Jeder Wert wird mit dem zugehörigen Netatmo-Modul gekennzeichnet. Standardmäßig ist dies deaktiviert; nur sichtbare, erreichbare Module werden berücksichtigt. Feuchte, Wind und Druck werden nicht doppelt von OpenWeatherMap übernommen.

## Quelle der Außentemperatur

Aktivieren Sie unter **Einstellungen → Geräte** die Option **Außentemperaturquelle** für ein Netatmo-Außenmodul (NAModule1) oder ein unterstütztes FRITZ!Box-Temperaturgerät. Nur eine Quelle kann aktiv sein. Der ausgewählte Live-Wert ersetzt die OpenWeatherMap-Temperatur in der Wetterüberschrift. Wird die Quelle nicht verfügbar, wird stattdessen der OpenWeatherMap-Wert verwendet.
