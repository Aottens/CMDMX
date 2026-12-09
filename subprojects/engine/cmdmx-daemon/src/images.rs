//! FX-86: images from files. The daemon is the only crate with I/O, so the decoders live here;
//! the core only ever gets RGB pixels. Also the 64 x 64 thumbnails the snapshot carries (FX-90).

use cmdmx_core::image::{base64_encode, fit, Image};
use std::io::{Cursor, Read};

/// FX-86: a larger file is refused before it is decoded.
const MAX_BYTES: u64 = 4 * 1024 * 1024;

/// A decoded picture: the file's name without its extension, the size and 8-bit RGB pixels.
pub type Picture = (String, u32, u32, Vec<u8>);

/// FX-86: read a PNG or JPEG (by its content, not its extension) of at most 4 MB.
pub fn read(path: &str) -> Result<Picture, String> {
    let file = std::path::Path::new(path);
    let meta = std::fs::metadata(file).map_err(|e| format!("image {path}: {e}"))?;
    if !meta.is_file() {
        return Err(format!("image {path} is not a file"));
    }
    if meta.len() > MAX_BYTES {
        return Err(format!("image {path} is over 4 MB"));
    }
    // A file can grow after the check: never read more than the limit plus one byte.
    let mut bytes = Vec::new();
    Read::take(
        std::fs::File::open(file).map_err(|e| format!("image {path}: {e}"))?,
        MAX_BYTES + 1,
    )
    .read_to_end(&mut bytes)
    .map_err(|e| format!("image {path}: {e}"))?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err(format!("image {path} is over 4 MB"));
    }
    let (w, h, rgb) = if bytes.starts_with(b"\x89PNG") {
        png(&bytes)
    } else if bytes.starts_with(&[0xFF, 0xD8]) {
        jpeg(&bytes)
    } else {
        Err("not a PNG or JPEG".to_string())
    }
    .map_err(|why| format!("image {path}: {why}"))?;
    let name = file
        .file_stem()
        .map_or_else(|| "Image".into(), |s| s.to_string_lossy().into_owned());
    Ok((name, w, h, rgb))
}

fn png(bytes: &[u8]) -> Result<(u32, u32, Vec<u8>), String> {
    let mut decoder = png::Decoder::new(Cursor::new(bytes));
    // Palettes and low bit depths become 8-bit samples.
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().map_err(|e| e.to_string())?;
    let size = reader.output_buffer_size().ok_or("too large")?;
    let mut buf = vec![0; size];
    let info = reader.next_frame(&mut buf).map_err(|e| e.to_string())?;
    let data = buf.get(..info.buffer_size()).ok_or("short data")?;
    let rgb = match info.color_type {
        png::ColorType::Rgb => data.to_vec(),
        png::ColorType::Rgba => (data.as_chunks::<4>().0.iter())
            .flat_map(|p| p.iter().take(3).copied())
            .collect(),
        png::ColorType::Grayscale => data.iter().flat_map(|&g| [g; 3]).collect(),
        png::ColorType::GrayscaleAlpha => (data.as_chunks::<2>().0.iter())
            .filter_map(|p| p.first())
            .flat_map(|&g| [g; 3])
            .collect(),
        png::ColorType::Indexed => return Err("a palette image was not expanded".into()),
    };
    Ok((info.width, info.height, rgb))
}

fn jpeg(bytes: &[u8]) -> Result<(u32, u32, Vec<u8>), String> {
    use zune_jpeg::zune_core::{
        bytestream::ZCursor, colorspace::ColorSpace, options::DecoderOptions,
    };
    // A small file can still claim a huge picture: 8192 per side bounds the memory (192 MB).
    let options = DecoderOptions::default()
        .jpeg_set_out_colorspace(ColorSpace::RGB)
        .set_max_width(8192)
        .set_max_height(8192);
    let mut decoder = zune_jpeg::JpegDecoder::new_with_options(ZCursor::new(bytes), options);
    let rgb = decoder.decode().map_err(|e| format!("{e:?}"))?;
    let info = decoder.info().ok_or("no size")?;
    Ok((u32::from(info.width), u32::from(info.height), rgb))
}

/// FX-90: the image fitted into 64 x 64 as a PNG, base64; empty when it cannot be made.
pub fn thumbnail(image: &Image) -> String {
    let make = || -> Option<Vec<u8>> {
        let (w, h, rgb) = fit(
            u32::from(image.width),
            u32::from(image.height),
            &image.pixels,
            64,
        )?;
        let mut out = Vec::new();
        let mut encoder = png::Encoder::new(&mut out, u32::from(w), u32::from(h));
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().ok()?;
        writer.write_image_data(&rgb).ok()?;
        writer.finish().ok()?;
        Some(out)
    };
    make().map(|png| base64_encode(&png)).unwrap_or_default()
}
