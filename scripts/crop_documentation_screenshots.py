from pathlib import Path
from PIL import Image

ROOT = Path("docs/assets/screenshots")
NAMES = [
    "dashboard-overview.png",
    "current-energy-flow.png",
    "room-monitoring.png",
    "daily-energy-history.png",
    "device-monitoring.png",
    "internet-bandwidth.png",
    "settings-overview.png",
    "connection-settings.png",
    "graph-details.png",
]

for name in NAMES:
    path = ROOT / name
    with Image.open(path) as source:
        image = source.convert("RGB")
        width, height = image.size
        # The captures contain a 3 px gutter on the left and a 7 px
        # dark capture border along the bottom.
        cropped = image.crop((3, 0, width, height - 7))
        cropped.save(path, format="PNG", optimize=True)
        print(f"{name}: {width}x{height} -> {cropped.width}x{cropped.height}")
