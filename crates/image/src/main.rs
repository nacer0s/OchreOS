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
            let mut service = None;
            let mut output = None;
            while let Some(argument) = args.next() {
                match argument.as_str() {
                    "--init" => init = args.next().map(PathBuf::from),
                    "--service" => service = args.next().map(PathBuf::from),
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
            let service = service.ok_or_else(|| {
                io::Error::new(io::ErrorKind::InvalidInput, "missing --service <binary>")
            })?;
            let output = output.ok_or_else(|| {
                io::Error::new(io::ErrorKind::InvalidInput, "missing --output <archive>")
            })?;
            package_initramfs(&init, &service, &output)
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

fn package_initramfs(
    init_path: &PathBuf,
    service_path: &PathBuf,
    output_path: &PathBuf,
) -> io::Result<()> {
    let init_binary = fs::read(init_path)?;
    let service_binary = fs::read(service_path)?;
    if let Some(parent) = output_path
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
    {
        fs::create_dir_all(parent)?;
    }
    let output = File::create(output_path)?;
    let mut writer = BufWriter::new(output);
    write_initramfs(&mut writer, &init_binary, &service_binary)?;
    use std::io::Write;
    writer.flush()?;
    println!(
        "Wrote init ({} bytes) and service ({} bytes) to {}",
        init_binary.len(),
        service_binary.len(),
        output_path.display()
    );
    Ok(())
}

fn print_help() {
    println!(
        "ochre-image — Rust image packager for OchreOS\n\n\
         USAGE:\n\
         cargo run -p ochre-image -- initramfs --init <binary> --service <binary> --output <archive>\n\n\
         COMMANDS:\n\
         initramfs   Package no_std PID 1, probe service, and console into newc cpio\n\
         help        Show this help"
    );
}
