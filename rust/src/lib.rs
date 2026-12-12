use std::error::Error;
use std::fs::{self, File};
use std::io::{BufReader, BufWriter};
use std::path::Path;

use png::{BitDepth, ColorType, Compression, Decoder, Encoder};

const ZSTD_MAGIC: [u8; 4] = [0x28, 0xB5, 0x2F, 0xFD];
const DEFAULT_ZSTD_LEVEL: i32 = 19;

/// Pixel arrangement used when packing bytes into a PNG image.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PixelLayout {
    /// Near-square 2D image grid.
    Square,
    /// 1-dimensional strip with `height = 1` pixel and varying `width`.
    Line1D,
}

/// Color channel layout used per pixel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PixelFormat {
    /// 3 bytes per pixel (`R, G, B`).
    Rgb,
    /// 4 bytes per pixel (`R, G, B, A`).
    Rgba,
}

impl PixelFormat {
    pub const fn bytes_per_pixel(self) -> usize {
        match self {
            PixelFormat::Rgb => 3,
            PixelFormat::Rgba => 4,
        }
    }

    const fn color_type(self) -> ColorType {
        match self {
            PixelFormat::Rgb => ColorType::Rgb,
            PixelFormat::Rgba => ColorType::Rgba,
        }
    }
}

/// Summary statistics returned after encoding a text file into a PNG image.
#[derive(Debug, Clone, PartialEq)]
pub struct EncodeStats {
    pub input_bytes: usize,
    pub zstd_bytes: usize,
    pub width: u32,
    pub height: u32,
    pub output_png_bytes: u64,
}

/// Summary statistics returned after decoding a PNG image back into text.
#[derive(Debug, Clone, PartialEq)]
pub struct DecodeStats {
    pub width: u32,
    pub height: u32,
    pub recovered_bytes: usize,
}

/// Computes the smallest near-square `(width, height)` dimensions that can hold
/// `payload_len` bytes at `bytes_per_pixel` bytes per pixel.
pub fn closest_square_dims(payload_len: usize, bytes_per_pixel: usize) -> (u32, u32) {
    if payload_len == 0 {
        return (1, 1);
    }

    let bpp = bytes_per_pixel.max(1);
    let pixels_needed = payload_len.div_ceil(bpp);
    let width = (pixels_needed as f64).sqrt().ceil() as usize;
    let height = pixels_needed.div_ceil(width);

    (width as u32, height as u32)
}

/// Computes 1-dimensional `(width, 1)` dimensions that can hold `payload_len`
/// bytes at `bytes_per_pixel` bytes per pixel.
pub fn line_1d_dims(payload_len: usize, bytes_per_pixel: usize) -> (u32, u32) {
    if payload_len == 0 {
        return (1, 1);
    }

    let bpp = bytes_per_pixel.max(1);
    let pixels_needed = payload_len.div_ceil(bpp);
    (pixels_needed as u32, 1)
}

/// Packs raw bytes into a pixel buffer using the specified [`PixelLayout`] and
/// [`PixelFormat`], padding any unused trailing channels with `0`.
pub fn bytes_to_pixels(
    payload: &[u8],
    layout: PixelLayout,
    format: PixelFormat,
) -> (u32, u32, Vec<u8>) {
    let bpp = format.bytes_per_pixel();
    let (width, height) = match layout {
        PixelLayout::Square => closest_square_dims(payload.len(), bpp),
        PixelLayout::Line1D => line_1d_dims(payload.len(), bpp),
    };
    let total_channels = (width as usize) * (height as usize) * bpp;
    let mut pixels = vec![0u8; total_channels];
    pixels[..payload.len()].copy_from_slice(payload);
    (width, height, pixels)
}

/// Packs raw bytes into an RGB pixel buffer (`R, G, B` per pixel) using the
/// specified [`PixelLayout`], padding any unused trailing channels with `0`.
pub fn bytes_to_rgb_pixels_with_layout(
    payload: &[u8],
    layout: PixelLayout,
) -> (u32, u32, Vec<u8>) {
    bytes_to_pixels(payload, layout, PixelFormat::Rgb)
}

/// Packs raw bytes into a near-square RGB pixel buffer (`R, G, B` per pixel),
/// padding any unused trailing channels in the final pixel(s) with `0`.
pub fn bytes_to_rgb_pixels(payload: &[u8]) -> (u32, u32, Vec<u8>) {
    bytes_to_pixels(payload, PixelLayout::Square, PixelFormat::Rgb)
}

