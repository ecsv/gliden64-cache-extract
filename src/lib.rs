// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: Sven Eckelmann <sven@narfation.org>

//! GLideN64 TexCache extraction tool for debugging.

pub mod cli;
pub mod config;
pub mod convert;
pub mod error;
pub mod input;
pub mod tar;
pub mod texture;

use crate::error::{Context, Error, Result};
use crate::input::CacheReader;
use crate::texture::Texture;
use std::io::{Read, Write};

/// Formats like C's "%#x": no prefix for zero.
pub struct CHex(pub u64);

impl std::fmt::Display for CHex {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.0 == 0 {
            f.write_str("0")
        } else {
            write!(f, "{:#x}", self.0)
        }
    }
}

fn describe_texture(tex: &Texture) -> String {
    format!(
        "File header:\n\
         \tchecksum: 0x{:016X}\n\
         \twidth: {}\n\
         \theight: {}\n\
         \tformat: {}\n\
         \ttexture_format: {}\n\
         \tpixel_type: {}\n\
         \tis_hires_tex: {}\n\
         \tsize: {}\n\n",
        tex.checksum,
        tex.width,
        tex.height,
        CHex(tex.format.into()),
        CHex(tex.texture_format.into()),
        CHex(tex.pixel_type.into()),
        tex.is_hires_tex,
        tex.size,
    )
}

/// Name of the file in the tarball, in the Glide64 hires texture style.
pub fn file_name(prefix: &[u8], checksum: u64) -> Vec<u8> {
    let low = checksum as u32;
    let high = (checksum >> 32) as u32;
    let suffix = if high != 0 {
        format!("#{low:08X}#3#0#{high:08X}_ciByRGBA.bmp")
    } else {
        format!("#{low:08X}#3#0_all.bmp")
    };

    let mut name = prefix.to_vec();
    name.extend_from_slice(suffix.as_bytes());
    name
}

/// Converts a texture cache read from `input` into a tarball on `output`.
/// Diagnostics are written to `log`. A failing log does not stop the
/// conversion.
pub fn run<R: Read, W: Write, L: Write>(
    opts: &cli::Options,
    input: R,
    show_offset: bool,
    mut output: W,
    log: &mut L,
) -> Result<()> {
    let mut reader = CacheReader::new(input);

    let config = reader.read_u32().context("Failed to read config header")?;
    if opts.verbose >= 1 {
        let _ = write!(log, "{}", config::describe(config, opts.input_type));
    }
    let unknown = config::unknown_bits(config, opts.input_type);
    if unknown != 0 {
        let _ = writeln!(
            log,
            "Warning: Unknown bits {unknown:#x} set in config field"
        );
    }

    if config::is_texstream(config) {
        return Err(Error::new(
            "TexStream format not supported, please use gliden64-texstream-extract",
        ));
    }

    loop {
        let offset = reader.position();
        let Some(mut tex) = reader.read_header()? else {
            break;
        };

        if opts.verbose >= 2 {
            if show_offset {
                let _ = writeln!(log, "Offset: {}", CHex(offset));
            }
            let _ = write!(log, "{}", describe_texture(&tex));
        }

        reader.read_content(&mut tex)?;

        let image = if tex.size == 0 {
            Err(Error::new("Invalid filesize"))
        } else {
            convert::prepare(&tex, opts.bitmapv5)
        };
        let image = match image.context("Failed to prepare file for export") {
            Ok(image) => image,
            Err(e) if opts.ignore_error => {
                let _ = writeln!(log, "{e}");
                continue;
            }
            Err(e) => return Err(e),
        };

        let name = file_name(opts.prefix.as_encoded_bytes(), tex.checksum);
        tar::write_entry(&mut output, &name, &image)
            .map_err(Error::from)
            .context("Could not write file content")?;
    }

    tar::write_end(&mut output)
        .and_then(|()| output.flush())
        .map_err(Error::from)
        .context("Failed to write EOF tar records")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        assert_eq!(
            file_name(b"GAME", 0x0000_0000_dead_beef),
            b"GAME#DEADBEEF#3#0_all.bmp"
        );
        assert_eq!(
            file_name(b"", 0x0012_3456_0000_00ab),
            b"#000000AB#3#0#00123456_ciByRGBA.bmp"
        );
    }

    #[test]
    fn hex_like_c() {
        assert_eq!(CHex(0).to_string(), "0");
        assert_eq!(CHex(0x8000_8058).to_string(), "0x80008058");
    }

    #[test]
    fn texture_description() {
        let tex = Texture {
            checksum: 0xab,
            width: 3,
            height: 4,
            format: 0x8058,
            texture_format: 0,
            pixel_type: 0x1401,
            is_hires_tex: 0,
            size: 48,
            data: Vec::new(),
        };
        assert_eq!(
            describe_texture(&tex),
            "File header:\n\
             \tchecksum: 0x00000000000000AB\n\
             \twidth: 3\n\
             \theight: 4\n\
             \tformat: 0x8058\n\
             \ttexture_format: 0\n\
             \tpixel_type: 0x1401\n\
             \tis_hires_tex: 0\n\
             \tsize: 48\n\
             \n"
        );
    }
}
