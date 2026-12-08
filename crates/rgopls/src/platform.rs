//! Go's names for the system and the processor this program runs on.

/// Go's `GOOS` for the system Rust calls `os`.
#[must_use]
pub fn goos(os: &str) -> &str {
    if os == "macos" { "darwin" } else { os }
}

/// Go's `GOARCH` for the processor Rust calls `arch`. A processor that
/// Go names by its byte order too, such as `ppc64le`, keeps Rust's
/// name.
#[must_use]
pub fn goarch(arch: &str) -> &str {
    match arch {
        "x86" => "386",
        "x86_64" => "amd64",
        "aarch64" => "arm64",
        "loongarch64" => "loong64",
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::{goarch, goos};

    #[test]
    fn go_has_its_own_names_for_some() {
        assert_eq!(
            ["macos", "linux", "windows"].map(goos),
            ["darwin", "linux", "windows"]
        );
        let named = [
            "x86",
            "x86_64",
            "aarch64",
            "loongarch64",
            "riscv64",
            "s390x",
        ]
        .map(goarch);
        assert_eq!(
            named,
            ["386", "amd64", "arm64", "loong64", "riscv64", "s390x"]
        );
    }
}
