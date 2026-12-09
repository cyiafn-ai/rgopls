//! The first diagnosis of a view that is made while files are open.
//! gopls tells the user of the error of its load before it says
//! anything of its files, and asks an editor that shows progress for
//! a token first. It waits for the token beside the request that made
//! the view. Here what the diagnosis says is held until the token is
//! made, and looked at between the requests, as the diagnosis after a
//! change is.

use std::io::Write;
use std::mem;
use std::time::Instant;

use super::diagnostics::Report;
use super::round;
use super::server::Server;
use super::status::Looks;
use super::view::View;

/// What the first diagnosis of one view says of the files.
#[derive(Debug)]
struct Held {
    /// The number of the view, and the number of its state then.
    view: u32,
    snapshot: u64,
    /// The number of the last change before the view was made.
    change: u64,
    report: Report,
}

/// The first diagnoses that wait for the editor.
#[derive(Debug, Default)]
pub struct Fresh {
    held: Vec<Held>,
    looks: Looks,
}

impl Fresh {
    /// When the editor is looked at next, if a diagnosis waits.
    pub fn due(&self) -> Option<Instant> {
        (!self.held.is_empty()).then(|| self.looks.at())
    }

    /// Gives up the diagnoses that wait: gopls does when the views
    /// take a change in and when the session ends.
    pub fn clear(&mut self) {
        self.held.clear();
    }
}

/// Tells the user of the error of the view at `place`, which was just
/// made and diagnosed, and the editor what the diagnosis says of the
/// files, `report`: at once, or when the editor has made the token
/// for the error.
pub fn tell<W: Write>(server: &mut Server<W>, place: usize, report: Report) {
    let Some((view, snapshot)) = server.views.get(place).map(|view| (view.id, view.snapshot))
    else {
        return;
    };
    let change = server.changes;
    if let Some(report) = round::tell(server, view, change, report) {
        let held = Held {
            view,
            snapshot,
            change,
            report,
        };
        server.fresh.held.push(held);
    }
}

/// Looks whether the editor has made the token that the diagnoses
/// wait for, if that is due, and tells what they say if so.
pub fn step<W: Write>(server: &mut Server<W>) {
    if server.fresh.due().is_none_or(|due| due > Instant::now()) {
        return;
    }
    for held in mem::take(&mut server.fresh.held) {
        // gopls gives up the diagnosis of a view that went.
        let same = |view: &View| (view.id, view.snapshot) == (held.view, held.snapshot);
        if !server.views.iter().any(same) {
            continue;
        }
        if let Some(report) = round::tell(server, held.view, held.change, held.report) {
            let held = Held { report, ..held };
            server.fresh.held.push(held);
        }
    }
    let found = server.fresh.held.is_empty();
    server.fresh.looks.looked(found);
}
