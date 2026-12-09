//! The codes of the checker's errors: Go's `internal/types/errors`.
//!
//! gopls shows the name of the code beside a diagnostic and links to
//! its documentation, so the names and the numbers are Go's.

/// Declares [`Code`] from rows of a name and Go's number for it.
macro_rules! codes {
    ($($(#[$doc:meta])* $name:ident = $number:literal,)+) => {
        /// What kind of error the checker reports: Go's `errors.Code`.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum Code {
            $($(#[$doc])* $name,)+
        }

        impl Code {
            /// Go's number of the code.
            #[must_use]
            pub const fn number(self) -> i32 {
                match self {
                    $(Self::$name => $number,)+
                }
            }

            /// The name of the code, as Go's `Code.String`.
            #[must_use]
            pub const fn name(self) -> &'static str {
                match self {
                    $(Self::$name => stringify!($name),)+
                }
            }
        }
    };
}

codes! {
    /// If an invalid syntax tree is provided to the type checker.
    InvalidSyntaxTree = -1,
    /// It is reserved for errors that only apply while in self-test mode.
    Test = 1,
    /// When a package name is the blank identifier "_".
    BlankPkgName = 2,
    /// When a file's package name doesn't match the package name already
    /// established by other files.
    MismatchedPkgName = 3,
    /// When a package identifier is used outside of a selector expression.
    InvalidPkgUse = 4,
    /// When an import path is not valid.
    BadImportPath = 5,
    /// When importing a package fails.
    BrokenImport = 6,
    /// When the special import "C" is renamed.
    ImportCRenamed = 7,
    /// When an import is unused.
    UnusedImport = 8,
    /// When an invalid cycle is detected within the initialization graph.
    InvalidInitCycle = 9,
    /// When an identifier is declared multiple times.
    DuplicateDecl = 10,
    /// When a declaration cycle is not valid.
    InvalidDeclCycle = 11,
    /// When a cycle in type definitions results in a type that is not well-
    /// defined.
    InvalidTypeCycle = 12,
    /// When a const declaration has a non-constant initializer.
    InvalidConstInit = 13,
    /// When a const value cannot be converted to its target type.
    InvalidConstVal = 14,
    /// When the underlying type in a const declaration is not a valid
    /// constant type.
    InvalidConstType = 15,
    /// When the predeclared (untyped) value nil is used to initialize a
    /// variable declared without an explicit type.
    UntypedNilUse = 16,
    /// When the number of values on the right-hand side of an assignment or
    /// initialization expression does not match the number of variables on
    /// the left-hand side.
    WrongAssignCount = 17,
    /// When the left-hand side of an assignment is not assignable.
    UnassignableOperand = 18,
    /// When a short variable declaration (':=') does not declare new
    /// variables.
    NoNewVar = 19,
    /// When an assignment operation (+=, *=, etc) does not have single-
    /// valued left-hand or right-hand side.
    MultiValAssignOp = 20,
    /// When a value of type T is used as an interface, but T does not
    /// implement a method of the expected interface.
    InvalidIfaceAssign = 21,
    /// When a chan assignment is invalid.
    InvalidChanAssign = 22,
    /// When the type of the right-hand side expression in an assignment
    /// cannot be assigned to the type of the variable being assigned.
    IncompatibleAssign = 23,
    /// When trying to assign to a struct field in a map value.
    UnaddressableFieldAssign = 24,
    /// When the identifier used as the underlying type in a type
    /// declaration or the right-hand side of a type alias does not denote a
    /// type.
    NotAType = 25,
    /// When an array length is not a constant value.
    InvalidArrayLen = 26,
    /// When a method name is '_'.
    BlankIfaceMethod = 27,
    /// When a map key type does not support the == and != operators.
    IncomparableMapKey = 28,
    /// When an embedded field is of the pointer form *T, and T itself is
    /// itself a pointer, an unsafe.Pointer, or an interface.
    InvalidPtrEmbed = 30,
    /// When a method declaration does not have exactly one receiver
    /// parameter.
    BadRecv = 31,
    /// When a receiver type expression is not of the form T or *T, or T is
    /// a pointer type.
    InvalidRecv = 32,
    /// When an identifier appears as both a field and method name.
    DuplicateFieldAndMethod = 33,
    /// When two methods on the same receiver type have the same name.
    DuplicateMethod = 34,
    /// When a blank identifier is used as a value or type.
    InvalidBlank = 35,
    /// When the predeclared identifier iota is used outside of a constant
    /// declaration.
    InvalidIota = 36,
    /// When an init function is missing its body.
    MissingInitBody = 37,
    /// When an init function declares parameters or results.
    InvalidInitSig = 38,
    /// When init is declared as anything other than a function.
    InvalidInitDecl = 39,
    /// When main is declared as anything other than a function, in a main
    /// package.
    InvalidMainDecl = 40,
    /// When a function returns too many values for the expression context
    /// in which it is used.
    TooManyValues = 41,
    /// When a type expression is used where a value expression is expected.
    NotAnExpr = 42,
    /// When a float constant is truncated to an integer value.
    TruncatedFloat = 43,
    /// When a numeric constant overflows its target type.
    NumericOverflow = 44,
    /// When an operator is not defined for the type(s) used in an
    /// operation.
    UndefinedOp = 45,
    /// When operand types are incompatible in a binary operation.
    MismatchedTypes = 46,
    /// When a division operation is provable at compile time to be a
    /// division by zero.
    DivByZero = 47,
    /// When an increment or decrement operator is applied to a non-numeric
    /// value.
    NonNumericIncDec = 48,
    /// When the & operator is applied to an unaddressable expression.
    UnaddressableOperand = 49,
    /// When a non-pointer value is indirected via the '*' operator.
    InvalidIndirection = 50,
    /// When an index operation is applied to a value that cannot be
    /// indexed.
    NonIndexableOperand = 51,
    /// When an index argument is not of integer type, negative, or out-of-
    /// bounds.
    InvalidIndex = 52,
    /// When constant indices in a slice expression are decreasing in value.
    SwappedSliceIndices = 53,
    /// When a slice operation is applied to a value whose type is not
    /// sliceable, or is unaddressable.
    NonSliceableOperand = 54,
    /// When a three-index slice expression (a\[x:y:z\]) is applied to a
    /// string.
    InvalidSliceExpr = 55,
    /// When the right-hand side of a shift operation is either non-integer,
    /// negative, or too large.
    InvalidShiftCount = 56,
    /// When the shifted operand is not an integer.
    InvalidShiftOperand = 57,
    /// When there is a channel receive from a value that is either not a
    /// channel, or is a send-only channel.
    InvalidReceive = 58,
    /// When there is a channel send to a value that is not a channel, or is
    /// a receive-only channel.
    InvalidSend = 59,
    /// When an index is duplicated in a slice, array, or map literal.
    DuplicateLitKey = 60,
    /// When a map literal is missing a key expression.
    MissingLitKey = 61,
    /// When the key in a key-value element of a slice or array literal is
    /// not an integer constant.
    InvalidLitIndex = 62,
    /// When an array literal exceeds its length.
    OversizeArrayLit = 63,
    /// When a struct literal contains a mix of positional and named
    /// elements.
    MixedStructLit = 64,
    /// When a positional struct literal has an incorrect number of values.
    InvalidStructLit = 65,
    /// When a struct literal refers to a field that does not exist on the
    /// struct type.
    MissingLitField = 66,
    /// When a struct literal contains duplicated fields.
    DuplicateLitField = 67,
    /// When a positional struct literal implicitly assigns an unexported
    /// field of an imported type.
    UnexportedLitField = 68,
    /// When a field name is not a valid identifier.
    InvalidLitField = 69,
    /// When a composite literal omits a required type identifier.
    UntypedLit = 70,
    /// When a composite literal expression does not match its type.
    InvalidLit = 71,
    /// When a selector is ambiguous.
    AmbiguousSelector = 72,
    /// When a package-qualified identifier is undeclared by the imported
    /// package.
    UndeclaredImportedName = 73,
    /// When a selector refers to an unexported identifier of an imported
    /// package.
    UnexportedName = 74,
    /// When an identifier is not declared in the current scope.
    UndeclaredName = 75,
    /// When a selector references a field or method that does not exist.
    MissingFieldOrMethod = 76,
    /// When a "..." occurs in a context where it is not valid.
    BadDotDotDotSyntax = 77,
    /// When a "..." is used on the final argument to a non-variadic
    /// function.
    NonVariadicDotDotDot = 78,
    /// When a "..." is used in a non-variadic built-in function.
    InvalidDotDotDot = 81,
    /// When a built-in function is used as a function-valued expression,
    /// instead of being called.
    UncalledBuiltin = 82,
    /// When append is called with a first argument that is not a slice.
    InvalidAppend = 83,
    /// When an argument to the cap built-in function is not of supported
    /// type.
    InvalidCap = 84,
    /// When close(...) is called with an argument that is not of channel
    /// type, or that is a receive-only channel.
    InvalidClose = 85,
    /// When the arguments are not of slice type or do not have compatible
    /// type.
    InvalidCopy = 86,
    /// When the complex built-in function is called with arguments with
    /// incompatible types.
    InvalidComplex = 87,
    /// When the delete built-in function is called with a first argument
    /// that is not a map.
    InvalidDelete = 88,
    /// When the imag built-in function is called with an argument that does
    /// not have complex type.
    InvalidImag = 89,
    /// When an argument to the len built-in function is not of supported
    /// type.
    InvalidLen = 90,
    /// When make is called with three arguments, and its length argument is
    /// larger than its capacity argument.
    SwappedMakeArgs = 91,
    /// When make is called with an unsupported type argument.
    InvalidMake = 92,
    /// When the real built-in function is called with an argument that does
    /// not have complex type.
    InvalidReal = 93,
    /// When a type assertion is applied to a value that is not of interface
    /// type.
    InvalidAssert = 94,
    /// It occurs for a type assertion x.(T) when the value x of interface
    /// cannot have dynamic type T, due to a missing or mismatching method
    /// on T.
    ImpossibleAssert = 95,
    /// When the argument type cannot be converted to the target.
    InvalidConversion = 96,
    /// When there is no valid implicit conversion from an untyped value
    /// satisfying the type constraints of the context in which it is used.
    InvalidUntypedConversion = 97,
    /// When unsafe.Offsetof is called with an argument that is not a
    /// selector expression.
    BadOffsetofSyntax = 98,
    /// When unsafe.Offsetof is called with a method selector, rather than a
    /// field selector, or when the field is embedded via a pointer.
    InvalidOffsetof = 99,
    /// When a side-effect free expression is used as a statement.
    UnusedExpr = 100,
    /// When a variable is declared but unused.
    UnusedVar = 101,
    /// When a function with results is missing a return statement.
    MissingReturn = 102,
    /// When a return statement returns an incorrect number of values.
    WrongResultCount = 103,
    /// When the name of a value implicitly returned by an empty return
    /// statement is shadowed in a nested scope.
    OutOfScopeResult = 104,
    /// When an if condition is not a boolean expression.
    InvalidCond = 105,
    /// When there is a declaration in a for-loop post statement.
    InvalidPostDecl = 106,
    /// When two iteration variables are used while ranging over a channel.
    InvalidIterVar = 108,
    /// When the type of a range expression is not a valid type for use with
    /// a range loop.
    InvalidRangeExpr = 109,
    /// When a break statement is not within a for, switch, or select
    /// statement of the innermost function definition.
    MisplacedBreak = 110,
    /// When a continue statement is not within a for loop of the innermost
    /// function definition.
    MisplacedContinue = 111,
    /// When a fallthrough statement is not within an expression switch.
    MisplacedFallthrough = 112,
    /// When a type or expression switch has duplicate cases.
    DuplicateCase = 113,
    /// When a type or expression switch has multiple default clauses.
    DuplicateDefault = 114,
    /// When a .(type) expression is used anywhere other than a type switch.
    BadTypeKeyword = 115,
    /// When .(type) is used on an expression that is not of interface type.
    InvalidTypeSwitch = 116,
    /// When a switch expression is not comparable.
    InvalidExprSwitch = 117,
    /// When a select case is not a channel send or receive.
    InvalidSelectCase = 118,
    /// When an undeclared label is jumped to.
    UndeclaredLabel = 119,
    /// When a label is declared more than once.
    DuplicateLabel = 120,
    /// When a break or continue label is not on a for, switch, or select
    /// statement.
    MisplacedLabel = 121,
    /// When a label is declared and not used.
    UnusedLabel = 122,
    /// When a label jumps over a variable declaration.
    JumpOverDecl = 123,
    /// When a forward jump goes to a label inside a nested block.
    JumpIntoBlock = 124,
    /// When a pointer method is called but the argument is not addressable.
    InvalidMethodExpr = 125,
    /// When too few or too many arguments are passed by a function call.
    WrongArgCount = 126,
    /// When an expression is called that is not of function type.
    InvalidCall = 127,
    /// When a restricted expression-only built-in function is suspended via
    /// go or defer.
    UnusedResults = 128,
    /// When a deferred expression is not a function call, for example if
    /// the expression is a type conversion.
    InvalidDefer = 129,
    /// When a go expression is not a function call, for example if the
    /// expression is a type conversion.
    InvalidGo = 130,
    /// When a declaration has invalid syntax.
    BadDecl = 131,
    /// When an identifier occurs more than once on the left hand side of a
    /// short variable declaration.
    RepeatedDecl = 132,
    /// When unsafe.Add is called with a length argument that is not of
    /// integer type.
    InvalidUnsafeAdd = 133,
    /// When unsafe.Slice is called with a pointer argument that is not of
    /// pointer type or a length argument that is not of integer type,
    /// negative, or out of bounds.
    InvalidUnsafeSlice = 134,
    /// When a language feature is used that is not supported at this Go
    /// version.
    UnsupportedFeature = 135,
    /// When a non-generic type is used where a generic type is expected: in
    /// type or function instantiation.
    NotAGenericType = 136,
    /// When a type or function is instantiated with an incorrect number of
    /// type arguments, including when a generic type or function is used
    /// without instantiation.
    WrongTypeArgCount = 137,
    /// When type or function type argument inference fails to infer all
    /// type arguments.
    CannotInferTypeArgs = 138,
    /// When a type argument does not satisfy its corresponding type
    /// parameter constraints.
    InvalidTypeArg = 139,
    /// When an invalid cycle is detected within the instantiation graph.
    InvalidInstanceCycle = 140,
    /// When an embedded union or approximation element is not valid.
    InvalidUnion = 141,
    /// When a constraint-type interface is used outside of constraint
    /// position.
    MisplacedConstraintIface = 142,
    /// When methods have type parameters.
    InvalidMethodTypeParams = 143,
    /// When a type parameter is used in a place where it is not permitted.
    MisplacedTypeParam = 144,
    /// When unsafe.SliceData is called with an argument that is not of
    /// slice type.
    InvalidUnsafeSliceData = 145,
    /// When unsafe.String is called with a length argument that is not of
    /// integer type, negative, or out of bounds.
    InvalidUnsafeString = 146,
    /// When clear is called with an argument that is not of map or slice
    /// type.
    InvalidClear = 148,
    /// If unsafe.Sizeof or unsafe.Offsetof is called with an expression
    /// whose type is too large.
    TypeTooLarge = 149,
    /// If min or max is called with an operand that cannot be ordered
    /// because it does not support the < operator.
    InvalidMinMaxOperand = 150,
    /// `TooNew` indicates that, through build tags or a go.mod file, a source
    /// file requires a version of Go that is newer than the logic of the
    /// type checker.
    TooNew = 151,
}
