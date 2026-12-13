package ref

import (
	_ "example.com/refs/lib"
	two "example.com/refs/lib"
	. "example.com/refs/mid"
	away "far.example"
)

var inS = two.Count + two.Limit + Middle.Age + int(Pi) + away.V

var named two.Named

var alias, é = Alias{Name: "a"}, "😀" + named.Name

var both = two.Count + Count
