//! Deterministic and cryptographically secure RNG abstractions.
//!
//! All randomness in the game engine flows through [`GameRng`]:
//! - [`OsCsprng`] provides OS-backed cryptographic randomness for authoritative servers.
//! - [`SeededRng`] provides a deterministic, cross-platform ChaCha20 stream for tests, replays,
//!   and fixed-seed tutorials.

use thiserror::Error;

/// Errors raised when an OS cryptographic random source cannot supply entropy.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum RngError {
    /// Underlying OS entropy source failed.
    #[error("OS CSPRNG failure: {0}")]
    OsEntropyUnavailable(String),
}

/// Trait abstracting randomness across authoritative servers, tests, and tutorials.
///
/// All provided helper methods (`gen_range_u32`, `gen_range_u64`, `shuffle`) use fixed-width
/// integer arithmetic so identical seeds produce identical sequences across 32-bit (`armeabi-v7a`)
/// and 64-bit (`x86_64`, `aarch64`) targets.
pub trait GameRng {
    /// Returns the next uniformly distributed `u64`.
    fn next_u64(&mut self) -> u64;

    /// Returns the next uniformly distributed `u32`.
    fn next_u32(&mut self) -> u32 {
        (self.next_u64() >> 32) as u32
    }

    /// Fills `dest` with random bytes.
    fn fill_bytes(&mut self, dest: &mut [u8]) {
        let (chunks, remainder) = dest.as_chunks_mut::<8>();
        for chunk in chunks {
            *chunk = self.next_u64().to_le_bytes();
        }
        if !remainder.is_empty() {
            let bytes = self.next_u64().to_le_bytes();
            remainder.copy_from_slice(&bytes[..remainder.len()]);
        }
    }

    /// Returns an unbiased uniform integer in `0..upper`.
    ///
    /// # Panics
    ///
    /// Panics if `upper == 0`.
    fn gen_range_u32(&mut self, upper: u32) -> u32 {
        assert!(upper > 0, "upper bound must be greater than 0");
        if upper == 1 {
            return 0;
        }
        let threshold = upper.wrapping_neg() % upper;
        loop {
            let value = self.next_u32();
            if value >= threshold {
                return value % upper;
            }
        }
    }

    /// Returns an unbiased uniform integer in `0..upper`.
    ///
    /// # Panics
    ///
    /// Panics if `upper == 0`.
    fn gen_range_u64(&mut self, upper: u64) -> u64 {
        assert!(upper > 0, "upper bound must be greater than 0");
        if upper == 1 {
            return 0;
        }
        let threshold = upper.wrapping_neg() % upper;
        loop {
            let value = self.next_u64();
            if value >= threshold {
                return value % upper;
            }
        }
    }

    /// Shuffles `slice` in place using an unbiased, platform-independent Fisher-Yates shuffle.
    fn shuffle<T>(&mut self, slice: &mut [T]) {
        if slice.len() <= 1 {
            return;
        }
        for i in (1..slice.len()).rev() {
            let upper = (i as u64) + 1;
            let j = if let Ok(upper32) = u32::try_from(upper) {
                self.gen_range_u32(upper32) as usize
            } else {
                self.gen_range_u64(upper) as usize
            };
            slice.swap(i, j);
        }
    }
}

/// Deterministic, cross-platform RNG backed by RFC 8439 ChaCha20.
///
/// Guarantees bit-for-bit identical output for the same seed across all target architectures,
/// suitable for deterministic unit tests, replays, and tutorial scenarios.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeededRng {
    key: [u32; 8],
    nonce: [u32; 3],
    counter: u32,
    buffer: [u8; 64],
    offset: usize,
}

impl SeededRng {
    const CONSTANTS: [u32; 4] = [0x6170_7865, 0x3320_646e, 0x7962_2d32, 0x6b20_6574];

    /// Creates a deterministic [`SeededRng`] from a 64-bit seed.
    ///
    /// Expands `seed` via SplitMix64 into a 256-bit ChaCha20 key with a zero nonce.
    pub fn from_u64(seed: u64) -> Self {
        let mut state = seed;
        let mut key_bytes = [0u8; 32];
        for chunk in key_bytes.as_chunks_mut::<8>().0 {
            state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
            let mut z = state;
            z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
            z ^= z >> 31;
            *chunk = z.to_le_bytes();
        }
        Self::from_seed_bytes(key_bytes)
    }

