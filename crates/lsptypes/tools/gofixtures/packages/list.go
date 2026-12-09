// Package packages holds a copy of the type that
// golang.org/x/tools/go/packages decodes the output of `go list -json`
// into. The type there has no exported name, and the name of this
// package makes Go spell the copy as it spells the type itself.
package packages

import (
	"reflect"

	gopackages "golang.org/x/tools/go/packages"
	"golang.org/x/tools/internal/packagesinternal"
)

// jsonPackage is the type of the same name in golist.go of go/packages.
type jsonPackage struct {
	ImportPath        string
	Dir               string
	Name              string
	Target            string
	Export            string
	GoFiles           []string
	CompiledGoFiles   []string
	IgnoredGoFiles    []string
	IgnoredOtherFiles []string
	EmbedPatterns     []string
	EmbedFiles        []string
	CFiles            []string
	CgoFiles          []string
	CXXFiles          []string
	MFiles            []string
	HFiles            []string
	FFiles            []string
	SFiles            []string
	SwigFiles         []string
	SwigCXXFiles      []string
	SysoFiles         []string
	Imports           []string
	ImportMap         map[string]string
	Deps              []string
	Module            *gopackages.Module
	TestGoFiles       []string
	TestImports       []string
	XTestGoFiles      []string
	XTestImports      []string
	ForTest           string
	DepOnly           bool

	Error      *packagesinternal.PackageError
	DepsErrors []*packagesinternal.PackageError
}

// Listed is the type of one package that `go list -json` prints.
func Listed() reflect.Type { return reflect.TypeFor[jsonPackage]() }
