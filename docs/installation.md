# Installation

**Requirements:** COSMIC Desktop with applet support for the graphical applet. Headless monitoring does not require COSMIC. Configure the integrations you use; FRITZ!Box access is required only for FRITZ!Box monitoring.

## Build from source

[GitHub Releases](https://github.com/gpkvt/cosmic-ext-smart-monitor-applet/releases) publish source releases only.

Requires Rust/Cargo (Rust 2024 edition), GNU Make and standard install utilities. Install the native development dependencies required by libcosmic before building.

```bash
git clone https://github.com/gpkvt/cosmic-ext-smart-monitor-applet.git
cd cosmic-ext-smart-monitor-applet
make install
```

`make install` fast-forwards your current branch, builds a release binary, installs the executable in `/usr/local/bin` and the desktop entry and icon under `/usr/share` using `sudo`, then reloads only the running SmartEnergy Monitor applet as your normal user, leaving the COSMIC panel and dock running. Run `make install` without sudo; only installation of shared files requires elevated privileges. To install without pulling remote changes, use `make install UPDATE=0`. To compile without installing, use `make build`.

**After installing:** open **COSMIC Settings → Desktop → Panel → Configure panel applets** (labels depend on COSMIC version), then add **COSMIC SmartEnergy Monitor**. Reopen COSMIC Settings or log out and back in if it is not listed immediately.

## Uninstallation

Run `make uninstall` from the checkout to remove the applet and any optional headless service. Saved settings and daily energy data are retained. To remove only the service, see [headless mode](headless.md).
