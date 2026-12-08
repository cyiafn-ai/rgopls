//! gopls's `TestNormalize`, from `internal/cmd/normalize_test.go`.

use super::super::normalize::normalize;

/// The cases of the test in gopls, one a line: the name, the arguments,
/// the command they name, the arguments that are flags of the root
/// command, the arguments of the command, and a part of the error.
/// Words have spaces between them, and `""` is an empty word. Where
/// there is an error, the command is checked only if both sides name one.
const CASES: &str = "\
# Implicit & Explicit Serve\n\
VSCodeGo_Default |  | serve |  |  | \n\
GlobalFlagDefaultsToServe | -v | serve | -v |  | \n\
VSCodeGo_RPCTrace | -rpc.trace | serve |  | -rpc.trace | \n\
VSCodeGo_RPCTraceServe | -rpc.trace serve | serve |  | -rpc.trace | \n\
XTools_ServeDebug | serve -debug=localhost:6060 | serve |  | -debug=localhost:6060 | \n\
GlobalFlagBeforeExplicitServe | -otel=http://localhost:4318 serve | serve | -otel=http://localhost:4318 |  | \n\
# Non-Serve Subcommands\n\
OtherCases_Version | version | version |  |  | \n\
XTools_Help | help | help |  |  | \n\
XTools_References | references ./gopls/main.go:35:8 | references |  | ./gopls/main.go:35:8 | \n\
ReferencesWithRemoteDebugStrict | references -remote.debug=:0 ./gopls/main.go:35:8 | references |  | -remote.debug=:0 ./gopls/main.go:35:8 | \n\
ModernRemoteSessionsStrict_Valid | remote sessions -remote=localhost:12345 | remote |  | sessions -remote=localhost:12345 | \n\
ModernRemoteDebugStrict_Valid | remote debug -remote=localhost:8082 localhost:8083 | remote |  | debug -remote=localhost:8082 localhost:8083 | \n\
VSCodeGo_Vulncheck | vulncheck -- -mode=convert -show=color | vulncheck |  | -- -mode=convert -show=color | \n\
OtherCases_VerboseExecuteServe | -v execute serve | execute | -v | serve | \n\
OtherCases_UnknownAppFlag | -nope execute |  |  |  | unknown flag: -nope\n\
# Edge cases\n\
AppFlagWithDoubleDash | --verbose check foo.go | check | --verbose | foo.go | \n\
AppFlagWithTripleDash | ---foo |  |  |  | unknown flag: ---foo\n\
ServeFlagWithSpaceArg | -listen localhost:3000 | serve |  | -listen localhost:3000 | \n\
LogfileWithSpaceServe | -logfile serve | serve |  | -logfile serve | \n\
GlobalAndServeFlagsHoist | -listen=localhost:3000 -v | serve | -v | -listen=localhost:3000 | \n\
GlobalAndServeFlagsHoistMixed | -listen localhost:3000 -v | serve | -v | -listen localhost:3000 | \n\
DoubleDashPositional | -- foo | serve |  | foo | \n\
DoubleDashFlag | -- -v | serve |  | -v | \n\
UnknownFlagInServe | -unknown |  |  |  | unknown flag: -unknown\n\
GlobalFlagWithSpaceArgBeforeCheck | -otel http://localhost check file.go | check | -otel http://localhost | file.go | \n\
ImplicitServePositional | -listen=localhost:3000 foo |  |  |  | unknown command \"foo\"\n\
RemoteFlagBeforeServeCompat | -remote=auto serve | serve | -remote=auto |  | \n\
RemoteFlagDefaultsToServe | -remote=auto | serve | -remote=auto |  | \n\
RemoteFlagsDefaultToServe | -remote=auto -remote.debug=localhost:8080 | serve | -remote=auto -remote.debug=localhost:8080 |  | \n\
RepeatedSubcommandFlags | -listen localhost:3000 -listen localhost:4000 | serve |  | -listen localhost:3000 -listen localhost:4000 | \n\
BooleanFlagInlineTrue | -v=true | serve | -v=true |  | \n\
GlobalFlagTrailingEqual | -v= | serve | -v= |  | \n\
ServeFlagTrailingEqual | -listen= | serve |  | -listen= | \n\
EmptyArgumentImplicitServe | \"\" |  |  |  | unknown command \"\"\n\
EmptyArgumentAsGlobalFlagValue | -otel \"\" check | check | -otel \"\" |  | \n\
RepeatedExplicitServeSubcommand | serve serve | serve |  | serve | \n\
GlobalHelpFlagDefaultsToServe | -help | serve | -help |  | \n\
# Regression Tests: Reflection-based flag separation & misplaced flags\n\
SeparateProfileFlagFromServeFlag | -profile.cpu=cpu.prof -listen=localhost:8080 | serve | -profile.cpu=cpu.prof | -listen=localhost:8080 | \n\
SeparateVeryVerboseAndProfileFromServeFlags | -vv -listen localhost:8080 -profile.mem=mem.prof | serve | -vv -profile.mem=mem.prof | -listen localhost:8080 | \n\
MisplacedServeListenFlagBeforeCheck | -listen=localhost:8080 check file.go | check |  |  | flag -listen belongs to subcommand serve\n\
MisplacedServeLogfileFlagBeforeVersion | -logfile=gopls.log version | version |  |  | flag -logfile belongs to subcommand serve\n\
# Error Scenarios\n\
MissingGlobalFlagValue | -otel |  |  |  | flag needs an argument\n\
MissingServeFlagValue | -listen |  |  |  | flag needs an argument\n\
SubcommandFlagBeforeSubcommandFail | -listen=:0 references ./gopls/main.go:35:8 | references |  |  | flag -listen belongs to subcommand serve\n\
";

/// The words of one field of a case.
fn words(field: &str) -> Vec<&str> {
    let words = field.split(' ').filter(|word| !word.is_empty());
    words
        .map(|word| if word == "\"\"" { "" } else { word })
        .collect()
}

/// Checks one case, whose fields are in `fields`.
fn check(name: &str, fields: &[&str]) {
    let &[args, command, global, rest, wrong] = fields else {
        panic!("{name}: {fields:?}");
    };
    let normalized = normalize(&words(args));
    if wrong.is_empty() {
        let chosen = normalized.unwrap();
        assert_eq!(chosen.command.name, command, "{name}");
        assert_eq!(chosen.global, words(global), "{name}");
        assert_eq!(chosen.args, words(rest), "{name}");
        return;
    }
    let refused = normalized.unwrap_err();
    assert!(
        refused.message.contains(wrong),
        "{name}: {}",
        refused.message
    );
    if let Some(named) = refused.command {
        assert!(command.is_empty() || named.name == command, "{name}");
    }
}

#[test]
fn arguments_are_sorted_as_gopls_sorts_them() {
    let mut count = 0;
    for case in CASES.lines().filter(|case| !case.starts_with('#')) {
        let fields: Vec<&str> = case.split('|').map(str::trim).collect();
        let (name, fields) = fields.split_first().unwrap();
        check(name, fields);
        count += 1;
    }
    assert_eq!(count, 44);
}
