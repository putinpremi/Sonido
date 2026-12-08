use std::collections::HashMap;
use std::time::Duration;

use futures_util::stream::{self, StreamExt};
use serde_json::Value;

use crate::models::LyricsTrack;

const TRANSLIT_ENDPOINTS: &[&str] = &[
    "https://clients5.google.com/translate_a/single?client=dict-chrome-ex&sl=auto&tl=en&dt=rm",
    "https://translate.googleapis.com/translate_a/single?client=at&sl=auto&tl=en&dt=rm",
];

pub fn is_non_latin_char(c: char) -> bool {
    let u = c as u32;
    matches!(
        u,
        0x0370..=0x03FF   // Greek
        | 0x0400..=0x04FF // Cyrillic
        | 0x0590..=0x05FF // Hebrew
        | 0x0600..=0x06FF // Arabic
        | 0x0900..=0x097F // Devanagari (Hindi/Sanskrit/Marathi)
        | 0x0980..=0x09FF // Bengali
        | 0x0A00..=0x0A7F // Gurmukhi (Punjabi)
        | 0x0A80..=0x0AFF // Gujarati
        | 0x0B80..=0x0BFF // Tamil
        | 0x0C00..=0x0C7F // Telugu
        | 0x0C80..=0x0CFF // Kannada
        | 0x0D00..=0x0D7F // Malayalam
        | 0x0E00..=0x0E7F // Thai
        | 0x1100..=0x11FF // Hangul Jamo
        | 0x3040..=0x309F // Hiragana
        | 0x30A0..=0x30FF // Katakana
        | 0x3130..=0x318F // Hangul Compat Jamo
        | 0x3400..=0x4DBF // CJK Ext A
        | 0x4E00..=0x9FFF // CJK Unified Ideographs
        | 0xAC00..=0xD7AF // Hangul Syllables
        | 0xF900..=0xFAFF // CJK Compatibility Ideographs
    )
}

pub fn is_cjk_ideograph(c: char) -> bool {
    let u = c as u32;
    matches!(u, 0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xF900..=0xFAFF)
}

pub fn contains_non_latin(text: &str) -> bool {
    text.chars().any(is_non_latin_char)
}

pub fn contains_cjk_ideographs(text: &str) -> bool {
    text.chars().any(is_cjk_ideograph)
}

pub fn lyrics_need_transliteration(lyrics: &LyricsTrack) -> bool {
    lyrics.lines.iter().any(|line| {
        if contains_non_latin(&line.text) {
            match line.romanized.as_deref() {
                None => return true,
                Some(r) if contains_non_latin(r) => return true,
                _ => {}
            }
        }
        line.words.iter().any(|w| {
            if !contains_non_latin(&w.text) {
                return false;
            }
            match w.romanized.as_deref() {
                None => true,
                Some(r) => contains_non_latin(r),
            }
        })
    })
}

fn normalize_macrons(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            'ā' => out.push('a'),
            'ē' => out.push('e'),
            'ī' => out.push('i'),
            'ō' => out.push('o'),
            'ū' => out.push('u'),
            'Ā' => out.push('A'),
            'Ē' => out.push('E'),
            'Ī' => out.push('I'),
            'Ō' => out.push('O'),
            'Ū' => out.push('U'),
            _ => out.push(ch),
        }
    }
    out
}

