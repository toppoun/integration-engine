# 認証・セキュリティ

[参照コミットとガイド一覧](README.md) · [永続化](persistence.md) · [Transport](transport.md)

`security` は IE に提示する API キーと、外部サービスへ送る `ExternalAccessToken` の秘密を扱う。受信 HTTP の認証は `api::authenticate`、接続・操作単位の認可は `PostgresStore`、キーの管理は `ie api-key` が担当する。現行の受信ルーターはヘルスチェック用で、保護ルートにミドルウェアを付ける実例は結合試験にある。

## 型の所有と秘密の寿命

```mermaid
flowchart TD
    request["Axum Request · 受信要求 1 件<br/>headers / extensions"]
    presented["PresentedApiKey · 認証中だけ<br/>key: 借用バイト列 / id: ApiKeyId"]
    subject["AuthenticatedKey(ApiKeyId) · 要求 1 件"]
    secret["ApiKeySecret · CLI create の間<br/>key: Box の固定長バイト配列 / id"]
    hash["ApiKeyHash · 生成・認証で必要な間<br/>Box の 32 バイト、drop で消去"]
    stored["StoredCredential · DB の行を復元して比較する間<br/>key_hash / validity"]
    meta["ApiKeyMetadata · DB 操作や CLI の出力値<br/>id / name / created_at / expires_at / revoked_at"]
    perm["Permission · Read / Refresh"]
    request -->|Authorization の値を貸す| presented
    request -->|認証成功後に extensions に保持| subject
    presented -->|全体の SHA-256 を生成| hash
    secret -->|全体の SHA-256 を生成| hash
    stored -->|所有| hash
    cli["cli::api_key::create"] -->|所有、drop でキーを消去| secret
    cli -->|組み立てて Store に借用で渡す| meta
    auth["PostgresStore::authorization"] -->|判定に使う| perm
    token["ExternalAccessToken · 呼び出し元が生存期間を管理<br/>bytes: Vec、drop で容量全体を消去"]
    outbound["transport::HttpRequest · 1 ページの GET"] -->|token を共有借用| token
```

`AuthenticatedKey` は公開 ID を持つだけなので、認証の後に状態が変わっても認可時に再確認できる。`ExternalAccessToken` の消去対象は引き継いだバッファ。受信 HTTP のヘッダー、SQLx の行のバッファ、外向き `HeaderValue` など、ライブラリ所有のバッファの消去はこの型の管理外。

## 最初に読むコード

1. [`api/auth.rs`](../../src/api/auth.rs) の `authenticate` と `bearer_token` を読み、ヘッダーの借用が終わり、認証済み ID だけが次に渡る箇所を探す。
2. [`storage/store/api_keys.rs`](../../src/storage/store/api_keys.rs) の `PostgresStore::authenticate` → `authorization`、[`domain/api_key.rs`](../../src/domain/api_key.rs) の `check_access` の順に読む。前者と後者の DB セッションは別で、`authorization` は一つの読み取り専用スナップショット内で判定する。
3. [`cli/api_key.rs`](../../src/cli/api_key.rs) の `run` → `create` → `write_created` と [`security/mod.rs`](../../src/security/mod.rs) の `ApiKeySecret::generate`、`ApiKeyHash::matches` を読む。キーを出力できる条件は `create` の `match` にある。
4. [`security/external_token.rs`](../../src/security/external_token.rs) の `ExternalAccessToken::new`、`check`、`erase` から、[`transport/client.rs`](../../src/transport/client.rs) の `authorization` へ進む。所有する文字列バッファの検証と、実際に送るヘッダーの組み立てが見える。

## 受信キーの認証と認可の呼び出し図

破線の先は結合試験のハンドラー。認証ミドルウェアと Repository の認可メソッドがどこで別々に呼ばれるかを確認できる。

```mermaid
flowchart TD
    mid["authenticate · api/auth.rs"] --> bearer["bearer_token · api/auth.rs"]
    mid -->|Bearer の抽出成功| parse["PresentedApiKey::parse · security/mod.rs"]
    parse -->|形式検査| canon["is_canonical_secret · security/mod.rs"]
    mid -->|形式が有効| store["PostgresStore::authenticate · storage/store/api_keys.rs"]
    store --> within["within_deadline · storage/store/api_keys.rs"]
    store -->|行あり| decode["StoredCredential::decode · storage/store/api_keys.rs"]
    store -->|行の復元成功| hash["PresentedApiKey::hash / ApiKeyHash::matches · security/mod.rs"]
    store -->|一致し有効| subject["AuthenticatedKey::new · security/mod.rs"]
    mid -->|拒否またはストアのエラー| response["ApiError::into_response · api/auth.rs"]
    mid -.->|成功時に Next が進める試験経路| handlers["read / refresh · tests/postgres/auth_http.rs"]
    handlers --> read["PostgresStore::authorize_read · storage/store/api_keys.rs"]
    handlers --> refresh["PostgresStore::authorize_refresh · storage/store/api_keys.rs"]
    read --> authorization["PostgresStore::authorization · storage/store/api_keys.rs"]
    refresh --> authorization
    read --> within
    refresh --> within
    authorization --> check["check_access · domain/api_key.rs"]
    authorization -->|Read 許可時だけ| connection["read · storage/store/connections.rs"]
```

## 保護ルートの認証と認可（結合試験の配線）

