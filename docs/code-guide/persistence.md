# 永続化層

[参照コミットとガイド一覧](README.md) · [アプリケーション基盤](foundation.md)

`storage` は PostgreSQL への接続と Migration を管理する。`PostgresStore` は Connection、取得状態、Todoist のキャッシュ、API キーと権限の読み書きを担当する。Todoist のデータについては、呼び出し元が構築した Domain 値を受け取り、読み出すときも DB の行を Domain のコンストラクタに通す。

## 構造と寿命

```mermaid
flowchart TD
    store["PostgresStore · 必要な間 clone 可<br/>pool: PgPool"]
    pool["PgPool · コマンドの実行中に共有"]
    conn["PooledConnection · Repository の書き込みやアクセス確認 1 回<br/>conn: PoolConnection / unsettled: bool"]
    tx["Transaction · READ COMMITTED の書き込み 1 回"]
    pending["PendingCommit · 書き込みの BEGIN から COMMIT 開始まで"]
    sent["SentCommit · COMMIT 送信後から成否確認まで<br/>xid: TransactionId / result"]
    snap["ResourceSnapshot · 読み取り結果を呼び出し元が所有<br/>state: ResourceState / items: Vec"]
    state["ResourceState<br/>connection_id / resource<br/>last_attempt_at / last_success_at<br/>last_error_code / last_error_message"]
    connection["Connection · DB から復元する Domain 値<br/>id / provider / display_name / created_at / updated_at"]
    key["ConnectionId / Resource · 値として保持する取得対象"]
    items["TodoistTask または TodoistProject<br/>検証済み Fields を所有"]
    store -->|ハンドルを所有・clone で共有| pool
    pool -->|接続を貸し出す| conn
    tx -->|conn フィールドを可変借用| conn
    pending -->|unsettled フィールドを可変借用| conn
    tx -->|COMMIT で消費、結果を渡す| sent
    store -->|READ ONLY の同一スナップショットから構築| snap
    snap -->|所有| state
    snap -->|Vec が所有| items
    store -->|取得・復元| connection
    connection -->|ConnectionId を保持| key
    state -->|ConnectionId と Resource を保持| key
    migration["migration::run · migrate 1 回"] -->|専用接続を所有| dedicated["PgConnection · セッション advisory lock の単位"]
```

`CommitOutcome` は `Committed`、`NotApplied`、`AppliedWithError`、`Unknown` の四つで、[`commit.rs`](../../src/storage/commit.rs) を Repository と Migration が共有する。書き込みの `PooledConnection` は未確定の間 `unsettled`。その間に drop されると、接続を再利用せず閉じる。キャッシュ一覧は SQLx の読み取り専用 `Transaction` を使う。

## 最初に読むコード

1. [`todoist_tasks.rs`](../../src/storage/store/todoist_tasks.rs) の `replace_todoist_tasks` と `list_todoist_tasks` を並べて読む。プロジェクト版は [`todoist_projects.rs`](../../src/storage/store/todoist_projects.rs) に同じ形で実装されている。
2. [`store/mod.rs`](../../src/storage/store/mod.rs) の `lock_resource`、`begin_write`、`send_commit`、`finish_commit` を読み、[`commit.rs`](../../src/storage/commit.rs) の `commit_outcome` と [`pooled.rs`](../../src/storage/pooled.rs) の `Drop` まで進む。
3. [`connections.rs`](../../src/storage/store/connections.rs) の `create_connection` で取得状態の初期行を作る箇所、[`resource_states.rs`](../../src/storage/store/resource_states.rs) の `record_refresh_attempt` と `record_refresh_failure` で状態だけを更新する箇所を読む。
4. [`todoist_tasks.rs`](../../src/storage/store/todoist_tasks.rs) の `TaskRow` と `TodoistTask::try_from` から [`domain/todoist/task.rs`](../../src/domain/todoist/task.rs) の `TodoistTask::new`、[`domain/todoist/due.rs`](../../src/domain/todoist/due.rs) の `Due` に進む。
5. Migration は [`migration.rs`](../../src/storage/migration.rs) の `check_history` と `migrate` を比較し、`run` → `apply_pending` → `apply` → `end_session` を読む。API キーの Repository は [認証・セキュリティ](security.md) からたどる。

