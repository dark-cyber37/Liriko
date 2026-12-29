//! Guess a song's language on this PC, only when it is clear. Used to skip requests to
//! Google that would bring nothing; when in doubt the answer is None and Google is asked.

use crate::translit::{has_kana, needs_roman};

/// Common English words that are not everyday words in other languages. Left out on purpose:
/// a, in, on, me, no, so, to, do, is, was, will, of, we, want, her, for, i, am, or.
const ENGLISH: &[&str] = &[
    "the", "and", "you", "your", "you're", "you've", "you'll", "yours", "i'm", "i've", "i'll", "i'd", "my", "mine",
    "we're", "we'll", "our", "they", "they're", "their", "them", "he's", "she", "she's", "his", "him", "it", "it's",
    "its", "that", "that's", "this", "these", "those", "there", "there's", "here", "are", "were", "been", "being",
    "isn't", "ain't", "wasn't", "don't", "doesn't", "didn't", "can't", "couldn't", "won't", "wouldn't", "have", "has",
    "had", "could", "would", "should", "with", "from", "into", "about", "when", "where", "what", "what's", "who",
    "why", "how", "because", "if", "but", "not", "never", "every", "know", "just", "like", "love", "need", "feel",
    "take", "make", "let's", "gonna", "wanna", "gotta", "'cause", "than", "then", "out", "down", "up", "away", "back",
    "all",
];

/// Scripts used by one language (first and last letter). Devanagari is missing on
/// purpose: Hindi, Marathi and Nepali share it.
const SCRIPTS: &[(&str, char, char)] = &[
    ("ko", '\u{AC00}', '\u{D7A3}'),
    ("el", '\u{0370}', '\u{03FF}'),
    ("pa", '\u{0A00}', '\u{0A7F}'),
    ("gu", '\u{0A80}', '\u{0AFF}'),
    ("ta", '\u{0B80}', '\u{0BFF}'),
    ("te", '\u{0C00}', '\u{0C7F}'),
    ("kn", '\u{0C80}', '\u{0CFF}'),
    ("ml", '\u{0D00}', '\u{0D7F}'),
    ("th", '\u{0E00}', '\u{0E7F}'),
];

fn is_english_line(line: &str) -> bool {
    let line = line.to_lowercase().replace('\u{2019}', "'");
    let words: Vec<&str> = line.split(|c: char| !c.is_alphabetic() && c != '\'').filter(|w| !w.is_empty()).collect();
    let hits = words.iter().filter(|w| ENGLISH.contains(w)).count();
    hits > 0 && hits * 4 >= words.len()
}

pub fn guess(texts: &[String]) -> Option<&'static str> {
    let mut lines: Vec<&str> = Vec::new(); // each line once: a chorus must not decide alone
    for t in texts.iter().map(|t| t.trim()) {
        if t.chars().any(char::is_alphanumeric) && !lines.contains(&t) {
            lines.push(t);
        }
    }
    let count = |f: &dyn Fn(&str) -> bool| lines.iter().filter(|l| f(l)).count();
    let foreign = count(&needs_roman);
    if foreign == 0 {
        // LEARN(human): 60% of the lines must look English. In the songs this was measured
        // on, English ones had 61% or more and Hindi in Latin letters at most 26%.
        let english = count(&is_english_line);
        return (lines.len() >= 4 && english * 10 >= lines.len() * 6).then_some("en");
    }
    if foreign * 2 < lines.len() {
        return None; // mostly Latin letters with some lines in another script
    }
    if count(&has_kana) * 2 >= foreign {
        return Some("ja");
    }
    let has = |l: &str, a: char, b: char| l.chars().any(|c| (a..=b).contains(&c));
    SCRIPTS.iter().find(|(_, a, b)| count(&|l| has(l, *a, *b)) == foreign).map(|(code, ..)| *code)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn g(lines: &[&str]) -> Option<&'static str> {
        guess(&lines.iter().map(|l| l.to_string()).collect::<Vec<_>>())
    }

    #[test]
    fn english_only_when_clear() {
        assert_eq!(g(&["I know you\u{2019}re waiting", "Under the open sky", "Don't look back", "Oh oh oh", "It's all that we need"]), Some("en"));
        assert_eq!(g(&["Main tumse milne aaya", "Dil mera kho gaya", "Baby I love you", "Tu hai kahan"]), None, "Hindi in Latin letters");
        assert_eq!(g(&["Aku ingin pulang", "Di mana kamu", "Hujan turun lagi", "Tak ada yang tahu"]), None, "Indonesian");
        assert_eq!(g(&["Was will er von ihr", "Ich bin so allein", "Wo ist der Mann", "Komm in mein Haus"]), None, "German");
        assert_eq!(g(&["Is dat wat we want", "Ik was er al", "Kom in de tuin", "Of ga naar huis"]), None, "Dutch");
        assert_eq!(g(&["Love you"]), None, "too short to tell");
        assert_eq!(g(&[]), None);
    }

    #[test]
    fn scripts_of_one_language() {
        assert_eq!(g(&["きみのこえ", "夜空", "Hello"]), Some("ja"));
        assert_eq!(g(&["안녕하세요", "사랑해"]), Some("ko"));
        assert_eq!(g(&["నీవే", "నా ప్రాణం"]), Some("te"));
        assert_eq!(g(&["तुम ही"]), None, "Hindi, Marathi or Nepali");
        assert_eq!(g(&["你好"]), None, "Chinese, or a Japanese line without kana");
        assert_eq!(g(&["నీవే", "你好"]), None, "two scripts");
        assert_eq!(g(&["The night is young", "You and I", "안녕", "All that you need"]), None, "mostly English, not all");
    }
}
