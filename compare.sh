#!/bin/sh
set -eu
cd "$(dirname "$0")"
mkdir -p data/bench
(
    cd data/bench
    fetch() {
        if [ ! -f "$1" ]; then
            curl -fsSL --retry 3 "$2" -o "$1.part"
            mv "$1.part" "$1"
        fi
    }
    fetch latest https://github.com/oguna/migemo-compact-dict-latest/releases/download/v0.2/migemo-compact-dict
    fetch yet.zip https://github.com/oguna/yet-another-migemo-dict/releases/download/v0.6/migemo-compact-dict.zip
    fetch gsd https://raw.githubusercontent.com/UniversalDependencies/UD_Japanese-GSD/r2.16/ja_gsd-ud-test.conllu
    fetch dev https://raw.githubusercontent.com/UniversalDependencies/UD_Japanese-GSD/r2.16/ja_gsd-ud-dev.conllu
    fetch ruby https://raw.githubusercontent.com/oguna/migemo-benchmark/c83461bc76a2be81aeddf8b1d583ebf1369236db/dataset/all_ruby.txt
    shasum -a 256 -c <<'HASHES' >&2
fa3ac240b33589222fcd40910ded2c1697374e01af14dc2bb5ddf683aa2e9a1a  latest
8c7e0dac0797d215ef4ff93370ab368bf347bb7a44b7f416614e9401cac84cc0  yet.zip
980d24fb9b245880454c088938b8417c13066b169b4f9246a060e2ef8be0c2ac  gsd
70d7a1dc63ebde902c42610be3b242d6d3a6017c12ade6fb4efca26565e189b7  ruby
1d53dd829cbb5ee1604746b2b2cf282ecf0922e6028dc95f9d19b0634c9625e2  dev
HASHES
    unzip -p yet.zip migemo-compact-dict > yet
)
cargo run --locked --release --example compare --features bench-simd -- "$@"
