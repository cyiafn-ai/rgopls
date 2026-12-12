//! What no record shows of type switches: the package of the variable
//! that a clause declares.

use gosyntax::ast::{Node, Stmt, StmtId, Tree, children};

use super::deep::checked_tree;

/// The clauses of the switches of `tree`, in the order of the source.
fn clauses(tree: &Tree) -> Vec<StmtId> {
    let (mut todo, mut found, mut inner) = (vec![Node::File], Vec::new(), Vec::new());
    while let Some(node) = todo.pop() {
        if let Node::Stmt(stmt) = node
            && let Stmt::Case(_) = stmt.kind()
        {
            found.push(stmt);
        }
        inner.clear();
        children(tree, node, &mut inner);
        todo.extend(inner.iter().rev());
    }
    found
}

#[test]
fn the_variable_of_a_clause_belongs_to_the_package() {
    let src = "package p\n\nfunc f(x any) {\n\tswitch v := x.(type) {\n\tcase int:\n\t\t_ = v\n\tdefault:\n\t}\n}\n";
    let owners = checked_tree(src, |store, checked, tree| {
        let info = checked.files.first()?;
        let owner = |&clause: &StmtId| {
            let var = store.objects.get(info.clause_var(clause)?)?;
            Some((
                store.names.get(var.name).to_owned(),
                var.pkg == Some(checked.pkg),
            ))
        };
        Some(clauses(tree).iter().map(owner).collect::<Vec<_>>())
    });
    assert_eq!(owners, Ok(Some(vec![Some(("v".to_owned(), true)); 2])));
}
