// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: Sven Eckelmann <sven@narfation.org>

//! Conversion of raw texture data to BMP files.

use crate::error::{Error, Result};
use crate::texture::*;
use flate2::{Decompress, FlushDecompress, Status};

const BMP_HEADER_SIZE: usize = 54;
const BMP_V5_HEADER_SIZE: usize = 138;

fn out_of_memory() -> Error {
    Error::new("Could not allocate memory for the image")
}

/// Allocates without aborting the process when memory is exhausted.
fn alloc(capacity: usize) -> Result<Vec<u8>> {
    let mut buf = Vec::new();
    buf.try_reserve_exact(capacity)
        .map_err(|_| out_of_memory())?;
    Ok(buf)
}

fn unsupported(format: u32) -> Error {
    Error::new(format!("Unsupported format {}", crate::CHex(format.into())))
}

/// Size of the uncompressed texture data in bytes, `None` for unknown formats.
/// Saturates at `u64::MAX`.
pub fn content_length(format: u32, width: u32, height: u32) -> Option<u64> {
    let pixels = u64::from(width) * u64::from(height);
    let len = match format & !GR_TEXFMT_GZ {
        GR_RGB | GR_RGBA4 | GR_RGB5_A1 => pixels.saturating_mul(2),
        GR_RGBA8 => pixels.saturating_mul(4),
        _ => return None,
    };
    Some(len)
}

/// Inflates a zlib stream which must decompress to exactly `expected` bytes.
fn decompress(data: &[u8], expected: usize) -> Result<Vec<u8>> {
    let corrupt = || Error::new("Failure during decompressing");
    let wrong_size = || Error::new("Decompressed file has wrong filesize");
    // One byte more than expected is enough to detect an oversized stream.
    let limit = expected.saturating_add(1);
    let mut z = Decompress::new(true);
    let mut out = Vec::new();

    loop {
        // Grow with the actual output. The expected size comes from the
        // untrusted width and height and could be up to 4 GiB.
        if out.len() == out.capacity() {
            if out.len() >= limit {
                return Err(wrong_size());
            }
            out.try_reserve_exact(out.len().max(4096).min(limit - out.len()))
                .map_err(|_| out_of_memory())?;
        }

        let (total_in, total_out) = (z.total_in(), z.total_out());
        let status = z
            .decompress_vec(&data[total_in as usize..], &mut out, FlushDecompress::None)
            .map_err(|_| corrupt())?;
        if status == Status::StreamEnd {
            break;
        }
        // No progress although output space was left: the input is truncated.
        if z.total_in() == total_in && z.total_out() == total_out {
            return Err(corrupt());
        }
    }

    if out.len() != expected {
        return Err(wrong_size());
    }
    Ok(out)
}

fn expand_4(v: u32) -> u32 {
    (v << 4) | v
}

fn expand_5(v: u32) -> u32 {
    (v << 3) | (v >> 2)
}

fn expand_6(v: u32) -> u32 {
    (v << 2) | (v >> 4)
}

fn argb(a: u32, r: u32, g: u32, b: u32) -> u32 {
    (a << 24) | (r << 16) | (g << 8) | b
}

fn pixel_r5g6b5(raw: u32) -> u32 {
    argb(
        0xff,
        expand_5((raw >> 11) & 0x1f),
        expand_6((raw >> 5) & 0x3f),
        expand_5(raw & 0x1f),
    )
}

fn pixel_r5g5b5a1(raw: u32) -> u32 {
    argb(
        (raw & 0x1) * 0xff,
        expand_5((raw >> 11) & 0x1f),
        expand_5((raw >> 6) & 0x1f),
        expand_5((raw >> 1) & 0x1f),
    )
}

fn pixel_r4g4b4a4(raw: u32) -> u32 {
    argb(
        expand_4(raw & 0xf),
        expand_4((raw >> 12) & 0xf),
        expand_4((raw >> 8) & 0xf),
        expand_4((raw >> 4) & 0xf),
    )
}

fn pixel_r8g8b8a8(raw: u32) -> u32 {
    argb(raw >> 24, raw & 0xff, (raw >> 8) & 0xff, (raw >> 16) & 0xff)
}

