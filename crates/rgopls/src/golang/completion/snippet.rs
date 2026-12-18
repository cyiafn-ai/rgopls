//! The text of a snippet with tab stops: gopls's `snippet.Builder`, and
//! the snippet of a call of a function: gopls's `functionCallSnippet`.

use gosyntax::ast::{Expr, Node};

use super::{Completer, Switches};

/// A snippet being written: gopls's `snippet.Builder`.
#[derive(Clone, Debug, Default)]
pub struct Builder {
    /// The number of the last tab stop.
    stop: u32,
    /// The snippet so far.
    text: String,
}

impl Builder {
    /// Appends `text` with the characters a snippet treats as its own
    /// escaped.
    pub fn text(&mut self, text: &str) {
        escape(&mut self.text, text);
    }

    /// Puts `text`, escaped, before the snippet so far.
    pub fn prepend(&mut self, text: &str) {
        let mut out = String::with_capacity(text.len() + self.text.len());
        escape(&mut out, text);
        out.push_str(&self.text);
        self.text = out;
    }

    /// Appends a placeholder holding the escaped `inside`, which may be
    /// empty.
    pub fn placeholder(&mut self, inside: &str) {
        self.stop += 1;
        self.text.push_str("${");
        self.text.push_str(&self.stop.to_string());
        self.text.push(':');
        escape(&mut self.text, inside);
        self.text.push('}');
    }

    /// The snippet.
    pub fn finish(self) -> String {
        self.text
    }
}

/// Appends `text` to `out` with `\`, `}` and `$` escaped by a
/// backslash.
fn escape(out: &mut String, text: &str) {
    for ch in text.chars() {
        if matches!(ch, '\\' | '}' | '$') {
            out.push('\\');
        }
        out.push(ch);
    }
}

/// Writes the call of a function with the parameters `params`:
/// gopls's `functionCallSnippet`.
pub(super) fn function_call_snippet(
    c: &Completer<'_>,
    name: &str,
    tparams: &[String],
    params: &[String],
    snip: &mut Builder,
) {
    if !c.opts.has(Switches::FUNCTION_CALLS) {
        snip.text(name);
        return;
    }
    if c.surrounding
        .as_ref()
        .is_some_and(|s| s.suffix().is_empty())
        && called_already(c)
    {
        return;
    }
    snip.text(name);
    let placeholders = c.opts.has(Switches::PLACEHOLDERS);
    if !tparams.is_empty() {
        snip.text("[");
        if placeholders {
            each_placeholder(snip, tparams);
        } else {
            snip.placeholder("");
        }
        snip.text("]");
    }
    snip.text("(");
    if placeholders {
        each_placeholder(snip, params);
    } else if !params.is_empty() {
        snip.placeholder("");
    }
    snip.text(")");
}

/// Writes a placeholder for each of `names`, apart by commas.
fn each_placeholder(snip: &mut Builder, names: &[String]) {
    for (i, name) in names.iter().enumerate() {
        if i > 0 {
            snip.text(", ");
        }
        snip.placeholder(name);
    }
}

/// Whether the name at the place is already called with
/// parentheses that are apart.
fn called_already(c: &Completer<'_>) -> bool {
    let tree = c.tree();
    let calls = |at: usize, fun: Node| {
        matches!(c.path.get(at), Some(&Node::Expr(x)) if matches!(x.kind(), Expr::Call(call)
            if Node::Expr(tree.get(call).fun) == fun && tree.get(call).lparen != tree.get(call).rparen))
    };
    match (c.path.first(), c.path.get(1)) {
        (Some(&first), Some(&second)) => {
            calls(1, first)
                || matches!(second, Node::Expr(x) if matches!(x.kind(), Expr::Selector(_)))
                    && calls(2, second)
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::Builder;

    #[test]
    fn escapes_and_numbers_stops() {
        let mut snip = Builder::default();
        snip.text("f(");
        snip.placeholder("a $}");
        snip.text(", ");
        snip.placeholder("");
        snip.text(")");
        snip.prepend("&\\");
        let want = concat!("&\\\\f($", "{1:a \\$\\}}, $", "{2:})");
        assert_eq!(snip.finish(), want);
    }
}
