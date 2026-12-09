package cache

// This file is not part of gopls. tools/gofixtures/record.sh of rgopls
// copies it into a copy of gopls's internal/cache package, where it can
// call the functions that make the package graph of a snapshot out of
// what packages.Load returns, and tells the recorder beside it what
// they answer.

import (
	"context"
	"errors"
	"fmt"
	"strings"

	"golang.org/x/tools/go/packages"
	"golang.org/x/tools/gopls/internal/cache/metadata"
	"golang.org/x/tools/gopls/internal/file"
	"golang.org/x/tools/gopls/internal/protocol"
	"golang.org/x/tools/gopls/internal/settings"
	"golang.org/x/tools/gopls/internal/util/immutable"
)

// RgoplsFilter is the function a view filters files with: the view of
// the folder dir with the setting directoryFilters and the module
// cache of the Go environment.
func RgoplsFilter(dir, gomodcache string, filters []string) func(protocol.DocumentURI) bool {
	options := settings.DefaultOptions()
	options.DirectoryFilters = filters
	folder := &Folder{Dir: protocol.URIFromPath(dir), Options: options, Env: GoEnv{GOMODCACHE: gomodcache}}
	view := &View{viewDefinition: &viewDefinition{folder: folder}}
	return view.filterFunc()
}

// An RgoplsView is what the choice of the workspace packages reads of
// a view and its snapshot.
type RgoplsView struct {
	// The folder, the module cache and the setting directoryFilters.
	Dir, GoModCache string
	Filters         []string
	// gopls's name of the type of the view.
	Type string
	// Whether the setting expandWorkspaceToModule is off.
	Narrow bool
	// The go.mod files of the modules of the view, the files that
	// exist, and the files an editor has open, by their paths.
	ModFiles, Files, Open []string
}

// rgoplsViewTypes is the types of views by the names gopls logs.
var rgoplsViewTypes = map[string]ViewType{
	"GoPackagesDriver": GoPackagesDriverView, "GOPATH": GOPATHView, "GoMod": GoModView, "GoWork": GoWorkView, "AdHoc": AdHocView,
}

// RgoplsWorkspace makes the snapshot of a view v and returns the
// choice of its workspace packages for a graph: gopls's
// computeWorkspacePackagesLocked.
func RgoplsWorkspace(v RgoplsView) func(g *metadata.Graph) immutable.Map[PackageID, PackagePath] {
	options := settings.DefaultOptions()
	options.DirectoryFilters = v.Filters
	options.ExpandWorkspaceToModule = !v.Narrow
	typ, ok := rgoplsViewTypes[v.Type]
	if !ok {
		panic("no view type " + v.Type)
	}
	folder := &Folder{Dir: protocol.URIFromPath(v.Dir), Options: options, Env: GoEnv{GOMODCACHE: v.GoModCache}}
	def := &viewDefinition{folder: folder, typ: typ, workspaceModFiles: map[protocol.DocumentURI]struct{}{}}
	for _, path := range v.ModFiles {
		def.workspaceModFiles[protocol.URIFromPath(path)] = struct{}{}
	}
	disk := &rgoplsFS{files: map[string]string{}, overlays: map[protocol.DocumentURI]*overlay{}}
	for _, path := range v.Files {
		disk.files[path] = ""
	}
	s := &Snapshot{view: &View{viewDefinition: def, fs: newOverlayFS(disk)}, files: newFileMap()}
	for _, path := range v.Open {
		uri := protocol.URIFromPath(path)
		s.files.set(uri, &overlay{uri: uri, kind: file.Go, version: 1})
	}
	return func(g *metadata.Graph) immutable.Map[PackageID, PackagePath] {
		return computeWorkspacePackagesLocked(context.Background(), s, g)
	}
}

// RgoplsWorkspacePackages is the workspace packages gopls chooses of
// the graph g for a view v, by their IDs.
func RgoplsWorkspacePackages(g *metadata.Graph, v RgoplsView) map[PackageID]PackagePath {
	chosen := map[PackageID]PackagePath{}
	for id, path := range RgoplsWorkspace(v)(g).All() {
		chosen[id] = path
	}
	return chosen
}

