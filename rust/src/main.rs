use std::env;
use std::path::Path;
use std::process;

use pxcomprezz::{
    decode_file, decode_file_1d, encode_file_with_options, DecodeStats, EncodeStats, PixelFormat,
    PixelLayout,
};

fn print_usage(program: &str) {
    eprintln!(
        "PxComprezz - Text-to-PNG RGB/RGBA pixel compression & decompression\n\n\
         Usage:\n  \
           {program} encode [--rgba] [--1d] <input.txt> <output.png>\n  \
           {program} encode-1d [--rgba] <input.txt> <output.png>\n  \
           {program} decode <input.png> <output.txt>      (decodes RGB/RGBA, 2D/1D)\n  \
           {program} decode-1d <input.png> <output.txt>   (decodes RGB/RGBA, verifies height=1px)"
    );
}

fn print_encode_stats(input_path: &Path, output_path: &Path, stats: &EncodeStats) {
    let ratio = if stats.output_png_bytes > 0 {
        (stats.input_bytes as f64 / stats.output_png_bytes as f64) * 100.0
    } else {
        0.0
    };
    println!("Encoded: {}", input_path.display());
    println!("Source bytes: {}", stats.input_bytes);
    println!("Zstd bytes: {}", stats.zstd_bytes);
    println!("Image dimensions: {}x{}", stats.width, stats.height);
    println!(
        "Output PNG: {} ({} bytes, {:.2}% text/PNG ratio)",
        output_path.display(),
        stats.output_png_bytes,
        ratio
    );
}

fn print_decode_stats(input_path: &Path, output_path: &Path, stats: &DecodeStats) {
    println!("Decoded: {}", input_path.display());
    println!("Image dimensions: {}x{}", stats.width, stats.height);
    println!(
        "Recovered {} bytes to {}",
        stats.recovered_bytes,
        output_path.display()
    );
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = env::args();
    let program = args.next().unwrap_or_else(|| "pxcomprezz".to_string());

    let command = match args.next() {
        Some(cmd) if cmd == "-h" || cmd == "--help" => {
            print_usage(&program);
            return Ok(());
        }
        Some(cmd) => cmd,
        None => {
            print_usage(&program);
            process::exit(1);
        }
    };

    let mut use_rgba = false;
    let mut use_1d = command == "encode-1d";
    let mut positional: Vec<String> = Vec::new();

    for arg in args {
        match arg.as_str() {
            "-h" | "--help" => {
                print_usage(&program);
                return Ok(());
            }
            "--rgba" => use_rgba = true,
            "--1d" => use_1d = true,
            _ => positional.push(arg),
        }
    }

    if positional.len() != 2 {
        print_usage(&program);
        process::exit(1);
    }

    let input_path = Path::new(&positional[0]);
    let output_path = Path::new(&positional[1]);
    let format = if use_rgba {
        PixelFormat::Rgba
    } else {
        PixelFormat::Rgb
    };
    let layout = if use_1d {
        PixelLayout::Line1D
    } else {
        PixelLayout::Square
    };

    match command.as_str() {
        "encode" | "encode-1d" => {
            let stats = encode_file_with_options(input_path, output_path, layout, format)?;
            print_encode_stats(input_path, output_path, &stats);
        }
        "decode" => {
            let stats = decode_file(input_path, output_path)?;
            print_decode_stats(input_path, output_path, &stats);
        }
        "decode-1d" => {
            let stats = decode_file_1d(input_path, output_path)?;
            print_decode_stats(input_path, output_path, &stats);
        }
        _ => {
            eprintln!("Unknown command: {command}\n");
            print_usage(&program);
            process::exit(1);
        }
    }

    Ok(())
}

fn main() {
    if let Err(err) = run() {
        eprintln!("Error: {err}");
        process::exit(1);
    }
}
