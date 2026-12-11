//! Deterministic initramfs packaging primitives for OchreOS.
//!
//! The first image is deliberately small: it contains an init executable and
//! the minimum directory/device nodes needed for Linux to launch it.

use std::io::{self, Write};

const MODE_DIRECTORY: u32 = 0o040000;
const MODE_REGULAR: u32 = 0o100000;
const MODE_CHARACTER: u32 = 0o020000;

struct Entry<'a> {
    name: &'static [u8],
    mode: u32,
    nlink: u32,
    data: &'a [u8],
    device_major: u32,
    device_minor: u32,
}

/// Write an uncompressed `newc` initramfs containing PID 1 and one Rust service.
///
/// The archive has root, `/dev`, `/proc`, `/sbin`, and `/sys` directories;
/// `/dev/console` (character device 5:1); `/init`; and the probe executable at
/// `/sbin/ochre-probe`. Ownership and modification times are fixed to zero so
/// identical inputs produce byte-identical output.
pub fn write_initramfs<W: Write>(
    writer: &mut W,
    init_binary: &[u8],
    service_binary: &[u8],
    uname_binary: &[u8],
    cat_binary: &[u8],
    display_binary: &[u8],
) -> io::Result<()> {
    if init_binary.len() > u32::MAX as usize
        || service_binary.len() > u32::MAX as usize
        || uname_binary.len() > u32::MAX as usize
        || cat_binary.len() > u32::MAX as usize
        || display_binary.len() > u32::MAX as usize
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "binary exceeds the newc 32-bit file-size limit",
        ));
    }

    let entries = [
        Entry {
            name: b".",
            mode: MODE_DIRECTORY | 0o755,
            nlink: 2,
            data: &[],
            device_major: 0,
            device_minor: 0,
        },
        Entry {
            name: b"bin",
            mode: MODE_DIRECTORY | 0o755,
            nlink: 2,
            data: &[],
            device_major: 0,
            device_minor: 0,
        },
        Entry {
            name: b"bin/uname",
            mode: MODE_REGULAR | 0o755,
            nlink: 1,
            data: uname_binary,
            device_major: 0,
            device_minor: 0,
        },
        Entry {
            name: b"bin/cat",
            mode: MODE_REGULAR | 0o755,
            nlink: 1,
            data: cat_binary,
            device_major: 0,
            device_minor: 0,
        },
        Entry {
            name: b"dev",
            mode: MODE_DIRECTORY | 0o755,
            nlink: 2,
            data: &[],
            device_major: 0,
            device_minor: 0,
        },
        Entry {
            name: b"dev/console",
            mode: MODE_CHARACTER | 0o600,
            nlink: 1,
            data: &[],
            device_major: 5,
            device_minor: 1,
        },
        Entry {
            name: b"init",
            mode: MODE_REGULAR | 0o755,
            nlink: 1,
            data: init_binary,
            device_major: 0,
            device_minor: 0,
        },
        Entry {
            name: b"proc",
            mode: MODE_DIRECTORY | 0o755,
            nlink: 2,
            data: &[],
            device_major: 0,
            device_minor: 0,
        },
        Entry {
            name: b"sbin",
            mode: MODE_DIRECTORY | 0o755,
            nlink: 2,
            data: &[],
            device_major: 0,
            device_minor: 0,
        },
        Entry {
            name: b"sbin/ochre-probe",
            mode: MODE_REGULAR | 0o755,
            nlink: 1,
            data: service_binary,
            device_major: 0,
            device_minor: 0,
        },
        Entry {
            name: b"sbin/ochre-display-runtime",
            mode: MODE_REGULAR | 0o755,
            nlink: 1,
            data: display_binary,
            device_major: 0,
            device_minor: 0,
        },
        Entry {
            name: b"sys",
            mode: MODE_DIRECTORY | 0o755,
            nlink: 2,
            data: &[],
            device_major: 0,
            device_minor: 0,
        },
    ];

    for (index, entry) in entries.iter().enumerate() {
        write_entry(writer, index as u32 + 1, entry)?;
    }
    write_entry(
        writer,
        entries.len() as u32 + 1,
        &Entry {
            name: b"TRAILER!!!",
            mode: 0,
            nlink: 1,
            data: &[],
            device_major: 0,
            device_minor: 0,
        },
    )
}

