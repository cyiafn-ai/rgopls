//! The SHA-256 hash of FIPS 180-4, as Go's `crypto/sha256` computes it.
//!
//! The `go` command names every file it trusts by this hash: a line of
//! `go.sum` is the hash of a module's files or of its `go.mod`.

/// The first 32 bits of the fractional parts of the cube roots of the
/// first 64 primes: one constant for each round.
const ROUNDS: [u32; 64] = [
    0x428a_2f98,
    0x7137_4491,
    0xb5c0_fbcf,
    0xe9b5_dba5,
    0x3956_c25b,
    0x59f1_11f1,
    0x923f_82a4,
    0xab1c_5ed5,
    0xd807_aa98,
    0x1283_5b01,
    0x2431_85be,
    0x550c_7dc3,
    0x72be_5d74,
    0x80de_b1fe,
    0x9bdc_06a7,
    0xc19b_f174,
    0xe49b_69c1,
    0xefbe_4786,
    0x0fc1_9dc6,
    0x240c_a1cc,
    0x2de9_2c6f,
    0x4a74_84aa,
    0x5cb0_a9dc,
    0x76f9_88da,
    0x983e_5152,
    0xa831_c66d,
    0xb003_27c8,
    0xbf59_7fc7,
    0xc6e0_0bf3,
    0xd5a7_9147,
    0x06ca_6351,
    0x1429_2967,
    0x27b7_0a85,
    0x2e1b_2138,
    0x4d2c_6dfc,
    0x5338_0d13,
    0x650a_7354,
    0x766a_0abb,
    0x81c2_c92e,
    0x9272_2c85,
    0xa2bf_e8a1,
    0xa81a_664b,
    0xc24b_8b70,
    0xc76c_51a3,
    0xd192_e819,
    0xd699_0624,
    0xf40e_3585,
    0x106a_a070,
    0x19a4_c116,
    0x1e37_6c08,
    0x2748_774c,
    0x34b0_bcb5,
    0x391c_0cb3,
    0x4ed8_aa4a,
    0x5b9c_ca4f,
    0x682e_6ff3,
    0x748f_82ee,
    0x78a5_636f,
    0x84c8_7814,
    0x8cc7_0208,
    0x90be_fffa,
    0xa450_6ceb,
    0xbef9_a3f7,
    0xc671_78f2,
];

/// The first 32 bits of the fractional parts of the square roots of the
/// first 8 primes: the state before any input.
const START: [u32; 8] = [
    0x6a09_e667,
    0xbb67_ae85,
    0x3c6e_f372,
    0xa54f_f53a,
    0x510e_527f,
    0x9b05_688c,
    0x1f83_d9ab,
    0x5be0_cd19,
];

/// The bytes that end the input: one set bit, then zeros.
const PADDING: [u8; 64] = {
    let mut padding = [0; 64];
    padding[0] = 0x80;
    padding
};

/// The size of a block in bytes.
const BLOCK: usize = 64;

/// A hash in the making: input comes in pieces, the digest at the end.
#[derive(Clone, Copy, Debug)]
pub struct Sha256 {
    /// The hash of the whole blocks so far.
    state: [u32; 8],
    /// The input after the last whole block.
    block: [u8; BLOCK],
    /// How many bytes of `block` are input.
    filled: usize,
    /// The length of the input so far in bytes, modulo 2^64 as in Go.
    length: u64,
}

impl Default for Sha256 {
    fn default() -> Self {
        Self::new()
    }
}

impl Sha256 {
    /// The hash of no input yet.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            state: START,
            block: [0; BLOCK],
            filled: 0,
            length: 0,
        }
    }

    /// Adds `data` to the input.
    pub fn update(&mut self, data: &[u8]) {
        let added = u64::try_from(data.len()).unwrap_or(u64::MAX);
        self.length = self.length.wrapping_add(added);
        let taken = self.fill(data);
        if self.filled < BLOCK {
            return;
        }
        compress(&mut self.state, &self.block);
        self.filled = 0;
        let (blocks, rest) = data.get(taken..).unwrap_or_default().as_chunks::<BLOCK>();
        for block in blocks {
            compress(&mut self.state, block);
        }
        self.fill(rest);
    }

    /// Copies what fits of `data` behind the input in `block` and says
    /// how many bytes that was.
    fn fill(&mut self, data: &[u8]) -> usize {
        let free = self.block.iter_mut().skip(self.filled);
        let taken = free.zip(data).map(|(slot, byte)| *slot = *byte).count();
        self.filled += taken;
        taken
    }

    /// The digest of the input.
    #[must_use]
    pub fn finish(mut self) -> [u8; 32] {
        let bits = self.length.wrapping_mul(8);
        // The padding ends eight bytes before the end of a block, where
        // the length goes.
        let zeros = (BLOCK + 55 - self.filled) % BLOCK;
        self.update(PADDING.get(..=zeros).unwrap_or_default());
        self.update(&bits.to_be_bytes());
        let mut digest = [0; 32];
        let bytes = self.state.iter().flat_map(|word| word.to_be_bytes());
        for (slot, byte) in digest.iter_mut().zip(bytes) {
            *slot = byte;
        }
        digest
    }
}

/// The digest of `data`.
#[must_use]
pub fn digest(data: &[u8]) -> [u8; 32] {
    let mut hash = Sha256::new();
    hash.update(data);
    hash.finish()
}

/// Mixes one block into `state`.
fn compress(state: &mut [u32; 8], block: &[u8; BLOCK]) {
    let mut schedule = [0; 64];
    let (quads, _) = block.as_chunks::<4>();
    for (word, quad) in schedule.iter_mut().zip(quads) {
        *word = u32::from_be_bytes(*quad);
    }
    for at in 16..schedule.len() {
        let back = |by: usize| schedule.get(at - by).copied().unwrap_or_default();
        let (early, late) = (back(15), back(2));
        let small0 = early.rotate_right(7) ^ early.rotate_right(18) ^ (early >> 3);
        let small1 = late.rotate_right(17) ^ late.rotate_right(19) ^ (late >> 10);
        let next = back(16)
            .wrapping_add(small0)
            .wrapping_add(back(7))
            .wrapping_add(small1);
        if let Some(word) = schedule.get_mut(at) {
            *word = next;
        }
    }
    let mut vars = *state;
    for (word, constant) in schedule.iter().zip(ROUNDS) {
        vars = round(vars, word.wrapping_add(constant));
    }
    for (slot, var) in state.iter_mut().zip(vars) {
        *slot = slot.wrapping_add(var);
    }
}

/// One round: the eight working variables after `input`, which is a
/// word of the schedule plus the constant of the round.
const fn round(vars: [u32; 8], input: u32) -> [u32; 8] {
    let [first, second, third, fourth, fifth, sixth, seventh, eighth] = vars;
    let sum1 = fifth.rotate_right(6) ^ fifth.rotate_right(11) ^ fifth.rotate_right(25);
    let choice = (fifth & sixth) ^ (!fifth & seventh);
    let left = eighth
        .wrapping_add(sum1)
        .wrapping_add(choice)
        .wrapping_add(input);
    let sum0 = first.rotate_right(2) ^ first.rotate_right(13) ^ first.rotate_right(22);
    let majority = (first & second) ^ (first & third) ^ (second & third);
    let right = sum0.wrapping_add(majority);
    [
        left.wrapping_add(right),
        first,
        second,
        third,
        fourth.wrapping_add(left),
        fifth,
        sixth,
        seventh,
    ]
}

#[cfg(test)]
mod tests;
