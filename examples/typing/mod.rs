use migemo_query::Dictionary;
use std::{collections::BTreeMap, error::Error, fs};

fn romaji(reading: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for c in reading.chars() {
        if matches!(c, 'ャ' | 'ュ' | 'ョ' | 'ィ') {
            let previous = parts.pop().unwrap();
            let stem = match previous {
                "shi" => "sh",
                "chi" => "ch",
                "ji" => "j",
                "te" => "th",
                "ki" => "ky",
                "gi" => "gy",
                "ni" => "ny",
                "hi" => "hy",
                "bi" => "by",
                "pi" => "py",
                "mi" => "my",
                "ri" => "ry",
                _ => panic!("unsupported combination in {reading}"),
            };
            parts.push(stem);
            parts.push(match c {
                'ャ' => "a",
                'ュ' => "u",
                'ョ' => "o",
                _ => "i",
            });
            continue;
        }
        let index = "アイウエオカキクケコサシスセソタチツテトナニヌネノハヒフヘホマミムメモヤユヨラリルレロワヲンガギグゲゴザジズゼゾダヂヅデドバビブベボパピプペポッー"
            .chars().position(|x| x==c).unwrap();
        parts.push("a i u e o ka ki ku ke ko sa shi su se so ta chi tsu te to na ni nu ne no ha hi fu he ho ma mi mu me mo ya yu yo ra ri ru re ro wa wo n ga gi gu ge go za ji zu ze zo da di du de do ba bi bu be bo pa pi pu pe po xtu -"
            .split_ascii_whitespace().nth(index).unwrap());
    }
    let mut result = String::new();
    for (i, &part) in parts.iter().enumerate() {
        let next = parts.get(i + 1).and_then(|s| s.chars().next());
        match (part, next) {
            ("n", Some(c)) if "aiueoyn".contains(c) => result.push_str("n'"),
            ("xtu", Some(c)) if !"aiueon-".contains(c) => result.push(c),
            _ => result.push_str(part),
        }
    }
    result
}

fn katakana(text: &str) -> String {
    text.chars()
        .map(|c| char::from_u32(c as u32 + 0x60).unwrap())
        .collect()
}

fn spelling(word: &str, base: &str, pronunciation: &str, base_reading: &str) -> String {
    if word == base {
        return base_reading.to_owned();
    }
    let stem = base.trim_end_matches(|c| ('ぁ'..='ゖ').contains(&c));
    let Some(suffix) = word.strip_prefix(stem) else {
        return pronunciation.to_owned();
    };
    let Some(root) = base_reading.strip_suffix(&katakana(&base[stem.len()..])) else {
        return pronunciation.to_owned();
    };
    let candidate = format!("{root}{}", katakana(suffix));
    if candidate.chars().count() == pronunciation.chars().count()
        && candidate
            .chars()
            .zip(pronunciation.chars())
            .all(|(kana, sound)| {
                kana == sound
                    || sound == 'ー'
                    || matches!((kana, sound), ('ヅ', 'ズ') | ('ヂ', 'ジ'))
            })
    {
        candidate
    } else {
        pronunciation.to_owned()
    }
}

struct Target {
    base_form: bool,
    sentence: usize,
    offset: usize,
    reading: String,
    keys: String,
}

fn corpus<'a>(source: &'a str, empty: &Dictionary) -> (Vec<&'a str>, Vec<Target>) {
    let mut sentences = Vec::new();
    let mut targets = Vec::new();
    let mut rest = "";
    for line in source.lines() {
        if let Some(text) = line.strip_prefix("# text = ") {
            assert!(rest.is_empty());
            sentences.push(text);
            rest = text;
        } else if line.starts_with(|c: char| c.is_ascii_digit()) {
            let word = line.split('\t').nth(1).unwrap();
            let offset = sentences.last().unwrap().len() - rest.len();
            rest = rest.strip_prefix(word).unwrap().trim_start();
            if !word.chars().any(|c| ('一'..='鿿').contains(&c)) {
                continue;
            }
            let fields: Vec<_> = line
                .split_once("UnidicInfo=")
                .unwrap()
                .1
                .split('|')
                .next()
                .unwrap()
                .split(',')
                .collect();
            assert_eq!(word, fields[2]);
            let reading = spelling(word, fields[3], fields[4], fields[7]);
            let keys = romaji(&reading);
            assert_eq!(
                empty.query_longest(&keys).find(&reading),
                Some(0..reading.len()),
                "{word} {keys} {reading}"
            );
            targets.push(Target {
                sentence: sentences.len() - 1,
                offset,
                reading,
                base_form: word == fields[3],
                keys,
            });
        }
    }
    assert!(rest.is_empty());
    (sentences, targets)
}

#[derive(Default)]
struct Outcome {
    reached: bool,
    ten_in_three: bool,
    five: Option<usize>,
    unique: bool,
    last: bool,
}

#[derive(Default)]
struct Matches {
    correct: usize,
    scored: usize,
    total: usize,
}

type Precision = [Matches; 5];

