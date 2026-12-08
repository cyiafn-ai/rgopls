//! Holds rgopls to `passing.txt`, the marker tests of gopls that it
//! passes: a listed test has to pass. With `RGOPLS_UNLISTED_TIMEOUT`
//! set, the other tests run too, each waiting that many seconds for the
//! server, and one that passes has to be listed.

#[cfg(test)]
mod tests {
    use std::env;
    use std::fs;
    use std::path::PathBuf;
    use std::process::{Command, Stdio};
    use std::thread;
    use std::time::Duration;

    use marker::{GO_MINOR, Host, Suite};

    /// A file of the repository.
    fn file(path: &str) -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(path)
    }

    /// The list of the tests that rgopls passes.
    fn passing() -> String {
        fs::read_to_string(file("crates/rgopls/passing.txt")).unwrap()
    }

    #[test]
    fn the_list_is_in_order_and_names_tests_that_gopls_passes() {
        let (passing, ported) = (
            passing(),
            fs::read_to_string(file("crates/marker/ported.txt")).unwrap(),
        );
        let (passing, ported) = (marker::listed(&passing), marker::listed(&ported));
        let unknown = passing.iter().filter(|name| !ported.contains(name));
        let unknown: Vec<&&str> = unknown.collect();
        assert_eq!(unknown, [&""; 0], "not in ported.txt");
        let mut ordered = passing.clone();
        ordered.sort_unstable();
        ordered.dedup();
        assert_eq!(passing, ordered, "in order, each name once");
    }

    #[test]
    fn rgopls_passes_the_listed_tests() {
        let passing = passing();
        let listed = marker::listed(&passing);
        let unlisted = env::var("RGOPLS_UNLISTED_TIMEOUT")
            .ok()
            .map(|seconds| Duration::from_secs(seconds.parse().unwrap()));
        if listed.is_empty() && unlisted.is_none() {
            return;
        }
        let host = Host::detect().unwrap();
        // The expected output of the tests is what go1.27 gives.
        assert_eq!(host.go_command, GO_MINOR, "the `go` that is first in PATH");
        let tests = file("third_party/gopls/marker/testdata");
        let scratch = recorded::scratch("rgopls-marker").unwrap();
        let suite = Suite {
            tests: &tests,
            scratch: &scratch,
            only: "",
            jobs: thread::available_parallelism().map_or(4, usize::from),
            host,
            timeout: Duration::from_secs(120),
        };
        let server = || {
            let mut command = Command::new(env!("CARGO_BIN_EXE_rgopls"));
            command.stderr(Stdio::null());
            command
        };
        let names: Vec<String> = listed.iter().map(|name| (*name).to_owned()).collect();
        let mut ended = marker::run_named(&suite, &names, server);
        if let Some(timeout) = unlisted {
            let mut rest = marker::names(&tests).unwrap();
            rest.retain(|name| !listed.contains(&&**name));
            ended.extend(marker::run_named(
                &Suite { timeout, ..suite },
                &rest,
                server,
            ));
        }
        fs::remove_dir_all(&scratch).unwrap();
        let wrong = marker::against_list(&passing, &ended);
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }
}
