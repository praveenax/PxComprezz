use std::error::Error;
use std::fs::{self, File};
use std::io::{BufReader, BufWriter};
use std::path::Path;

use png::{BitDepth, ColorType, Compression, Decoder, Encoder};

const BYTES_PER_PIXEL_RGB: usize = 3;

/// Summary statistics returned after encoding a text file into a PNG image.
#[derive(Debug, Clone, PartialEq)]
pub struct EncodeStats {
    pub input_bytes: usize,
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

/// Packs raw ASCII/UTF-8 bytes into an RGB pixel buffer (`R, G, B` per pixel),
/// padding any unused trailing channels in the final pixel(s) with `0`.
pub fn bytes_to_rgb_pixels(payload: &[u8]) -> (u32, u32, Vec<u8>) {
    let (width, height) = closest_square_dims(payload.len(), BYTES_PER_PIXEL_RGB);
    let total_channels = (width as usize) * (height as usize) * BYTES_PER_PIXEL_RGB;
    let mut pixels = vec![0u8; total_channels];
    pixels[..payload.len()].copy_from_slice(payload);
    (width, height, pixels)
}

/// Extracts original bytes from a pixel channel buffer by trimming trailing
/// `0` padding bytes added to fill the image grid.
pub fn pixels_to_bytes(pixels: &[u8]) -> Vec<u8> {
    let end = pixels
        .iter()
        .rposition(|&b| b != 0)
        .map_or(0, |idx| idx + 1);
    pixels[..end].to_vec()
}

/// Encodes a text file's bytes into an RGB PNG image.
pub fn encode_file(input_path: &Path, output_path: &Path) -> Result<EncodeStats, Box<dyn Error>> {
    let payload = fs::read(input_path)?;
    let (width, height, pixels) = bytes_to_rgb_pixels(&payload);

    if let Some(parent) = output_path.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent)?;
    }

    let file = File::create(output_path)?;
    let writer = BufWriter::new(file);

    let mut encoder = Encoder::new(writer, width, height);
    encoder.set_color(ColorType::Rgb);
    encoder.set_depth(BitDepth::Eight);
    encoder.set_compression(Compression::Best);

    let mut png_writer = encoder.write_header()?;
    png_writer.write_image_data(&pixels)?;
    png_writer.finish()?;

    let output_png_bytes = fs::metadata(output_path)?.len();

    Ok(EncodeStats {
        input_bytes: payload.len(),
        width,
        height,
        output_png_bytes,
    })
}

/// Decodes an RGB (or RGBA) PNG image back into the original text file.
pub fn decode_file(input_path: &Path, output_path: &Path) -> Result<DecodeStats, Box<dyn Error>> {
    let file = File::open(input_path)?;
    let decoder = Decoder::new(BufReader::new(file));
    let mut reader = decoder.read_info()?;

    let mut buf = vec![0u8; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf)?;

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
    let recovered = pixels_to_bytes(raw_pixels);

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
    }

    #[test]
    fn test_rgb_pixel_packing_and_unpacking() {
        let input = b"Hello"; // 5 bytes -> 2 RGB pixels (6 channels, 1 trailing 0)
        let (w, h, pixels) = bytes_to_rgb_pixels(input);
        assert_eq!((w, h), (2, 1));
        assert_eq!(pixels, vec![b'H', b'e', b'l', b'l', b'o', 0]);

        let recovered = pixels_to_bytes(&pixels);
        assert_eq!(recovered, input);
    }

    #[test]
    fn test_encode_decode_roundtrip_various_lengths() {
        let samples = [
            "",
            "A",
            "AB",
            "ABC",
            "Hello, PxComprezz!\nLine 2 with symbols: !@#$%^&*()_+-=[]{}|;':\",./<>?",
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
}
