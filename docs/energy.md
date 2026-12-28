# Energy and groups

Popup scrolling remains smooth and continuous, without section snap points.

## Measurements

Power (W) is instantaneous; energy (Wh) is accumulated over time. Designate production meters as input devices in Settings → Devices. Consumption and solar generation remain separate. Supported FRITZ!Box, Tasmota and Kasa meters supply electricity measurements. Hue and Netatmo readings do not contribute to energy totals. Expanded rooms and groups include a sortable rolling temperature graph when recorded readings are available. Choose 24h (default) or 72h in the graph detail header; the selected range also applies to the previews during the current applet session. Up to 72 hours of samples are retained, and older unavailable data remains blank. Each five-minute interval averages one observation per reporting sensor using the current room assignments. Missing intervals are gaps. History is collected during existing provider refreshes, survives applet restarts, and is retained independently of daily energy settings. Click the preview for a larger interactive chart with minimum, average, maximum and last interval values. Netatmo battery-powered modules show their reported battery percentage when recent data is available. The applet sends a low-battery notification at 10% or less, once per module per running session until its reported charge recovers above 10%. The global notification mute applies. Missing or stale battery values do not trigger alerts.

The live energy-flow diagram animates solar supplied to the home (green), grid import (orange) and surplus exported directly from solar to the grid (purple). Inactive connections are dimmed. The percentages refer to current monitored household demand. Export animation reflects the estimated physical flow regardless of the compensation setting.

<figure class="app-screenshot app-screenshot--crop app-screenshot--energy-flow" markdown>

[![Current power summary with live solar, home and grid flow](assets/screenshots/current-energy-flow.png)](assets/screenshots/current-energy-flow.png)

<figcaption>The current-power section combines the live flow diagram, today's and previous days' energy totals, and configurable energy graphs.</figcaption>
</figure>

## Daily energy graphs

The Daily Energy section displays the last seven calendar days, including today's accumulated values. Expand it to see the table and graph previews for consumption and, when solar is configured, generation, grid import and the IN / OUT 100% stacked area chart. Hover over any graph preview or expanded graph to highlight the selected day and see its date and color-coded series values. Click a preview for a larger graph, daily values and Min, Average, Max and Last statistics. Use the up/down arrows to change the order of the value table, individual graphs and solar heatmap within this section. Hold either graph arrow for at least 600 ms to switch between half-width and full-width previews, without changing their order. The table and yearly heatmap always occupy their own rows; graphs can also be placed above the table. Order and width preferences are saved. Missing values are not zero; estimated imports are marked ≈ and lower bounds ≥. The IN / OUT chart shows generation and consumption as shares of their combined daily total, with statistics for the generation share. Missing days and days with two zero totals remain blank. The table retains the generation-to-consumption ratio. Neither measure is the fraction of consumption supplied by solar.

The Energy Flow graph shows daily self-consumed solar energy, grid import and export as stacked bars in Wh. It uses the same reconciled flow estimates as the daily summary and leaves days with unknown splits blank. Hover over a day for all three values; open the graph for per-flow statistics and daily values. The graph is sortable and appears when solar input is configured.

Two compact percentage graphs complement Energy Flow: Self-Consumption is the share of solar generation used at home, and Energy Independence is the share of monitored household consumption supplied by solar. Both use reconciled flow estimates rather than the generation-to-consumption ratio. A zero denominator or unknown flow split leaves a gap. Both have a fixed 0–100% axis, hover values, detailed statistics and saved ordering.

<figure class="app-screenshot app-screenshot--crop app-screenshot--daily-energy" markdown>

[![Daily energy dashboard with solar heatmap and multiple energy graphs](assets/screenshots/daily-energy-history.png)](assets/screenshots/daily-energy-history.png)

<figcaption>The daily energy section combines the solar production calendar with energy-flow, solar input, home use, grid import, self-consumption and energy-independence graphs.</figcaption>
</figure>

## Solar heatmap · Last 365 days

