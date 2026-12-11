//! Offline romanization, used when Google's transliteration is missing for a line.
//! Japanese kana (Hepburn), Chinese (pinyin), Korean (Revised Romanization),
//! Cyrillic and Greek. Japanese kanji need a dictionary, so they are left to Google.

use crate::util;

fn in_range(c: char, ranges: &[(u32, u32)]) -> bool {
    let u = c as u32;
    ranges.iter().any(|&(a, b)| u >= a && u <= b)
}
pub fn is_kana(c: char) -> bool {
    in_range(c, &[(0x3041, 0x309F), (0x30A0, 0x30FF), (0x31F0, 0x31FF), (0xFF66, 0xFF9F)])
}
pub fn is_han(c: char) -> bool {
    in_range(c, &[(0x3400, 0x4DBF), (0x4E00, 0x9FFF), (0xF900, 0xFAFF), (0x20000, 0x2FA1F)])
}
fn is_hangul(c: char) -> bool {
    in_range(c, &[(0xAC00, 0xD7A3), (0x1100, 0x11FF), (0x3130, 0x318F)])
}
fn is_cyrillic(c: char) -> bool {
    in_range(c, &[(0x0400, 0x04FF)])
}
fn is_greek(c: char) -> bool {
    in_range(c, &[(0x0370, 0x03FF), (0x1F00, 0x1FFF)])
}
/// Other scripts we can't romanize offline but Google can (Thai, Arabic, Hebrew, Devanagari, ...).
fn is_other_script(c: char) -> bool {
    in_range(c, &[(0x0590, 0x08FF), (0x0900, 0x0DFF), (0x0E00, 0x0EFF), (0x10A0, 0x10FF), (0x0530, 0x058F)])
}

/// Does this line contain letters that aren't Latin? (then it's worth romanizing)
pub fn needs_roman(s: &str) -> bool {
    s.chars()
        .any(|c| is_kana(c) || is_han(c) || is_hangul(c) || is_cyrillic(c) || is_greek(c) || is_other_script(c))
}

pub fn has_kana(s: &str) -> bool {
    s.chars().any(is_kana)
}

/// Best offline romanization for one line, or None when we can't do it well.
pub fn romanize(line: &str, song_is_japanese: bool) -> Option<String> {
    let has_han = line.chars().any(is_han);
    // Japanese line + offline dictionary: real kanji readings, word spacing, は = wa
    if (has_kana(line) || (has_han && song_is_japanese)) && !line.chars().any(is_hangul) {
        if let Some(r) = crate::jadict::romaji(line) {
            let r = r.split_whitespace().collect::<Vec<_>>().join(" ");
            if !r.is_empty() && r != line.trim() {
                return Some(r);
            }
        }
    }
    let out = if line.chars().any(is_hangul) && !has_han && !has_kana(line) {
        util::romanize_hangul(line)
    } else if has_kana(line) && !has_han {
        kana_to_romaji(line)
    } else if has_han && !has_kana(line) && !song_is_japanese {
        to_pinyin(line)
    } else if line.chars().any(is_cyrillic) {
        cyrillic(line)
    } else if line.chars().any(is_greek) {
        greek(line)
    } else {
        return None;
    };
    let out = out.split_whitespace().collect::<Vec<_>>().join(" ");
    (!out.is_empty() && out != line.trim()).then_some(out)
}

// ---------- Chinese ----------

fn to_pinyin(s: &str) -> String {
    use pinyin::ToPinyin;
    let mut out = String::new();
    for (c, p) in s.chars().zip(s.to_pinyin()) {
        match p {
            Some(p) => {
                if !out.is_empty() && !out.ends_with(' ') {
                    out.push(' ');
                }
                out.push_str(p.with_tone());
                out.push(' ');
            }
            None => out.push(match c {
                '，' => ',',
                '。' => '.',
                '！' => '!',
                '？' => '?',
                '：' => ':',
                '；' => ';',
                '、' => ',',
                '（' => '(',
                '）' => ')',
                '　' => ' ',
                other => other,
            }),
        }
    }
    out
}

// ---------- Japanese kana (Hepburn) ----------

