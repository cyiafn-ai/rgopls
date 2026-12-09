//! A run of the `go` command as an answer: the second half of
//! go/packages' `invokeGo`, which takes many a failure for one.

use gosyntax::literal::quote;

use crate::gocommand::{Failure, Ran};

use super::package::ARGUMENTS;

/// A package that stands for an error of the `go` command, as
/// `invokeGo` writes one: `go list -e` should have listed it.
fn stand_in(path: &str, stderr: &str) -> Vec<u8> {
    let error = quote(stderr.trim_matches('\n'));
    let path = quote(path);
    format!(r#"{{"ImportPath": {path},"Incomplete": true,"Error": {{"Pos": "","Err": {error}}}}}"#)
        .into_bytes()
}

/// Whether Go takes `ch` for a character of an import path.
fn in_package_path(ch: char) -> bool {
    const OTHER: &str = "!\"#$%&'()*,:;<=>?[\\]^`{|}\u{fffd}";
    ch != ' ' && gounicode::is_print(ch) && !OTHER.contains(ch)
}

/// What `go list` listed, from a run `ran` of it: the second half of
/// `invokeGo`, which takes many a failure for an answer. `named_file`
/// says whether an argument named a Go file.
pub fn listed(ran: Ran, named_file: bool) -> Result<Vec<u8>, String> {
    const NO_DIRECTORY: &str = "no such directory";
    let Some(failure) = &ran.failure else {
        return Ok(ran.out);
    };
    if *failure == Failure::Missing {
        let missing = "executable file not found in $PATH";
        return Err(format!("'go list' driver requires 'go', but {missing}"));
    }
    if !failure.ended() {
        return Err(format!("couldn't run 'go': {}", failure.raw()));
    }
    let stderr = gounicode::lossy(&ran.err);
    let says = |text: &str| stderr.contains(text);
    let friendly = || ran.friendly().unwrap_or_default();
    if says("flag provided but not defined") {
        let raw = failure.raw();
        return Err(format!("unsupported version of go: {raw}: {stderr}"));
    }
    if says("unexpected directory layout") || says("go: no such tool") {
        return Err(friendly());
    }
    // An error of the C compiler under the name of a package, or of
    // pkg-config: the packages are listed all the same.
    if let Some(message) = stderr.strip_prefix("# ") {
        let after = message.trim_start_matches(in_package_path);
        if after.starts_with('\n') || message.starts_with("pkg-config") {
            return Ok(ran.out);
        }
    }
    if says("named files must be .go files") || says("named files must all be in one directory") {
        return Ok(stand_in(ARGUMENTS, &stderr));
    }
    if let Some((_, rest)) = stderr.split_once(NO_DIRECTORY) {
        return Ok(stand_in(rest.trim(), &stderr));
    }
    let nowhere = [
        "no such file or directory",
        "The system cannot find the file specified",
        "The system cannot find the path specified",
        "outside available modules",
        "outside module root",
    ];
    if nowhere.iter().any(|text| says(text)) {
        return Ok(stand_in(ARGUMENTS, &stderr));
    }
    if says("no Go files in") {
        if !ran.out.is_empty() {
            return Ok(ran.out);
        }
        // The path of the package stands before the first colon.
        let built = stderr.strip_prefix("go build ");
        let path = built.and_then(|rest| rest.split_once(':'));
        return Ok(stand_in(path.map_or("", |(path, _)| path), &stderr));
    }
    if named_file {
        Ok(ran.out)
    } else {
        Err(friendly())
    }
}
