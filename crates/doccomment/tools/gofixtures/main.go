// Command gofixtures records how go/doc/comment formats many doc
// comments, one tab-separated record per line, for the tests in
// src/tests.rs to compare with.
//
//	cd crates/doccomment/tools/gofixtures
//	GOTOOLCHAIN=go1.27.0 go run . -seeds > ../../src/seeds.tsv
//	GOTOOLCHAIN=go1.27.0 go run . > /tmp/doccomment.tsv
//	DOCCOMMENT_FIXTURES=/tmp/doccomment.tsv cargo test --release -p doccomment fixtures
//
// A record is the text of a comment and what Printer.Comment makes of
// Parser.Parse of it, with a zero Parser and a zero Printer, as gofmt
// calls them. The text is quoted by strconv.Quote and the answer twice,
// because it need not be UTF-8 and the test answers with a string.
//
// The seeds are the sections of the package's testdata files, the texts
// listed in more and found, a doc link between each two kinds of
// characters and to each directory of GOROOT/src, and then 400 random
// texts that start from the testdata alone. Without -seeds the inputs
// are -n texts: random ones, and seeds after random edits. With
// -markdown the answer is gopls's Markdown and with -synopsis Go's
// doc.Synopsis, the first sentence. With -std
// they are the doc comments of the standard library, as gofmt hands
// them over.
package main

import (
	"bufio"
	"flag"
	"fmt"
	"go/doc"
	"go/doc/comment"
	"go/parser"
	"go/token"
	"io/fs"
	"math/rand"
	"os"
	"path/filepath"
	"runtime"
	"strconv"
	"strings"
)

func answer(text string) string {
	var p comment.Parser
	var pr comment.Printer
	return string(pr.Comment(p.Parse(text)))
}

// markdown is gopls's DocCommentToMarkdown with the link target
// pkg.go.dev, which is its default.
func markdown(text string) string {
	var p comment.Parser
	var pr comment.Printer
	pr.HeadingID = func(*comment.Heading) string { return "" }
	pr.DocLinkURL = func(link *comment.DocLink) string {
		msg := fmt.Sprintf("https://%s/%s", "pkg.go.dev", link.ImportPath)
		if link.Name != "" {
			msg += "#"
			if link.Recv != "" {
				msg += link.Recv + "."
			}
			msg += link.Name
		}
		return msg
	}
	return string(pr.Markdown(p.Parse(text)))
}

// synopsis is the first sentence as gopls takes it for a hover.
func synopsis(text string) string { return doc.Synopsis(text) }

func check(err error) {
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
}

// sections returns the sections of the txtar files in the package's
// testdata directory.
func sections() []string {
	dir := filepath.Join(runtime.GOROOT(), "src", "go", "doc", "comment", "testdata")
	names, err := filepath.Glob(filepath.Join(dir, "*.txt"))
	check(err)
	var found []string
	for _, name := range names {
		data, err := os.ReadFile(name)
		check(err)
		var section []string
		for _, line := range strings.SplitAfter(string(data), "\n") {
			if strings.HasPrefix(line, "-- ") && strings.HasSuffix(line, " --\n") {
				found = append(found, strings.Join(section, ""))
				section = nil
				continue
			}
			section = append(section, line)
		}
		found = append(found, strings.Join(section, ""))
	}
	if len(found) < 240 {
		check(fmt.Errorf("only %d sections in the testdata", len(found)))
	}
	return found
}

// packages returns a text for each directory of GOROOT/src and a few
// names that are none. A doc link splits the text around it, so the two
// quotes after it become one character only if the name is a package
// that a doc link may name.
func packages() []string {
	entries, err := os.ReadDir(filepath.Join(runtime.GOROOT(), "src"))
	check(err)
	names := []string{"", "OS", "os ", "o", "osx", "main", "builtin", "unsafe", "C", "errors.", "zzz", "aaa", "std"}
	for _, entry := range entries {
		if entry.IsDir() {
			names = append(names, entry.Name())
		}
	}
	var texts []string
	for _, name := range names {
		texts = append(texts, "http://h/["+name+"]''", "http://h/["+name+".Name]''")
	}
	return texts
}

