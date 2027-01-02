# Changelog

## Unreleased

- Support any number of Home Assistant and MQTT devices, each with its own name, measurements, group, role and history. Existing single mappings become the first device and keep their history.

- Read measurements from JSON MQTT messages by appending `#` and a JSON Pointer to the topic, for example `zigbee2mqtt/plug#/power`.

- Keep monitoring the remaining MQTT topics when the broker refuses some of them.

- Fix the corrupted label of unnamed HTTP devices.

- Use the full monitor height for the popup on screens taller than 1080 px instead of stopping at 1080 px.

- Fix build errors in the monitoring master status messages.

- Fix a permanent "Connection error" on additional monitors and headless clients when any device reports no temperature, which made the whole shared snapshot unreadable.

- Fix "Connection error" on additional monitors and headless clients when the refresh interval is 60 seconds or longer, or is extended on battery or metered connections. Snapshots now count as stale only after the monitoring instance misses its own scheduled refresh.

- Use one shared implementation for all reorder arrows and graph previews: same size, vertically centered, consistently clear of the scrollbar, and disabled when an entry cannot move further. Add regression tests that reject separate implementations.

- Fix build errors in the local master socket checks.

- Fix CO₂ notification build errors by importing the hysteresis state function and comparing ppm values using matching numeric types.

- Reduce repeated CO₂ ventilation alerts with 20% hysteresis (at least 100 ppm), re-arming only after readings return clearly below the configured limit.

- Restore the original graph-preview section layout: body-style headings.

- Fix popup reopening after compositor dismissal by treating panel presses as open requests and replacing stale popup IDs.

- Fix popup reopening by opening the native Wayland popup on the panel button's press-down event, preserving the input serial required for popup grabs.

- Add opt-in popup diagnostics for open/close lifecycle, monitor geometry and slow popup rendering or applet updates.

- Fix debug report serialization after moving the energy ledger into shared synchronized state.

- Keep historical energy-ledger cloning off the UI thread so opening the popup remains responsive with large retained histories.

- Fix large graph popup sizing by matching the requested content width to the popup's explicit width limits.

- Fix a duplicate German Fluent message ID that caused the applet to panic during startup.

- Generate each GitHub release description from its own Unreleased entries, archive those entries under the released version, and fail releases that have no changelog notes.

- Add seven- and fourteen-day forecast charts for temperature ranges, wind speed, rainfall and snowfall using the existing Open-Meteo forecast request.

- Translate screenshot descriptions and accessibility text in the Klingon handbook, and include the full screenshot set across its feature and energy pages.


- Fix Klingon documentation publishing by providing a Material theme language fallback and correcting a broken German cross-page link.


- Fix the documentation build for Klingon by using an i18n plugin revision that accepts ISO 639-2/3 language codes.

- Add a Klingon (tlhIngan Hol) translation for all 14 handbook pages, localized navigation and cross-page links. Technical identifiers, commands, product names and protocol terms remain unchanged.

- Remove the redundant weather-section bottom divider; the dashboard row separator now provides the single line between weather and the following section.

- Fix dashboard layout settings compilation by explicitly typing the collected option list.

- Standardize popup dashboard content insets and theme-based spacing through a shared widget helper; align the financial summary with its neighboring summary content.

- Replace the fixed popup section order and visibility toggles with a configurable dashboard. Add, remove and reorder dashboard items across user-defined rows; combine live power and bandwidth cards side by side while keeping wide sections full width. Migrate existing popup layouts automatically.

- Fix financial graph values being treated as on/off states or percentages; show configured currency with two decimal places and use a currency-scaled axis for grid costs, solar savings and surplus value.

- Turn section-specific default graph configurations into selectable templates when adding graphs, including combined measurement and device/room ranking presets. Keep new graphs editable after choosing a template.

- Add configurable financial graph measurements for grid costs, estimated solar savings and solar-surplus value, plus daily, month-to-date and year-to-date summaries. Retain up to 365 days of energy-flow history for period calculations.

- Add configurable electricity price and currency settings with daily grid-import cost estimates.

- Expand the first-run assistant to guide users through FRITZ!Box, Tasmota, Kasa, Hue, Netatmo, Blink, generic HTTP(S) JSON, Home Assistant, MQTT and optional weather setup, with a skip option for each integration.

- Rename all Prometheus metric families from the FRITZ!-specific `fritz_monitor_` prefix to the provider-neutral `smartmon_` prefix. This changes the exported metric names; update Prometheus queries and dashboards accordingly.

- Add the detailed graph screenshot to the main Features page in English and German.

- Permanently crop the left and bottom capture borders from all documentation screenshot PNGs; remove the CSS crop workaround.

- Crop the narrow left-edge capture gutter from all documentation screenshots.
- Crop the bottom capture border from all documentation screenshots.

- Replaced remaining concept illustrations with focused crops of real application screenshots and removed unused concept assets.

