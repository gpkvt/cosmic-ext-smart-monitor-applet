# Panel and popup

The panel popup opens on click and closes when clicked outside or toggled from the panel entry. Configure visible metrics and popup sections under Settings. Expand individual sections or devices to see their details.

## Daily summary

The copy icon in the toolbar copies a short daily briefing. A checkmark confirms successful clipboard verification; a warning indicates failure. On Wayland, the optional `wl-clipboard` package provides a fallback if the native clipboard cannot be updated. The applet does not change compositor clipboard permissions.

## Panel sensor readings

Under **Settings → Panel**, enable **Humidity** to show both indoor and outdoor readings. Readings come from visible, reachable humidity sensors according to their saved indoor/outdoor location. Temperature and Humidity each have their own **Average sensor readings** option. With averaging disabled, choose a single sensor; with averaging enabled, one average of all eligible sensors is shown. Enable **Exclude outdoor devices** to show separate indoor and outdoor sensor averages for either metric. Both metrics use the same single-row or two-row layout. Weather remains available in the popup. Missing readings are hidden.

## Notifications

Use **Settings → Notifications** to mute all desktop alerts. Temperature and CO₂ alerts trigger on threshold crossings, with a 15-minute cooldown per device and alert type.

In **Settings → Devices**, a Netatmo module with CO₂ measurements exposes a toggle and an adjustable high threshold (600–5,000 ppm; default 1,200 ppm). Alerts are disabled by default, notify only when a valid reading rises from safe to above the limit, and re-arm after returning to the safe range. Missing or stale readings do not notify. Threshold changes reset the alarm baseline.

## Energy costs

Under **Settings → Financial → Energy costs**, enter your flat electricity price per kWh and the currency symbol to use. The popup's daily energy summary then shows estimated costs for today and the previous two days, based on measured grid import. Leave the price empty to hide cost calculations.

This is an estimate using one constant import price. It does not include taxes or fixed fees, and it does not subtract export compensation or model time-of-use tariffs.