/// Extracts raw bytes from a v0.1.0 unframed pixel channel buffer by trimming
/// trailing `0` padding bytes added to fill the image grid.
pub fn pixels_to_bytes(pixels: &[u8]) -> Vec<u8> {
    let end = pixels
        .iter()
        .rposition(|&b| b != 0)
        .map_or(0, |idx| idx + 1);
    pixels[..end].to_vec()
}

/// Compresses `payload` with Zstandard, prefixes a 4-byte little-endian length,
/// and packs the resulting bytes into a pixel buffer with the given layout and format.
pub fn compress_and_pack_pixels_with_options(
    payload: &[u8],
    zstd_level: i32,
    layout: PixelLayout,
    format: PixelFormat,
) -> Result<(usize, u32, u32, Vec<u8>), Box<dyn Error>> {
    let compressed = zstd::stream::encode_all(payload, zstd_level)?;
    let zstd_len = u32::try_from(compressed.len())
        .map_err(|_| "Compressed payload exceeds 4 GiB limit")?;

    let mut framed = Vec::with_capacity(4 + compressed.len());
    framed.extend_from_slice(&zstd_len.to_le_bytes());
    framed.extend_from_slice(&compressed);

    let (width, height, pixels) = bytes_to_pixels(&framed, layout, format);
    Ok((compressed.len(), width, height, pixels))
}

/// Compresses `payload` with Zstandard, prefixes a 4-byte little-endian length,
/// and packs the resulting bytes into an RGB pixel buffer with the given layout.
pub fn compress_and_pack_pixels_with_layout(
    payload: &[u8],
    zstd_level: i32,
    layout: PixelLayout,
) -> Result<(usize, u32, u32, Vec<u8>), Box<dyn Error>> {
    compress_and_pack_pixels_with_options(payload, zstd_level, layout, PixelFormat::Rgb)
}

/// Compresses `payload` with Zstandard, prefixes a 4-byte little-endian length,
/// and packs the resulting bytes into a near-square RGB pixel buffer.
pub fn compress_and_pack_pixels(
    payload: &[u8],
    zstd_level: i32,
) -> Result<(usize, u32, u32, Vec<u8>), Box<dyn Error>> {
    compress_and_pack_pixels_with_options(
        payload,
        zstd_level,
        PixelLayout::Square,
        PixelFormat::Rgb,
    )
}

/// Unpacks an RGB/RGBA pixel buffer. Automatically detects v0.2.0 Zstandard-framed
/// payloads (`[u32_le len][zstd frame]`) and falls back to v0.1.0 raw ASCII pixels.
pub fn unpack_and_decompress_pixels(raw_pixels: &[u8]) -> Result<Vec<u8>, Box<dyn Error>> {
    if raw_pixels.len() >= 8 && raw_pixels[4..8] == ZSTD_MAGIC {
        let len = u32::from_le_bytes(raw_pixels[0..4].try_into().unwrap()) as usize;
        let end = 4usize
            .checked_add(len)
            .ok_or("Invalid compressed payload length")?;
        if end > raw_pixels.len() {
            return Err("Truncated zstd payload in PNG pixel data".into());
        }
        let decompressed = zstd::stream::decode_all(&raw_pixels[4..end])?;
        return Ok(decompressed);
    }

    Ok(pixels_to_bytes(raw_pixels))
}

/// Encodes a text file's bytes with Zstandard and packs them into a PNG image
/// using the specified [`PixelLayout`] and [`PixelFormat`].
pub fn encode_file_with_options(
    input_path: &Path,
    output_path: &Path,
    layout: PixelLayout,
    format: PixelFormat,
) -> Result<EncodeStats, Box<dyn Error>> {
    let payload = fs::read(input_path)?;
    let (zstd_bytes, width, height, pixels) =
        compress_and_pack_pixels_with_options(&payload, DEFAULT_ZSTD_LEVEL, layout, format)?;

    if let Some(parent) = output_path.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent)?;
    }

    let file = File::create(output_path)?;
    let writer = BufWriter::new(file);

    let mut encoder = Encoder::new(writer, width, height);
    encoder.set_color(format.color_type());
    encoder.set_depth(BitDepth::Eight);
    encoder.set_compression(Compression::Best);

    let mut png_writer = encoder.write_header()?;
    png_writer.write_image_data(&pixels)?;
    png_writer.finish()?;

    let output_png_bytes = fs::metadata(output_path)?.len();

    Ok(EncodeStats {
        input_bytes: payload.len(),
        zstd_bytes,
        width,
        height,
        output_png_bytes,
    })
}