- Renamed documentation screenshots to descriptive filenames and updated all English and German references.

- Replaced illustrative website artwork with nine real application screenshots and documented energy history, device monitoring, rooms, router bandwidth, graph details, settings and connection management in English and German.


- Enabled stacking for bar and area graphs with any two or more selected measurements that share compatible units; retained complementary-measurement restrictions for pie and donut charts.

- Fixed a missing histogram graph description match arm that prevented release builds from compiling.

- Enabled stacked area and bar graphs for combined solar generation and grid-import energy, alongside existing complementary power-flow combinations.

- Added a configurable histogram graph that displays the frequency distribution of recent measurement samples.



- Fixed Home Assistant settings UI compilation errors caused by mixed caption string types and mismatched element lifetimes.

- Fixed a Rust string typo in Home Assistant entity discovery that prevented compilation.


- Added authenticated Home Assistant sensor entity discovery in connection settings, with native dropdowns for mapping discovered entity IDs to power and environmental measurements. Manual ID entry remains available before fetching the list.


- Added persistent On/Off switches for FRITZ!Box, Tasmota, Hue, Netatmo and the Generic HTTP source; disabled sources are skipped during refresh and discovery.

- Reworked connection settings headers to match the popup's shared disclosure design, with existing integration enable switches visible even when sections are collapsed.

- Connection sections in settings now start collapsed and behave as an exclusive accordion: opening one closes the others.

- Added persistent desktop settings for headless client mode, including an enable switch and server URL, with HTTP(S) validation and restart guidance.

## v0.41.0

- Added persistent desktop settings for headless client mode, including an enable switch and server URL, with HTTP(S) validation and restart guidance.


- Added a read-only client mode that consumes cached device, sensor and weather snapshots from a headless instance, avoiding duplicate integration polling across machines. The headless endpoint serves `/snapshot` alongside Prometheus metrics.

## v0.40.0

- Added a read-only client mode that consumes cached device, sensor and weather snapshots from a headless instance, avoiding duplicate integration polling across machines. The headless endpoint serves `/snapshot` alongside Prometheus metrics.


- Expanded the English and German Features pages to document the implemented energy, dashboard, device, sensor, weather, integration, notification and headless monitoring capabilities.

- Updated the English and German compatibility pages to include Home Assistant, MQTT and multiple generic HTTP(S) JSON devices, with their supported measurements, connection types and headless availability.

- Refreshed the English and German project homepages with a modern responsive layout and clearer feature and integration highlights.
- Updated the handbook theme with improved typography, navigation, responsive feature panels and a clearer visual hierarchy.

- Fix the per-device HTTP enable toggle callback.

- Support multiple independently configured HTTP(S) JSON devices, each with its own URL, enable state and JSON Pointer mappings. Existing single-device settings migrate automatically; all devices share desktop and headless monitoring paths.

- Made each connection integration settings section independently collapsible, with collapsed states persisted across restarts.

- Added persistent MQTT QoS 1 sensor subscriptions for power and environmental measurements, including broker authentication, TLS (`mqtts://`), connection testing, reconnect handling, and live headless Prometheus updates.

- Added a read-only Home Assistant REST integration for mapped power and environmental sensor entities, including unit conversion, owner-only token storage, connection testing, and interactive headless setup. The same refresh and cached Prometheus paths serve both desktop and headless operation.

- Added a configurable read-only HTTP(S) JSON device integration with JSON Pointer mappings for power, temperature, humidity, CO₂, pressure, noise and illuminance. Generic readings feed the shared device, energy, environmental and Prometheus data paths.

## v0.34.5

- Added daily energy breakdowns by room and group.
- Added an English and German handbook with language selection on GitHub Pages.
- Improved device, temperature and daily graph scaling, axis labels and plot margins; graph series now connect across missing samples.
- Persisted individual weather graph collapsed states and removed popup section scroll snapping while retaining smooth scrolling.
- Added automatic Kasa discovery across local subnets, including legacy devices, and removed account-credential setup.
- Collected Kasa native daily energy history automatically.
- Reduced redundant settings, energy-ledger and Kasa-cache writes, and adapted refresh intervals to battery power.
- Marked read-only Blink camera and doorbell monitoring as experimental.
- Fixed the diagnostics release-version check.


## v0.10.2

- Added brief visual feedback when copying the daily summary.
- Verify clipboard contents and retry once when copying fails, with localized success and failure tooltips.

## v0.10.1

- Added an icon-only toolbar action to copy a localized daily briefing of up to 500 characters.
- Included time-based greetings, outdoor weather, energy totals, daily solar and grid projections, and offline IT and geek-culture trivia for every calendar date, including leap day.
- Improved solar projections using available daylight information and recovered historical FRITZ!Box power samples for surplus accounting.
- Synchronized cached energy totals with new device readings.