// Characters that are not ASCII, written so that no tool that passes
// this file on can change them.
var (
	nbsp   = string(rune(0xa0))
	bullet = string(rune(0x2022))
	eacute = string(rune(0xe9))
	degree = string(rune(0xb0))
	para   = string(rune(0xa7))
	stop   = string(rune(0x3002))
	upperE = string(rune(0xc9))
	digit3 = string(rune(0x663))
)

// A doc link in a place where it shows: see packages.
func shown(link string) string { return "http://h/" + link + "''" }

// A doc link in the other place where it shows: see around. This one
// also works for a link with characters that end a URL.
func after(link string) string { return "x " + link + " `````" }

// more are texts that the testdata of the package does not have.
var more = []string{
	"", "\n", " ", "\n\n\n", "x", "x\n", "\n\nx\n\n", " x", "\tx\n\ty", "  x\n   y\n  z", "x\n y", " x\ny", "\t x\n\t\ty\n \tz",
	" \n x\n \n y\n ", "x\n" + nbsp + "\ny", "x\n \t \ny", "   \nx", "x\r\ny\r\n",
	// Headings.
	"# H", "#H", "#", "# ", "#\tH", "# H\nmore", "x\n\n# H\n\ny", "#  H  ", "# ", "x\n\n#\n\ny", "# [os] ``q'' http://x",
	"x\n\nHead\n\ny", "Head\n\ny", "x\n\nHead\n\n y", "x\n\nHead\n\n", "x\n\nHead\ny", "x\n\nhead\n\ny", "x\n\nHead.\n\ny",
	"x\n\nHead's Tale\n\ny", "x\n\nHeads' Tale\n\ny", "x\n\nHead's\n\ny", "x\n\nHead'st\n\ny", "x\n\nA.B\n\ny", "x\n\nA. B\n\ny",
	"x\n\nA.\n\ny", "x\n\nHead (a, b)\n\ny", "x\n\nHead: a\n\ny", "x\n\nHead" + degree + "a\n\ny", "x\n\nHead" + para + "a\n\ny",
	"x\n\nHead" + eacute + "\n\ny", "x\n\n" + upperE + "a\n\ny", "x\n\n" + eacute + "a\n\ny", "x\n\nHead 3\n\ny", "x\n\nHead " + digit3 + "\n\ny",
	"x\n\nHead-\n\ny", "x\n\n  Head  \n\ny", "x\n\nHead_a\n\ny", "x\n\nHead\xff\n\ny", "x\n\n\xffHead\n\ny", "x\n\nHead\n\n\n\ny",
	"x\n\nA's b's c\n\ny", "x\n\nA.b.c\n\ny", "x\n\nA 's\n\ny", "x\n\nA\n\nB\n\ny", "x\n\n1A\n\ny", "x\n\nH\n\ny\n\nI\n\nz",
	// Code.
	"x\n\n\tcode\n\ny", "x\n\tcode\ny", "x\n\n\tcode\n\n\tmore\n\ny", "\tcode", "x\n\n\t\tcode\n\t more\n", "x\n\n  a\n\n\n  b\n\n\ny",
	"x\n\n\tfunc f() {\n}\ny", "x\n\n\tf {\n}}\n}\ny", "x\nfunc f() {\n\tbody\n}\ny", "x\ny {\n\tbody\n}", "x\ny \\\n\tbody\nz", "y {\n\tbody",
	"x {\n\ta\ny {\n\tb", "x\n\n\ta  \n\t  b\n\t\n\tc", "x\n\n\t" + nbsp + "\n\ta", "func f() {\n\ta\n\n\tb\n}", "a {\nb {\n\tc",
	// Lists.
	"x\n\n  - a\n  - b\n\ny", "x\n  - a\n  - b\ny", "x\n\n  * a\n  + b\n  " + bullet + " c\n", "x\n\n  1. a\n  2. b\n", "x\n\n  1) a\n  23) b\n",
	"x\n\n  - a\n\n  - b\n", "x\n\n  - a\n    more\n\n    para\n  - b\n", "x\n\n  - a\n  1. b\n  - c\n", "x\n\n  1. a\n  - b\n  2. c\n",
	"  - a", "- a", "-a", "- ", " -  ", "x\n- a\n- b\n  wrapped\n", "x\n- a\n- b\n  wrapped\n- c\n\n- d\n", "- a\n  b", "x\n- a\n\ty", "1. a\n   b\n2. c",
	"x\n\n  1.a\n", "x\n\n  1 a\n", "x\n\n  1.\n", "x\n\n  1. \n", "x\n\n  007. a\n", "x\n\n  -\ta\n", "x\n\n  - - a\n", "x\n\n  --a\n", "x\n\n  " + bullet + "a\n",
	"x\n\n  - a\n\n\n  - b\n  \n  - c", "x\n\n  - [a]: http://x\n  - b [a]\n", "x\n\n  - a\n\n    [a]: http://x\n", "x\n\n  - [os] ``a''\n    b ''\n",
	"x\n\n  - a\n  code\n", "x\n\n  - a\n}\ny", "x\n  - a\n\n  - b\n\n  - c\ny", "x\n\n   - a\n  - b\n    - c\n", "- a\n- b\n\tc\n- d", "x\n- a\nb\n\tc", "- a\n\tb\n- c\n- d\n\n- e",
	"x\n\n 1. a\n\n x\n\n 1. b\n", "\t- a\n\n\t  b\n\n\t- c\n\n\td", "x\n\n  - a\n  - \n", "x\n\n  9999999999999999999999. a\n",
	// Link definitions.
	"[a]: http://x", "x [a] y\n\n[a]: http://x", "[a]: http://x\n[b]: https://y\n\nx [b]", "[a]: http://x\nnot one\n", "[a]:http://x", "[a]: x",
	"[a]:\thttp://x", "[a]: ", "[a]:  ", "[a]: http://", "[a]: gopher://x  ", "[a]: mailto://x", "[a]: HTTP://x", "[a]: xhttp://x", "[a] : http://x",
	"[]: http://x\n\nx [] y", "[a]: http://x\n[a]: http://y\n\n[a]", "[a b]: http://x\n\n[a\nb] [a\tb] [a  b]", "[a]: http://x\n\n[b[a] [a[a] [[a]] [a]]",
	"[a]: http://x\n\n[``a'']", "[``a'']: http://x\n\n[``a'']", "[a]: http://x\n\n[a]: http://y", "[a]: http://x\n\ny\n\n[b]: http://y\n\n[b]",
	"[a]: nntp://x\n[b]: file://y\n[c]: ftp://z\n\n[c] [a]", " [a]: http://x", "x\n\n\t[a]: http://x", "[a]: http://x y z", "[a]]: http://x\n\n[a]]",
	"[a]: http://x\n\n[a][a]x[a]", "[http://a''b]: http://x\n\n[http://a''b]", "[a]: http://x\n\nhttp://h/[a]''b", "[[a]: http://x\n\n[[a]",
	"[a]b]: http://x\n\n[a]b] [a]", "[a]: http://x\n\n[a", "[a]: http://x\n\na]", "[a]: http://x\n\n[b] [a] [c]\n\n[c]: http://z",
	"[a]: http:x", "[a]: http:x://y", "[a]: http:", "[a]: http:/x", "[a]: x://http://y", "[a]: http://x://y",
	"[a b]: http://x\n[c]: http://y\n\n[a\tb]", "[c]: http://y\n[a b]: http://x\n\n[a\nb]", "[a b]: http://x\n[c]: http://y\n\n[a  b]",
	"[a b]: http://x\n[c]: http://y\n\n[a b]", "[a]: http://x\n[c]: http://y\n\n[ a]", "[a]: http://x\n[c]: http://y\n\n[[a]", "[a]: http://x\n[c]: http://y\n\n[x[a]",
	// Doc links.
	shown("[os]"), shown("[os.File]"), shown("[*os.File]"), shown("[**os.File]"), shown("[os.File.Close]"), shown("[os.file]"), shown("[File]"),
	shown("[File.Close]"), shown("[x/y]"), shown("[x/y.Z]"), shown("[x/y.Z.W]"), shown("[x/y.z]"), shown("[x.y/z]"), shown("[-x/y]"), shown("[x//y]"),
	shown("[x/]"), shown("[/x]"), shown("[x/.y]"), shown("[x/y.]"), shown("[x/y~+-_.z]"), shown("[x/" + eacute + "]"), shown("[x/y z]"), shown("[os.]"),
	shown("[os." + upperE + "]"), shown("[os._]"), shown("[os.A1]"), shown("[os.1A]"), shown("[os.A_b]"), shown("[" + upperE + "/x]"), shown("[]"),
	shown("[os.A.B.C]"), shown("[encoding/json]"), shown("[encoding/json.Marshal]"), shown("[a.b/c.D.E]"), shown("[os.File ]"), shown("[ os]"),
	"http://h/a[os]''", "http://h/[os]a''", "http://h/" + eacute + "[os]''", "http://h/" + stop + "[os]" + stop + "''", "http://h/[os]" + eacute + "''",
	"http://h/[os]\xff''", "http://h/\xff[os]''", "http://h/ [os] ''", "[os]''", "http://h/[os]", "http://h/\n[os]\n''", "http://h/\t[os]\t''",
	"http://h/[os]$''", "http://h/$[os]''", "http://h/[os]`''", "http://h/([os])''", "map[os]int ''", "x [os] [bytes.Buffer] [io.Reader.Read] y",
	shown("[x/y$z]"), shown("[x/y@z]"), shown("[x/y=z]"), shown("[x/y*z]"), shown("[x/y%z]"), shown("[x/(y)]"), shown("[x/y#z]"), shown("[x/y&z]"),
	shown("[x/y'z]"), shown("[x/y{z}]"), shown("[x/Y9]"), shown("[x/y_z]"), shown("[x/y~z]"), shown("[x/y+z]"), shown("[x/y-z]"),
	after("[os." + upperE + "]"), after("[os." + eacute + "]"), after("[" + upperE + "/x]"), after("[x/" + eacute + "]"), after("[os.A" + eacute + "]"),
	after("[os.A" + stop + "]"), after("[os.A" + degree + "]"), after("[os.A\xff]"), after("[x/y z]"), after("[x/y:z]"), after("[x/y,z]"),
	after("[x/y\\z]"), after("[os.A]"), after("[os.a]"), after("[x/y]"), after("[os." + upperE + eacute + "9_]"), after("[x/y\xff]"),
	stop + "http://x/a''b", nbsp + "http://x/a''b", "\xffhttp://x/a''b", degree + "http://x/a''b", "a" + stop + "http://x/a''b", upperE + "http://x/a''b",
	// What Markdown reads as markup.
	"+ a", "- a\nb", "* a", "*a*", "#a", "# a\n\n#b", "1. a", "1) a", "12.a", "12)", "1a.", "1", "1 .", " 1. a", "a\n1. b", "+", "x\n+ y", "0",
	"a_b `c` *d* [e] <f> \\g", "a\nb\n\nc\n d\ne", "\\- a", "x\n\n\ta_b\n\n\t*c\n", "# a_b [os] http://x/_y", "x\n\nHead_\n\ny",
	"[a]: http://x/(y)_z\n\n[a] [``a''] [a]_", "[a_b]: http://x\n\n[a_b]", "http://x/a_b*c", "http://x/(a)", "x http://x/y. z", "[os.File_] [x/y_z.A] [x/y.A.B]",
	"[x/y+z] ([*os.File]) [os]. [encoding/json.Decoder.Decode]", "  - 1. a\n  - + b\n  - c_d\n\n    2) e\n", " 1. - a\n 2. [os]\n", nbsp + "- a" + nbsp,
	"\xff+ a", "x\n\n  - " + nbsp + "\n", "[a]: http://x\n\n [a] ", "9999999999999999999999. a", "1.", "1)\n", "-", "[os] - a", "[a]: http://x\n\n[a]. b",
	"http://x.\n- a", "*\n\n*", "x\n\n\t\n\ta\n\n\n\tb\n", "[b]: http://x/1\n[a]: http://x/2\n\n[a] [b] [a]", "1+ a", "12- b", "3#", "4* c",
	// Quotes and URLs.
	"``a''", "`a'", "```a'''", "````a''''", "`````", "``````", "a```b``c", "x ``` `` y", "x`` ```y ``", "''''", "'''", "``", "''", "`` ``` ``",
	"a``b```c````d`````e``f", "``` a ```` b `` c", "x```", "x````", "xx```` ``", "abc``` `` ``", "a ```\n``b", "``x```y``z",
	"http://x''", "http://x/''", "http://x/a''b", "xhttp://x/a''b", "x http://x/a''b", "x_http://x/a''b", "1http://x/a''b", eacute + "http://x/a''b",
	"http://x.''", "http://x/a.''", "http://x/a.b''", "http://x/(a''b)''", "http://x/(a''b''", "http://x/a)''b", "http://x/[a{b}(c)]''d",
	"http://x/[a{b](c)}''d", "http://x/a,b;c:d?e!f''", "http://x/a,''", "https://x''", "ftp://x''", "file://x''", "gopher://x''", "mailto://x''",
	"nntp://x''", "ssh://x''", "http:/x''", "http:x''", "http//x''", "http://''", "http://.x''", "http://-x''", "http://x:8080/''", "http://u@[::1]:80/''",
	"http://x" + eacute + "''", "http://x/" + eacute + "''", "http://x/a b''", "http://x/a\n''", "http://x/a<b>''", "http://x/a%20''", "http://x/~a$b&c#d=e@f''",
	"HTTP://x''", "Http://x''", "ahttp://x''", "a.http://x''", "ftps://x''", "https:///''", "http://x/''y''z", "http://x.y.z...''", "http://x/a''\n''b",
	"go.http://x''", "ab:http://x''", "abc://x''", "a ftp://x''.", "(http://x)''", "(http://x/)''", "<http://x/a''b>''",
}