## Repository の呼び出し図

```mermaid
flowchart TD
    replace["PostgresStore::replace_todoist_tasks · todoist_tasks.rs"] --> unique["check_unique_ids · store/mod.rs"]
    replace --> acquire["PostgresStore::acquire · store/mod.rs"]
    acquire --> checkout["PooledConnection::acquire · pooled.rs"]
    replace --> begin["begin_write · store/mod.rs"]
    replace --> lock["lock_resource · store/mod.rs"]
    lock --> provider["check_provider · store/mod.rs"]
    replace -->|チャンクごと| insert["insert · todoist_tasks.rs"]
    replace --> success["mark_success · store/mod.rs"]
    replace --> send["send_commit · store/mod.rs"]
    send --> current["TransactionId::current · commit.rs"]
    replace --> finish["finish_commit · store/mod.rs"]
    finish --> outcome["commit_outcome · commit.rs"]
    outcome -->|セッションが使える場合に一度| status["status · commit.rs"]
    outcome -->|状態を照会した後| decide["decide · commit.rs"]
    list["PostgresStore::list_todoist_tasks · todoist_tasks.rs"] --> snap["PostgresStore::open_snapshot · store/mod.rs"]
    snap --> bs["PostgresStore::begin_snapshot · store/mod.rs"]
    snap --> cp["connection_provider · store/mod.rs"]
    snap --> provider
    snap --> read["read · store/resource_states.rs"]
    list --> restore["restore_all · todoist_tasks.rs"]
    restore -->|行ごと| item["TodoistTask::try_from · todoist_tasks.rs"]
    item --> new["TodoistTask::new · domain/todoist/task.rs"]
    list --> fs["finish_snapshot · store/mod.rs"]
```

## キャッシュ置換と COMMIT の異常系

```mermaid
sequenceDiagram
    participant U as Repository 呼び出し元
    participant R as replace_todoist_tasks
    participant C as PooledConnection / Transaction
    participant D as PostgreSQL
    U->>R: ConnectionId とタスクのスライスを渡す
    R->>R: check_unique_ids
    R->>C: acquire / begin_write
    C->>D: BEGIN READ COMMITTED
    R->>D: lock_resource、Connection 行 FOR KEY SHARE → ResourceState 行 FOR UPDATE
    R->>D: 対象 Connection のタスクを DELETE
    loop 入力の各チャンク
        R->>D: insert、値はパラメータバインド
    end
    R->>D: mark_success、成功時刻を記録しエラーを消去
    alt BEGIN 後から COMMIT 送信前までの任意の段階でエラー
        R->>C: Transaction を drop し、SQLx が ROLLBACK を予約
        R-->>U: エラー、置換を公開しない
    else COMMIT に進む
        R->>D: TransactionId::current
        R->>C: unsettled=true、Transaction を消費して COMMIT を一度送る
        Note over C,D: 行ロックは PostgreSQL のトランザクション終了で解放
        opt セッションが続く
            R->>D: finish_commit、同じ接続で pg_xact_status を一度照会
        end
        alt 成否を確定
            R->>C: unsettled=false、drop 後は期限付きでプールへ返却
            R-->>U: Ok または確定した COMMIT エラー
        else 接続断、照会失敗または最終状態なし
            R->>C: unsettled のまま drop、接続を閉じる
            R-->>U: CommitOutcomeUnknown
        end
    end
```

`CommitAppliedWithError` は DB に書き込みが反映された場合のエラー。`CommitOutcomeUnknown` は呼び出し元から反映の有無を確定できない。いずれも `COMMIT` の自動再送はない。更新エラー時に前回データが残ることを読む際は、COMMIT 前の失敗とこの二つを切り分ける。

## キャッシュ一覧のスナップショット