## v0.10.0

- Added device relationships to prevent double counting nested power meters in live and daily totals.
- Added independent temperature and humidity panel settings with shared sensor display logic.

- Added a configurable temperature overview for FRITZ!SmartHome, Tasmota, Hue and Netatmo devices.
- Added persistent per-device visibility, ordering and indoor/outdoor classification, with separate averages in the collapsed popup.
- Synchronized temperature classification across device settings and the weather temperature source.
- Display temperatures consistently with one decimal place.
- Improved temperature settings with native COSMIC buttons and aligned ordering controls.

## v0.9.99

- Fixed the headless installation UID guards so root invocations skip user-service installation and user systemd operations.
- Renamed the applet to COSMIC SmartEnergy Monitor to reflect its multiple device integrations.
- Simplified monitoring and energy accounting around daily totals and native device counters.
- Removed obsolete local time-series storage.
- Improved popup responsiveness and avoided unnecessary hidden-section rendering.
- Unified provider polling policies and settings handling.
- Switched translations to Fluent, retaining English and German.

## v3.1.2 (Alpha)

- Made weather details collapsible and unified the compact weather header with other menu sections.
- Added compact weather errors, automatic retries and immediate manual recovery.
- Kept configured outdoor sensor temperatures visible during weather outages.
- Added Daily Energy to menu ordering and visibility settings.
- Moved history retention and temperature unit settings into existing settings sections.
- Reduced panel icon and text spacing.

## v3.0.5 (Alpha)

- Removed quick settings and copy buttons.

- Reduced popup latency and limited local history to 30 days, with background disk writes.

- Removed graphs and weather photographs to reduce resource usage.
- Added global notification muting and a 15-minute alert cooldown.

## v3.0.4 (Alpha)

- Improved daily energy totals using FRITZ!Box and Tasmota history.
- Fixed today's and yesterday's energy values and history date ranges.
- Fixed power history after laptop suspend.
- Corrected solar energy calculations and input-device defaults.
- Expanded JSON exports with device readings and history.
- Improved panel text rendering and weather photos.
- Added Netatmo sensors, alerts and air pollution readings.
- Added headless monitoring and Prometheus metrics.
- Added support for more FRITZ!Box smart-home devices.
- Added configurable history retention.

## v3.0.1 (Alpha)

### Fixed

- Expanded the applet menu to use the available screen height.
- Restored Wikimedia Commons photo credits and source links.

## v3.0.0 (Alpha)

### Added

- Added Philips Hue Bridge support for lights, motion sensors, temperature and light levels.
- Added Hue device switches, histories and temperature alerts.

### Fixed

- Improved COSMIC panel stability and prevented unintended hover-triggered menu actions.

## v2.x changes (Alpha)

### Added

- Added automatic Hue Bridge discovery and improved pairing.
- Integrated Hue devices into the unified device list and settings.
- Added Hue sensor readings to the average temperature.
- Added input/output power and energy history graphs, daily percentages and low/high readings.
- Added per-device outdoor temperature selection.
- Added panel tooltips with device names and reading details.
- Added inactive-device detection, retries and notifications.
- Added independent collapsible graphs with saved expansion states.
- Added section and device copy buttons.

### Improved

- Redesigned power summaries, graph layouts and sortable device columns.
- Simplified device row actions and consolidated Hue device listings.
- Added separate power and temperature columns in the device list.
- Improved panel sizing, spacing and alignment in one-line and two-line modes.
- Improved weather image rotation and countdown indicators.
- Reduced CPU and memory usage when displaying weather photos and animations.
- Simplified weather details and graph time labels.
- Preserved collapsed sections and device order after restart.

### Fixed

- Prevented Wayland popup conflicts and accidental hover-triggered actions.
- Fixed valid power-history readings disappearing after restart.
- Fixed stale readings remaining visible after failed refreshes.
- Fixed panel items expanding beyond the available width.
- Fixed weather background refreshes failing with a single image.
- Corrected solar controls when no input device is configured.

## v1.x changes (Alpha)

### Added

- Added a first-run setup assistant.
- Added animated solar and grid power-flow visualization.
- Added one-click app updates in Diagnostics.
- Added a Diagnostics activity timeline.
- Added an outdoor-temperature option using a FRITZ!Box sensor.
- Added a weather image refresh countdown.

### Improved

- Redesigned settings into clearer categories and added translations.
- Improved single-line and two-line panel alignment and typography.
- Added separate forecast high/low temperature lines.
- Made history graphs collapsible and saved their state.
- Added min/max/current values and axes to graphs.
- Improved Wikimedia Commons background images and photo opacity.
- Reduced weather slideshow CPU usage.

### Fixed

- Fixed spacing, alignment and icon sizing in two-line panel mode.
- Fixed panel readings disappearing when the applet grew too wide.
- Fixed TLS diagnostics indicators.
