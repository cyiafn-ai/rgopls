//! The packages of Go's standard library that a doc link may name
//! without a path: Go's `stdPkgs`.

/// The packages of the standard library without a `/` in their path, at
/// Go 1.27, sorted: the list in `std.go` of `go/doc/comment`. The seeds
/// have a doc link to each directory of `GOROOT/src`, so a list that is
/// out of date fails the comparison once the seeds are recorded again.
const STD_PKGS: &[&[u8]] = &[
    b"bufio",
    b"bytes",
    b"cmp",
    b"context",
    b"crypto",
    b"embed",
    b"encoding",
    b"errors",
    b"expvar",
    b"flag",
    b"fmt",
    b"hash",
    b"html",
    b"image",
    b"io",
    b"iter",
    b"log",
    b"maps",
    b"math",
    b"mime",
    b"net",
    b"os",
    b"path",
    b"plugin",
    b"reflect",
    b"regexp",
    b"runtime",
    b"slices",
    b"sort",
    b"strconv",
    b"strings",
    b"structs",
    b"sync",
    b"syscall",
    b"testing",
    b"time",
    b"unicode",
    b"unique",
    b"unsafe",
    b"uuid",
    b"weak",
];

/// Whether `name` is a package of Go's standard library whose import
/// path is one word, such as `os`.
pub fn is_std_pkg(name: &[u8]) -> bool {
    STD_PKGS.binary_search(&name).is_ok()
}
