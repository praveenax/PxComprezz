use std::env;
use std::path::Path;
use std::process;

use pxcomprezz::{
    decode_file, decode_file_1d, encode_file, encode_file_1d, DecodeStats, EncodeStats,
};

fn print_usage(program: &str) {
    eprintln!(
        "PxComprezz - Text-to-PNG RGB pixel compression & decompression\n\n\
         Usage:\n  \
           {program} encode <input.txt> <output.png>      (near-square 2D PNG)\n  \
           {program} decode <input.png> <output.txt>      (decode 2D or 1D PNG)\n  \
           {program} encode-1d <input.txt> <output.png>   (1D strip: height=1px, varying width)\n  \
           {program} decode-1d <input.png> <output.txt>   (decode 1D PNG, verifies height=1px)"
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

    let input = args.next();
    let output = args.next();
    if args.next().is_some() || input.is_none() || output.is_none() {
        print_usage(&program);
        process::exit(1);
    }

    let input_path = Path::new(input.as_ref().unwrap());
    let output_path = Path::new(output.as_ref().unwrap());

    match command.as_str() {
        "encode" => {
            let stats = encode_file(input_path, output_path)?;
            print_encode_stats(input_path, output_path, &stats);
        }
        "encode-1d" => {
            let stats = encode_file_1d(input_path, output_path)?;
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