fn put_u16(buf: &mut [u8], offset: usize, value: u16) {
    buf[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
}

fn put_u32(buf: &mut [u8], offset: usize, value: u32) {
    buf[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
}

/// Converts top-down 16 or 32 bit little endian pixels to a bottom-up
/// 32 bit BMP file.
fn bmp(
    data: &[u8],
    width: u32,
    height: u32,
    bytes_per_pixel: usize,
    pixel: fn(u32) -> u32,
    bitmapv5: bool,
) -> Result<Vec<u8>> {
    let header_size = if bitmapv5 {
        BMP_V5_HEADER_SIZE
    } else {
        BMP_HEADER_SIZE
    };
    let image_size = data.len() / bytes_per_pixel * 4;
    let total = image_size
        .checked_add(header_size)
        .and_then(|total| u32::try_from(total).ok())
        .ok_or_else(|| Error::new("Too large texture for bmp export"))?;

    let mut out = alloc(total as usize)?;
    out.resize(header_size, 0);
    put_u16(&mut out, 0, 0x4d42); // "BM"
    put_u32(&mut out, 2, total);
    put_u32(&mut out, 10, header_size as u32);
    put_u32(&mut out, 14, (header_size - 14) as u32);
    put_u32(&mut out, 18, width);
    put_u32(&mut out, 22, height);
    put_u16(&mut out, 26, 1);
    put_u16(&mut out, 28, 32);
    put_u32(&mut out, 30, if bitmapv5 { 3 } else { 0 }); // BI_BITFIELDS / BI_RGB
    put_u32(&mut out, 34, image_size as u32);
    put_u32(&mut out, 38, 2835);
    put_u32(&mut out, 42, 2835);

    if bitmapv5 {
        put_u32(&mut out, 54, 0x00ff_0000);
        put_u32(&mut out, 58, 0x0000_ff00);
        put_u32(&mut out, 62, 0x0000_00ff);
        put_u32(&mut out, 66, 0xff00_0000);
        put_u32(&mut out, 70, 0x7352_4742); // LCS_sRGB
        // Endpoints and profile fields are ignored for LCS_sRGB.
        put_u32(&mut out, 82, 0xfc1e_b854);
        put_u32(&mut out, 94, 0xfc66_6666);
        put_u32(&mut out, 106, 0xff28_f5c4);
        put_u32(&mut out, 122, 4); // LCS_GM_IMAGES
        put_u32(&mut out, 126, 4);
        put_u32(&mut out, 130, 4);
    }

    // Empty data may come with width 0, which chunks_exact() rejects.
    // Non-empty data has width * height * 4 <= u32::MAX bytes, so the line
    // size cannot overflow.
    if !data.is_empty() {
        for line in data.chunks_exact(width as usize * bytes_per_pixel).rev() {
            for raw in line.chunks_exact(bytes_per_pixel) {
                let raw = match *raw {
                    [lo, hi] => u32::from(u16::from_le_bytes([lo, hi])),
                    [b0, b1, b2, b3] => u32::from_le_bytes([b0, b1, b2, b3]),
                    _ => unreachable!("only 16 and 32 bit pixels are supported"),
                };
                out.extend_from_slice(&pixel(raw).to_le_bytes());
            }
        }
    }
    Ok(out)
}

/// How a texture format is stored: the BMP pixel size and converter.
type Output = (usize, fn(u32) -> u32);

fn output(format: u32) -> Result<Output> {
    Ok(match format & !GR_TEXFMT_GZ {
        GR_RGB => (2, pixel_r5g6b5),
        GR_RGB5_A1 => (2, pixel_r5g5b5a1),
        GR_RGBA4 => (2, pixel_r4g4b4a4),
        GR_RGBA8 => (4, pixel_r8g8b8a8),
        _ => return Err(unsupported(format)),
    })
}

/// Decompresses and converts a texture to a BMP file.
pub fn prepare(tex: &Texture, bitmapv5: bool) -> Result<Vec<u8>> {
    let expected =
        content_length(tex.format, tex.width, tex.height).ok_or_else(|| unsupported(tex.format))?;
    let (bytes_per_pixel, pixel) = output(tex.format)?;

    // Checked before decompressing, to avoid building huge buffers for an
    // image which cannot be stored anyway.
    let header_size = if bitmapv5 {
        BMP_V5_HEADER_SIZE
    } else {
        BMP_HEADER_SIZE
    };
    let size = (expected / bytes_per_pixel as u64)
        .saturating_mul(4)
        .saturating_add(header_size as u64);
    if size > u64::from(u32::MAX) {
        return Err(Error::new("Too large texture for bmp export"));
    }
    let expected = expected as usize;

    let decompressed;
    let data: &[u8] = if tex.format & GR_TEXFMT_GZ != 0 {
        decompressed = decompress(&tex.data, expected)?;
        &decompressed
    } else {
        if tex.data.len() != expected {
            return Err(Error::new(
                "Expected size of file is not the actual file size",
            ));
        }
        &tex.data
    };

    bmp(
        data,
        tex.width,
        tex.height,
        bytes_per_pixel,
        pixel,
        bitmapv5,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::{Compression, write::ZlibEncoder};
    use std::io::Write;

    fn tex(format: u32, width: u32, height: u32, data: &[u8]) -> Texture {
        Texture {
            format,
            width,
            height,
            data: data.to_vec(),
            ..Default::default()
        }
    }

    fn zlib(data: &[u8]) -> Vec<u8> {
        let mut e = ZlibEncoder::new(Vec::new(), Compression::default());
        e.write_all(data).unwrap();
        e.finish().unwrap()
    }

    fn u32_at(buf: &[u8], offset: usize) -> u32 {
        u32::from_le_bytes(buf[offset..offset + 4].try_into().unwrap())
    }

    fn error(t: &Texture, bitmapv5: bool) -> String {
        prepare(t, bitmapv5).unwrap_err().to_string()
    }

    #[test]
    fn content_lengths() {
        assert_eq!(content_length(GR_RGBA8, 3, 5), Some(60));
        assert_eq!(content_length(GR_RGB, 3, 5), Some(30));
        assert_eq!(content_length(GR_RGBA4, 3, 5), Some(30));
        assert_eq!(content_length(GR_RGB5_A1, 3, 5), Some(30));
        assert_eq!(content_length(GR_RGBA8 | GR_TEXFMT_GZ, 3, 5), Some(60));
        assert_eq!(content_length(GR_RGBA8, 0, 5), Some(0));
        assert_eq!(content_length(0x80e1, 1, 1), None);
    }

    #[test]
    fn content_length_does_not_overflow() {
        assert_eq!(
            content_length(GR_RGB, u32::MAX, 0x7fff_ffff),
            Some(u64::from(u32::MAX) * 0x7fff_ffff * 2)
        );
        assert_eq!(content_length(GR_RGBA8, u32::MAX, u32::MAX), Some(u64::MAX));
    }

    #[test]
    fn alloc_failure_is_an_error() {
        assert_eq!(
            alloc(usize::MAX).unwrap_err().to_string(),
            "Could not allocate memory for the image"
        );
        assert!(alloc(16).unwrap().capacity() >= 16);
    }

    #[test]
    fn pixel_conversions() {
        assert_eq!(pixel_r5g6b5(0x0000), 0xff00_0000);
        assert_eq!(pixel_r5g6b5(0xffff), 0xffff_ffff);
        assert_eq!(pixel_r5g6b5(0xf800), 0xffff_0000);
        assert_eq!(pixel_r5g6b5(0x07e0), 0xff00_ff00);
        assert_eq!(pixel_r5g6b5(0x001f), 0xff00_00ff);
        assert_eq!(pixel_r5g6b5(0x8410), 0xff84_8284);
        assert_eq!(pixel_r5g5b5a1(0x0000), 0x0000_0000);
        assert_eq!(pixel_r5g5b5a1(0x0001), 0xff00_0000);
        assert_eq!(pixel_r5g5b5a1(0xffff), 0xffff_ffff);
        assert_eq!(pixel_r5g5b5a1(0xf800), 0x00ff_0000);
        assert_eq!(pixel_r5g5b5a1(0x07c0), 0x0000_ff00);
        assert_eq!(pixel_r5g5b5a1(0x003e), 0x0000_00ff);
        assert_eq!(pixel_r4g4b4a4(0x0000), 0x0000_0000);
        assert_eq!(pixel_r4g4b4a4(0xffff), 0xffff_ffff);
        assert_eq!(pixel_r4g4b4a4(0x1234), 0x4411_2233);
        assert_eq!(pixel_r8g8b8a8(0x0403_0201), 0x0401_0203);
    }

    #[test]
    fn pixels_are_little_endian() {
        let t = tex(GR_RGBA8, 2, 1, &[1, 2, 3, 4, 5, 6, 7, 8]);
        assert_eq!(prepare(&t, false).unwrap()[54..], [3, 2, 1, 4, 7, 6, 5, 8]);

        for (format, data, pixel) in [
            (GR_RGBA4, [0x34, 0x12], [0x33, 0x22, 0x11, 0x44]),
            (GR_RGB, [0x00, 0xf8], [0x00, 0x00, 0xff, 0xff]),
            (GR_RGB5_A1, [0x3f, 0x00], [0xff, 0x00, 0x00, 0xff]),
        ] {
            let d = prepare(&tex(format, 1, 1, &data), false).unwrap();
            assert_eq!(d[54..], pixel, "{format:#x}");
        }
    }

    #[test]
    fn bmp_v3_header_and_flip() {
        // 1x2 image, top row 0x11.., bottom row 0x22..
        let t = tex(
            GR_RGBA8,
            1,
            2,
            &[0x11, 0x11, 0x11, 0x11, 0x22, 0x22, 0x22, 0x22],
        );
        let d = prepare(&t, false).unwrap();
        assert_eq!(d.len(), 54 + 8);
        assert_eq!(&d[0..2], b"BM");
        assert_eq!(u32_at(&d, 2), 62);
        assert_eq!(u32_at(&d, 6), 0);
        assert_eq!(u32_at(&d, 10), 54);
        assert_eq!(u32_at(&d, 14), 40);
        assert_eq!(u32_at(&d, 18), 1);
        assert_eq!(u32_at(&d, 22), 2);
        assert_eq!(&d[26..30], &[1, 0, 32, 0]);
        assert_eq!(u32_at(&d, 30), 0);
        assert_eq!(u32_at(&d, 34), 8);
        assert_eq!(u32_at(&d, 38), 2835);
        assert_eq!(u32_at(&d, 42), 2835);
        assert_eq!(u32_at(&d, 46), 0);
        assert_eq!(u32_at(&d, 50), 0);
        assert_eq!(&d[54..], &[0x22, 0x22, 0x22, 0x22, 0x11, 0x11, 0x11, 0x11]);
    }

    #[test]
    fn bmp_16bit_is_bottom_up() {
        let data = [
            0x00, 0xf8, 0x1f, 0x00, 0xe0, 0x07, // red, blue, green
            0xff, 0xff, 0x00, 0x00, 0xff, 0xff, // white, black, white
        ];
        let d = prepare(&tex(GR_RGB, 3, 2, &data), false).unwrap();
        assert_eq!(d.len(), 54 + 24);
        assert_eq!(
            &d[54..],
            &[
                0xff, 0xff, 0xff, 0xff, 0x00, 0x00, 0x00, 0xff, 0xff, 0xff, 0xff, 0xff, //
                0x00, 0x00, 0xff, 0xff, 0xff, 0x00, 0x00, 0xff, 0x00, 0xff, 0x00, 0xff,
            ]
        );
    }

    #[test]
    fn bmp_v5_header() {
        let d = prepare(&tex(GR_RGBA8, 1, 1, &[1, 2, 3, 4]), true).unwrap();
        assert_eq!(d.len(), 138 + 4);
        assert_eq!(u32_at(&d, 2), 142);
        assert_eq!(u32_at(&d, 10), 138);
        assert_eq!(u32_at(&d, 14), 124);
        assert_eq!(u32_at(&d, 30), 3);
        assert_eq!(u32_at(&d, 34), 4);
        assert_eq!(u32_at(&d, 54), 0x00ff_0000);
        assert_eq!(u32_at(&d, 58), 0x0000_ff00);
        assert_eq!(u32_at(&d, 62), 0x0000_00ff);
        assert_eq!(u32_at(&d, 66), 0xff00_0000);
        assert_eq!(&d[70..74], b"BGRs");
        assert_eq!(u32_at(&d, 82), 0xfc1e_b854);
        assert_eq!(u32_at(&d, 94), 0xfc66_6666);
        assert_eq!(u32_at(&d, 106), 0xff28_f5c4);
        assert_eq!(u32_at(&d, 110), 0);
        assert_eq!(u32_at(&d, 118), 0);
        assert_eq!(u32_at(&d, 122), 4);
        assert_eq!(u32_at(&d, 126), 4);
        assert_eq!(u32_at(&d, 130), 4);
        assert_eq!(u32_at(&d, 134), 0);
        assert_eq!(&d[138..], &[3, 2, 1, 4]);
    }

    #[test]
    fn zero_dimensions() {
        for (width, height) in [(0, 5), (5, 0), (0, 0), (u32::MAX, 0), (0, u32::MAX)] {
            for format in [GR_RGBA8, GR_RGB] {
                let t = tex(format | GR_TEXFMT_GZ, width, height, &zlib(&[]));
                let d = prepare(&t, false).unwrap();
                assert_eq!(d.len(), 54);
                assert_eq!(u32_at(&d, 18), width);
                assert_eq!(u32_at(&d, 22), height);
            }
        }
    }

    #[test]
    fn gz_texture_is_decompressed() {
        let t = tex(GR_RGBA4 | GR_TEXFMT_GZ, 1, 1, &zlib(&[0x34, 0x12]));
        assert_eq!(prepare(&t, true).unwrap()[138..], [0x33, 0x22, 0x11, 0x44]);
    }

    #[test]
    fn gz_wrong_size_is_rejected() {
        for len in [3, 5, 8192] {
            let t = tex(GR_RGBA8 | GR_TEXFMT_GZ, 1, 1, &zlib(&vec![0; len]));
            assert_eq!(error(&t, false), "Decompressed file has wrong filesize");
        }
        let out = decompress(&zlib(&vec![0; 4 * 1024 * 1024]), 16);
        assert_eq!(
            out.unwrap_err().to_string(),
            "Decompressed file has wrong filesize"
        );
    }

    #[test]
    fn gz_large_texture_is_decompressed() {
        let raw: Vec<u8> = (0..200_000u32).map(|i| (i * 7 % 251) as u8).collect();
        assert_eq!(decompress(&zlib(&raw), raw.len()).unwrap(), raw);

        let mut z = zlib(&raw);
        z.truncate(z.len() / 2);
        assert_eq!(
            decompress(&z, raw.len()).unwrap_err().to_string(),
            "Failure during decompressing"
        );
    }

    #[test]
    fn gz_trailing_data_is_ignored() {
        let mut z = zlib(&[1, 2, 3, 4]);
        z.extend_from_slice(b"trailing");
        assert_eq!(decompress(&z, 4).unwrap(), [1, 2, 3, 4]);
    }

    #[test]
    fn gz_short_stream_for_huge_texture_is_rejected() {
        let out = decompress(&zlib(&[1, 2, 3, 4]), u32::MAX as usize);
        assert_eq!(
            out.unwrap_err().to_string(),
            "Decompressed file has wrong filesize"
        );
    }

    #[test]
    fn gz_corrupt_is_rejected() {
        let mut z = zlib(&[1, 2, 3, 4]);
        z.truncate(z.len() - 3);
        for data in [&z[..], b"garbage", b""] {
            let t = tex(GR_RGBA8 | GR_TEXFMT_GZ, 1, 1, data);
            assert_eq!(error(&t, false), "Failure during decompressing");
        }

        // Two matches with distance 1 at the start of the output.
        let far = [
            0x78, 0x9c, 0x83, 0x01, 0x18, 0x00, 0x00, 0x00, 0x10, 0x00, 0x01,
        ];
        let t = tex(GR_RGBA8 | GR_TEXFMT_GZ, 2, 2, &far);
        assert_eq!(error(&t, false), "Failure during decompressing");
    }

    #[test]
    fn wrong_size_is_rejected() {
        for len in [7, 9] {
            let t = tex(GR_RGB, 2, 2, &vec![0; len]);
            assert_eq!(
                error(&t, false),
                "Expected size of file is not the actual file size"
            );
        }
    }

    #[test]
    fn unsupported_formats() {
        assert_eq!(error(&tex(0, 1, 1, &[0]), false), "Unsupported format 0");
        assert_eq!(
            error(&tex(0x80e1, 1, 1, &[0; 4]), false),
            "Unsupported format 0x80e1"
        );
        assert_eq!(
            error(&tex(0x1234 | GR_TEXFMT_GZ, 1, 1, &[0]), false),
            "Unsupported format 0x80001234"
        );
    }

    #[test]
    fn too_large_before_decompressing() {
        // The 16 bit data still fits in 4 GiB, the BMP does not.
        let t = tex(GR_RGB | GR_TEXFMT_GZ, 0x8000, 0x8000, b"not zlib");
        assert_eq!(error(&t, false), "Too large texture for bmp export");

        let t = tex(GR_RGBA8, u32::MAX, u32::MAX, &[]);
        assert_eq!(error(&t, false), "Too large texture for bmp export");

        // 0x3fff_fff0 pixels fit in a BMP with V3 header, but not with V5.
        let t = tex(GR_RGBA8, 0x3fff_fff0, 1, &[]);
        assert_eq!(
            error(&t, false),
            "Expected size of file is not the actual file size"
        );
        assert_eq!(error(&t, true), "Too large texture for bmp export");
    }
}