```mermaid
sequenceDiagram
    participant U as Repository 呼び出し元
    participant R as list_todoist_tasks
    participant D as PostgreSQL
    U->>R: list_todoist_tasks(id)
    R->>D: begin_snapshot、REPEATABLE READ READ ONLY
    R->>D: connection_provider と resource_states::read
    alt Connection・Provider・状態が有効で、行を復元できる
        R->>D: 同じ Transaction でタスク一覧を SELECT
        R->>R: restore_all、状態とデータの不変条件を確認
        R->>D: finish_snapshot で COMMIT
        R-->>U: 状態と Vec を所有する ResourceSnapshot
    else 不正な参照・行、または DB エラー
        R->>R: 早期 return、保持中なら Transaction を drop
        R-->>U: StoreError
    end
```

## Migration の呼び出し図

次の図で `embedded` は入口側で評価され、履歴確認または適用関数へ `&Migrator` が渡される。

```mermaid
flowchart TD
    check["check_migrations · main.rs"] --> embedded["embedded · storage/migration.rs"]
    migrate["run_migrate · main.rs"] --> embedded
    check --> history["check_history · storage/migration.rs"]
    history --> ro["read_history_read_only · storage/migration.rs"]
    history --> complete["complete · storage/migration.rs"]
    migrate --> entry["migrate · storage/migration.rs"]
    entry --> limits["migrate_with_limits · storage/migration.rs"]
    limits --> run["run · storage/migration.rs"]
    run --> connect["connect · storage/migration.rs"]
    run --> repl["check_replication · storage/migration.rs"]
    run -->|advisory lock を取得| pending["apply_pending · storage/migration.rs"]
    pending -->|未適用ファイルごと| apply["apply · storage/migration.rs"]
    apply -->|COMMIT が期限内に返る| outcome["commit_outcome · storage/commit.rs"]
    pending -->|各ファイル後と最後| verify["read_verified_history · storage/migration.rs"]
    pending --> complete
    run -->|適用後または失敗時の該当経路| endfn["end_session · storage/migration.rs"]
    endfn -->|使用可能かつロックあり、unlock 後| held["holds_migration_lock · storage/migration.rs"]
```

## Migration の適用と中断

```mermaid
sequenceDiagram
    participant C as ie migrate
    participant M as migration::run
    participant D as 専用 PostgreSQL セッション
    C->>M: migrate(database, embedded())
    M->>D: connect、check_replication
    alt 構成が拒否された、または接続・ロック取得に失敗
        M-->>C: エラー、適用に進まない
    else SQLx のセッション advisory lock を取得
        M->>D: 履歴を照合、初回は履歴テーブルを作る
        loop 正常に進んでいる間、未適用ファイルごと
            M->>D: BEGIN、SQL 実行と履歴 INSERT、記録の読み返し
            M->>D: COMMIT と成否確認、履歴を再照合
        end
        alt 最後まで成功
            M->>D: 全履歴照合後に unlock、保持なしを確認して close
            M-->>C: 適用済みバージョン
        else 履歴不整合や適用・終了処理の失敗
            M->>D: 使えるセッションは終了処理、使えなければ drop
            M-->>C: MigrationFailure、適用済みと確認できたバージョンを保持
        end
    end
```

## 読むときの境界

- Connection による分離は、Repository の `WHERE connection_id = ...` と Migration の複合キーで追える。置換時は同じトランザクションでデータと成功状態を確定し、失敗記録は取得状態のエラー欄だけを更新する。取得開始・成功・失敗をつなぐ呼び出し元はこの範囲にはない。
- Migration を適用する CLI と `serve`／`doctor` の履歴確認は入口から別。SQL は [`migrations/`](../../migrations) にあり、結合試験は [`tests/postgres.rs`](../../tests/postgres.rs) が起点となる。テスト用クラスタやプロキシは製品の接続経路と別の実装。
- 保存形式とトランザクション境界は [Phase 2 の設計](../phase-2.md#トランザクションと並行処理)、実 PostgreSQL の結果は [Phase 2 の記録](../phase-2-record.md)、プール返却と認可時の扱いは [Phase 3 の設計](../phase-3.md#接続の取得返却破棄r1-p3-01) を参照する。
