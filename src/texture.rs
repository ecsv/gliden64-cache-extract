// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: Sven Eckelmann <sven@narfation.org>

//! Texture formats and the in-memory representation of one cache entry.

pub const GR_RGBA8: u32 = 0x8058;
pub const GR_RGB: u32 = 0x1907;
pub const GR_RGBA4: u32 = 0x8056;
pub const GR_RGB5_A1: u32 = 0x8057;
pub const GR_TEXFMT_GZ: u32 = 0x8000_0000;

/// One texture entry as stored in the cache file.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Texture {
    pub checksum: u64,
    pub width: u32,
    pub height: u32,
    pub format: u32,
    pub texture_format: u16,
    pub pixel_type: u16,
    pub is_hires_tex: u8,
    /// Size of the stored content, as given in the entry header.
    pub size: u32,
    pub data: Vec<u8>,
}
