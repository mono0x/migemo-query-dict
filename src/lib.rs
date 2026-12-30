use std::collections::{BTreeMap, HashSet};
use std::error::Error;
use std::fs;
use std::io::Read;

type Result<T> = std::result::Result<T, Box<dyn Error>>;
type Entries = Vec<(String, String)>;

pub const MAX_UNIDIC_COST: i32 = 8_500;
pub const MAX_MOZC_COST: i32 = 5_000;

fn is_kanji(c: char) -> bool {
    matches!(c, '々' | '〇' | '㐀'..='䶿' | '一'..='鿿' | '豈'..='﫿' | '\u{20000}'..='\u{323af}')
}

fn add_japanese(entries: &mut Entries, reading: &str, word: &str) {
    if reading.is_empty() || !word.chars().any(is_kanji) {
        return;
    }
    let mut key = String::new();
    for c in reading.chars() {
        key.push(match c {
            'ぁ'..='ゖ' | 'ー' => c,
            'ァ'..='ヶ' => char::from_u32(c as u32 - 0x60).unwrap(),
            _ => return,
        });
    }
    entries.push((key, word.to_owned()));
}

fn is_katakana(word: &str) -> bool {
    word.chars().any(|c| matches!(c, 'ァ'..='ヶ'))
        && word.chars().all(|c| matches!(c, 'ァ'..='ヶ' | 'ー' | '・'))
}

fn is_english(word: &str) -> bool {
    word.bytes()
        .all(|c| c.is_ascii_alphabetic() || matches!(c, b'-' | b'\''))
        && word.bytes().any(|c| c.is_ascii_alphabetic())
}

fn unidic(input: impl Read, max_cost: i32, entries: &mut Entries) -> Result<()> {
    for row in csv::ReaderBuilder::new()
        .has_headers(false)
        .from_reader(input)
        .records()
    {
        let row = row?;
        if row.len() != 21 {
            return Err("invalid UniDic record".into());
        }
        if row[3].parse::<i32>()? <= max_cost {
            let surface = &row[0];
            add_japanese(entries, &row[13], surface);
            if surface == &row[14] {
                add_japanese(entries, &row[10], surface);
            }
        }
        if let Some((kana, spelling)) = row[11].split_once('-')
            && is_english(spelling)
            && is_katakana(kana)
        {
            let surface = &row[0];
            if is_katakana(surface)
                && (surface.strip_suffix('ー') == Some(kana)
                    || kana.strip_suffix('ー') == Some(surface))
            {
                entries.push((spelling.to_ascii_lowercase(), surface.to_owned()));
            }
            entries.push((spelling.to_ascii_lowercase(), kana.to_owned()));
        }
    }
    Ok(())
}