// found are texts that the seeds above let pass when the Rust code was
// broken on purpose: the shortest random text that showed each break.
var found = []string{
	"\r\n\nAB\n\ny", "#  ", " 1\nHad\n\ny", "x\n\nA\n B\n\n[", "[\n\nA \n\ny", "-\n ) b", "[']:(http://",
	"{\n '\n1. x\t#", "1. a\n b\n2. c", "[*x/y.Z]\n`````\n\n\n\t",
	"!2) .'s\n\n  Head ;\n')(?;[os.File]  ```{```\n\n  ) {),http://h/",
	"[a]: http://x\n\n[b [a] [c]\n\n[c]: http://-", "http://h[[io]''", "[a]: http://\n[b]: https://yx\n\n[[a]",
	"http://[os._]''", "http://u@::1]:8''", "http://x.[''", "ftp://[''", "(http://ax/+''", "ftp:/22''",
	"http://h/[F/y]''", "http://h/[o/2]''",
}

// around returns a doc link with each kind of character before and after
// it. Go skips backticks after a run of three only if the run starts the
// piece of text it is in, so the five backticks after the link show
// whether a link ends the piece before them.
func around() []string {
	sides := []string{"", " ", "\t", "\n", ".", "a", "(", "$", eacute, stop, "\xff"}
	var texts []string
	for _, before := range sides {
		for _, after := range sides {
			texts = append(texts, "x"+before+"[os]"+after+"`````")
		}
	}
	return texts
}

