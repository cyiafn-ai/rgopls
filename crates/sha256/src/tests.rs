//! The digests of the standard's examples and of Go's `crypto/sha256`.

use super::{Sha256, digest};

/// What Go answered: an input and its digest on each line, in
/// hexadecimal. `tools/gofixtures` wrote it.
const RECORDED: &str = include_str!("testdata/digests.tsv");

/// A line of the recorded file.
struct Recorded {
    /// The input.
    input: Vec<u8>,
    /// Go's digest of it in hexadecimal.
    wanted: &'static str,
}

/// The recorded inputs with their digests.
fn recorded() -> Vec<Recorded> {
    let lines = RECORDED.lines().map(|line| {
        let (input, wanted) = line.split_once('\t').unwrap();
        let input = hexcode::decode(input).unwrap();
        Recorded { input, wanted }
    });
    lines.collect()
}

#[test]
fn the_examples_of_the_standard_have_their_digests() {
    let rows = [
        (
            "",
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
        ),
        (
            "abc",
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
        ),
        (
            "abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq",
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1",
        ),
    ];
    for (input, wanted) in rows {
        assert_eq!(
            hexcode::encode(&digest(input.as_bytes())),
            wanted,
            "{input}"
        );
    }
    let million = vec![b'a'; 1_000_000];
    assert_eq!(
        hexcode::encode(&digest(&million)),
        "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0"
    );
}

#[test]
fn digests_agree_with_go_for_every_length() {
    let recorded = recorded();
    assert_eq!(recorded.len(), 267);
    for Recorded { input, wanted } in recorded {
        assert_eq!(
            hexcode::encode(&digest(&input)),
            wanted,
            "{} bytes",
            input.len()
        );
    }
}

#[test]
fn input_in_pieces_has_the_digest_of_the_whole() {
    // The sizes cross the end of a block in every way: short of it, on
    // it, past it, and several blocks at once.
    let sizes = [1, 62, 1, 1, 63, 64, 65, 130, 0, 7];
    for Recorded { input, wanted } in recorded() {
        let mut hash = Sha256::default();
        let mut rest = input.as_slice();
        for size in sizes.iter().cycle() {
            let (piece, after) = rest.split_at(rest.len().min(*size));
            hash.update(piece);
            rest = after;
            if rest.is_empty() {
                break;
            }
        }
        assert_eq!(
            hexcode::encode(&hash.finish()),
            wanted,
            "{} bytes",
            input.len()
        );
    }
}

#[test]
fn a_copy_of_a_hash_goes_its_own_way() {
    let mut first = Sha256::new();
    first.update(b"ab");
    let mut second = first;
    first.update(b"c");
    second.update(b"d");
    assert_eq!(first.finish(), digest(b"abc"));
    assert_eq!(second.finish(), digest(b"abd"));
}
