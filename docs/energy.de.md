# Energie und Gruppen

## Messwerte

Leistung (W) ist der momentane Wert; Energie (Wh) wird über die Zeit aufsummiert. Legen Sie Produktionszähler unter Einstellungen → Geräte als Eingabegeräte fest. Verbrauch und Solarerzeugung bleiben getrennt. Unterstützte FRITZ!Box-, Tasmota- und Kasa-Zähler liefern Strommesswerte. Hue- und Netatmo-Werte fließen nicht in Energiebilanzen ein. Ausgeklappte Räume und Gruppen zeigen bei verfügbaren Messungen ein sortierbares Temperaturdiagramm. Wählen Sie in der Diagramm-Detailansicht 24 h (Standard) oder 72 h; die Auswahl gilt während der aktuellen Applet-Sitzung auch für Vorschauen. Bis zu 72 Stunden Messwerte bleiben gespeichert; ältere nicht verfügbare Daten werden als Lücken angezeigt. Jedes Fünf-Minuten-Intervall mittelt eine Beobachtung je meldendem Sensor anhand der aktuellen Raumzuordnung. Fehlende Intervalle bleiben Lücken. Die Historie wird bei bestehenden Provider-Aktualisierungen gesammelt, über Applet-Neustarts hinweg erhalten und unabhängig von den täglichen Energieeinstellungen gespeichert. Klicken Sie auf die Vorschau, um ein größeres interaktives Diagramm mit Minimum, Mittelwert, Maximum und letztem Intervall zu öffnen. Batteriebetriebene Netatmo-Module zeigen bei aktuellen Daten ihren gemeldeten Batterieprozentsatz. Bei 10 % oder weniger wird einmal pro Modul und laufender Sitzung eine Warnung ausgelöst, bis der gemeldete Ladezustand wieder über 10 % liegt. Die globale Benachrichtigungsstummschaltung gilt auch hierfür. Fehlende oder veraltete Batteriewerte lösen keine Warnung aus.

Das Live-Energieflussdiagramm animiert Solarenergie für den Haushalt (grün), Netzbezug (orange) und überschüssige direkte Netzeinspeisung aus Solar (violett). Inaktive Verbindungen sind abgedunkelt. Prozentwerte beziehen sich auf den aktuell überwachten Haushaltsbedarf. Einspeiseanimation zeigt den geschätzten physikalischen Fluss unabhängig von der Vergütungseinstellung.

<figure class="app-screenshot app-screenshot--crop app-screenshot--energy-flow" markdown>

[![Aktuelle Leistungsübersicht mit Live-Fluss von Solar, Haushalt und Netz](assets/screenshots/current-energy-flow.png)](assets/screenshots/current-energy-flow.png)

<figcaption>Der Bereich Aktuelle Leistung kombiniert den Live-Energiefluss, heutige und vergangene Energiewerte sowie konfigurierbare Energiediagramme.</figcaption>
</figure>

## Tagesenergie-Diagramme

Der Bereich Tagesenergie zeigt die letzten sieben Kalendertage einschließlich der heutigen aufsummierten Werte. Klappen Sie ihn auf, um Tabelle und Diagrammvorschauen für Verbrauch und – bei konfigurierter Solarquelle – Erzeugung, Netzbezug und das gestapelte IN-/OUT-Flächendiagramm zu sehen. Beim Überfahren einer Vorschau oder eines erweiterten Diagramms wird der gewählte Tag mit Datum und farblich markierten Reihenwerten hervorgehoben. Klicken Sie auf eine Vorschau für ein größeres Diagramm, Tageswerte und Statistiken zu Minimum, Mittelwert, Maximum und letztem Wert. Mit den Pfeilen ändern Sie die Reihenfolge der Wertetabelle, einzelnen Diagramme und Solar-Heatmap. Halten Sie einen Diagrammpfeil mindestens 600 ms gedrückt, um zwischen halber und voller Vorschau-Breite zu wechseln, ohne die Reihenfolge zu ändern. Tabelle und Jahres-Heatmap belegen stets eigene Zeilen; Diagramme können auch über der Tabelle stehen. Reihenfolge und Breite werden gespeichert. Fehlende Werte sind nicht null; geschätzter Netzbezug ist mit ≈ und Untergrenzen mit ≥ markiert. Das IN-/OUT-Diagramm zeigt Erzeugung und Verbrauch als Anteile ihrer gemeinsamen Tagesgesamtsumme mit Statistik des Erzeugungsanteils. Fehlende Tage und Tage mit zwei Nullwerten bleiben leer. Die Tabelle behält das Verhältnis Erzeugung zu Verbrauch. Keine der Kennzahlen beschreibt den Anteil des Verbrauchs, der durch Solar gedeckt wird.

