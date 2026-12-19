# COSMIC SmartEnergy Monitor

An independent, native [COSMIC](https://system76.com/cosmic) panel applet for monitoring energy and environmental readings, controlling supported smart home devices and viewing daily energy graphs.

Supports FRITZ!Box Smart Home, Tasmota, TP-Link Kasa, Philips Hue, Blink, Netatmo and OpenWeatherMap, with optional headless monitoring and Prometheus export.

## Install

Download an amd64 Debian package when available from [GitHub Releases](https://github.com/gpkvt/cosmic-ext-smart-monitor-applet/releases), or build from source as described below. See the [installation guide](docs/installation.md) for package installation and upgrades.

Requires Rust/Cargo (Rust 2024 edition), GNU Make, libcosmic's native development dependencies and COSMIC Desktop for the graphical applet.

```bash
git clone https://github.com/gpkvt/cosmic-ext-smart-monitor-applet.git
cd cosmic-ext-smart-monitor-applet
make install
```

Add **COSMIC SmartEnergy Monitor** in COSMIC Settings → Desktop → Panel → Configure panel applets. See the [installation guide](docs/installation.md) and [first launch](docs/first-launch.md) for details.

## Documentation

Read the [online handbook](https://gpkvt.github.io/cosmic-ext-smart-monitor-applet/) or build it locally.

### Offline documentation

The full [user handbook](docs/index.md) is maintained in `docs/` as a MkDocs project. You can read its Markdown files directly or build a local HTML handbook with navigation and search.

Install the optional documentation dependencies once (requires Python 3, venv and pip):

```bash
python3 -m venv .venv-docs
source .venv-docs/bin/activate
python -m pip install -r requirements-docs.txt
```

Build and open the handbook:

```bash
make docs
xdg-open site/index.html
```

For full-text search, serve the built handbook locally:

```bash
make docs-serve
```

Open [http://127.0.0.1:8000](http://127.0.0.1:8000). Stop the local server with Ctrl+C. Both the HTML handbook and local server work without Internet access after the dependencies are installed; external reference links still require Internet. Browsers may restrict search when opening HTML directly from disk. MkDocs is not required for applet installation or operation.

## Project information

[Release notes](CHANGELOG.md) · [Security policy](SECURITY.md) · [AI usage](AI_USAGE.md) · [Report an issue](https://github.com/gpkvt/cosmic-ext-smart-monitor-applet/issues)

Licensed under the [MIT License](LICENSE). This independent community project is not affiliated with or endorsed by the manufacturers of the supported devices.