fn clean_spaces(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

const HANGUL_INITIAL: [&str; 19] = [
    "g", "kk", "n", "d", "tt", "r", "m", "b", "pp", "s", "ss", "", "j", "jj", "ch", "k", "t", "p",
    "h",
];
const HANGUL_MEDIAL: [&str; 21] = [
    "a", "ae", "ya", "yae", "eo", "e", "yeo", "ye", "o", "wa", "wae", "oe", "yo", "u", "wo", "we",
    "wi", "yu", "eu", "ui", "i",
];
const HANGUL_FINAL: [&str; 28] = [
    "", "k", "kk", "ks", "n", "nj", "nh", "t", "l", "lk", "lm", "lb", "ls", "lt", "lp", "lh", "m",
    "p", "ps", "s", "ss", "ng", "j", "ch", "k", "t", "p", "h",
];

fn kana_digraph(a: char, b: char) -> Option<&'static str> {
    match (a, b) {
        ('き', 'ゃ') | ('キ', 'ャ') => Some("kya"),
        ('き', 'ゅ') | ('キ', 'ュ') => Some("kyu"),
        ('き', 'ょ') | ('キ', 'ョ') => Some("kyo"),
        ('ぎ', 'ゃ') | ('ギ', 'ャ') => Some("gya"),
        ('ぎ', 'ゅ') | ('ギ', 'ュ') => Some("gyu"),
        ('ぎ', 'ょ') | ('ギ', 'ョ') => Some("gyo"),
        ('し', 'ゃ') | ('シ', 'ャ') => Some("sha"),
        ('し', 'ゅ') | ('シ', 'ュ') => Some("shu"),
        ('し', 'ょ') | ('シ', 'ョ') => Some("sho"),
        ('じ', 'ゃ') | ('ジ', 'ャ') => Some("ja"),
        ('じ', 'ゅ') | ('ジ', 'ュ') => Some("ju"),
        ('じ', 'ょ') | ('ジ', 'ョ') => Some("jo"),
        ('ち', 'ゃ') | ('チ', 'ャ') => Some("cha"),
        ('ち', 'ゅ') | ('チ', 'ュ') => Some("chu"),
        ('ち', 'ょ') | ('チ', 'ョ') => Some("cho"),
        ('に', 'ゃ') | ('ニ', 'ャ') => Some("nya"),
        ('に', 'ゅ') | ('ニ', 'ュ') => Some("nyu"),
        ('に', 'ょ') | ('ニ', 'ョ') => Some("nyo"),
        ('ひ', 'ゃ') | ('ヒ', 'ャ') => Some("hya"),
        ('ひ', 'ゅ') | ('ヒ', 'ュ') => Some("hyu"),
        ('ひ', 'ょ') | ('ヒ', 'ョ') => Some("hyo"),
        ('び', 'ゃ') | ('ビ', 'ャ') => Some("bya"),
        ('び', 'ゅ') | ('ビ', 'ュ') => Some("byu"),
        ('び', 'ょ') | ('ビ', 'ョ') => Some("byo"),
        ('ぴ', 'ゃ') | ('ピ', 'ャ') => Some("pya"),
        ('ぴ', 'ゅ') | ('ピ', 'ュ') => Some("pyu"),
        ('ぴ', 'ょ') | ('ピ', 'ョ') => Some("pyo"),
        ('み', 'ゃ') | ('ミ', 'ャ') => Some("mya"),
        ('み', 'ゅ') | ('ミ', 'ュ') => Some("myu"),
        ('み', 'ょ') | ('ミ', 'ョ') => Some("myo"),
        ('り', 'ゃ') | ('リ', 'ャ') => Some("rya"),
        ('り', 'ゅ') | ('リ', 'ュ') => Some("ryu"),
        ('り', 'ょ') | ('リ', 'ョ') => Some("ryo"),
        ('ふ', 'ぁ') | ('フ', 'ァ') => Some("fa"),
        ('ふ', 'ぃ') | ('フ', 'ィ') => Some("fi"),
        ('ふ', 'ぇ') | ('フ', 'ェ') => Some("fe"),
        ('ふ', 'ぉ') | ('フ', 'ォ') => Some("fo"),
        ('て', 'ぃ') | ('テ', 'ィ') => Some("ti"),
        ('で', 'ぃ') | ('デ', 'ィ') => Some("di"),
        _ => None,
    }
}