Das Energieflussdiagramm zeigt täglich selbst genutzte Solarenergie, Netzbezug und Einspeisung als gestapelte Balken in Wh. Es verwendet dieselben abgeglichenen Flussschätzungen wie die Tagesübersicht und lässt Tage mit unbekannter Aufteilung leer. Beim Überfahren werden alle drei Werte angezeigt; die Detailansicht enthält Flussstatistiken und Tageswerte. Das Diagramm ist sortierbar und erscheint bei konfigurierter Solarquelle.

Zwei kompakte Prozentdiagramme ergänzen den Energiefluss: Eigenverbrauch ist der Anteil der Solarerzeugung, der zuhause genutzt wird; Energieautarkie ist der Anteil des überwachten Haushaltsverbrauchs, der durch Solar gedeckt wird. Beide verwenden abgeglichene Flussschätzungen statt des Erzeugungs-/Verbrauchsverhältnisses. Bei null Nenner oder unbekannter Aufteilung bleibt eine Lücke. Beide haben eine feste 0–100-%-Achse, Hover-Werte, Detailstatistiken und gespeicherte Sortierung.

<figure class="app-screenshot app-screenshot--crop app-screenshot--daily-energy" markdown>

[![Tagesenergie-Dashboard mit Solar-Heatmap und mehreren Energiediagrammen](assets/screenshots/daily-energy-history.png)](assets/screenshots/daily-energy-history.png)

<figcaption>Der Tagesenergiebereich kombiniert den Solarproduktionskalender mit Diagrammen für Energiefluss, Solareingang, Haushaltsverbrauch, Netzbezug, Eigenverbrauch und Energieautarkie.</figcaption>
</figure>

## Solar-Heatmap · letzte 365 Tage

Bei konfiguriertem Solar-Eingabegerät zeigt Tagesenergie eine kompakte Heatmap der letzten 365 Tage einschließlich heute. Wochen laufen von links nach rechts, Montag bis Sonntag von oben nach unten. Die Tagesfarbe zeigt die erfasste Solarenergie relativ zum höchsten verfügbaren Tageswert dieses Zeitraums. Vollgrau bedeutet erfasste Nullproduktion; blassgrau bedeutet fehlende Daten. Beim Überfahren wird Datum und erfasste Energie in Wh oder ein Hinweis auf fehlende Daten angezeigt. Zahlenwerte sind sonst ausgeblendet. Die heutige Farbe zeigt den bisherigen Tageswert, keine Prognose.

Die Heatmap verwendet gespeicherte Tagesenergiedaten einschließlich nativer Zähler und berücksichtigt aktuelle Eingabegeräterollen sowie Eltern-/Kind-Beziehungen. Tageswerte konfigurierter Solar-Eingabezähler werden unabhängig von der Einstellung zur Tagesenergie-Aufbewahrung mindestens 365 Tage gespeichert. Andere Zähler und Netzflussdaten folgen der konfigurierten Aufbewahrungsdauer. Ältere gelöschte Messungen können nur wiederhergestellt werden, wenn die Integration sie bereitstellt.

## Gruppen / Räume

Erstellen Sie unter Einstellungen → Gruppen / Räume benannte Gruppen und weisen Sie Geräte zu. Das Popup zeigt verfügbare summierte Leistung und gemittelte Umgebungswerte. Klappen Sie eine Gruppe auf, um ihre Mitglieder zu sehen. Ein `~` kennzeichnet möglicherweise unvollständige Leistungswerte. Gruppen verändern die globalen Energieberechnungen nicht.

Gruppen mit Hue-Lampen besitzen eine kompakte Lampen-Schaltfläche in einer gemeinsamen Spalte direkt nach dem Raumnamen, im ein- und ausgeklappten Zustand. Eine leuchtende Lampe bedeutet, dass mindestens eine erreichbare Lampe eingeschaltet ist. Kurzes Klicken wechselt durch gespeicherte Hue-Szenen, die genau die zugeordneten Lampen des Raums enthalten; mindestens 600 ms halten und loslassen schaltet erreichbare Lampen aus. Eine durchgestrichene Lampe schaltet sie ein. Szenen sind alphabetisch sortiert; ohne passende Szene bleiben Lampen bei kurzem Klick unverändert und der Grund erscheint in Hue-Diagnosen. Nicht erreichbare Lampen und andere Gerätetypen werden nicht geschaltet. Die Steuerung gibt es auch für die Gruppe „Nicht zugeordnet“. Einzelne Lampen bleiben unter Geräte steuerbar.

