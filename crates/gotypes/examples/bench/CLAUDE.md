# crates/gotypes/examples/bench

One program, split by what the cases ask so that no file grows past
the limit. The Go program has a function of the same name for each
group of cases.

- `main.rs` makes the types that the cases share and has the cases
  that declare 1,000 names in a package, make types, signatures,
  structs and defined types with methods, look names up in one scope
  and through nested scopes, write types and objects, compare two
  types of a kind, ask whether a struct is comparable and compute type
  sets. Its first two lines are the memory that 100,000 declarations
  and 100,000 signatures hold.
- `sizes.rs` has the cases named size, which measure structs.
- `members.rs` has the cases named member, mset and missing: the
  lookup of a field and of a method, in the type itself and
  through three embedded fields, a name that is not there, the method
  set of a defined type and of one that gets its methods through three
  embedded fields, and the method of an interface that a type lacks.
- `generics.rs` has the cases named inst: making 1,000 instances of a
  generic struct and of a generic function type, finding an instance
  again in a context, comparing two instances and writing one. `main.rs`
  prints with it the memory that 100,000 instances hold.
- `methods.rs` has the cases named inst that ask for methods: making
  1,000 instances of a generic struct with three methods and each of
  their methods, selecting a method of an instance, its method set,
  and the method of an interface that it lacks.
- `implementing.rs` has the cases named impl, assert, core and valid:
  whether a type with five methods implements an interface of them
  and one of six, whether a type satisfies three terms and
  `comparable`, whether a value of an interface can have a type, the
  underlying type that two terms share, and making 1,000 instances of
  a generic struct whose type argument is checked.
- `unifying.rs` has the cases named unify: a unifier for two type
  parameters and one pair of types in an assignment, where the types
  are slices, function types, structs, instances, a defined type
  against its underlying type, an interface against a type with its
  methods, and a type parameter whose type set shares an underlying
  type.
- `inferring.rs` has the cases named infer: the type arguments of one
  call of a generic function, from a slice, for two type parameters,
  through the constraint of a type parameter, from untyped constants,
  with one type argument given, for a type parameter with methods,
  and a call whose argument does not fit, which writes the text of
  its error.
- `exprs.rs` has the cases named expr: the text of an expression that
  was parsed before, for a name, a call, a function literal, a type,
  1,000 parentheses inside each other and a sum of 1,001 operands.
