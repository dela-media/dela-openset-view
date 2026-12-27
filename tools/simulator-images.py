# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) 2026 Felix Klein (dela-media) and contributors
"""Turns ordinary pictures into V-Log pictures for the simulated cameras.

Runs the built-in LUT of ui/lut.js backwards, so that the app shows the original again.

    pip install pillow numpy
    python3 tools/simulator-images.py wide.png medium.png close.png

The folder can be chosen with the variable OUT, for own pictures: see core/assets/simulator/README.md.

Optional per picture: how far down the 16:9 section starts, in percent, e.g. wide.png:40
"""
import os
import sys

import numpy as np
from PIL import Image

OUT = os.environ.get('OUT') or os.path.join(os.path.dirname(__file__), '..', 'core', 'assets', 'simulator')
GAMUT = np.array([[1.806576, -0.695697, -0.110879], [-0.17009, 1.305955, -0.135865], [-0.025206, -0.154468, 1.179674]])

for number, arg in enumerate(sys.argv[1:], 1):
    path, _, down = arg.partition(':')
    image = Image.open(path).convert('RGB')
    w, h = image.size
    cut = w * 9 // 16
    top = int((h - cut) * float(down or 50) / 100)
    image = image.crop((0, top, w, top + cut)).resize((1280, 720), Image.LANCZOS)
    y = np.minimum((np.asarray(image) / 255.0) ** 2.2, 0.985)
    a = np.where(y <= 0.45, y, 0.45 - 0.9 * np.log(1 - (np.maximum(y, 0.45) - 0.45) / 0.55))
    linear = np.maximum((a / 0.86) @ np.linalg.inv(GAMUT).T, 0)
    log = np.where(linear < 0.01, 5.6 * linear + 0.125, 0.241514 * np.log10(linear + 0.00873) + 0.598206)
    # A little noise hides the steps of 8 bits in the flat log picture.
    log = np.clip(log * 255 + np.random.default_rng(number).normal(0, 0.35, log.shape), 0, 255).round().astype('uint8')
    target = os.path.join(OUT, f'{number}.jpg')
    Image.fromarray(log).save(target, quality=93, subsampling=0, optimize=True)
    print(target, os.path.getsize(target) // 1024, 'KB')
