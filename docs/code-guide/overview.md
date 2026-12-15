# システム全体の構造

[参照コミットとガイド一覧](README.md) · [`main.rs`](../../src/main.rs) · [`lib.rs`](../../src/lib.rs)

`ie` バイナリはコマンドの実行環境を組み立てる。ライブラリは受信 HTTP、設定、永続化、認証と外向き HTTP、Todoist の応答のデコード・変換の部品を提供する。どの部品が動くかは、バイナリの `run` と [`api::router`](../../src/api/mod.rs) で確認できる。

## モジュール依存図

実線は読む際の主なソース依存。破線は `lib.rs` から見える独立した実装境界。

```mermaid
flowchart TD
    main["src/main.rs · ie の組み立て"] --> cli["cli · Command / 管理 CLI"]
    main --> config["config · Config"]
    main --> api["api · serve / health / ready"]
    main --> storage["storage · PgPool / PostgresStore / migration"]
    cli -->|設定と引数| config
    cli -->|キー管理| storage
    cli -->|キー生成| security["security · キー / 外部トークン"]
    api -->|ready の DB 確認と認証部品| storage
    api -->|認証部品| security
    storage -->|型・復元・認可判定| domain["domain · Connection / Resource / Todoist / API キー"]
    storage -->|提示キーと保存ハッシュ| security
    security -->|ApiKeyId| domain
    domain -->|ApiKeyName の資格情報の形を検査| security
    config -->|DatabaseConfig| storage
    config -->|MaxConcurrentRequests の型と検証| transport["transport · crate 内の外向き GET"]
    transport -->|ConnectionId| domain
    transport -->|外部トークンを借用| security
    providers["providers · crate 内の Todoist のデコード・変換"] -->|生成関数・日時の解析・DomainError| domain
    lib["src/lib.rs"] -.->|crate 内に公開| transport
    lib -.->|crate 内に公開| providers
```

### 実行時の所有と寿命

```mermaid
flowchart LR
    task["Task · コマンドごと<br/>Serve のみ Receiver、ApiKey は ApiKeyCommand"]
    cfg["Config · 起動時に 1 個<br/>listen_addr / database / ログ設定など"]
    pool["PgPool · serve / doctor / api-key で作成"]
    router["Router の state · serve の間"]
    repo["PostgresStore { pool } · api-key 実行時"]
    migrate["PgConnection · migrate の専用セッション"]
    run["run のコマンド実行 Future"] -->|Task を move して分岐| task
    run -->|Config を move して実行関数に渡す| cfg
    cfg -->|database を借りて接続| pool
    cfg -->|database を借りて接続| migrate
    router -->|PgPool を clone して共有| pool
    repo -->|PgPool を clone して共有| pool
```

`PgPool` の clone は同じプールへのハンドルを持つ。`migrate` が使う `PgConnection` は専用セッション。Transport が実際に持つ `Arc` と同期資源は [Transport の型と寿命](transport.md#型と寿命) に示す。

## 最初に読むコード

1. [`main.rs`](../../src/main.rs) の `main` → `run` で、`Command` が `Task` に変わり、実行関数へ進むところを読む。
2. [`api/mod.rs`](../../src/api/mod.rs) の `serve` → `router` で受信 HTTP の配線を確認する。DB を呼ぶ `/ready` から永続化への境界が見える。
3. [`main.rs`](../../src/main.rs) の `run_api_key` → [`cli/api_key.rs`](../../src/cli/api_key.rs) の `run` で、実運用から `PostgresStore` と `security` が使われる経路を読む。
4. [`lib.rs`](../../src/lib.rs) で Transport の公開範囲、[`config/mod.rs`](../../src/config/mod.rs) で同時通信数の検証を読む。外向き通信は [Transport](transport.md) の `HttpClient::get` へ直接進む。
5. Todoist の応答の本文から Domain 値までは、[Todoist Provider](todoist-provider.md) の `decode::tasks` → `convert::tasks` を読む。Transport との接続（`TodoistClient`）は Phase 4C で、参照時点の `providers` は Transport を使わない。

## コマンド入口の呼び出し図

実線はアプリケーション内の呼び出し。破線は Axum が行うリクエストの振り分け。

```mermaid
flowchart TD
    main["main · main.rs"] --> parse["parse · cli/mod.rs"]
    main --> run["run · main.rs"]
    run -->|Serve| serve["run_server · main.rs"]
    run -->|Doctor| doctor["run_doctor · main.rs"]
    run -->|Migrate| migrate["run_migrate · main.rs"]
    run -->|ApiKey| keys["run_api_key · main.rs"]
    serve --> api["serve · api/mod.rs"]
    api --> build["router · api/mod.rs"]
    build -.->|GET /health| health["health · api/mod.rs"]
    build -.->|GET /ready| ready["ready · api/mod.rs"]
    ready --> check["check · storage/mod.rs"]
    doctor --> history["check_migrations · main.rs"]
    migrate --> apply["migrate · storage/migration.rs"]
    keys --> manage["run · cli/api_key.rs"]
```

## 稼働中のヘルスチェックと準備確認

```mermaid
sequenceDiagram
    participant U as HTTP クライアント
    participant A as Axum router
    participant H as health / ready
    participant S as storage::check
    participant P as PostgreSQL
    alt GET /health
        U->>A: GET /health
        A->>H: health()
        H-->>U: 200 status=ok
    else GET /ready
        U->>A: GET /ready
        A->>H: ready(State(pool))
        H->>S: timeout(READY_TIMEOUT, check(&pool))
        S->>P: プールから接続を取得して SELECT 1
        alt 期限内に成功
            P-->>S: 結果
            S-->>H: Ok、接続ラッパーを drop
            H-->>U: 200 status=ready
        else DB エラーまたは期限切れ
            S-->>H: エラーまたは Future の打ち切り
            H-->>U: 503 status=not_ready
        end
    end
```

## 読むときの境界

- `serve` の依存を調べるときは `lib.rs` の公開一覧から [`router`](../../src/api/mod.rs) に進み、登録済みルートを確かめる。認証ミドルウェアの取り付け例は [PostgreSQL を使う認証 HTTP 試験](../../tests/postgres/auth_http.rs) にある。
- キャッシュの `replace_*` は、呼び出し元から渡された Domain 値を受け取る。取得を起動する実行経路は対象範囲外。DB 整合性は [永続化](persistence.md)、HTTP における認証と認可の区別は [認証・セキュリティ](security.md) を読む。
- 構想を含む境界と Phase 区分は [アーキテクチャ](../architecture.md) と [ロードマップ](../roadmap.md)、4A の配線範囲は [Phase 4 の記録](../phase-4-record.md#4a-の変更ファイルと責務) を参照する。
