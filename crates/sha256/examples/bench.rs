//! Times the hash on inputs of the sizes the `go` command hashes: a
//! `go.mod` file of 1 KiB, a source file of 16 KiB and 1 MiB. It prints
//! one line per case in the form of the `stopwatch` crate, with the
//! first byte of the digest as the work, so that a wrong digest shows
//! up beside a fast time.
//!
//! `tools/gobench` is the same program for Go's `crypto/sha256`, with
//! the same cases and the same output.

use std::error::Error;
use std::hint::black_box;

use sha256::digest;

/// `size` bytes that are the same in both programs.
fn input(size: usize) -> Vec<u8> {
    let mut state = 1_u32;
    let mut next = || {
        state = state.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        state.to_le_bytes().get(2).copied().unwrap_or_default()
    };
    (0..size).map(|_| next()).collect()
}

fn main() -> Result<(), Box<dyn Error>> {
    let cases = [
        ("digest/gomod", 1 << 10),
        ("digest/file", 16 << 10),
        ("digest/big", 1 << 20),
    ];
    for (name, size) in cases {
        let data = input(size);
        stopwatch::report(name, || {
            let [first, ..] = digest(black_box(&data));
            usize::from(first)
        })?;
    }
    Ok(())
}