func seeds() []string {
	all := append(sections(), more...)
	all = append(all, found...)
	all = append(all, around()...)
	all = append(all, packages()...)
	return append(all, sentences...)
}

// sentences are texts for doc.Synopsis: where a first sentence ends,
// the notices it drops, and what a first block may be.
var sentences = []string{
	"A. B. c", "a. b", "A. b", "AB. c", "aA. b", "x" + stop + "y", "x．y", "x.\\ny", "x.\ny", "x.\ty", "x.\ry",
	"Copyright 2020. x", "COPYRIGHT", "copyrİght x", "All Rights reserved", "all  rights", "author: x", "Authors. x", " copyright", "Kopyright", "copyrigh",
	"x [a] y.\n\n[a]: http://x", "x [a] y\n\n[a]: http://x\n", "x [a] y\n\n[a]: http://x\n[b]: http://y\n\nz [b]", "  x   y  \n z.", "x\xffy. z", "\xff. z", upperE + ". x", "a" + upperE + ". x", upperE + upperE + ". x",
	"x. ", ".", " .", ". x", "a.b. c", "e.g. this", "U.S. x", "ok U.S.A. yes", "- item", "1. x", "x\n\n\tcode", "x\n# H", "# H", "# H. x", "\tcode. x", "x" + nbsp + "y. z", "x." + nbsp + "y", " \n\t ", "http://h/x. y", "[os.File] is. x", "``q''. x",
}

