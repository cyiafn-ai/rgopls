//! What Go's `load` decides from a package alone, with no other package
//! in sight: the imports it adds, and the names it refuses.

use std::collections::HashMap;

use gobuild::{Context, List};
use gosyntax::literal::quote;

use super::modpath::{is_safe_arg, to_fold};
use super::package::{Loading, Package};
use super::paths::base;

/// Go's message for a directory without Go files for the build.
pub fn no_go_text(package: &Package) -> String {
    let has = |list| package.listed(list).next().is_some();
    let what = if has(List::IgnoredGo) {
        "build constraints exclude all Go files in "
    } else if has(List::TestGo) || has(List::XTestGo) {
        "no non-test Go files in "
    } else {
        "no Go files in "
    };
    format!("{what}{}", package.dir)
}

/// Go's error for a command that moved long ago.
pub fn moved_command(package: &Package) -> Option<String> {
    let path = &*package.import_path;
    let is_moved = *package.name == *"main" && path.starts_with("code.google.com/p/go.tools/cmd/");
    is_moved.then(|| {
        let moved = path.replacen("code.google.com/p/go.", "golang.org/x/", 1);
        format!("the {path} command has moved; use {moved} instead.")
    })
}

/// The package that the compiler rewrites the uses of `simd` to.
pub const SIMD_BRIDGE: &str = "simd/internal/bridge";

/// Go's `hasSimd`: whether the compiler rewrites what a package with
/// the imports `written` does with `simd`. Such a package imports the
/// bridge too, and may, although the bridge is internal.
pub fn has_simd(context: &Context, written: &[Box<str>]) -> bool {
    matches!(&*context.goarch, "wasm" | "amd64" | "arm64")
        && written.iter().any(|import| **import == *"simd")
}

/// The imports that the compiler needs of `package` whatever its files
/// import: what `cgo` and SWIG make use of.
pub fn compiled_imports(context: &Context, loading: &Loading) -> Vec<&'static str> {
    let package = &loading.public;
    let path = &*package.import_path;
    let mut compiled: Vec<&str> = Vec::new();
    if has_simd(context, &loading.raw_imports) {
        compiled.push(SIMD_BRIDGE);
    }
    let standard = loading.standard;
    if package.uses_cgo() {
        compiled.push("unsafe");
        if !standard || path != "runtime/cgo" {
            compiled.push("runtime/cgo");
        }
        let is_runtime = matches!(
            path,
            "runtime/cgo" | "runtime/race" | "runtime/msan" | "runtime/asan"
        );
        if !standard || !is_runtime {
            compiled.push("syscall");
        }
    }
    if package.uses_swig() {
        compiled.extend(["unsafe", "runtime/cgo", "syscall", "sync"]);
    }
    compiled
}

/// The lists whose files are given to a tool by name.
const INPUT_LISTS: [List; 15] = [
    List::Go,
    List::Cgo,
    List::IgnoredGo,
    List::IgnoredOther,
    List::C,
    List::Cxx,
    List::M,
    List::H,
    List::F,
    List::S,
    List::Swig,
    List::SwigCxx,
    List::Syso,
    List::TestGo,
    List::XTestGo,
];

/// The checks of `load` on the names of the files and of the directory.
/// It gives Go's error for the first that fails.
pub fn unsafe_name(package: &Package) -> Option<String> {
    let mut inputs: Vec<&str> = INPUT_LISTS
        .into_iter()
        .flat_map(|list| package.listed(list))
        .collect();
    let listed = inputs.len();
    for file in &package.embed_files {
        let is_listed =
            !file.contains('/') && inputs.iter().take(listed).any(|input| **input == **file);
        if !is_listed {
            inputs.push(file);
        }
    }
    let mut seen: HashMap<String, &str> = HashMap::new();
    for input in &inputs {
        if let Some(other) = seen.insert(to_fold(input), input) {
            let (first, second) = if *input > other {
                (other, *input)
            } else {
                (*input, other)
            };
            return Some(format!(
                "case-insensitive file name collision: {} and {}",
                quote(first),
                quote(second)
            ));
        }
    }
    let name = base(&package.import_path);
    let bad = |file: &&&str| !is_safe_arg(file) || file.starts_with("_cgo_");
    let bad_file = inputs.iter().find(bad);
    if bad_file.is_some() {
        bad_file.map(|file| format!("invalid input file name {}", quote(file)))
    } else if !is_safe_arg(name) {
        Some(format!("invalid input directory name {}", quote(name)))
    } else if package.dir.contains(['\r', '\n']) {
        Some(format!("invalid package directory {}", quote(&package.dir)))
    } else {
        None
    }
}

/// Without cgo the C files of a package are not listed.
pub fn drop_c_files(package: &mut Package) {
    let is_c = |list| {
        matches!(
            list,
            List::C | List::Cxx | List::M | List::Swig | List::SwigCxx
        )
    };
    package.files.retain(|file| !is_c(file.list));
}

/// Go's error for C files in a package that has no file for `cgo` or
/// SWIG to read.
pub fn stray_c_files(package: &Package) -> Option<String> {
    if package.uses_cgo() || package.uses_swig() {
        return None;
    }
    [
        (List::C, "C"),
        (List::Cxx, "C++"),
        (List::M, "Objective-C"),
        (List::F, "Fortran"),
    ]
    .into_iter()
    .find_map(|(list, language)| {
        let names: Vec<&str> = package.listed(list).collect();
        (!names.is_empty()).then(|| {
            format!(
                "{language} source files not allowed when not using cgo or SWIG: {}",
                names.join(" ")
            )
        })
    })
}
