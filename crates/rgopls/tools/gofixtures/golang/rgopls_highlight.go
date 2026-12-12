package golang

// This file is not part of gopls. tools/gofixtures/record.sh of rgopls
// copies it into a copy of gopls's internal/golang package, where it
// can call the unexported rules of textDocument/documentHighlight for
// a file that the recorder parsed and checked itself.

import (
	"go/types"

	"golang.org/x/tools/gopls/internal/cache/parsego"
	"golang.org/x/tools/gopls/internal/protocol"
	"golang.org/x/tools/internal/astutil"
)

// RgoplsHighlight is Highlight after it has the package of the file:
// the highlights for the selection rng in the file pgf, whose types
// are in info.
func RgoplsHighlight(info *types.Info, pgf *parsego.File, rng protocol.Range) ([]protocol.DocumentHighlight, error) {
	start, end, err := pgf.RangePos(rng)
	if err != nil {
		return nil, err
	}
	cur, _, _, _ := astutil.Select(pgf.Cursor(), start, end)
	result, err := highlightPath(info, cur, start, end)
	if err != nil {
		return nil, err
	}
	var ranges []protocol.DocumentHighlight
	for rng, kind := range result {
		rng, err := pgf.NodeRange(rng)
		if err != nil {
			return nil, err
		}
		ranges = append(ranges, protocol.DocumentHighlight{Range: rng, Kind: kind})
	}
	return ranges, nil
}