fn evaluate_size(
    dict: &Dictionary,
    empty: &Dictionary,
    sentences: &[&str],
    targets: &[Target],
    size: usize,
) -> (Vec<Outcome>, Precision) {
    let mut inputs = BTreeMap::new();
    let mut offsets = vec![BTreeMap::new(); sentences.len()];
    for (id, t) in targets.iter().enumerate() {
        offsets[t.sentence].insert(t.offset, id);
        for n in 1..=t.keys.len() {
            inputs
                .entry(&t.keys[..n])
                .or_insert_with(BTreeMap::new)
                .entry(t.sentence / size)
                .or_insert_with(Vec::new)
                .push(id);
        }
    }
    let mut outcomes: Vec<_> = (0..targets.len()).map(|_| Outcome::default()).collect();
    let mut precision = Precision::default();
    for (input, documents) in inputs {
        let query = dict.query(input);
        let correct = empty.query(input);
        let n = input.len();
        for (doc, ids) in documents {
            let mut matches = 0;
            let mut found = Vec::new();
            for i in doc * size..((doc + 1) * size).min(sentences.len()) {
                for range in query.find_iter(sentences[i]) {
                    matches += 1;
                    if let Some(&id) = offsets[i].get(&range.start) {
                        found.push(id);
                        if n <= 5 {
                            let counts = &mut precision[n - 1];
                            counts.scored += 1;
                            if correct.match_prefix(targets[id].reading.chars()).is_some() {
                                counts.correct += 1;
                            }
                        }
                    }
                }
            }
            if n <= 5 {
                precision[n - 1].total += matches;
            }
            for id in ids {
                if !found.contains(&id) {
                    continue;
                }
                let o = &mut outcomes[id];
                o.reached = true;
                o.ten_in_three |= n <= 3 && matches <= 10;
                if matches <= 5 {
                    o.five.get_or_insert(n);
                }
                o.unique |= matches == 1;
                o.last |= n == targets[id].keys.len();
            }
        }
    }
    (outcomes, precision)
}

fn report(name: &str, sample: &str, size: usize, outcomes: &[Outcome], precision: Precision) {
    let mut keys: Vec<_> = outcomes.iter().filter_map(|o| o.five).collect();
    keys.sort_unstable();
    let quantile = |p: usize| {
        if keys.is_empty() {
            String::new()
        } else {
            keys[(keys.len() * p).div_ceil(100) - 1].to_string()
        }
    };
    print!(
        "{name},{sample},{size},{},{},{},{},{},{},{},{}",
        outcomes.len(),
        outcomes.iter().filter(|o| o.reached).count(),
        outcomes.iter().filter(|o| o.last).count(),
        outcomes.iter().filter(|o| o.ten_in_three).count(),
        keys.len(),
        quantile(50),
        quantile(90),
        outcomes.iter().filter(|o| o.unique).count()
    );
    for counts in precision {
        print!(",{},{},{}", counts.correct, counts.scored, counts.total);
    }
    println!();
}

pub fn evaluate(name: &str, bytes: Vec<u8>, _: bool) -> Result<(), Box<dyn Error>> {
    let dict = Dictionary::from_bytes(&bytes)?;
    let mut raw = Vec::new();
    migemo_query_builder::write_dictionary(&mut raw, std::iter::empty::<(&str, &str)>())?;
    let empty = Dictionary::from_bytes(&raw)?;
    let source = fs::read_to_string("data/bench/dev")?;
    let (sentences, mut targets) = corpus(&source, &empty);
    if name == "empty" {
        println!(
            "name,sample,sentences,targets,reached,final,ten_by_three,five,p50,p90,unique,correct1,hits1,total1,correct2,hits2,total2,correct3,hits3,total3,correct4,hits4,total4,correct5,hits5,total5"
        );
    }
    for sample in ["all", "base"] {
        if sample == "base" {
            targets.retain(|t| t.base_form);
        }
        for size in [20, 100] {
            let (outcomes, precision) = evaluate_size(&dict, &empty, &sentences, &targets, size);
            report(name, sample, size, &outcomes, precision);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dictionary(entries: &[(&str, &str)]) -> Dictionary {
        let mut bytes = Vec::new();
        migemo_query_builder::write_dictionary(&mut bytes, entries.iter().copied()).unwrap();
        Dictionary::from_bytes(&bytes).unwrap()
    }

    #[test]
    fn restores_spelling_without_changing_irregular_stems() {
        assert_eq!(
            spelling("大きく", "大きい", "オーキク", "オオキイ"),
            "オオキク"
        );
        assert_eq!(spelling("続い", "続く", "ツズイ", "ツヅク"), "ツヅイ");
        assert_eq!(spelling("来", "来る", "キ", "クル"), "キ");
        assert_eq!(spelling("話", "話す", "ハナシ", "ハナス"), "ハナシ");
    }

    #[test]
    fn romanizes_partial_and_ambiguous_syllables() {
        for (reading, keys) in [
            ("ケンサク", "kensaku"),
            ("キョウ", "kyou"),
            ("ジッケイ", "jikkei"),
            ("ホンヤ", "hon'ya"),
            ("オモッ", "omoxtu"),
            ("コーヒー", "ko-hi-"),
        ] {
            assert_eq!(romaji(reading), keys);
        }
    }

    #[test]
    fn counts_all_matches_but_scores_only_annotated_starts() {
        let dict = dictionary(&[("かみ", "紙"), ("かわ", "川"), ("かみ", "川")]);
        let targets: Vec<_> = [(0, "カミ"), (3, "カワ")]
            .into_iter()
            .map(|(offset, reading)| Target {
                base_form: true,
                sentence: 0,
                offset,
                keys: romaji(reading),
                reading: reading.to_owned(),
            })
            .collect();
        let (outcomes, precision) =
            evaluate_size(&dict, &dictionary(&[]), &["紙川かかかか"], &targets, 1);
        assert_eq!(
            (
                precision[0].correct,
                precision[0].scored,
                precision[0].total
            ),
            (2, 2, 6)
        );
        assert_eq!(
            (
                precision[2].correct,
                precision[2].scored,
                precision[2].total
            ),
            (2, 3, 3)
        );
        assert_eq!(outcomes[0].five, Some(3));
        assert!(!outcomes[0].unique);
        assert!(outcomes[1].unique);
    }
}
