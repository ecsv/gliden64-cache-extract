// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: Sven Eckelmann <sven@narfation.org>

//! Decoding of the config header at the start of a cache file.

use std::fmt::Write;

const HIRESTEXTURES_MASK: u32 = 0x000f_0000;
const NO_HIRESTEXTURES: u32 = 0x0000_0000;
const RICE_HIRESTEXTURES: u32 = 0x0002_0000;

const TILE_HIRESTEX: u32 = 0x0400_0000;
const FORCE16BPP_HIRESTEX: u32 = 0x1000_0000;
const GZ_HIRESTEXCACHE: u32 = 0x0080_0000;
const LET_TEXARTISTS_FLY: u32 = 0x4000_0000;

const FILTER_MASK: u32 = 0x0000_00ff;
const NO_FILTER: u32 = 0x0000_0000;
const SMOOTH_FILTER_1: u32 = 0x0000_0001;
const SMOOTH_FILTER_2: u32 = 0x0000_0002;
const SMOOTH_FILTER_3: u32 = 0x0000_0003;
const SMOOTH_FILTER_4: u32 = 0x0000_0004;
const SHARP_FILTER_1: u32 = 0x0000_0010;
const SHARP_FILTER_2: u32 = 0x0000_0020;

const ENHANCEMENT_MASK: u32 = 0x0000_0f00;
const NO_ENHANCEMENT: u32 = 0x0000_0000;
const X2_ENHANCEMENT: u32 = 0x0000_0100;
const X2SAI_ENHANCEMENT: u32 = 0x0000_0200;
const HQ2X_ENHANCEMENT: u32 = 0x0000_0300;
const LQ2X_ENHANCEMENT: u32 = 0x0000_0400;
const HQ4X_ENHANCEMENT: u32 = 0x0000_0500;
const HQ2XS_ENHANCEMENT: u32 = 0x0000_0600;
const LQ2XS_ENHANCEMENT: u32 = 0x0000_0700;
const BRZ2X_ENHANCEMENT: u32 = 0x0000_0800;
const BRZ3X_ENHANCEMENT: u32 = 0x0000_0900;
const BRZ4X_ENHANCEMENT: u32 = 0x0000_0a00;
const BRZ5X_ENHANCEMENT: u32 = 0x0000_0b00;

const FORCE16BPP_TEX: u32 = 0x2000_0000;
const GZ_TEXCACHE: u32 = 0x0040_0000;

const FILE_CACHE_MASK: u32 = 0x0030_0000;
const FILE_TEXCACHE: u32 = 0x0010_0000;
const FILE_HIRESTEXCACHE: u32 = 0x0020_0000;

const HIRES_BITS: u32 = HIRESTEXTURES_MASK
    | TILE_HIRESTEX
    | FORCE16BPP_HIRESTEX
    | GZ_HIRESTEXCACHE
    | LET_TEXARTISTS_FLY
    | FILE_CACHE_MASK;
const TEX_BITS: u32 =
    FILTER_MASK | ENHANCEMENT_MASK | FORCE16BPP_TEX | GZ_TEXCACHE | FILE_CACHE_MASK;

const UNSUPPORTED: &str = "set to an unsupported format";

/// Kind of cache file, selects which config bits are valid. Without a
/// known kind, the bits of both kinds are valid.
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum InputType {
    Hires,
    Tex,
}

fn valid_bits(input_type: Option<InputType>) -> u32 {
    match input_type {
        None => HIRES_BITS | TEX_BITS,
        Some(InputType::Hires) => HIRES_BITS,
        Some(InputType::Tex) => TEX_BITS,
    }
}

/// Config bits which are not known for the given input type.
pub fn unknown_bits(config: u32, input_type: Option<InputType>) -> u32 {
    config & !valid_bits(input_type)
}

/// TexStream caches use a different layout and are not supported.
pub fn is_texstream(config: u32) -> bool {
    config & FILE_CACHE_MASK != 0
}

fn bool_str(config: u32, bit: u32) -> &'static str {
    if config & bit != 0 { "True" } else { "False" }
}

