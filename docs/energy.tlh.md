# Energy je groups

Popup scrolling smooth continuous 'oH; section snap point Hutlh.

## Measurements

<figure class="app-screenshot app-screenshot--crop app-screenshot--energy-flow" markdown>

[![Current power summary with live solar, home, je grid flow](assets/screenshots/current-energy-flow.png)](assets/screenshots/current-energy-flow.png)

<figcaption>Current Power: live energy flow, today's je previous energy value, configurable energy graph.</figcaption>
</figure>

<figure class="app-screenshot app-screenshot--crop app-screenshot--daily-energy" markdown>

[![Daily energy dashboard with solar heatmap je energy graphs](assets/screenshots/daily-energy-history.png)](assets/screenshots/daily-energy-history.png)

<figcaption>Daily Energy: solar calendar, energy flow, solar input, home consumption, grid import, self-consumption, je energy independence.</figcaption>
</figure>

<figure class="app-screenshot app-screenshot--crop app-screenshot--rooms" markdown>

[![Room je group overview with environmental measurements](assets/screenshots/room-monitoring.png)](assets/screenshots/room-monitoring.png)

<figcaption>Room row: available power, temperature, humidity, CO₂, illuminance, je noise.</figcaption>
</figure>

<figure class="app-screenshot" markdown>

[![Detailed energy graph with statistics je configuration](assets/screenshots/graph-details.png)](assets/screenshots/graph-details.png)

<figcaption>Graph detail: time series, minimum, average, maximum, last value, graph type, je measurement selection.</figcaption>
</figure>


Power (W) instantaneous; energy (Wh) poH Hoch accumulated. Settings → Devices Daq production meter input device yIngu'. Consumption je solar generation pIm. FRITZ!Box, Tasmota, Kasa meter electricity measurement nob; Hue je Netatmo energy total Daq chelbe'. Expanded room/group Daq recorded reading tu'lu'chugh sortable rolling temperature graph yIlegh. Graph detail header Daq 24h (default) pagh 72h yIwIv; rangevam current applet session preview Daq je lo'lu'. Qav 72 hours sample retain; unavailable old data blank. Five-minute interval each reporting sensor wa' observation average; current room assignment lo'lu'. Missing interval gap 'oH. Existing provider refresh Daq history collect; applet restart survive; daily energy setting pIm retain. Preview click: minimum, average, maximum, last interval interactive chart. Netatmo battery module recent data tu'lu'chugh battery percent yIshow. Module charge 10% pagh bIngDaq pawDI' low-battery notification yInob; each module running session wa'logh, charge 10% DungDaq yIcheghchoHpa'. Global notification mute apply. Missing/stale battery value alert triggerbe'.

Live energy-flow diagram solar home (green), grid import (orange), solar surplus grid export (purple) yIanimate. Inactive connection dim. Percentage current monitored household demand 'oH. Export animation estimated physical flow yIrepresent; compensation setting pIm.

## Daily energy graphs

Daily Energy Qav Soch calendar jaj (today je) accumulated value yIshow. Expand: consumption table/graph preview; solar configuredchugh generation, grid import, IN/OUT 100% stacked area chart je. Hover graph: selected day, date, color-coded series value. Preview click: larger graph, daily value, Min/Average/Max/Last statistics. Up/down arrow value table, individual graph, solar heatmap order yIchang. Graph arrow 600 ms hold: half/full width preview yIchang; order choHbe'. Table je yearly heatmap always separate row; graph table DungDaq je tu'laH. Order/width preference save. Missing value zero 'oHbe'; estimated import ≈, lower bound ≥. IN/OUT chart generation je consumption combined daily total share yIshow; generation share statistic. Missing day pagh both total zero chugh blank. Table generation/consumption ratio retain; ratio 'oHbe' solar-supplied consumption share.

