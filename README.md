# integration-engine

Integration Engine（IE）は外部サービス連携を一元管理するバックエンドです。Phase 1 で実装した単一プロセスの `ie` は、ローカル PostgreSQL に接続し、CLI 診断と HTTP ヘルスチェックを提供します。Phase 2 で DB スキーマの Migration と永続化層を追加し、ユーザーの完了承認を得ました。[Phase 2 の開発・検証記録](docs/phase-2-record.md#レビューと完了承認) Phase 3 で API キーによる認証・認可の基盤と管理 CLI `ie api-key` を実装し、独立レビュー R1 とその再レビューの指摘（R2）、R2 の再レビューの残存指摘（R3）、R3 の再レビューで報告された試験基盤の指摘（R4）、R4 の限定独立レビューで報告された試験基盤の指摘（R5）を修正し、R5 の限定独立レビューで macOS での独立レビューを終えました。Windows・Docker Compose の実機と GitHub Actions で検証し、2026-12-10 にユーザーの完了承認を得ました。[Phase 3 の開発・検証記録](docs/phase-3-record.md#最終検証と完了承認)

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

`serve`、`doctor`、`api-key` は OS 環境変数、カレントディレクトリの `.env`、デフォルトの順に設定値を採用します。不正な設定値はエラーになります。

| 環境変数 | デフォルト | 有効な値 |
| --- | --- | --- |
| `IE_SERVER_HOST` | `127.0.0.1` | `localhost` またはループバック IP。`localhost` は `127.0.0.1` に固定 |
| `IE_SERVER_PORT` | `8080` | `1`–`65535` |
| `IE_DATABASE_URL` | 必須 | ユーザー名、パスワード、DB 名、ループバック宛先を指定した `postgres://` または `postgresql://` URL |
| `IE_DATABASE_MAX_CONNECTIONS` | `5` | `1`–`100` |
| `IE_LOG_LEVEL` | `info` | `off`、`error`、`warn`、`info`、`debug`、`trace` |
| `IE_LOG_FORMAT` | `text` | `text` または `json` |
| `IE_HTTP_MAX_CONCURRENT_REQUESTS` | `16` | `1`–`128`。外部サービスへの同時 HTTP 通信数の上限（IE 全体）。起動時に検証し、再起動で反映する。Phase 4 では読み込みと検証だけで、`serve` での利用は Phase 6 から |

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

## API キーの管理

`ie api-key` は API キーの発行・失効と、接続ごとの権限を管理するローカルの管理 CLI です。サーバーの稼働有無にかかわらず DB に直接接続します。`doctor` と同じく DB 接続と Migration の履歴を確認し、未適用や不一致があれば何もせずに `1` で終了します。自動の Migration は行いません。

```sh
cargo run --locked -- api-key create --name "dashboard backend" --expires-at 2027-12-31T00:00:00Z
cargo run --locked -- api-key list
cargo run --locked -- api-key grant KEY_ID CONNECTION_ID read refresh
cargo run --locked -- api-key permissions KEY_ID
cargo run --locked -- api-key ungrant KEY_ID CONNECTION_ID refresh
cargo run --locked -- api-key revoke KEY_ID
```

| コマンド | 動作 |
| --- | --- |
| `create --name NAME [--expires-at RFC3339]` | 権限のないキーを発行し、ID・名前・作成時刻・期限とキーを表示します。キーは最後の `api_key:` 行に一度だけ表示され、再表示できません |
| `list` | 全キーを 1 行ずつ、タブ区切りで ID・名前・作成時刻・期限・失効時刻・状態（`active`・`expired`・`revoked`）を表示します。キーとハッシュは表示しません |
| `revoke ID` | キーを失効させます。失効済みなら何も変えず、最初の失効時刻を表示して `0` で終了します |
| `grant ID CONNECTION_ID PERMISSION...` | 有効なキーに、接続に対する `read`・`refresh` を 1 つの操作でまとめて付与します。付与済みの権限があっても成功します |
| `ungrant ID CONNECTION_ID PERMISSION` | 1 つの権限を取り除きます。権限がなくても成功します。失効済みのキーからも取り除けます |
| `permissions ID` | 接続ごとに 1 行、タブ区切りで接続 ID と権限（カンマ区切り）を表示します。権限がなければ何も表示しません。失効・期限切れのキーも表示できます。保存されたキーの時刻が不正な場合は権限を表示せず `1` で終了します |

- ID はキー・接続とも、小文字ハイフン付きの UUID v7 で指定します。名前は 1〜100 文字で、空白だけの名前、改行・タブなどの制御文字、双方向テキストの制御文字は使えません。前後の空白は自動では除かれません。貼り間違いを防ぐため、名前の全体が API キー、64 文字の 16 進数（SHA-256 の表記）、32 バイトを表す Base64（標準・URL-safe、padding の有無を問わない）のいずれかに一致する場合もエラーになります。正当な名前でも、これらの形式に一致すれば使えません。
- `--expires-at` は RFC 3339 で指定します。オフセット付きの時刻は UTC に換算します。マイクロ秒より細かい値（小数秒の 7 桁目以降に 0 以外の数字がある値、小数秒が 10 桁以上の値）と閏秒はエラーになり、切り捨てはしません。期限は作成時刻より後で、UTC に換算して 0000〜9999 年の範囲でなければなりません（RFC 3339 は 4 桁の年しか表せないため）。表示する時刻は UTC・マイクロ秒精度で、期限・失効がない場合は `-` です。
- 引数の誤り（ID・名前・日時の形式、未知のオプション、余分な引数）は DB に接続せずに `2` で終了します。エラー表示には入力した値を含めません。未知のキー・接続、失効・期限切れのキーへの付与、DB の障害、標準出力への書き込みや flush の失敗は `1` です。
- コマンドライン引数は、OS のプロセス一覧（同じ OS の他の利用者が `ps` などで見られる場合があります）やシェルの履歴に残り、IE からは保護できません。キーやハッシュを引数に書かないでください。
- 権限は付与するまでありません。`read` は保存済みデータと接続情報の参照、`refresh` は外部サービスからの再取得の要求で、一方が他方を含むことはありません。接続の登録は Phase 5 の範囲で、現時点では CLI から接続を作れません。
- キーの交換は、新しいキーの発行、必要な権限の付与、クライアントの切り替えと確認、古いキーの失効の順で行います。

キーは発行の COMMIT を確認できたときだけ表示します。次の場合はキーを表示せずに `1` で終了するので、表示された手順に従ってください。

- `was stored, but COMMIT returned an error`: キーは保存されています。表示された ID で `ie api-key revoke ID` を実行し、新しいキーを発行してください。
- `whether API key ID was stored is unknown`: 保存の成否が不明です。下記の手順に従ってください。
- `writing it to standard output failed`: キーは保存済みで、一部または全部が出力された可能性があります（flush だけが失敗した場合も含みます）。表示された ID で失効させ、新しいキーを発行してください。

成否が不明（`unknown`）と表示された場合、PostgreSQL がまだ COMMIT を処理している可能性があります。IE には、元の COMMIT が反映されたかも、元の処理が終わったかも分かりません。今の状態は `list`・`permissions` で確かめられますが、元の処理が続いていれば後で変わり得ます。次のことは、保存されていない根拠や処理が終わった根拠になりません。

- 一定の時間を待ったこと。
- `list` に ID が表示されないこと。
- `revoke ID` がキーを見つけないこと。
- 表示された時刻と `pg_stat_activity` を使った照会が 0 行になること。活動の追跡が無効な場合、照会する権限が足りない場合、IE と PostgreSQL の時計がずれている場合は、処理が続いていても 0 行になります。時刻は調査の手がかりとしてだけ使ってください。

発行（`create`）の場合:

1. 表示された ID を控えます。キーの原本は表示されておらず、取得もできません。
2. `ie api-key list` にその ID があれば、`ie api-key revoke ID` で失効させます。
3. ID がなくても、発行されなかったとは判断しないでください。必要なら新しいキーを発行します。
4. 控えた ID は、後で `list` に表示された時点で失効させます。

発行された可能性のあるキーには権限がなく、原本はどこにも表示されていません。ただし、見つけて失効させるまで、有効なキーとして残る可能性があります。

`revoke`・`grant`・`ungrant` の場合:

1. `list` または `permissions` で、今の状態が目的の状態か確かめます。目的の状態でも、元の操作が反映されたとは限りません。
2. 目的の状態でなければ、他の管理者による変更を考慮したうえで、同じコマンドを再実行します。
3. 同じキーへの操作は順番に実行されます。そのため、元の操作がまだ処理中であれば、再実行はその終了を待ちます。再実行が成功した時点で、元の操作が後から反映されることはありません。

IE は自動の再試行やセッションの終了を行いません。手順の詳細は [Phase 3 の詳細設計](docs/phase-3.md#commit-の成否が不明な場合の回復手順r2-p3-03) を参照してください。

`revoke`・`grant`・`ungrant` は繰り返しても結果が変わりません。表示されたキーは安全な場所に保管し、ログ・チャット・コマンド履歴に残さないでください。仕様の詳細は [Phase 3 の詳細設計](docs/phase-3.md#7-管理-cli) を参照してください。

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

HTTP の待受と Compose のポート公開はループバックに限定しています。公開している API はヘルスチェック専用で認証不要です。API キーの認証・認可は後続 Phase の業務 API で使う基盤で、現時点で API キーを使う HTTP の経路はありません。DB 接続はローカル開発用で、TLS は扱いません。Phase 2 の業務テーブルは CLI・HTTP から操作できず、接続の登録も Phase 5 の範囲です。外部サービス連携、業務 API、Dashboard、運用環境への配備は後続 Phase の範囲です。

## 開発文書

[文書一覧](docs/README.md) から、設計、開発ロードマップ、試験手順、各 Phase の設計と検証記録を参照できます。現行コードの読み順は [Phase 1 の実装ガイド](docs/phase-1.md) を参照してください。
