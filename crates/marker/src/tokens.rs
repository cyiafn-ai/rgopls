//! The marker `token`, and what upstream's editor makes of the numbers
//! a server sends for semantic tokens.

use gosyntax::literal::quote;
use json::Value;
use protocol::{Mapper, Position};

use crate::args::Args;
use crate::locate;
use crate::outcome::Halt;
use crate::run::{Mark, Run};
use crate::wire;

/// A semantic token: its type, and its modifiers with a space between.
struct Token {
    kind: String,
    modifiers: String,
}

/// The names a server gave its token types or its token modifiers when
/// it was initialized.
fn legend<'r>(run: &'r Run<'_>, key: &str) -> Vec<&'r str> {
    let provider = run
        .editor
        .server_capabilities()
        .get("semanticTokensProvider");
    let names = provider
        .and_then(|provider| provider.get("legend")?.get(key)?.as_array())
        .unwrap_or_default();
    names.iter().filter_map(Value::as_str).collect()
}

/// The tokens that `data` stands for in the file `content`: five numbers
/// a token, the first two of which say how far it is from the one
/// before. Upstream's `interpretTokens`, without the text of a token,
/// which no marker reads.
fn interpret(run: &Run<'_>, content: &[u8], data: &[Value<'_>]) -> Result<Vec<Token>, String> {
    let (kinds, modifiers) = (legend(run, "tokenTypes"), legend(run, "tokenModifiers"));
    let numbers = data.iter().map(Value::as_i64);
    let numbers: Option<Vec<u32>> = numbers.map(|number| u32::try_from(number?).ok()).collect();
    let numbers = numbers.ok_or("a semantic token holds what is no number of 32 bits")?;
    let (groups, rest) = numbers.as_chunks::<5>();
    if !rest.is_empty() {
        // Upstream panics.
        return Err("the numbers of the semantic tokens are no groups of five".to_owned());
    }
    let mapper = Mapper::new(content);
    let mut at = Position::default();
    let mut tokens = Vec::with_capacity(groups.len());
    for &[lines, characters, _, kind, bits] in groups {
        at.character = if lines == 0 {
            at.character + characters
        } else {
            characters
        };
        at.line += lines;
        mapper
            .position_offset(at)
            .map_err(|error| format!("invalid line/char in semantic token: {error}"))?;
        let name = usize::try_from(kind).ok().and_then(|kind| kinds.get(kind));
        let Some(name) = name else {
            return Err(format!(
                "tokenType index {kind} is out of bounds for SemanticTokensLegend.TokenTypes with length {}",
                kinds.len()
            ));
        };
        // A modifier is a bit of a number of 32 bits.
        let set = modifiers
            .iter()
            .zip(0..32)
            .filter(|(_, bit)| bits >> bit & 1 == 1);
        let set: Vec<&str> = set.map(|(modifier, _)| *modifier).collect();
        tokens.push(Token {
            kind: (*name).to_owned(),
            modifiers: set.join(" "),
        });
    }
    Ok(tokens)
}

/// `@token(location, type, modifiers)` checks the one semantic token of
/// a place.
pub fn token<'t>(run: &mut Run<'t>, mark: &Mark<'t>, args: &mut Args<'t>) -> Result<(), Halt> {
    let location = args.location(run, mark)?;
    let kind = args.text(run)?;
    let modifiers = args.text(run)?;
    args.end()?;
    let params = Value::from([
        ("textDocument", wire::document(&location.uri)),
        ("range", wire::range(location.range)),
    ]);
    let answer = run.call("textDocument/semanticTokens/range", &params)?;
    let answer = answer.map_err(Halt::Fatal)?;
    if answer.is_null() {
        // Upstream panics.
        return Err(Halt::Fatal("the server gave no semantic tokens".to_owned()));
    }
    let data = answer.get("data").and_then(Value::as_array);
    let name = locate::rel_path(run, &location.uri);
    let content = run.editor.buffer(&name).unwrap_or_default();
    let tokens = interpret(run, content, data.unwrap_or_default());
    let tokens = tokens.map_err(Halt::Fatal)?;
    let [token] = tokens.as_slice() else {
        let count = tokens.len();
        return Err(Halt::Error(format!("got {count} tokens, want 1")));
    };
    for (what, got, want) in [
        ("type", &token.kind, kind),
        ("mod", &token.modifiers, modifiers),
    ] {
        if got != want {
            let (got, want) = (quote(got), quote(want));
            run.error(mark, &format!("token {what} = {got}, want {want}"));
        }
    }
    Ok(())
}
