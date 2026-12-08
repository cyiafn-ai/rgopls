//! Finding where a server listens, in what it logs.

use std::io::{BufRead as _, BufReader, Read};
use std::sync::mpsc::{self, Receiver};
use std::thread;

/// What gopls logs before the address it serves MCP on.
const LISTENING: &str = "MCP server: listening on ";

/// The address in `line`, if the line says where a server listens.
fn address(line: &str) -> Option<&str> {
    let (_, address) = line.split_once(LISTENING)?;
    Some(address.trim())
}

/// Finds where a server listens for MCP in `log`, what it writes to its
/// standard error.
///
/// The log is read to its end on a thread of its own, so that the server
/// never waits for a reader. The address of each line that says where
/// the server listens arrives on the receiver.
pub fn watch<R>(log: R) -> Receiver<String>
where
    R: Read + Send + 'static,
{
    let (sender, addresses) = mpsc::channel();
    thread::spawn(move || {
        for line in BufReader::new(log).split(b'\n') {
            let Ok(line) = line else {
                break;
            };
            if let Some(address) = address(&String::from_utf8_lossy(&line)) {
                // The reading goes on when nobody waits for the address.
                drop(sender.send(address.to_owned()));
            }
        }
    });
    addresses
}
