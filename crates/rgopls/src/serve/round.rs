//! The diagnosis that follows a change to the files: gopls's
//! `diagnoseChangedViews` and `diagnoseSnapshot`. gopls runs it
//! beside the requests. Here it is made in steps between them: a
//! request that waits goes first, and a change to the files gives up
//! the diagnosis of the change before it.
//!
//! Each view to diagnose first looks at the changed files it is the
//! best view of, then waits for the setting `diagnosticsDelay`, and
//! then is diagnosed in full. When all are, the open files that no
//! view has a package for are told of.

use std::collections::BTreeSet;
use std::io::Write;
use std::time::{Duration, Instant};

use super::changed::Turns;
use super::client::Link;
use super::diagnostics::{self, Report};
use super::progress::{DONE, Work};
use super::server::Server;
use super::status;
use super::view::View;
use super::{checking, diagnose, orphans};
use crate::metadata::Id;
use crate::settings::{Choice, Number};

/// How far the diagnosis of one view has come.
#[derive(Debug)]
enum Stage {
    /// The packages of the view, which is new, are asked for next,
    /// and the view is diagnosed in full at this time.
    Load(Instant),
    /// The changed files are looked at next.
    Fast,
    /// The view is diagnosed in full at this time.
    Whole(Instant),
    /// It is diagnosed, with this to say of its files, and the user
    /// is being told of its error: the editor has yet to make the
    /// token for that.
    Telling(Report),
    /// It is over.
    Done,
}

/// The diagnosis of one view.
#[derive(Debug)]
struct Turn {
    /// The number of the view.
    view: u32,
    /// The changed files it is the best view of.
    uris: Vec<Box<str>>,
    stage: Stage,
    /// The view itself, once its folder went: gopls diagnoses it to
    /// the end all the same.
    gone: Option<Box<View>>,
}

/// The diagnosis after one change.
#[derive(Debug)]
pub struct Round {
    /// The number of the change: gopls's modification id.
    change: u64,
    /// The work the editor was told of when the change came, which
    /// ends with the diagnosis.
    work: Work,
    turns: Vec<Turn>,
    /// Whether the request that brought the change is still being
    /// answered: the work ends when that and the diagnosis are over.
    held: bool,
    /// Whether the diagnosis is over.
    over: bool,
}

/// How long a diagnosis that is over waits for its request.
const IDLE: Duration = Duration::from_secs(3600);

/// The value of the setting `diagnosticsTrigger` that leaves a change
/// to the text of a file without a diagnosis.
const ON_SAVE: &str = "Save";

impl Round {
    /// Ends the work the editor was told of for the diagnosis, which
    /// is over or given up.
    pub fn end<W: Write>(self, link: &Link<W>) {
        self.work.end(link, DONE);
    }

    /// The token of the work the editor was told of, if it made one.
    pub fn token(&self) -> Option<&str> {
        self.work.token()
    }

    /// When the next step of the diagnosis is due. A view that waits
    /// for the editor to make the token of an error waits for the next
    /// `look` at the editor.
    pub fn due(&self, look: Option<Instant>) -> Instant {
        let now = Instant::now();
        if self.over {
            return now + IDLE;
        }
        let of_turn = |turn: &Turn| match turn.stage {
            Stage::Load(_) | Stage::Fast => Some(now),
            Stage::Whole(at) => Some(at),
            Stage::Telling(_) => Some(look.unwrap_or(now)),
            Stage::Done => None,
        };
        self.turns.iter().filter_map(of_turn).min().unwrap_or(now)
    }
}

/// What a diagnosis follows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum After {
    /// A change to the text of an open file.
    Typing,
    /// Any other change to the files.
    Files,
    /// Views made anew, whose packages gopls asks for at once.
    Views,
}