const KANA: &[(&str, &str)] = &[
    ("あ", "a"), ("い", "i"), ("う", "u"), ("え", "e"), ("お", "o"),
    ("か", "ka"), ("き", "ki"), ("く", "ku"), ("け", "ke"), ("こ", "ko"),
    ("さ", "sa"), ("し", "shi"), ("す", "su"), ("せ", "se"), ("そ", "so"),
    ("た", "ta"), ("ち", "chi"), ("つ", "tsu"), ("て", "te"), ("と", "to"),
    ("な", "na"), ("に", "ni"), ("ぬ", "nu"), ("ね", "ne"), ("の", "no"),
    ("は", "ha"), ("ひ", "hi"), ("ふ", "fu"), ("へ", "he"), ("ほ", "ho"),
    ("ま", "ma"), ("み", "mi"), ("む", "mu"), ("め", "me"), ("も", "mo"),
    ("や", "ya"), ("ゆ", "yu"), ("よ", "yo"),
    ("ら", "ra"), ("り", "ri"), ("る", "ru"), ("れ", "re"), ("ろ", "ro"),
    ("わ", "wa"), ("ゐ", "i"), ("ゑ", "e"), ("を", "o"), ("ん", "n"),
    ("が", "ga"), ("ぎ", "gi"), ("ぐ", "gu"), ("げ", "ge"), ("ご", "go"),
    ("ざ", "za"), ("じ", "ji"), ("ず", "zu"), ("ぜ", "ze"), ("ぞ", "zo"),
    ("だ", "da"), ("ぢ", "ji"), ("づ", "zu"), ("で", "de"), ("ど", "do"),
    ("ば", "ba"), ("び", "bi"), ("ぶ", "bu"), ("べ", "be"), ("ぼ", "bo"),
    ("ぱ", "pa"), ("ぴ", "pi"), ("ぷ", "pu"), ("ぺ", "pe"), ("ぽ", "po"),
    ("ゔ", "vu"),
    ("ぁ", "a"), ("ぃ", "i"), ("ぅ", "u"), ("ぇ", "e"), ("ぉ", "o"),
    ("ゃ", "ya"), ("ゅ", "yu"), ("ょ", "yo"), ("ゎ", "wa"),
];

const DIGRAPHS: &[(&str, &str)] = &[
    ("きゃ", "kya"), ("きゅ", "kyu"), ("きょ", "kyo"),
    ("しゃ", "sha"), ("しゅ", "shu"), ("しょ", "sho"), ("しぇ", "she"),
    ("ちゃ", "cha"), ("ちゅ", "chu"), ("ちょ", "cho"), ("ちぇ", "che"),
    ("にゃ", "nya"), ("にゅ", "nyu"), ("にょ", "nyo"),
    ("ひゃ", "hya"), ("ひゅ", "hyu"), ("ひょ", "hyo"),
    ("みゃ", "mya"), ("みゅ", "myu"), ("みょ", "myo"),
    ("りゃ", "rya"), ("りゅ", "ryu"), ("りょ", "ryo"),
    ("ぎゃ", "gya"), ("ぎゅ", "gyu"), ("ぎょ", "gyo"),
    ("じゃ", "ja"), ("じゅ", "ju"), ("じょ", "jo"), ("じぇ", "je"),
    ("ぢゃ", "ja"), ("ぢゅ", "ju"), ("ぢょ", "jo"),
    ("びゃ", "bya"), ("びゅ", "byu"), ("びょ", "byo"),
    ("ぴゃ", "pya"), ("ぴゅ", "pyu"), ("ぴょ", "pyo"),
    ("ふぁ", "fa"), ("ふぃ", "fi"), ("ふぇ", "fe"), ("ふぉ", "fo"),
    ("てぃ", "ti"), ("でぃ", "di"), ("とぅ", "tu"), ("どぅ", "du"),
    ("うぃ", "wi"), ("うぇ", "we"), ("うぉ", "wo"),
    ("ゔぁ", "va"), ("ゔぃ", "vi"), ("ゔぇ", "ve"), ("ゔぉ", "vo"),
    ("つぁ", "tsa"), ("つぃ", "tsi"), ("つぇ", "tse"), ("つぉ", "tso"),
];

fn to_hiragana(c: char) -> char {
    let u = c as u32;
    if (0x30A1..=0x30F6).contains(&u) {
        char::from_u32(u - 0x60).unwrap_or(c)
    } else {
        c
    }
}