    /// Creates a deterministic [`SeededRng`] from 32 raw seed bytes (256-bit key, zero nonce).
    pub fn from_seed_bytes(seed: [u8; 32]) -> Self {
        Self::from_key_and_nonce(seed, [0u8; 12], 0)
    }

    /// Creates a [`SeededRng`] from an explicit RFC 8439 ChaCha20 key, nonce, and initial counter.
    pub fn from_key_and_nonce(key: [u8; 32], nonce: [u8; 12], initial_counter: u32) -> Self {
        let mut key_words = [0u32; 8];
        for (slot, chunk) in key_words.iter_mut().zip(key.as_chunks::<4>().0) {
            *slot = u32::from_le_bytes(*chunk);
        }
        let mut nonce_words = [0u32; 3];
        for (slot, chunk) in nonce_words.iter_mut().zip(nonce.as_chunks::<4>().0) {
            *slot = u32::from_le_bytes(*chunk);
        }
        Self {
            key: key_words,
            nonce: nonce_words,
            counter: initial_counter,
            buffer: [0u8; 64],
            offset: 64,
        }
    }

    fn refill(&mut self) {
        let initial = [
            Self::CONSTANTS[0],
            Self::CONSTANTS[1],
            Self::CONSTANTS[2],
            Self::CONSTANTS[3],
            self.key[0],
            self.key[1],
            self.key[2],
            self.key[3],
            self.key[4],
            self.key[5],
            self.key[6],
            self.key[7],
            self.counter,
            self.nonce[0],
            self.nonce[1],
            self.nonce[2],
        ];
        let mut working = initial;

        for _ in 0..10 {
            // Column rounds
            quarter_round(&mut working, 0, 4, 8, 12);
            quarter_round(&mut working, 1, 5, 9, 13);
            quarter_round(&mut working, 2, 6, 10, 14);
            quarter_round(&mut working, 3, 7, 11, 15);
            // Diagonal rounds
            quarter_round(&mut working, 0, 5, 10, 15);
            quarter_round(&mut working, 1, 6, 11, 12);
            quarter_round(&mut working, 2, 7, 8, 13);
            quarter_round(&mut working, 3, 4, 9, 14);
        }

        for (i, chunk) in self.buffer.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let word = working[i].wrapping_add(initial[i]);
            *chunk = word.to_le_bytes();
        }

        self.counter = self.counter.wrapping_add(1);
        self.offset = 0;
    }
}

#[inline]
fn quarter_round(state: &mut [u32; 16], a: usize, b: usize, c: usize, d: usize) {
    state[a] = state[a].wrapping_add(state[b]);
    state[d] ^= state[a];
    state[d] = state[d].rotate_left(16);

    state[c] = state[c].wrapping_add(state[d]);
    state[b] ^= state[c];
    state[b] = state[b].rotate_left(12);

    state[a] = state[a].wrapping_add(state[b]);
    state[d] ^= state[a];
    state[d] = state[d].rotate_left(8);

    state[c] = state[c].wrapping_add(state[d]);
    state[b] ^= state[c];
    state[b] = state[b].rotate_left(7);
}

impl GameRng for SeededRng {
    fn next_u64(&mut self) -> u64 {
        let mut bytes = [0u8; 8];
        self.fill_bytes(&mut bytes);
        u64::from_le_bytes(bytes)
    }

    fn next_u32(&mut self) -> u32 {
        let mut bytes = [0u8; 4];
        self.fill_bytes(&mut bytes);
        u32::from_le_bytes(bytes)
    }

    fn fill_bytes(&mut self, dest: &mut [u8]) {
        let mut written = 0;
        while written < dest.len() {
            if self.offset == self.buffer.len() {
                self.refill();
            }
            let available = self.buffer.len() - self.offset;
            let to_copy = available.min(dest.len() - written);
            dest[written..written + to_copy]
                .copy_from_slice(&self.buffer[self.offset..self.offset + to_copy]);
            self.offset += to_copy;
            written += to_copy;
        }
    }
}