fn kana_single(c: char) -> Option<&'static str> {
    match c {
        'あ' | 'ア' => Some("a"),
        'い' | 'イ' => Some("i"),
        'う' | 'ウ' => Some("u"),
        'え' | 'エ' => Some("e"),
        'お' | 'オ' => Some("o"),
        'ぁ' | 'ァ' => Some("a"),
        'ぃ' | 'ィ' => Some("i"),
        'ぅ' | 'ゥ' => Some("u"),
        'ぇ' | 'ェ' => Some("e"),
        'ぉ' | 'ォ' => Some("o"),
        'か' | 'カ' => Some("ka"),
        'き' | 'キ' => Some("ki"),
        'く' | 'ク' => Some("ku"),
        'け' | 'ケ' => Some("ke"),
        'こ' | 'コ' => Some("ko"),
        'が' | 'ガ' => Some("ga"),
        'ぎ' | 'ギ' => Some("gi"),
        'ぐ' | 'グ' => Some("gu"),
        'げ' | 'ゲ' => Some("ge"),
        'ご' | 'ゴ' => Some("go"),
        'さ' | 'サ' => Some("sa"),
        'し' | 'シ' => Some("shi"),
        'す' | 'ス' => Some("su"),
        'せ' | 'セ' => Some("se"),
        'そ' | 'ソ' => Some("so"),
        'ざ' | 'ザ' => Some("za"),
        'じ' | 'ジ' => Some("ji"),
        'ず' | 'ズ' => Some("zu"),
        'ぜ' | 'ゼ' => Some("ze"),
        'ぞ' | 'ゾ' => Some("zo"),
        'た' | 'タ' => Some("ta"),
        'ち' | 'チ' => Some("chi"),
        'つ' | 'ツ' => Some("tsu"),
        'て' | 'テ' => Some("te"),
        'と' | 'ト' => Some("to"),
        'だ' | 'ダ' => Some("da"),
        'ぢ' | 'ヂ' => Some("ji"),
        'づ' | 'ヅ' => Some("zu"),
        'で' | 'デ' => Some("de"),
        'ど' | 'ド' => Some("do"),
        'な' | 'ナ' => Some("na"),
        'に' | 'ニ' => Some("ni"),
        'ぬ' | 'ヌ' => Some("nu"),
        'ね' | 'ネ' => Some("ne"),
        'の' | 'ノ' => Some("no"),
        'は' | 'ハ' => Some("ha"),
        'ひ' | 'ヒ' => Some("hi"),
        'ふ' | 'フ' => Some("fu"),
        'へ' | 'ヘ' => Some("he"),
        'ほ' | 'ホ' => Some("ho"),
        'ば' | 'バ' => Some("ba"),
        'び' | 'ビ' => Some("bi"),
        'ぶ' | 'ブ' => Some("bu"),
        'べ' | 'ベ' => Some("be"),
        'ぼ' | 'ボ' => Some("bo"),
        'ぱ' | 'パ' => Some("pa"),
        'ぴ' | 'ピ' => Some("pi"),
        'ぷ' | 'プ' => Some("pu"),
        'ぺ' | 'ペ' => Some("pe"),
        'ぽ' | 'ポ' => Some("po"),
        'ま' | 'マ' => Some("ma"),
        'み' | 'ミ' => Some("mi"),
        'む' | 'ム' => Some("mu"),
        'め' | 'メ' => Some("me"),
        'も' | 'モ' => Some("mo"),
        'や' | 'ヤ' | 'ゃ' | 'ャ' => Some("ya"),
        'ゆ' | 'ユ' | 'ゅ' | 'ュ' => Some("yu"),
        'よ' | 'ヨ' | 'ょ' | 'ョ' => Some("yo"),
        'ら' | 'ラ' => Some("ra"),
        'り' | 'リ' => Some("ri"),
        'る' | 'ル' => Some("ru"),
        'れ' | 'レ' => Some("re"),
        'ろ' | 'ロ' => Some("ro"),
        'わ' | 'ワ' | 'ゎ' | 'ヮ' => Some("wa"),
        'を' | 'ヲ' => Some("o"),
        'ん' | 'ン' => Some("n"),
        'ヴ' => Some("vu"),
        _ => None,
    }
}

