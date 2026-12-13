# アプリケーション基盤

[参照コミットとガイド一覧](README.md) · [全体構造](overview.md)

`main`、`cli`、`config`、`api` が、コマンド解析、設定検証、起動、現行の受信 HTTP、停止を担当する。`run` で設定とランタイムがそろい、`run_server` で DB と HTTP の準備が始まる。

## 設定・停止通知・プールの所有

```mermaid
flowchart TD
    run["run · 1 コマンドの間<br/>Task と Config を実行 Future に move"]
    cfg["Config · Config::load で 1 個<br/>listen_addr / database_max_connections<br/>log_level / log_format / database<br/>http_max_concurrent_requests"]
    db["DatabaseConfig<br/>endpoint / username / password / database"]
    fields["LogFormat · Text / Json<br/>MaxConcurrentRequests · NonZeroU32"]
    task["Task · Serve / Doctor / Migrate / ApiKey"]
    run -->|初期化して move| cfg
    run -->|Command から組み立て| task
    cfg -->|所有| db
    cfg -->|値として保持| fields
    cmd["run_server · serve の間"] -->|起動中に Config を借用| cfg
    task -->|Serve の Receiver を move| cmd
    watch["ie-shutdown 専用スレッド · serve のプロセス寿命<br/>専用 Runtime / OS signal Future / oneshot Sender"] -->|Instant を送る| cmd
    cmd -->|リスナーと PgPool の所有を移す| serve["api::serve_with_router · HTTP サーバーの間"]
    serve -->|PgPool を所有| pool["同じ PgPool の内部プール"]
    serve -->|Axum に Router を渡す| router["Router の state · PgPool の clone"]
    router -->|ハンドルを共有| pool
```

停止の `oneshot` は 2 本ある。`main` 側は専用スレッドから絶対期限を伝え、`api` 側はその通知を受けて Axum の graceful shutdown を開始する。

## 最初に読むコード

1. [`main.rs`](../../src/main.rs) の `run` で `Task::Serve` だけが設定読み込み前にウォッチドッグを開始する箇所を読む。
2. [`cli/mod.rs`](../../src/cli/mod.rs) の `Command` と `parse`、続けて [`config/mod.rs`](../../src/config/mod.rs) の `Config::load` → `from_sources` を読む。`.env` と OS 環境変数をどう合成するかが分かる。
3. [`main.rs`](../../src/main.rs) の `run_server` から `open_pool` と `check_migrations` を開く。`doctor` も同じ二つを通る。
4. [`main.rs`](../../src/main.rs) の `start_shutdown_watchdog` → [`api/mod.rs`](../../src/api/mod.rs) の `shutdown_signal` → `serve_with_router` の順に読み、どこで期限を作り、何を待つかを追う。

## 初期化・受信・停止の呼び出し図

```mermaid
flowchart TD
    main["main · main.rs"] --> parse["parse · cli/mod.rs"]
    parse -->|通常の使用エラー| usage["usage_error · cli/mod.rs"]
    main --> run["run · main.rs"]
    run -->|Serve| wd["start_shutdown_watchdog · main.rs"]
    wd --> sig["shutdown_signal · api/mod.rs"]
    wd -->|専用スレッドの期限到達| exitfn["force_exit · main.rs"]
    run --> load["Config::load · config/mod.rs"]
    load --> envfile["read_dotenv · config/mod.rs"]
    load --> sources["Config::from_sources · config/mod.rs"]
    sources -->|DB URL のパース| db["DatabaseConfig::from_str · storage/connection.rs"]
    sources -->|同時通信数の指定あり| max["MaxConcurrentRequests::new · transport/mod.rs"]
    run --> logging["init_logging · cli/mod.rs"]
    logging --> targets["log_targets · cli/mod.rs"]
    run -->|Serve| server["run_server · main.rs"]
    run -->|Doctor| doctor["run_doctor · main.rs"]
    server --> pool["open_pool · main.rs"]
    doctor --> pool
    pool --> connect["connect · storage/mod.rs"]
    pool --> ping["check · storage/mod.rs"]
    server --> check["check_migrations · main.rs"]
    doctor --> check
    check --> history["check_history · storage/migration.rs"]
    server --> serve["serve · api/mod.rs"]
    serve --> router["router · api/mod.rs"]
    serve --> with["serve_with_router · api/mod.rs"]
```

## serve の起動と終了

```mermaid
sequenceDiagram
    participant M as main / run_server
    participant W as ie-shutdown スレッド
    participant P as PostgreSQL / PgPool
    participant A as api::serve_with_router / Axum
    M->>W: OS シグナルを登録し、専用ランタイムと Sender を move
    M->>M: Config::load、ログ初期化、通常ランタイム開始
    Note over M: 設定・初期化エラーは、ここで処理を終えて返す
    M->>P: open_pool、疎通確認、check_migrations
    alt 起動中に停止通知
        W-->>M: 絶対期限を送る
        M->>M: 起動 Future を打ち切り Ok を返す
    else DB の確認または bind に失敗
        M->>M: 起動を中止しエラーを返す
    else 正常起動
        M->>A: listener と pool を move、Router に pool の clone
        W-->>A: 停止シグナルを受けて 10 秒後の期限を渡す
        A->>A: 内部 oneshot で Axum を停止、処理中の要求を待つ
        A->>P: 同じ絶対期限内で pool.close().await
        alt 期限内に終了
            P-->>A: 閉鎖完了
            A-->>M: サーバーの結果
        else アプリ側のタイムアウトが先に観測される
            A-->>M: ServerError::ShutdownTimeout
        end
    end
    opt 通知後 10 秒の時点でプロセスが残存
        W->>W: force_exit() で終了コード 1、stderr を経由しない
    end
```

`serve_with_router` にはサーバー側が先に終了する分岐もあり、その場合は終了を観測した時点からプール閉鎖用の期限を設定する。図のウォッチドッグは、停止通知後にメイン側でログ出力などが詰まっても終了させるための別経路。

## 読むときの境界

- `Config::load` は `.env` を読み、各項目では OS 環境変数を優先する。値のパースと `PG*` の競合チェックは `from_sources`、SQLx に渡す実効接続先の再確認は `DatabaseConfig::connect_options` にある。DB の設定はループバック専用。
- `Config` は Phase 4A から外向き HTTP の同時通信数を検証する。`run_server` が消費する設定は待受と DB に関するもの。Transport の生成は [Transport](transport.md) の `HttpClient::new` を直接読む。
- `/health` と `/ready` の違いは [全体構造のシーケンス](overview.md#稼働中のヘルスチェックと準備確認)、OS 別の停止と試験は [Phase 1 の実装ガイド](../phase-1.md#終了処理) と [開発・検証手順](../development.md) を参照する。
