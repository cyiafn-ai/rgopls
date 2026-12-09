//! The directives: the comparison with Go's `Parse`, `ParseWork` and
//! `ParseLax` on recorded answers.

use std::fmt::Write as _;

use gosyntax::literal::{quote, quote_bytes};

use super::super::{
    Entry, File, FileSyntax, Godebug, LineId, ParseErrors, Replace, Text, WorkFile, format,
};
use super::{compare_recorded, compare_seeds};

/// The value of a directive, quoted as Go's `%q` writes a string.
fn value(file: &FileSyntax, text: Text) -> String {
    quote_bytes(file.text(text))
}

/// Where the line of a directive starts, as `line:rune:byte`.
fn place(file: &FileSyntax, id: LineId) -> String {
    let at = file.position(file.line(id).unwrap().start);
    format!("{}:{}:{}", at.line, at.rune, at.byte)
}

/// Writes the errors of one half of an answer.
fn failures(out: &mut String, half: &str, errors: &ParseErrors) {
    writeln!(out, "{half} error {}", errors.list().len()).unwrap();
    for error in errors.list() {
        let (at, message) = (error.pos(), quote(error.message()));
        let whole = quote(&error.to_string());
        writeln!(
            out,
            "at {}:{}:{} {message} {whole}",
            at.line, at.rune, at.byte
        )
        .unwrap();
    }
}

/// Writes directives with one value each.
fn entries(out: &mut String, file: &FileSyntax, name: &str, list: &[Entry]) {
    for entry in list {
        let (text, at) = (value(file, entry.value), place(file, entry.syntax));
        writeln!(out, "{name} {text} {at}").unwrap();
    }
}

/// Writes the directives that both kinds of file have.
fn shared(out: &mut String, file: &FileSyntax, godebugs: &[Godebug], replaces: &[Replace]) {
    for godebug in godebugs {
        let (key, text) = (value(file, godebug.key), value(file, godebug.value));
        writeln!(out, "godebug {key} {text} {}", place(file, godebug.syntax)).unwrap();
    }
    for replace in replaces {
        let old = [replace.old.path, replace.old.version].map(|text| value(file, text));
        let new = [replace.new.path, replace.new.version].map(|text| value(file, text));
        let at = place(file, replace.syntax);
        writeln!(out, "replace {} {} {at}", old.join(" "), new.join(" ")).unwrap();
    }
}

/// What `read`, [`File::parse`] or [`File::parse_lax`], makes of
/// `text`, in the form that `tools/gofixtures -rules` writes for Go's
/// `Parse` and `ParseLax` as the part of the answer named `half`.
fn dump_mod(out: &mut String, half: &str, read: Result<File, ParseErrors>) {
    let parsed = match read {
        Ok(parsed) => parsed,
        Err(errors) => return failures(out, half, &errors),
    };
    let file = &parsed.syntax;
    writeln!(out, "{half} ok").unwrap();
    if let Some(module) = parsed.module {
        let (path, why) = (value(file, module.value), quote_bytes(&parsed.deprecated()));
        writeln!(out, "module {path} {why} {}", place(file, module.syntax)).unwrap();
    }
    entries(out, file, "go", parsed.go.as_slice());
    entries(out, file, "toolchain", parsed.toolchain.as_slice());
    shared(out, file, &parsed.godebugs, &parsed.replaces);
    for require in &parsed.requires {
        let module = [require.module.path, require.module.version].map(|text| value(file, text));
        let (indirect, at) = (require.indirect, place(file, require.syntax));
        writeln!(out, "require {} {indirect} {at}", module.join(" ")).unwrap();
    }
    for exclude in &parsed.excludes {
        let module = [exclude.module.path, exclude.module.version].map(|text| value(file, text));
        writeln!(
            out,
            "exclude {} {}",
            module.join(" "),
            place(file, exclude.syntax)
        )
        .unwrap();
    }
    for retract in &parsed.retracts {
        let bounds = [retract.low, retract.high].map(|text| value(file, text));
        let why = quote_bytes(&parsed.comment(retract.syntax));
        let at = place(file, retract.syntax);
        writeln!(out, "retract {} {why} {at}", bounds.join(" ")).unwrap();
    }
    entries(out, file, "tool", &parsed.tools);
    entries(out, file, "ignore", &parsed.ignores);
    writeln!(out, "format {}", quote_bytes(&format(file))).unwrap();
}

/// What [`WorkFile::parse`] makes of `text`, in the form that
/// `tools/gofixtures -rules` writes for Go's `ParseWork`.
fn dump_work(out: &mut String, text: &[u8]) {
    let parsed = match WorkFile::parse("go.work", text) {
        Ok(parsed) => parsed,
        Err(errors) => return failures(out, "work", &errors),
    };
    let file = &parsed.syntax;
    out.push_str("work ok\n");
    entries(out, file, "go", parsed.go.as_slice());
    entries(out, file, "toolchain", parsed.toolchain.as_slice());
    shared(out, file, &parsed.godebugs, &parsed.replaces);
    entries(out, file, "use", &parsed.uses);
    writeln!(out, "format {}", quote_bytes(&format(file))).unwrap();
}

/// The three parts of the answer for `text`.
fn dump(text: &[u8]) -> String {
    let mut out = String::new();
    dump_mod(&mut out, "mod", File::parse("go.mod", text));
    dump_work(&mut out, text);
    dump_mod(&mut out, "lax", File::parse_lax("go.mod", text));
    out
}

/// Each text of `rules.tsv` gets the answer that Go 1.27.0 with x/mod
/// v0.41.0 gave, as a `go.mod` file, as a `go.work` file and as the
/// `go.mod` file of a dependency: the same
/// errors at the same places, or the same directives and the same
/// formatted file. The texts are the seeds of `tools/gofixtures`: every
/// directive in its good and bad forms.
#[test]
fn the_seeds_get_the_answers_of_go() {
    compare_seeds(include_bytes!("rules.tsv"), dump, 244);
}

/// With `GOMODFILE_RULES` naming the file that `tools/gofixtures -rules`
/// writes, every text there gets the answer Go gave too.
#[test]
fn rules_agree_with_go() {
    compare_recorded("GOMODFILE_RULES", dump);
}
