use super::*;

const MIN_WORD_LENGTH: usize = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GeneratorOptions {
    pub words: usize,
    pub add_digits: bool,
    pub add_separators: bool,
}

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

impl GeneratorOptions {
    // The prefix already includes this word's separator, but not its trailing digit.
    pub(super) fn max_word_length(self, index: usize, prefix_len: usize) -> usize {
        let remaining_words = self.words - index - 1;
        let digit = usize::from(self.add_digits);
        let per_word = MIN_WORD_LENGTH + digit + usize::from(self.add_separators);
        MAX_MEMORABLE_LENGTH
            .saturating_sub(prefix_len)
            .saturating_sub(remaining_words * per_word + digit)
    }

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
        let max_word_length = options.max_word_length(index, prefix_len);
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
}
