// Package stopwatch times an operation for a benchmark and prints it as one
// line, exactly as the Rust crate of the same name does: the name of the
// case, the median, lowest and highest time of one operation in nanoseconds
// over seven samples, and how much work one operation did.
//
// A Go benchmark program imports it with a replace directive that points
// here, and reports the same cases as the Rust example beside it.
package stopwatch

import (
	"fmt"
	"os"
	"runtime"
	"slices"
	"strconv"
	"strings"
	"time"
)

const (
	sampleTime = 20 * time.Millisecond
	samples    = 7
	maxRounds  = 1 << 23
)

var sink int

func sample(rounds int, operation func() int) float64 {
	start := time.Now()
	for range rounds {
		sink += operation()
	}
	return float64(time.Since(start).Nanoseconds()) / float64(rounds)
}

// calibrate is how many operations make one sample: the number is doubled
// until twice as many would run longer than the sample time.
func calibrate(operation func() int) int {
	rounds := 1
	for rounds < maxRounds && sample(rounds, operation)*float64(rounds*2) <= float64(sampleTime.Nanoseconds()) {
		rounds *= 2
	}
	return rounds
}

// Report times operation, which returns the work it did, and prints its
// line on standard output.
func Report(name string, operation func() int) {
	work := operation()
	rounds := calibrate(operation)
	times := make([]float64, samples)
	for i := range times {
		times[i] = sample(rounds, operation)
	}
	slices.Sort(times)
	fmt.Printf("%s\t%.0f\t%.0f\t%.0f\t%d\n", name, times[samples/2], times[0], times[samples-1], work)
}

// GoFile is the text of a Go file with the given number of functions of
// two lines each, the same text as go_file of the Rust crate makes.
func GoFile(functions int) string {
	var source strings.Builder
	source.WriteString("package a\n\nimport \"fmt\"\n\n")
	for index := range functions {
		fmt.Fprintf(&source, "func F%d(x int) string {\n", index)
		fmt.Fprintf(&source, "\treturn fmt.Sprintf(\"%%d: %%q\", x, \"v%d\")\n}\n\n", index)
	}
	return source.String()
}

// Memory is one number of the memory the process holds, in bytes, as
// Linux reports it under key: "VmRSS:" is what it holds now and "VmHWM:"
// the most it ever held.
func Memory(key string) (int, bool) {
	status, err := os.ReadFile("/proc/self/status")
	if err != nil {
		return 0, false
	}
	for _, line := range strings.Split(string(status), "\n") {
		if rest, ok := strings.CutPrefix(line, key); ok {
			kilobytes, err := strconv.Atoi(strings.TrimSpace(strings.TrimSuffix(strings.TrimSpace(rest), "kB")))
			return kilobytes * 1024, err == nil
		}
	}
	return 0, false
}

// Heap is the bytes of heap in use after a collection. Keep what is
// measured alive with runtime.KeepAlive until the last call, inputs
// included, or the collector takes it.
func Heap() int {
	var stats runtime.MemStats
	runtime.GC()
	runtime.ReadMemStats(&stats)
	return int(stats.HeapAlloc)
}

// Weigh prints the line of a case whose three numbers are one number of
// bytes.
func Weigh(name string, bytes, work int) {
	fmt.Printf("%s\t%d\t%d\t%d\t%d\n", name, bytes, bytes, bytes, work)
}
