use crate::{Error, Secret};
use std::sync::LazyLock;
use zeroize::Zeroizing;

const WORDS: &str = include_str!("../assets/eff-short-wordlist-2-0.txt");
const SYMBOLS: &[u8] = b"!\"#$%&'()*+,-./:;<=>?@[\\]^_`{|}~";
const SEPARATORS: &[u8] = SYMBOLS;
const ALPHANUMERIC: &[u8] = b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";
pub const MIN_MEMORABLE_WORDS: usize = 2;
pub const MAX_MEMORABLE_WORDS: usize = 4;
const MIN_WORD_LENGTH: usize = 2;
const MAX_MEMORABLE_LENGTH: usize = 25;
static WORD_LIST: LazyLock<Vec<&str>> = LazyLock::new(|| WORDS.lines().collect());
static WORD_LENGTH_COUNTS: LazyLock<[usize; MAX_MEMORABLE_LENGTH + 1]> = LazyLock::new(|| {
    let mut counts = [0; MAX_MEMORABLE_LENGTH + 1];
    for word in WORD_LIST.iter() {
        if let Some(count) = counts.get_mut(word.len()) {
            *count += 1;
        }
    }
    counts
});
static MEMORABLE_ENTROPY: LazyLock<[[[f64; 2]; 2]; MAX_MEMORABLE_WORDS - MIN_MEMORABLE_WORDS + 1]> =
    LazyLock::new(|| {
        std::array::from_fn(|word_index| {
            std::array::from_fn(|add_digits| {
                std::array::from_fn(|add_separators| {
                    memorable_word_entropy(
                        GeneratorOptions {
                            words: word_index + MIN_MEMORABLE_WORDS,
                            add_digits: add_digits != 0,
                            add_separators: add_separators != 0,
                        },
                        &WORD_LENGTH_COUNTS,
                    )
                })
            })
        })
    });

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GeneratorOptions {
    pub words: usize,
    pub add_digits: bool,
    pub add_separators: bool,
}

impl GeneratorOptions {
    pub fn entropy_bits(self) -> f64 {
        if !(MIN_MEMORABLE_WORDS..=MAX_MEMORABLE_WORDS).contains(&self.words) {
            return 0.0;
        }
        MEMORABLE_ENTROPY[self.words - MIN_MEMORABLE_WORDS][self.add_digits as usize]
            [self.add_separators as usize]
    }
}

fn memorable_word_entropy(
    options: GeneratorOptions,
    word_lengths: &[usize; MAX_MEMORABLE_LENGTH + 1],
) -> f64 {
    fn expected_word_entropy(
        options: GeneratorOptions,
        word_lengths: &[usize; MAX_MEMORABLE_LENGTH + 1],
        index: usize,
        password_len: usize,
        memo: &mut [[Option<f64>; MAX_MEMORABLE_LENGTH + 1]; MAX_MEMORABLE_WORDS + 1],
    ) -> f64 {
        if index == options.words {
            return 0.0;
        }
        if let Some(entropy) = memo[index][password_len] {
            return entropy;
        }

        let prefix_len = password_len + usize::from(index > 0 && options.add_separators);
        let remaining_words = options.words - index - 1;
        let adornments_per_word =
            usize::from(options.add_digits) + usize::from(options.add_separators);
        let required_suffix = remaining_words * (MIN_WORD_LENGTH + adornments_per_word)
            + usize::from(options.add_digits);
        let max_word_length = MAX_MEMORABLE_LENGTH
            .saturating_sub(prefix_len)
            .saturating_sub(required_suffix);
        let eligible_count = word_lengths.iter().take(max_word_length + 1).sum::<usize>();
        if eligible_count == 0 {
            return 0.0;
        }

        let mut entropy = (eligible_count as f64).log2();
        for (word_len, count) in word_lengths.iter().enumerate().take(max_word_length + 1) {
            if *count > 0 {
                let next_len = prefix_len + word_len + usize::from(options.add_digits);
                entropy += *count as f64 / eligible_count as f64
                    * expected_word_entropy(options, word_lengths, index + 1, next_len, memo);
            }
        }
        memo[index][password_len] = Some(entropy);
        entropy
    }

    let mut memo = [[None; MAX_MEMORABLE_LENGTH + 1]; MAX_MEMORABLE_WORDS + 1];
    let mut entropy = expected_word_entropy(options, word_lengths, 0, 0, &mut memo);
    if options.add_digits {
        entropy += options.words as f64 * 10_f64.log2();
    }
    if options.add_separators {
        entropy += options.words.saturating_sub(1) as f64 * (SEPARATORS.len() as f64).log2();
    }
    entropy
}

