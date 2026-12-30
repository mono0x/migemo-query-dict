use migemo_query_dict::{MAX_MOZC_COST, MAX_UNIDIC_COST, SingleKanji, build};
use std::fs;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let bytes = build(MAX_UNIDIC_COST, MAX_MOZC_COST, SingleKanji::Missing)?;
    let dictionary = migemo_query::Dictionary::from_bytes(&bytes)?;
    for (query, word) in [
        ("shika", "叱"),
        ("user", "ユーザ"),
        ("folder", "フォルダ"),
        ("network", "ネットワーク"),
        ("dog", "ドッグ"),
        ("dock", "ドック"),
        ("kensaku", "検索"),
        ("ko-hi-", "珈琲"),
    ] {
        if dictionary.query(query).find(word) != Some(0..word.len()) {
            return Err(format!("failed lookup: {query} -> {word}").into());
        }
    }
    if dictionary.query("dog").is_match("ドック") {
        return Err("unexpected lookup: dog -> ドック".into());
    }
    fs::write("dist/migemo-compact-dict", bytes)?;
    Ok(())
}