fn write_entry<W: Write>(writer: &mut W, inode: u32, entry: &Entry<'_>) -> io::Result<()> {
    let name_size = u32::try_from(entry.name.len() + 1)
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "cpio path is too long"))?;
    let file_size = u32::try_from(entry.data.len())
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "cpio entry is too large"))?;
    let device_minor = 0;

    writer.write_all(b"070701")?;
    for value in [
        inode,
        entry.mode,
        0, // uid
        0, // gid
        entry.nlink,
        0, // mtime for reproducibility
        file_size,
        0, // devmajor
        device_minor,
        entry.device_major,
        entry.device_minor,
        name_size,
        0, // check (unused by newc)
    ] {
        write!(writer, "{value:08x}")?;
    }

    writer.write_all(entry.name)?;
    writer.write_all(&[0])?;
    let name_padding = (4 - ((110 + name_size as usize) % 4)) % 4;
    writer.write_all(&[0; 3][..name_padding])?;

    writer.write_all(entry.data)?;
    let data_padding = (4 - (entry.data.len() % 4)) % 4;
    writer.write_all(&[0; 3][..data_padding])
}

#[cfg(test)]
mod tests {
    use super::{MODE_CHARACTER, MODE_DIRECTORY, MODE_REGULAR, write_initramfs};

    fn parse_entries(archive: &[u8]) -> Vec<(String, Vec<u32>, Vec<u8>)> {
        let mut entries = Vec::new();
        let mut offset = 0;
        loop {
            let header = &archive[offset..offset + 110];
            assert_eq!(&header[..6], b"070701");
            let fields: Vec<u32> = (0..13)
                .map(|index| {
                    let start = 6 + index * 8;
                    u32::from_str_radix(std::str::from_utf8(&header[start..start + 8]).unwrap(), 16)
                        .unwrap()
                })
                .collect();
            let name_size = fields[11] as usize;
            let file_size = fields[6] as usize;
            let name_start = offset + 110;
            let name_end = name_start + name_size;
            assert_eq!(archive[name_end - 1], 0);
            let name = String::from_utf8(archive[name_start..name_end - 1].to_vec()).unwrap();
            let data_start = (name_end + 3) & !3;
            let data_end = data_start + file_size;
            let data = archive[data_start..data_end].to_vec();
            offset = (data_end + 3) & !3;
            entries.push((name.clone(), fields, data));
            if name == "TRAILER!!!" {
                break;
            }
        }
        assert_eq!(offset, archive.len());
        entries
    }

    #[test]
    fn creates_expected_initramfs_entries_and_console_node() {
        let mut archive = Vec::new();
        write_initramfs(
            &mut archive,
            b"rust-init",
            b"rust-probe",
            b"rust-uname",
            b"rust-cat",
            b"rust-display",
        )
        .unwrap();
        let entries = parse_entries(&archive);
        let names: Vec<_> = entries.iter().map(|(name, _, _)| name.as_str()).collect();
        assert_eq!(
            names,
            [
                ".",
                "bin",
                "bin/uname",
                "bin/cat",
                "dev",
                "dev/console",
                "init",
                "proc",
                "sbin",
                "sbin/ochre-probe",
                "sbin/ochre-display-runtime",
                "sys",
                "TRAILER!!!"
            ]
        );

        let console = &entries[5].1;
        assert_eq!(console[1], MODE_CHARACTER | 0o600);
        assert_eq!((console[9], console[10]), (5, 1));
        assert_eq!(entries[6].2, b"rust-init");
        assert_eq!(entries[6].1[1], MODE_REGULAR | 0o755);
        assert_eq!(entries[1].1[1], MODE_DIRECTORY | 0o755);
        assert_eq!(entries[2].2, b"rust-uname");
        assert_eq!(entries[2].1[1], MODE_REGULAR | 0o755);
        assert_eq!(entries[3].2, b"rust-cat");
        assert_eq!(entries[3].1[1], MODE_REGULAR | 0o755);
        assert_eq!(entries[9].2, b"rust-probe");
        assert_eq!(entries[9].1[1], MODE_REGULAR | 0o755);
        assert_eq!(entries[10].2, b"rust-display");
        assert_eq!(entries[10].1[1], MODE_REGULAR | 0o755);
    }

    #[test]
    fn output_is_deterministic_for_same_init_binary() {
        let mut first = Vec::new();
        let mut second = Vec::new();
        write_initramfs(
            &mut first,
            b"same input",
            b"same service",
            b"same uname",
            b"same cat",
            b"same display",
        )
        .unwrap();
        write_initramfs(
            &mut second,
            b"same input",
            b"same service",
            b"same uname",
            b"same cat",
            b"same display",
        )
        .unwrap();
        assert_eq!(first, second);
    }
}