/// Starts the diagnosis after a change, in place of the one that was
/// under way: gopls's `needsDiagnosis` and the start of its
/// `diagnoseChangedViews`. `turns` are the views the change asks to
/// diagnose, and the views that were left without a diagnosis before
/// join them. With the setting `diagnosticsTrigger` at `Save`, a view
/// is left out `after` typing. `work` ends when the diagnosis is over
/// and the request that brought the change is [`answered`].
pub fn start<W: Write>(server: &mut Server<W>, after: After, turns: &Turns, work: Work) {
    if let Some(old) = server.round.take() {
        old.end(&server.link);
    }
    server.changes += 1;
    let change = server.changes;
    for (view, _) in turns {
        match server
            .undiagnosed
            .iter_mut()
            .find(|(known, _)| known == view)
        {
            Some((_, at)) => *at = change,
            None => server.undiagnosed.push((*view, change)),
        }
    }
    let now = Instant::now();
    let mut round = Round {
        change,
        work,
        turns: Vec::new(),
        held: true,
        over: false,
    };
    // A view that went since is not diagnosed.
    let views = &server.views;
    server
        .undiagnosed
        .retain(|(view, _)| views.iter().any(|known| known.id == *view));
    for (id, _) in &server.undiagnosed {
        let Some(view) = views.iter().find(|view| view.id == *id) else {
            continue;
        };
        let settings = &view.folder.settings;
        if after == After::Typing && settings.choice(Choice::DIAGNOSTICS_TRIGGER) == ON_SAVE {
            continue;
        }
        let uris = turns.iter().find(|(view, _)| view == id);
        let uris = uris.map_or_default(|(_, uris)| uris.clone());
        let delay = u64::try_from(settings.number(Number::DIAGNOSTICS_DELAY)).unwrap_or(0);
        let whole = now + Duration::from_nanos(delay);
        let stage = if after == After::Views {
            Stage::Load(whole)
        } else if delay > 0 && !uris.is_empty() {
            Stage::Fast
        } else {
            Stage::Whole(whole)
        };
        let view = *id;
        let gone = None;
        round.turns.push(Turn {
            view,
            uris,
            stage,
            gone,
        });
    }
    server.round = Some(round);
}

/// The place of the view with the number `id` among the views.
fn place_of<W>(server: &Server<W>, id: u32) -> Option<usize> {
    server.views.iter().position(|view| view.id == id)
}

/// Looks at the changed files `uris` on behalf of the view with the
/// number `id`, and returns when the view is to be diagnosed in full:
/// gopls's `diagnoseChangedFiles`, which asks the `go` command for the
/// package of each file that is open, that a list of the whole view
/// would not leave out and that is not the file of the package
/// `builtin`, and the wait after it.
fn fast<W: Write + Send>(server: &mut Server<W>, id: u32, uris: &[Box<str>]) -> Instant {
    let Some(place) = place_of(server, id) else {
        return Instant::now();
    };
    let mut ids = BTreeSet::new();
    for uri in uris {
        let open = server.session.overlay(uri).is_some();
        let passed =
            |view: &View| view.ignores(uri) || view.packages.builtin.as_deref() == Some(&**uri);
        if open && !server.views.get(place).is_some_and(passed) {
            orphans::seek(server, place, uri);
            let own = |view: &View| {
                let package = view.packages.narrowest(uri)?;
                let works_on = view.packages.works_on(&package.id);
                works_on.then(|| package.id.clone())
            };
            ids.extend(server.views.get(place).and_then(own));
        }
    }
    // gopls checks the types of the packages of the changed files
    // that the view works on before it waits, and says what is wrong
    // with every file of them.
    let ids: Vec<Id> = ids.into_iter().collect();
    let mut report = Report::new();
    checking::packages(server, place, &ids, true, &mut report);
    diagnostics::update(server, place, report, false);
    let delay = server.views.get(place).map_or(0, |view| {
        view.folder.settings.number(Number::DIAGNOSTICS_DELAY)
    });
    Instant::now() + Duration::from_nanos(u64::try_from(delay).unwrap_or(0))
}

/// Tells the user of the error of the view with the number `id`
/// after its diagnosis for the change `change`, and returns whether
/// that is done: it is not while the editor has not made the token
/// for the error.
fn warn<W: Write>(server: &mut Server<W>, id: u32, change: u64) -> bool {
    let Some(place) = place_of(server, id) else {
        return true;
    };
    // gopls does not leave an error standing when no file is open.
    let failure = server
        .views
        .get(place)
        .and_then(|view| view.failure.as_ref());
    let error = failure.filter(|_| !server.session.is_closed());
    let error = error.map(|failure| failure.main.clone());
    status::update(server, place, change, error.as_deref())
}

/// Tells the editor what the diagnosis of the view with the number
/// `id` for the change `change` says of the files, `report`. A view
/// that went meanwhile says nothing any more.
fn say<W: Write>(server: &mut Server<W>, id: u32, change: u64, report: Report) {
    match place_of(server, id) {
        Some(place) => diagnostics::update(server, place, report, true),
        None => diagnostics::update_gone(server, report),
    }
    server
        .undiagnosed
        .retain(|&(view, at)| view != id || at != change);
}

/// Tells the user of the error of the view with the number `id`
/// after its diagnosis for the change `change`, and the editor what
/// the diagnosis says of the files, `report`. It gives the report back
/// while the editor has not made the token for the error.
pub fn tell<W: Write>(
    server: &mut Server<W>,
    id: u32,
    change: u64,
    report: Report,
) -> Option<Report> {
    if !warn(server, id, change) {
        return Some(report);
    }
    say(server, id, change, report);
    None
}

