package cmd

// This file is not part of gopls. tools/gofixtures/record.sh of rgopls
// copies it into a copy of gopls's internal/cmd package, where it can call
// the functions that choose a command and parse its flags, and tells the
// recorder beside it what they answer.

import (
	"bytes"
	"flag"
	"io"
	"reflect"
	"sort"
)

// A Decision is what gopls does with an argument list once it has chosen
// a command and parsed every flag.
type Decision struct {
	// Run reports whether a command would run. If not, gopls prints help
	// or a usage error and exits, and the real binary shows which.
	Run bool
	// Path is the command that runs, such as "gopls remote sessions".
	Path string
	// Flags are the flags that were set, as -name=value.
	Flags []string
	// Args are the arguments left for the command.
	Args []string
}

// Decide is the first half of Main: everything up to running a command.
// The help command and the choice of a subcommand count as that half too.
func Decide(args []string) Decision {
	app := newApplication()
	cmd, globalArgs, cmdArgs, err := normalize(app, args)
	if err != nil {
		return Decision{}
	}
	global, ok := parsed(app, globalArgs)
	if !ok {
		return Decision{}
	}
	fs, ok := parsed(cmd, cmdArgs)
	if !ok || cmd.Name() == "help" {
		return Decision{}
	}
	set := append(assigned(global), assigned(fs)...)
	rest := fs.Args()
	if subs := getSubcommands(cmd); subs != nil {
		if len(rest) == 0 {
			return Decision{}
		}
		cmd = nil
		for _, c := range subs {
			if c.Name() == rest[0] {
				cmd = c
			}
		}
		if cmd == nil {
			return Decision{}
		}
		if fs, ok = parsed(cmd, rest[1:]); !ok {
			return Decision{}
		}
		set = append(set, assigned(fs)...)
		rest = fs.Args()
	}
	return Decision{Run: true, Path: cmdPath(cmd), Flags: set, Args: rest}
}

// parsed parses the flags of cmd in args, without printing or exiting.
func parsed(cmd command, args []string) (*flag.FlagSet, bool) {
	fs := flag.NewFlagSet(cmd.Name(), flag.ContinueOnError)
	fs.SetOutput(io.Discard)
	addCommandFlags(fs, cmd)
	return fs, fs.Parse(args) == nil
}

// assigned lists the flags that were set in fs.
func assigned(fs *flag.FlagSet) []string {
	var set []string
	fs.Visit(func(f *flag.Flag) { set = append(set, "-"+f.Name+"="+f.Value.String()) })
	return set
}

// A FlagInfo is one flag of a command with all its names.
type FlagInfo struct {
	Names   []string
	Kind    string // the name of the type that holds the value, such as boolValue
	Default string
	Help    string
}

// A CommandInfo is what gopls knows about one command.
type CommandInfo struct {
	Name, Path, Usage, Short string
	// Detail is what DetailedHelp prints for a command without flags.
	Detail string
	// ListsFlags reports whether DetailedHelp lists the flags.
	ListsFlags bool
	Flags      []FlagInfo
	Children   []CommandInfo
}

// Describe returns the root command with every command under it.
func Describe(verbose bool) CommandInfo {
	app := newApplication()
	app.Verbose = verbose
	return describe(app)
}

func describe(cmd command) CommandInfo {
	info := CommandInfo{Name: cmd.Name(), Path: cmdPath(cmd), Usage: cmd.Usage(), Short: cmd.ShortHelp()}
	bare := flag.NewFlagSet(cmd.Name(), flag.ContinueOnError)
	var detail bytes.Buffer
	bare.SetOutput(&detail)
	cmd.DetailedHelp(bare)
	info.Detail = detail.String()

	fs := flag.NewFlagSet(cmd.Name(), flag.ContinueOnError)
	var full bytes.Buffer
	fs.SetOutput(&full)
	addCommandFlags(fs, cmd)
	cmd.DetailedHelp(fs)
	info.ListsFlags = full.String() != info.Detail

	at := map[flag.Value]int{}
	fs.VisitAll(func(f *flag.Flag) {
		i, ok := at[f.Value]
		if !ok {
			i = len(info.Flags)
			at[f.Value] = i
			kind := reflect.TypeOf(f.Value).Elem().Name()
			info.Flags = append(info.Flags, FlagInfo{Kind: kind, Default: f.DefValue, Help: f.Usage})
		}
		info.Flags[i].Names = append(info.Flags[i].Names, f.Name)
	})
	for i := range info.Flags {
		names := info.Flags[i].Names
		sort.SliceStable(names, func(a, b int) bool { return len(names[a]) < len(names[b]) })
	}
	for _, c := range getSubcommands(cmd) {
		info.Children = append(info.Children, describe(c))
	}
	return info
}
