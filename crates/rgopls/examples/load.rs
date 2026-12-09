//! Times a load of packages against a `go` command that prints a list
//! held in a file, and prints one line per case in the form of the
//! `stopwatch` crate.
//!
//! `load/0` lists nothing: what the three starts of the command cost.
//! `load/200` lists 200 packages of one module, each with five files
//! and up to eight imports. The work of a case is the number of its
//! packages.
//!
//! `record.sh bench` in `tools/gofixtures` times `packages.Load` of
//! go/packages, as gopls calls it, against the same command.

use std::fs;
use std::io;
use std::time::SystemTime;

use rgopls::gocommand::Surroundings;
use rgopls::load::{Request, list};

/// What `go list` prints for `count` packages of one module: package
/// `index` has five files and imports the eight packages before it.
fn listing(count: usize) -> String {
    const FILES: &str = r#""f0.go","f1.go","f2.go","f3.go","f4.go""#;
    const MODULE: &str =
        r#"{"Path":"m","Main":true,"Dir":"/w","GoMod":"/w/go.mod","GoVersion":"1.27"}"#;
    let package = |index: usize| {
        let before = index.saturating_sub(8)..index;
        let imports: Vec<String> = before.map(|to| format!("\"m/p{to}\"")).collect();
        format!(
            "{{\"ImportPath\":\"m/p{index}\",\"Dir\":\"/w/p{index}\",\"Name\":\"p{index}\",\
             \"GoFiles\":[{FILES}],\"CompiledGoFiles\":[{FILES}],\"Imports\":[{}],\
             \"Module\":{MODULE}}}\n",
            imports.join(",")
        )
    };
    let packages: Vec<String> = (0..count).map(package).collect();
    packages.concat()
}

fn main() -> io::Result<()> {
    let home = recorded::scratch("loadbench")?;
    let host = Surroundings::new([("PATH".into(), home.clone().into_os_string())]);
    for count in [0, 200] {
        let file = home.join(format!("listing{count}"));
        fs::write(&file, listing(count))?;
        let script = format!(
            "#!/bin/sh\ncase \"$*\" in\n*ReleaseTags*) echo '[go1.1 go1.27]' ;;\n\
             *GOARCH*) echo 'amd64 gc' ;;\n*) exec /bin/cat {} ;;\nesac\n",
            file.display()
        );
        recorded::program(&home.join("go"), &script)?;
        let request = Request {
            host: &host,
            dir: "/tmp",
            env: &[],
            build_flags: &[],
            query: &["./...".to_owned()],
            unsaved: &[],
            tell: None,
            now: SystemTime::now,
        };
        let load = || list(&request).map_or(0, |loaded| loaded.packages.len());
        stopwatch::report(&format!("load/{count}"), load)?;
    }
    fs::remove_dir_all(home)
}
