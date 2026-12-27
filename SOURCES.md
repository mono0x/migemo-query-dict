# migemo-compact-dict の出典

- [UniDic 2.1.2](https://clrd.ninjal.ac.jp/unidic_archive/cwj/2.1.2/unidic-mecab-2.1.2_src.zip) の `lex.csv` から、単語コストが 8,500 以下の漢字を含む語とその読みを抽出しました。原語の綴りとカタカナ表記にはコストの上限を設けていません。BSD を選択しています（UniDic-BSD.txt）。
- [Mozc](https://github.com/google/mozc/tree/83e3c2bc7dd937cdfaeefc12dffce68a1e4a58bb/src/data/dictionary_oss) の `dictionary00.txt` 〜 `dictionary09.txt` から、単語コストが 5,000 以下の漢字を含む語とその読みを抽出しました。[単漢字辞書](https://github.com/google/mozc/blob/83e3c2bc7dd937cdfaeefc12dffce68a1e4a58bb/src/data/single_kanji/single_kanji.tsv) からは、単漢字として未収録の字とその読みを追加しました。Mozc-LICENSE.txt に BSD、IPAdic と ICOT の条項、沖縄辞書のパブリックドメイン表記を収録しています。
- [SudachiDict](https://github.com/WorksApplications/SudachiDict/blob/830bf9e1313f6f75235ba87ee041e144dbcad8c1/src/main/text/synonyms.txt) の同義語辞書から英字とカタカナの表記を抽出し、英字を小文字に変換しました（Apache-2.0、LICENSE-2.0.txt）。Copyright (c) 2017-2023 Works Applications Co., Ltd.

読みをひらがなと長音符、または小文字の英字などに統一し、重複する組を除いてバイナリ形式に変換しました。
