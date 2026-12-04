# integration-engine

外部サービスのデータ取得・永続化・参照と、将来のサービス間連携を担うバックエンドです。Phase 1 では、ローカルで起動・診断・検証できる基盤を構築します。IE は独立した単一プロセスとして動作します。

## 開発環境

- `rustup` と Rust のネイティブリンカー。`rust-toolchain.toml` で Rust 1.100.1、rustfmt、Clippy を指定しています。
  - Windows は Visual Studio Build Tools の「C++ によるデスクトップ開発」と Windows SDK。
  - macOS は `xcode-select --install` で導入するコマンドラインツール。
  - Ubuntu は `build-essential`。
- Docker Engine **28.0.0 以上**と `docker compose`。Windows・macOS では Docker Desktop を利用できます。Ubuntu では Docker Engine と Compose プラグインを利用できます。サーバー側のバージョンを `docker version` で確認してください。28.0.0 より前の Engine では、localhost に公開したポートに同一 L2 セグメント上の別ホストから到達できる場合があります。[Docker のポート公開仕様](https://docs.docker.com/engine/network/port-publishing/)

```sh
rustup show
docker info
docker compose version
```

## 初期設定と PostgreSQL

リポジトリ直下で `.env.example` を `.env` にコピーします。値はいずれもローカル開発向けです。

Windows PowerShell

```powershell
Copy-Item .env.example .env
```

macOS・Ubuntu

```sh
cp .env.example .env
```

```sh
docker compose up -d --wait db
cargo run --locked -- doctor
```

開発用の PostgreSQL 18.7 の公開先はホストの `127.0.0.1:5432` です。データは名前付き Volume `postgres_data` に保存します。`docker compose stop db` で停止し、`docker compose up -d --wait db` で再開できます。`docker compose down` でコンテナとネットワークを削除しても、Volume は保持されます。

IE は OS 環境変数、カレントディレクトリの `.env`、デフォルトの順に値を採用します。設定した値が不正な場合は起動時にエラーになります。

| 環境変数 | デフォルト | 有効な値 |
| --- | --- | --- |
| `IE_SERVER_HOST` | `127.0.0.1` | `localhost` またはループバック IP。`localhost` は `127.0.0.1` に固定 |
| `IE_SERVER_PORT` | `8080` | `1`–`65535` |
| `IE_DATABASE_URL` | 必須 | ユーザー名、パスワード、DB 名、ループバック宛先を指定した `postgres://` または `postgresql://` URL |
| `IE_DATABASE_MAX_CONNECTIONS` | `5` | `1`–`100` |
| `IE_LOG_LEVEL` | `info` | `off`、`error`、`warn`、`info`、`debug`、`trace` |
| `IE_LOG_FORMAT` | `text` | `text` または `json` |

`POSTGRES_USER`、`POSTGRES_PASSWORD`、`POSTGRES_DB` は Compose の DB 初期化に使います。`POSTGRES_PORT` はホスト側のポートです。変更する場合は `IE_DATABASE_URL` も合わせて変更します。URL 内のユーザー名・パスワードに予約文字を使う場合はパーセントエンコードしてください。

Phase 1 で許可する DB 接続は、ループバック IP への TCP です。`localhost` は DNS を引かず `127.0.0.1` に固定し、IPv6 は `[::1]` の形式で指定します。ポートを省略した場合は `5432` です。指定可能な URL クエリは、宛先と同じ IP の `hostaddr` と `sslmode=disable` です。接続先・認証・セッション初期化が URL 以外から変わることを防ぐため、下記の変数が OS 環境または `.env` にあれば、空の値でも起動を拒否します。パスワードファイルも参照しません。

- 接続先・ユーザー・DB 名は `PGHOST`、`PGHOSTADDR`、`PGPORT`、`PGUSER`、`PGDATABASE`。
- 認証・TLS は `PGPASSWORD`、`PGPASSFILE`、`PGSSLMODE`、`PGSSLROOTCERT`、`PGSSLCERT`、`PGSSLKEY`。
- セッション設定は `PGAPPNAME`、`PGOPTIONS`。

## IE の起動と診断

```sh
cargo run --locked -- --version
cargo run --locked -- --help
cargo run --locked -- doctor
cargo run --locked -- serve
```

ビルド済みの CLI は Windows では `target\debug\ie.exe`、macOS・Ubuntu では `target/debug/ie` です。`doctor` は設定と PostgreSQL 接続を診断し、正常時に `0`、異常時に `1` を返します。終了コードは PowerShell の `$LASTEXITCODE`、macOS・Ubuntu のシェルでは `$?` で確認できます。CLI 引数の誤りは clap の標準動作で終了コード `2` です。

`serve` は DB の確認後、起動ログの出力を待たずに HTTP を受け付けます。`Ctrl+C` で終了でき、macOS・Ubuntu では `SIGTERM` にも対応します。停止要求を受信してからの 10 秒が、受付停止、処理の完了、プールの終了、ログ出力を含む共通の期限です。正常終了は `0` です。期限超過時は残っている処理と接続を中断し、`1` で終了します。標準エラーに書き込めない場合、終了時の診断が出力されないことがあります。

## HTTP の動作確認

サーバーを起動したまま、別のターミナルでアクセスします。Windows PowerShell では `curl` の代わりに `curl.exe` を使えます。

```sh
curl -i http://127.0.0.1:8080/health
curl -i http://127.0.0.1:8080/ready
```

| リクエスト | HTTP | JSON |
| --- | --- | --- |
| `GET /health` | `200` | `{"status":"ok"}` |
| `GET /ready`、DB 利用可能 | `200` | `{"status":"ready"}` |
| `GET /ready`、DB 障害またはタイムアウト | `503` | `{"status":"not_ready"}` |

`/ready` は接続取得と `SELECT 1` を合わせて最大 2 秒で確認します。ステータスは同期ログ出力を挟まず HTTP 応答で返します。通常の DB 接続取得は最大 5 秒です。`docker compose stop db` のあとも `/health` は `200`、`/ready` は `503` を返します。`docker compose up -d --wait db` で DB が戻ると、動作中の IE が再接続し、`/ready` が `200` に戻ります。

## テスト

PostgreSQL を起動せずに実行できます。

```sh
cargo fmt --all --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
actionlint
docker compose --env-file .env.example config --quiet
```

DB 結合試験では、ローカルソケット対応の PostgreSQL 18 の `initdb` と `postgres` を一般ユーザーとして実行します。Windows は AF_UNIX 対応環境が必要です。バイナリを `PATH` に置くか、`IE_TEST_POSTGRES_BIN` にバイナリのディレクトリを指定します。

| OS | 指定例 |
| --- | --- |
| Windows PowerShell | `$env:IE_TEST_POSTGRES_BIN = 'C:\Program Files\PostgreSQL\18\bin'` |
| macOS（Homebrew の例） | `export IE_TEST_POSTGRES_BIN="$(brew --prefix postgresql@18)/bin"` |
| Ubuntu（PostgreSQL Apt の例） | `export IE_TEST_POSTGRES_BIN=/usr/lib/postgresql/18/bin` |

```sh
cargo clippy --locked --all-targets --features postgres-tests -- -D warnings
cargo test --locked --features postgres-tests --test postgres -- --nocapture
```

試験は、ループバック TCP ポートを保持するプロキシと、一時ディレクトリ内のプライベートなローカルソケットで待ち受ける PostgreSQL クラスタを作ります。バックエンドの TCP 待受は無効です。プロキシは DB の停止前に転送を止め、起動時にロックファイルと PID ファイルが所有する子プロセスと一致することを確認してから再開します。停止と後片付けは、テストが直接起動して保持している子プロセスを対象にします。試験子プロセスには親の DB 接続設定を継承させず、開発用 `.env` や Compose の DB 接続先も参照しません。

Windows では `initdb` と `postgres` を停止状態で生成し、クラスタ専用の Job Object に割り当ててから実行します。試験の停止処理は、その Job の派生プロセスも終了したことを確認してから一時領域を削除します。

ローカルソケットのパス長制限に達した場合は、`IE_TEST_SOCKET_DIR` に短いパスの書き込み可能なローカルディレクトリを指定します。他のユーザーが書き換えられず、引用符やカンマを含まない場所を使ってください。Windows では例として `$env:IE_TEST_SOCKET_DIR = (Resolve-Path target).Path` を使えます。macOS・Ubuntu は `IE_TEST_SOCKET_DIR="$(mktemp -d /tmp/ie-pg.XXXXXX)"` をエクスポートできます。

バイナリが見つからない場合や初期化に失敗した場合は、結合試験がエラーを報告します。停止試験では Windows の専用コンソールに `Ctrl+C`、macOS・Ubuntu の子プロセスに `SIGINT` と `SIGTERM` を送り、`--nocapture` で実測時間を表示します。GitHub Actions は 3 OS で DB 不要の試験を実行し、Ubuntu で DB 結合試験も実行します。

## トラブルシューティング

- `configuration failed` が出たら、リポジトリ直下の `.env` と優先される OS 環境変数を確認します。
- DB プールを作れない場合は、`docker compose ps db`、`docker compose logs db`、`cargo run --locked -- doctor` で確認します。初期化用の DB 名や認証情報は、空の Volume を最初に起動したときに設定されます。既存 Volume で認証情報を変える場合は DB 側も更新します。
- HTTP ポートの競合時は `IE_SERVER_PORT` を変更します。PostgreSQL ポートの競合時は `POSTGRES_PORT` と `IE_DATABASE_URL` を合わせて変更します。
- `.env` は Git 管理から除外しています。接続 URL やパスワードは、共有するログ・コマンド出力・設定例から除いてください。

## 現時点の制約

HTTP の待受と Compose のポート公開はループバックに限定しています。API はヘルスチェック専用で認証不要です。DB 接続はローカル開発用で、TLS は扱いません。業務テーブル、外部サービス連携、業務 API、Dashboard、運用環境への配備は後続 Phase の範囲です。

実装の読み順と責務は [Phase 1 の実装ガイド](docs/phase-1.md) に記載しています。
実施済みの検証と macOS での引き継ぎ手順は [Phase 1 の開発記録](docs/phase-1-record.md) を参照してください。