// An RgoplsBuilt is what Snapshot.load makes of the packages of a
// load before it puts them into the graph.
type RgoplsBuilt struct {
	// Builtin is the file load hands to setBuiltin, if it does.
	Builtin string
	// Err is the error that ends load before it changes the graph.
	Err error
	// Updates is the packages load found, by their IDs.
	Updates map[PackageID]*metadata.Package
	// ModuleErr is the error load returns after it changed the graph.
	ModuleErr error
}

// RgoplsModuleErrors is the errors of each module in err, the error
// load returns about modules, by the paths of the modules.
func RgoplsModuleErrors(err error) map[string][]packages.Error {
	var modules *moduleErrorMap
	if errors.As(err, &modules) {
		return modules.errs
	}
	return nil
}

// RgoplsBuild is Snapshot.load from the return of packages.Load to
// the lock of the snapshot, line for line, for a load in the
// directory dir. What load reads from its snapshot and its scopes is
// a parameter: whether the load is one of a standalone file, the
// queries for whole modules with the paths of those modules, and the
// filter of the view. What it logs is left out.
func RgoplsBuild(pkgs []*packages.Package, dir string, standalone bool, moduleQueries map[string]string, filterFunc func(protocol.DocumentURI) bool) (built RgoplsBuilt) {
	if standalone {
		var standalonePkg *packages.Package
		for _, pkg := range pkgs {
			if pkg.ID == "command-line-arguments" {
				if standalonePkg != nil {
					built.Err = fmt.Errorf("go/packages returned multiple standalone packages")
					return built
				}
				standalonePkg = pkg
			} else if pkg.ForTest == "" && !strings.HasSuffix(pkg.ID, ".test") {
				built.Err = fmt.Errorf("go/packages returned unexpected package %q for standalone file", pkg.ID)
				return built
			}
		}
		if standalonePkg == nil {
			built.Err = fmt.Errorf("go/packages failed to return non-test standalone package")
			return built
		}
		if len(standalonePkg.CompiledGoFiles) > 0 {
			pkgs = []*packages.Package{standalonePkg}
		} else {
			pkgs = nil
		}
	}

	if len(pkgs) == 0 {
		built.Err = fmt.Errorf("packages.Load error: %w", errNoPackages)
		return built
	}

	moduleErrs := make(map[string][]packages.Error) // module path -> errors
	newMetadata := make(map[PackageID]*metadata.Package)
	for _, pkg := range pkgs {
		if pkg.Module != nil && strings.Contains(pkg.Module.Path, "command-line-arguments") {
			built.Err = fmt.Errorf(`load failed: module name in %s contains "command-line-arguments", which is disallowed`, pkg.Module.GoMod)
			return built
		}
		if mod := moduleQueries[pkg.PkgPath]; mod != "" { // a synthetic result for the unloadable module
			if len(pkg.Errors) > 0 {
				moduleErrs[mod] = pkg.Errors
			}
			continue
		}
		if len(pkg.GoFiles) == 0 && len(pkg.CompiledGoFiles) == 0 {
			continue
		}
		if pkg.PkgPath == "builtin" {
			if len(pkg.GoFiles) != 1 {
				built.Err = fmt.Errorf("only expected 1 file for builtin, got %v", len(pkg.GoFiles))
				return built
			}
			built.Builtin = pkg.GoFiles[0]
			continue
		}
		if pkg.ForTest == "builtin" {
			continue
		}
		if isTestMain(pkg) {
			continue
		}
		if allFilesExcluded(pkg.GoFiles, filterFunc) {
			continue
		}
		buildMetadata(newMetadata, dir, standalone, pkg)
	}
	built.Updates = newMetadata
	if len(moduleErrs) > 0 {
		built.ModuleErr = &moduleErrorMap{moduleErrs}
	}
	return built
}
