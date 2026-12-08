package cache

// This file is not part of gopls. tools/gofixtures/record.sh of rgopls
// copies it into a copy of gopls's internal/cache package, where it can
// call the functions that choose the views of a session, and tells the
// recorder beside it what they answer.

import (
	"context"
	"fmt"
	"path/filepath"
	"slices"
	"strconv"
	"strings"
	"syscall"

	"golang.org/x/tools/gopls/internal/file"
	"golang.org/x/tools/gopls/internal/protocol"
	"golang.org/x/tools/gopls/internal/settings"
)

// An RgoplsFolder is a workspace folder with the two settings and the
// six facts of the Go environment that the choice of views reads.
type RgoplsFolder struct {
	Dir            string            `json:"dir"`
	ZeroConfig     bool              `json:"zeroConfig"`
	IncludeReplace bool              `json:"includeReplace"`
	Env            map[string]string `json:"env"`
}

// An RgoplsCase is a file tree, the files an editor has open, its
// folders, and the files to choose views for.
type RgoplsCase struct {
	// Files are the files on disk, by path.
	Files map[string]string `json:"files"`
	// Overlays are open files: a URI, a language id and the text.
	Overlays [][3]string `json:"overlays"`
	// Folders are the workspace folders.
	Folders []RgoplsFolder `json:"folders"`
	// Open are the URIs that selectViewDefs is given.
	Open []string `json:"open"`
	// Probes are URIs to find the views of, among those chosen.
	Probes []string `json:"probes"`
}

// rgoplsFS is a file tree in memory, with open files over it.
type rgoplsFS struct {
	files    map[string]string
	overlays map[protocol.DocumentURI]*overlay
}

// errno answers what reading path would fail with, or 0.
func (fs *rgoplsFS) errno(path string) (syscall.Errno, string) {
	for dir := filepath.Dir(path); dir != "/" && dir != "."; dir = filepath.Dir(dir) {
		if _, ok := fs.files[dir]; ok {
			return syscall.ENOTDIR, "stat"
		}
	}
	if path == "/" {
		return syscall.EISDIR, "read"
	}
	for name := range fs.files {
		if strings.HasPrefix(name, path+"/") {
			return syscall.EISDIR, "read"
		}
	}
	return syscall.ENOENT, "stat"
}

func (fs *rgoplsFS) ReadFile(ctx context.Context, uri protocol.DocumentURI) (file.Handle, error) {
	if o, ok := fs.overlays[uri]; ok {
		return o, nil
	}
	path := filepath.Clean(uri.Path())
	if text, ok := fs.files[path]; ok {
		return &diskFile{uri: uri, content: []byte(text)}, nil
	}
	errno, op := fs.errno(path)
	return &diskFile{uri: uri, err: fmt.Errorf("%s %s: %w", op, uri.Path(), errno)}, nil
}

// rgoplsWorkspace is c as gopls holds it: the files, the folders and
// the open files.
func rgoplsWorkspace(c RgoplsCase) (*rgoplsFS, []*Folder, []protocol.DocumentURI) {
	fs := &rgoplsFS{files: c.Files, overlays: map[protocol.DocumentURI]*overlay{}}
	for _, o := range c.Overlays {
		uri := protocol.DocumentURI(o[0])
		kind := file.KindForLang(protocol.LanguageKind(o[1]))
		fs.overlays[uri] = &overlay{uri: uri, content: []byte(o[2]), kind: kind, version: 1}
	}
	var folders []*Folder
	for _, f := range c.Folders {
		opts := settings.DefaultOptions()
		opts.ZeroConfig = f.ZeroConfig
		opts.IncludeReplaceInWorkspace = f.IncludeReplace
		folders = append(folders, &Folder{
			Dir:     protocol.DocumentURI(f.Dir),
			Name:    "folder",
			Options: opts,
			Env: GoEnv{
				GOOS:                      f.Env["GOOS"],
				GOARCH:                    f.Env["GOARCH"],
				GOPATH:                    f.Env["GOPATH"],
				GO111MODULE:               f.Env["GO111MODULE"],
				ExplicitGOWORK:            f.Env["GOWORK"],
				EffectiveGOPACKAGESDRIVER: f.Env["GOPACKAGESDRIVER"],
			},
		})
	}
	var open []protocol.DocumentURI
	for _, uri := range c.Open {
		open = append(open, protocol.DocumentURI(uri))
	}
	return fs, folders, open
}

