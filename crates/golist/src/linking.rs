//! What the linker adds to a program: Go's `LinkerDeps`.

use gobuild::Context;

/// Why a program for the build can only be linked by the system linker,
/// or nothing: Go's `externalLinkingReason` for a build with no flags.
fn external_linking_reason(context: &Context) -> Option<String> {
    let (goos, goarch) = (&*context.goos, &*context.goarch);
    match (goos, goarch) {
        ("android", arch) if arch != "arm64" => Some(format!("{goos}/{goarch}")),
        ("ios", "arm64") => Some("ios/arm64".into()),
        // Of the systems whose programs are position-independent unless
        // asked otherwise (android, ios, windows, darwin), this is the
        // one where Go's own linker cannot link such a program.
        ("ios", _) => Some("default PIE binary".into()),
        _ => None,
    }
}

/// The packages every program of the build needs besides its imports, or
/// Go's error where the build cannot link one.
pub fn linker_deps(context: &Context) -> Result<Vec<&'static str>, String> {
    let mut deps = vec!["runtime"];
    if let Some(reason) = external_linking_reason(context) {
        if !context.cgo_enabled {
            return Err(format!(
                "{reason} requires external (cgo) linking, but cgo is not enabled"
            ));
        }
        deps.push("runtime/cgo");
    }
    if *context.goarch == *"arm" {
        deps.push("math");
    }
    Ok(deps)
}
