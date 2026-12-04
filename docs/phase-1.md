# Phase 1 の実装ガイド

Phase 1 で実装されたバックエンド基盤を説明する。完了承認、実測値、未検証事項は [Phase 1 の開発記録](phase-1-record.md)、日常の実行手順は [開発・検証手順](development.md) を参照する。

## 読む順番

1. [src/main.rs](../src/main.rs) の `run`、`open_pool`、`run_server`。シグナル監視を登録し、設定、ログ、プールの確立と `SELECT 1`、HTTP の順に初期化します。`doctor` は DB の診断後にプールを閉じて戻ります。
2. [src/config/mod.rs](../src/config/mod.rs) の `Config::load`、`Config::from_sources`。`.env` はプロセスの環境変数を書き換えずに読みます。DB の接続設定とプール上限を検証し、`Debug` 表示では接続設定を伏せます。
3. [src/storage/connection.rs](../src/storage/connection.rs) の `DatabaseConfig` と [src/storage/mod.rs](../src/storage/mod.rs) の `connect`、`check`、`classify`。接続 URL の解析、実効接続先の検証、SQLx 接続オプションの生成とプール管理を担当します。エラー診断用の `StorageError` はドライバーのメッセージを保持しません。
4. [src/api/mod.rs](../src/api/mod.rs) の `serve`、`router`、`ready`。`serve` が受け取ったプールを Router と終了処理で共有します。`health` は DB を参照せず、`ready` はプールの取得からクエリ完了までを 2 秒で判定します。
5. [src/cli/mod.rs](../src/cli/mod.rs) の `Cli`、`Command`、`init_logging`。引数とログの形式・レベルを定義します。ログは IE のイベントを標準エラーに出力します。起動エラーと CLI 診断は端末向けのメッセージです。
6. [tests/postgres.rs](../tests/postgres.rs) と [tests/postgres/cluster.rs](../tests/postgres/cluster.rs)、[tests/postgres/proxy.rs](../tests/postgres/proxy.rs)、[tests/postgres/shutdown.rs](../tests/postgres/shutdown.rs)。一時クラスタとプロキシで停止・復旧、接続取得後の応答停止、実プロセスの終了を検証します。

## DB 接続の制約

Phase 1 の DB 接続はループバック IP への TCP に限定する。`localhost` は DNS を引かず `127.0.0.1` に固定し、IPv6 は `[::1]` の形式で指定する。ポート省略時は `5432`。指定できる URL クエリは、宛先と同じ IP の `hostaddr` と `sslmode=disable` に限る。

以下の変数が OS 環境または `.env` にあれば、空の値でも `serve`・`doctor` の起動を拒否する。パスワードファイルも参照しない。

- 接続先・ユーザー・DB 名は `PGHOST`、`PGHOSTADDR`、`PGPORT`、`PGUSER`、`PGDATABASE`。
- 認証・TLS は `PGPASSWORD`、`PGPASSFILE`、`PGSSLMODE`、`PGSSLROOTCERT`、`PGSSLCERT`、`PGSSLKEY`。
- セッション設定は `PGAPPNAME`、`PGOPTIONS`。

### SQLx 0.9.1 の接続設定

SQLx の URL パーサーはまず `new_without_pgpass` で環境由来の初期値を作ります。次に URL のユーザー情報・ホスト・ポート・DB 名、クエリパラメーターの順に上書きします。URL のホストを書いても、環境から取り込まれた `hostaddr` は消えません。接続時には Unix ソケットの指定を先に使い、TCP では `hostaddr` がホスト名より優先されます。認証情報を指定していない場合、最後に `PGPASSFILE` と既定のパスワードファイルを順に検索します。`PGOPTIONS` はセッション開始時に送り、URL の `options` があれば追記します。`PGAPPNAME` はアプリケーション名を、`PGSSL*` は TLS の設定を変えます。

IE は上記の設定源を起動時に拒否し、独自に検証した URL から SQLx のビルダーに宛先、認証、TLS 無効を明示します。最後に検証済み IP を `hostaddr` に設定します。接続オプションはストレージ内に保持し、URL パーサーの未認識パラメーター警告やパスワードファイル読込も発生しません。`PGSERVICE`、`PGSERVICEFILE`、`PGCONNECT_TIMEOUT`、`PGSSLSNI` など、SQLx 0.9.1 が参照しない libpq 設定は接続オプションに反映されません。SQLx 更新時は環境変数の参照と接続先の優先順位を再確認します。

## 終了処理

`start_shutdown_watchdog` は、HTTP や同期ログ出力から独立したスレッドで OS シグナルを待ちます。停止要求を受けた時刻から 10 秒の期限を `serve` に渡します。`serve` は Axum の受付を停止し、リクエストを処理してからプールを閉じます。`main` の完了ログとプロセスの終了も同じ期限に含まれます。期限までにプロセスが終了しなければ、監視スレッドがログを介さず OS の終了処理を呼び、終了コード `1` を返します。

HTTP サーバーは DB 確認と bind が完了すると処理を開始します。`/ready` は DB の確認を 2 秒で打ち切り、その結果を同期のログ書き込みなしで応答します。結合試験ではプロセス起動前に標準エラーを満杯にし、起動時と DB の停止・復旧時に `/health` と `/ready` の応答を測ります。

## 結合試験のプロセス所有権

`Cluster` は `postgres` を直接起動し、停止と回収まで `Child` を保持します。PID ファイルはソケット転送の開始条件を確認するために使います。Unix ではまだ回収していない自分の子に `SIGINT` を送ります。Windows では PostgreSQL の高速停止用パイプを開き、OS が返すサーバー PID と保持する子の生存を確認し、同じパイプへ要求を書き込みます。

Windows のクラスタは、継承されないハンドルで専用 Job Object を保持します。`initdb` と `postgres` は `CREATE_SUSPENDED` で生成し、Job への所属を確認してから主スレッドを再開します。停止・失敗時は Job に残るプロセスを回収し、稼働数が 0 になったことを確認します。Job には `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE` も設定します。回収を確認できない場合は試験を失敗させ、対象の一時領域を保持します。

Windows の IE 停止試験は専用コンソールを作り、補助プロセスに IE のプロセスハンドルを複製します。補助はパイプで受け取ったハンドルから生存を確認し、コンソールに自分と対象だけが所属する場合に Ctrl+C を送ります。

## 依存関係

直接依存の解決済みバージョンは [Cargo.lock](../Cargo.lock) で管理します。SQLx は PostgreSQL ドライバと Tokio ランタイムを使用し、固定のクエリを実行時に送信します。ビルド時に PostgreSQL は不要です。`serde_json` は依存先経由で JSON 応答と構造化ログに使い、テストでは直接使います。`tempfile` は試験の一時ファイルと一時 DB クラスタの管理に使います。
