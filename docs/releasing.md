# リリース

## リリースする

`main` の CI が成功した後、Actions の **Release** ワークフローを `main` で実行します。タグは自動で作成します。

1. **Release** は CI の成功を確認し、バージョンを `0.YYYYMMDD.<run_number>` に決めます。日付はワークフローを最初に実行した日（日本時間）です。`main` の先頭に `v<version>` のタグを付けて push します。`Cargo.toml` のバージョンは変更しません。
2. **Publish** はタグの push で始まります。CI を再度実行し、辞書を生成して来歴証明（attestation）を付け、GitHub Release を公開します。

Release には、辞書と各素材のライセンスを含む `migemo-query-dict_<version>.tar.gz` と `checksums.txt` を添付します。

## 必要な設定

- `release` environment に、GitHub App の variable `RELEASE_APP_CLIENT_ID` と secret `RELEASE_APP_PRIVATE_KEY` を登録します。
- App にこのリポジトリへのアクセスと Contents の書き込み権限を与え、タグの ruleset でタグの作成を許可します。

## 失敗したとき

- **Release で CI が未完了または失敗だった場合**　CI が成功してから再実行します。
- **push の前に `main` が進んだ場合**　最新の `main` で新しく実行します。
- **Publish が失敗した場合**　**Re-run failed jobs** で再実行します。生成済みの成果物は 7 日間再利用できます。期限が切れたら **Re-run all jobs** で同じタグから作り直します。
- **コードやワークフローの修正が必要な場合**　修正を `main` に入れ、新しいバージョンでリリースします。

公開済みの Release は再実行しても変更しません。
