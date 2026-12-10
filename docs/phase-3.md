# Phase 3 — API 認証・認可基盤

状態: Completed（2026-12-10 にユーザーが最終承認。Windows 実機・Docker Compose 実機・GitHub Actions の検証は PASS。Ubuntu ネイティブ実機は NOT RUN で、完了条件からの除外を承認済み。[最終検証と完了承認](phase-3-record.md#最終検証と完了承認)）

経緯: Implemented（2026-12-07 に実装・検証。同日、独立レビュー R1 の指摘 P3-01〜P3-06 を修正・再検証し、R1 の再レビューの指摘を R2 として、R2 の再レビューの残存指摘を R3 として、R3 の再レビューで報告された試験基盤の指摘を R4 として修正・再検証した。2026-12-10 に、R4 の限定独立レビューで報告された試験基盤の指摘を R5 として修正・再検証した。同日、R5 の限定独立レビューを実施し、ユーザーが R3-N01・R3-N02・R4-N01・R4-N02 を Resolved として、macOS での独立レビューを終えた。Windows の実機検証、Ubuntu ネイティブ・通常の Docker Compose・CI での検証、ユーザーによる主要コードの理解確認、最終承認は未実施）
日付: 2026-12-07
設計照合基準: `toppoun/integration-engine` の `daf03af4231f8ea701caf7c1580a25b207e1c55c`（Phase 2 完了後の `main`）

2026-12-07 にユーザーが統合仕様を承認した。同日、実装前確認で示した決定事項 D1〜D12 をユーザーが確定し、実装開始を指示した。本書は統合仕様に D1〜D12 を反映したものである。同日、独立レビュー R1 の指摘 P3-01〜P3-06 の修正方針と、管理 CLI の出力形式などの確認事項（[7 節の R1 で承認した事項](#r1-で承認した事項)）をユーザーが承認し、本書に反映した。続いて R1 の再レビューの指摘（R1-N01〜R1-N04、P3-03、P3-06）の修正方針、名前の追加の規則（R1-N04）、Phase 7 への引き継ぎ事項をユーザーが承認し（R2）、本書に反映した。さらに R2 の独立再レビューの残存指摘（R2-N01〜R2-N04）の修正方針、外部プールの利用条件（A案、[6 節](#外部プールの利用条件r3-r2-n02)）、2 件の設計判断（Domain から Security の判定を使う構造の維持、時計の注入の公開範囲の縮小）、Windows の追加検証方針をユーザーが承認し（R3）、本書に反映した。経緯、検証結果、残存リスクは [Phase 3 の開発・検証記録](phase-3-record.md) を参照する。2026-12-10 に、ユーザーが Phase 3 の最終完了、W-1 の対応の延期、Ubuntu ネイティブ実機検証の完了条件からの除外を承認した。本書の仕様は変えていない。

## 1. 目的・スコープ

IE はユーザーアカウントを管理せず、API キーをアクセス主体、Connection をデータ管理単位とする。初期 MVP は Todoist Projects とアクティブ Tasks の取得・保存・参照を目標とする。本 Phase はそれらの業務 API に先行して認証・認可の共通基盤を実装する。

- 対象: API キーの生成・保存・検証・失効、接続と操作単位の権限管理、管理 CLI、Axum 認証 Middleware、HTTP エラー契約、実 DB/HTTP/CLI テスト。
- 対象外: ユーザー管理、全権限 HTTP キー、管理 HTTP API、クライアント生成キーのハッシュ登録、OAuth・Credentials・外部 API 通信・実 Refresh・実 Read API、Dashboard、Polling、Webhook、外部書き込み、RBAC、ワイルドカード権限、認証キャッシュ、自動キー交換、CLI の JSON 出力、レート制限。
- Phase 0 の全キー管理者方式および以前の 46 文字キー案は本書で置き換える。Phase 1・2 の完成済み機能と Migration 0001〜0003 は維持する。

## 2. 信頼境界と権限モデル

Subject = API Key、Resource = Connection、Action = Permission。API キーと Connection は多対多。権限は明示的に付与し、存在しない組は拒否する。新規キーは無権限。認証済み主体は受信キーから導出し、クライアントが申告するキー ID を信用しない。

| 権限 | 許可範囲 |
| --- | --- |
| `read` | 保存済みデータ、接続メタデータ、取得状態の参照。外部 API 通信なし。秘密情報は返さない |
| `refresh` | 外部 API からの再取得と DB への反映を要求。保存済みデータや詳細な取得状態を返さない |

Read と Refresh は独立し、一方から他方への権限継承はない。管理操作（キー発行・失効・権限付与/剥奪、将来の接続登録/削除）は信頼されたローカル CLI に限定する。管理 CLI は OS・DB のアクセス権により保護され、IE API キーを要求しない。通常操作用 CLI は将来 HTTP API 経由。IE 内部処理に IE 自身の API キーは不要。

Dashboard はユーザーと API キー・Connection の対応を管理し、Backend のみがキー原本を扱う。ブラウザへ渡さない。個別キー漏洩の被害は付与済み権限に限定されるが、Dashboard Backend 全体や IE/DB 管理環境の侵害はこの認可だけでは防止できない。

## 3. API キーの形式・ライフサイクル

```
ie_<api_key_id>_<secret>
```

- `ie_`（3 文字）、UUID v7 の小文字ハイフン付き標準表記（36 文字）、区切り `_`（1 文字）、OS の CSPRNG から得た 32 バイトを Base64URL・padding なしにした Secret（43 文字）。合計 83 ASCII 文字。
- Secret は 32 バイトに復号でき、再エンコードすると元の文字列に一致する正規形に限る。Secret 内にも `_` と `-` が現れるため、固定位置で区切り、全体を `_` で分割しない。Secret は大文字小文字を区別する。
- 生成時の乱数取得失敗はエラーとし、低品質な乱数へフォールバックしない。UUID v7 の乱数部（10 バイト）と Secret（32 バイト）のどちらの取得失敗も、パニックせずに型付きエラー（`GenerateError::Random`）にする（R1 P3-05）。UUID v7 は、現在時刻の UNIX ミリ秒と `getrandom` から得た 10 バイトを `uuid` の `Builder::from_unix_timestamp_millis` に渡して組み立てる（版 7、RFC 9562 の variant、時刻 48 ビット、乱数 74 ビット）。時計が UNIX 元期より前、または 48 ビットのミリ秒を超える場合もエラー（`GenerateError::Clock`）とする。ID の乱数を先に取得し、失敗した場合は Secret の乱数を取得しない。Phase 2 の `ConnectionId` の生成は変えない。
- 保存するのはキー全体の ASCII バイト列の SHA-256（32 バイト）。Salt やパスワード用の低速 KDF は用いない。キーの原本を永続化しない。
- 複数キーを発行できる。名前は用途識別用で重複可。有効期限は任意、既定は無期限。`revoked_at` が非 NULL、または判定時刻が `expires_at` 以上なら無効。明示的な再有効化・期限変更は設けない。時計が信頼できることを前提とし、壁時計の巻き戻りで期限切れの判定が変わり得る。期限切れを永続状態にする機構は設けない。
- 交換は新規発行 → 必要権限付与 → クライアント切替・確認 → 旧キー失効。Connection とキャッシュは変えない。
- キー発行の COMMIT 成功を確認したときだけ原本を出力する。取得不能になったキーは ID で失効し、再発行する。

## 4. 物理スキーマ

### 0004_create_api_keys.sql

```sql
CREATE TABLE api_keys (
    api_key_id UUID PRIMARY KEY,
    name TEXT NOT NULL,
    key_hash BYTEA NOT NULL UNIQUE,
    created_at TIMESTAMPTZ(6) NOT NULL,
    expires_at TIMESTAMPTZ(6),
    revoked_at TIMESTAMPTZ(6),
    CHECK (char_length(name) BETWEEN 1 AND 100),
    CHECK (btrim(name) <> ''),
    CHECK (octet_length(key_hash) = 32),
    CHECK (expires_at IS NULL OR expires_at > created_at)
);
```

UUID v7 は Rust 側で生成する。DB の CHECK は最低限の保証とし、Domain でも不変条件を検証する。日時は Phase 2 と同じ UTC マイクロ秒精度。内部生成時刻はマイクロ秒未満を切り捨て、外部入力日時は保存前に正確に表現できるかを確認する。状態は時刻から導出し、status 列を持たない。失効時刻は初回の値を保持する。キーの物理削除は CLI に設けない。

API キーの日時（`created_at`・`expires_at`・`revoked_at`）は、UTC で 0000〜9999 年に限る（R1 P3-06）。RFC 3339 の年は 4 桁で、これを超える値は出力しても RFC 3339 として解釈できないためである。

- CLI の `--expires-at` で UTC に換算して範囲外になる値（`9999-12-31T23:00:00-01:00` など）は、引数の誤り（終了コード 2）とする。
- 保存済みの値が範囲外の場合は保存データの不整合（`StoreError::InvalidStoredData`）として扱う。認証・認可では HTTP 500 になる。
- 範囲は Rust の `domain::time::check_rfc3339_utc` で検証する。DB の CHECK は追加せず、Migration は変更しない。マイクロ秒精度、閏秒の拒否、小数秒 10 桁以上の拒否（D9）は維持する。Phase 2 の日時（接続・取得状態・Todoist のデータ）の範囲は変えない。

3 つの時刻の不変条件の統一（R2 P3-06）:

- 3 つの時刻は、新しい値も保存済みの値も、同じ不変条件で検証する（`domain::api_key::check_times`）。
  - UTC で 0000〜9999 年であること。
  - マイクロ秒精度で、閏秒でないこと。
  - `expires_at > created_at` であること。
- 検証の経路は次のとおり。
  - `ApiKeyMetadata` の生成と再構築（`create`・`list`）
  - 認証、Read 認可、Refresh 認可
  - 管理操作のキー行のロック（`revoke`・`grant`・`ungrant`）
  - 権限の一覧（`permissions`。R3 R2-N04。権限と同じスナップショットでキーの 3 つの時刻を読み、検証してから権限を読む。[7 節](#7-管理-cli)）
- R1 では、認証・認可と管理操作は `created_at` を読んでいなかった。R2 でこれらの照会に `created_at` を加えた。
- `revoke` は、新しい失効時刻を DB に書き込む前に同じ不変条件で検証する。時計の値は、キー行をロックした後、未失効の場合にだけ読む。違反する場合は何も書き込まず、`StoreError::InvalidInput` を返す。失効済みなら時計を読まず、初回の失効時刻を返す。
  - 時計の注入（R3 設計判断 2）: 本番の公開インターフェースは `revoke_api_key(id)` だけで、IE の時計（`time::now`）を使う。任意の呼び出し元が失効時刻を指定できる公開 API は設けない。時計を受け取る実装は非公開の `revoke_with_clock` である。実 DB の試験は、`postgres-tests` feature を有効にしたビルドにだけある `revoke_api_key_with_clock(id, clock)`（`#[doc(hidden)]`）からこれを呼ぶ。この feature は PostgreSQL の試験の対象を作るためのもので、配布するビルドでは有効にしない。既定の feature のビルドでは外部のクレートから呼べないこと（`E0599`）を確認した。R2 では、このメソッドを常に公開していた。
- 終了コード:
  - 利用者が入力した日時の形式・精度・範囲の違反は、引数の誤りとして終了コード 2。
  - 管理 CLI の実行時に検出した保存データの不整合や時計の異常（`create` の作成時刻、`revoke` の失効時刻）は、終了コード 1。
  - 認証・認可で検出した保存データの不整合は、HTTP 500。

### 0005_create_api_key_permissions.sql

```sql
CREATE TABLE api_key_permissions (
    api_key_id UUID NOT NULL
        REFERENCES api_keys (api_key_id) ON DELETE CASCADE,
    connection_id UUID NOT NULL
        REFERENCES connections (connection_id) ON DELETE CASCADE,
    permission TEXT NOT NULL,
    PRIMARY KEY (api_key_id, connection_id, permission),
    CHECK (permission IN ('read', 'refresh'))
);
```

権限は 1 操作 1 行。INSERT が付与、DELETE が剥奪。失効・期限切れキーの権限は確認用に保持する。Connection の物理削除時は権限も CASCADE 削除する。将来の権限追加は新規 Migration で CHECK を拡張し、既存 Migration を変更しない。`connection_id` を先頭とする追加インデックスは設けない（D12）。追加インデックスは検索要件と測定に基づき別途判断する。

既存 `resource_states`、`todoist_projects`、`todoist_tasks` の複合主キーはデータ識別のためのもの。API キー ID をキャッシュに追加しない。

## 5. Domain・Security・Storage

| 層 | 型・関数 | 責務 |
| --- | --- | --- |
| Domain（[api_key.rs](../src/domain/api_key.rs)） | `ApiKeyId`、`ApiKeyName`、`ApiKeyMetadata`、`ApiKeyStatus`、`Permission`、`ConnectionPermissions`、`AccessDenied`、`check_access` | キーの公開情報と不変条件、認可の判定表。SQLx・Axum から独立 |
| Security（[security](../src/security/mod.rs)） | `ApiKeySecret`、`PresentedApiKey`、`ApiKeyHash`、`AuthenticatedKey` | 乱数生成、形式検証、SHA-256、定数時間比較、秘密の消去 |
| Storage（[api_keys.rs](../src/storage/store/api_keys.rs)） | `PostgresStore` の管理 6 操作、`authenticate`、`authorize_read`、`authorize_refresh`、`AccessError`、`ACCESS_TIMEOUT` | SQL、トランザクション、ロック順序、期限とキャンセル |

- Domain の `ApiKeyName` は、名前の秘密形状の判定に Security の `is_secret_shaped`（副作用のない判定）を使う（R2 R1-N04）。R3 の設計判断 1 で、この構造の維持が承認された。正規のキー形式の検証を Domain に重複実装しない。参照をなくすためだけの共通モジュールや抽象化は設けない。
- `AuthenticatedKey` は Storage の認証成功時にだけ生成でき（コンストラクタは crate 内限定）、ID だけを持つ。認可済み主体や操作内の許可を長期有効な資格情報にしない。
- 既存の `PostgresStore`、`begin_write`・`send_commit`・`finish_commit`（COMMIT 判定）、`WriteConnection`（未確定接続の破棄）、`begin_snapshot` を再利用する。別の Repository 基盤は作らない。R1 P3-01 で、`WriteConnection` は返却にも期限を持つ `PooledConnection`（[storage/pooled.rs](../src/storage/pooled.rs)）に改名・移動した（[返却と破棄](#接続の取得返却破棄r1-p3-01)）。
- 依存関係（D1）: `getrandom 0.4.3`、`base64 0.22.1`、`sha2 0.11.3`（`zeroize` feature）、`subtle 2.6.1`、`zeroize 1.9.2`。いずれも `default-features = false`。既存クレートのバージョンは変えない。

認証の順序: Bearer ヘッダーを検証 → キーの長さ・接頭辞・区切り・UUID v7・正規 Base64URL を検証 → 公開 ID で 1 件検索 → キー全体を SHA-256 → 保存済みの固定長ハッシュと定数時間比較 → 失効・期限を確認 → 認証済み主体。ハッシュの SQL 等値検索や全件走査はしない。定数時間比較は秘密の照合を対象とし、HTTP 全体の処理時間の一定化や ID の存在秘匿は保証しない。

## 6. 認可・競合・失効

HTTP Middleware の認証は入口の確認であり、認可時にキーの有効性を再確認する。必要な Permission は IE 側で決定する。権限を確認できない場合は拒否する（fail closed）。認証・認可情報のメモリキャッシュは設けない。

### 認可の判定

| キー（認可時点） | 対象接続への権限 | 結果 |
| --- | --- | --- |
| 存在しない・失効・期限切れ | — | `InvalidKey`（HTTP 401） |
| 有効 | なし（接続が存在しない場合を含む） | `NotFound`（HTTP 404） |
| 有効 | あるが、必要な権限がない | `Forbidden`（HTTP 403） |
| 有効 | 必要な権限がある | 許可 |

### Read（業務 API 本体は Phase 7）

`REPEATABLE READ READ ONLY` の 1 トランザクションで、最初の文が取得したスナップショットから、キーの有効性、権限、Connection を確認する。期限は認可時点の時刻で判定する。権限剥奪・キー失効がスナップショット取得前に確定していれば拒否し、取得後に確定した場合は認可済みの処理の継続を許す。送信済みデータや先行処理の強制取消は保証しない。認可付き一覧は許可された Connection のみ返す。

Phase 3 の認可基盤（D4）:

- `authorize_read` は、同一スナップショットでキーの有効性、Read 権限、接続メタデータを確認し、許可した場合に接続メタデータを返す。拒否した場合は接続を読まない。
- Phase 7 は、この認可と実際のキャッシュ参照を同一トランザクションに統合する。Phase 2 の `open_snapshot` のような処理を、認可とは別のトランザクションで呼び出さない。
- 永続的な「認可済み」トークンや、試験専用の製品コードは設けない。

### Refresh（本体は Phase 6）

`authorize_refresh` は、短い読み取り専用スナップショットでキーの有効性と Refresh 権限を確認し、業務データを返さない。外部通信中に DB トランザクションを保持しない。認可済みの処理は原則継続可。受付済み未実行ジョブ、接続削除、ジョブの状態管理、再起動、Single-flight、通信終了後の保存条件は Phase 6 で詳細化する。保存データや詳細な取得状態の参照は Read 権限を必要とする。

### 管理操作

書き込みは `READ COMMITTED`。対象の `api_keys` 行を `FOR UPDATE` でロックし、取得後にキーの状態を判定する。ロック順序は API Key → 必要な Connection（`FOR KEY SHARE`、Phase 2 の書き込みと同じ）→ Permission。

- 同じキーへの書き込み（付与・剥奪・失効）はキー行のロックで直列化され、確定順序に整合する。失効が先に確定すれば、待っていた付与は無効キーとして拒否される。
- 別キーの書き込みは接続行の `FOR KEY SHARE` だけを共有し、並行に進む。同じキーの別接続への付与は、キー行の `FOR UPDATE` により直列化される。
- 接続の削除は接続行のロックを待ち、または待たせる。削除が先なら付与は接続なしで失敗し、付与が先なら削除が権限を CASCADE で消す。
- 認証・認可は MVCC で読むだけで、管理操作のロックを待たない。デッドロックやタイムアウトを成功としない。

### 期限とキャンセル（D2）

| 処理 | 期限 | 範囲 |
| --- | --- | --- |
| 認証全体 | 2 秒（`ACCESS_TIMEOUT`） | プールからの接続取得から、応答の読み終わりまで |
| Phase 3 の認可全体 | 2 秒（`ACCESS_TIMEOUT`） | 接続取得から、スナップショットの終了まで |
| 管理 CLI | 新しい全体期限なし（D3） | Phase 2 の Repository と同じ |
| 停止処理 | 既存の 10 秒 | 変更なし |

- 期限超過は `AccessError::TimedOut`、HTTP 503。
- 認証・認可の接続は、最初の文を送る前から「未確定」とし、全応答を読み終えてトランザクションを終えたときだけ確定とする。エラー、期限超過、呼び出し元による Future の破棄で未確定のまま破棄された接続は、プールへ返さずに閉じる（SQLx の `close_on_drop`。閉じる処理は最大 5 秒）。拒否の判定はトランザクションの終了後に行うため、拒否では接続を閉じない。
- 「接続の回収の完了」と「リクエストの期限」は別のものとして扱う。期限超過後の回収は背景で進み、その上限は SQLx の 5 秒に依存する。合計時間を保証値としない。
- PostgreSQL のセッション設定・グローバル設定は変更しない。新しい環境変数は追加しない。
- 管理 CLI の残存リスク（D3）: ロックの長時間待ち（利用者が `Ctrl+C` で中断できる）と、利用者が中断した場合の COMMIT 結果の不明。

### 接続の取得・返却・破棄（R1 P3-01）

SQLx 0.9.1 は、破棄された `PoolConnection` を別タスクでプールに返す。その返却処理は、接続の状態を ping（`Sync` を送り `ReadyForQuery` を待つ）で確かめてから戻すが、ping に期限がない。応答しないセッションは枠を持ったままになり、`Pool::close` は全枠の回収を待つため停止処理も終わらない。D2 の 2 秒の期限は要求の期限で、この返却を含まない。R1 で、返却にも期限を設けた。

| 段階 | 期限 | 期限超過・失敗時 |
| --- | --- | --- |
| プールからの接続取得 | 認証・認可は全体の 2 秒（`ACCESS_TIMEOUT`）の中。他は既存のプール設定の 5 秒（`ACQUIRE_TIMEOUT`） | 認証・認可は `TimedOut`（503）。他は `StoreError::Database` |
| SQL、BEGIN、COMMIT | 認証・認可は全体の 2 秒の中。管理 CLI と Phase 2 の Repository は全体期限なし（D3）。COMMIT の状態照会は Phase 2 の 5 秒 | 未確定の接続として破棄する |
| 正常な返却（確定した接続） | 5 秒（`RETURN_TIMEOUT`。R1 で追加） | 返却処理を破棄し、接続を閉じて枠を戻す。WARN ログ（接続情報・秘密なし） |
| 未確定の接続の破棄 | SQLx の `close_on_drop`（閉じる処理は最大 5 秒） | ping せずに閉じる。変更なし |
| Tokio の実行時の外での破棄（R2 R1-N02） | なし（その場で閉じる） | 確定・未確定を問わず、返却も ping もせずに閉じ、枠を戻す |
| 停止処理 | 10 秒 | 変更なし |

- 確定した接続は、SQLx 自身の返却処理（`PoolConnection::return_to_pool`。SQLx が破棄時に行う処理と同じ）で返す。返却処理の Future を `PooledConnection` の `Drop` が所有し、`tokio::time::timeout(RETURN_TIMEOUT, ...)` で包んだタスクで実行する。期限に達すると Future ごと破棄され、Future が所有する接続が閉じ、枠が戻る（SQLx の返却が失敗した場合と同じ経路）。外側で待つのをやめるだけで内部の返却が続く実装ではない。
- 期限内に ping が応答した接続は、従来どおりプールに戻して再利用する。状態が不明な接続（未確定のまま破棄された接続、期限内に ping が応答しない接続）は再利用しない。
- 返却中に実行時が終了した場合は、返却処理が破棄され、接続は閉じて枠が戻る。
- Tokio の実行時のコンテキストの外で破棄された場合（R2 R1-N02）: 実行中でない Future を別のスレッドが破棄した場合など。SQLx の `close_on_drop` は閉じる処理をタスクとして起動し（`sqlx::rt::spawn`）、実行時がなければ panic する。そのため `PooledConnection` の `Drop` は、`tokio::runtime::Handle::try_current()` が失敗したら、確定・未確定を問わず `return_to_pool()` の Future をポーリングせずに破棄する。SQLx はこの Future を作る時点で接続と枠を `PoolConnection` から取り出している（sqlx#1396）。破棄すると接続（ソケット）と枠の保持（`DecrementSizeGuard`）が破棄され、ソケットは終了のメッセージなしに閉じ、枠は同期的に戻る。ping も再利用もしない。その後の `PoolConnection` の `Drop` は、接続を持たず `close_on_drop` も立っていないため何も起動しない。これはプールの `min_connections` が 0 であることが前提である。1 以上にすると、SQLx の `Drop` は接続がなくても補充のタスクを起動し、実行時がなければ panic する。R3 で、この前提をコードで保証した（[外部プールの利用条件](#外部プールの利用条件r3-r2-n02)）。panic を捕捉して隠す方法はとらない。

| 経路 | 破棄の方法 |
| --- | --- |
| Tokio 内・確定 | `RETURN_TIMEOUT` 付きの返却（ping が応答すれば再利用） |
| Tokio 内・未確定 | SQLx の `close_on_drop`（ping せずに閉じる。最大 5 秒） |
| Tokio 外・確定 | 返却も ping もせずにその場で閉じ、枠を戻す |
| Tokio 外・未確定 | 同上 |
- 5 秒は、SQLx が未確定の接続を閉じる上限（`close_on_drop`）と同じ値とした。新しい設定項目・環境変数ではない。最悪の場合、認証・認可の 2 秒の後、返却の 5 秒で枠が戻る（合計約 7 秒）。停止処理の 10 秒の期限内にプールを閉じられる。合計時間を保証値とはしない。
- 期限は返却の ping にだけ設け、PostgreSQL のセッション設定・グローバル設定、プールの設定、依存関係は変更しない。
- 適用範囲: 認証・認可、管理 CLI の 6 操作、Phase 2 の書き込み（`acquire` を共有）、起動時と `/ready` の接続確認（`storage::check`）、Migration 履歴の読み取り専用の確認（`serve`・`doctor`・`api-key` の起動時）。`ie migrate` は専用の接続を使い、プールを使わない。
- Phase 2 の読み取り（`get_connection`・`list_connections`・`get_resource_state`・`list_resource_states`・`get_todoist_project`・`get_todoist_task`・`list_todoist_projects`・`list_todoist_tasks`。`begin_snapshot` を含む）は、SQLx の期限のない返却のまま残す。現時点では `serve` と CLI から呼ばれない。R2 で、期限付きの返却への移行を Phase 7 まで延期することが承認された。条件は次のとおり（[11 節](#11-後続-phase-への引き継ぎ)）。
  - 最初の本番利用の前に、必ず `PooledConnection` に移す。
  - 移すまでは、現在の本番の経路（`serve` の Router、`doctor`・`migrate`・`api-key`）から呼ばれない状態を保つ。
- `return_to_pool` は SQLx 0.9.1 の `#[doc(hidden)]` の公開関数で、sqlx-postgres の `PgListener` も使う。R2 で、この方式の利用が承認された。SQLx を更新するときは、コンパイルの成功だけで互換性を判断しない。次の検証を再実行する。
  - 接続とプールの枠の所有の移り方（`return_to_pool` が Future を作る時点で接続と枠を取り出すこと）
  - 正常時の接続の再利用
  - 返却の ping の停止時の枠の回復
  - キャンセル
  - Tokio の実行時の内と外での破棄、実行時の終了
  - 停止処理

### 外部プールの利用条件（R3 R2-N02）

IE が受け入れる PostgreSQL のプールは、`min_connections` が 0 のものに限る（A案）。任意のプールの設定への対応は対象外とする。R2 では、この条件は IE 自身のプールの既定値に頼っていただけで、外部から渡されたプールを検査していなかった。

- 公開の契約: `PostgresStore::new(pool)` の戻り値を `Result<PostgresStore, StorageError>` に変えた。`min_connections` が 0 でないプールは `StorageError::PoolMinConnections` で拒否する。panic や文書上の注意だけには頼らない。
- 判定: SQLx の `Pool::options().get_min_connections()` で読む。接続も変更もしない（`storage::pooled::check_pool`）。SQLx 0.9.1 では、プールの設定は生成時に固定され、変更する API がない。複製したプールも同じ設定を共有する。そのため、受け取った時点の 1 回の確認が以後も成り立つ。
- 回避経路: `PooledConnection` を作る唯一の関数 `PooledConnection::acquire` も、接続を取る前に同じ確認を行う。プールを受け取る公開の入口は次の 4 つで、どれからも条件を満たさないプールの接続は作られない。

  | 入口 | 条件を満たさないプール |
  | --- | --- |
  | `PostgresStore::new` | `Err(StorageError::PoolMinConnections)` |
  | `storage::check`（起動時の確認、`/ready`） | `Err(StorageError::PoolMinConnections)` |
  | `migration::check_history` | `Err(HistoryCheckError::Database(StorageError::PoolMinConnections))` |
  | `api::serve` | 起動はするが、`/ready` は `storage::check` の失敗として 503（`not_ready`）を返す。`/health` は 200 |

- IE 自身のプール（`storage::connect`）は、SQLx の既定値と同じ `min_connections(0)` を明示する。`serve`・`doctor`・`api-key` はこのプールだけを使う。
- 呼び出し箇所の影響: 製品コードの呼び出しは `main.rs` の `run_api_key` だけで、拒否された場合は「could not use the PostgreSQL pool」の文脈付きで終了コード 1 になる（自身のプールでは起きない）。他は試験の呼び出し（`unwrap`）である。`ie migrate` は専用の接続を使い、プールを使わない。
- 新しい汎用のプールの抽象化や実行時の管理基盤は設けない。

## 7. 管理 CLI

| コマンド | 契約 |
| --- | --- |
| `ie api-key create --name NAME [--expires-at RFC3339]` | 名前必須・期限任意。発行直後は無権限。COMMIT 成功の確認後に ID・名前・作成時刻・期限・原本を出力 |
| `ie api-key list` | 完全な UUID、名前、作成・期限・失効時刻、導出した状態。原本・ハッシュは取得・出力しない |
| `ie api-key revoke ID` | 初回の失効時刻を設定。失効済みなら変更せず成功。期限切れにも失効を設定できる。未知 ID はエラー |
| `ie api-key grant ID CONNECTION_ID PERMISSION...` | 1 つ以上の権限を単一トランザクションで付与。重複した指定は集合として扱う。既存権限は変更せず成功。未知の接続・キー、失効・期限切れキーは拒否 |
| `ie api-key ungrant ID CONNECTION_ID PERMISSION` | 対象権限だけを削除。権限が既にない場合も成功。未知のキー・接続はエラー。失効済みキーの権限も剥奪できる |
| `ie api-key permissions ID` | 接続単位に権限を集約して表示。失効済み・期限切れも参照できる。権限なしは空の出力。未知キーはエラー。原本・ハッシュなし。保存済みの時刻が不変条件に違反するキーは保存データの不整合として終了コード 1 で、権限を出力しない（R3 R2-N04） |

- サーバーの稼働有無に依存せず DB に直接接続する。既存の起動時の接続確認と Migration 履歴の確認（`doctor` と同じ）を行い、自動 Migration は行わない。
- 出力はテキスト、ログは stderr。キー原本を引数で受け取る方法は設けない。専用 rotate、JSON 出力、HTTP 管理 API は設けない。
- 書き込みは Phase 2 の COMMIT 判定を共有する。未反映（`CommitRejected`）、反映済み異常（`CommitAppliedWithError`）、成否不明（`CommitOutcomeUnknown`）を区別し、後二者を単なる未反映として再試行しない。

### 入力検証と終了コード（D7・D9・D10）

| 終了コード | 条件 |
| --- | --- |
| `0` | 正常 |
| `2` | 引数の構文、名前の規則違反、ID の形式、日時の形式・精度の違反（clap の標準動作。DB に接続しない） |
| `1` | 作成時刻と期限の前後関係、DB に依存する検証（未知のキー・接続、無効キーへの付与など）、実行時の失敗、出力の失敗 |

- ID（キー・接続とも）: 小文字ハイフン付きの正規の UUID v7 だけを受け付ける。大文字、ハイフンなし、v7 以外は終了コード 2。
- 名前（D10）: 1〜100 の Unicode 文字（scalar value）。空文字と空白だけの名前を拒否し、通常の空白は許す。Unicode の `Cc` 制御文字と `Bidi_Control` 文字を拒否する。自動のトリム・正規化はしない。DB の CHECK（`btrim` は通常の空白だけを除く）と Rust の不変条件は別のものとして扱う。
- 名前の追加の規則（R2 R1-N04）: 名前の全体が次のいずれかに一致する場合は拒否する（`DomainError::ApiKeyNameSecret`）。キーやハッシュを名前の欄に貼り間違えたものを保存しないためである。任意の文字列に含まれる秘密をすべて見つける機能ではない。正当な名前でも、これらの形式に一致すれば拒否する。

  | 拒否する形式 | 条件 |
  | --- | --- |
  | IE の API キー | 承認済みの正規の 83 文字の形式（`PresentedApiKey::parse` が受け付けるもの） |
  | 16 進数の SHA-256 | 64 文字で、すべて 16 進数字（大文字・小文字・混在を問わない） |
  | Base64 の 32 バイト | 標準（`+` `/`）または URL-safe（`-` `_`）の alphabet で、正規の padding あり（44 文字、末尾 `=` 1 つ）または padding なし（43 文字）。復号するとちょうど 32 バイトになり、再符号化すると同じ文字列になるもの |

  受理する例（境界）: 63・65 文字の 16 進数、16 進数以外の文字を含む 64 文字、31・33 バイトの Base64、末尾のビットが 0 でない 43 文字、途中や過剰な padding、alphabet の混在、承認済みの形式でないキー（大文字の UUID など）、キーやハッシュを一部に含む名前。判定は既存の `base64` クレート（0.22.1、追加なし）で行い、復号したバイトは消去する。保存済みの名前を再構築するとき（`list`）も同じ規則を適用し、一致すれば保存データの不整合とする。拒否の診断に名前は含めない。
- 名前の所有化（R3 R2-N03）: 名前は借用したまま検証し、受理した名前だけを IE の `String` にコピーする。拒否した名前（秘密を貼り間違えたものかもしれない）は IE がコピーしない。

  | 経路 | 方法 |
  | --- | --- |
  | `ApiKeyName::new` | 引数を `String` から `&str` に変えた（公開インターフェースの変更）。すべての規則を `&str` のまま判定し、受理した後に `to_owned` する |
  | CLI（`--name`） | clap が渡す `&str` をそのまま `ApiKeyName::new` に渡す。R2 までは検証の前に `to_owned` していた |
  | 保存行の再構築（`list`） | 行から ID と 3 つの時刻を先に復号し、次に名前を行のバッファから `&str` として借用して検証する（`restore_key`）。R2 までは `FromRow` が検証の前に `String` を作り、後の列の復号に失敗するとそのまま通常の `Drop` で解放していた。順序によらず、拒否した名前のコピーは作られない |
  | 形状の判定の一時バッファ | Base64 の復号・再符号化に使う固定長の配列を、作った時点から `Zeroizing` で囲む。関数のどの出口でも消去される（後から消去を呼ぶ方式をやめた）。正規のキーの判定（`is_canonical_secret`）も同じ |

  受理した名前は秘密ではないため、通常の `String` として扱う。消去の保証は型と所有の構造（`&str` の借用、`Zeroizing`）による。clap は、値の検証に失敗した値をエラーの文脈（`ContextKind::InvalidValue`）にコピーして保持する（IE はそれを表示しない）。clap・SQLx の行バッファ・OS のコピーの消去は保証しない。名前に埋め込まれた秘密の一般的な検出は対象外とする。
- 日時（D9）: RFC 3339。小数秒が 10 桁以上なら chrono に渡す前に拒否する。それ以外は既存の `check_utc` でマイクロ秒未満・閏秒・範囲外を拒否する。切り捨てはしない。さらに UTC に換算した年が 0000〜9999 の範囲外なら拒否する（R1 P3-06、[4 節](#0004_create_api_keyssql)）。

引数の誤りの診断（R1 P3-02）:

- clap の標準のエラー文は、不正な値、未知のオプション、余分な引数など、入力された文字列をそのまま含む。キーやハッシュを誤って引数に置いた場合に再掲しないよう、引数の誤りは IE が clap のエラーの種類（`ErrorKind`）から組み立てた文だけを stderr に出す（`cli::usage_error`）。
- 出すのは、種類ごとの固定の文、定義済みの引数名（`--expires-at <RFC3339>` など）、許される値の一覧、Domain の検証理由（`DomainError` の固定文）、使い方（Usage）だけである。入力された値、未知のオプション名、余分な引数、未知のサブコマンド名は含めない。
- 終了コードは clap の値（2）のまま。DB に接続する前に終了する。`--help`・`--version`、引数なしで表示するヘルプは clap の標準どおりとする。
- 表示するプログラム名は `ie` に固定する（R2 R1-N03、`#[command(bin_name = "ie")]`）。clap は既定で `argv[0]` から名前をとり、Usage・ヘルプに出す。`argv[0]` は起動する側が任意に決められ、秘密を含み得る。バージョンの表示は以前から `ie` だった。
- 人間向けの英語の文面は固定の外部契約としない（[R1 で承認した事項](#r1-で承認した事項)）。
- OS のプロセスの引数（同じ OS の他の利用者が `ps` などで見られる場合がある）、シェルの履歴、端末の表示に残った入力は、IE からは保護できない。キー原本を引数で受け取る方法は設けない。

### 出力形式（D8）

時刻は RFC 3339・UTC・マイクロ秒精度・末尾 `Z`（例 `2026-12-07T01:02:03.000120Z`）。期限・失効がない場合は `-`。

| コマンド | 標準出力 |
| --- | --- |
| `create` | `id: `、`name: `、`created_at: `、`expires_at: `、`api_key: ` の 5 行。キー原本は最後の行 |
| `list` | 1 キー 1 行、タブ区切りで ID、名前、作成時刻、期限、失効時刻、状態（`active`・`expired`・`revoked`、失効を優先）。見出し行なし。作成順 |
| `permissions` | 1 接続 1 行、タブ区切りで接続 ID と権限（`read,refresh` のようにカンマ区切り）。接続 ID 順。見出し行なし |
| `revoke` | `Revoked API key ID at TIME.`、失効済みなら `API key ID was already revoked at TIME.` |
| `grant` | `Granted PERMISSIONS on connection CONNECTION_ID to API key ID.` |
| `ungrant` | `Removed PERMISSION on connection CONNECTION_ID from API key ID.`、権限がなければ `API key ID did not hold PERMISSION on connection CONNECTION_ID.` |

名前はタブ・改行（`Cc`）を含まないため、タブ区切りは曖昧にならない。6 コマンドすべてで標準出力への書き込みと flush の失敗を扱い、終了コード 1 とする。既存コマンド（`doctor`・`migrate`）の出力処理の全面的な見直しは範囲外。

#### R1 で承認した事項

2026-12-07 に、R1 の指摘対応と合わせてユーザーが承認した。

- `list`: 見出し行なしのタブ区切り 6 列。API Key ID、名前、`created_at`、`expires_at`、`revoked_at`、状態の順。
- `permissions`: 見出し行なしのタブ区切り 2 列。Connection ID、権限の順。接続の `display_name` は出力しない。
- `revoke`・`grant`・`ungrant` の成功時の文は、上表の現行の文言を採用する。
- エラー・回復手順など人間向けの英語の診断文は、固定の外部契約としない。終了コード、標準出力の形式、診断に含める公開 ID と含めない秘密は契約とする。
- `ConnectionId` の `FromStr`（正規の小文字ハイフン付き UUID v7 だけを受け付ける）と `Display` を承認する。`ConnectionId::from_uuid` の受理範囲は変えない。

### 原本の出力と回復手順

- キー原本は、COMMIT 成功の確認後に、`ApiKeySecret` が所有するバッファから直接書き込む。整形済みのコピーは作らない。所有する秘密バッファは破棄時に消去する。標準ライブラリの出力バッファ、OS のコピーの消去は保証しない。
- COMMIT が `CommitAppliedWithError`: 原本を出力せず、キーは保存済みと報告する。表示された ID で `ie api-key revoke ID` を実行し、新しいキーを発行する。
- COMMIT が `CommitOutcomeUnknown`: 原本を出力せず、保存の成否が不明と報告する。診断には公開 ID と、成否不明になった時刻 T（IE の時計、RFC 3339・UTC。調査の補助情報）を含める。手順は [COMMIT の成否が不明な場合の回復手順](#commit-の成否が不明な場合の回復手順r2-p3-03) に従う。
- COMMIT が `CommitRejected`: 何も保存されていない。原本は出力しない。
- 保存後の出力失敗（書き込み、または flush の失敗）: 原本の一部または全部が既に書き込まれた可能性があり、取り消せない。flush だけが失敗した場合も、原本の全体が出力先に渡った可能性があるため成功としない。非ゼロ（1）で終了し、ID と失効・再発行の手順を stderr に出す（stderr も書き込めない場合は保証しない）。診断に原本を含めない。
- revoke・grant・ungrant は冪等である。成否不明の場合は、下記の手順で今の状態を確かめ、目的の状態でなければ再実行する。出力に失敗した場合は、変更が反映済みであることを stderr に出す。

#### COMMIT の成否が不明な場合の回復手順（R2 P3-03）

R2 で A 案を承認した。xid を使う新しい事後確認は実装しない。時刻 T と `pg_stat_activity` は調査の補助情報に限る。R1 の手順（`pg_stat_activity` の照会が 0 行になれば元の COMMIT は確定している、とする手順）は撤回した。

COMMIT の送信後に応答も状態照会も得られない場合、PostgreSQL のバックエンドはまだ COMMIT を処理している可能性がある（同期レプリケーションの待機など）。その間、別のセッションからは未反映に見え、後で反映され得る。IE には元の処理の結果も終了も確かめる手段がない。そのため、成否不明と報告し、判断に必要なことを示す。次の 3 つを区別する。

| 問い | 分かること |
| --- | --- |
| 元の COMMIT が反映されたか | IE には分からない。今の DB の状態からも、過去の特定のトランザクションの結果は確定しない |
| 元の処理が終わったか | IE には分からない。終わった根拠が得られない限り、成否不明のままとする |
| 今の DB の状態が目的の状態か | `list`・`permissions` で確かめられる。ただし、元の処理が続いていれば後で変わり得る |

次のことは、未反映や終了の根拠にならない。

- 一定の時間を待ったこと。
- `list` に ID がないこと。元の処理が続いている間は、何回確かめても見えない。
- `revoke ID` が「キーが存在しない」と答えること。確定前の行は見えないため、待たずに返る。
- 時刻 T を使った `pg_stat_activity` の照会が 0 行になること。次の場合は、元の COMMIT が続いていても 0 行になる（R2 の試験で確認）。
  - 元のセッションで `track_activities` が無効で、トランザクションの開始時刻が記録されない。
  - 照会するロールに、他のロールの活動情報を見る権限がない。開始時刻が見えない。
  - IE の時計が PostgreSQL の時計より遅れていて、T がトランザクションの開始より前になる。

`create` の場合:

1. 診断に表示された公開 ID を控える。原本は出力されておらず、再表示もできない。
2. `ie api-key list` にその ID があれば、`ie api-key revoke ID` で失効させる。
3. ID がなくても、未発行と断定しない。必要なら新しいキーを発行する。新しいキーは別の ID で、元のキーとは関係がない。
4. 控えた ID は、以後 `list` で見つかった時点で失効させる。元の処理が終わった根拠が IE の外で得られた場合に限り、その後の `list` の結果を元の処理の結果として扱える。

発行された可能性のあるキーは無権限で、原本はどこにも出力されていない。ただし、見つけて失効させるまで、回収できない有効なキーとして残る可能性がある（残存リスク）。

`revoke`・`grant`・`ungrant` の場合:

1. `ie api-key list` または `ie api-key permissions ID` で、今の状態が目的の状態か確かめる。目的の状態であっても、元の操作が反映されたとは限らない。別の管理操作の結果かもしれない。
2. 目的の状態でなければ、他の管理者による変更を考慮したうえで、同じコマンドを再実行する。3 つの操作は冪等で、すでにある状態は変えない。無条件には再実行しない。他の管理者の変更によって状態が変わっていれば、その意図を優先する。
3. 同じキーへの管理操作は、キー行のロックで直列化される（6 節）。元の操作がまだ COMMIT 中であれば、再実行はその終了を待ってから行われる（R2 の試験で確認）。そのため、再実行が成功した時点で同じキーへの元の操作は終わっており、後から反映されることはない。ただし、元の操作が反映されたかどうかは分からないままである。

その他:

- IE は、自動の再試行、セッションの自動終了（`pg_terminate_backend` など）、原本の回復を行わない。
- COMMIT の 3 分類、`StoreError`、Phase 2 の COMMIT 判定のインターフェースは変えない。
- xid による事後確認（成否不明のエラーに xid を持たせ、`pg_xact_status` で問い合わせる）は、後続の改善候補とする。Phase 2 のインターフェースの変更を要するため、R2 では実装しない。

## 8. HTTP・ルーティング

- Public Router は `/health`・`/ready` の現契約を維持する。キーが 0 件でもサーバー起動を妨げない。Phase 3 は本番の Router を変更せず、業務ルートも検証用ルートも追加しない。
- 将来の業務 API は Protected Router に登録し、`Router::route_layer(middleware::from_fn_with_state(store, api::authenticate))` で認証する。認証に成功すると `AuthenticatedKey` を Request Extensions に挿入し、`Authorization` ヘッダーを除去する。失敗時は Handler を実行しない。
- 認可は Middleware だけで終わらせず、Handler が Storage の `authorize_read`・`authorize_refresh` を呼ぶ。Phase 3 で未使用の汎用 Application trait 等は作らない。
- OAuth Callback・Webhook は将来、別の信頼境界で扱い、通常の API キー認証を流用しない。

### Bearer の構文（D6）

- 認証は単一の `Authorization` ヘッダーに限る。ヘッダーが複数あれば拒否する。URL、クエリ、Body、Cookie、他のヘッダーは認証情報として読まない。
- 値は、ASCII の大文字小文字を区別しないスキーム名 `Bearer`、1 個以上の ASCII 空白（0x20）、83 バイトの正規形のトークンの順。タブ、トークンの複数指定、余分な値、不正な形式は拒否する。

### エラーの優先順位（D5）

1. ルート不一致 → 404。メソッド不一致 → 405（`Allow` ヘッダーを維持）。ルートとメソッドの判定は認証より先に行う（`route_layer` は一致したルートだけを包む）。
2. ルートとメソッドが一致し、認証に失敗 → 401。
3. 認可で、キー無効 → 401、権限なし（接続の不存在を含む）→ 404、別の権限だけある → 403。アクセス権のない主体に Connection の存在を明かさない。

不正な UUID のパスパラメーターに対する 400・404 の契約は Phase 7 で定める（D11）。

### HTTP エラー契約

業務 API のアプリケーションエラーは `{"error":{"code":"...","message":"..."}}` の JSON。クライアントは code で分岐する。型付き内部エラーを `ApiError` と `IntoResponse` で変換する。

| HTTP | code | message |
| --- | --- | --- |
| 400 | bad_request | Invalid request. |
| 401 | unauthorized | Invalid or missing API key. |
| 403 | forbidden | Permission denied. |
| 404 | not_found | Resource not found. |
| 405 | method_not_allowed | Method not allowed. |
| 500 | internal_error | Internal server error. |
| 503 | service_unavailable | Service unavailable. |

- 401 は欠落、不正形式、未知 ID、不一致、失効、期限切れを区別せず、`WWW-Authenticate: Bearer` を付ける。認可時にキー無効を検出した場合も 401。
- DB エラーの分類（D11）: プール取得の失敗、DB 接続の失敗、通信の失敗、応答の期限超過（`StoreError::Database`・`AccessError::TimedOut`）は 503。保存データの不整合と内部不変条件の違反は 500。無効な API キーは 401。既存の型付きエラーで分類し、エラー文字列から原因を推測しない。DB 障害を 401・403 にしない。
- 内部の SQL やドライバのエラーを外部へ出さない。5xx の原因は型付きエラーとしてログに記録する。ヘルスチェックの JSON は変更しない。
- アプリケーションが生成するエラーの JSON 化を保証する。HTTP パーサや接続切断など、アプリケーションに届く前の異常は対象外。

## 9. 秘密情報・セキュリティ

- 原本とハッシュは秘密型。Debug は固定のマスク表示、Display・Serialize・Clone は設けず、所有する秘密バッファを `zeroize` で消去する。SHA-256 の内部状態は sha2 の `zeroize` feature で消去する。HTTP・SQL ドライバ・標準ライブラリ・OS のコピーの消去は保証しない。
- 名前の判定（R3 R2-N03）: 拒否した名前を IE はコピーせず、判定の一時バッファは生成時から `Zeroizing` で消去する（[7 節](#入力検証と終了コードd7d9d10)）。
- 保存済みのハッシュ（R1 P3-04）: 認証で読んだ行から、ハッシュを `&[u8]` として借用し、`ApiKeyHash` の中へ 1 回だけコピーする。中間の `Vec<u8>` などのコピーを作らない。`ApiKeyHash` はヒープ上の固定長配列（`Box<[u8; 32]>`）を所有し、移動でスタックにコピーを残さず、破棄時に消去する。行の他の列（期限・失効時刻）の復号やその範囲の検証が失敗した場合、ハッシュの長さが不正な場合、照合や判定の後のどの経路でも、IE が作ったコピーは `ApiKeyHash` の破棄で消える。消去は復号の順序ではなく型の所有で保証する。SQLx の行バッファ・受信バッファ、OS のコピーの消去は保証しない。
- 全ログレベルで原本、ハッシュ、Authorization、DB 接続文字列、秘密パラメーター、リクエスト全体を出さない。診断は ID と固定の分類で行う。外部向けエラーは内部パス・スタックトレース・外部トークンを含まない。
- SQL はパラメーター化。待受は既存のループバック限定。別ホスト間は TLS 等の保護が必要。ブラウザにキーを埋め込まない。
- 公開運用向けのレート制限・不正検知・IP 制限・mTLS・監査 DB・Secret Manager・自動交換は後続で検討する。認証だけで本番公開の安全性を保証しない。形式の正しいキーは毎回 DB を参照するため、プールを枯渇させる DoS の対策が公開運用では別途必要。

## 10. テストと完了条件

### 単体

形式（83 文字、UUID v7、32 バイトの正規 Base64URL、旧 46 文字形式の拒否）、不正入力、生成失敗、SHA-256 の既知ベクトル、原本・ID の改変、ハッシュの直接送信の拒否、時刻境界（固定時刻で期限と同時刻も無効）、認可の判定表、名前と日時の規則、Bearer の構文、HTTP エラーの JSON、CLI の出力形式と出力失敗、clap の終了コード。定数時間比較はライブラリの使用をコードレビューで確認する。標本の非重複だけで乱数の安全性を証明したとしない。

### 実 PostgreSQL

空 DB への 0001〜0005、Phase 2 の DB への 0004・0005 の追加適用、チェックサムと既存データの保持、履歴の不整合・未適用の拒否、全 PK・UNIQUE・FK・CHECK、不正な保存値の拒否、メタデータだけの一覧、付与・剥奪・失効・CASCADE、COMMIT の 3 分類（既存の障害注入基盤による）。

### 認可・HTTP

K1 =（C1 read/refresh、C2 read）、K2 =（C2 refresh）、K3 = 無権限の全組み合わせ（C1 の K1 は両操作成功、K2・K3 は両操作 404。C2 の K1 は read 成功・refresh 403、K2 は read 403・refresh 成功、K3 は両操作 404）。未知の接続 404、失効・期限切れ 401。欠落・重複・不正なヘッダー、未知 ID、誤った Secret、DB 障害 503、内部不整合 500、JSON とヘッダー、Extensions、Authorization の除去、失敗時に Handler・業務処理を実行しないこと、本番に試験用ルートがないこと、公開ヘルスチェックの回帰。

### 期限・キャンセル（D2）

実 PostgreSQL で、応答の停止、Future のキャンセル、プールの枠の回復、後続リクエストの成功、停止処理との競合を確認する。

返却の期限（R1 P3-01）: 1 接続のプールで、試験用プロキシが正常な返却の ping だけを止める（ping は検出し、他の通信は転送する）。認証・認可（Read・Refresh）・HTTP・停止処理・管理操作（`grant`。Phase 2 の書き込みと同じ `acquire`・`begin_write` の経路）・`storage::check`・Migration 履歴の確認のそれぞれで、ping を止めた事実、`RETURN_TIMEOUT` 内の枠の回復、枯渇中の要求が 2 秒の期限で `TimedOut`（HTTP 503）になること、回復後の要求が別のバックエンドで成功すること、停止処理が 10 秒の期限内に終わりプールが閉じること、返却中の実行時の終了で枠が失われないこと、通常の返却で同じバックエンドを再利用することを確認する。確認時間、枯渇中の期限、枠の回復、停止の時間を分けて記録する。

Tokio の外での破棄（R2 R1-N02）: 認証、Read 認可、キーの一覧（確定した接続）を、それぞれ実行の途中で止める。止める方法は、行レベルセキュリティのゲートで文を待たせることで、試験は `pg_stat_activity` でその待機を同期して確かめる。止めた処理の Future を、どの実行時のコンテキストにも入っていないスレッドで破棄する。次を確認する。
- panic しないこと。
- 枠がその場で戻り、接続がプールに残らないこと。
- 放棄されたバックエンドが終わること。
- 別の実行時での後続の認証が、別のバックエンドで成功すること。

### 並行処理

Grant×Grant、Grant×Revoke、Grant×Ungrant、Revoke×Revoke、Grant×Connection 削除、認証×Revoke、認可×Ungrant、異なるキーの操作。意図した競合を明示的に同期して確認する。Read の同一スナップショットの境界は、行レベルセキュリティで認可を止める試験で確認する。本番の業務処理の試験は Phase 6・7 に引き継ぐ。

### CLI・秘密情報

実バイナリで 6 コマンドの正常系・異常系、終了コード、未知 ID、冪等性、複数権限の原子性、Migration の不整合、DB 障害、COMMIT 結果の不明、stdout の障害。原本は確定後の `create` の出力だけに現れ、他のコマンド・エラー・ログ（TRACE まで）・HTTP・Debug に原本・ハッシュがないこと。出力失敗の試験は、COMMIT 前に出力しないこと、意図しない再出力がないこと、失敗の報告を確認する（出力済みの部分の非露出は要求しない）。試験専用の資格情報を使い、試験の証跡に原本を不必要に残さない。

R1 の追加: 引数（ID・名前・期限・未知のオプション・余分な引数）に置いたダミーのキーとハッシュが stdout・stderr・ログ（TRACE）に現れず、終了コード 2 で DB に接続しないこと、`--help`・`--version` の回帰（P3-02）。COMMIT を確定前に止めて CLI の接続を切った場合の成否不明（終了コード 1、空の stdout、診断の公開 ID）、ゲートの解放前後の `list` と失効（P3-03。終了の確認を前提とした R1 の試験は R2 で置き換えた）。flush だけの失敗（成功とせず、`create` は公開 ID と失効・再発行の案内、原本の非再掲）。乱数の取得失敗を ID と Secret で別々に注入し、パニックせず型付きエラーで、キーを出力せず DB に接続しないこと（P3-05。注入は関数の単位で行い、実 OS の乱数源は変えない）。年の範囲の境界（P3-06）。

R2 の追加:
- P3-03: COMMIT の確定前に接続が切れた場合に、成否不明のまま判断を誤らないこと。
  - `list` に出ないこと、`revoke` がキーを見つけないこと。
  - `pg_stat_activity` の照会が 0 行になるのに COMMIT がまだ待っていること（`track_activities` の無効、権限の不足、時計の遅れの各場合）。COMMIT の待機は `pg_locks` で確かめる。
  - その後キーが保存されること。
  - 同じキーへの再実行が元の操作を待つこと。
- R1-N03: `argv[0]` にダミーのキーとハッシュを置いた実バイナリで、Usage・ヘルプ・バージョン・引数の誤りに現れないこと。Unix だけで確認する（Windows は `argv[0]` を別に指定する手段が標準ライブラリにない）。
- R1-N04: キー・16 進数・標準 Base64・URL-safe Base64 の名前が終了コード 2 で拒否されること。
  - DB に接続せず、保存されないこと。
  - stdout・stderr・TRACE ログに再掲しないこと。
  - 通常の名前が使えること。
  - 保存済みの名前の再構築でも拒否されること。
- P3-06: 3 つの時刻のそれぞれを範囲外にした保存データで、次を確認する。
  - 認証・Read 認可・Refresh 認可・管理操作が保存データの不整合になること。
  - HTTP の 3 つの経路が 500 になること。
  - CLI が終了コード 1 で、秘密を出さないこと。
  - 時計の異常を注入した `revoke` が何も書き込まないこと。

R3 の追加:
- R2-N01: 試験用 PostgreSQL の共有メモリの解放は、記録した ID への `shmctl(IPC_STAT)` の答えで判定する。EINVAL（macOS・Linux）と EIDRM（Linux）だけを解放と数え、記録した key と同じ key のセグメントは残存とし、それ以外（EACCES、別の key、その他のエラー）は観測できないとして試験を失敗させる。分類の単体試験、起動中の存在・正常停止後の消滅、stale PID 試験の明示停止・Drop、witness の生存。
- R2-N02: `min_connections` が 0 のプール（IE 自身のもの、明示したもの）を受理し、1・2 のプールを `PostgresStore::new`・`storage::check`・`check_history` が型付きエラーで拒否すること、`serve` の `/ready` が 503 になること。既存の Tokio の外での破棄、再利用、返却の ping の停止、停止処理の試験を維持する。
- R2-N03: 保存済みの名前（キー、16 進数、標準 Base64、URL-safe Base64）を、単独で、範囲外の時刻と組み合わせて、復号できない時刻と組み合わせて再構築し、値を出さずに保存データの不整合になること。CLI の拒否（R1-N04 の試験）を維持する。
- R2-N04: `created_at`・`expires_at`・`revoked_at` の範囲外、期限と作成時刻の前後関係の違反で `permissions` が保存データの不整合になる（CLI は終了コード 1、stdout は空、秘密なし）。時刻が正しい有効・期限切れ・失効済みのキーの権限、権限なしのキー、未知のキー。キーの時刻と権限を同じスナップショットから読むこと（行レベルセキュリティで止めた間に付与と時刻の破損を確定させる）。
- 設計判断 2: 時計の注入の試験を `postgres-tests` feature の入口で維持し、失効済みのキーでは時計を読まないこと。
- Windows（未実施、[記録](phase-3-record.md#r3-windows-の追加検証)）: 強制終了した postmaster の残りのプロセスを Job Object が回収すること、stale PID が別のクラスタを止めないこと、明示停止・Drop の両経路（`a_killed_postmaster_has_its_remaining_processes_reclaimed_by_its_job`）。

### 回帰・実機

既存の [開発・検証手順](development.md) の隔離試験基盤と手順を維持する。

```sh
cargo build --locked --bin ie
cargo fmt --all --check
cargo clippy --locked --all-targets -- -D warnings
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo test --locked
cargo test --locked --all-features
```

Windows・macOS・Ubuntu の実 PostgreSQL、Docker の PostgreSQL、CI を区別して PASS・FAIL・NOT RUN・BLOCKED・N/A で記録する。Ubuntu ネイティブの未実施は前 Phase の承認で自動的に除外されない。合格件数ではなく、承認した契約と不変条件を満たすかで判定する。

Phase 3 の完了時の結果: Windows・macOS の実 PostgreSQL、Docker Compose の PostgreSQL、CI（Ubuntu の実 PostgreSQL を含む）は PASS。Ubuntu ネイティブ実機は NOT RUN で、2026-12-10 にユーザーが完了条件からの除外を承認した。[最終検証結果](phase-3-record.md#最終検証結果)

完了条件: 承認設計と実装の一致、Migration・6 CLI・認証認可基盤の完成、秘密情報の非漏洩、データ分離と競合の契約、回帰と必要な実機検証、独立レビュー（Critical は必須修正、High は原則修正、Medium は対応判断を明記）、修正と再検証、記録の整備、ユーザーによる主要コードの理解、残存リスクの承認、ユーザーの最終承認。

## 11. 後続 Phase への引き継ぎ

| Phase | 範囲と認可との関係 |
| --- | --- |
| 4 | HTTP Transport、Todoist Provider。タイムアウト、リトライ、外部レート制限、ページング、Domain 変換。外部 API の日時にも D9 の小数秒の扱いを適用する。外部トークンは入力として扱い、接続登録は Phase 5 |
| 5 | OAuth、Credentials（AES-256-GCM・DB 外の暗号鍵）、接続登録・削除、トークン更新、ローカル管理 CLI、接続作成と権限付与の契約 |
| 6 | Refresh Service、`authorize_refresh` を使う Refresh 認可、ジョブ、Single-flight、取得・検証・原子保存、障害・失効・接続削除との競合 |
| 7 | Read API（`authorize_read` とキャッシュ参照を同一トランザクションに統合）、認可された接続一覧、保存データと状態の参照、通常 CLI（HTTP 経由）、クライアント契約、不正な UUID パスの 400・404、リクエスト単位の期限の再検討（認証と認可で各 2 秒、接続の回収に最大 5 秒）。Phase 2 の読み取り（`begin_snapshot` を含む）を、最初の本番利用の前に必ず、返却の期限を持つ `PooledConnection` へ移す。移すまでは本番の経路から呼ばれない状態を保つ（R1 P3-01、R2 で延期を承認）。COMMIT の成否不明の xid による事後確認は改善候補（R2 P3-03） |
| 8 | Docker 運用、秘密管理・TLS・ネットワーク、実 Todoist E2E、複数キー・接続の分離、失効・復旧、運用文書、総合検証 |

MVP 後: Polling は Connection 単位で IE がスケジュール・実行し、Dashboard は許可された設定変更を要求できる。`manage_polling` は将来の設定権限の候補。設定者の失効時に継続する条件は未決定。Webhook は外部サービスから IE が受信し、署名検証と対象特定を行う案。手動・定期・イベント更新は同一の Refresh ユースケースを再利用する。IE からの変更通知も認可された購読者に限定する。これらは本 Phase の実装対象外。

## 12. 参照

- [Phase 3 の開発・検証記録](phase-3-record.md)
- [Notion 設計判断記録](https://app.notion.com/p/42b859347e84812fadafd9d80a36a475)
- [アーキテクチャ](architecture.md) · [開発ロードマップ](roadmap.md) · [Phase 2 の詳細設計](phase-2.md) · [開発・検証手順](development.md)