fn devanagari_consonant(c: char) -> Option<&'static str> {
    match c {
        'क' => Some("k"),
        'ख' => Some("kh"),
        'ग' => Some("g"),
        'घ' => Some("gh"),
        'ङ' => Some("ng"),
        'च' => Some("ch"),
        'छ' => Some("chh"),
        'ज' => Some("j"),
        'झ' => Some("jh"),
        'ञ' => Some("ny"),
        'ट' => Some("t"),
        'ठ' => Some("th"),
        'ड' => Some("d"),
        'ढ' => Some("dh"),
        'ण' => Some("n"),
        'त' => Some("t"),
        'थ' => Some("th"),
        'द' => Some("d"),
        'ध' => Some("dh"),
        'न' => Some("n"),
        'प' => Some("p"),
        'फ' => Some("ph"),
        'ब' => Some("b"),
        'भ' => Some("bh"),
        'म' => Some("m"),
        'य' => Some("y"),
        'र' => Some("r"),
        'ल' => Some("l"),
        'व' => Some("v"),
        'श' => Some("sh"),
        'ष' => Some("sh"),
        'स' => Some("s"),
        'ह' => Some("h"),
        'क़' => Some("q"),
        'ख़' => Some("kh"),
        'ग़' => Some("gh"),
        'ज़' => Some("z"),
        'ड़' => Some("r"),
        'ढ़' => Some("rh"),
        'फ़' => Some("f"),
        'य़' => Some("y"),
        _ => None,
    }
}

fn devanagari_vowel(c: char) -> Option<&'static str> {
    match c {
        'अ' => Some("a"),
        'आ' => Some("aa"),
        'इ' => Some("i"),
        'ई' => Some("ee"),
        'उ' => Some("u"),
        'ऊ' => Some("oo"),
        'ऋ' => Some("ri"),
        'ए' => Some("e"),
        'ऐ' => Some("ai"),
        'ओ' => Some("o"),
        'औ' => Some("au"),
        _ => None,
    }
}

fn devanagari_matra(c: char) -> Option<&'static str> {
    match c {
        'ा' => Some("a"),
        'ि' => Some("i"),
        'ी' => Some("i"),
        'ु' => Some("u"),
        'ू' => Some("oo"),
        'ृ' => Some("ri"),
        'े' => Some("e"),
        'ै' => Some("ai"),
        'ो' => Some("o"),
        'ौ' => Some("au"),
        _ => None,
    }
}

fn cyrillic_char(c: char) -> Option<&'static str> {
    match c {
        'а' | 'А' => Some("a"),
        'б' | 'Б' => Some("b"),
        'в' | 'В' => Some("v"),
        'г' | 'Г' => Some("g"),
        'д' | 'Д' => Some("d"),
        'е' | 'Е' => Some("e"),
        'ё' | 'Ё' => Some("yo"),
        'ж' | 'Ж' => Some("zh"),
        'з' | 'З' => Some("z"),
        'и' | 'И' => Some("i"),
        'й' | 'Й' => Some("y"),
        'к' | 'К' => Some("k"),
        'л' | 'Л' => Some("l"),
        'м' | 'М' => Some("m"),
        'н' | 'Н' => Some("n"),
        'о' | 'О' => Some("o"),
        'п' | 'П' => Some("p"),
        'р' | 'Р' => Some("r"),
        'с' | 'С' => Some("s"),
        'т' | 'Т' => Some("t"),
        'у' | 'У' => Some("u"),
        'ф' | 'Ф' => Some("f"),
        'х' | 'Х' => Some("kh"),
        'ц' | 'Ц' => Some("ts"),
        'ч' | 'Ч' => Some("ch"),
        'ш' | 'Ш' => Some("sh"),
        'щ' | 'Щ' => Some("shch"),
        'ъ' | 'Ъ' | 'ь' | 'Ь' => Some(""),
        'ы' | 'Ы' => Some("y"),
        'э' | 'Э' => Some("e"),
        'ю' | 'Ю' => Some("yu"),
        'я' | 'Я' => Some("ya"),
        'і' | 'І' => Some("i"),
        'ї' | 'Ї' => Some("yi"),
        'є' | 'Є' => Some("ye"),
        _ => None,
    }
}