/// Generate a memorable phrase from uniformly selected EFF words and optional adornments.
pub fn generate_memorable_password(options: GeneratorOptions) -> Result<Secret, Error> {
    if !(MIN_MEMORABLE_WORDS..=MAX_MEMORABLE_WORDS).contains(&options.words) {
        return Err(Error::InvalidGenerationLength);
    }
    let words = &*WORD_LIST;
    if words.len() != 1296 {
        return Err(Error::InvalidWordList);
    }

    let mut password = Zeroizing::new(Vec::with_capacity(MAX_MEMORABLE_LENGTH));
    for index in 0..options.words {
        if index > 0 && options.add_separators {
            let separator = SEPARATORS[random_below(SEPARATORS.len())?];
            password.push(separator);
        }
        let remaining_words = options.words - index - 1;
        let adornments_per_word =
            (if options.add_digits { 1 } else { 0 }) + (if options.add_separators { 1 } else { 0 });
        let required_suffix = remaining_words * (MIN_WORD_LENGTH + adornments_per_word)
            + if options.add_digits { 1 } else { 0 };
        let max_word_length = MAX_MEMORABLE_LENGTH
            .saturating_sub(password.len())
            .saturating_sub(required_suffix);
        let eligible_words = words
            .iter()
            .filter(|word| word.len() <= max_word_length)
            .count();
        if eligible_words == 0 {
            return Err(Error::InvalidGenerationLength);
        }
        let selected = random_below(eligible_words)?;
        let word = words
            .iter()
            .filter(|word| word.len() <= max_word_length)
            .nth(selected)
            .ok_or(Error::InvalidWordList)?;
        password.extend_from_slice(word.as_bytes());
        if options.add_digits {
            password.push(b'0' + random_below(10)? as u8);
        }
    }
    Secret::from_bytes(password)
}

/// The effective pass settings, without generating or exposing a password.
pub struct PassDefaults {
    pub length: usize,
    alphabet: Vec<u8>,
}

impl PassDefaults {
    pub fn from_env() -> Result<Self, Error> {
        let length = std::env::var("PASSWORD_STORE_GENERATED_LENGTH")
            .ok()
            .map(|value| {
                value
                    .parse::<usize>()
                    .map_err(|_| Error::InvalidGenerationLength)
            })
            .transpose()?
            .unwrap_or(25);
        if !(1..=MAX_GENERATED_LENGTH).contains(&length) {
            return Err(Error::InvalidGenerationLength);
        }
        let pattern = std::env::var("PASSWORD_STORE_CHARACTER_SET").ok();
        let alphabet =
            parse_pass_character_set(pattern.as_deref().unwrap_or("[:punct:][:alnum:]"))?;
        Ok(Self { length, alphabet })
    }

    pub fn alphabet(&self) -> &[u8] {
        &self.alphabet
    }
}

/// Generate with pass's standard default length and character set.
pub fn generate_pass_default_password() -> Result<Secret, Error> {
    let PassDefaults { length, alphabet } = PassDefaults::from_env()?;
    let mut password = Zeroizing::new(Vec::with_capacity(length));
    for _ in 0..length {
        password.push(alphabet[random_below(alphabet.len())?]);
    }
    Secret::from_bytes(password)
}

const MAX_GENERATED_LENGTH: usize = 1024;