/// Human readable description of the config header in GLideN64 option terms.
pub fn describe(config: u32, input_type: Option<InputType>) -> String {
    let testbits = valid_bits(input_type);
    let has = |bits: u32| testbits & bits == bits;
    let mut out = String::from("Config Header:\n");

    if has(HIRESTEXTURES_MASK) {
        let s = match config & HIRESTEXTURES_MASK {
            NO_HIRESTEXTURES => "0",
            RICE_HIRESTEXTURES => "1",
            _ => UNSUPPORTED,
        };
        writeln!(out, "\ttxHiresEnable: {s}").unwrap();
    }

    for (bit, name) in [
        (TILE_HIRESTEX, "ghq_hirs_tile"),
        (FORCE16BPP_HIRESTEX, "txForce16bpp"),
        (GZ_HIRESTEXCACHE, "txCacheCompression"),
        (LET_TEXARTISTS_FLY, "txHiresFullAlphaChannel"),
    ] {
        if has(bit) {
            writeln!(out, "\t{name}: {}", bool_str(config, bit)).unwrap();
        }
    }

    if has(FILTER_MASK) {
        let s = match config & FILTER_MASK {
            NO_FILTER => "0",
            SMOOTH_FILTER_1 => "1",
            SMOOTH_FILTER_2 => "2",
            SMOOTH_FILTER_3 => "3",
            SMOOTH_FILTER_4 => "4",
            SHARP_FILTER_1 => "5",
            SHARP_FILTER_2 => "6",
            _ => UNSUPPORTED,
        };
        writeln!(out, "\ttxFilterMode: {s}").unwrap();
    }

    if has(ENHANCEMENT_MASK) {
        let s = match config & ENHANCEMENT_MASK {
            NO_ENHANCEMENT => "0",
            X2_ENHANCEMENT => "2",
            X2SAI_ENHANCEMENT => "3",
            HQ2X_ENHANCEMENT => "4",
            HQ2XS_ENHANCEMENT => "5",
            LQ2X_ENHANCEMENT => "6",
            LQ2XS_ENHANCEMENT => "7",
            HQ4X_ENHANCEMENT => "8",
            BRZ2X_ENHANCEMENT => "9",
            BRZ3X_ENHANCEMENT => "10",
            BRZ4X_ENHANCEMENT => "11",
            BRZ5X_ENHANCEMENT => "12",
            _ => UNSUPPORTED,
        };
        writeln!(out, "\ttxEnhancementMode: {s}").unwrap();
    }

    for (bit, name) in [
        (FORCE16BPP_TEX, "txForce16bpp"),
        (GZ_TEXCACHE, "txCacheCompression"),
    ] {
        if has(bit) {
            writeln!(out, "\t{name}: {}", bool_str(config, bit)).unwrap();
        }
    }

    if has(FILE_CACHE_MASK) {
        let s = match config & FILE_CACHE_MASK {
            FILE_TEXCACHE => "texstream",
            FILE_HIRESTEXCACHE => "hirestexstream",
            _ => "memory cache",
        };
        writeln!(out, "\tFileCache: {s}").unwrap();
    }

    out.push('\n');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_bits_depend_on_type() {
        let tex_bit = SMOOTH_FILTER_1;
        let hires_bit = TILE_HIRESTEX;

        assert_eq!(unknown_bits(tex_bit | hires_bit, None), 0);
        assert_eq!(
            unknown_bits(tex_bit | hires_bit, Some(InputType::Tex)),
            hires_bit
        );
        assert_eq!(
            unknown_bits(tex_bit | hires_bit, Some(InputType::Hires)),
            tex_bit
        );
        assert_eq!(unknown_bits(FILE_TEXCACHE, Some(InputType::Tex)), 0);
        assert_eq!(unknown_bits(FILE_HIRESTEXCACHE, Some(InputType::Hires)), 0);
    }

    #[test]
    fn bits_like_c() {
        assert_eq!(unknown_bits(!0, None), 0x8b00_f000);
        assert_eq!(unknown_bits(!0, Some(InputType::Hires)), 0xab40_ffff);
        assert_eq!(unknown_bits(!0, Some(InputType::Tex)), 0xdf8f_f000);

        for (config, line) in [
            (0x0000_0000, "txHiresEnable: 0"),
            (0x0002_0000, "txHiresEnable: 1"),
            (0x0400_0000, "ghq_hirs_tile: True"),
            (0x1000_0000, "txForce16bpp: True"),
            (0x0080_0000, "txCacheCompression: True"),
            (0x4000_0000, "txHiresFullAlphaChannel: True"),
            (0x0000_0000, "txFilterMode: 0"),
            (0x0000_0001, "txFilterMode: 1"),
            (0x0000_0002, "txFilterMode: 2"),
            (0x0000_0003, "txFilterMode: 3"),
            (0x0000_0004, "txFilterMode: 4"),
            (0x0000_0010, "txFilterMode: 5"),
            (0x0000_0020, "txFilterMode: 6"),
            (0x0000_0030, "txFilterMode: set to an unsupported format"),
            (0x0000_0000, "txEnhancementMode: 0"),
            (0x0000_0100, "txEnhancementMode: 2"),
            (0x0000_0200, "txEnhancementMode: 3"),
            (0x0000_0300, "txEnhancementMode: 4"),
            (0x0000_0400, "txEnhancementMode: 6"),
            (0x0000_0500, "txEnhancementMode: 8"),
            (0x0000_0600, "txEnhancementMode: 5"),
            (0x0000_0700, "txEnhancementMode: 7"),
            (0x0000_0800, "txEnhancementMode: 9"),
            (0x0000_0900, "txEnhancementMode: 10"),
            (0x0000_0a00, "txEnhancementMode: 11"),
            (0x0000_0b00, "txEnhancementMode: 12"),
            (0x2000_0000, "txForce16bpp: True"),
            (0x0040_0000, "txCacheCompression: True"),
            (0x0000_0000, "FileCache: memory cache"),
            (0x0010_0000, "FileCache: texstream"),
            (0x0020_0000, "FileCache: hirestexstream"),
            (0x0030_0000, "FileCache: memory cache"),
        ] {
            let s = describe(config, None);
            assert!(s.contains(&format!("\t{line}\n")), "{config:#x}: {s}");
        }
    }

    #[test]
    fn texstream_detection() {
        assert!(!is_texstream(0));
        assert!(!is_texstream(!FILE_CACHE_MASK));
        assert!(is_texstream(FILE_TEXCACHE));
        assert!(is_texstream(FILE_HIRESTEXCACHE));
        assert!(is_texstream(FILE_CACHE_MASK));
    }

    #[test]
    fn describe_hires() {
        let config = RICE_HIRESTEXTURES | TILE_HIRESTEX | LET_TEXARTISTS_FLY | FILE_HIRESTEXCACHE;
        assert_eq!(
            describe(config, Some(InputType::Hires)),
            "Config Header:\n\
             \ttxHiresEnable: 1\n\
             \tghq_hirs_tile: True\n\
             \ttxForce16bpp: False\n\
             \ttxCacheCompression: False\n\
             \ttxHiresFullAlphaChannel: True\n\
             \tFileCache: hirestexstream\n\
             \n"
        );
    }

    #[test]
    fn describe_tex() {
        let config = GZ_TEXCACHE | X2SAI_ENHANCEMENT | SMOOTH_FILTER_1;
        assert_eq!(
            describe(config, Some(InputType::Tex)),
            "Config Header:\n\
             \ttxFilterMode: 1\n\
             \ttxEnhancementMode: 3\n\
             \ttxForce16bpp: False\n\
             \ttxCacheCompression: True\n\
             \tFileCache: memory cache\n\
             \n"
        );
    }

    #[test]
    fn describe_unknown_lists_everything() {
        let text = describe(FORCE16BPP_HIRESTEX | FORCE16BPP_TEX | FILE_TEXCACHE, None);
        assert_eq!(text.lines().count(), 12);
        assert!(text.contains(
            "\ttxForce16bpp: True\n\ttxCacheCompression: False\n\ttxHiresFullAlphaChannel"
        ));
        assert!(text.contains(
            "\ttxForce16bpp: True\n\ttxCacheCompression: False\n\tFileCache: texstream\n"
        ));
    }

    #[test]
    fn describe_unsupported_values() {
        let unsupported = |config, t| describe(config, t).matches(UNSUPPORTED).count();

        assert_eq!(unsupported(0x0001_0000, Some(InputType::Hires)), 1);
        assert_eq!(unsupported(0x0003_0000, Some(InputType::Hires)), 1);
        assert_eq!(unsupported(0x0000_0005, Some(InputType::Tex)), 1);
        assert_eq!(unsupported(0x0000_0011, Some(InputType::Tex)), 1);
        assert_eq!(unsupported(0x0000_0c00, Some(InputType::Tex)), 1);
        assert_eq!(unsupported(0, None), 0);
    }
}
