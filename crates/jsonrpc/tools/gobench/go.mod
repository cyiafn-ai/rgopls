// The module path sits under golang.org/x/tools so that Go lets this
// program import that module's internal/jsonrpc2 package.
module golang.org/x/tools/rgoplsbench

go 1.27

require (
	golang.org/x/tools v0.51.1-0.20261014163302-24a65270771e
	rgopls.local/stopwatch v0.0.0
)

replace rgopls.local/stopwatch => ../../../stopwatch/tools/gostopwatch