// notices are pieces that make a random text start like a notice or
// end a sentence, for -synopsis.
var notices = []string{"Copyright", "copyright ", "All rights", "Author", ". ", ". ", "A", "B.", "．", "İ"}

var pieces = []string{
	"a", "b", "Head", "word", "x", "os", "File", "1", "23", eacute, upperE,
	" ", " ", " ", "  ", "\t", "\n", "\n", "\n", "\n\n", "\n\n", "\n  ", "\n\t", "\n\n\t", "\n\n  ",
	"- ", "* ", "+ ", bullet + " ", "1. ", "2) ", "-", ".", ")", "#", "# ", "{", "}", "\\", "'", "'s", "''", "`", "``", "```",
	"[", "]", "[", "]", "]:", "]: ", "[a]", "[os]", "[os.File]", "[*x/y.Z]", "[a]: http://x", "\n\n[a]: http://x\n\n", "\n[b]: https://y",
	"http://", "http://h/", "https://x.y/z", "ftp://x", "://", ":", "/", "(", ")", ",", "!", "?", ";", "\xff", nbsp, "\r", stop, degree,
}

func random(r *rand.Rand, seeds []string) string {
	pick := func(from []string) string { return from[r.Intn(len(from))] }
	if r.Intn(3) == 0 {
		// A seed after a few edits.
		out := []byte(pick(seeds))
		for range 1 + r.Intn(4) {
			at := r.Intn(len(out) + 1)
			switch r.Intn(3) {
			case 0:
				out = append(out[:at:at], append([]byte(pick(pieces)), out[at:]...)...)
			case 1:
				if at < len(out) {
					out = append(out[:at:at], out[at+1:]...)
				}
			case 2:
				if at < len(out) {
					out[at] = pick(pieces)[0]
				}
			}
		}
		return string(out)
	}
	var out strings.Builder
	for range r.Intn(40) {
		out.WriteString(pick(pieces))
	}
	return out.String()
}

