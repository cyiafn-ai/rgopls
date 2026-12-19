#!/bin/sh
# Builds the recorder inside a copy of the gopls module and runs it.
#
#   record.sh table            writes src/cli/table/commands.rs and flags.rs,
#                              src/serve/table/methods.rs,
#                              src/version/modules.rs and
#                              src/views/table.rs
#   record.sh seeds            writes src/cli/tests/lines.tsv,
#                              src/serve/tests/sessions.tsv with
#                              settings.tsv, progress.tsv, documents.tsv,
#                              folders.tsv, goenv.tsv, loads.tsv and
#                              kept.tsv, files.tsv, asked.tsv,
#                              taken.tsv, retuned.tsv, landed.tsv,
#                              reloaded.tsv, folded.tsv, selected.tsv,
#                              symbolled.tsv, formatted.tsv, typed.tsv,
#                              highlit.tsv, defined.tsv,
#                              referenced.tsv, swept.tsv,
#                              sweptlib.tsv, hovered.tsv,
#                              hoveredexpr.tsv, hoveredvar.tsv, hoveredfield.tsv, hoveredfunc.tsv, hoveredbuiltin.tsv, hoveredtype.tsv, hoveredpkg.tsv, hoveredcase.tsv, hoveredconst.tsv, typedefed.tsv, implemented.tsv, implacross.tsv, renamed.tsv, renamedto.tsv, renamedx.tsv, renamedd.tsv, referencedm.tsv, referencedma.tsv, referencedml.tsv, tokened.tsv, tokenedt.tsv, sought.tsv, soughtc.tsv, soughtq.tsv, soughtf.tsv, soughtx.tsv, hinted.tsv, hinteda.tsv, hintedb.tsv, hintedc.tsv, hintedx.tsv,
#                              renamedg.tsv, renamedgx.tsv, renamedgu.tsv, renamedm.tsv, renamedmx.tsv, renamedmb.tsv, renamedmc.tsv, renamedms.tsv, renamedma.tsv, renamedp.tsv, regrouped.tsv, actioned.tsv, actionedn.tsv, actionedt.tsv, resolved.tsv, resolvedn.tsv, resolvedx.tsv, resolvedxa.tsv, resolvedxb.tsv, executed.tsv, executedn.tsv, executedx.tsv, executedxa.tsv, filled.tsv, fillednodes.tsv, filledv.tsv, completed.tsv, completeds.tsv, completedr.tsv, completedl.tsv and completedp.tsv there, executedx.tsv and executedxa.tsv there,
#                              the files of
#                              src/serve/tests/folders,
#                              src/settings/tests/seeds.tsv, the seeds
#                              alone, src/settings/tests/defaults.tsv
#                              and src/settings/tests/changes.tsv,
#                              src/load/listed.tsv,
#                              src/metadata/graphs.tsv,
#                              src/filters/seeds.tsv,
#                              src/golang/folding.tsv, selection.tsv,
#                              enclosing.tsv, highlight.tsv and
#                              objectpath.tsv, and
#                              src/golang/mend/mended.tsv,
#                              src/golang/symbols/symbols.tsv and
#                              src/golang/goimports/fixed.tsv
#   record.sh stdlib           writes src/golang/stdlib/symbols.tsv, the
#                              manifest of the standard library
#   record.sh importfix > FILE records the edits that add an import to
#                              30,000 made-up files, for RGOPLS_IMPORTFIX
#   record.sh all > FILE       records 30,000 argument lists for RGOPLS_LINES
#   record.sh sessions > FILE  records 12,000 sessions for RGOPLS_SESSIONS
#   record.sh landed > FILE    records 5,000 sessions with a go command
#                              that lists packages, for RGOPLS_SESSIONS
#   record.sh folded > FILE    records 5,000 sessions with requests
#                              for folding ranges, for RGOPLS_SESSIONS
#   record.sh selected > FILE  records 5,000 sessions with requests
#                              for selection ranges, for RGOPLS_SESSIONS
#   record.sh symbolled > FILE records 5,000 sessions with requests
#                              for document symbols, for RGOPLS_SESSIONS
#   record.sh formatted > FILE records 5,000 sessions with requests
#                              for formatting, for RGOPLS_SESSIONS
#   record.sh typed > FILE     records 5,000 sessions with packages
#                              whose types gopls checks, for
#                              RGOPLS_SESSIONS
#   record.sh highlit > FILE   records 5,000 sessions with requests
#                              for highlights, for RGOPLS_SESSIONS
#   record.sh defined > FILE   records 5,000 sessions with requests
#                              for definitions, for RGOPLS_SESSIONS
#   record.sh referenced > FILE records 5,000 sessions with requests
#                              for references, for RGOPLS_SESSIONS
#   record.sh hovered > FILE   records 5,000 sessions with requests
#                              for hovers, for RGOPLS_SESSIONS
#   record.sh typedefed > FILE records 5,000 sessions with requests
#                              for type definitions, for RGOPLS_SESSIONS
#   record.sh implemented > FILE records 5,000 sessions with requests
#                              for implementations, for RGOPLS_SESSIONS
#   record.sh referencedm > FILE records 5,000 sessions with requests
#                              for references in files with methods, for
#                              RGOPLS_SESSIONS
#   record.sh tokened > FILE records 5,000 sessions with requests
#                              for semantic tokens, for RGOPLS_SESSIONS
#   record.sh sought > FILE records 5,000 sessions with requests
#                              for workspace symbols, for RGOPLS_SESSIONS
#   record.sh hinted > FILE records 5,000 sessions with requests
#                              for inlay hints, for RGOPLS_SESSIONS
#   record.sh renamed > FILE records 5,000 sessions with requests
#                              to rename, for RGOPLS_SESSIONS
#   record.sh regrouped > FILE records 5,000 sessions whose open files
#                              make gopls want views of their own, for
#                              RGOPLS_SESSIONS
#   record.sh actioned > FILE records 5,000 sessions with requests
#                              for code actions, for RGOPLS_SESSIONS
#   record.sh resolved > FILE records 5,000 sessions that resolve
#                              code actions, for RGOPLS_SESSIONS
#   record.sh executed > FILE records 5,000 sessions that run fixes
#                              with workspace/executeCommand, for
#                              RGOPLS_SESSIONS
#   record.sh filled > FILE records 5,000 sessions that ask to fill
#                              switches, for RGOPLS_SESSIONS
#   record.sh highlight > FILE records what gopls highlights in 3,000
#                              files, for RGOPLS_HIGHLIGHT
#   record.sh objectpath > FILE records the object paths of the
#                              identifiers of 30,000 files, for
#                              RGOPLS_OBJECTPATH
#   record.sh settings > FILE  records 100,000 inputs of Options.Set for
#                              RGOPLS_SETTINGS
#   record.sh changes > FILE   records whether the options of a folder
#                              count as changed after 60,000 changes of
#                              settings, for RGOPLS_CHANGES
#   record.sh views > FILE     records the views of 200,000 made-up
#                              workspaces for RGOPLS_VIEWS
#   record.sh constraints > FILE  records the build constraints of
#                              300,000 made-up files for RGOPLS_CONSTRAINTS
#   record.sh listed > FILE    records what go/packages' Load makes of
#                              20,000 made-up answers of the go command,
#                              for RGOPLS_LISTED
#   record.sh graphs > FILE    records the package graphs gopls makes of
#                              20,000 made-up loads, for RGOPLS_GRAPHS
#   record.sh filters > FILE   records what gopls's directory filters
#                              say of 100,000 made-up cases, for
#                              RGOPLS_FILTERS
#   record.sh folding > FILE   records what gopls folds in 30,000 edited
#                              files of its own source, for
#                              RGOPLS_FOLDING
#   record.sh selection > FILE records what gopls answers for selection
#                              ranges in 30,000 edited files, for
#                              RGOPLS_SELECTION
#   record.sh symbols > FILE   records the document symbols gopls finds
#                              in 30,000 edited files, for RGOPLS_SYMBOLS
#   record.sh mended > FILE    records what gopls's parse makes of 30,000
#                              edited files with syntax errors, for
#                              RGOPLS_MENDED
#   record.sh enclosing > FILE records the paths that enclose ten parts
#                              of each of 30,000 edited files, for
#                              RGOPLS_ENCLOSING
#   record.sh bench            times gopls's choice of views on the cases
#                              of examples/views.rs and go/packages'
#                              Load on those of examples/load.rs, in the
#                              lines of the stopwatch crate
#
# It needs the go command, which fetches go1.27.0 and gopls v0.24.0 through
# the module proxy. Nothing in the gate runs it.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
crate=$(cd "$here/../.." && pwd)
work=${RGOPLS_RECORD_DIR:-${TMPDIR:-/tmp}/rgopls-record}
export GOTOOLCHAIN=go1.27.0 GOFLAGS=-mod=mod
if [ ! -x "$work/gopls" ] || [ ! -d "$work/src" ]; then
    rm -rf "$work"
    mkdir -p "$work"
    GOBIN="$work" go install golang.org/x/tools/gopls@v0.24.0
    cp -R "$(go env GOMODCACHE)/golang.org/x/tools/gopls@v0.24.0" "$work/src"
    chmod -R u+w "$work/src"
