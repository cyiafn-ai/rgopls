// Command gofixtures records what golang.org/x/mod/semver answers for many
// strings, one tab-separated record per line, for the test in src/tests.rs
// to compare with.
//
//	(cd crates/gosemver/tools/gofixtures && GOTOOLCHAIN=go1.27.0 go run . > /tmp/semver.tsv)
//	GOSEMVER_FIXTURES=/tmp/semver.tsv cargo test -p gosemver fixtures
//
// The strings are versions of every shape, valid and not, versions put
// together from random parts, and all of those after a few random edits.
// Each is tried alone and against others.
//
// Records, with every string quoted by strconv.Quote:
//
//	one  v     IsValid Canonical Major MajorMinor Prerelease Build
//	two  v  w  Compare Max
package main

import (
	"bufio"
	"fmt"
	"math/rand"
	"os"
	"strconv"
	"unicode/utf8"

	"golang.org/x/mod/semver"
)

var seeds = []string{
	"", "bad", "v", "v1", "v1.0", "v1.0.0", "v0.0.0", "v1.2", "v1.2.3", "v10.20.30", "v01.2.3", "v1.02.3", "v1.2.03",
	"v1-pre", "v1+meta", "v1.2-pre", "v1.2+meta", "v1.2.3-pre", "v1.2.3+meta", "v1.2.3-pre+meta",
	"v1.0.0-alpha", "v1.0.0-alpha.1", "v1.0.0-alpha.beta", "v1.0.0-beta.2", "v1.0.0-beta.11", "v1.0.0-rc.1",
	"v1.2.3-456", "v1.2.3-456.789", "v1.2.3-456-789", "v1.2.3-456a", "v1.2.3-0", "v1.2.3-01", "v1.2.3-0a",
	"v1.2.3+meta-pre.sha.256a", "v1.2.3+01", "v1.2.3-", "v1.2.3+", "v1.2.3-a..b", "v1.2.3.4", "1.2.3", "V1.2.3",
	"v0.0.0-20260101120000-abcdef123456", "v1.2.4-0.20260101120000-abcdef123456", "v2.0.0+incompatible",
	"v1.2.3-é", "v99999999999999999999.1.1", "v1.2.3-99999999999999999999", "v1.2.3--", "v1.2.3-a-b.c-d",
}

var alphabet = []string{"v", ".", "-", "+", "0", "1", "2", "9", "10", "a", "z", "A", "pre", "é", " ", "00", ".0", "-0", "+0"}

func mutate(random *rand.Rand, version string) string {
	out := []byte(version)
	for range 1 + random.Intn(2) {
		at := random.Intn(len(out) + 1)
		switch random.Intn(3) {
		case 0:
			insert := alphabet[random.Intn(len(alphabet))]
			out = append(out[:at:at], append([]byte(insert), out[at:]...)...)
		case 1:
			if at < len(out) {
				out = append(out[:at:at], out[at+1:]...)
			}
		case 2:
			if at < len(out) {
				out[at] = alphabet[random.Intn(len(alphabet))][0]
			}
		}
	}
	return string(out)
}

var (
	numbers = []string{"0", "1", "2", "9", "10", "11", "100", "20260101120000"}
	names   = []string{"0", "1", "2", "10", "a", "b", "alpha", "beta", "rc", "pre", "0a", "a0", "-", "a-b", "Z", "abcdef123456"}
)

// build puts a valid version together from random parts.
func build(random *rand.Rand) string {
	pick := func(from []string) string { return from[random.Intn(len(from))] }
	list := func(mark string) string {
		out := ""
		for i := range random.Intn(4) {
			if i == 0 {
				out += mark
			} else {
				out += "."
			}
			out += pick(names)
		}
		return out
	}
	version := "v" + pick(numbers)
	if random.Intn(8) == 0 {
		return version
	}
	version += "." + pick(numbers)
	if random.Intn(8) == 0 {
		return version
	}
	return version + "." + pick(numbers) + list("-") + list("+")
}

func main() {
	random := rand.New(rand.NewSource(1))
	versions := append([]string{}, seeds...)
	seen := map[string]bool{}
	for _, seed := range seeds {
		seen[seed] = true
	}
	for len(versions) < 8000 {
		made := build(random)
		if random.Intn(3) == 0 {
			made = mutate(random, versions[random.Intn(len(versions))])
		}
		if !seen[made] && len(made) < 60 && utf8.ValidString(made) {
			seen[made] = true
			versions = append(versions, made)
		}
	}
	out := bufio.NewWriter(os.Stdout)
	defer out.Flush()
	q := strconv.Quote
	for _, v := range versions {
		fmt.Fprintf(out, "one\t%s\t%v %s %s %s %s %s\n", q(v), semver.IsValid(v),
			q(semver.Canonical(v)), q(semver.Major(v)), q(semver.MajorMinor(v)), q(semver.Prerelease(v)), q(semver.Build(v)))
	}
	var valid []string
	for _, v := range versions {
		if semver.IsValid(v) {
			valid = append(valid, v)
		}
	}
	for range 60000 {
		v, w := valid[random.Intn(len(valid))], valid[random.Intn(len(valid))]
		switch random.Intn(10) {
		case 0:
			w = versions[random.Intn(len(versions))]
		case 1:
			// The same version with another build, which compares equal.
			w = semver.Canonical(v) + "+" + names[random.Intn(len(names))]
		}
		fmt.Fprintf(out, "two\t%s\t%s\t%d %s\n", q(v), q(w), semver.Compare(v, w), q(semver.Max(v, w)))
	}
}