pub(crate) fn kana_to_romaji(s: &str) -> String {
    let chars: Vec<char> = s.chars().map(to_hiragana).collect();
    let mut out = String::new();
    let mut sokuon = false; // small っ: double the next consonant
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == 'っ' {
            sokuon = true;
            i += 1;
            continue;
        }
        if c == 'ー' {
            // long vowel: repeat the last vowel
            if let Some(v) = out.chars().rev().find(|ch| "aeiou".contains(*ch)) {
                out.push(v);
            }
            i += 1;
            continue;
        }
        let mut roma: Option<&str> = None;
        let mut used = 1;
        if i + 1 < chars.len() {
            let pair: String = [c, chars[i + 1]].iter().collect();
            if let Some((_, r)) = DIGRAPHS.iter().find(|(k, _)| *k == pair) {
                roma = Some(r);
                used = 2;
            }
        }
        if roma.is_none() {
            let one = c.to_string();
            roma = KANA.iter().find(|(k, _)| *k == one).map(|(_, r)| *r);
        }
        match roma {
            Some(r) => {
                if sokuon {
                    if r.starts_with("ch") {
                        out.push('t');
                    } else if let Some(f) = r.chars().next().filter(|f| !"aeiou".contains(*f)) {
                        out.push(f);
                    }
                    sokuon = false;
                }
                // ん before a vowel or y: n' (so "kan'i" isn't read as "kani")
                if out.ends_with('n')
                    && i > 0
                    && chars[i - 1] == 'ん'
                    && r.starts_with(|f: char| "aeiouy".contains(f))
                {
                    out.push('\'');
                }
                out.push_str(r);
            }
            None => {
                sokuon = false;
                out.push(match c {
                    '、' => ',',
                    '。' => '.',
                    '「' | '」' | '『' | '』' => '"',
                    '！' => '!',
                    '？' => '?',
                    '　' => ' ',
                    '・' => ' ',
                    other => other,
                });
            }
        }
        i += used;
    }
    out
}

// ---------- Cyrillic / Greek ----------

fn map_chars(s: &str, table: &[(char, &str)]) -> String {
    let mut out = String::new();
    for c in s.chars() {
        let lower: char = c.to_lowercase().next().unwrap_or(c);
        match table.iter().find(|(k, _)| *k == lower) {
            Some((_, r)) => {
                if c != lower {
                    let mut it = r.chars();
                    if let Some(f) = it.next() {
                        out.extend(f.to_uppercase());
                        out.push_str(it.as_str());
                    }
                } else {
                    out.push_str(r);
                }
            }
            None => out.push(c),
        }
    }
    out
}

fn cyrillic(s: &str) -> String {
    const T: &[(char, &str)] = &[
        ('а', "a"), ('б', "b"), ('в', "v"), ('г', "g"), ('д', "d"), ('е', "e"), ('ё', "yo"), ('ж', "zh"),
        ('з', "z"), ('и', "i"), ('й', "y"), ('к', "k"), ('л', "l"), ('м', "m"), ('н', "n"), ('о', "o"),
        ('п', "p"), ('р', "r"), ('с', "s"), ('т', "t"), ('у', "u"), ('ф', "f"), ('х', "kh"), ('ц', "ts"),
        ('ч', "ch"), ('ш', "sh"), ('щ', "shch"), ('ъ', ""), ('ы', "y"), ('ь', ""), ('э', "e"), ('ю', "yu"),
        ('я', "ya"), ('і', "i"), ('ї', "yi"), ('є', "ye"), ('ґ', "g"), ('ў', "w"),
    ];
    map_chars(s, T)
}

fn greek(s: &str) -> String {
    const T: &[(char, &str)] = &[
        ('α', "a"), ('ά', "a"), ('β', "v"), ('γ', "g"), ('δ', "d"), ('ε', "e"), ('έ', "e"), ('ζ', "z"),
        ('η', "i"), ('ή', "i"), ('θ', "th"), ('ι', "i"), ('ί', "i"), ('ϊ', "i"), ('ΐ', "i"), ('κ', "k"),
        ('λ', "l"), ('μ', "m"), ('ν', "n"), ('ξ', "x"), ('ο', "o"), ('ό', "o"), ('π', "p"), ('ρ', "r"),
        ('σ', "s"), ('ς', "s"), ('τ', "t"), ('υ', "y"), ('ύ', "y"), ('ϋ', "y"), ('ΰ', "y"), ('φ', "f"),
        ('χ', "ch"), ('ψ', "ps"), ('ω', "o"), ('ώ', "o"),
    ];
    map_chars(s, T)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn kana() {
        assert_eq!(kana_to_romaji("きみのこえ"), "kiminokoe");
        assert_eq!(kana_to_romaji("がっこう"), "gakkou");
        assert_eq!(kana_to_romaji("まっちゃ"), "matcha");
        assert_eq!(kana_to_romaji("ラーメン"), "raamen");
        assert_eq!(kana_to_romaji("しゃしん"), "shashin");
        assert_eq!(kana_to_romaji("きんようび"), "kin'youbi");
    }
    #[test]
    fn cyr() {
        assert_eq!(cyrillic("Привет мир"), "Privet mir");
    }
}
