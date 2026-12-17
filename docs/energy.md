# Energy and groups

Popup scrolling eases between positions on every page, with magnetic snap points at overview sections, room and device cards, weather forecasts, daily-energy graph rows, settings sections, diagnostic headings and graph details. Discrete wheel input briefly holds at crossed or nearby section boundaries; continuous pixel input (including touchpad gestures) is attracted to nearby boundaries during the gesture and on release. Continued scrolling moves past snap points. Scrollbar dragging and nested controls retain native behavior.

## Measurements

Power (W) is instantaneous; energy (Wh) is accumulated over time. Designate production meters as input devices in Settings → Devices. Consumption and solar generation remain separate. Only supported FRITZ!Box and Tasmota meters supply electricity measurements. Hue and Netatmo readings do not contribute to energy totals. Netatmo battery-powered modules show their reported battery percentage when recent data is available. The applet sends a low-battery notification at 10% or less, once per module per running session until its reported charge recovers above 10%. The global notification mute applies. Missing or stale battery values do not trigger alerts.

The live energy-flow diagram animates solar supplied to the home (green), grid import (orange) and surplus exported directly from solar to the grid (purple). Inactive connections are dimmed. The percentages refer to current monitored household demand. Export animation reflects the estimated physical flow regardless of the compensation setting.

## Daily energy graphs

The Daily Energy section displays the last seven calendar days, including today's accumulated values. Expand it to see the table and graph previews for consumption and, when solar is configured, generation, grid import and the IN / OUT 100% stacked area chart. Hover over any graph preview or expanded graph to highlight the selected day and see its date and color-coded series values. Click a preview for a larger graph, daily values and Min, Average, Max and Last statistics. Use the up/down arrows to change the order of the value table, individual graphs and solar heatmap within this section. The table and heatmap occupy their own rows; graphs can also be placed above the table. The order is saved. Missing values are not zero; estimated imports are marked ≈ and lower bounds ≥. The IN / OUT chart shows generation and consumption as shares of their combined daily total, with statistics for the generation share. Missing days and days with two zero totals remain blank. The table retains the generation-to-consumption ratio. Neither measure is the fraction of consumption supplied by solar.

The Energy Flow graph shows daily self-consumed solar energy, grid import and export as stacked bars in Wh. It uses the same reconciled flow estimates as the daily summary and leaves days with unknown splits blank. Hover over a day for all three values; open the graph for per-flow statistics and daily values. The graph is sortable and appears when solar input is configured.

Two compact percentage graphs complement Energy Flow: Self-Consumption is the share of solar generation used at home, and Energy Independence is the share of monitored household consumption supplied by solar. Both use reconciled flow estimates rather than the generation-to-consumption ratio. A zero denominator or unknown flow split leaves a gap. Both have a fixed 0–100% axis, hover values, detailed statistics and saved ordering.

## Solar heatmap · Last 365 days

When a solar input device is configured, Daily Energy displays one compact heatmap for the last 365 days, including today. Weeks run from left to right, with Monday to Sunday from top to bottom. Each day's color indicates its recorded solar energy relative to the highest available daily total in that period. Solid gray indicates recorded zero production; faint gray indicates unavailable data. Hover over any day's tile to see the date and recorded energy in Wh, or a no-data indication. Numeric values are otherwise hidden. Today's color reflects the accumulated total so far, not a forecast.

The heatmap uses retained daily energy records, including native counters where available, and respects current input device roles and parent/child relationships. Daily totals for configured solar input meters are always retained for at least 365 days, regardless of the Daily Energy Retention setting. Other meters and grid-flow records follow the configured retention period. Older deleted measurements cannot be recovered unless the integration provides them.

## Groups / Rooms

Create named groups in Settings → Groups / Rooms and assign devices. The popup shows summed available power and average environmental measurements. Expand a group to view its members. A `~` marks a potentially incomplete power total. Groups do not change the global energy calculations.

Groups containing Hue lights have a compact lightbulb button in a shared column immediately after the room name, whether expanded or collapsed. A lit bulb means at least one reachable light is on. Click it briefly to cycle through saved Hue scenes that target exactly the room's assigned lights, or hold for at least 600 ms and release to turn the reachable lights off. A crossed-out bulb turns them on. Scenes are ordered by name; if no matching scene exists, a short click leaves the lights unchanged and reports the reason in Hue diagnostics. Unavailable lights and other device types are not switched. The same control is available for the Unassigned group. Individual light controls remain in Devices.

Expand a room to see its available seven-day consumption and solar generation graphs below its members. Click a preview for a detailed view. Where both graphs are available, use the arrows to reorder them independently for each room or group. Historical energy uses current group assignments and meter relationships; unavailable metrics are omitted. Environmental readings are live values, not historical graphs.

## Device relationships

Under **Settings → Device relationships**, assign an upstream power meter to each child meter. The child's gross measurement is subtracted from the parent's attributed consumption; nested meters are handled without double counting. Only meters with the same input/output role can be linked. Raw measurements and history are preserved. Daily totals use the current relationships; previously recorded grid-flow and range data are only reused for matching relationships. Prometheus retains raw device power and exposes `fritz_monitor_device_attributed_power_watts` separately.