/// Cryptographically secure RNG adapter backed by the operating system CSPRNG (`getrandom`).
///
/// Intended for authoritative server tile shuffling and dealing.
#[derive(Debug, Default, Clone, Copy)]
pub struct OsCsprng;

impl OsCsprng {
    /// Creates a new OS CSPRNG adapter.
    pub const fn new() -> Self {
        Self
    }

    /// Fallibly fills `dest` with cryptographically secure random bytes from the OS.
    pub fn try_fill_bytes(&mut self, dest: &mut [u8]) -> Result<(), RngError> {
        getrandom::fill(dest).map_err(|err| RngError::OsEntropyUnavailable(err.to_string()))
    }
}

impl GameRng for OsCsprng {
    fn next_u64(&mut self) -> u64 {
        let mut bytes = [0u8; 8];
        self.fill_bytes(&mut bytes);
        u64::from_le_bytes(bytes)
    }

    fn next_u32(&mut self) -> u32 {
        let mut bytes = [0u8; 4];
        self.fill_bytes(&mut bytes);
        u32::from_le_bytes(bytes)
    }

    fn fill_bytes(&mut self, dest: &mut [u8]) {
        self.try_fill_bytes(dest)
            .expect("OS CSPRNG entropy source failed")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chacha20_matches_rfc_8439_section_2_3_2_test_vector() {
        let key: [u8; 32] = core::array::from_fn(|i| i as u8);
        let nonce: [u8; 12] = [
            0x00, 0x00, 0x00, 0x09, 0x00, 0x00, 0x00, 0x4a, 0x00, 0x00, 0x00, 0x00,
        ];
        let mut rng = SeededRng::from_key_and_nonce(key, nonce, 1);

        let mut block = [0u8; 64];
        rng.fill_bytes(&mut block);

        let expected: [u8; 64] = [
            0x10, 0xf1, 0xe7, 0xe4, 0xd1, 0x3b, 0x59, 0x15, 0x50, 0x0f, 0xdd, 0x1f, 0xa3, 0x20,
            0x71, 0xc4, 0xc7, 0xd1, 0xf4, 0xc7, 0x33, 0xc0, 0x68, 0x03, 0x04, 0x22, 0xaa, 0x9a,
            0xc3, 0xd4, 0x6c, 0x4e, 0xd2, 0x82, 0x64, 0x46, 0x07, 0x9f, 0xaa, 0x09, 0x14, 0xc2,
            0xd7, 0x05, 0xd9, 0x8b, 0x02, 0xa2, 0xb5, 0x12, 0x9c, 0xd1, 0xde, 0x16, 0x4e, 0xb9,
            0xcb, 0xd0, 0x83, 0xe8, 0xa2, 0x50, 0x3c, 0x4e,
        ];
        assert_eq!(block, expected);
    }

    #[test]
    fn seeded_rng_is_deterministic_and_varies_by_seed() {
        let mut a = SeededRng::from_u64(42);
        let mut b = SeededRng::from_u64(42);
        let mut c = SeededRng::from_u64(43);

        let seq_a: Vec<u64> = (0..16).map(|_| a.next_u64()).collect();
        let seq_b: Vec<u64> = (0..16).map(|_| b.next_u64()).collect();
        let seq_c: Vec<u64> = (0..16).map(|_| c.next_u64()).collect();

        assert_eq!(seq_a, seq_b);
        assert_ne!(seq_a, seq_c);
    }

    #[test]
    fn shuffle_preserves_elements_and_is_deterministic() {
        let mut a: Vec<u32> = (0..106).collect();
        let mut b = a.clone();

        SeededRng::from_u64(1337).shuffle(&mut a);
        SeededRng::from_u64(1337).shuffle(&mut b);

        assert_eq!(a, b);
        assert_ne!(a, (0..106).collect::<Vec<u32>>());

        let mut sorted = a.clone();
        sorted.sort_unstable();
        assert_eq!(sorted, (0..106).collect::<Vec<u32>>());
    }

    #[test]
    fn os_csprng_produces_random_bytes() {
        let mut rng = OsCsprng::new();
        let mut first = [0u8; 32];
        let mut second = [0u8; 32];
        rng.try_fill_bytes(&mut first).unwrap();
        rng.try_fill_bytes(&mut second).unwrap();
        assert_ne!(first, second);
    }
}
