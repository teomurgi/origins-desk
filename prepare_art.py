# /// script
# requires-python = ">=3.10"
# dependencies = ["pillow>=11"]
# ///
"""Run `uv run prepare_art.py` after a game update. No player inventory is read."""

import io
import json
import os
import re
import sys
import urllib.request
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw, ImageOps

if os.name == "nt":
    storage = Path(os.environ["LOCALAPPDATA"]) / "Origins Desk"
    game = Path.home() / "AppData/LocalLow/Koin Games/Origins TCG"
elif sys.platform == "linux":
    data = Path(os.getenv("XDG_DATA_HOME", ""))
    storage = (data if data.is_absolute() else Path.home() / ".local/share") / "origins-desk"
    proton = "steamapps/compatdata/4429430/pfx/drive_c/users/steamuser/AppData/LocalLow/Koin Games/Origins TCG"
    steam_dirs = (".local/share/Steam", ".steam/steam", ".var/app/com.valvesoftware.Steam/.local/share/Steam")
    candidates = (Path.home() / base / proton for base in steam_dirs)
    game = next((path for path in candidates if path.is_dir()), None)
else:
    support = Path.home() / "Library/Application Support"
    storage = support / "Origins Desk"
    game = support / "io.koingames.originstcg.game"
if os.getenv("ORIGINS_GAME_DIR"):
    game = Path(os.environ["ORIGINS_GAME_DIR"])
if game is None:
    raise SystemExit("Origins TCG Proton data not found. Open your collection or set ORIGINS_GAME_DIR.")
cache = storage / "Artwork"


def cutout(source):
    if source.mode == "RGBA":
        return source.copy()
    # The game's public renders have a flat grey surround. Remove only the
    # connected outside area, leaving matching greys inside the illustration.
    card = source.convert("RGB")
    card.thumbnail((800, 800), Image.Resampling.LANCZOS)
    bg = Image.new("RGB", card.size, card.getpixel((0, 0)))
    diff = ImageChops.difference(card, bg).convert("L")
    mask = diff.point(lambda d: 255 if d > 12 else 0)
    ImageDraw.floodfill(mask, (0, 0), 128)
    card.putalpha(mask.point(lambda value: 0 if value == 128 else 255))
    return card


def full_card(source):
    card = cutout(source)
    bounds = card.getbbox()
    if not bounds:
        raise ValueError("empty render")
    card = card.crop(bounds)
    card.thumbnail((512, 512), Image.Resampling.LANCZOS)
    return card


def portrait(card):
    w, h = card.size
    area = (0.09, 0.07, 0.91, 0.58)
    art = card.crop(tuple(round(a * size) for a, size in zip(area, (w, h, w, h))))
    portrait = ImageOps.fit(art, (96, 96), method=Image.Resampling.LANCZOS)
    corners = Image.new("L", portrait.size)
    ImageDraw.Draw(corners).rounded_rectangle((0, 0, 95, 95), radius=16, fill=255)
    portrait.putalpha(ImageChops.darker(corners, portrait.getchannel("A")))
    return portrait


def fetch(url):
    with urllib.request.urlopen(url, timeout=20) as response:
        with Image.open(io.BytesIO(response.read()), formats=["WEBP"]) as source:
            return source.copy()


def artwork(key):
    source = fetch(f"https://cdn.origins-tcg.com/images/{key}_V00000.webp")
    if key == "C00006_MB" and all(hi - lo <= 12 for lo, hi in source.getextrema()):
        source = fetch("https://originsmeta.com/cards/black-knight.webp")
    return full_card(source)


def prepare(key):
    full = cache / f"{key}.png"
    small = cache / f"{key}-portrait.png"
    art = cache / f"{key}-window.png"
    if full.exists() and small.exists() and art.exists():
        return True
    try:
        with Image.open(full) if full.exists() else artwork(key) as card:
            w, h = card.size
            # Frame the upper part of the original illustration so faces stay visible.
            art_area = card.crop((round(w*.09), round(h*.065), round(w*.91), round(h*.55)))
            illustration = ImageOps.fit(art_area, (362, 216), Image.Resampling.LANCZOS, centering=(.5, .25))
            for path, image in ((full, card), (small, portrait(card)), (art, illustration)):
                if not path.exists():
                    temp = path.with_suffix(".tmp")
                    image.save(temp, format="PNG")
                    temp.replace(path)
        return True
    except (OSError, ValueError) as error:
        print(f"{key}: {error}")
        return False


if __name__ == "__main__":
    catalog = max((game / "Data/production").glob("*/*/CardBaseData"), key=lambda p: p.stat().st_mtime)
    keys = set()
    for path in catalog.glob("*.json"):
        card = json.loads(path.read_bytes())
        if card.get("Status") == "Active" and card.get("IsCollectible"):
            key = card["Key"]
            if re.fullmatch(r"C\d{5}_[A-Z]{2}", key):
                keys.add(key)
    cache.mkdir(parents=True, exist_ok=True)
    with ThreadPoolExecutor(max_workers=5) as pool:
        ready = sum(pool.map(prepare, sorted(keys)))
    print(f"{ready} of {len(keys)} card images cached")
    if not keys or ready < len(keys):
        raise SystemExit(1)
