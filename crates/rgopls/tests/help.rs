//! The help of the `rgopls` binary, compared with the files in which
//! gopls keeps its own help: gopls's `TestHelpFiles`, `TestVerboseHelp`
//! and `TestHelpTree`, from `internal/cmd/help_test.go`.

#[cfg(test)]
mod tests {
    use std::fs;
    use std::io;
    use std::path::PathBuf;
    use std::process::{Command, Output};

    use goregexp::Regex;
    use rgopls::cli::ROOT;

    /// What the binary prints for `args`, and how it exits.
    fn rgopls(args: &[&str]) -> io::Result<Output> {
        Command::new(env!("CARGO_BIN_EXE_rgopls"))
            .args(args)
            .output()
    }

    /// The directory of gopls's help files.
    fn usage() -> PathBuf {
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../third_party/gopls");
        [root, "cmd", "usage"].iter().collect()
    }

    /// Checks that `args` print the help in the file called `name`, on the
    /// standard output and with success.
    fn prints(args: &[&str], name: &str) {
        let want = fs::read_to_string(usage().join(name)).unwrap();
        let output = rgopls(args).unwrap();
        assert_eq!(output.status.code(), Some(0), "{args:?}");
        assert_eq!(String::from_utf8_lossy(&output.stdout), want, "{args:?}");
        assert_eq!(String::from_utf8_lossy(&output.stderr), "", "{args:?}");
    }

    #[test]
    fn every_command_prints_the_help_of_gopls() {
        prints(&["-h"], "usage.hlp");
        for command in ROOT.children {
            prints(&[command.name, "-h"], &format!("{}.hlp", command.name));
        }
        // One file for each command, two for the root command, and one for
        // `bug`, a command that gopls no longer has.
        let files = fs::read_dir(usage()).unwrap().count();
        assert_eq!(files, ROOT.children.len() + 3);
    }

    #[test]
    fn verbose_help_lists_the_internal_commands() {
        prints(&["-v", "-h"], "usage-v.hlp");
    }

    /// A case of gopls's `TestHelpTree`.
    struct Case {
        /// The arguments.
        args: &'static [&'static str],
        /// Whether the binary exits with success. Then the patterns match
        /// the standard output and the standard error is empty; otherwise it
        /// is the other way around.
        success: bool,
        /// The patterns, in the syntax of Go's `regexp`.
        patterns: &'static [&'static str],
    }

    const TREE: &[Case] = &[
        Case {
            args: &["help"],
            success: true,
            patterns: &[
                "gopls is a Go language server",
                "https://go.dev/gopls/features",
                "Usage:",
                "Command:",
                "  links.*list links in a file",
            ],
        },
        Case {
            args: &["help", "remote"],
            success: true,
            patterns: &[
                "interact with the gopls daemon",
                "Usage:",
                "Subcommand:",
                "  sessions.*print information about current gopls sessions",
            ],
        },
        Case {
            args: &["help", "remote", "sessions"],
            success: true,
            patterns: &[
                "print information about current gopls sessions",
                "Usage:",
                "list sessions for the default daemon",
            ],
        },
        Case {
            args: &["help", "remote", "nonesuch"],
            success: false,
            patterns: &["gopls: no such subcommand: remote nonesuch"],
        },
    ];

    #[test]
    fn help_walks_down_the_tree_of_commands() {
        for case in TREE {
            let output = rgopls(case.args).unwrap();
            assert_eq!(output.status.success(), case.success, "{:?}", case.args);
            let (full, empty) = if case.success {
                (output.stdout, output.stderr)
            } else {
                (output.stderr, output.stdout)
            };
            assert_eq!(String::from_utf8_lossy(&empty), "", "{:?}", case.args);
            for pattern in case.patterns {
                let found = Regex::new(pattern).unwrap().is_match(&full);
                assert!(found, "{:?}: no match for {pattern}", case.args);
            }
        }
    }

    #[test]
    fn a_command_that_would_run_says_it_is_not_built() {
        let output = rgopls(&["-v", "version", "-json"]).unwrap();
        assert_eq!(output.status.code(), Some(1));
        assert_eq!(String::from_utf8_lossy(&output.stdout), "");
        let said = "rgopls: the command 'gopls version' is not built yet\n";
        assert_eq!(String::from_utf8_lossy(&output.stderr), said);
    }
}
