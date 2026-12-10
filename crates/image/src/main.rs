use std::env;
use std::fs::{self, File};
use std::io::{self, BufWriter};
use std::path::PathBuf;
use std::process::ExitCode;

use ochre_image::write_initramfs;

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> io::Result<()> {
    let mut args = env::args().skip(1);
    match args.next().as_deref() {
        Some("initramfs") => {
            let mut init = None;
            let mut output = None;
            while let Some(argument) = args.next() {
                match argument.as_str() {
                    "--init" => init = args.next().map(PathBuf::from),
                    "--output" => output = args.next().map(PathBuf::from),
                    other => {
                        return Err(io::Error::new(
                            io::ErrorKind::InvalidInput,
                            format!("unknown argument `{other}`"),
                        ));
                    }
                }
            }
            let init = init.ok_or_else(|| {
                io::Error::new(io::ErrorKind::InvalidInput, "missing --init <binary>")
            })?;
            let output = output.ok_or_else(|| {
                io::Error::new(io::ErrorKind::InvalidInput, "missing --output <archive>")
            })?;
            package_initramfs(&init, &output)
        }
        Some("help") | Some("--help") | Some("-h") | None => {
            print_help();
            Ok(())
        }
        Some(command) => Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("unknown command `{command}`"),
        )),
    }
}

fn package_initramfs(init_path: &PathBuf, output_path: &PathBuf) -> io::Result<()> {
    let init_binary = fs::read(init_path)?;
    if let Some(parent) = output_path
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
    {
        fs::create_dir_all(parent)?;
    }
    let output = File::create(output_path)?;
    let mut writer = BufWriter::new(output);
    write_initramfs(&mut writer, &init_binary)?;
    use std::io::Write;
    writer.flush()?;
    println!(
        "Wrote {} bytes to {}",
        init_binary.len(),
        output_path.display()
    );
    Ok(())
}

fn print_help() {
    println!(
        "ochre-image — Rust image packager for OchreOS\n\n\
         USAGE:\n\
         cargo run -p ochre-image -- initramfs --init <binary> --output <archive>\n\n\
         COMMANDS:\n\
         initramfs   Package a no_std PID 1 and /dev/console into newc cpio\n\
         help        Show this help"
    );
}