/// Encodes a text file's bytes with Zstandard into an RGB PNG image
/// using the specified [`PixelLayout`].
pub fn encode_file_with_layout(
    input_path: &Path,
    output_path: &Path,
    layout: PixelLayout,
) -> Result<EncodeStats, Box<dyn Error>> {
    encode_file_with_options(input_path, output_path, layout, PixelFormat::Rgb)
}

/// Encodes a text file's bytes with Zstandard into a near-square RGB PNG image.
pub fn encode_file(input_path: &Path, output_path: &Path) -> Result<EncodeStats, Box<dyn Error>> {
    encode_file_with_options(input_path, output_path, PixelLayout::Square, PixelFormat::Rgb)
}

/// Encodes a text file's bytes with Zstandard into a 1-dimensional (`height = 1`) RGB PNG image.
pub fn encode_file_1d(input_path: &Path, output_path: &Path) -> Result<EncodeStats, Box<dyn Error>> {
    encode_file_with_options(input_path, output_path, PixelLayout::Line1D, PixelFormat::Rgb)
}

fn decode_file_internal(
    input_path: &Path,
    output_path: &Path,
    require_1d: bool,
) -> Result<DecodeStats, Box<dyn Error>> {
    let file = File::open(input_path)?;
    let decoder = Decoder::new(BufReader::new(file));
    let mut reader = decoder.read_info()?;

    let mut buf = vec![0u8; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf)?;

    if require_1d && info.height != 1 {
        return Err(format!(
            "Expected a 1D PNG (height = 1), but found {}x{}.",
            info.width, info.height
        )
        .into());
    }

    if info.bit_depth != BitDepth::Eight
        || !matches!(info.color_type, ColorType::Rgb | ColorType::Rgba)
    {
        return Err(format!(
            "Unsupported PNG format: {:?} ({:?}). Expected 8-bit RGB or RGBA.",
            info.color_type, info.bit_depth
        )
        .into());
    }

    let raw_pixels = &buf[..info.buffer_size()];
    let recovered = unpack_and_decompress_pixels(raw_pixels)?;

    if let Some(parent) = output_path.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent)?;
    }
    fs::write(output_path, &recovered)?;

    Ok(DecodeStats {
        width: info.width,
        height: info.height,
        recovered_bytes: recovered.len(),
    })
}

/// Decodes an RGB (or RGBA) PNG image (2D or 1D) back into the original text file.
pub fn decode_file(input_path: &Path, output_path: &Path) -> Result<DecodeStats, Box<dyn Error>> {
    decode_file_internal(input_path, output_path, false)
}