fi
if [ ! -x "$work/dump" ] || [ -n "$(find "$here/dump" "$here/cmd" "$here/cache" "$here/golang" -name '*.go' -newer "$work/dump")" ]; then
    cp "$here/cmd/rgopls_decide.go" "$work/src/internal/cmd/"
    cp "$here"/cache/*.go "$work/src/internal/cache/"
    cp "$here"/golang/*.go "$work/src/internal/golang/"
    rm -rf "$work/src/rgoplsdump"
    mkdir "$work/src/rgoplsdump"
    cp "$here"/dump/*.go "$work/src/rgoplsdump/"
    rm -rf "$work/src/rgoplsstopwatch"
    mkdir "$work/src/rgoplsstopwatch"
    sed 's/^package stopwatch$/package rgoplsstopwatch/' "$crate/../stopwatch/tools/gostopwatch/stopwatch.go" > "$work/src/rgoplsstopwatch/stopwatch.go"
    (cd "$work/src" && go build -o "$work/dump" ./rgoplsdump)
fi
case "${1:-}" in
table)
    "$work/dump" -table=commands > "$crate/src/cli/table/commands.rs"
    "$work/dump" -table=flags > "$crate/src/cli/table/flags.rs"
    "$work/dump" -table=methods -src "$work/src" > "$crate/src/serve/table/methods.rs"
    "$work/dump" -table=modules -gopls "$work/gopls" > "$crate/src/version/modules.rs"
    "$work/dump" -table=hosts > "$crate/src/views/table.rs"
    (cd "$crate" && cargo fmt -p rgopls)
    ;;
seeds)
    "$work/dump" -gopls "$work/gopls" -seeds > "$crate/src/cli/tests/lines.tsv"
    for about in sessions settings progress documents folders goenv loads kept files asked taken retuned landed reloaded folded selected symbolled formatted typed highlit defined referenced swept sweptlib hovered hoveredexpr hoveredvar hoveredfield hoveredfunc hoveredbuiltin hoveredtype hoveredpkg hoveredcase hoveredconst typedefed implemented implacross renamed renamedto renamedx renamedd renamedg renamedgx renamedgu renamedm renamedmx renamedmb renamedmc renamedms renamedma renamedp regrouped actioned actionedn actionedt resolved resolvedn resolvedx resolvedxa resolvedxb executed executedn executedx executedxa completed completeds completedr completedl completedp referencedm referencedma referencedml tokened tokenedt sought soughtc soughtq soughtf soughtx hinted hinteda hintedb hintedc hintedx filled fillednodes filledv; do
        "$work/dump" -gopls "$work/gopls" -sessions=0 -about="$about" > "$crate/src/serve/tests/$about.tsv"
    done
    "$work/dump" -files "$crate/src/serve/tests/folders"
    "$work/dump" -src "$work/src" -settings=0 > "$crate/src/settings/tests/seeds.tsv"
    "$work/dump" -table=defaults > "$crate/src/settings/tests/defaults.tsv"
    "$work/dump" -src "$work/src" -changes=0 > "$crate/src/settings/tests/changes.tsv"
    "$work/dump" -views=0 > "$crate/src/views/tests/views.tsv"
    "$work/dump" -constraints=0 > "$crate/src/views/tests/constraints.tsv"
    "$work/dump" -listed=0 > "$crate/src/load/listed.tsv"
    "$work/dump" -graphs=0 > "$crate/src/metadata/graphs.tsv"
    "$work/dump" -filters=0 > "$crate/src/filters/seeds.tsv"
    "$work/dump" -src "$work/src" -folding=0 > "$crate/src/golang/folding.tsv"
    "$work/dump" -src "$work/src" -selection=0 > "$crate/src/golang/selection.tsv"
    "$work/dump" -src "$work/src" -enclosing=0 > "$crate/src/golang/enclosing.tsv"
    "$work/dump" -src "$work/src" -highlight=0 > "$crate/src/golang/highlight.tsv"
    "$work/dump" -src "$work/src" -objectpath=0 > "$crate/src/golang/objectpath/objectpath.tsv"
    "$work/dump" -src "$work/src" -mended=0 > "$crate/src/golang/mend/mended.tsv"
    "$work/dump" -src "$work/src" -symbols=0 > "$crate/src/golang/symbols/symbols.tsv"
    "$work/dump" -importfix=0 > "$crate/src/golang/goimports/fixed.tsv"
    ;;
stdlib) "$work/dump" -stdlib > "$crate/src/golang/stdlib/symbols.tsv" ;;
importfix) "$work/dump" -importfix=30000 ;;
bench) "$work/dump" -bench ;;
all) "$work/dump" -gopls "$work/gopls" ;;
sessions) "$work/dump" -gopls "$work/gopls" -sessions=12000 ;;
landed) "$work/dump" -gopls "$work/gopls" -sessions=5000 -about=landed ;;
folded) "$work/dump" -gopls "$work/gopls" -sessions=5000 -about=folded ;;
selected) "$work/dump" -gopls "$work/gopls" -sessions=5000 -about=selected ;;
symbolled) "$work/dump" -gopls "$work/gopls" -sessions=5000 -about=symbolled ;;
formatted) "$work/dump" -gopls "$work/gopls" -sessions=5000 -about=formatted ;;
typed) "$work/dump" -gopls "$work/gopls" -sessions=5000 -about=typed ;;
highlit) "$work/dump" -gopls "$work/gopls" -sessions=5000 -about=highlit ;;
defined) "$work/dump" -gopls "$work/gopls" -sessions=5000 -about=defined ;;
referenced) "$work/dump" -gopls "$work/gopls" -sessions=5000 -about=referenced ;;
hovered) "$work/dump" -gopls "$work/gopls" -sessions=5000 -about=hovered ;;
completed) "$work/dump" -gopls "$work/gopls" -sessions=5000 -about=completed ;;
typedefed) "$work/dump" -gopls "$work/gopls" -sessions=5000 -about=typedefed ;;
implemented) "$work/dump" -gopls "$work/gopls" -sessions=5000 -about=implemented ;;
referencedm) "$work/dump" -gopls "$work/gopls" -sessions=5000 -about=referencedm ;;
tokened) "$work/dump" -gopls "$work/gopls" -sessions=5000 -about=tokened ;;
sought) "$work/dump" -gopls "$work/gopls" -sessions=5000 -about=sought ;;
hinted) "$work/dump" -gopls "$work/gopls" -sessions=5000 -about=hinted ;;
regrouped) "$work/dump" -gopls "$work/gopls" -sessions=5000 -about=regrouped ;;
renamed) "$work/dump" -gopls "$work/gopls" -sessions=5000 -about=renamed ;;
actioned) "$work/dump" -gopls "$work/gopls" -sessions=5000 -about=actioned ;;
resolved) "$work/dump" -gopls "$work/gopls" -sessions=5000 -about=resolved ;;
executed) "$work/dump" -gopls "$work/gopls" -sessions=5000 -about=executed ;;
filled) "$work/dump" -gopls "$work/gopls" -sessions=5000 -about=filled ;;
highlight) "$work/dump" -src "$work/src" -highlight=3000 ;;
objectpath) "$work/dump" -src "$work/src" -objectpath=30000 ;;
settings) "$work/dump" -src "$work/src" -settings=100000 ;;
changes) "$work/dump" -src "$work/src" -changes=60000 ;;
views) "$work/dump" -views=200000 ;;
constraints) "$work/dump" -constraints=300000 ;;
listed) "$work/dump" -listed=20000 ;;
graphs) "$work/dump" -graphs=20000 ;;
filters) "$work/dump" -filters=100000 ;;
folding) "$work/dump" -src "$work/src" -folding=30000 ;;
selection) "$work/dump" -src "$work/src" -selection=30000 ;;
enclosing) "$work/dump" -src "$work/src" -enclosing=30000 ;;
mended) "$work/dump" -src "$work/src" -mended=30000 ;;
symbols) "$work/dump" -src "$work/src" -symbols=30000 ;;
*)
    echo "usage: record.sh table|seeds|all|sessions|actioned|resolved|executed|filled|landed|folded|selected|symbolled|formatted|typed|highlit|defined|referenced|referencedm|tokened|sought|hinted|hovered|typedefed|implemented|renamed|settings|changes|views|constraints|listed|graphs|filters|folding|selection|enclosing|mended|symbols|stdlib|importfix|highlight|objectpath|bench" >&2
    exit 2
    ;;
esac
