# Installation

**Requirements:** graphical applet COSMIC Desktop applet support poQ. Headless monitoring COSMIC poQbe'. Dalo'bogh integration yIconfigure; FRITZ!Box monitoringvaD neH FRITZ!Box access poQ.

## Release package yIinstall

New release amd64 Debian package Ubuntu 24.04 Daq build. Matching .deb je SHA256SUMS [GitHub Releases](https://github.com/gpkvt/cosmic-ext-smart-monitor-applet/releases) Daq yIpoll. Older release source archive neH ghajlaH.

Download directory Daq verify je install:

sha256sum -c SHA256SUMS
sudo apt install ./cosmic-smartenergy-monitor_*.deb

Directory Daq intended package version neH yIpol. Upgrade same procedure. Package graphical applet install; optional headless service installbe'. Source install pIq uninstall, /usr/local/bin old executable priority yIprevent. Settings je history retain. Upgrade pIq old process runningchugh applet restart pagh logout/login.

## Source build

Rust/Cargo (Rust 2024 edition), GNU Make, standard install utility poQ. Build pa' libcosmic native development dependency install.

git clone https://github.com/gpkvt/cosmic-ext-smart-monitor-applet.git
cd cosmic-ext-smart-monitor-applet
make install

make install current branch fast-forward, release binary build, executable /usr/local/bin, desktop entry/icon /usr/share Daq sudo lo' install; then normal user SmartEnergy Monitor applet neH reload; COSMIC panel/dock running 'e' pol. sudo Hutlh make install yIrun; shared file install neH elevated privilege poQ. Pullbe'meH make install UPDATE=0. Install Hutlh compile: make build.

**Install pIq:** COSMIC Settings → Desktop → Panel → Configure panel applets Daq COSMIC SmartEnergy Monitor yIchel. Immediately listbe'chugh Settings reopen pagh logout/login.

## Uninstallation

Package install: sudo apt remove cosmic-smartenergy-monitor. Source install: checkout Daq make uninstall; applet je optional headless service remove. Saved settings/daily energy data retain. Service neH remove 'e' [headless mode](headless.tlh.md) yIlegh.
