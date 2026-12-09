#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
# SPDX-FileCopyrightText: Sven Eckelmann <sven@narfation.org>
"""Writes all_formats.bin, a texture cache with every supported format.

The expected tarballs were created with the C version (commit 214782b):

  gliden64_cache_extract -p GAME -i all_formats.bin -o all_formats.tar
  gliden64_cache_extract -p GAME -b -i all_formats.bin -o all_formats_v5.tar
"""

import random
import struct
import sys
import zlib

BPP = {0x8058: 4, 0x1907: 2, 0x8056: 2, 0x8057: 2}


def entry(checksum, width, height, fmt, data):
    header = struct.pack('<QIIIHHBI', checksum, width, height, fmt,
                         0x1908, 0x1401, 1, len(data))
    return header + data


def main():
    rnd = random.Random(64)
    out = struct.pack('<I', 0)
    checksum = 0x10
    for gz in (False, True):
        for fmt in BPP:
            width, height = 5, 3
            data = bytes(rnd.getrandbits(8)
                         for _ in range(width * height * BPP[fmt]))
            if gz:
                fmt |= 0x80000000
                data = zlib.compress(data)
            # Alternate between the "_all" and "_ciByRGBA" names.
            if checksum % 2:
                checksum |= 0xABCD0000 << 32
            out += entry(checksum, width, height, fmt, data)
            checksum = (checksum & 0xFFFFFFFF) + 1
    sys.stdout.buffer.write(out)


if __name__ == '__main__':
    main()
