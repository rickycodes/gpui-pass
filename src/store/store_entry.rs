use super::*;
use std::ops::Range;

pub const ENTRY_SUFFIX: &str = ".gpg";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    relative_file: String,
    search_name: String,
}

impl Entry {
    /// Accept a relative name including its .gpg extension. Never normalizes traversal.
    pub fn from_relative_file(path: impl AsRef<Path>) -> Result<Self, Error> {
        let path = path.as_ref();
        let text = path.to_str().ok_or(Error::InvalidEntry)?;
        if text.is_empty()
            || text.chars().any(|c| c.is_control() || is_bidi_control(c))
            || text.contains('\\')
            || text
                .split('/')
                .any(|p| p.is_empty() || p == "." || p == "..")
            || path
                .components()
                .any(|c| !matches!(c, Component::Normal(_)))
            || path
                .extension()
                .is_none_or(|e| e != ENTRY_SUFFIX.trim_start_matches('.'))
            || path.file_stem().is_none_or(|s| s.is_empty())
        {
            return Err(Error::InvalidEntry);
        }
        let name = text
            .strip_suffix(ENTRY_SUFFIX)
            .expect("validated entry suffix");
        Ok(Self {
            relative_file: text.to_owned(),
            search_name: name.to_lowercase(),
        })
    }

    pub fn name(&self) -> &str {
        &self.relative_file[..self.relative_file.len() - ENTRY_SUFFIX.len()]
    }
    pub fn title(&self) -> &str {
        self.name().rsplit('/').next().expect("nonempty entry name")
    }
    pub fn folder(&self) -> &str {
        self.name()
            .rsplit_once('/')
            .map_or("", |(folder, _)| folder)
    }
    pub fn relative_file(&self) -> &Path {
        Path::new(&self.relative_file)
    }

    /// Case-insensitive store order, with the original spelling breaking ties.
    pub fn cmp_name(&self, other: &Self) -> std::cmp::Ordering {
        self.search_name
            .cmp(&other.search_name)
            .then_with(|| self.name().cmp(other.name()))
    }
    pub fn matches(&self, query: &str) -> bool {
        self.matches_terms(&Self::search_terms(query))
    }

    pub fn search_terms(query: &str) -> Vec<String> {
        let mut terms: Vec<_> = query.split_whitespace().map(str::to_lowercase).collect();
        terms.sort_unstable();
        terms.dedup();
        terms
    }

    /// Match a query normalized once for an entire store search.
    pub fn matches_terms(&self, terms: &[String]) -> bool {
        terms.iter().all(|term| self.search_name.contains(term))
    }

    /// Sorted, disjoint byte ranges in the original path. Only needed for visible rows.
    pub fn match_ranges(&self, terms: &[String]) -> Vec<Range<usize>> {
        let mut ranges = Vec::new();
        for term in terms.iter().filter(|term| !term.is_empty()) {
            let mut offset = 0;
            while let Some(found) = self.search_name[offset..].find(term) {
                let start = offset + found;
                ranges.push(start..start + term.len());
                // Advance one character, not one term: "ana" occurs twice in "banana".
                offset = start + self.search_name[start..].chars().next().unwrap().len_utf8();
            }
        }
        ranges.sort_unstable_by_key(|range| range.start);
        ranges.dedup_by(|next, prev| {
            if next.start > prev.end {
                return false;
            }
            prev.end = prev.end.max(next.end);
            true
        });
        if !ranges.is_empty() && !self.name().is_ascii() {
            // Lowercasing can change byte widths or expand a character (İ → i + dot).
            let mut chars = self.name().char_indices();
            let mut byte = 0;
            let mut folded = 0;
            let mut advance = |target: usize, round_up: bool| {
                while folded < target {
                    let (start, ch) = chars.next().expect("offset in lowercase path");
                    folded += ch.to_lowercase().map(char::len_utf8).sum::<usize>();
                    byte = start + ch.len_utf8();
                    if folded > target && !round_up {
                        return start;
                    }
                }
                byte
            };
            for range in &mut ranges {
                range.start = advance(range.start, false);
                range.end = advance(range.end, true);
            }
        }
        ranges
    }
}

fn is_bidi_control(c: char) -> bool {
    matches!(c, '\u{061c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

/// Identity and change timestamps for an encrypted entry; contains no plaintext.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EntryRevision {
    #[cfg(unix)]
    identity: [i128; 7],
}

impl EntryRevision {
    pub(crate) fn from_file(file: &File) -> Result<Self, Error> {
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            let metadata = file.metadata()?;
            Ok(Self {
                identity: [
                    metadata.dev() as i128,
                    metadata.ino() as i128,
                    metadata.len() as i128,
                    metadata.mtime() as i128,
                    metadata.mtime_nsec() as i128,
                    metadata.ctime() as i128,
                    metadata.ctime_nsec() as i128,
                ],
            })
        }
        #[cfg(not(unix))]
        {
            let _ = file;
            Err(Error::UnsupportedPlatform)
        }
    }
}
