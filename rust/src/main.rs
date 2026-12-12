use std::env;
use std::path::Path;
use std::process;

use pxcomprezz::{decode_file, encode_file};

fn print_usage(program: &str) {
    eprintln!(
        "PxComprezz - Text-to-PNG RGB pixel compression & decompression\n\n\
         Usage:\n  \
           {program} encode <input.txt> <output.png>\n  \
           {program} decode <input.png> <output.txt>"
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
        "decode" => {
            let stats = decode_file(input_path, output_path)?;
            println!("Decoded: {}", input_path.display());
            println!("Image dimensions: {}x{}", stats.width, stats.height);
            println!(
                "Recovered {} bytes to {}",
                stats.recovered_bytes,
                output_path.display()
            );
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
