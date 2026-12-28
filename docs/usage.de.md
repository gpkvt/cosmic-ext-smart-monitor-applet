# Panel und Popup

Das Panel-Popup öffnet sich per Klick und schließt bei Klick außerhalb oder erneutem Klick auf den Panel-Eintrag. Konfigurieren Sie sichtbare Messwerte und Popup-Bereiche in den Einstellungen. Klappen Sie einzelne Bereiche oder Geräte auf, um Details zu sehen.

## Tagesübersicht

Das Kopiersymbol in der Werkzeugleiste kopiert eine kurze Tagesübersicht. Ein Häkchen bestätigt die erfolgreiche Prüfung der Zwischenablage; eine Warnung zeigt einen Fehler an. Unter Wayland bietet das optionale Paket `wl-clipboard` eine Alternative, falls die native Zwischenablage nicht aktualisiert werden kann. Das Applet ändert keine Berechtigungen des Compositors für die Zwischenablage.

## Sensorwerte im Panel

Aktivieren Sie unter **Einstellungen → Panel** die Option **Luftfeuchtigkeit**, um Innen- und Außenwerte anzuzeigen. Die Werte stammen von sichtbaren, erreichbaren Feuchtesensoren entsprechend ihrer gespeicherten Innen-/Außenzuordnung. Temperatur und Luftfeuchtigkeit besitzen jeweils eine eigene Option **Sensorwerte mitteln**. Bei deaktivierter Mittelung wählen Sie einen einzelnen Sensor; bei aktivierter Mittelung wird der Mittelwert aller geeigneten Sensoren angezeigt. Aktivieren Sie **Außengeräte ausschließen**, um für beide Messgrößen getrennte Innen- und Außenmittelwerte zu sehen. Beide Werte verwenden dasselbe ein- oder zweizeilige Layout. Wetter bleibt im Popup verfügbar. Fehlende Werte werden ausgeblendet.

## Benachrichtigungen

Unter **Einstellungen → Benachrichtigungen** können alle Desktop-Warnungen stummgeschaltet werden. Temperatur- und CO₂-Warnungen werden beim Überschreiten eines Grenzwerts ausgelöst, mit 15 Minuten Sperrzeit pro Gerät und Warnungstyp.

Unter **Einstellungen → Geräte** bietet ein Netatmo-Modul mit CO₂-Messung einen Schalter und einstellbaren oberen Grenzwert (600–5.000 ppm; Standard 1.200 ppm). Warnungen sind standardmäßig deaktiviert, werden nur ausgelöst, wenn ein gültiger Messwert von sicher auf über dem Grenzwert wechselt, und werden nach Rückkehr in den sicheren Bereich erneut aktiviert. Fehlende oder veraltete Werte lösen keine Warnung aus. Änderungen des Grenzwerts setzen die Alarmbasis zurück.
