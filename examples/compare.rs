use migemo_query::Dictionary;
use migemo_query_dict::{SingleKanji, build};
use std::{
    collections::BTreeSet, error::Error, fs, hint::black_box, process::Command, time::Instant,
};

type Cases = BTreeSet<(String, String)>;

fn add_case(cases: &mut Cases, word: &str, reading: &str) {
    if !word.chars().any(|c| ('一'..='鿿').contains(&c))
        || reading.is_empty()
        || !reading.chars().all(|c| matches!(c, 'ァ'..='ヶ' | 'ー'))
    {
        return;
    }
    let key = reading
        .chars()
        .map(|c| {
            if c == 'ー' {
                c
            } else {
                char::from_u32(c as u32 - 0x60).unwrap()
            }
        })
        .collect();
    cases.insert((key, word.to_owned()));
}

fn corpus(source: &str) -> (String, Cases, Cases, Cases, Cases) {
    let mut proper = Cases::new();
    let mut compounds = Cases::new();
    let mut text = String::new();
    let mut base = Cases::new();
    let mut inflected = Cases::new();
    for line in source.lines() {
        if let Some(sentence) = line.strip_prefix("# text = ") {
            text.push_str(sentence);
            text.push('\n');
        }
        let Some((_, info)) = line.split_once("UnidicInfo=") else {
            continue;
        };
        let fields: Vec<_> = info.split('|').next().unwrap().split(',').collect();
        if fields.len() != 10 {
            continue;
        }
        add_case(&mut base, fields[3], fields[7]);
        if fields[2] != fields[3] {
            add_case(&mut inflected, fields[2], fields[4]);
        }
        if line
            .split('\t')
            .nth(4)
            .is_some_and(|pos| pos.starts_with("名詞-固有名詞"))
        {
            add_case(&mut proper, fields[3], fields[7]);
        }
        if line.contains("LUWBILabel=I|LUWPOS=名詞") {
            add_case(&mut compounds, fields[9], fields[8]);
        }
    }
    (text, base, inflected, proper, compounds)
}

fn median_us<T>(mut run: impl FnMut() -> T) -> f64 {
    black_box(run());
    let mut times = [0.; 7];
    for time in &mut times {
        let start = Instant::now();
        let mut n = 0;
        while start.elapsed().as_millis() < 12 {
            black_box(run());
            n += 1;
        }
        *time = start.elapsed().as_secs_f64() * 1e6 / n as f64;
    }
    times.sort_by(f64::total_cmp);
    times[3]
}

