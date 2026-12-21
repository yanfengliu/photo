//! Check the subsystem Windows reads at launch without opening Photo or a catalog.
#![cfg(windows)]

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};

#[test]
fn only_debug_builds_of_photo_request_a_console() {
    // PE format: the DOS header points to the PE signature. The optional
    // header follows the 4-byte signature and 20-byte COFF header.
    let mut exe = File::open(env!("CARGO_BIN_EXE_photo")).unwrap();
    let mut offset = [0; 4];
    exe.seek(SeekFrom::Start(0x3c)).unwrap();
    exe.read_exact(&mut offset).unwrap();
    let optional_header = u64::from(u32::from_le_bytes(offset)) + 4 + 20;

    // Subsystem is at byte 68 in both PE32 and PE32+.
    let mut subsystem = [0; 2];
    exe.seek(SeekFrom::Start(optional_header + 68)).unwrap();
    exe.read_exact(&mut subsystem).unwrap();
    const WINDOWS_GUI: u16 = 2;
    const WINDOWS_CONSOLE: u16 = 3;
    let expected = if cfg!(debug_assertions) {
        WINDOWS_CONSOLE
    } else {
        WINDOWS_GUI
    };
    assert_eq!(u16::from_le_bytes(subsystem), expected);
}