fn arabic_char(c: char) -> Option<&'static str> {
    match c {
        'ا' | 'أ' | 'إ' | 'آ' | 'ى' => Some("a"),
        'ب' => Some("b"),
        'ت' | 'ة' => Some("t"),
        'ث' => Some("th"),
        'ج' => Some("j"),
        'ح' | 'ه' => Some("h"),
        'خ' => Some("kh"),
        'د' => Some("d"),
        'ذ' => Some("dh"),
        'ر' => Some("r"),
        'ز' => Some("z"),
        'س' => Some("s"),
        'ش' => Some("sh"),
        'ص' => Some("s"),
        'ض' => Some("d"),
        'ط' => Some("t"),
        'ظ' => Some("z"),
        'ع' => Some("a"),
        'غ' => Some("gh"),
        'ف' => Some("f"),
        'ق' => Some("q"),
        'ك' => Some("k"),
        'ل' => Some("l"),
        'م' => Some("m"),
        'ن' => Some("n"),
        'و' => Some("w"),
        'ي' => Some("y"),
        'َ' => Some("a"),
        'ِ' => Some("i"),
        'ُ' => Some("u"),
        'ْ' | 'ّ' => Some(""),
        _ => None,
    }
}

pub fn romanize_offline(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len() * 2);
    let mut i = 0;

    while i < chars.len() {
        let c = chars[i];
        let u = c as u32;

        // Korean Hangul syllable block decomposition
        if (0xAC00..=0xD7A3).contains(&u) {
            let s_idx = (u - 0xAC00) as usize;
            let l = s_idx / (21 * 28);
            let v = (s_idx % (21 * 28)) / 28;
            let t = s_idx % 28;
            out.push_str(HANGUL_INITIAL[l]);
            out.push_str(HANGUL_MEDIAL[v]);
            out.push_str(HANGUL_FINAL[t]);
            i += 1;
            continue;
        }

        // Japanese sokuon (small tsu) doubles next consonant
        if c == 'っ' || c == 'ッ' {
            if i + 1 < chars.len() {
                if let Some(next_rom) = kana_single(chars[i + 1]) {
                    if let Some(first_ch) = next_rom.chars().next() {
                        if first_ch.is_ascii_alphabetic() && !"aeiou".contains(first_ch) {
                            out.push(first_ch);
                        }
                    }
                }
            }
            i += 1;
            continue;
        }

        // Katakana long vowel mark repeats previous vowel
        if c == 'ー' {
            if let Some(prev) = out.chars().last() {
                if "aeiou".contains(prev) {
                    out.push(prev);
                }
            }
            i += 1;
            continue;
        }

        // Japanese Kana digraphs
        if i + 1 < chars.len() {
            if let Some(digraph) = kana_digraph(c, chars[i + 1]) {
                out.push_str(digraph);
                i += 2;
                continue;
            }
        }
        if let Some(kana) = kana_single(c) {
            out.push_str(kana);
            i += 1;
            continue;
        }

        // Devanagari consonants + optional nukta + optional matra / virama
        if let Some(mut cons) = devanagari_consonant(c) {
            i += 1;
            if i < chars.len() && chars[i] == '़' {
                cons = match c {
                    'क' => "q",
                    'ख' => "kh",
                    'ग' => "gh",
                    'ज' => "z",
                    'फ' => "f",
                    'ड' => "r",
                    'ढ' => "rh",
                    _ => cons,
                };
                i += 1;
            }
            out.push_str(cons);
            if i < chars.len() && chars[i] == '्' {
                i += 1; // Virama suppresses inherent 'a'
            } else if i < chars.len() {
                if let Some(matra) = devanagari_matra(chars[i]) {
                    out.push_str(matra);
                    i += 1;
                } else {
                    // Inherent 'a', omit at end of word unless very short word
                    let next_is_word = i < chars.len()
                        && (devanagari_consonant(chars[i]).is_some()
                            || matches!(chars[i], 'ं' | 'ँ' | 'ः'));
                    if next_is_word {
                        out.push('a');
                    }
                }
            }
            if i < chars.len() && matches!(chars[i], 'ं' | 'ँ') {
                out.push('n');
                i += 1;
            } else if i < chars.len() && chars[i] == 'ः' {
                out.push('h');
                i += 1;
            }
            continue;
        }

        if let Some(vow) = devanagari_vowel(c) {
            out.push_str(vow);
            i += 1;
            if i < chars.len() && matches!(chars[i], 'ं' | 'ँ') {
                out.push('n');
                i += 1;
            }
            continue;
        }
        if matches!(c, 'ं' | 'ँ') {
            out.push('n');
            i += 1;
            continue;
        }

        if let Some(cyr) = cyrillic_char(c) {
            out.push_str(cyr);
            i += 1;
            continue;
        }

        if let Some(ar) = arabic_char(c) {
            out.push_str(ar);
            i += 1;
            continue;
        }

        // Standard punctuation & ASCII
        if c == '、' || c == '，' {
            out.push_str(", ");
        } else if c == '。' || c == '।' {
            // Keep clean without awkward Asian fullwidth dots mid-verse
        } else if c == '　' {
            out.push(' ');
        } else {
            out.push(c);
        }
        i += 1;
    }

    clean_spaces(&out)
}

