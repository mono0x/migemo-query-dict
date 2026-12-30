#!/bin/sh
set -eu
cd "$(dirname "$0")"
mkdir -p data/mozc dist
(
    cd data
    fetch() {
        if [ ! -f "$1" ]; then
            curl -fsSL --retry 3 "$2" -o "$1.part"
            mv "$1.part" "$1"
        fi
    }

    fetch unidic.zip https://clrd.ninjal.ac.jp/unidic_archive/cwj/2.1.2/unidic-mecab-2.1.2_src.zip
    mozc=https://raw.githubusercontent.com/google/mozc/83e3c2bc7dd937cdfaeefc12dffce68a1e4a58bb
    fetch mozc/LICENSE "$mozc/LICENSE"
    fetch mozc/single_kanji.tsv "$mozc/src/data/single_kanji/single_kanji.tsv"
    for i in 0 1 2 3 4 5 6 7 8 9; do
        file=dictionary0$i.txt
        fetch "mozc/$file" "$mozc/src/data/dictionary_oss/$file"
    done
    sudachi=https://raw.githubusercontent.com/WorksApplications/SudachiDict/830bf9e1313f6f75235ba87ee041e144dbcad8c1
    fetch synonyms.txt "$sudachi/src/main/text/synonyms.txt"
    fetch LICENSE-2.0.txt "$sudachi/LICENSE-2.0.txt"

    shasum -a 256 -c ../SHA256SUMS
    unzip -p unidic.zip '*/lex.csv' > lex.csv
    unzip -p unidic.zip '*/BSD' > ../dist/UniDic-BSD.txt
    cp mozc/LICENSE ../dist/Mozc-LICENSE.txt
    cp LICENSE-2.0.txt ../dist/
)
cp SOURCES.md dist/
cargo run --locked --release