// RgoplsSelecting is the choice of the views of c as something to time:
// each call chooses them again and answers how many there are.
func RgoplsSelecting(c RgoplsCase) func() int {
	ctx := context.Background()
	fs, folders, open := rgoplsWorkspace(c)
	return func() int {
		defs, err := selectViewDefs(ctx, fs, folders, open)
		if err != nil {
			panic(err)
		}
		return len(defs)
	}
}

// RgoplsViews answers the views gopls chooses for c, a view to a
// paragraph, and then a line for each probe with the indexes of the
// views that may hold it and of the one that does.
func RgoplsViews(c RgoplsCase) string {
	ctx := context.Background()
	fs, folders, open := rgoplsWorkspace(c)
	defs, err := selectViewDefs(ctx, fs, folders, open)
	if err != nil {
		return "error " + strconv.Quote(err.Error())
	}
	var out strings.Builder
	index := func(def *viewDefinition) int {
		for i, d := range defs {
			if d == def {
				return i
			}
		}
		return -1
	}
	for _, def := range defs {
		folder := -1
		for i, f := range folders {
			if f == def.folder {
				folder = i
			}
		}
		fmt.Fprintf(&out, "view %d %s\n root %s\n gomod %s\n gowork %s\n", folder, def.typ, def.root, def.gomod, def.gowork)
		if def.workspaceModFilesErr != nil {
			fmt.Fprintf(&out, " err %s\n", strconv.Quote(def.workspaceModFilesErr.Error()))
		}
		for _, mod := range def.ModFiles() {
			fmt.Fprintf(&out, " mod %s\n", mod)
		}
		for _, env := range def.EnvOverlay() {
			fmt.Fprintf(&out, " env %s\n", env)
		}
	}
	for _, probe := range c.Probes {
		uri := protocol.DocumentURI(probe)
		relevant, err := RelevantViews(ctx, fs, uri, defs)
		if err != nil {
			return "error " + strconv.Quote(err.Error())
		}
		var list []string
		for _, def := range relevant {
			list = append(list, strconv.Itoa(index(def)))
		}
		fh, _ := fs.ReadFile(ctx, uri)
		match := "-"
		if def := matchingView(fh, relevant); def != nil {
			match = strconv.Itoa(index(def))
		}
		fmt.Fprintf(&out, "probe %s relevant=%s match=%s\n", probe, strings.Join(list, ","), match)
	}
	return out.String()
}

// RgoplsPorts lists the ports that gopls makes views for, each as
// GOOS/GOARCH, in its order of preference. gopls has some twice, and
// the second of two can never be chosen, so each is listed once.
func RgoplsPorts() []string {
	var ports []string
	for _, p := range preferredPorts {
		if name := p.GOOS + "/" + p.GOARCH; !slices.Contains(ports, name) {
			ports = append(ports, name)
		}
	}
	return ports
}

// RgoplsConstraint answers what gopls keeps of the text of a file with
// the language id lang to judge its build constraints, quoted, and on a
// second line the ports the file at path is for: those of extra, then
// those gopls prefers, a 1 or a 0 each. A language that has no build
// constraints answers a dash.
func RgoplsConstraint(lang, path, text string, extra []string) string {
	kind := file.KindForLang(protocol.LanguageKind(lang))
	if !zeroConfigSupported(kind) {
		return "-"
	}
	content := buildConstraintFile(kind, []byte(text))
	var marks strings.Builder
	for _, name := range append(extra, RgoplsPorts()...) {
		goos, goarch, _ := strings.Cut(name, "/")
		if (port{goos, goarch}).matches(path, content) {
			marks.WriteByte('1')
		} else {
			marks.WriteByte('0')
		}
	}
	return strconv.Quote(string(content)) + "\n" + marks.String()
}