fn parse_pass_character_set(pattern: &str) -> Result<Vec<u8>, Error> {
    // pass delegates this value to `tr -dc`; support its common POSIX classes and literal ASCII
    // patterns, while rejecting ranges/negation instead of guessing at shell/tr semantics.
    let mut alphabet = Vec::new();
    let mut remaining = pattern;
    while !remaining.is_empty() {
        if let Some(class) = remaining.strip_prefix("[:alnum:]") {
            alphabet.extend_from_slice(ALPHANUMERIC);
            remaining = class;
        } else if let Some(class) = remaining.strip_prefix("[:alpha:]") {
            alphabet.extend_from_slice(&ALPHANUMERIC[..52]);
            remaining = class;
        } else if let Some(class) = remaining.strip_prefix("[:lower:]") {
            alphabet.extend_from_slice(b"abcdefghijklmnopqrstuvwxyz");
            remaining = class;
        } else if let Some(class) = remaining.strip_prefix("[:upper:]") {
            alphabet.extend_from_slice(b"ABCDEFGHIJKLMNOPQRSTUVWXYZ");
            remaining = class;
        } else if let Some(class) = remaining.strip_prefix("[:digit:]") {
            alphabet.extend_from_slice(b"0123456789");
            remaining = class;
        } else if let Some(class) = remaining.strip_prefix("[:punct:]") {
            alphabet.extend_from_slice(SYMBOLS);
            remaining = class;
        } else {
            let Some(character) = remaining.as_bytes().first().copied() else {
                break;
            };
            if !character.is_ascii_graphic() || matches!(character, b'-' | b'^' | b'[' | b']') {
                return Err(Error::InvalidGenerationLength);
            }
            alphabet.push(character);
            remaining = &remaining[1..];
        }
    }
    alphabet.sort_unstable();
    alphabet.dedup();
    if alphabet.is_empty() {
        Err(Error::InvalidGenerationLength)
    } else {
        Ok(alphabet)
    }
}

fn random_below(bound: usize) -> Result<usize, Error> {
    let bound = bound as u64;
    let threshold = bound.wrapping_neg() % bound;
    let mut sample = Zeroizing::new([0; 8]);
    loop {
        getrandom::fill(&mut sample[..]).map_err(|_| Error::RandomUnavailable)?;
        let value = u64::from_ne_bytes(*sample);
        if value >= threshold {
            return Ok((value % bound) as usize);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entropy_matches_the_unconstrained_two_word_space() {
        let entropy = GeneratorOptions {
            words: 2,
            add_digits: true,
            add_separators: true,
        }
        .entropy_bits();
        let expected =
            2.0 * 1296_f64.log2() + 2.0 * 10_f64.log2() + (SEPARATORS.len() as f64).log2();
        assert!((entropy - expected).abs() < 1e-10);
    }

    #[test]
    fn entropy_accounts_for_words_excluded_by_length_cap() {
        let options = GeneratorOptions {
            words: 4,
            add_digits: true,
            add_separators: true,
        };
        let entropy = options.entropy_bits();
        let unconstrained =
            4.0 * 1296_f64.log2() + 4.0 * 10_f64.log2() + 3.0 * (SEPARATORS.len() as f64).log2();
        assert!((entropy - 50.3397019661066).abs() < 1e-10);
        assert!(entropy < unconstrained);
    }

    #[test]
    fn memorable_passwords_fit_the_twenty_five_character_limit() {
        for words in MIN_MEMORABLE_WORDS..=MAX_MEMORABLE_WORDS {
            for _ in 0..8 {
                let secret = generate_memorable_password(GeneratorOptions {
                    words,
                    add_digits: true,
                    add_separators: true,
                })
                .unwrap();
                assert!(secret.expose().len() <= MAX_MEMORABLE_LENGTH);
                assert_eq!(
                    secret
                        .expose()
                        .split(|character: char| !character.is_ascii_alphanumeric())
                        .count(),
                    words
                );
            }
        }
    }

    #[test]
    fn memorable_passwords_require_two_to_four_words() {
        assert!(
            generate_memorable_password(GeneratorOptions {
                words: MIN_MEMORABLE_WORDS - 1,
                add_digits: false,
                add_separators: false,
            })
            .is_err()
        );
        assert!(
            generate_memorable_password(GeneratorOptions {
                words: MAX_MEMORABLE_WORDS + 1,
                add_digits: false,
                add_separators: false,
            })
            .is_err()
        );
    }
}