Klappen Sie einen Raum auf, um verfügbare Sieben-Tage-Verbrauchs- und Solarerzeugungsdiagramme unter seinen Mitgliedern zu sehen. Klicken Sie auf eine Vorschau für Details. Mit Pfeilen ordnen Sie verfügbare Diagramme; halten Sie einen Pfeil, um die Breite unabhängig je Raum oder Gruppe umzuschalten. Historische Energie verwendet aktuelle Gruppenzuordnungen und Zählerbeziehungen; nicht verfügbare Kennzahlen werden ausgelassen. Temperaturhistorie wird angezeigt, wenn vorhanden; andere Umweltwerte sind Live-Werte.

<figure class="app-screenshot app-screenshot--crop app-screenshot--rooms" markdown>

[![Raum- und Gruppenübersicht mit Umgebungswerten](assets/screenshots/room-monitoring.png)](assets/screenshots/room-monitoring.png)

<figcaption>Raumzeilen fassen verfügbare Leistung sowie Temperatur, Luftfeuchtigkeit, CO₂, Beleuchtungsstärke und Geräuschpegel zusammen.</figcaption>
</figure>

## Konfigurierbare Geräte-Diagramme

Mit der + Schaltfläche neben einer Geräteüberschrift fügen Sie ein Diagramm hinzu. Wählen Sie einen gemeldeten Wert und eine Darstellung als Linie, Balken, Fläche, Anzeigeinstrument oder Einzelwert. Öffnen Sie eine Vorschau, um Werte, Darstellung und Zeitraum zu bearbeiten, Änderungen zu speichern oder das Diagramm zu löschen, ohne den Messverlauf zu löschen. Pfeile ordnen Vorschauen; halten Sie einen Pfeil mindestens 600 ms, um zwischen halber und voller Breite zu wechseln. Einstellungen werden pro Gerät gespeichert.

Kompatible Messwerte mit derselben Einheit können gemeinsam angezeigt werden. Balken- und Flächendiagramme können positive und negative gemessene Leistung stapeln; nicht zusammengehörige Messungen werden nicht addiert. Anzeigeinstrumente verwenden eine Skala aus verfügbaren Werten; Anzeigeinstrumente und Einzelwertkarten zeigen den letzten verfügbaren Messwert. Leistungsdiagramme zeigen den Rohzählerwert statt des nach Kindzähler-Abzug zugeordneten Verbrauchs. Tagesenergie verwendet das vorhandene Sieben-Tage-Zähler-Ledger und kennzeichnet geschätzte Daten mit ≈.

<figure class="app-screenshot" markdown>

[![Erweitertes Energiediagramm mit Statistiken und Konfiguration](assets/screenshots/graph-details.png)](assets/screenshots/graph-details.png)

<figcaption>Die Detailansicht zeigt Zeitreihe, Minimum, Mittelwert, Maximum und letzten Wert je Messreihe sowie Diagrammtyp und Messwertauswahl.</figcaption>
</figure>

Das grafische Applet speichert eine verfügbare Beobachtung je Fünf-Minuten-Intervall für 72 Stunden anhand vorhandener Provider-Aktualisierungen. Wählen Sie für Zeitreihen 24 h oder 72 h. Fehlende Samples bleiben Lücken; ältere Messungen lassen sich nicht rekonstruieren. Vorhandene Temperatur- und Tagesenergiehistorie kann sofort genutzt werden. Andere Historien beginnen nach dem Update mit dem Sammeln. Eingebaute aggregierte Diagramme bleiben getrennt von konfigurierbaren Geräte-Diagrammen.

## Gerätebeziehungen

Unter **Einstellungen → Gerätebeziehungen** weisen Sie jedem untergeordneten Zähler einen übergeordneten Leistungszähler zu. Der Bruttowert des Kindes wird vom zugeordneten Verbrauch des Elternzählers abgezogen; verschachtelte Zähler werden ohne doppelte Zählung behandelt. Nur Zähler mit derselben Eingangs-/Ausgangsrolle können verknüpft werden. Rohmessungen und Historie bleiben erhalten. Tageswerte verwenden aktuelle Beziehungen; zuvor erfasste Netzfluss- und Bereichsdaten werden nur bei passenden Beziehungen wiederverwendet. Prometheus behält rohe Geräteleistung und stellt `fritz_monitor_device_attributed_power_watts` separat bereit.