fn parse_gtx_rm_response(root: &Value) -> Option<String> {
    let outer = root.get(0)?.as_array()?;
    let mut parts = Vec::new();
    for seg in outer {
        if let Some(s) = seg.get(3).and_then(|v| v.as_str()) {
            let trimmed = s.trim();
            if !trimmed.is_empty() {
                parts.push(trimmed.to_string());
            }
        }
    }
    if parts.is_empty() {
        None
    } else {
        Some(normalize_macrons(&parts.join(" ")))
    }
}

async fn fetch_single_gtx_romanized(client: &reqwest::Client, text: &str) -> Option<String> {
    for endpoint in TRANSLIT_ENDPOINTS {
        let Ok(resp) = client
            .get(*endpoint)
            .query(&[("q", text)])
            .timeout(Duration::from_secs(7))
            .header(
                "User-Agent",
                "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36",
            )
            .send()
            .await
        else {
            continue;
        };
        if !resp.status().is_success() {
            continue;
        }
        let Ok(root) = resp.json::<Value>().await else {
            continue;
        };
        if let Some(parsed) = parse_gtx_rm_response(&root) {
            return Some(parsed);
        }
    }
    None
}

async fn batch_romanize_cjk_lines(
    client: &reqwest::Client,
    unique_lines: &[String],
) -> HashMap<String, String> {
    let mut map = HashMap::new();
    if unique_lines.is_empty() {
        return map;
    }

    // Batch 8 unique CJK lines at a time with " | " delimiter over GET
    let mut fallback_singles: Vec<String> = Vec::new();
    for chunk in unique_lines.chunks(8) {
        if chunk.iter().any(|l| l.contains('|')) {
            fallback_singles.extend(chunk.iter().cloned());
            continue;
        }
        let joined = chunk.join(" | ");
        if let Some(joined_rom) = fetch_single_gtx_romanized(client, &joined).await {
            let split_parts: Vec<&str> = joined_rom.split('|').collect();
            if split_parts.len() == chunk.len() {
                for (orig, rom) in chunk.iter().zip(split_parts.into_iter()) {
                    let clean = clean_spaces(rom);
                    if !clean.is_empty() {
                        map.insert(orig.clone(), clean);
                        continue;
                    }
                    fallback_singles.push(orig.clone());
                }
                continue;
            }
        }
        fallback_singles.extend(chunk.iter().cloned());
    }

    if !fallback_singles.is_empty() {
        let single_results: Vec<(String, Option<String>)> = stream::iter(fallback_singles)
            .map(|line| async move {
                let res = fetch_single_gtx_romanized(client, &line).await;
                (line, res)
            })
            .buffer_unordered(2)
            .collect()
            .await;

        for (orig, maybe_rom) in single_results {
            if let Some(rom) = maybe_rom {
                let clean = clean_spaces(&rom);
                if !clean.is_empty() {
                    map.insert(orig, clean);
                }
            }
        }
    }

    map
}

