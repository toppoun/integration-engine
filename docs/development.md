# 開発・検証手順

## 開発環境とセットアップ

IE はホストで動かし、通常開発用の PostgreSQL は Docker Compose で起動する。初回の `.env` 設定と IE の起動・診断は [ルート README](../README.md) を参照する。

[rust-toolchain.toml](../rust-toolchain.toml) で Rust 1.100.1、rustfmt、Clippy を指定している。各 OS に `rustup` とネイティブリンカーを用意する。

| OS | ホストの前提 | Docker |
| --- | --- | --- |
| Windows | Visual Studio Build Tools の「C++ によるデスクトップ開発」と Windows SDK | Docker Desktop |
| macOS | `xcode-select --install` で導入する Xcode Command Line Tools | Docker Desktop |
| Ubuntu | `build-essential` | Docker Engine と Compose プラグイン |

Docker Engine はサーバー側が **28.0.0 以上**であることを確認する。これより前のバージョンでは、localhost に公開したポートへ同じ L2 セグメント上の別ホストから到達できる場合がある。[Docker のポート公開仕様](https://docs.docker.com/engine/network/port-publishing/)

```sh
rustup show
docker info
docker version
docker compose version
```

開発用 [Compose](../compose.yaml) は PostgreSQL 18.7 を `127.0.0.1` に公開し、ホスト側の既定ポートは `5432`。データは名前付き Volume `postgres_data` に保存する。`docker compose stop db` で停止し、`docker compose up -d --wait db` で再開する。`docker compose down` でコンテナとネットワークを削除した場合も Volume は保持される。認証情報の初期化は空の Volume の初回起動時に行われる。

## ビルド・静的検証・通常試験

リポジトリ直下で実行する。Rust のビルドと既定の試験に稼働中の PostgreSQL は不要。

```sh
cargo build --locked --bin ie
cargo fmt --all --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

Migration の SQL は埋め込まれ、[build.rs](../build.rs) により `migrations/` の変更で再ビルドされる。[.gitattributes](../.gitattributes) で SQL ファイルの改行を LF に固定し、OS によらずチェックサムを一致させる。

ワークフローの静的確認には `actionlint`、Compose の設定確認には `docker compose --env-file .env.example config --quiet` を使う。通常試験は設定検証、HTTP の動作と終了処理、[CLI の試験](../tests/cli.rs) を含む。

## PostgreSQL 結合試験

一般ユーザーで、ローカルソケット対応の PostgreSQL 18 の `initdb` と `postgres` を実行できることが前提。Windows は AF_UNIX 対応環境を使う。バイナリを `PATH` に置くか、`IE_TEST_POSTGRES_BIN` にバイナリのディレクトリを指定する。

| OS | 指定例 |
| --- | --- |
| Windows PowerShell | `$env:IE_TEST_POSTGRES_BIN = 'C:\Program Files\PostgreSQL\18\bin'` |
| macOS（Homebrew の例） | `export IE_TEST_POSTGRES_BIN="$(brew --prefix postgresql@18)/bin"` |
| Ubuntu（PostgreSQL Apt の例） | `export IE_TEST_POSTGRES_BIN=/usr/lib/postgresql/18/bin` |

```sh
cargo clippy --locked --all-targets --features postgres-tests -- -D warnings
cargo test --locked --features postgres-tests --test postgres -- --nocapture
```

Phase 2 の Migration・Repository・競合試験も同じ基盤で実行する。同期レプリケーションの設定を使う試験は、試験が生成したクラスタだけに `ALTER SYSTEM` で存在しない同期スタンバイを設定する。COMMIT の応答や状態照会の障害は、試験用プロキシがメッセージ単位で置き換え・破棄・保留して注入する。競合試験は試験用の advisory lock と `pg_stat_activity`・`pg_blocking_pids` で待機を確認してから進める。Windows で Job Object への割り当てが断続的に失敗した問題は、起動ごとに新しい Job を使うよう修正した。[Phase 2 の記録](phase-2-record.md#m-03-の原因と修正)

バイナリが見つからない場合や初期化に失敗した場合、試験はエラーを報告する。OS のソケットパス長制限に達した場合は、`IE_TEST_SOCKET_DIR` に書き込み可能で短いローカルパスを指定する。他のユーザーが書き換えられず、引用符やカンマを含まない場所を使う。Windows の例はビルド後の `$env:IE_TEST_SOCKET_DIR = (Resolve-Path target).Path`。macOS・Ubuntu では `export IE_TEST_SOCKET_DIR="$(mktemp -d /tmp/ie-pg.XXXXXX)"` で専用ディレクトリを用意できる。

### テスト用 DB とプロセスの分離

- [結合試験](../tests/postgres.rs) はループバック TCP ポートを保持するプロキシと、一時ディレクトリ内のプライベートなローカルソケットを持つ PostgreSQL クラスタを作る。クラスタの TCP 待受は無効。試験子プロセスは親の DB 接続設定を継承せず、開発用 `.env` や Compose の DB 接続先も使わない。
- DB 停止前にプロキシの転送を止める。起動時は PID ファイルとソケットのロックファイルを保持中の子プロセスと照合してから転送する。停止先の特定や後片付けは、保持している子プロセスの所有権に基づく。
- Windows では `initdb` と `postgres` を停止状態で生成して専用 Job Object に割り当て、派生プロセスの終了まで確認する。回収を確認できない場合は試験を失敗させ、対象の一時領域を保持する。
- 停止試験は専用の子プロセスを対象とする。Windows は専用コンソールへの Ctrl+C、macOS・Ubuntu は SIGINT と SIGTERM を使い、`--nocapture` で実測時間を確認できる。Windows の実行元の条件は [Windows の停止試験の実行環境](#windows-の停止試験の実行環境) を参照する。

所有権の確認方法と OS ごとの実装は [Phase 1 の実装ガイド](phase-1.md#結合試験のプロセス所有権) を参照する。

### Windows の停止試験の実行環境

Windows の停止試験（`shutdown::`）は、専用コンソールで起動した IE に Ctrl+C を送り、通常時は終了コード `0`、stderr が満杯の場合は 10 秒の期限で `1` になることを確認する。試験は、IE に Ctrl+C の通知が届く環境から実行する。Ctrl+C を無視する属性は親プロセスから子プロセスに継承される。この属性を持つ環境から試験を起動すると、IE は停止要求を受け取らず、正常停止処理も 10 秒の期限も始まらない。試験は「ie did not shut down at its deadline」で失敗する。IE の運用上の条件は [README](../README.md#ie-の起動と診断) と同じである。

| 実行元 | 扱い | Phase 2 の現在の状態 |
| --- | --- | --- |
| エージェント（Claude Code）の PowerShell ツール | エージェントによる検証。ユーザーの通常の PowerShell での検証とは区別して記録する | PASS |
| ユーザーの通常の PowerShell | Windows 実機の標準の検証。[通常の PowerShell での確認手順](phase-2-record.md#通常の-powershell-での確認手順) で実行する | PASS（2026-12-06） |
| Git Bash（Claude Code の Bash ツールを含む） | Ctrl+C を無視する属性を継承する場合がある。継承していれば停止試験は失敗する。失敗は FAIL として記録し、合格条件を変えず、検証の対象から除外しない | FAIL（Claude Code の Bash ツール） |
| Ctrl+C を無視する属性を意図的に設定・解除した試験 | 原因を切り分ける診断。検証の回数に含めない | 設定すると FAIL、解除すると PASS |

結果の詳細は [Phase 2 の記録](phase-2-record.md#windows-の-ctrlc-に関する既知の制約) を参照する。

## GitHub Actions

[CI](../.github/workflows/ci.yml) は `push` と `pull_request` がトリガーで、次を実行する。

| ジョブ | 環境と検証 |
| --- | --- |
| Rust checks | `ubuntu-24.04`、`macos-latest`、`windows-latest` で rustfmt、既定の Clippy、通常試験 |
| PostgreSQL integration and process tests | `ubuntu-24.04` で PostgreSQL 18 を導入。Compose の静的検証、`postgres-tests` feature 付きの Clippy、結合・プロセス試験 |

対象コミットと実行 URL を記録する。macOS・Windows の通常 CI と、各 OS での実 PostgreSQL を使う結合試験は個別に確認する。

## 独立レビューと実機検証

再検証の前に `git branch --show-current`、`git rev-parse HEAD`、`git status --short` で、実際に検証するブランチ・完全なコミット ID・作業ツリーの差分を確認する。過去の検証に使ったブランチ名はその実測の記録に残す。

1. 承認済み設計、対象コミットまたは作業ツリー、合格条件、実行済みの試験をレビュー担当に渡す。
2. 実装者から独立したレビューで、仕様との一致、公開境界、データ分離と原子性、エラー処理と復旧、試験の実効性を変更内容に応じて確認する。
3. 指摘は [共通規約](../AGENTS.md#テストレビュー) の重要度に従って扱い、対応内容と根拠を記録する。修正した箇所を再検証する。
4. OS 固有処理と運用境界は対象の実環境で検証する。Compose の実機確認ではローカル Docker context、専用プロジェクト・Volume・資格情報・ポートを使い、検証用に生成・所有したリソースだけを片付ける。準備や確認手順の実例は [Phase 1 の macOS 検証手順](phase-1-record.md#macos-の検証手順) を参照する。Phase 2 で残っている環境別の検証の手順は [Phase 2 の記録](phase-2-record.md#残存する環境別検証の手順) にある。

| 判定 | 記録する状態 |
| --- | --- |
| PASS | 実施し、該当する合格条件を満たした |
| FAIL | 実施し、該当する合格条件を満たさなかった |
| NOT RUN | 未実施 |
| BLOCKED | 前提不足などで実施または判定できなかった。理由を記録する |
| N/A | 対象外。対象外とする根拠を記録する |

実行日、実際の対象ブランチ・コミットと未コミット差分の有無、OS・ツールのバージョン、手順またはコマンド、判定、証跡を記録する。モック、CI、実機は環境ごとの結果を残す。

## Phase の完了と引き継ぎ

- 実装・テスト、独立レビュー、指摘対応・再検証が終わったら、承認済みの合格条件と各検証結果を照合する。必要な検証の除外や残存リスクの受容にはユーザーの承認を得る。
- ユーザーが主要な型・関数と処理経路を理解したことを確認し、ユーザーの最終承認後に Phase を Completed とする。設計承認、ユーザーの実装開始指示、実装・検証の完了、Phase の最終承認、Git 上の反映は個別に記録する。
- 引き継ぎ時は [文書一覧](README.md) から対象 Phase の設計と記録を確認する。ブランチ・コミット・差分、承認の範囲、設計判断、主要コードへの参照、検証結果と証跡、未検証事項と残存リスクを記録に残す。
