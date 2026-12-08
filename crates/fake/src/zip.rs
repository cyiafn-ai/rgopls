//! A zip archive of files stored as they are, which is all that the `go`
//! command needs to read a module from a proxy.

use std::error::Error;
use std::io;

/// The CRC-32 of `data`, as zip and Go's `hash/crc32` IEEE table have it.
#[must_use]
pub fn crc32(data: &[u8]) -> u32 {
    let mut crc = u32::MAX;
    for &byte in data {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            let low = crc & 1;
            crc >>= 1;
            if low == 1 {
                crc ^= 0xEDB8_8320;
            }
        }
    }
    !crc
}

/// What starts the header in front of a file.
const LOCAL: u32 = 0x0403_4b50;
/// What starts the entry of a file in the directory.
const CENTRAL: u32 = 0x0201_4b50;
/// What starts the record at the end.
const END: u32 = 0x0605_4b50;
/// The zip version that a stored file needs.
const VERSION: u16 = 20;
/// The flag that says a name is UTF-8.
const UTF8: u16 = 0x800;
/// The first day a zip file can be dated: 1 January 1980.
const DATE: u16 = 0x21;

/// An archive being written.
#[derive(Debug, Default)]
pub struct Writer {
    /// The files so far, each behind its header.
    files: Vec<u8>,
    /// The directory that follows the files.
    directory: Vec<u8>,
    /// How many files there are.
    count: u16,
}

fn put16(out: &mut Vec<u8>, value: u16) {
    out.extend_from_slice(&value.to_le_bytes());
}

fn put32(out: &mut Vec<u8>, value: u32) {
    out.extend_from_slice(&value.to_le_bytes());
}

/// The error for a size or a count that the format has no room for.
fn too_large<E: Into<Box<dyn Error + Send + Sync>>>(why: E) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, why)
}

fn narrow(size: usize) -> io::Result<u32> {
    u32::try_from(size).map_err(too_large)
}

impl Writer {
    /// Adds the file `name` with the content `data`.
    ///
    /// # Errors
    ///
    /// When the archive would pass the limits of the format: 4 GiB, or
    /// 65,535 files, or a name of 64 KiB.
    pub fn add(&mut self, name: &str, data: &[u8]) -> io::Result<()> {
        let offset = narrow(self.files.len())?;
        let size = narrow(data.len())?;
        let name_len = u16::try_from(name.len()).map_err(too_large)?;
        self.count = self
            .count
            .checked_add(1)
            .ok_or_else(|| too_large("too many files for a zip file"))?;
        // The fields that the header and the directory entry share.
        let mut fields = Vec::with_capacity(26);
        put16(&mut fields, VERSION);
        put16(&mut fields, if name.is_ascii() { 0 } else { UTF8 });
        put16(&mut fields, 0); // stored
        put16(&mut fields, 0); // midnight
        put16(&mut fields, DATE);
        put32(&mut fields, crc32(data));
        put32(&mut fields, size); // as stored
        put32(&mut fields, size);
        put16(&mut fields, name_len);
        put16(&mut fields, 0); // no extra field

        put32(&mut self.files, LOCAL);
        self.files.extend_from_slice(&fields);
        self.files.extend_from_slice(name.as_bytes());
        self.files.extend_from_slice(data);

        put32(&mut self.directory, CENTRAL);
        put16(&mut self.directory, VERSION); // written by
        self.directory.extend_from_slice(&fields);
        put16(&mut self.directory, 0); // no comment
        put16(&mut self.directory, 0); // disk
        put16(&mut self.directory, 0); // internal attributes
        put32(&mut self.directory, 0); // external attributes
        put32(&mut self.directory, offset);
        self.directory.extend_from_slice(name.as_bytes());
        Ok(())
    }

    /// The bytes of the archive.
    ///
    /// # Errors
    ///
    /// When the archive is larger than 4 GiB.
    pub fn finish(self) -> io::Result<Vec<u8>> {
        let mut out = self.files;
        let directory_offset = narrow(out.len())?;
        let directory_size = narrow(self.directory.len())?;
        out.extend_from_slice(&self.directory);
        put32(&mut out, END);
        put16(&mut out, 0); // this disk
        put16(&mut out, 0); // the disk of the directory
        put16(&mut out, self.count);
        put16(&mut out, self.count);
        put32(&mut out, directory_size);
        put32(&mut out, directory_offset);
        put16(&mut out, 0); // no comment
        Ok(out)
    }
}
