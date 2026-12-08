// The module path sits under golang.org/x/tools/gopls so that Go lets
// this program import the internal packages of two modules: jsonrpc2 of
// golang.org/x/tools, and protocol of golang.org/x/tools/gopls.
module golang.org/x/tools/gopls/rgoplsbench

go 1.27.0

require (
	golang.org/x/tools v0.51.1-0.20261014163302-24a65270771e
	golang.org/x/tools/gopls v0.24.0
	rgopls.local/stopwatch v0.0.0
)

require (
	golang.org/x/sys v0.48.0 // indirect
	golang.org/x/telemetry v0.0.0-20260924152758-ed294f943157 // indirect
)

replace rgopls.local/stopwatch => ../../../stopwatch/tools/gostopwatch
