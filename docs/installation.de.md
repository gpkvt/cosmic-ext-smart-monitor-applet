# Installation

**Voraussetzungen:** COSMIC Desktop mit Applet-Unterstützung für die grafische Anwendung. Headless-Überwachung benötigt COSMIC nicht. Konfigurieren Sie die verwendeten Integrationen; FRITZ!Box-Zugang ist nur für die FRITZ!Box-Überwachung erforderlich.

## Release-Paket installieren

Neue Releases enthalten ein amd64-Debian-Paket, das auf Ubuntu 24.04 erstellt wurde. Laden Sie die passende `.deb`-Datei und `SHA256SUMS` von [GitHub Releases](https://github.com/gpkvt/cosmic-ext-smart-monitor-applet/releases) herunter. Ältere Releases enthalten möglicherweise nur Quellarchive.

Prüfen und installieren Sie das Paket im Download-Verzeichnis:

```bash
sha256sum -c SHA256SUMS
sudo apt install ./cosmic-smartenergy-monitor_*.deb
```

Lassen Sie nur die gewünschte Paketversion in diesem Verzeichnis liegen. Zum Aktualisieren verwenden Sie dasselbe Verfahren. Das Paket installiert das grafische Applet, nicht den optionalen Headless-Dienst. Wenn Sie zuvor aus dem Quellcode installiert haben, entfernen Sie diese Installation zuerst, damit kein älteres Programm unter /usr/local/bin Vorrang hat. Einstellungen und Verlauf bleiben erhalten. Starten Sie das Applet neu oder melden Sie sich ab und wieder an, falls noch der alte Prozess läuft.

## Aus dem Quellcode bauen

Benötigt werden Rust/Cargo (Rust-Edition 2024), GNU Make und übliche Installationswerkzeuge. Installieren Sie vor dem Build die nativen Entwicklungsabhängigkeiten von libcosmic.

```bash
git clone https://github.com/gpkvt/cosmic-ext-smart-monitor-applet.git
cd cosmic-ext-smart-monitor-applet
make install
```

`make install` aktualisiert den aktuellen Branch per Fast-Forward, erstellt ein Release-Binary, installiert das Programm nach `/usr/local/bin` sowie Desktop-Eintrag und Icon unter `/usr/share` mit `sudo` und lädt anschließend nur das laufende SmartEnergy-Monitor-Applet als normaler Benutzer neu. COSMIC-Panel und Dock bleiben aktiv. Führen Sie `make install` ohne sudo aus; nur die Installation gemeinsamer Dateien benötigt erhöhte Rechte. Für eine Installation ohne Pull verwenden Sie `make install UPDATE=0`. Zum Kompilieren ohne Installation genügt `make build`.

**Nach der Installation:** Öffnen Sie **COSMIC Einstellungen → Desktop → Panel → Panel-Applets konfigurieren** (Bezeichnungen variieren je nach COSMIC-Version) und fügen Sie **COSMIC SmartEnergy Monitor** hinzu. Öffnen Sie die Einstellungen erneut oder melden Sie sich ab und wieder an, falls es nicht sofort erscheint.

## Deinstallation

Bei Paketinstallation: `sudo apt remove cosmic-smartenergy-monitor`. Bei Quellinstallation: Führen Sie im Checkout `make uninstall` aus, um das Applet und einen optionalen Headless-Dienst zu entfernen. Gespeicherte Einstellungen und tägliche Energiedaten bleiben erhalten. Zum Entfernen nur des Dienstes siehe [Headless-Modus](headless.md).
