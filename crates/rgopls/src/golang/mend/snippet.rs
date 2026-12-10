//! A statement or an expression parsed on its own and put into the tree
//! of a file: gopls's `parseStmt` and `parseExpr`.

use gosyntax::ast::{Decl, ExprId, Ident, Pos, Stmt, StmtId, Tree, graft};
use gosyntax::parser::{Mode, parse_file};

use super::text::Text;

/// What a statement is wrapped in to be parsed as a file.
const HEAD: &[u8] = b"package fake;func _(){";

/// The first statement of `src` put into `tree` so that it starts at
/// `pos`, as gopls's `parseStmt` does: parsed as the body of a function in
/// a file of its own, without Go's `AllErrors`, and moved to `pos` kept
/// far enough from the end of `text` for all of `src` to fit.
pub fn stmt(tree: &mut Tree, text: Text<'_>, pos: Pos, src: &[u8]) -> Option<StmtId> {
    let file = [HEAD, src, b"}"].concat();
    let fake = parse_file(&file, Mode::NONE);
    let decls = fake.tree.list(fake.tree.file().decls);
    let Decl::Func(func) = decls.first()?.kind() else {
        return None;
    };
    let body = fake.tree.get(func).body?;
    let first = *fake.tree.list(fake.tree.get(body).list).first()?;
    let len = i64::try_from(src.len()).unwrap_or(i64::MAX);
    let end = text.end();
    let pos = Text::number(pos).max(1).min((end - len).max(1));
    let offset = pos - Text::number(fake.tree.pos(first));
    let idents = tree.all::<Ident>().len();
    let grafted = graft(tree, &fake.tree, first, |at| {
        Text::pos((Text::number(at) + offset).clamp(1, end))
    })?;
    underscores(tree, &fake.tree, &file, idents);
    Some(grafted)
}

/// The expression of the first statement of `src`, put into `tree` as
/// [`stmt`] puts it: gopls's `parseExpr`.
pub fn expr(tree: &mut Tree, text: Text<'_>, pos: Pos, src: &[u8]) -> Option<ExprId> {
    let Stmt::Expr(stmt) = stmt(tree, text, pos, src)?.kind() else {
        return None;
    };
    Some(tree.get(stmt).x)
}

/// Makes each name `_` of the grafted nodes, which start at the
/// identifier `first` of `tree`, the made-up `_` of the parser: its text
/// was added by gopls, so the file may have another byte where it is, and
/// Go's `Ident` still has the name `_`.
fn underscores(tree: &mut Tree, fake: &Tree, file: &[u8], first: usize) {
    let grafted = tree.ids::<Ident>().skip(first);
    for (id, from) in grafted.zip(fake.ids::<Ident>()) {
        if fake.get(from).name(file) == b"_" {
            let ident = Ident {
                len: 0,
                ..tree.get(id)
            };
            tree.set(id, ident);
        }
    }
}
