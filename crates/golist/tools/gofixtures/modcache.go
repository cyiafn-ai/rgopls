package main

import (
	"crypto/sha256"
	"encoding/base64"
	"fmt"
	"path"
	"sort"
	"strings"
)

// A cached is a module in the module cache of a seed: the files under
// mc/<path>@<version>.
type cached struct {
	// escaped is the module path as the cache spells it, with an
	// exclamation mark before each letter that is a capital. version
	// is spelled the same way.
	escaped, version string
	files            []file
}

// unescape undoes what the module cache does to a capital letter: it
// writes an exclamation mark and the small letter.
func unescape(escaped string) string {
	var text strings.Builder
	upper := false
	for _, letter := range escaped {
		switch {
		case letter == '!':
			upper = true
			continue
		case upper:
			text.WriteString(strings.ToUpper(string(letter)))
		default:
			text.WriteRune(letter)
		}
		upper = false
	}
	return text.String()
}

// path is the module path.
func (c cached) path() string {
	return unescape(c.escaped)
}

// goMod is the go.mod file of the module. A module without one counts
// as having a file with nothing but its path.
func (c cached) goMod() string {
	for _, f := range c.files {
		if f.path == "go.mod" {
			return f.content
		}
	}
	return "module " + c.path() + "\n"
}

// h1 is the hash that go.sum holds for files: the hash of a list of
// their names and hashes.
func h1(files []file) string {
	sort.Slice(files, func(i, j int) bool { return files[i].path < files[j].path })
	list := sha256.New()
	for _, f := range files {
		fmt.Fprintf(list, "%x  %s\n", sha256.Sum256([]byte(f.content)), f.path)
	}
	return "h1:" + base64.StdEncoding.EncodeToString(list.Sum(nil))
}

// sums are the two lines of go.sum for the module, without the hash at
// the end of each, and the hashes.
func (c cached) sums() (keys, hashes [2]string) {
	version := unescape(c.version)
	var named []file
	for _, f := range c.files {
		named = append(named, file{c.path() + "@" + version + "/" + f.path, f.content})
	}
	keys = [2]string{c.path() + " " + version, c.path() + " " + version + "/go.mod"}
	hashes = [2]string{h1(named), h1([]file{{"go.mod", c.goMod()}})}
	return keys, hashes
}

// cachedModules finds the modules of the module cache among files.
func cachedModules(files []file) []*cached {
	var modules []*cached
	byDir := map[string]*cached{}
	for _, f := range files {
		rest, inCache := strings.CutPrefix(f.path, "mc/")
		at := strings.Index(rest, "@")
		if !inCache || at < 0 || strings.HasPrefix(rest, "cache/") || strings.HasSuffix(rest, "/") {
			continue
		}
		version, name, inModule := strings.Cut(rest[at+1:], "/")
		if !inModule {
			continue
		}
		dir := rest[:at] + "@" + version
		if byDir[dir] == nil {
			byDir[dir] = &cached{escaped: rest[:at], version: version}
			modules = append(modules, byDir[dir])
		}
		byDir[dir].files = append(byDir[dir].files, file{name, f.content})
	}
	return modules
}

// withModuleCache adds to the files of a seed what the go command keeps
// beside the files of each module in its cache, and the go.sum file of
// the main module, so that a seed spells no hash. A file that the seed
// has is left as it is, but for the hashes of a go.sum or go.work.sum
// file that are written h1:?, which become the true ones. A seed that
// names one of the files as a directory goes without the file.
func withModuleCache(files []file) []file {
	at := map[string]int{}
	for i, f := range files {
		at[f.path] = i
	}
	add := func(path, content string) {
		_, has := at[path]
		_, isDir := at[path+"/"]
		if !has && !isDir {
			files = append(files, file{path, content})
		}
	}
	var lines []string
	for _, c := range cachedModules(files) {
		download := "mc/cache/download/" + c.escaped + "/@v/" + c.version
		keys, hashes := c.sums()
		add(download+".mod", c.goMod())
		// A file of a record ends in a newline. The go command takes
		// these two with one, though it writes them without.
		add(download+".info", fmt.Sprintf(`{"Version":%q,"Time":"2020-01-02T03:04:05Z"}`, unescape(c.version))+"\n")
		add(download+".ziphash", hashes[0]+"\n")
		for i, key := range keys {
			lines = append(lines, key+" "+hashes[i]+"\n")
			for sum, f := range files {
				if base := path.Base(f.path); base == "go.sum" || base == "go.work.sum" {
					files[sum].content = strings.ReplaceAll(f.content, key+" h1:?\n", key+" "+hashes[i]+"\n")
				}
			}
		}
	}
	if len(lines) > 0 {
		sort.Strings(lines)
		add("m/go.sum", strings.Join(lines, ""))
	}
	return files
}
