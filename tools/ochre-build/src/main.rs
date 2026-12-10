use std::env;
use std::path::Path;
use std::process::{Command, ExitCode};

fn main() -> ExitCode {
    let mut args = env::args().skip(1);
    match args.next().as_deref() {
        Some("doctor") => doctor(),
        Some("kernel-version") => match kernel_version(Path::new(".")) {
            Ok(version) => {
                println!("Linux {version}");
                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("error: {error}");
                ExitCode::FAILURE
            }
        },
        Some("help") | Some("--help") | Some("-h") | None => {
            print_help();
            ExitCode::SUCCESS
        }
        Some(command) => {
            eprintln!("error: unknown command `{command}`\n");
            print_help();
            ExitCode::from(2)
        }
    }
}

fn print_help() {
    println!(
        "ochre-build — Rust build and inspection tools for OchreOS\n\n\
         USAGE:\n\
         cargo run -p ochre-build -- <COMMAND>\n\n\
         COMMANDS:\n\
         doctor           Check host tools and kernel checkout\n\
         kernel-version   Read the pinned kernel version from kernel/Makefile\n\
         help             Show this help"
    );
}

fn doctor() -> ExitCode {
    println!("OchreOS host check");
    let mut missing_required = false;

    for (program, required) in [
        ("rustc", true),
        ("cargo", true),
        ("rustfmt", true),
        ("git", true),
        ("make", true),
        ("gcc", true),
        ("qemu-system-x86_64", true),
        ("ld.lld", false),
        ("gh", false),
    ] {
        let result = Command::new(program).arg("--version").output();
        match result {
            Ok(output) if output.status.success() => {
                let version = String::from_utf8_lossy(&output.stdout);
                let version = version.lines().next().unwrap_or("version available");
                println!("[ok]      {program}: {version}");
            }
            _ if required => {
                println!("[missing] {program} (required for the current build/test workflow)");
                missing_required = true;
            }
            _ => println!("[optional] {program} is not available"),
        }
    }

    match kernel_version(Path::new(".")) {
        Ok(version) => println!("[ok]      kernel source: Linux {version}"),
        Err(error) => {
            println!("[missing] kernel source: {error}");
            missing_required = true;
        }
    }

    if missing_required {
        eprintln!("\nOne or more required tools or source files are missing.");
        ExitCode::FAILURE
    } else {
        println!("\nHost check passed.");
        ExitCode::SUCCESS
    }
}

fn kernel_version(root: &Path) -> Result<String, String> {
    let makefile = root.join("kernel/Makefile");
    let contents = std::fs::read_to_string(&makefile)
        .map_err(|error| format!("cannot read {}: {error}", makefile.display()))?;

    let major = parse_make_variable(&contents, "VERSION")?;
    let minor = parse_make_variable(&contents, "PATCHLEVEL")?;
    let patch = parse_make_variable(&contents, "SUBLEVEL")?;
    Ok(format!("{major}.{minor}.{patch}"))
}

fn parse_make_variable(contents: &str, name: &str) -> Result<u32, String> {
    let prefix = format!("{name} =");
    let value = contents
        .lines()
        .find_map(|line| line.strip_prefix(&prefix))
        .ok_or_else(|| format!("kernel/Makefile has no `{name}` variable"))?
        .trim();
    value
        .parse()
        .map_err(|error| format!("invalid kernel {name} value `{value}`: {error}"))
}

#[cfg(test)]
mod tests {
    use super::parse_make_variable;

    #[test]
    fn parses_kernel_make_variable() {
        assert_eq!(parse_make_variable("VERSION = 7\n", "VERSION"), Ok(7));
    }

    #[test]
    fn rejects_missing_or_invalid_kernel_make_variable() {
        assert!(parse_make_variable("PATCHLEVEL = 3\n", "VERSION").is_err());
        assert!(parse_make_variable("VERSION = seven\n", "VERSION").is_err());
    }
}