pub fn distribute_romanized_to_words(word_texts: &[String], line_rom: &str) -> Vec<String> {
    let n = word_texts.len();
    if n == 0 {
        return Vec::new();
    }
    let rom_tokens: Vec<&str> = line_rom.split_whitespace().collect();
    if rom_tokens.is_empty() {
        return word_texts.to_vec();
    }
    if n == 1 {
        return vec![rom_tokens.join(" ")];
    }

    let weights: Vec<usize> = word_texts
        .iter()
        .map(|w| {
            let chars = w.chars().filter(|c| !c.is_whitespace()).count();
            chars.max(1)
        })
        .collect();
    let total_weight: usize = weights.iter().sum();

    let mut out = vec![String::new(); n];
    if rom_tokens.len() >= n {
        // Assign proportional non-empty slices of rom_tokens across each word
        let mut cursor = 0usize;
        let mut cum_weight = 0usize;
        for i in 0..n {
            cum_weight += weights[i];
            let target_end = if i == n - 1 {
                rom_tokens.len()
            } else {
                let raw_end =
                    ((cum_weight as f64 / total_weight as f64) * rom_tokens.len() as f64).round()
                        as usize;
                raw_end
                    .max(cursor + 1)
                    .min(rom_tokens.len() - (n - 1 - i))
            };
            let slice = &rom_tokens[cursor..target_end];
            let mut text = slice.join(" ");
            if word_texts[i].ends_with(char::is_whitespace) && !text.is_empty() {
                text.push(' ');
            }
            out[i] = text;
            cursor = target_end;
        }
    } else {
        // Fewer romanized tokens than synced words/syllables: map token start indices smoothly
        for (ti, tok) in rom_tokens.iter().enumerate() {
            let idx = (ti * n) / rom_tokens.len();
            if !out[idx].is_empty() {
                out[idx].push(' ');
            }
            out[idx].push_str(tok);
        }
        // Fill empty syllable slots using offline fallback for Kana/Hangul/Latin syllables
        for i in 0..n {
            if out[i].is_empty() {
                let w_rom = romanize_offline(&word_texts[i]);
                out[i] = if w_rom.is_empty() {
                    String::from("·")
                } else {
                    w_rom
                };
            } else if word_texts[i].ends_with(char::is_whitespace) {
                out[i].push(' ');
            }
        }
    }
    out
}

