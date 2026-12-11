// The module path sits under golang.org/x/tools on purpose: Go lets a
// package import golang.org/x/tools/internal/diff only from a path below
// golang.org/x/tools, which is how gopls itself reaches it.
module golang.org/x/tools/rgopls/difffixtures

go 1.27.0

require golang.org/x/tools v0.51.1-0.20261014163302-24a65270771e