fn mozc(input: impl Read, max_cost: i32, entries: &mut Entries) -> Result<()> {
    let mut rows = csv::ReaderBuilder::new()
        .has_headers(false)
        .delimiter(b'\t')
        .quoting(false)
        .flexible(true)
        .from_reader(input);
    for row in rows.records() {
        let row = row?;
        let surface = row.get(4).ok_or("missing Mozc surface")?;
        if row[3].parse::<i32>()? <= max_cost {
            add_japanese(entries, &row[0], surface);
        }
    }
    Ok(())
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SingleKanji {
    None,
    Missing,
    All,
}

fn single_kanji(input: &str, mode: SingleKanji, entries: &mut Entries) -> Result<()> {
    let existing: HashSet<char> = entries
        .iter()
        .filter_map(|(_, word)| {
            let mut chars = word.chars();
            let first = chars.next()?;
            chars.next().is_none().then_some(first)
        })
        .collect();
    for line in input.lines() {
        let (reading, candidates) = line.split_once('\t').ok_or("invalid single kanji record")?;
        if !candidates.chars().all(is_kanji) {
            continue;
        }
        for kanji in candidates.chars() {
            if mode == SingleKanji::All || !existing.contains(&kanji) {
                add_japanese(entries, reading, &kanji.to_string());
            }
        }
    }
    Ok(())
}

#[derive(Default)]
struct Variants {
    spellings: Vec<String>,
    kana: Vec<String>,
}

fn sudachi(input: impl Read, entries: &mut Entries) -> Result<()> {
    let mut groups = BTreeMap::new();
    for row in csv::ReaderBuilder::new()
        .has_headers(false)
        .from_reader(input)
        .records()
    {
        let row = row?;
        if row.len() != 11 {
            return Err("invalid Sudachi synonym record".into());
        }
        if &row[2] == "2" || &row[4] == "4" || &row[6] == "3" {
            continue;
        }
        let key = [&row[0], &row[3], &row[4], &row[5]].map(str::to_owned);
        let variants = groups.entry(key).or_insert_with(Variants::default);
        let word = &row[8];
        if &row[2] != "1" && is_english(word) {
            variants.spellings.push(word.to_ascii_lowercase());
        } else if is_katakana(word) {
            variants.kana.push(word.to_owned());
        }
    }
    for variants in groups.into_values() {
        for spelling in variants.spellings {
            for kana in &variants.kana {
                entries.push((spelling.clone(), kana.clone()));
            }
        }
    }
    Ok(())
}

pub fn build(unidic_cost: i32, mozc_cost: i32, mode: SingleKanji) -> Result<Vec<u8>> {
    let mut entries = Vec::new();
    unidic(fs::File::open("data/lex.csv")?, unidic_cost, &mut entries)?;
    for i in 0..10 {
        mozc(
            fs::File::open(format!("data/mozc/dictionary0{i}.txt"))?,
            mozc_cost,
            &mut entries,
        )?;
    }
    if mode != SingleKanji::None {
        single_kanji(
            &fs::read_to_string("data/mozc/single_kanji.tsv")?,
            mode,
            &mut entries,
        )?;
    }
    sudachi(fs::File::open("data/synonyms.txt")?, &mut entries)?;
    entries.sort_unstable();
    entries.dedup();
    let english = entries.iter().filter(|(key, _)| key.is_ascii()).count();
    eprintln!(
        "{} Japanese, {english} English entries",
        entries.len() - english
    );

    let mut bytes = Vec::new();
    migemo_query_builder::write_dictionary(&mut bytes, entries)?;
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skips_mixed_candidates_and_unsupported_readings() -> Result<()> {
        let mut entries = Vec::new();
        let input = "うまる\t生る\nねえさん\t姉さん\nひろめる\t拡める\nめぐみ\t恵み恩慈潤\nはｎ\t判\nびん(表外)\t民";
        single_kanji(input, SingleKanji::All, &mut entries)?;
        assert!(entries.is_empty());
        Ok(())
    }

    #[test]
    fn keeps_all_readings_only_for_missing_characters() -> Result<()> {
        let mut entries = vec![
            ("りゅう".into(), "龍".into()),
            ("たつどし".into(), "辰年".into()),
        ];
        single_kanji("たつ\t辰龍\nしん\t辰", SingleKanji::Missing, &mut entries)?;
        assert_eq!(
            &entries[2..],
            [("たつ".into(), "辰".into()), ("しん".into(), "辰".into())]
        );
        Ok(())
    }

    #[test]
    fn reads_spelling_from_lemma() -> Result<()> {
        let input = "ドッグス,1,1,0,名詞,普通名詞,一般,*,*,*,ドッグ,ドッグ-dog,ドッグス,ドッグス,ドッグス,ドッグス,外,*,*,*,*";
        let mut entries = Vec::new();
        unidic(input.as_bytes(), -1, &mut entries)?;
        assert_eq!(entries, [("dog".into(), "ドッグ".into())]);
        Ok(())
    }

    #[test]
    fn includes_attested_long_vowel_variants_even_above_cost_limit() -> Result<()> {
        let input = "ユーザ,1,1,9500,名詞,普通名詞,一般,*,*,*,ユーザー,ユーザー-user,ユーザ,ユーザ,ユーザ,ユーザ,外,*,*,*,*";
        let mut entries = Vec::new();
        unidic(input.as_bytes(), 8500, &mut entries)?;
        assert_eq!(
            entries,
            [
                ("user".into(), "ユーザ".into()),
                ("user".into(), "ユーザー".into())
            ]
        );
        Ok(())
    }

    #[test]
    fn unidic_cost_limit_applies_to_both_japanese_readings() -> Result<()> {
        let input = "東京,1,1,8500,名詞,固有名詞,地名,一般,*,*,トウキョウ,トウキョウ,東京,トーキョー,東京,トーキョー,固,*,*,*,*";
        let mut entries = Vec::new();
        unidic(input.as_bytes(), 8499, &mut entries)?;
        assert!(entries.is_empty());
        unidic(input.as_bytes(), 8500, &mut entries)?;
        assert_eq!(
            entries,
            [
                ("とーきょー".into(), "東京".into()),
                ("とうきょう".into(), "東京".into())
            ]
        );
        Ok(())
    }

    #[test]
    fn conjugated_word_uses_surface_pronunciation() -> Result<()> {
        let input = "走っ,1,1,0,動詞,一般,*,*,五段-ラ行,連用形,ハシル,走る,走っ,ハシッ,走る,ハシル,和,*,*,*,*";
        let mut entries = Vec::new();
        unidic(input.as_bytes(), i32::MAX, &mut entries)?;
        assert_eq!(entries, [("はしっ".into(), "走っ".into())]);
        Ok(())
    }

    #[test]
    fn mozc_applies_cost_limit_to_all_parts_of_speech() -> Result<()> {
        let mut entries = Vec::new();
        let input = "とうきょう\t1927\t1927\t5001\t東京
けんさく\t1851\t1851\t5001\t検索
とうきょう\t1927\t1927\t5000\t東京";
        mozc(input.as_bytes(), MAX_MOZC_COST, &mut entries)?;
        assert_eq!(entries, [("とうきょう".into(), "東京".into())]);
        Ok(())
    }

    #[test]
    fn mozc_keeps_long_vowels_and_skips_unsupported_readings() -> Result<()> {
        let mut entries = Vec::new();
        mozc(
            "こーひー\t1\t1\t0\t珈琲\nあ・い\t1\t1\t0\t愛\textra".as_bytes(),
            MAX_MOZC_COST,
            &mut entries,
        )?;
        assert_eq!(entries, [("こーひー".into(), "珈琲".into())]);
        Ok(())
    }

    #[test]
    fn pairs_english_spellings_regardless_of_variant_type() -> Result<()> {
        let input = "1,1,0,1,0,0,0,(),Firefox,,
1,1,0,1,0,0,2,(),ファイアフォックス,,
2,1,0,1,0,0,0,(),コーヒー,,
2,1,0,1,0,0,2,(),coffee,,
2,1,0,1,0,0,3,(),cofee,,";
        let mut entries = Vec::new();
        sudachi(input.as_bytes(), &mut entries)?;
        assert_eq!(
            entries,
            [
                ("firefox".into(), "ファイアフォックス".into()),
                ("coffee".into(), "コーヒー".into())
            ]
        );
        Ok(())
    }

    #[test]
    fn pairs_only_active_variants_of_the_same_form() -> Result<()> {
        let input = "1,1,0,1,0,0,1,(),Coffee,,
1,1,0,1,0,0,0,(),コーヒー,,
1,1,0,2,0,0,0,(),カフェ,,
1,1,0,1,0,2,0,(),コヒ,,
1,1,2,1,0,0,0,(),コヒー,,
1,1,0,1,0,0,3,(),コピー,,
1,1,1,1,0,0,1,(),cafe,,";
        let mut entries = Vec::new();
        sudachi(input.as_bytes(), &mut entries)?;
        assert_eq!(entries, [("coffee".into(), "コーヒー".into())]);
        Ok(())
    }
}
