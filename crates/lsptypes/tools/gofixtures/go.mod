// The module path sits under golang.org/x/tools/gopls on purpose: Go lets a
// package import gopls's internal packages only from a path below it.
module golang.org/x/tools/gopls/rgoplslsptypesfixtures

go 1.27.0

require (
	golang.org/x/tools v0.51.1-0.20261014163302-24a65270771e
	golang.org/x/tools/gopls v0.24.0
)

require (
	golang.org/x/mod v0.41.0 // indirect
	golang.org/x/sync v0.23.0 // indirect
	golang.org/x/telemetry v0.0.0-20260924152758-ed294f943157 // indirect
)
