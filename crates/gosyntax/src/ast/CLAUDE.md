# crates/gosyntax/src/ast

A port of the node types of `go/ast`. The parser fills a `Tree`, and the
type checker and every feature of the server will read it.

- `mod.rs` re-exports the public types and holds `Node` (any node of a
  tree), `unparen`, `unindex` (the generic expression of an index), and the macros that run one expression for a tagged id
  of any kind.
- `pos.rs` is `Pos`: Go's `token.Pos` for a file of base 1.
- `id.rs` is how a node names another: `Id<T>`, the tagged ids `ExprId`,
  `StmtId`, `SpecId` and `DeclId`, and `List<T>`.
- `exprs.rs`, `stmts.rs` and `decls.rs` are the node structs, field for
  field as in Go, with Go's field names in snake case.
- `tree.rs` is `Tree`: one arena for each kind of node and for each kind of
  id list.
- `extent.rs` is Go's `Pos` and `End` methods.
- `comment.rs` is Go's `CommentGroup.Text`, the text of a comment group
  without its markers, and `is_directive`, which Go's printer needs too.
- `directive.rs` is Go's `ParseDirective` and `Directive.ParseArgs`: a
  comment such as `//go:embed a b` as its tool, its name and its
  arguments.
- `fields.rs` is the table of every node's fields under their Go names and
  in Go's order, `visit`, which shows them to a `Visitor`, and `children`,
  the nodes that a node holds.
- `remap.rs` is how one tree takes nodes from another or swaps a child:
  `graft` copies a statement with every node below it from another tree
  and moves their positions, and `replace` puts a node in the place of a
  child of a parent. The `Mapper` that both use visits every position
  and child field of a node, through the table of `fields.rs`. gopls's
  repair of broken files needs both.
- `slots.rs` is `Slots`: a number for each expression of a tree, from 0
  and without gaps, so that a pass keeps what it learns about the
  expressions in a `Vec` instead of a map.
- `tests/` holds the unit tests.

## Layout

A node is a `Copy` struct in the arena of its type. Where Go has a pointer
or an interface, the node has a 4-byte id: the index in the arena plus one,
so that `Option<Id<T>>` is 4 bytes too. `ExprId`, `StmtId`, `SpecId` and
`DeclId` stand for Go's interfaces: the low 5 bits say which arena, the
rest is the index. A slice is a `List`, a start and a length in an arena of
ids, 8 bytes. A `Pos` is 4 bytes.

A node holds no text. `Ident::name`, `BasicLit::value` and `Comment::text`
take the source the tree was parsed from and return what Go stores in a
string. An `Ident` is its position and its length, 8 bytes. The parser
makes up the name `_` in some recoveries: that identifier is one byte wide
whatever is in the source at its position, and `name` answers `_`.

`tests/mod.rs` pins the sizes. They are the reason for this design, so a
change that grows a node must say why.

## Invariants

- The parser makes a child before its parent, except where
  `extract_name` rewrites one node in place with `Tree::set`. `graft`
  and `replace` give old parents new children, so a tree they changed
  has no such order. No node can reach itself.
- `Tree::get` with an id that names no node answers a node of zeros. It
  never panics, so an id of another tree is harmless.
- One arena holds at most `MAX_NODES` nodes, 2^27 - 1, the largest index a
  tagged id can carry. `Tree::push` past that drops the node, answers with
  the id of the last node, which is older than any node that will hold the
  answer, and marks the tree full. The parser then throws the tree away
  and reports an error. Nothing else may read a full tree.
- `extent.rs` and the tests walk trees with loops and their own stacks. A
  tree can be 100,000 nodes deep, so nothing here recurses over nodes.
- `Tree::all::<ImportSpec>()` and `Tree::all::<CommentGroup>()` are in
  source order. `graft` adds no import, as gopls's grafts add none to
  `File.Imports`. They are Go's `File.Imports` and `File.Comments`, which is
  why `File` has neither field.

## Differences from go/ast

- No `Obj`, `Scope` or `Unresolved`: identifiers are not resolved here. The
  type checker will do that.
- No `File.GoVersion`, `Incomplete` on struct and interface types, or
  `ImportSpec.EndPos`. The first two can be computed from the rest and
  nothing reads the third, which Go's parser never sets.
- `Walk`, `Inspect`, `FileExports` and the other helpers of `go/ast` are
  not ported. Add one when a caller needs it, on top of `visit`.
- A position is relative to its own file. There is no `FileSet`.