// std returns the text of the doc comments of the standard library as
// the printer cuts them out: see formatDocComment in go/printer.
func std() []string {
	var texts []string
	seen := map[string]bool{}
	root := filepath.Join(runtime.GOROOT(), "src")
	check(filepath.WalkDir(root, func(path string, entry fs.DirEntry, err error) error {
		if err != nil || entry.IsDir() || !strings.HasSuffix(path, ".go") {
			return err
		}
		file, err := parser.ParseFile(token.NewFileSet(), path, nil, parser.ParseComments)
		if err != nil {
			return nil
		}
		for _, group := range file.Comments {
			var text strings.Builder
			if first := group.List[0].Text; strings.HasPrefix(first, "/*") {
				text.WriteString(first[2 : len(first)-2])
			} else {
				for _, c := range group.List {
					text.WriteString(strings.TrimPrefix(strings.TrimPrefix(c.Text, "//"), " "))
					text.WriteString("\n")
				}
			}
			if !seen[text.String()] {
				seen[text.String()] = true
				texts = append(texts, text.String())
			}
		}
		return nil
	}))
	return texts
}

func main() {
	onlySeeds := flag.Bool("seeds", false, "record the seeds")
	asMarkdown := flag.Bool("markdown", false, "record the Markdown that gopls makes in place of the standard form")
	asSynopsis := flag.Bool("synopsis", false, "record the first sentence, Go's doc.Synopsis, in place of the standard form")
	onlyStd := flag.Bool("std", false, "record the comments of the standard library")
	n := flag.Int("n", 300000, "how many random texts to record")
	seed := flag.Int64("seed", 1, "the seed of the random texts")
	flag.Parse()
	out := bufio.NewWriter(os.Stdout)
	defer out.Flush()
	record := func(text string) {
		made := answer(text)
		if *asMarkdown {
			made = markdown(text)
		}
		if *asSynopsis {
			made = synopsis(text)
		}
		fmt.Fprintf(out, "%s\t%s\n", strconv.Quote(text), strconv.Quote(strconv.Quote(made)))
	}
	if *onlyStd {
		for _, text := range std() {
			record(text)
		}
		return
	}
	all := seeds()
	r := rand.New(rand.NewSource(*seed))
	if *asSynopsis && !*onlySeeds {
		pieces = append(pieces, notices...)
	}
	if *onlySeeds {
		for _, text := range all {
			record(text)
		}
		// The random texts of the seeds start from the testdata alone,
		// so that a new seed does not change them all.
		all = sections()
		*n = 400
	}
	for range *n {
		record(random(r, all))
	}
}
