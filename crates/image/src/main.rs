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
            let mut uname = None;
            let mut cat = None;
            let mut display_runtime = None;
            let mut output = None;
            while let Some(argument) = args.next() {
                match argument.as_str() {
                    "--init" => init = args.next().map(PathBuf::from),
                    "--service" => service = args.next().map(PathBuf::from),
                    "--uname" => uname = args.next().map(PathBuf::from),
                    "--cat" => cat = args.next().map(PathBuf::from),
                    "--display-runtime" => display_runtime = args.next().map(PathBuf::from),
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
            let uname = uname.ok_or_else(|| {
                io::Error::new(io::ErrorKind::InvalidInput, "missing --uname <binary>")
            })?;
            let cat = cat.ok_or_else(|| {
                io::Error::new(io::ErrorKind::InvalidInput, "missing --cat <binary>")
            })?;
            let display_runtime = display_runtime.ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "missing --display-runtime <binary>",
                )
            })?;
            let output = output.ok_or_else(|| {
                io::Error::new(io::ErrorKind::InvalidInput, "missing --output <archive>")
            })?;
            package_initramfs(&init, &service, &uname, &cat, &display_runtime, &output)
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
    uname_path: &PathBuf,
    cat_path: &PathBuf,
    display_runtime_path: &PathBuf,
    output_path: &PathBuf,
) -> io::Result<()> {
    let init_binary = fs::read(init_path)?;
    let service_binary = fs::read(service_path)?;
    let uname_binary = fs::read(uname_path)?;
    let cat_binary = fs::read(cat_path)?;
    let display_runtime_binary = fs::read(display_runtime_path)?;
    if let Some(parent) = output_path
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
    {
        fs::create_dir_all(parent)?;
    }
    let output = File::create(output_path)?;
    let mut writer = BufWriter::new(output);
    write_initramfs(
        &mut writer,
        &init_binary,
        &service_binary,
        &uname_binary,
        &cat_binary,
        &display_runtime_binary,
    )?;
    use std::io::Write;
    writer.flush()?;
    println!(
        "Wrote init ({} bytes), service ({} bytes), uname ({} bytes), cat ({} bytes), and display ({} bytes) to {}",
        init_binary.len(),
        service_binary.len(),
        uname_binary.len(),
        cat_binary.len(),
        display_runtime_binary.len(),
        output_path.display()
    );
    Ok(())
}

fn print_help() {
    println!(
        "ochre-image — Rust image packager for OchreOS\n\n\
         USAGE:\n\
         cargo run -p ochre-image -- initramfs --init <binary> --service <binary> --uname <binary> --cat <binary> --display-runtime <binary> --output <archive>\n\n\
         COMMANDS:\n\
         initramfs   Package PID 1, probe, utilities, display runtime, and console into newc cpio\n\
         help        Show this help"
    );
}
