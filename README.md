# integration-engine

Integration Engine（IE）は外部サービス連携を一元管理するバックエンドです。Phase 1 で実装した単一プロセスの `ie` は、ローカル PostgreSQL に接続し、CLI 診断と HTTP ヘルスチェックを提供します。Phase 2 で DB スキーマの Migration と永続化層を追加し、ユーザーの完了承認を得ました。[Phase 2 の開発・検証記録](docs/phase-2-record.md#レビューと完了承認)

## 開発環境

`rustup` とネイティブリンカー、Docker Engine 28.0.0 以上と Docker Compose が必要です。Rust は [rust-toolchain.toml](rust-toolchain.toml) で固定しています。各 OS の準備と Docker Engine の確認は [開発・検証手順](docs/development.md#開発環境とセットアップ) を参照してください。

## 初期設定と PostgreSQL

初回はリポジトリ直下で [`.env.example`](.env.example) を `.env` にコピーします。値はいずれもローカル開発向けです。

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
cargo run --locked -- migrate
cargo run --locked -- doctor
```

開発用 PostgreSQL 18.7 の既定の公開先は `127.0.0.1:5432` です。停止・再開、Volume の扱いは [開発・検証手順](docs/development.md#開発環境とセットアップ) を参照してください。

`serve` と `doctor` は OS 環境変数、カレントディレクトリの `.env`、デフォルトの順に設定値を採用します。不正な設定値はエラーになります。

| 環境変数 | デフォルト | 有効な値 |
| --- | --- | --- |
| `IE_SERVER_HOST` | `127.0.0.1` | `localhost` またはループバック IP。`localhost` は `127.0.0.1` に固定 |
| `IE_SERVER_PORT` | `8080` | `1`–`65535` |
| `IE_DATABASE_URL` | 必須 | ユーザー名、パスワード、DB 名、ループバック宛先を指定した `postgres://` または `postgresql://` URL |
| `IE_DATABASE_MAX_CONNECTIONS` | `5` | `1`–`100` |
| `IE_LOG_LEVEL` | `info` | `off`、`error`、`warn`、`info`、`debug`、`trace` |
| `IE_LOG_FORMAT` | `text` | `text` または `json` |

`POSTGRES_USER`、`POSTGRES_PASSWORD`、`POSTGRES_DB` は Compose の DB 初期化に使います。`POSTGRES_PORT` はホスト側のポートです。変更する場合は `IE_DATABASE_URL` も合わせて変更します。URL 内のユーザー名・パスワードに予約文字を使う場合はパーセントエンコードしてください。

DB URL の指定方法や、設定時に拒否される `PG*` 環境変数は [Phase 1 の DB 接続制約](docs/phase-1.md#db-接続の制約) を参照してください。

## IE の起動と診断

```sh
cargo run --locked -- --version
cargo run --locked -- --help
cargo run --locked -- migrate
cargo run --locked -- doctor
cargo run --locked -- serve
```

ビルド済みの CLI は Windows では `target\debug\ie.exe`、macOS・Ubuntu では `target/debug/ie` です。`doctor` は設定、PostgreSQL 接続、Migration の適用履歴を診断し、正常時に `0`、異常時に `1` を返します。終了コードは PowerShell の `$LASTEXITCODE`、macOS・Ubuntu のシェルでは `$?` で確認できます。CLI 引数の誤りは clap の標準動作で終了コード `2` です。

`serve` は DB の確認後、起動ログの出力を待たずに HTTP を受け付けます。`Ctrl+C` で終了でき、macOS・Ubuntu では `SIGTERM` にも対応します。停止要求を受信してからの 10 秒が、受付停止、処理の完了、プールの終了、ログ出力を含む共通の期限です。正常終了は `0` です。期限超過時は残っている処理と接続を中断し、`1` で終了します。標準エラーに書き込めない場合、終了時の診断が出力されないことがあります。

Windows では、`Ctrl+C` の通知が IE のプロセスに届く起動環境が必要です。

- 通常の PowerShell からの起動を推奨します。
- Git Bash などでは、`Ctrl+C` を無視する属性が親プロセスから継承される場合があります。
- 通知が届かない場合、IE の正常停止処理と 10 秒の停止期限は開始されません。
- この制約は Phase 1 から存在し、Phase 2 による回帰ではありません。

試験の実行条件は [開発・検証手順](docs/development.md#windows-の停止試験の実行環境) を参照してください。

## DB の Migration

`migrate` は、ビルドに埋め込まれた Migration のうち未適用のものを順に適用します。IE を停止した状態で実行してください。すべて適用済みなら何も変更せず `0` で終了します。適用前に履歴全体を確認し、途中の欠損、未知のバージョン、適用後に変更されたファイル、失敗記録があれば 1 件も適用せずに `1` で終了します。同じ DB への同時実行は直列化されます。

`serve` と `doctor` は Migration を適用せず、履歴を読み取り専用で確認します。未適用や不一致がある場合、`serve` は HTTP の待受前に起動を中止し、`doctor` は `1` を返します。

失敗時は適用済みのバージョンを表示したうえで `1` を返し、続く Migration は適用しません。`the outcome of migration N is unknown` と表示された場合は、COMMIT の成否を確認できていません。`doctor` や DB の `_sqlx_migrations` で状態を確認してから再実行してください。自動の再試行、履歴の修復、ダウングレードは行いません。

`migrate` の運用条件は次のとおりです。

- 同期レプリケーションには対応しません。`migrate` は最初に `synchronous_standby_names` を確認し、空でなければ `synchronous replication is configured ... does not support it; no migration was applied` と表示して、ロックの取得や Migration の適用を行わずに `1` で終了します。設定を確認できない場合も何も適用せずに `1` で終了します。
- `migrate` の実行中にレプリケーションの設定（`synchronous_standby_names` など）を変更・再読み込みしないでください。
- これまでどおり IE（`serve`）を停止してから実行してください。
- 異常終了後に無条件で再実行しないでください。表示された失敗分類と `_sqlx_migrations` を確認してから、必要な場合に明示的に再実行します。
- `the migration session did not end cleanly` と表示され、解錠を確認できなかった場合は、管理者が `pg_stat_activity` と `pg_locks` で残っているセッションと advisory lock を確認してください。
- 残ったバックエンドを `pg_terminate_backend` などで終了するかどうかは管理者が判断します。IE はバックエンドの自動終了・取り消しを行いません。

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

## トラブルシューティング

- `configuration failed` が出たら、リポジトリ直下の `.env` と優先される OS 環境変数を確認します。
- DB プールを作れない場合は、`docker compose ps db`、`docker compose logs db`、`cargo run --locked -- doctor` で確認します。初期化用の DB 名や認証情報は、空の Volume を最初に起動したときに設定されます。既存 Volume で認証情報を変える場合は DB 側も更新します。
- HTTP ポートの競合時は `IE_SERVER_PORT` を変更します。PostgreSQL ポートの競合時は `POSTGRES_PORT` と `IE_DATABASE_URL` を合わせて変更します。
- `.env` は Git 管理から除外しています。接続 URL やパスワードは、共有するログ・コマンド出力・設定例から除いてください。

## 現時点の制約

HTTP の待受と Compose のポート公開はループバックに限定しています。API はヘルスチェック専用で認証不要です。DB 接続はローカル開発用で、TLS は扱いません。Phase 2 の業務テーブルは CLI・HTTP から操作できません。外部サービス連携、業務 API、Dashboard、運用環境への配備は後続 Phase の範囲です。

## 開発文書

[文書一覧](docs/README.md) から、設計、開発ロードマップ、試験手順、各 Phase の設計と検証記録を参照できます。現行コードの読み順は [Phase 1 の実装ガイド](docs/phase-1.md) を参照してください。