When a solar input device is configured, Daily Energy displays one compact heatmap for the last 365 days, including today. Weeks run from left to right, with Monday to Sunday from top to bottom. Each day's color indicates its recorded solar energy relative to the highest available daily total in that period. Solid gray indicates recorded zero production; faint gray indicates unavailable data. Hover over any day's tile to see the date and recorded energy in Wh, or a no-data indication. Numeric values are otherwise hidden. Today's color reflects the accumulated total so far, not a forecast.

The heatmap uses retained daily energy records, including native counters where available, and respects current input device roles and parent/child relationships. Daily totals for configured solar input meters are always retained for at least 365 days, regardless of the Daily Energy Retention setting. Other meters and grid-flow records follow the configured retention period. Older deleted measurements cannot be recovered unless the integration provides them.

## Groups / Rooms

Create named groups in Settings → Groups / Rooms and assign devices. The popup shows summed available power and average environmental measurements. Expand a group to view its members. A `~` marks a potentially incomplete power total. Groups do not change the global energy calculations.

Groups containing Hue lights have a compact lightbulb button in a shared column immediately after the room name, whether expanded or collapsed. A lit bulb means at least one reachable light is on. Click it briefly to cycle through saved Hue scenes that target exactly the room's assigned lights, or hold for at least 600 ms and release to turn the reachable lights off. A crossed-out bulb turns them on. Scenes are ordered by name; if no matching scene exists, a short click leaves the lights unchanged and reports the reason in Hue diagnostics. Unavailable lights and other device types are not switched. The same control is available for the Unassigned group. Individual light controls remain in Devices.

Expand a room to see its available seven-day consumption and solar generation graphs below its members. Click a preview for a detailed view. Use the arrows to reorder available graphs and hold either arrow to switch their width independently for each room or group. Historical energy uses current group assignments and meter relationships; unavailable metrics are omitted. Temperature history is shown when available; other environmental readings are live values.

<figure class="app-screenshot app-screenshot--crop app-screenshot--rooms" markdown>

[![Room and group overview with environmental measurements](assets/screenshots/room-monitoring.png)](assets/screenshots/room-monitoring.png)

<figcaption>Room rows summarize available power, temperature, humidity, CO₂, illuminance and noise measurements.</figcaption>
</figure>

## Configurable device graphs

Use the + button beside a device header to add a graph. Choose a reported value and a line, bar, area, gauge or single-number visualization. Open any custom graph preview to edit its values, visualization and range, save changes, or delete the graph without deleting its measurement history. The arrows reorder previews; hold either arrow for at least 600 ms to switch between half and full width. Graph settings are saved per device.

Compatible measurements with the same unit can be displayed together. Bar and area charts can stack the positive and negative magnitudes of measured power; unrelated measurements are not added together. Gauges use a scale derived from available values, and gauges and single-number cards show the latest available reading. Power charts display the raw meter reading rather than attributed consumption after child-meter subtraction. Daily energy uses the existing seven-day meter ledger and marks estimated data with ≈.

<figure class="app-screenshot" markdown>

[![Expanded energy graph with statistics and graph configuration](assets/screenshots/graph-details.png)](assets/screenshots/graph-details.png)

<figcaption>Expanded graph details show the time series, per-series minimum, average, maximum and last values, plus graph type and measurement selection.</figcaption>
</figure>

The graphical applet retains one available observation per five-minute interval for 72 hours using existing provider refreshes. Select 24h or 72h for time-series graphs. Missing samples remain gaps; older measurements cannot be reconstructed. Existing temperature and daily energy history can be reused immediately. The other histories start accumulating after the update. Built-in aggregate graphs remain separate from the configurable device graphs.

## Device relationships

Under **Settings → Device relationships**, assign an upstream power meter to each child meter. The child's gross measurement is subtracted from the parent's attributed consumption; nested meters are handled without double counting. Only meters with the same input/output role can be linked. Raw measurements and history are preserved. Daily totals use the current relationships; previously recorded grid-flow and range data are only reused for matching relationships. Prometheus retains raw device power and exposes `fritz_monitor_device_attributed_power_watts` separately.
