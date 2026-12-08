//! The lexical tokens of Go: a port of `go/token`'s `Token`.
//!
//! The variants keep `go/token`'s order, so the three classes (literals,
//! operators, keywords) are contiguous and class tests are range checks.

/// Declares [`Token`] and the text of each variant from one list, so that a
/// token and its spelling cannot drift apart.
macro_rules! define_tokens {
    ($($(#[$doc:meta])* $name:ident = $text:literal,)+) => {
        /// A lexical token of the Go language.
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
        #[repr(u8)]
        pub enum Token {
            $(
                $(#[$doc])*
                #[doc = concat!("`", $text, "`")]
                $name,
            )+
        }

        /// The text of `token`, read by [`Token::as_str`].
        const fn text(token: Token) -> &'static str {
            match token {
                $(Token::$name => $text,)+
            }
        }
    };
}

define_tokens! {
    /// A character that starts no token, and the token of a node that has
    /// none, as in Go, where it is the zero value. Its name is
    #[default]
    Illegal = "ILLEGAL",
    /// The end of the source. Its name is
    Eof = "EOF",
    /// A `//` or `/* */` comment. Its name is
    Comment = "COMMENT",

    /// An identifier such as `main`. Its name is
    Ident = "IDENT",
    /// An integer literal such as `12345`. Its name is
    Int = "INT",
    /// A floating-point literal such as `123.45`. Its name is
    Float = "FLOAT",
    /// An imaginary literal such as `123.45i`. Its name is
    Imag = "IMAG",
    /// A rune literal such as `'a'`. Its name is
    Char = "CHAR",
    /// A string literal such as `"abc"`. Its name is
    String = "STRING",

    Add = "+",
    Sub = "-",
    Mul = "*",
    Quo = "/",
    Rem = "%",

    And = "&",
    Or = "|",
    Xor = "^",
    Shl = "<<",
    Shr = ">>",
    AndNot = "&^",

    AddAssign = "+=",
    SubAssign = "-=",
    MulAssign = "*=",
    QuoAssign = "/=",
    RemAssign = "%=",

    AndAssign = "&=",
    OrAssign = "|=",
    XorAssign = "^=",
    ShlAssign = "<<=",
    ShrAssign = ">>=",
    AndNotAssign = "&^=",

    Land = "&&",
    Lor = "||",
    Arrow = "<-",
    Inc = "++",
    Dec = "--",

    Eql = "==",
    Lss = "<",
    Gtr = ">",
    Assign = "=",
    Not = "!",

    Neq = "!=",
    Leq = "<=",
    Geq = ">=",
    Define = ":=",
    Ellipsis = "...",

    Lparen = "(",
    Lbrack = "[",
    Lbrace = "{",
    Comma = ",",
    Period = ".",

    Rparen = ")",
    Rbrack = "]",
    Rbrace = "}",
    Semicolon = ";",
    Colon = ":",

    Break = "break",
    Case = "case",
    Chan = "chan",
    Const = "const",
    Continue = "continue",

    Default = "default",
    Defer = "defer",
    Else = "else",
    Fallthrough = "fallthrough",
    For = "for",

    Func = "func",
    Go = "go",
    Goto = "goto",
    If = "if",
    Import = "import",

    Interface = "interface",
    Map = "map",
    Package = "package",
    Range = "range",
    Return = "return",

    Select = "select",
    Struct = "struct",
    Switch = "switch",
    Type = "type",
    Var = "var",

    Tilde = "~",
}

/// The precedence of a token that is not a binary operator.
pub const LOWEST_PRECEDENCE: u8 = 0;
/// The precedence of unary operators.
pub const UNARY_PRECEDENCE: u8 = 6;
/// The precedence of selectors, calls and the other primary expressions.
pub const HIGHEST_PRECEDENCE: u8 = 7;

impl Token {
    /// The text `go/token` prints for the token: the spelling of an operator
    /// or keyword (`"+"`, `"func"`), and the upper-case name of every other
    /// token (`"IDENT"`).
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        text(self)
    }

    /// The precedence of the token as a binary operator, from 1 (`||`) to 5
    /// (`*`), or [`LOWEST_PRECEDENCE`] for every other token.
    #[must_use]
    pub const fn precedence(self) -> u8 {
        if matches!(self, Self::Lor) {
            1
        } else if matches!(self, Self::Land) {
            2
        } else if matches!(
            self,
            Self::Eql | Self::Neq | Self::Lss | Self::Leq | Self::Gtr | Self::Geq
        ) {
            3
        } else if matches!(self, Self::Add | Self::Sub | Self::Or | Self::Xor) {
            4
        } else if matches!(
            self,
            Self::Mul | Self::Quo | Self::Rem | Self::Shl | Self::Shr | Self::And | Self::AndNot
        ) {
            5
        } else {
            LOWEST_PRECEDENCE
        }
    }

    /// Whether the token is an identifier or a basic literal.
    #[must_use]
    pub fn is_literal(self) -> bool {
        (Self::Ident..=Self::String).contains(&self)
    }

    /// Whether the token is an operator or a delimiter.
    #[must_use]
    pub fn is_operator(self) -> bool {
        (Self::Add..=Self::Colon).contains(&self) || self == Self::Tilde
    }

    /// Whether the token is a keyword.
    #[must_use]
    pub fn is_keyword(self) -> bool {
        (Self::Break..=Self::Var).contains(&self)
    }
}

/// The keyword spelled `ident`, or [`Token::Ident`] when it is not a keyword.
///
/// The length and the first two bytes pick the only keyword `ident` can be,
/// so a lookup costs one comparison and never hashes.
#[must_use]
pub fn lookup(ident: &[u8]) -> Token {
    match candidate(ident) {
        Some(keyword) if keyword.as_str().as_bytes() == ident => keyword,
        Some(_) | None => Token::Ident,
    }
}

/// The only keyword with the length and first two bytes of `ident`.
const fn candidate(ident: &[u8]) -> Option<Token> {
    let &[first, second, ..] = ident else {
        return None;
    };
    let keyword = match (ident.len(), first, second) {
        (2, b'g', _) => Token::Go,
        (2, b'i', _) => Token::If,
        (3, b'f', _) => Token::For,
        (3, b'm', _) => Token::Map,
        (3, b'v', _) => Token::Var,
        (4, b'c', b'a') => Token::Case,
        (4, b'c', _) => Token::Chan,
        (4, b'e', _) => Token::Else,
        (4, b'f', _) => Token::Func,
        (4, b'g', _) => Token::Goto,
        (4, b't', _) => Token::Type,
        (5, b'b', _) => Token::Break,
        (5, b'c', _) => Token::Const,
        (5, b'd', _) => Token::Defer,
        (5, b'r', _) => Token::Range,
        (6, b'i', _) => Token::Import,
        (6, b'r', _) => Token::Return,
        (6, b's', b'e') => Token::Select,
        (6, b's', b't') => Token::Struct,
        (6, b's', _) => Token::Switch,
        (7, b'd', _) => Token::Default,
        (7, b'p', _) => Token::Package,
        (8, b'c', _) => Token::Continue,
        (9, b'i', _) => Token::Interface,
        (11, b'f', _) => Token::Fallthrough,
        _ => return None,
    };
    Some(keyword)
}

/// Whether `name` starts with an upper case letter, which exports a Go name.
#[must_use]
pub fn is_exported(name: &str) -> bool {
    name.chars().next().is_some_and(gounicode::is_upper)
}

/// Whether `name` is a Go keyword, such as `func` or `return`.
#[must_use]
pub fn is_keyword(name: &str) -> bool {
    lookup(name.as_bytes()) != Token::Ident
}

/// Whether `name` is a Go identifier: a non-empty string of letters, digits
/// and underscores that does not start with a digit and is not a keyword.
#[must_use]
pub fn is_identifier(name: &str) -> bool {
    let well_formed = name.chars().enumerate().all(|(index, ch)| {
        gounicode::is_letter(ch) || ch == '_' || (index > 0 && gounicode::is_digit(ch))
    });
    !name.is_empty() && well_formed && !is_keyword(name)
}

#[cfg(test)]
mod tests {
    use super::{
        HIGHEST_PRECEDENCE, LOWEST_PRECEDENCE, Token, UNARY_PRECEDENCE, is_exported, is_identifier,
        is_keyword, lookup,
    };

    /// The cases of upstream's `TestIsIdentifier`.
    const IDENTIFIERS: [(&str, bool); 9] = [
        ("", false),
        (" ", false),
        ("foo ", false),
        ("123", false),
        ("func", false),
        ("foo", true),
        ("_bar123", true),
        ("Func", true),
        ("fóö", true),
    ];

    /// Every keyword, in `go/token` order.
    const KEYWORDS: &str = "break case chan const continue default defer else fallthrough for \
                            func go goto if import interface map package range return select \
                            struct switch type var";

    #[test]
    fn identifiers_are_recognised_as_upstream_does() {
        for (name, want) in IDENTIFIERS {
            assert_eq!(is_identifier(name), want, "is_identifier({name})");
        }
    }

    #[test]
    fn every_keyword_is_found_under_its_own_spelling() {
        let mut previous = Token::Colon;
        for keyword in KEYWORDS.split(' ') {
            let token = lookup(keyword.as_bytes());
            assert_eq!(token.as_str(), keyword, "lookup({keyword})");
            assert!(token.is_keyword() && is_keyword(keyword), "{keyword}");
            assert!(!token.is_literal() && !token.is_operator(), "{keyword}");
            assert!(previous < token, "{keyword} is out of go/token order");
            previous = token;
        }
        assert_eq!(previous, Token::Var, "the last keyword");
    }

    #[test]
    fn near_misses_of_keywords_are_identifiers() {
        let names = [
            "",
            "g",
            "f",
            "gO",
            "Go",
            "goo",
            "fob",
            "cash",
            "chap",
            "elsa",
            "typo",
            "brea",
            "breaks",
            "consT",
            "selecT",
            "strucT",
            "switcH",
            "scream",
            "defaulT",
            "packagE",
            "continuE",
            "interfacE",
            "fallthrougH",
            "fallthroughs",
            "主",
        ];
        for name in names {
            assert_eq!(lookup(name.as_bytes()), Token::Ident, "lookup({name})");
            assert!(!is_keyword(name), "is_keyword({name})");
        }
    }

    #[test]
    fn precedence_follows_the_go_specification() {
        let cases = [
            (Token::Lor, 1),
            (Token::Land, 2),
            (Token::Eql, 3),
            (Token::Neq, 3),
            (Token::Lss, 3),
            (Token::Leq, 3),
            (Token::Gtr, 3),
            (Token::Geq, 3),
            (Token::Add, 4),
            (Token::Sub, 4),
            (Token::Or, 4),
            (Token::Xor, 4),
            (Token::Mul, 5),
            (Token::Quo, 5),
            (Token::Rem, 5),
            (Token::Shl, 5),
            (Token::Shr, 5),
            (Token::And, 5),
            (Token::AndNot, 5),
            (Token::Assign, LOWEST_PRECEDENCE),
            (Token::Not, LOWEST_PRECEDENCE),
            (Token::Ident, LOWEST_PRECEDENCE),
            (Token::Arrow, LOWEST_PRECEDENCE),
            (Token::Tilde, LOWEST_PRECEDENCE),
        ];
        for (token, want) in cases {
            assert_eq!(token.precedence(), want, "{}", token.as_str());
            assert!(token.precedence() < UNARY_PRECEDENCE, "{}", token.as_str());
        }
        assert_eq!((UNARY_PRECEDENCE, HIGHEST_PRECEDENCE), (6, 7), "go/token's");
    }

    #[test]
    fn exported_names_start_with_an_upper_case_letter() {
        let cases = [
            ("", false),
            ("foo", false),
            ("Foo", true),
            ("_Foo", false),
            ("1", false),
            ("Ärger", true),
            ("ärger", false),
            ("世界", false),
            ("\u{2160}", false),
        ];
        for (name, want) in cases {
            assert_eq!(is_exported(name), want, "is_exported({name})");
        }
    }
}
