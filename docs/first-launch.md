# First launch

The first-run assistant walks through each available data source. Configure only the integrations you use; every provider step can be skipped and revisited later under **Settings → Connection**.

The assistant covers:

- **FRITZ!Box** — connection credentials, device discovery and device selection.
- **Tasmota** and **Kasa** — local-network discovery, with shared Tasmota credentials where required.
- **Philips Hue** — bridge discovery and pairing.
- **Netatmo** and **Blink** — optional cloud integrations and their credentials.
- **Generic HTTP(S) JSON** — add sensors and map JSON fields to measurements.
- **Home Assistant** — connect and map sensor entities.
- **MQTT** — configure a broker and measurement topics.
- **Weather** — optional location and OpenWeatherMap key.

All choices are saved automatically. You can change them later in **Settings → Connection**.

The panel menu opens on **click**, not hover, and closes when clicked outside or toggled from the panel entry.

See [supported integrations](integrations.md) for connection requirements, [panel and popup](usage.md) for display settings, and [refresh intervals](refresh.md) for automatic polling.
