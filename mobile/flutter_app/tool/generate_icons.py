#!/usr/bin/env python3
"""Render the authoritative web SVG into platform launcher icon sizes."""
import json
from pathlib import Path
import subprocess
import tempfile
from PIL import Image

app = Path(__file__).resolve().parents[1]
svg = app.parents[1] / 'public' / 'spreat.svg'
with tempfile.TemporaryDirectory() as tmp:
    png = Path(tmp) / 'icon.png'
    subprocess.run(['inkscape', str(svg), '--export-width=1024', '--export-height=1024',
                    f'--export-filename={png}'], check=True)
    icon = Image.open(png).convert('RGBA')
    ios = app / 'ios/Runner/Assets.xcassets/AppIcon.appiconset'
    for spec in json.loads((ios / 'Contents.json').read_text())['images']:
        size = round(float(spec['size'].split('x')[0]) * int(spec['scale'][0]))
        scaled = icon.resize((size, size), Image.Resampling.LANCZOS)
        opaque = Image.new('RGB', (size, size), '#17233c')
        opaque.paste(scaled, mask=scaled.getchannel('A'))
        opaque.save(ios / spec['filename'])
    for density, size in [('mdpi', 48), ('hdpi', 72), ('xhdpi', 96), ('xxhdpi', 144), ('xxxhdpi', 192)]:
        icon.resize((size, size), Image.Resampling.LANCZOS).save(
            app / f'android/app/src/main/res/mipmap-{density}/ic_launcher.png')
