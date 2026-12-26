use crate::{Error, Secret};
use std::sync::LazyLock;
use zeroize::Zeroizing;

mod options;
pub use options::GeneratorOptions;

const WORDS: &str = include_str!("../assets/eff-short-wordlist-2-0.txt");
const SYMBOLS: &[u8] = b"!\"#$%&'()*+,-./:;<=>?@[\\]^_`{|}~";
const SEPARATORS: &[u8] = SYMBOLS;
const ALPHANUMERIC: &[u8] = b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";
pub const MIN_MEMORABLE_WORDS: usize = 2;
pub const MAX_MEMORABLE_WORDS: usize = 4;
const MAX_MEMORABLE_LENGTH: usize = 25;
static WORD_LIST: LazyLock<Vec<&str>> = LazyLock::new(|| WORDS.lines().collect());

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
        let max_word_length = options.max_word_length(index, password.len());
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
