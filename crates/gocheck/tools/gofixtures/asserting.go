package main

var (
	// assertedUses are operands that assert the type of what a
	// package may or may not declare.
	assertedUses = []string{"any(1).(int)", "any(nil).(string)", "error(nil).(T)", "a.(T)", "a.(*T)", "b.(U)", "x.(int)",
		"1.(int)", "nil.(int)", "a.(type)", "a.(any)", "any(a).(T).x", "a.(T)[0]", "a.(int) + 1", "a.(error)", "c.(V)",
		"interface{ m() }(nil).(struct{ m func() })", "a.(T) == b.(T)", "&a.(T)", "*a.(*T)", "T(a).(U)", "a.(1)", "a.(x)",
		"[]any{1}[0].(int)", "a.([2]int)", "a.(undefined)", "a.(T[int])", "a.(interface{ int })", "a.(comparable)"}
	// assertedTypes are the types that an assertion asks for.
	assertedTypes = []string{"int", "string", "T", "U", "V", "*T", "*U", "error", "any", "interface{ m() }", "struct{ T }",
		"[]int", "x", "1", "undefined", "T[int]", "[...]int", "struct{ m func() }", "struct{ M func() }", "struct{ U; V }",
		"interface{ int }", "comparable", "struct{ *T }", "struct{ T; m int }", "type", "**T", "func()", "map[int]T"}
)

// asserted is a type assertion of the operand x, sometimes with what
// selects, indexes or compares behind it.
func (g *generator) asserted(x string) string {
	if g.chance(5) {
		x = "(" + x + ")"
	}
	out := x + ".(" + pick(g, assertedTypes) + ")"
	switch g.random.IntN(10) {
	case 0:
		return out + ".x"
	case 1:
		return out + ".m"
	case 2:
		return out + "[0]"
	case 3:
		return out + " == " + pick(g, []string{"nil", "a", "1", "T{}"})
	}
	return out
}
