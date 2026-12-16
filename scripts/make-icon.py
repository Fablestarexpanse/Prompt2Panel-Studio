"""Writes the app icon (rust/app/assets/icon.ico, icon.png) and the in-app
logo (logo.svg) from the Prompt2Panel media kit. The kit is not in the
repository; pass its folder. Each icon size uses the kit's own PNG for that
size (below 48 px the kit draws the simpler micro-mark), not a shrunk 256.

    python scripts/make-icon.py "<...>/Prompt2Panel_Media_Kit"
"""
import shutil, sys
from pathlib import Path
from PIL import Image

kit = Path(sys.argv[1])
icons = kit / "02_Web" / "icons"
out = Path("rust/app/assets")
# The dark (gradient) style: the app has no light theme.
sizes = [256, 128, 64, 48, 32, 24, 16]
images = [Image.open(icons / f"p2p-app-gradient-{s}.png").convert("RGBA") for s in sizes]
images[0].save(out / "icon.ico", sizes=[(s, s) for s in sizes], append_images=images[1:])
images[0].save(out / "icon.png")
shutil.copyfile(kit / "01_Logos" / "Vector" / "p2p-micro-mark-dark.svg", out / "logo.svg")