Energy Flow graph daily self-consumed solar, grid import, export stacked bar (Wh) yIshow. Daily summary same reconciled flow estimate yIlo'; unknown split day blank. Hover three value; graph poSmoH per-flow statistics je daily value. Sortable; solar input configuredchugh yIshow.

Self-Consumption solar generation home lo'bogh share 'oH. Energy Independence monitored household consumption solar supplied share 'oH. Reconciled flow estimate yIlo'; generation/consumption ratio 'oHbe'. Zero denominator/unknown flow split gap. Axis 0–100%; hover, detailed statistics, saved ordering.

## Solar heatmap · Qav 365 jaj

Solar input device configuredchugh Daily Energy Qav 365 jaj heatmap (today je) yIshow. Week left-to-right; Monday–Sunday top-to-bottom. Each day's color recorded solar energy period highest daily total relative. Solid gray recorded zero; faint gray unavailable. Tile hover date je Wh energy pagh no-data yIshow. Numeric value otherwise hidden. Today color accumulated value 'oH, forecast 'oHbe'.

Heatmap retained daily energy record yIlo'; native counter availablechugh yIlo'. Current input role je parent/child relationship yIqel. Configured solar input meter daily total at least 365 jaj retain, Daily Energy Retention setting pIm. Other meter/grid-flow record configured retention. Deleted old measurement recoverlaHbe', unless integration provides it.

## Groups / Rooms

Settings → Groups / Rooms Daq named group yIchenmoH; device yIassign. Popup summed available power je average environmental measurement yIshow. Expand group: member yIlegh. ~ potentially incomplete power total ngu'. Group global energy calculation choHbe'.

Hue light ghajbogh group Daq room name retlh shared column compact bulb button yIlegh, expanded pagh collapsed. Lit bulb reachable light wa' on 'oH. Short click saved Hue scene matching exactly assigned room light yIcycle. Hold 600 ms pagh latlh turn reachable light off. Crossed bulb: turn on. Scene name order. Matching scene tu'be'chugh short click no change; Hue diagnostics reason yIngu'. Unavailable light/other device type switchbe'. Unassigned group je same control ghaj. Individual light control Devices Daq.

Room expand: member bIngDaq available seven-day consumption je solar generation graph yIlegh. Preview click detail. Arrow graph reorder; hold arrow width per room/group pIm. Historical energy current group assignment/meter relationship yIlo'; unavailable metric hide. Temperature history availablechugh yIshow; other environmental reading live.

## Configurable device graphs

Device header retlh + button yIlo' graph yIchel. Reported value je line/bar/area/gauge/single-number view yIwIv. Custom graph preview yIpoSmoH: value, visualization, range yIchang; save pagh delete; measurement history yIqaw. Arrow preview order; 600 ms hold half/full width yIchang. Graph settings per device save.

Same-unit compatible measurement together yIshow. Bar/area chart measured power positive/negative magnitude stacklaH; unrelated measurement addbe'lu'. Gauge scale available value yIderive; gauge/single-number latest available reading yIshow. Power chart raw meter reading yIshow; child-meter subtraction after attributed consumption 'oHbe'. Daily energy existing seven-day meter ledger yIlo'; estimated data ≈ yIngu'.

Graphical applet 72 hours, five-minute interval wa' available observation retain; existing provider refresh yIlo'. Time-series graph 24h/72h yIwIv. Missing sample gap 'oH; old measurement reconstructlaHbe'. Existing temperature je daily energy history immediately reuse; other history update pIq accumulate. Built-in aggregate graph configurable device graph pIm.

## Device relationships

Settings → Device relationships Daq child meter Hoch upstream power meter yIassign. Child gross measurement parent attributed consumption vo' subtract. Nested meter double counting yIprevent. Same input/output role meter neH linklaH. Raw measurement je history preserve. Daily total current relationship yIlo'; old grid-flow/range data matching relationship neH reuse. Prometheus raw device power retain; fritz_monitor_device_attributed_power_watts pIm export.