/// Makes `step` with the view of a turn among the views of the
/// server, also when its folder went and the turn holds it as `gone`.
fn present<W, T, F>(server: &mut Server<W>, gone: &mut Option<Box<View>>, step: F) -> T
where
    F: FnOnce(&mut Server<W>) -> T,
{
    let Some(view) = gone.take() else {
        return step(server);
    };
    server.views.push(*view);
    let made = step(server);
    *gone = server.views.pop().map(Box::new);
    made
}

/// Leaves the view `view`, whose folder went, to the diagnosis that
/// is under way, if that has yet to diagnose it.
pub fn outlive<W>(server: &mut Server<W>, view: View) {
    let turns = server.round.iter_mut().flat_map(|round| &mut round.turns);
    let waits = |turn: &&mut Turn| turn.view == view.id && !matches!(turn.stage, Stage::Done);
    if let Some(turn) = turns.into_iter().find(waits) {
        turn.gone = Some(Box::new(view));
    }
}

/// The place of the turn of `round` whose view is to be diagnosed in
/// full first, if that is due.
fn due_whole(round: &Round) -> Option<usize> {
    let whole = |(place, turn): (usize, &Turn)| match turn.stage {
        Stage::Whole(at) => Some((at, place)),
        Stage::Load(_) | Stage::Fast | Stage::Telling(_) | Stage::Done => None,
    };
    let (at, place) = round.turns.iter().enumerate().filter_map(whole).min()?;
    (at <= Instant::now()).then_some(place)
}

/// Makes the next step of `round`, and returns whether one is left.
fn advance<W: Write + Send>(server: &mut Server<W>, round: &mut Round) -> bool {
    let change = round.change;
    let is = |test: fn(&Stage) -> bool| move |turn: &&mut Turn| test(&turn.stage);
    let loads = is(|stage| matches!(stage, Stage::Load(_)));
    if let Some(turn) = round.turns.iter_mut().find(loads) {
        if let Some(place) = place_of(server, turn.view) {
            diagnose::await_initialized(server, place);
        }
        if let Stage::Load(at) = turn.stage {
            turn.stage = Stage::Whole(at);
        }
        return true;
    }
    if let Some(turn) = round
        .turns
        .iter_mut()
        .find(is(|stage| matches!(stage, Stage::Fast)))
    {
        let at = present(server, &mut turn.gone, |server| {
            fast(server, turn.view, &turn.uris)
        });
        turn.stage = Stage::Whole(at);
        return true;
    }
    let telling = is(|stage| matches!(stage, Stage::Telling(_)));
    if let Some(turn) = round.turns.iter_mut().find(telling) {
        let Stage::Telling(report) = std::mem::replace(&mut turn.stage, Stage::Done) else {
            return true;
        };
        let id = turn.view;
        let warned = present(server, &mut turn.gone, |server| warn(server, id, change));
        if warned {
            say(server, id, change, report);
            return true;
        }
        turn.stage = Stage::Telling(report);
    }
    if let Some(turn) = due_whole(round).and_then(|place| round.turns.get_mut(place)) {
        let id = turn.view;
        let report = present(server, &mut turn.gone, |server| {
            place_of(server, id).map(|place| diagnose::whole(server, place))
        });
        turn.stage = report.map_or(Stage::Done, Stage::Telling);
        return true;
    }
    if round
        .turns
        .iter()
        .any(|turn| !matches!(turn.stage, Stage::Done))
    {
        return true;
    }
    let report = orphans::diagnose(server);
    diagnostics::update_orphans(server, change, report);
    false
}

/// Puts `round` back as the diagnosis under way, or ends it if
/// nothing is left of it and nothing waits for it.
fn keep<W: Write>(server: &mut Server<W>, round: Round) {
    if round.over && !round.held {
        round.end(&server.link);
    } else {
        server.round = Some(round);
    }
}

/// Makes the next step of the diagnosis that is under way, if one is:
/// a part of the diagnosis of one view, or at the end what is said of
/// the open files without a package.
pub fn step<W: Write + Send>(server: &mut Server<W>) {
    let Some(mut round) = server.round.take() else {
        return;
    };
    round.over = round.over || !advance(server, &mut round);
    keep(server, round);
}

/// Takes note that the request that brought the last change is
/// answered but for its answer itself.
pub fn answered<W: Write>(server: &mut Server<W>) {
    if let Some(mut round) = server.round.take() {
        round.held = false;
        keep(server, round);
    }
}

/// Makes the steps of the diagnosis that are due by now, for a
/// request that waits for the editor: gopls diagnoses beside it.
pub fn step_due<W: Write + Send>(server: &mut Server<W>) {
    let due = |server: &Server<W>| {
        let look = status::due(server);
        let round = server.round.as_ref();
        round.is_some_and(|round| round.due(look) <= Instant::now())
    };
    while due(server) {
        step(server);
    }
}
