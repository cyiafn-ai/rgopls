# Runs main.go with a copy of gopls v0.24.0's internal/fuzzy package
# beside it, taken from the module cache, and passes on the arguments.
set -e
export GOTOOLCHAIN=go1.27.0
cd "$(dirname "$0")"
dir=$(go env GOMODCACHE)/golang.org/x/tools/gopls@v0.24.0
[ -d "$dir" ] || go mod download golang.org/x/tools/gopls@v0.24.0
mkdir -p fuzzy
for f in input.go matcher.go symbol.go; do
	cp "$dir/internal/fuzzy/$f" fuzzy/
	chmod u+w "fuzzy/$f"
done
go run . "$@"