fn main() -> Result<(), Box<dyn Error>> {
    let typing = std::env::args().nth(1).as_deref() == Some("--typing");
    if typing {
        return dictionaries(typing::evaluate);
    }
    let ruby = fs::read_to_string("data/bench/ruby")?;
    let ruby: Vec<_> = ruby.lines().collect();
    assert_eq!(ruby.len(), 15473);
    let (text, base, inflected, proper, compounds) = corpus(&fs::read_to_string("data/bench/gsd")?);
    eprintln!(
        "{} bytes, {} base, {} inflected, {} proper, {} longer nouns",
        text.len(),
        base.len(),
        inflected.len(),
        proper.len(),
        compounds.len()
    );
    println!(
        "name,bytes,gzip_bytes,load_ms,short_us,long_us,scan_us,base,inflected,base_prefix,inflected_prefix,english,dog_matches_dog,dog_matches_dock,long_vowel,short_matches,base_shortest,short_longest_matches,ruby_ms,proper,long_nouns"
    );
    let measure = |name: &str, bytes: Vec<u8>, save: bool| -> Result<(), Box<dyn Error>> {
        let dict = Dictionary::from_bytes(&bytes)?;
        let path = format!("data/bench/{name}.dict");
        fs::write(&path, &bytes)?;
        let compressed = Command::new("gzip").args(["-nc6", &path]).output()?;
        if !compressed.status.success() {
            return Err("gzip failed".into());
        }
        if !save {
            fs::remove_file(&path)?;
        }
        let load = median_us(|| Dictionary::from_bytes(black_box(&bytes)).unwrap());
        let short = ["s", "k", "a", "t", "ka", "to", "ke", "ni"];
        let long = [
            "ken", "kensa", "kensaku", "toukyou", "nihongo", "rust", "dog", "xyzzy",
        ];
        let expand = |inputs: &[&str]| {
            median_us(|| {
                for input in inputs {
                    black_box(dict.query(black_box(input)));
                }
            }) / inputs.len() as f64
        };
        let ruby_ms = expand(&ruby) * ruby.len() as f64 / 1000.;
        let queries: Vec<_> = short.iter().chain(&long).map(|q| dict.query(q)).collect();
        let scan = median_us(|| {
            for q in &queries {
                black_box(q.find_iter(black_box(&text)).count());
            }
        }) / queries.len() as f64;
        let short_matches: usize = queries[..short.len()]
            .iter()
            .map(|q| q.find_iter(&text).count())
            .sum();
        let short_longest_matches: usize = short
            .iter()
            .map(|key| dict.query_longest(key).find_iter(&text).count())
            .sum();
        let base_shortest = base
            .iter()
            .filter(|(key, word)| dict.query(key).find(word) == Some(0..word.len()))
            .count();
        let hit = |key: &str, word: &str| dict.query_longest(key).find(word) == Some(0..word.len());
        let count = |cases: &Cases| {
            let mut full = 0;
            let mut prefix = 0;
            for (key, word) in cases {
                if let Some(range) = dict.query_longest(key).find(word)
                    && range.start == 0
                {
                    prefix += 1;
                    if range.end == word.len() {
                        full += 1;
                    }
                }
            }
            (full, prefix)
        };
        let (base_hits, base_prefix) = count(&base);
        let (inflected_hits, inflected_prefix) = count(&inflected);
        let english = [
            ("dog", "ドッグ"),
            ("dock", "ドック"),
            ("coffee", "コーヒー"),
            ("apple", "アップル"),
            ("computer", "コンピューター"),
            ("file", "ファイル"),
            ("server", "サーバー"),
            ("browser", "ブラウザー"),
            ("network", "ネットワーク"),
            ("software", "ソフトウェア"),
            ("keyboard", "キーボード"),
            ("database", "データベース"),
            ("cloud", "クラウド"),
            ("mouse", "マウス"),
            ("test", "テスト"),
            ("download", "ダウンロード"),
            ("user", "ユーザ"),
            ("user", "ユーザー"),
            ("folder", "フォルダ"),
            ("folder", "フォルダー"),
            ("directory", "ディレクトリ"),
            ("filter", "フィルタ"),
            ("memory", "メモリ"),
            ("printer", "プリンタ"),
            ("email", "イーメール"),
            ("interface", "インタフェース"),
            ("git", "ギット"),
            ("rust", "ラスト"),
        ];
        println!(
            "{name},{},{},{:.2},{:.1},{:.2},{:.1},{},{},{},{},{},{},{},{},{short_matches},{base_shortest},{short_longest_matches},{ruby_ms:.1},{},{}",
            bytes.len(),
            compressed.stdout.len(),
            load / 1000.,
            expand(&short),
            expand(&long),
            scan,
            base_hits,
            inflected_hits,
            base_prefix,
            inflected_prefix,
            english.iter().filter(|(k, w)| hit(k, w)).count(),
            hit("dog", "ドッグ"),
            hit("dog", "ドック"),
            hit("ko-hi-", "珈琲"),
            count(&proper).0,
            count(&compounds).0
        );
        Ok(())
    };
    dictionaries(measure)
}

mod typing;

fn dictionaries(
    measure: impl Fn(&str, Vec<u8>, bool) -> Result<(), Box<dyn Error>>,
) -> Result<(), Box<dyn Error>> {
    let mut empty = Vec::new();
    migemo_query_builder::write_dictionary(&mut empty, std::iter::empty::<(&str, &str)>())?;
    measure("empty", empty, false)?;
    let mut latest = fs::read("data/bench/latest")?;
    let count_offset = latest.len() - (223_732 + 1) * 4;
    assert_eq!(
        latest[count_offset..count_offset + 4],
        223_732u32.to_be_bytes()
    );
    assert!(latest.ends_with(&[0; 4]));
    latest.truncate(latest.len() - 4);
    latest[count_offset..count_offset + 4].copy_from_slice(&223_731u32.to_be_bytes());
    measure("latest-trimmed", latest, false)?;
    measure("yet", fs::read("data/bench/yet")?, false)?;
    let dist = build(
        migemo_query_dict::MAX_UNIDIC_COST,
        migemo_query_dict::MAX_MOZC_COST,
        SingleKanji::Missing,
    )?;
    if dist != fs::read("dist/migemo-compact-dict")? {
        return Err("outdated dictionary: run ./build.sh first".into());
    }
    measure("dist", dist, false)?;
    measure("8500-5000", build(8500, 5000, SingleKanji::None)?, true)?;
    measure("old", build(i32::MAX, 6000, SingleKanji::None)?, true)?;
    measure("8500-5000-all", build(8500, 5000, SingleKanji::All)?, true)?;
    for (u, m) in [
        (7000, 5000),
        (7500, 5000),
        (7500, 5500),
        (8000, 5000),
        (8500, 4500),
        (9000, 5000),
        (10000, 5000),
    ] {
        measure(
            &format!("{u}-{m}-kanji"),
            build(u, m, SingleKanji::Missing)?,
            true,
        )?;
    }
    Ok(())
}