pub async fn populate_lyrics_transliteration(client: &reqwest::Client, lyrics: &mut LyricsTrack) {
    if lyrics.lines.is_empty() {
        return;
    }

    // Gather unique CJK lines that need context-aware Kanji/Hanzi readings
    let mut cjk_lines: Vec<String> = Vec::new();
    for line in &lyrics.lines {
        let trimmed = line.text.trim();
        if !trimmed.is_empty()
            && contains_cjk_ideographs(trimmed)
            && !cjk_lines.iter().any(|x| x == trimmed)
        {
            cjk_lines.push(trimmed.to_string());
        }
    }

    let cjk_map = batch_romanize_cjk_lines(client, &cjk_lines).await;

    for line in &mut lyrics.lines {
        if !contains_non_latin(&line.text) {
            continue;
        }
        let trimmed = line.text.trim();
        let line_rom = if contains_cjk_ideographs(trimmed) {
            cjk_map
                .get(trimmed)
                .cloned()
                .unwrap_or_else(|| romanize_offline(trimmed))
        } else {
            romanize_offline(trimmed)
        };
        if !line_rom.is_empty() {
            line.romanized = Some(line_rom.clone());
        }

        if !line.words.is_empty() {
            let all_non_cjk = line
                .words
                .iter()
                .all(|w| !contains_cjk_ideographs(&w.text));
            if all_non_cjk {
                for w in &mut line.words {
                    if contains_non_latin(&w.text) {
                        let had_trailing_space = w.text.ends_with(char::is_whitespace);
                        let mut wr = romanize_offline(&w.text);
                        if had_trailing_space && !wr.is_empty() {
                            wr.push(' ');
                        }
                        w.romanized = Some(wr);
                    }
                }
            } else {
                let raw_words: Vec<String> = line.words.iter().map(|w| w.text.clone()).collect();
                let aligned = distribute_romanized_to_words(&raw_words, &line_rom);
                for (w, rom) in line.words.iter_mut().zip(aligned.into_iter()) {
                    w.romanized = Some(rom);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_non_latin_scripts() {
        assert!(contains_non_latin("死ぬのがいいわ"));
        assert!(contains_non_latin("사랑해"));
        assert!(contains_non_latin("तुम ही हो"));
        assert!(contains_non_latin("Привет мир"));
        assert!(!contains_non_latin("Golden hour — JVKE (Vol. 1)"));
        assert!(!contains_non_latin("Café del Mar"));
    }

    #[test]
    fn romanizes_korean_hangul_offline() {
        assert_eq!(romanize_offline("사랑해"), "saranghae");
        assert_eq!(romanize_offline("안녕하세요"), "annyeonghaseyo");
    }

    #[test]
    fn romanizes_japanese_kana_offline() {
        assert_eq!(romanize_offline("かがみ"), "kagami");
        assert_eq!(romanize_offline("きっと"), "kitto");
        assert_eq!(romanize_offline("しゃしん"), "shashin");
    }

    #[test]
    fn romanizes_hindi_devanagari_offline() {
        assert_eq!(romanize_offline("तुम ही हो"), "tum hi ho");
        assert_eq!(romanize_offline("दिल"), "dil");
    }

    #[test]
    fn distributes_line_romanization_across_words() {
        let words = vec![
            String::from("死ぬ "),
            String::from("の "),
            String::from("が "),
            String::from("いい "),
            String::from("わ"),
        ];
        let distributed = distribute_romanized_to_words(&words, "shinu no ga ii wa");
        assert_eq!(distributed.len(), 5);
        assert_eq!(distributed[0].trim(), "shinu");
        assert_eq!(distributed[4].trim(), "wa");
    }

    #[test]
    fn re_transliterates_when_cached_romanization_still_contains_kanji() {
        let tr = crate::models::LyricsTrack {
            track_id: String::from("1"),
            sync_mode: String::from("word"),
            source: String::from("BetterLyrics"),
            lines: vec![crate::models::LyricLine {
                start_ms: 0,
                end_ms: 2000,
                text: String::from("響めき 煌めきと君も"),
                romanized: Some(String::from("響meki 煌mekito君mo")),
                words: vec![],
                is_word_synced: false,
            }],
        };
        assert!(lyrics_need_transliteration(&tr));
    }

    #[test]
    #[ignore]
    fn live_diagnose_gtx_translit_reqwest() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        let client = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(10))
            .build()
            .unwrap();
        rt.block_on(async {
            let mut tr = crate::models::LyricsTrack {
                track_id: String::from("night_dancer"),
                sync_mode: String::from("word"),
                source: String::from("BetterLyrics"),
                lines: vec![
                    crate::models::LyricLine {
                        start_ms: 0,
                        end_ms: 3000,
                        text: String::from("どうでもいいような 夜だけど"),
                        romanized: None,
                        words: vec![
                            crate::models::LyricWord {
                                text: String::from("どうでもいいような "),
                                romanized: None,
                                start_ms: 0,
                                end_ms: 1500,
                            },
                            crate::models::LyricWord {
                                text: String::from("夜だけど"),
                                romanized: None,
                                start_ms: 1500,
                                end_ms: 3000,
                            },
                        ],
                        is_word_synced: true,
                    },
                    crate::models::LyricLine {
                        start_ms: 3000,
                        end_ms: 6000,
                        text: String::from("響めき 煌めきと君も"),
                        romanized: None,
                        words: vec![],
                        is_word_synced: false,
                    },
                ],
            };
            populate_lyrics_transliteration(&client, &mut tr).await;
            let l0 = tr.lines[0].romanized.as_deref().unwrap_or("");
            let l1 = tr.lines[1].romanized.as_deref().unwrap_or("");
            println!("Line 0 => {l0}");
            println!("Line 1 => {l1}");
            println!(
                "Words 0 => {:?}",
                tr.lines[0]
                    .words
                    .iter()
                    .map(|w| w.romanized.as_deref().unwrap_or(""))
                    .collect::<Vec<_>>()
            );
            assert!(!contains_non_latin(l0), "Expected zero Kanji in {l0}");
            assert!(!contains_non_latin(l1), "Expected zero Kanji in {l1}");
        });
    }
}