```mermaid
sequenceDiagram
    participant U as HTTP クライアント
    participant A as authenticate
    participant S as PostgresStore
    participant D as PostgreSQL
    participant H as 試験の read / refresh ハンドラー
    U->>A: 試験ルートに Authorization 付きで要求
    A->>A: bearer_token、PresentedApiKey::parse
    alt ヘッダー欠落・形式違反
        A-->>U: 401、WWW-Authenticate: Bearer
    else 形式が有効
        A->>S: authenticate(&key)、ヘッダーの値を借用
        S->>D: 公開 ID でハッシュと有効期間を照会
        S->>S: ハッシュを比較し、失効・期限切れを確認
        alt キーを確認できない
            S-->>A: InvalidKey または DB・保存データのエラー
            A-->>U: 401、DB・保存データのエラーなら 503 または 500
        else キーを確認
            S-->>A: AuthenticatedKey
            A->>H: ヘッダーを外し、extensions の ID とともに Request を move
            H->>S: authorize_read または authorize_refresh
            S->>D: READ ONLY の同一スナップショットで有効性と権限を照会
            S->>S: check_access、無効 → 権限なし → 要求権限なしの順で判定
            opt Read が許可された
                S->>D: 同じスナップショットから Connection を読む
            end
            S->>D: 判定結果を返す前に Transaction を終了
            S-->>H: データまたは判定エラー
            H-->>U: 許可時の応答、または 401 / 404 / 403 など
        end
    end
```

`route_layer` を使う試験ではパス・メソッドが先に一致した場合だけ認証に進む。アクセス確認の DB 操作は `within_deadline` で囲む。打ち切り時に接続が取得済みで未確定なら、`PooledConnection` の drop により再利用せず閉じる。

## キー作成・外部トークンの呼び出し図

```mermaid
flowchart TD
    run["run · cli/api_key.rs"] -->|Create| create["create · cli/api_key.rs"]
    run -->|List| list["PostgresStore::list_api_keys · storage/store/api_keys.rs"]
    run -->|Revoke| revoke["PostgresStore::revoke_api_key · storage/store/api_keys.rs"]
    run -->|Grant / Ungrant| writep["PostgresStore::grant_api_key_permissions<br/>PostgresStore::ungrant_api_key_permission · storage/store/api_keys.rs"]
    run -->|Permissions| listp["PostgresStore::list_api_key_permissions · storage/store/api_keys.rs"]
    create -->|渡された生成関数| gen["ApiKeySecret::generate · security/mod.rs"]
    gen --> genwith["ApiKeySecret::generate_with · security/mod.rs"]
    genwith --> id["new_id · security/mod.rs"]
    create --> meta["ApiKeyMetadata::new · domain/api_key.rs"]
    create --> save["PostgresStore::create_api_key · storage/store/api_keys.rs"]
    save --> hash["ApiKeySecret::hash · security/mod.rs"]
    create -->|保存が成功| out["write_created · cli/api_key.rs"]
    out --> expose["ApiKeySecret::expose · security/mod.rs"]
    ext["ExternalAccessToken::new · security/external_token.rs"] --> verify["check · security/external_token.rs"]
    ext -->|検証エラー| erase["erase · security/external_token.rs"]
    header["authorization · transport/client.rs"] --> token["ExternalAccessToken::expose · security/external_token.rs"]
    header -->|HeaderValue 組み立て直後| erase
```

## CLI でのキー作成と出力失敗

```mermaid
sequenceDiagram
    participant C as cli::api_key::create
    participant K as ApiKeySecret
    participant S as PostgresStore / PostgreSQL
    participant O as stdout
    C->>K: generate、原本を所有
    C->>C: ApiKeyMetadata::new
    C->>S: create_api_key(&key, &metadata)
    S->>S: 原本の SHA-256 を保存、COMMIT の成否を確認
    alt DB 操作が成功
        S-->>C: Ok
        C->>O: write_created、原本を借りて最後の行に書く
        alt 書き込み・flush が成功
            O-->>C: Ok
        else stdout エラー
            O-->>C: KeyNotWritten、DB には作成済み
        end
    else COMMIT の異常または他の DB エラー
        S-->>C: CommitAppliedWithError / CommitOutcomeUnknown または他の StoreError
        C->>C: CreatedWithError / CreateOutcomeUnknown などに変換
        Note over C,O: 原本の出力処理へ進まない
    end
    C->>K: drop で所有バッファを消去
```

## 読むときの境界

- `ApiKeyHash::matches` の定時間比較はハッシュ同士の比較に適用される。全体の応答時間には DB 照会や分岐が含まれる。ログとエラーの値の扱いは `ApiError::from`、`cli::usage_error`、`cli::log_targets` と合わせて確認する。
- 失効と権限変更の行ロックは [`storage/store/api_keys.rs`](../../src/storage/store/api_keys.rs) の `lock_key`／`lock_connection` を読む。認証と認可の HTTP 結合試験は [`tests/postgres/auth_http.rs`](../../tests/postgres/auth_http.rs)、秘密型の単体試験は [`src/security/tests.rs`](../../src/security/tests.rs) と [`src/security/external_token/tests.rs`](../../src/security/external_token/tests.rs) にある。
- 許可・拒否の契約は [Phase 3 の設計](../phase-3.md#認可の判定)、キー作成と出力の回復手順は [管理 CLI](../phase-3.md#原本の出力と回復手順)、外向きトークンの範囲は [Phase 4 の設計](../phase-4.md#4-外部アクセストークンr-5) を参照する。
