#!/usr/bin/env python3
"""Regenerate the deterministic Khumbu gallery elevation sample.

The sampling coordinates and Terrarium decode match the published Eva
Topographic Map geo path. Run this script explicitly; no network request is
made by BBUI or the gallery at runtime.
"""

from __future__ import annotations

from concurrent.futures import ThreadPoolExecutor
from io import BytesIO
import math
from pathlib import Path
import struct
from urllib.request import urlopen

from PIL import Image


ROOT = Path(__file__).resolve().parents[2]
OUTPUT = ROOT / "assets/eva/khumbu-terrain-256.u16le"
LAT, LNG = 27.9881, 86.9250
RADIUS_KM = 14.0
ZOOM = 11
RESOLUTION = 256
TILE_SIZE = 256
EARTH_CIRCUMFERENCE_M = 40075016.686
URL = "https://elevation-tiles-prod.s3.amazonaws.com/terrarium/{z}/{x}/{y}.png"


def load_tile(position: tuple[int, int]) -> tuple[tuple[int, int], bytes]:
    x, y = position
    with urlopen(URL.format(z=ZOOM, x=x, y=y), timeout=20) as response:
        image_bytes = response.read()
    with Image.open(BytesIO(image_bytes)) as image:
        if image.size != (TILE_SIZE, TILE_SIZE):
            raise ValueError(f"unexpected tile dimensions for {position}: {image.size}")
        return position, image.convert("RGBA").tobytes()


def main() -> None:
    count = 2**ZOOM
    lat_radians = math.radians(LAT)
    cx = (LNG + 180.0) / 360.0 * count
    cy = (
        1.0 - math.log(math.tan(lat_radians) + 1.0 / math.cos(lat_radians)) / math.pi
    ) / 2.0 * count
    tile_meters = EARTH_CIRCUMFERENCE_M * math.cos(lat_radians) / count
    half_tiles = RADIUS_KM * 1000.0 / tile_meters
    x_min, x_max = math.floor(cx - half_tiles), math.floor(cx + half_tiles)
    y_min, y_max = math.floor(cy - half_tiles), math.floor(cy + half_tiles)
    positions = [(x, y) for y in range(y_min, y_max + 1) for x in range(x_min, x_max + 1)]
    with ThreadPoolExecutor(max_workers=6) as pool:
        tiles = dict(pool.map(load_tile, positions))

    def pixel(ix: int, iy: int) -> float:
        raw_x, raw_y = ix // TILE_SIZE, iy // TILE_SIZE
        x = min(x_max, max(x_min, raw_x))
        y = min(y_max, max(y_min, raw_y))
        local_x = 0 if raw_x < x_min else TILE_SIZE - 1 if raw_x > x_max else ix % TILE_SIZE
        local_y = 0 if raw_y < y_min else TILE_SIZE - 1 if raw_y > y_max else iy % TILE_SIZE
        data = tiles[x, y]
        index = (local_y * TILE_SIZE + local_x) * 4
        red, green, blue = data[index : index + 3]
        return red * 256.0 + green + blue / 256.0 - 32768.0

    values = bytearray()
    low, high = float("inf"), float("-inf")
    for row in range(RESOLUTION):
        fy = cy - half_tiles + row / (RESOLUTION - 1) * half_tiles * 2.0
        gy = fy * TILE_SIZE - 0.5
        iy = math.floor(gy)
        dy = gy - iy
        for column in range(RESOLUTION):
            fx = cx - half_tiles + column / (RESOLUTION - 1) * half_tiles * 2.0
            gx = fx * TILE_SIZE - 0.5
            ix = math.floor(gx)
            dx = gx - ix
            a = pixel(ix, iy)
            b = pixel(ix + 1, iy)
            c = pixel(ix, iy + 1)
            d = pixel(ix + 1, iy + 1)
            elevation = a + (b - a) * dx + (c - a) * dy + (a - b - c + d) * dx * dy
            low, high = min(low, elevation), max(high, elevation)
            if not 0 <= elevation <= 65535:
                raise ValueError(f"elevation outside unsigned 16-bit range: {elevation}")
            values.extend(struct.pack("<H", round(elevation)))

    OUTPUT.parent.mkdir(parents=True, exist_ok=True)
    OUTPUT.write_bytes(values)
    print(f"{OUTPUT}: {RESOLUTION}x{RESOLUTION}, {low:.1f}..{high:.1f} m, {len(positions)} tiles")


if __name__ == "__main__":
    main()