/// Decodes a 1-dimensional (`height = 1`) RGB/RGBA PNG image back into the original text file.
pub fn decode_file_1d(input_path: &Path, output_path: &Path) -> Result<DecodeStats, Box<dyn Error>> {
    decode_file_internal(input_path, output_path, true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_path(name: &str) -> std::path::PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("pxcomprezz_{}_{}", nanos, name))
    }

    #[test]
    fn test_closest_square_dims() {
        assert_eq!(closest_square_dims(0, 3), (1, 1));
        assert_eq!(closest_square_dims(1, 3), (1, 1));
        assert_eq!(closest_square_dims(3, 3), (1, 1));
        assert_eq!(closest_square_dims(4, 3), (2, 1));
        assert_eq!(closest_square_dims(12, 3), (2, 2));
        assert_eq!(closest_square_dims(13, 3), (3, 2));
        assert_eq!(closest_square_dims(16, 4), (2, 2));
    }

    #[test]
    fn test_line_1d_dims() {
        assert_eq!(line_1d_dims(0, 3), (1, 1));
        assert_eq!(line_1d_dims(1, 3), (1, 1));
        assert_eq!(line_1d_dims(3, 3), (1, 1));
        assert_eq!(line_1d_dims(4, 3), (2, 1));
        assert_eq!(line_1d_dims(10, 3), (4, 1));
        assert_eq!(line_1d_dims(10, 4), (3, 1));
    }

    #[test]
    fn test_raw_v1_rgb_backward_compat() {
        let input = b"Hello";
        let (w, h, pixels) = bytes_to_rgb_pixels(input);
        assert_eq!((w, h), (2, 1));
        assert_eq!(pixels, vec![b'H', b'e', b'l', b'l', b'o', 0]);

        let recovered = unpack_and_decompress_pixels(&pixels).unwrap();
        assert_eq!(recovered, input);
    }

    #[test]
    fn test_zstd_pack_and_unpack_with_trailing_nulls() {
        let input = b"Hello\0\0\0";
        let (_, _, _, pixels) = compress_and_pack_pixels(input, DEFAULT_ZSTD_LEVEL).unwrap();
        let recovered = unpack_and_decompress_pixels(&pixels).unwrap();
        assert_eq!(recovered, input);
    }

    #[test]
    fn test_encode_decode_roundtrip_various_lengths() {
        let samples = [
            "",
            "A",
            "AB",
            "ABC",
            "Hello, PxComprezz v0.2.0!\nLine 2 with symbols: !@#$%^&*()_+-=[]{}|;':\",./<>?",
        ];

        for (i, sample) in samples.iter().enumerate() {
            let src = temp_path(&format!("src_{}.txt", i));
            let png = temp_path(&format!("img_{}.png", i));
            let dst = temp_path(&format!("dst_{}.txt", i));

            fs::write(&src, sample.as_bytes()).unwrap();
            let enc = encode_file(&src, &png).unwrap();
            let dec = decode_file(&png, &dst).unwrap();

            let recovered = fs::read_to_string(&dst).unwrap();
            assert_eq!(recovered, *sample);
            assert_eq!(enc.input_bytes, sample.len());
            assert_eq!(dec.recovered_bytes, sample.len());

            let _ = fs::remove_file(&src);
            let _ = fs::remove_file(&png);
            let _ = fs::remove_file(&dst);
        }
    }

    #[test]
    fn test_encode_decode_1d_roundtrip() {
        let sample = "1D pixel strip test! ".repeat(50);
        let src = temp_path("src_1d.txt");
        let png = temp_path("img_1d.png");
        let dst = temp_path("dst_1d.txt");

        fs::write(&src, sample.as_bytes()).unwrap();
        let enc = encode_file_1d(&src, &png).unwrap();
        assert_eq!(enc.height, 1);
        assert!(enc.width > 1);

        let dec = decode_file_1d(&png, &dst).unwrap();
        assert_eq!(dec.height, 1);
        assert_eq!(dec.width, enc.width);

        let recovered = fs::read_to_string(&dst).unwrap();
        assert_eq!(recovered, sample);

        let _ = fs::remove_file(&src);
        let _ = fs::remove_file(&png);
        let _ = fs::remove_file(&dst);
    }

    #[test]
    fn test_encode_decode_rgba_2d_and_1d_roundtrip() {
        let sample = "RGBA 4-channel pixel packing test! ".repeat(60);
        let src = temp_path("src_rgba.txt");
        let png_2d = temp_path("img_rgba_2d.png");
        let dst_2d = temp_path("dst_rgba_2d.txt");
        let png_1d = temp_path("img_rgba_1d.png");
        let dst_1d = temp_path("dst_rgba_1d.txt");

        fs::write(&src, sample.as_bytes()).unwrap();

        let enc_2d =
            encode_file_with_options(&src, &png_2d, PixelLayout::Square, PixelFormat::Rgba)
                .unwrap();
        let dec_2d = decode_file(&png_2d, &dst_2d).unwrap();
        assert_eq!(dec_2d.width, enc_2d.width);
        assert_eq!(dec_2d.height, enc_2d.height);
        assert_eq!(fs::read_to_string(&dst_2d).unwrap(), sample);

        let enc_1d =
            encode_file_with_options(&src, &png_1d, PixelLayout::Line1D, PixelFormat::Rgba)
                .unwrap();
        assert_eq!(enc_1d.height, 1);
        let dec_1d = decode_file_1d(&png_1d, &dst_1d).unwrap();
        assert_eq!(dec_1d.width, enc_1d.width);
        assert_eq!(fs::read_to_string(&dst_1d).unwrap(), sample);

        let _ = fs::remove_file(&src);
        let _ = fs::remove_file(&png_2d);
        let _ = fs::remove_file(&dst_2d);
        let _ = fs::remove_file(&png_1d);
        let _ = fs::remove_file(&dst_1d);
    }
}
