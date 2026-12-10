# Phase 2 の開発・検証記録

## 承認と進捗

| 項目 | 状態 |
| --- | --- |
| 設計承認 | 2026-12-04 に永続化の基本契約と検証・完了条件を承認。最終調整 4 件は下記の個別承認を経て 2026-12-05 に完了。[詳細設計](phase-2.md) は **Approved** |
| 実装開始前の文書最終レビュー | R1 の M1〜M3・L1 の対応方針を 2026-12-05 に承認し、2 文書に反映。重点再レビューは完了し、設計文書は PR #3 で `main` にマージ済み。マージコミットは `f645563bc2398637edfbf637a479227445ac53be`（2026-12-05） |
| 実装開始 | 2026-12-05 にユーザーの「Integration Engine — Phase 2 永続化層の実装開始」の指示で開始。実装者は Claude Opus。`main` の上記コミットから `phase-2/persistence` を作成 |
| 実装・製品検証 | 2026-12-05 に実装と Windows 実機での検証を実施。R1 の対応後に同日再検証し、R2 の対応後に 2026-12-06 に再検証した（いずれもエージェント環境）。2026-12-06 にユーザーが通常の PowerShell で全 feature 5 回・全結合 10 回を実行し、すべて PASS。macOS ネイティブは初回 FAIL、試験補助コードの修正後は実装者 2 回と独立レビュー 3 回の結合試験が PASS。CI #12 の全 4 ジョブと修正後の Docker 実機再検証は PASS。Ubuntu ネイティブは環境構築未完了のため NOT RUN。[製品検証](#製品検証) · [環境別の検証記録](#残存する環境別検証の手順) |
| 独立レビュー | 2026-12-05 に Codex が R1 を実施（Critical 0、High 1、Medium 3、Low 3）。ユーザーが 7 件すべての対応を承認し、対応と再検証を実施した。[製品レビュー R1 の対応](#製品レビュー-r1-の対応) |
| 独立再レビュー（R1） | Codex が実施。当初の 7 件は Resolved 3、Partially Resolved 4、Unresolved 0。追加指摘は Critical 0、High 1、Medium 3、Low 1。2026-12-05 にユーザーが追加 5 件と Windows 試験基盤の残件の対応方針を承認し（R2）、対応と再検証を実施した。[製品レビュー R2 の対応](#製品レビュー-r2-の対応) |
| 独立再レビュー（R2） | Codex が実施。R2 の 6 項目と R1 の残件 4 項目はすべて Resolved。新規指摘は Low 1 件（R3-L01）だけで、承認済みの対応範囲で製品コードは承認可能と判定された。2026-12-06 にユーザーが R3-L01 を文書の修正だけで対応する方針を承認し、3 文書を修正した。[R2 の独立再レビューと R3-L01 の対応](#r2-の独立再レビューと-r3-l01-の対応) |
| macOS 修正の独立レビュー | 2026-12-06 に Codex が実施（Critical 0、High 0、Medium 1、Low 3）。4 件を本記録の修正で対応した。[独立レビューによる再検証](#独立レビューによる再検証修正後) |
| ユーザーによる主要コードの理解確認 | 完了。実装・検証結果とともにユーザー承認済み |
| ユーザーによる最終承認 | 2026-12-06 に最終承認。Phase 2 は **Completed**。[レビューと完了承認](#レビューと完了承認) |
| Git への最終反映 | 未完了。コミット・push・製品 PR 作成・`main` へのマージは別途承認待ち。[Git への最終反映](#git-への最終反映)<br>2026-12-07 追記: 完了。PR #4 で `main` にマージ済み。マージコミットは `daf03af4231f8ea701caf7c1580a25b207e1c55c`（2026-12-06）。[main へのマージ](#main-へのマージ2026-12-07-追記) |

永続化の基本契約の承認は Notion の「Phase 2 詳細設計」に基づく。最終調整の個別承認日と R1 の対応方針の承認日は、ユーザーの「Integration Engine — Phase 2 最終設計レビュー対応 R1」の指示に基づく。[Notion の設計判断記録](https://app.notion.com/p/42b859347e84812fadafd9d80a36a475)

共通文書整備は、独立再レビューと最終修正を経て 2026-12-04 にユーザーが完了承認した。PR #2 は `main` にマージ済みで、マージコミットは `e2762481fec6bf33b32deeb955a9e6721e376fe3`。今回の照合は同コミットを起点とする `docs/persistence-design` で実施した。Phase 2 製品の独立レビューは実装・検証後に行う。[Notion の承認記録](https://app.notion.com/p/42b859347e84812fadafd9d80a36a475) · [共通文書整備 PR #2](https://github.com/toppoun/integration-engine/pull/2)

## 詳細設計の更新経緯

| 日付 | 判断・作業 |
| --- | --- |
| 2026-12-04 | 永続化の基本契約、Repository・Migration・並行処理、検証と完了条件を承認 |
| 2026-12-04 | 個人・ワークスペース共通の Projects 18 列、Tasks の基本 18 列と日時 12 列の保存契約案を承認。ID・優先度の生値、日付・Floating・Fixed の区別、Deadline と Duration の組み合わせを保持する方針を決定 |
| 2026-12-04 | 公開 OpenAPI の両一覧の 200 応答、公式ガイド、同日参照した公式 SDK の型と HTTP 変換を照合。各列の型・NULL 許容性と JSON の欠損を [詳細設計](phase-2.md#物理スキーマ) に記載。公開資料だけを参照し、認証情報を使った Todoist API 通信は未実施 |
| 2026-12-04 | `Cargo.lock` の SQLx 0.9.1 のソースを確認し、Migration の適用前に確認すべき不正履歴とロック範囲を調査 |
| 2026-12-05 | 下表の個別承認を経て最終調整 4 件の文書反映が完了。詳細設計を Approved とした |
| 2026-12-05 | 最終設計レビュー R1 で Medium 3 件、Low 1 件を指摘。ユーザーが M1〜M3・L1 の対応方針を承認し、文書に反映 |

| 承認事項 | 個別承認日 | 決定内容 |
| --- | --- | --- |
| Inbox 属性 | 2026-12-04 | 個人用は真偽値をそのまま保持し、欠損のみ `false` にする。個人用の明示的な `null`・不正な型と、ワークスペース用の属性ありは変換エラー。ワークスペース用の欠損は `false`。変換は Phase 4 の Provider 層が担当。[Inbox 属性の変換](phase-2.md#inbox-属性の変換) |
| Due の `lang` | 2026-12-05 | `lang` を `Option<String>` とし、欠損・`null` は `None`。Fixed のゾーン名と各種別の `is_recurring`・`string` を必須とする。Due なしでは 8 列すべて NULL。Deadline・Duration は既存契約を適用。[Due、Deadline、Duration](phase-2.md#duedeadlineduration) |
| 順序キー | 2026-12-05 | 順序整数に加え、Projects に `order_key`・`default_order_key`、Tasks に `order_key` の NULL 可 `TEXT` を追加。Domain は `Option<String>`。Projects 20 列、Tasks 31 列の計 51 列。取得値の保存・復元を対象とする。[順序フィールドと保存対象外の属性](phase-2.md#順序フィールドと保存対象外の属性) |
| Migration の安全性 | 2026-12-05 | 埋め込み一覧の正常な先頭部分と一致するかを事前に全件検査する。SQLx ロックを取得した専用セッションで、適用後の履歴検査まで行う。COMMIT の失敗分類と追加検証は R1 の対応を含む詳細設計に従う。[Migration](phase-2.md#migration) · [追加の Migration 検証](phase-2.md#追加の-migration-検証) |

### 最終設計レビュー R1 の対応

| 指摘 | 対応内容 |
| --- | --- |
| M1 | PostgreSQL の明示的な COMMIT 拒否で未反映が確定したケースを、成否不明から区別した。[Migration の失敗分類](phase-2.md#migration-の失敗分類) · [Repository のエラー処理](phase-2.md#エラー処理) |
| M2 | すべての IE の日時カラムに `TIMESTAMP(6)` または `TIMESTAMPTZ(6)` を指定し、入力の受理条件、内部生成時刻の切り捨て、保存・復元時の精度を明記した。[日時の保存精度](phase-2.md#日時の保存精度) |
| M3 | 既存 18 項目に、Migration・Repository の COMMIT 判定と日時精度の合格条件を追加した。[検証と完了条件](phase-2.md#検証と完了条件) |
| L1 | 4 件の個別承認日と、最終調整の完了日を記録した |

## 公式仕様の調査根拠と結果

- Todoist の公式 OpenAPI 3.1（API バージョン 1）から `PaginatedList_AnyProjectSyncViewResponse_` とその個人・ワークスペース型、および `PaginatedList_ItemSyncView_` と `ItemSyncView` を確認した。両一覧の `results` と `next_cursor` は必須。ワークスペース・フォルダー ID は一覧応答では文字列で、Projects の検索パラメータでは整数である。[OpenAPI](https://developer.todoist.com/openapi.json) · [Get Projects](https://developer.todoist.com/api/v1/#tag/Projects/operation/get_projects_api_v1_projects_get) · [Get Tasks](https://developer.todoist.com/api/v1/#tag/Tasks/operation/get_tasks_api_v1_tasks_get) · [Pagination](https://developer.todoist.com/api/v1/#tag/Pagination)
- 個人用 `inbox_project` は GET の定義で必須、Sync ガイドでは Inbox 以外で欠損すると説明され、SDK では欠損時に `false`。ワークスペース用の定義には属性がない。Due・Deadline・Duration の外側はキー必須・値 NULL 可で、内部の必須性は GET の型から確定できない。公式ガイドは Due の三形式、日付のみの Deadline、正の整数と `minute` / `day` の Duration を示す。SDK は Due の `lang` を省略・NULL 可、Deadline の `lang` を必須とする。変換後の SDK と GET の生 JSON の契約を個別に記録した。[Sync の Projects](https://developer.todoist.com/api/v1/#tag/Sync/Projects) · [Due dates](https://developer.todoist.com/api/v1/#tag/Due-dates) · [Deadlines](https://developer.todoist.com/api/v1/#tag/Deadlines) · [Sync の Items](https://developer.todoist.com/api/v1/#tag/Sync/Items) · [公式 SDK の参照コミット](https://github.com/todoist/todoist-sdk-typescript/tree/9f1a21be2d0346bec777686271dff23cc8ed6167)
- 順序キーは GET の定義に追加されている。ワークスペースの `default_order` は Sync ガイドで移行中の整数値として説明される。保存対象の順序整数は現行 GET で必須で、該当応答プロパティには `deprecated` 指定がない。[OpenAPI](https://developer.todoist.com/openapi.json) · [Sync の Projects](https://developer.todoist.com/api/v1/#tag/Sync/Projects) · [Sync の Items](https://developer.todoist.com/api/v1/#tag/Sync/Items)
- SQLx は失敗記録と未知バージョンを適用前に検出する。チェックサムはループ内の順次比較で、後続の不一致に遭遇する前に未適用ファイルを実行し得る。SQLx の実行時間更新はファイルのコミット後に行われる。[SQLx 0.9.1 の Migrator](https://github.com/transact-rs/sqlx/blob/30f4eae0793ecaafbf6808623c84ff57e8001222/sqlx-core/src/migrate/migrator.rs#L227-L295) · [PostgreSQL 用 Migration 処理](https://github.com/transact-rs/sqlx/blob/30f4eae0793ecaafbf6808623c84ff57e8001222/sqlx-postgres/src/migrate.rs#L186-L264)

## 残存する制約と未確認事項

| 項目 | 未確認の事実・実装時の確認内容 |
| --- | --- |
| Projects | 対象 GET で個人用 `inbox_project` が実際に欠損する条件、数値のワークスペース・フォルダー ID の出現は未確認 |
| Due、Deadline、Duration | GET の実応答における内部属性の欠損・NULL 条件、別 `datetime` キーや異なるオフセット表現、Duration の量の上限は未確認 |
| 順序 | Projects の順序整数の上限と旧順序整数の提供期限は未確認。順序キーの比較は、並び替えが必要になる段階で設計する |
| Migration・Repository | 実装時に確認した SQLx の API、COMMIT の判定方法、障害注入方法は [実装・設計判断](#実装設計判断)、[製品レビュー R1 の対応](#製品レビュー-r1-の対応)、[製品レビュー R2 の対応](#製品レビュー-r2-の対応) に記録。未確認事項は [R1 後の未確認事項と残存リスク](#r1-後の未確認事項と残存リスク) と [R2 後の未確認事項と残存リスク](#r2-後の未確認事項と残存リスク) |

IE の保存・受理契約と、実応答で未確認の事実は [詳細設計](phase-2.md#残存する制約と未確認事項) に記載する。

## 実装・設計判断

### 対象

| 項目 | 内容 |
| --- | --- |
| ブランチ | `phase-2/persistence` |
| 起点コミット | `f645563bc2398637edfbf637a479227445ac53be`（`main` と同一）。実装は未コミットの作業ツリー |
| 主な依存関係 | `sqlx` 0.9.1 に `migrate`・`chrono`・`uuid` feature を追加（既定 feature なし）、`chrono` 0.4.45、`uuid` 1.29.3（`v7`）。`Cargo.lock` は追加のみ |

### 変更ファイルと責務

| ファイル | 責務 |
| --- | --- |
| [migrations/](../migrations) | `0001` connections（5 列）、`0002` resource_states（6 列）、`0003` todoist_projects（20 列）・todoist_tasks（31 列）。主キー以外の索引と ENUM はなし。`labels` の NULL 要素を CHECK で拒否（R1 の L-01） |
| [.gitattributes](../.gitattributes)・[build.rs](../build.rs) | SQL ファイルを LF に固定し、OS によらずチェックサムを一致させる。`migrations/` の変更で再ビルドする |
| [src/domain/](../src/domain/mod.rs) | 接続 ID（UUID v7）、Provider・Resource、取得状態、Todoist の Project・Task・Due・Deadline・Duration・Priority と不変条件、日時精度の検証、`DomainError` |
| [src/storage/migration.rs](../src/storage/migration.rs) | 埋め込み Migration、同期レプリケーション設定の事前確認（R2-H01）、履歴の事前検査・ファイルごとの検査・適用後の検査（R2-M01）、`ie migrate` の適用処理、成功履歴の書き込み検査、時間制限 `MigrationLimits`、セッションの終了処理と Migration ロックの識別（R2-L01）、読み取り専用の互換性確認、`MigrationError`・`StepError`・`CleanupError` |
| [src/storage/commit.rs](../src/storage/commit.rs) | 送信した COMMIT の結果を、成否にかかわらず同じセッションの `pg_xact_status` 1 回で判定する（R1 の H-01、R2-M02）。Migration と Repository が共有 |
| [src/storage/store/](../src/storage/store/mod.rs) | `PostgresStore` の 15 操作、トランザクションとロック順序、COMMIT の送信と判定、状態照会の期限と未確定の接続の処分（R2-M03）、行と Domain 型の変換、`StoreError` |
| [src/storage/mod.rs](../src/storage/mod.rs) | PostgreSQL がセッションを継続するエラーかの判定 `session_continues`、SQLSTATE の取得。Phase 1 の `StorageError` は変更なし |
| [src/main.rs](../src/main.rs)・[src/cli/mod.rs](../src/cli/mod.rs) | `migrate` サブコマンド。適用一覧を標準出力、終了処理の失敗と失敗分類を標準エラーに出力。`serve` はプール生成後・HTTP 待受前、`doctor` は接続確認後に履歴を確認 |
| [tests/postgres/](../tests/postgres) | `support.rs`（補助・障害注入）、`migration.rs`、`migration_cli.rs`（R1 の L-02）、`repository.rs`、`concurrency.rs` を追加。Phase 1 の試験は `serve`・`doctor` の前に `ie migrate` を実行 |
| [tests/postgres/proxy.rs](../tests/postgres/proxy.rs)・[tests/postgres/cluster.rs](../tests/postgres/cluster.rs) | Phase 1 の試験基盤。R1 で、試験用プロキシにバックエンドのメッセージ単位の転送と COMMIT 応答の障害注入 `CommitFault` を、クラスタに起動ごとの新しい Job Object（R1 の M-03）を追加。R2 で、プロキシにクライアントのメッセージ単位の転送、文の障害注入 `StatementFault`、実行した文の記録、接続ごとの応答停止を、クラスタに Windows の起動・終了処理の障害注入 `Fault` を追加 |

### 設計判断と根拠

- **Migration の適用処理**: SQLx の `Migrator::run` は後続のチェックサム不一致に達する前に未適用ファイルを実行し、COMMIT の結果も区別しない。このため、SQLx の履歴テーブル形式と SQLx 0.9.1 の PostgreSQL 実装の手順（同じトランザクションで SQL と `execution_time = -1` の成功履歴を記録し、COMMIT 後に実行時間を更新）を IE 側で再現した。専用の `PgConnection` で SQLx の `lock` を一度だけ取得し、`ensure_migrations_table`、`unlock` も SQLx の API を使う。プールは使わない。
- **事前検査**: 履歴を全件読み、埋め込み一覧の先頭部分とバージョン・チェックサム・成功状態を照合してから 1 件目を適用する。履歴テーブルがない・空の場合は初回適用とする。埋め込み一覧はトランザクション付きの単純な Migration で、バージョンが正の昇順であることも確認する。
- **COMMIT の判定**: R1 の H-01 で置き換え（[製品レビュー R1 の対応](#製品レビュー-r1-の対応)）、R2-M02 で COMMIT の成功時にも状態を照会するよう変更した（[COMMIT 結果の判定](#commit-結果の判定r2-m02r2-m03)）。当初の実装は COMMIT のエラーが重大度 `ERROR` なら明示的な拒否（未適用）としていたが、PostgreSQL 18 はコミット記録後のエラーも `ERROR` で送るため、この判定は誤りだった。
- **COMMIT 後の失敗**: 実行時間の更新や適用後の検査に失敗した場合も、COMMIT に成功したバージョンを適用済みとして報告する。試験でこの報告漏れを検出して修正した（下記）。
- **Repository のトランザクション**: 書き込みは `BEGIN ISOLATION LEVEL READ COMMITTED`、キャッシュ一覧は `BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY` で開始し、最初の参照前に分離レベルを確定する。書き込みは `connections` の `FOR KEY SHARE`、`resource_states` の `FOR UPDATE`、データ更新、COMMIT の順。COMMIT の失敗は `CommitRejected`・`CommitAppliedWithError`・`CommitOutcomeUnknown` に分け、再試行しない。いずれの場合も取得失敗状態は書かない。
- **分割 INSERT**: 1 文あたり 1,000 行。Tasks の 31,000 パラメータが PostgreSQL の上限 65,535 以下であることをコンパイル時に検査する。動的な SQL は `persistent(false)` で準備済み文をキャッシュしない。重複 ID は書き込み前に拒否する。
- **日時**: 生成時刻はマイクロ秒未満を切り捨てる。入力はナノ秒部分が 1,000 で割り切れない値、うるう秒、PostgreSQL の下限（紀元前 4714-11-24）未満を拒否する。chrono の上限（262142 年）は PostgreSQL の上限より小さいため、上限側の検査は不要である。
- **エラー**: 型付きエラーの文言にはフィールド名と SQLSTATE だけを含め、保存値・入力値・ドライバのメッセージ・接続文字列は含めない。読み込み時の未知の値や `infinity` などの復元不能な値は `InvalidStoredData` とする。
- **ProviderMismatch**: Provider は Todoist だけで両リソースを持つため、実 DB で発生させる手段がない。検査は実装済みで、未知の Provider の保存値が `InvalidStoredData` になることを試験した。

### 試験で検出して修正した不具合

COMMIT 後に `execution_time` の更新が失敗した場合、`MigrationFailure.applied` に当該バージョンが含まれず、適用済みのファイルを報告していなかった。COMMIT 成功直後に記録するよう修正し、`a_failure_after_commit_reports_the_file_as_applied` を再発防止試験とした。

## 製品レビュー R1 の対応

2026-12-05、Codex による Phase 2 製品の独立レビュー R1 は Critical 0、High 1、Medium 3、Low 3 を指摘した。同日、ユーザーが「Integration Engine — Phase 2 製品レビュー R1 対応」の指示で 7 件すべての対応方針を承認した。対応の起点は R1 時点の未コミットの作業ツリーで、差分の退避は `target/phase2-r1-backup/`（Git 管理外）にある。

| 指摘 | 状態 | 対応 |
| --- | --- | --- |
| H-01 COMMIT 結果の判定 | Fixed | COMMIT 直前に `pg_current_xact_id()` を取得し、COMMIT が `ERROR` を返して PostgreSQL がセッションを継続する場合だけ、同じセッションで `pg_xact_status` を一度照会する。`aborted` は未反映、`committed` は反映済み、それ以外・照会失敗・セッション喪失は成否不明。Migration に `CommitAppliedWithError` を、Repository に `StoreError::CommitAppliedWithError` を追加 |
| M-01 履歴書き込みの検査 | Fixed | 成功履歴の `INSERT` の作用行数 1 と、読み戻したチェックサム・成功状態の一致を COMMIT 前に確認する（`NotRecorded`）。`execution_time` の更新は作用行数 1 を確認する（`ExecutionTimeNotRecorded`） |
| M-02 Migration の時間制限と終了処理 | Fixed | 専用セッションに 5 つの PostgreSQL 設定を起動パラメータで与え、各段階に IE の待機期限を設けた。解錠は `pg_locks` で確認し、使えないセッションには何も送らず閉じる。[時間制限と終了処理](phase-2.md#時間制限と終了処理) |
| M-03 Windows の試験基盤の断続的な os error 5 | Fixed | 原因を特定し、起動ごとに終了処理を受けていない Job Object を使うよう試験基盤を修正（下記） |
| L-01 `labels` の NULL 要素 | Fixed | `0003` に `CHECK (array_position(labels, NULL) IS NULL)` を追加 |
| L-02 `ie migrate` の実 CLI 試験 | Fixed | `tests/postgres/migration_cli.rs` で実プロセスの失敗分類を試験 |
| L-03 chrono の上限年 | Fixed | `src/domain/time.rs` のコメントを 262142 年に修正。ロジックは不変 |

### H-01 の判定方法と根拠

この節は R1 時点の判定で、当時の事実として残す。COMMIT の成功時に照会しない判定は R2-M02 で変更し、状態照会には Repository で 5 秒の期限を設けた（R2-M03）。現行の判定は [COMMIT 結果の判定](#commit-結果の判定r2-m02r2-m03) を参照する。

- PostgreSQL 18.7 のソース（`xact.c` の `CommitTransaction`、`postgres.c` のエラー報告）で、コミット記録後のエラーがクライアントに `ERROR` として送られ、続くアボートが `PANIC` になることを確認した。重大度・SQLSTATE・SQLx のエラーであることは未反映の根拠にならない。
- COMMIT 前の失敗で COMMIT 自体がエラーを返すと、PostgreSQL はトランザクションをアボートしてアイドル状態に戻る。SQLx 0.9.1 の `Transaction::commit` は `ErrorResponse` で戻り、消費された `Transaction` の `Drop` が `ROLLBACK` を予約する。次の文の前に SQLx が `ROLLBACK` を送り、保留中の `ReadyForQuery` を読み切るため、同じセッションでトランザクション外の状態照会ができる。
- 状態ごとに用いる情報は次のとおり。

| 状態 | 用いる情報 | 判定 |
| --- | --- | --- |
| COMMIT 成功 | COMMIT の `CommandComplete` | 反映済み。照会しない |
| COMMIT が `ERROR`、照会で `aborted` | 事前に取得した xid8、同じセッションの `pg_xact_status` | 未反映（`CommitRejected`） |
| COMMIT が `ERROR`、照会で `committed` | 同上 | 反映済み（`CommitAppliedWithError`） |
| COMMIT が `ERROR`、照会が `in progress`・NULL・失敗・期限切れ | 同上 | 成否不明（`CommitOutcomeUnknown`） |
| COMMIT が `FATAL`・`PANIC`、I/O・プロトコルのエラー、IE の期限切れ | エラーの種類だけ。照会しない | 成否不明 |

- `in progress` と NULL は、照会が `ROLLBACK` の後に行われることと xid が新しいことから、実 PostgreSQL では発生させられない。`src/storage/commit.rs` の単体試験で判定を確認した。
- 実 PostgreSQL 18 でコミット記録後に `ERROR` が起きると、続く `PANIC` でセッションが終わるため、照会は失敗して成否不明になる。COMMIT が `ERROR` を返し、セッションが存続したまま照会が `committed` を返す状況を実 PostgreSQL で起こす方法は見つけていない。この経路は、実際にコミットした COMMIT の成功応答を試験用プロキシが `ERROR` に置き換えて試験した。
- Repository は書き込みにプールの接続を 1 本取得し、その上でトランザクションを実行する。成否不明の接続は `close_on_drop` でプールに戻さない。

### M-03 の原因と修正

[Windows の結合試験の断続的な失敗](#windows-の結合試験の断続的な失敗) の原因を次の手順で特定した。

1. 同じ手順を単純化した診断プログラム（リポジトリ外の一時ファイル）で、停止状態で生成した子の割り当てを計 2,580 回試した。内訳は新しい Job 960 回、再利用した Job 960 回、`TerminateJobObject` を発行した後に再利用した Job 660 回（実際に終了処理が行われたのは 646 回）で、主に 16 スレッドで並行させた。エージェント環境から直接実行した 2 回も、`cargo run` で Cargo の Job の下で実行した 1 回も失敗は 0 回で、再現しなかった。終了した子の `conhost.exe` が直後も Job に残ることは確認した。
2. `tests/postgres/job.rs` に一時的な診断を加えて全結合試験を既定の並列度で 3 回実行した（診断用で検証の回数には含めない）。失敗はそれぞれ 6・9・5 件の計 20 件。診断を出力した 19 件すべてが、`initdb` の後の `postgres` 起動での `AssignProcessToJobObject` の `ERROR_ACCESS_DENIED`（5）だった。残る 1 件は別の試験が期待と異なる起動エラーを受けたもので、アサーションがエラー文を出力しないため、同じ原因である可能性が高いが未確定。`ResumeThread` の失敗はなかった。
3. 19 件すべてで、割り当て先の Job には稼働中のプロセスがなく（ActiveProcesses 0、プロセス ID 一覧は空、累計 13）、直近では 5.7〜19.5 ms 前に `finish_process` の `terminate_remaining` が同じ Job に `TerminateJobObject` を発行していた。`initdb` の終了時に子孫（`conhost.exe` など）が残っていたためである。子は停止状態で稼働中（`STILL_ACTIVE`）、試験プロセスの Job 系列に属し、割り当て先には属していなかった。診断用に待機を 1・10・100 ms と順に置いて同じ割り当てを再試行すると、それぞれの段階で 4・8・7 件が成功した（起動自体は失敗として扱った）。
4. `AssignProcessToJobObject` の公式説明は、Job またはその親が終了処理中の場合に失敗するとしている。上記の観測から、終了処理の状態は最後のプロセスの終了後もしばらく続くと推定した。この持続時間は公式資料に記載がなく、推定である。試験プロセスはエージェント環境の Job（`JOB_OBJECT_LIMIT_BREAKAWAY_OK`）と Cargo の Job（`JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`）の下で動いていた。合成診断ではこの入れ子で失敗しなかったが、エージェントの Job の外（通常の PowerShell）での発生有無は確認していない。[AssignProcessToJobObject](https://learn.microsoft.com/en-us/windows/win32/api/jobapi2/nf-jobapi2-assignprocesstojobobject)

修正では、[`Cluster::launch`](../tests/postgres/cluster.rs#L205) が子を生成する前に [`replace_job`](../tests/postgres/cluster.rs#L256) で新しい Job に切り替える（行番号は R2 の対応後）。前の Job に稼働中のプロセスが残っていればエラーにする。再試行、並列度の削減、Job Object の無効化、所有範囲の変更、PID や名前による終了は行っていない。修正後は既定の並列度で全結合試験を 11 回、全 feature 試験を 1 回実行し、すべて成功した（[製品検証](#製品検証)）。

### 追加・変更した試験

| 試験 | 指摘 | 種別 | 確認内容 |
| --- | --- | --- | --- |
| `storage::commit::tests::only_final_statuses_decide_the_outcome` | H-01 | 単体 | `committed`・`aborted` だけが確定。`in progress`・NULL・その他は不明 |
| `storage::tests::errors_without_a_postgres_error_never_count_as_a_continuing_session` | H-01 | 単体 | I/O・プロトコル・プールのエラーではセッション継続とみなさない |
| `migration::tests::the_approved_limits_are_sent_to_the_migration_session_only`、`client_deadlines_follow_the_postgres_limits`、`only_a_postgres_error_leaves_the_session_usable` | M-02 | 単体 | 承認値と起動パラメータの文字列、IE 側の期限、セッションの再利用可否 |
| `domain::tests::chrono_ends_at_year_262142` | L-03 | 単体 | chrono の上限年と、マイクロ秒に切り捨てた `NaiveDateTime::MAX` |
| `migration::an_explicit_commit_rejection_is_a_definite_failure` | H-01 | 実 DB（ライブラリ） | 遅延制約トリガーの拒否が `aborted` と判定され、COMMIT 1 回、解錠済み |
| `migration::an_unconfirmed_commit_is_reported_as_unknown` | H-01 | 実 DB | 同期スタンバイ待ちの終了。DB は適用済み、成否不明、解錠は未確認として報告 |
| `migration::a_session_lost_before_the_commit_record_is_reported_as_unknown` | H-01 | 実 DB | COMMIT 中の遅延トリガー待ちで終了。DB は未適用、成否不明、COMMIT 1 回 |
| `migration::an_error_for_a_committed_file_reports_it_as_applied` | H-01 | 実 DB・プロキシ | コミット後の `ERROR` を未反映とせず `CommitAppliedWithError`。後続中止、解錠済み、再実行で続きを適用 |
| `migration::a_failed_status_query_leaves_the_outcome_unknown` | H-01 | 実 DB・プロキシ | `ERROR` の直後に切断。照会失敗で成否不明（DB は適用済み） |
| `migration::a_success_record_that_does_not_read_back_is_not_committed` | M-01 | 実 DB | BEFORE INSERT トリガーで履歴を抑止・改変。DDL も履歴も残らず、先行分保持、後続なし |
| `migration::a_suppressed_execution_time_update_reports_the_file_as_applied` | M-01 | 実 DB | BEFORE UPDATE トリガーで更新を抑止。適用済み・後処理失敗、後続なし |
| `migration::the_limits_apply_to_the_migration_session_only` | M-02 | 実 DB | ファイル内から見た 5 設定の値、Repository の接続は既定値 0、DB・ロール設定なし |
| `migration::waiting_for_the_migration_lock_ends_at_lock_timeout` | M-02 | 実 DB | 待機を `pg_blocking_pids` で確認後、10 秒以上で `55P03`。何も適用しない |
| `migration::a_ddl_lock_wait_ends_at_lock_timeout` | M-02 | 実 DB | DDL のロック待ちを確認後、`55P03` で未適用、後続なし |
| `migration::a_long_statement_ends_at_statement_timeout` | M-02 | 実 DB | `pg_sleep` の実行を確認後、短縮した `statement_timeout` で `57014` |
| `migration::a_stalled_commit_response_is_reported_as_unknown` | M-02 | 実 DB・プロキシ | COMMIT 応答の停止で IE の期限（短縮値で 5 秒）が切れ成否不明。サーバー側のロック解放後に再取得して続きを適用 |
| `migration::a_cancelled_or_terminated_step_stops_the_run` | M-02 | 実 DB | ロック待ち中の取り消しは `ERROR` で明示的に解錠、終了は `FATAL` で未確認として報告。再取得できる |
| `migration::an_abandoned_run_holds_the_lock_until_postgres_ends_the_session` | M-02 | 実 DB | IE のタスク取り消し後もバックエンドはロック待ちと Migration ロックを保持し、`lock_timeout` 後にセッションが終わって解放される |
| `migration_cli::migrate_cli_reports_definite_failures` | L-02・M-01 | 実 DB・実 CLI | 明示的な拒否、履歴の抑止、`execution_time` の更新失敗・抑止で終了コード 1、標準出力・標準エラーの全行、履歴、先行分保持、後続なし、秘密情報なし |
| `migration_cli::migrate_cli_reports_unknown_commit_outcomes` | L-02・H-01 | 実 DB・実 CLI | 未適用での応答喪失、コミット後の `ERROR`、状態照会の失敗 |
| `migration_cli::migrate_cli_reports_a_lost_commit_response_as_unknown` | L-02・H-01 | 実 DB・実 CLI | 適用済みでの応答喪失（同期スタンバイ待ちの終了） |
| `migration_cli::migrate_cli_gives_up_waiting_for_the_migration_lock` | L-02・M-02 | 実 DB・実 CLI | ロック待ちの `55P03` で終了コード 1 |
| `repository::an_error_for_a_committed_write_reports_it_as_applied` | H-01 | 実 DB・プロキシ | `CommitAppliedWithError`。書き込み 1 回、成功状態のまま失敗状態なし、同じ接続がトランザクション外で再利用される |
| `repository::a_failed_status_query_leaves_a_committed_write_unknown` | H-01 | 実 DB・プロキシ | `CommitOutcomeUnknown`。接続を再利用しない |
| `repository::a_session_lost_before_the_commit_record_is_unknown` | H-01 | 実 DB | `CommitOutcomeUnknown`。DB は未反映、COMMIT 1 回、失敗状態なし |
| `repository::the_schema_rejects_rows_the_domain_cannot_represent`（変更） | L-01 | 実 DB | 空配列・通常配列・`NULL` という文字列は受理、NULL 要素は `23514` |
| `repository::every_field_round_trips_unchanged`（変更） | L-01・L-03 | 実 DB | `NULL` という文字列ラベルの文字列表現、chrono の上限 `262142-12-31 23:59:59.999999` の往復 |

上表は R1 時点の内容である。`an_explicit_commit_rejection_is_a_definite_failure`・`an_unconfirmed_commit_is_reported_as_unknown`・`a_session_lost_before_the_commit_record_is_reported_as_unknown`・`a_success_record_that_does_not_read_back_is_not_committed` と実 CLI 試験は R2 で注入方法を変更し、COMMIT の結果を照会する試験を追加した（[R2 で追加・変更した試験](#r2-で追加変更した試験)）。

既存の試験は新しい型に合わせて期待値を更新した。合格条件は弱めていない。試験の待機・同期は、ゲートで止めたバックエンドを `pg_stat_activity`・`pg_blocking_pids` で確認してから障害を注入する。ゲートを使う試験の一部は、試験が待機時間を決めるため `lock_timeout` だけを 60 秒にした `MigrationLimits` を使う。製品の既定値は変更していない。

### 対応中に検出した試験の不備

- 接続の再利用確認で `now() = statement_timestamp()` を使ったが、拡張問い合わせプロトコルでは両者が一致しないため常に偽になった。`pg_stat_activity` の状態確認に改めた。
- 実 CLI 試験のゲートを `postgres` データベースで閉じたが、advisory lock はデータベースごとのため対象 DB の COMMIT を止められなかった。`Gate::close_in` で対象データベースに閉じるよう修正した。

### 障害注入と同期の方法

R1 時点の方法である。R2 で変更・追加した方法は [R2 の障害注入](#r2-の障害注入) に記録する。Migration の成否不明の試験は、R2 で同期スタンバイ待ちを使わない方法に置き換えた。

| 対象 | 方法 |
| --- | --- |
| COMMIT 前の失敗 | Migration 内の `SELECT 1 / 0` |
| COMMIT の明示的な拒否 | `DEFERRABLE INITIALLY DEFERRED` の制約トリガーで COMMIT 時に例外。トランザクション外のシーケンスで実行回数 1 を確認 |
| COMMIT の成否不明 | テスト専用クラスタだけに `ALTER SYSTEM` で存在しない同期スタンバイを設定して再起動し、対象トランザクションだけ `synchronous_commit = on`。`pg_stat_activity` で COMMIT の `SyncRep` 待ちを確認してから `pg_terminate_backend`。DB には実際にコミットされていることも確認 |
| COMMIT 後の失敗 | `_sqlx_migrations` の BEFORE UPDATE トリガー（例外、または `RETURN NULL` で 0 行） |
| コミット後の `ERROR`・状態照会の失敗 | 試験用プロキシがバックエンドのメッセージを 1 件ずつ転送し、COMMIT の `CommandComplete` を 1 回だけ `ErrorResponse`（`ERROR`、`XX000`）に置き換える。照会失敗はその直後に接続を閉じる。PostgreSQL は実際にコミット済み |
| COMMIT 中のセッション喪失（未反映） | 遅延制約トリガーが COMMIT 中にゲートを待つことを `pg_stat_activity` で確認してから `pg_terminate_backend` |
| COMMIT 応答の停止 | 試験用プロキシが COMMIT の応答を保留する |
| 成功履歴の抑止・改変 | `_sqlx_migrations` の BEFORE INSERT トリガー |
| ロック待ち・文のタイムアウト | 別トランザクションの `LOCK TABLE`、ゲートで止めた Migration、`pg_sleep`。待機を確認してから期限を待つ |
| クライアント側の中断 | 待機を確認してから IE のタスクを `abort` |
| 分割 INSERT 途中の失敗 | 2,500 件中 2,101 件目で例外を投げる BEFORE INSERT トリガー。シーケンスで 3 文目まで到達したことを確認 |
| 競合 | 試験が保持する advisory lock をトリガーで待たせ、`pg_stat_activity` と `pg_blocking_pids` で待機と待機先を確認してから解放 |
| 読み取りスナップショット | 非所有ロールの読み取り専用トランザクションだけを止める行セキュリティで、一覧の状態読み込み中に置換をコミット。`READ COMMITTED` に変えると失敗することを一時的な変更で確認済み |

### 主要な型・関数

R2 の対応後の行番号である。

- COMMIT の判定: [`TransactionId`](../src/storage/commit.rs#L39)、[`CommitOutcome`](../src/storage/commit.rs#L54)、[`Unconfirmed`](../src/storage/commit.rs#L67)、[`commit_outcome`](../src/storage/commit.rs#L82)、[`decide`](../src/storage/commit.rs#L115)、[`session_continues`](../src/storage/mod.rs#L70)
- Migration: [`MigrationLimits`](../src/storage/migration.rs#L69)、[`HistoryError`](../src/storage/migration.rs#L167)、[`StepError`](../src/storage/migration.rs#L209)、[`MigrationError`](../src/storage/migration.rs#L266)、[`CleanupError`](../src/storage/migration.rs#L361)、[`MigrationFailure`](../src/storage/migration.rs#L391)、[`migrate`・`migrate_with_limits`](../src/storage/migration.rs#L412)、[`run`](../src/storage/migration.rs#L450)、[`check_replication`](../src/storage/migration.rs#L513)、[`apply_pending`](../src/storage/migration.rs#L530)、[`apply`](../src/storage/migration.rs#L578)、[`end_session`](../src/storage/migration.rs#L706)、[`holds_migration_lock`](../src/storage/migration.rs#L762)、[`inspect`](../src/storage/migration.rs#L840)、[`applied_exactly`](../src/storage/migration.rs#L866)、[`check_history`](../src/storage/migration.rs#L401)
- Repository: [`STATUS_TIMEOUT`](../src/storage/store/mod.rs#L35)、[`StoreError`](../src/storage/store/mod.rs#L39)、[`acquire`](../src/storage/store/mod.rs#L134)、[`begin_snapshot`](../src/storage/store/mod.rs#L142)、[`open_snapshot`](../src/storage/store/mod.rs#L153)、[`WriteConnection`](../src/storage/store/mod.rs#L192)、[`begin_write`](../src/storage/store/mod.rs#L210)、[`send_commit`](../src/storage/store/mod.rs#L229)、[`finish_commit`](../src/storage/store/mod.rs#L243)、[`lock_resource`](../src/storage/store/mod.rs#L288)、[`mark_success`](../src/storage/store/mod.rs#L316)、[`replace_todoist_tasks`](../src/storage/store/todoist_tasks.rs)、[行の変換](../src/storage/store/todoist_tasks.rs#L190)
- Domain: [`time::now`・`check_local`](../src/domain/time.rs#L23)、[`DueDate`](../src/domain/todoist/due.rs#L10)、[`ConnectionId::from_uuid`](../src/domain/connection.rs#L17)
- CLI: [`check_migrations`](../src/main.rs#L110)、[`run_migrate`](../src/main.rs#L156)
- 試験基盤: [`CommitFault`](../tests/postgres/proxy.rs#L67)、[`StatementFault`](../tests/postgres/proxy.rs#L83)、[`Responses::requests`](../tests/postgres/proxy.rs#L275)、[`Responses::copy`](../tests/postgres/proxy.rs#L347)、[`at_commit`](../tests/postgres/support.rs#L213)、[`set_synchronous_standby_names`](../tests/postgres/support.rs#L188)、[`Fault`](../tests/postgres/cluster.rs#L46)、[`Cluster::start_in_job`](../tests/postgres/cluster.rs#L227)、[`Cluster::replace_job`](../tests/postgres/cluster.rs#L256)

## 製品レビュー R2 の対応

Codex による R1 の独立再レビューでは、当初の 7 件が Resolved 3、Partially Resolved 4、Unresolved 0 と判定され、追加で Critical 0、High 1、Medium 3、Low 1 が指摘された。2026-12-05、ユーザーが「Integration Engine — Phase 2 製品レビュー R2 対応」の指示で、追加 5 件と Windows 試験基盤の残件の対応方針を承認した。対応の起点は R1 の対応後の未コミットの作業ツリーで、起点コミット `f645563` は変わらない。Phase 2 の基本設計は維持し、指摘とその影響範囲に限定して変更した。

| 指摘 | 状態 | 対応 |
| --- | --- | --- |
| R2-H01 同期レプリケーション待ちによる Migration ロックの残留 | Fixed | 専用セッションで最初に `SHOW synchronous_standby_names` を文の期限内に取得し、空の場合だけ続行する。空でない場合（`SynchronousReplication`）と取得の失敗（`ReplicationCheck`）は、ロックの要求・履歴テーブルの作成・ファイルの SQL より前に `1` で終了する。運用条件を README に記載 |
| R2-M01 遅延処理による履歴の改変 | Fixed | 成功履歴の `INSERT` の後に `SET CONSTRAINTS ALL IMMEDIATE` を実行してから読み戻す。各ファイルの COMMIT と `execution_time` の更新の後に履歴を読み直し、埋め込み一覧の先頭からそのファイルまでと一致しなければ、そのファイルを適用済みとして報告して次のファイルを開始しない |
| R2-M02 正常な COMMIT 結果の確定 | Fixed | COMMIT の成否にかかわらず、同じセッションで `pg_xact_status` を一度だけ照会し、判定表で分類する。判定は Migration と Repository で共有 |
| R2-M03 Repository の状態照会の期限 | Fixed | 状態照会に内部定数 5 秒の期限を設け、期限切れは `CommitOutcomeUnknown`。COMMIT の送信直前から結果の確定までの接続を未確定とし、エラー・期限切れ・Future の破棄のいずれでもプールに戻さず閉じる |
| R2-L01 Migration ロックの識別 | Fixed | 解錠後の `pg_locks` の確認を、対象データベース・自セッション・SQLx のキー・advisory・`ExclusiveLock`・`granted` に限定した。ロックが残る場合（`StillHeld`）と確認の失敗（`Unconfirmed`）を区別する |
| M-03 の残件 Windows のプロセス回収試験 | Fixed | 起動ごとに新しい Job を使う方式は維持。Job 作成の失敗、割り当て前・割り当て後再開前の失敗、終了処理を確認できない場合の故障注入を恒久的な回帰試験として追加した。原因の記録（20 件中 19 件の相関、1 件は未確定）は [M-03 の原因と修正](#m-03-の原因と修正) のとおりで、原因が完全に解明されたとは扱わない |

### 同期レプリケーション構成の拒否（R2-H01）

- **位置**: [`run`](../src/storage/migration.rs#L450) は接続の直後、SQLx のロックの前に [`check_replication`](../src/storage/migration.rs#L513) を呼ぶ。ロックの前に置いたのは、拒否する構成でロックを要求・待機しないためと、前の実行のバックエンドがスタンバイ待ちのままロックを保持していても、ロックの期限切れではなく本来の理由で拒否するためである。履歴テーブルの作成とファイルの実行もこの後に行う。
- **期限と判定**: 取得は他の文と同じ文の期限（IE 側 65 秒、サーバー側 `statement_timeout` 60 秒）。空文字列だけを許可する。`FIRST`・`ANY`・`*` などの記法の区別はしない。
- **拒否後の終了**: ロックを要求していないため、解錠もその報告もしない。セッションが使える場合は通常どおり接続を閉じ、使えない場合（取得の喪失・期限切れ）は何も送らずに閉じる。
- **行わないこと**: `synchronous_commit` の変更、同期レプリケーションの無効化、サーバー設定の変更、バックエンドの自動終了・取り消し、監視専用接続、分散ロック。接続を閉じたことを根拠にサーバー側のロック解放を報告しない。
- **実行中の変更**: この設定は設定ファイルの再読み込みでのみ変わる（`sighup`）。実行中に変えないことを運用条件とし、IE は検出しない。ファイルごとの再確認は、確認と COMMIT の間の変更を防げないため行わない。
- **R1 の同期スタンバイ試験の整理**: Migration の成否不明（適用済み）の試験は、PostgreSQL がコミットした COMMIT の応答を試験用プロキシが捨てて接続を閉じる方法に置き換えた。Repository は同期レプリケーションを拒否しないため、同期スタンバイ待ちの終了の試験を維持し、スキーマはスタンバイを設定する前に `migrate` で作成する。製品経路の事前拒否は無効化していない。

### COMMIT 結果の判定（R2-M02・R2-M03）

SQLx 0.9.1 の `Transaction::commit` は `CommandComplete` であればタグを問わず成功を返す。このため COMMIT の成功も反映済みの根拠にせず、COMMIT 直前に読んだ自トランザクションの xid8 で、同じセッションに状態を一度だけ照会する（[`commit_outcome`](../src/storage/commit.rs#L82)、[`decide`](../src/storage/commit.rs#L115)）。

| SQLx の COMMIT の結果 | 状態照会 | Migration | Repository |
| --- | --- | --- | --- |
| 成功 | `committed` | 適用済み。`execution_time` の更新と履歴の検査に進む | 成功。接続をプールに戻す |
| 成功（`ROLLBACK` タグを含む） | `aborted` | 未適用（`CommitRejected`、SQLSTATE なし） | `CommitRejected`。接続を戻す |
| 成功 | `in progress`・NULL・その他 | 成否不明（`CommitOutcomeUnknown`、`NoFinalStatus`） | `CommitOutcomeUnknown`。接続を閉じる |
| 成功 | 照会の失敗 | 成否不明（照会のエラー） | `CommitOutcomeUnknown`。接続を閉じる |
| 成功 | 照会の期限切れ | 成否不明（`TimedOut`、文の期限） | `CommitOutcomeUnknown`（5 秒）。接続を閉じる |
| `ERROR`（セッション継続） | `committed` | 適用済み（`CommitAppliedWithError`） | `CommitAppliedWithError`。接続を戻す |
| `ERROR`（セッション継続） | `aborted` | 未適用（`CommitRejected`、COMMIT の SQLSTATE） | `CommitRejected`。接続を戻す |
| `ERROR`（セッション継続） | その他・失敗・期限切れ | 成否不明（COMMIT のエラー） | `CommitOutcomeUnknown`。接続を閉じる |
| `FATAL`・`PANIC`、I/O・プロトコルのエラー | 照会しない | 成否不明 | `CommitOutcomeUnknown`。接続を閉じる |
| COMMIT の応答が IE の期限内にない（Migration のみ） | 照会しない | 成否不明（`TimedOut`） | 該当なし。Repository の COMMIT 自体には新たな期限を設けない |

- 照会は最大 1 回で、再接続・ポーリング・再試行はしない。COMMIT 前の失敗は従来どおり未適用（Migration は `NotApplied`）として分類する。
- `pg_current_xact_id` と `pg_xact_status` は既定ですべてのロールが実行できる。管理者が権限を取り消した場合、xid の取得の失敗は COMMIT 前の失敗、照会の失敗は成否不明になる。
- 期限は、Migration では文の期限（65 秒）、Repository では [`STATUS_TIMEOUT`](../src/storage/store/mod.rs#L35)（5 秒、環境変数なし）。Repository の期限は COMMIT が戻った後の照会だけに適用し、他の SQL には一律の期限を設けない。

### 接続の処分とキャンセル時の安全性（R2-M03）

- [`WriteConnection`](../src/storage/store/mod.rs#L192) は書き込み 1 回分のプール接続で、`unsettled` が真のまま破棄されると `close_on_drop` によりプールに戻さず閉じる。[`send_commit`](../src/storage/store/mod.rs#L229) が xid を読んだ後、COMMIT の Future を最初にポーリングする前に `unsettled` を立てる。[`finish_commit`](../src/storage/store/mod.rs#L243) は PostgreSQL が状態照会に `committed` か `aborted` で答えた場合だけ `unsettled` を下ろす。
- このため、COMMIT 中・状態照会中のエラー、期限切れ、呼び出し側による Future の破棄のいずれでも、その接続は再利用されない。プールに戻すと、SQLx 0.9.1 は未読の応答を待つ ping を期限なしで実行し、その間プールの枠を占有する。
- COMMIT の送信前に Future が破棄された場合は、トランザクションの `Drop` が `ROLLBACK` を予約し、従来どおり SQLx の処理でプールに戻る。COMMIT 前の SQL に新たな期限は設けていない（範囲外）。
- 製品コードを一時的に変更した確認（変異試験）で、`close_on_drop` を外すと取り消しの試験が「the pool's only connection was not released」で失敗し、期限を外すと応答停止の試験が 60 秒以上終わらないことを確認した。確認後に製品コードを元に戻した（`target/phase2-r2-runs/mutation-01-store.log`）。

### 各ファイルの履歴確認の手順（R2-M01）

[`apply`](../src/storage/migration.rs#L578) と [`apply_pending`](../src/storage/migration.rs#L530) は各ファイルを次の順で処理する。

1. `BEGIN` し、ファイルの SQL を実行する。
2. `execution_time = -1` の成功履歴を `INSERT` し、作用行数 1 を確認する。
3. `SET CONSTRAINTS ALL IMMEDIATE` を実行する。それまでに予約された遅延制約・制約トリガーがここで実行され、失敗はそのファイルの未適用（`NotApplied`）になる。ファイルの文はすべて実行済みなので、ファイル自身の遅延制約の判定は COMMIT 時と変わらない。
4. 成功履歴を読み戻し、チェックサムと成功状態を確認する。不一致は未適用（`NotRecorded`）で、COMMIT を送らない。
5. xid8 を取得し、COMMIT を送って上表で判定する。
6. `execution_time` を更新し、作用行数 1 を確認する。
7. 履歴を全件読み直し、事前検査と同じ [`inspect`](../src/storage/migration.rs#L840) に加え、件数がそのファイルまでの数と一致することを [`applied_exactly`](../src/storage/migration.rs#L866) で確認する。不一致は `VerifyHistory`（`Failed`・`ChecksumMismatch`・`Gap`・`Unexpected` など）で、そのファイルを適用済みとして報告し、次のファイルを開始しない。ロールバック済みとは報告せず、自動修復もしない。

手順 3 で実行されたトリガーが `SET CONSTRAINTS ALL DEFERRED` で再び遅延させると、その処理は COMMIT 中に実行される。この経路は手順 7 で検出する。

### Migration ロックの識別（R2-L01）

- SQLx 0.9.1 の `generate_lock_id`（sqlx-postgres の `migrate.rs`）は、`current_database()` の UTF-8 バイト列の CRC-32/ISO-HDLC に `0x3d32ad9e` を掛けた正の `i64` をキーとして `pg_advisory_lock` を取る。PostgreSQL 18 の `crc32(bytea)` は同じ CRC（検査値 `0xCBF43926`）である。
- [`holds_migration_lock`](../src/storage/migration.rs#L762) は SQL で同じキーを求め、`pg_locks` の `locktype = 'advisory'`、対象データベースの OID、`pid = pg_backend_pid()`、`classid` が上位 32 ビット、`objid` が下位 32 ビット、`objsubid = 1`（`bigint` キー）、`mode = 'ExclusiveLock'`、`granted` の行だけを数える。
- ロックの取得と解放は SQLx の `lock`・`unlock` のままである。確認の結果は、なし（解錠済み）、あり（`StillHeld`）、確認の失敗（`Unconfirmed`）に分ける。ファイルが取った別キーなど他の advisory lock は数えず、解放もしない。PostgreSQL がセッションの終了時に解放する。

### Windows の回収試験の恒久化（M-03 の残件）

- [`Fault`](../tests/postgres/cluster.rs#L46)（Windows の試験専用）は、Job の作成、割り当て前、割り当て後・主スレッド再開前、終了処理の確認の 4 か所で一度だけ失敗させる。エラー文は `injected test fault: <場所>` で、OS エラーコードを持つ Win32 の失敗と区別できる。
- 故障を仕掛けた場合だけ、フィクスチャは子プロセスのハンドルを複製して保持し、試験が `WaitForSingleObject`・`GetExitCodeProcess` で終了を確認する。`job.rs` の起動処理を `assign` と `resume` に分けた。
- 回収は保持した `Child` のハンドルと専用 Job の `TerminateJobObject` で行い、PID やプロセス名による終了は行わない。
- 終了処理を確認できない場合は、試験用のディレクトリを削除せずにパスを報告する。

### R2 で追加・変更した試験

| 試験 | 指摘 | 種別 | 確認内容 |
| --- | --- | --- | --- |
| `storage::commit::tests::a_successful_commit_counts_only_when_postgres_reports_it_committed` | M02 | 単体 | SQLx の成功でも `committed` だけが成功、`aborted` は未反映、`in progress`・NULL・その他・照会の失敗・期限切れは不明。R1 の `only_final_statuses_decide_the_outcome` を置き換え |
| `storage::commit::tests::a_failed_commit_is_decided_by_the_final_status_only` | M02 | 単体 | COMMIT のエラー後の判定表 |
| `storage::migration::tests::the_history_after_a_file_must_end_at_that_file` | M01 | 単体 | 件数の不足は `Gap`、超過は `Unexpected` |
| `storage::migration::tests::errors_do_not_include_statement_details`・`only_a_postgres_error_leaves_the_session_usable`（変更） | H01・M02・L01 | 単体 | 新しいエラーの文言とセッションの再利用可否 |
| `migration::synchronous_replication_is_refused_before_anything_runs` | H01 | 実 DB | 空なら適用。履歴なしで単一の名前、履歴ありで `FIRST`・`ANY`・`*` の記法を拒否。履歴・スキーマ不変、ロックの要求なし（プロキシの記録）、advisory lock なし。Repository の新しい接続の設定値（`synchronous_commit` を含む）とロール・DB 設定が不変 |
| `migration::a_failed_replication_check_applies_nothing` | H01 | 実 DB・プロキシ | 設定の取得の喪失・期限切れで `ReplicationCheck`、何も作らず、ロックの要求なし |
| `migration_cli::migrate_cli_refuses_synchronous_replication` | H01 | 実 DB・実 CLI | 拒否と取得の失敗の終了コード `1` と標準出力・標準エラーの全行。設定を戻すと続きを適用 |
| `migration::a_deferred_rejection_fails_the_file_before_commit` | M01 | 実 DB | 遅延制約トリガーの拒否は `SET CONSTRAINTS` で起き、COMMIT 前の未適用（`P0001`）。そのファイルの COMMIT は送らず、トリガーの実行は 1 回 |
| `migration::a_success_record_that_does_not_read_back_is_not_committed`（変更） | M01 | 実 DB | 抑止、チェックサム・バージョンの改変、`INSERT` 後の改変、遅延トリガーによる改変の 5 種。COMMIT を送らず DDL も残らない |
| `migration::a_history_changed_at_commit_stops_the_run` | M01 | 実 DB | COMMIT 中の失敗記録化（`Failed`）、先行ファイルのチェックサム改変（`ChecksumMismatch`）、次のバージョンの記録（`Unexpected`）、記録の削除（`ExecutionTimeNotRecorded`）。いずれも適用済みとして報告し後続なし、COMMIT と状態照会は各 1 回、解錠済み。再実行は、不正な履歴を事前検査で拒否し、記録の削除ではファイル 2 の再実行が失敗し（`42P07`）、正しい成功記録の書き込みでは何もしない |
| `migration::an_explicit_commit_rejection_is_a_definite_failure`（変更） | M01・M02 | 実 DB | COMMIT 中に実行される例外で `CommitRejected`（`P0001`）。COMMIT と状態照会は各 1 回 |
| `migration::commit_outcomes_follow_the_final_status` | M02 | 実 DB・プロキシ | `ROLLBACK` タグ、COMMIT 要求の喪失、照会の喪失・応答停止、コミット後の `ERROR` の後の照会停止。COMMIT 1 回、照会は最大 1 回、DB の適用状態とロックの解放 |
| `migration::an_unconfirmed_commit_is_reported_as_unknown`（変更） | H01・M02 | 実 DB・プロキシ | 同期スタンバイ待ちから、コミット済みの COMMIT の応答喪失に変更。照会なしで成否不明 |
| `migration::a_session_lost_before_the_commit_record_is_reported_as_unknown`（変更） | M01・M02 | 実 DB | COMMIT 中の待機を確認してから終了（`57P01`）。DB は未適用、成否不明 |
| `migration::the_migration_lock_key_matches_sqlx` | L01 | 実 DB | SQLx の `lock` が取ったロックの `pg_locks` 上のキー・`objsubid`・モード・データベースが IE の算出と一致。`crc32` の検査値。`unlock` 後は 0 件 |
| `migration::only_the_migration_lock_decides_the_release` | L01 | 実 DB・プロキシ | ファイルが取った別キーがあっても解錠済み。他セッション・他データベースの同じキーに影響せず解放もしない。Migration ロックの二重取得で `StillHeld`、確認の文の喪失で `Unconfirmed`。別セッションから再取得できる |
| `migration_cli::migrate_cli_reports_definite_failures`（変更） | M01・M02 | 実 DB・実 CLI | COMMIT 前の拒否、COMMIT の拒否、COMMIT 中の履歴改変の終了コードと全行 |
| `migration_cli::migrate_cli_reports_unknown_commit_outcomes`・`migrate_cli_reports_a_lost_commit_response_as_unknown`（変更） | H01・M02 | 実 DB・実 CLI | 未適用の喪失は COMMIT 中の待機の終了、適用済みの喪失は応答の破棄に変更 |
| `repository::commit_outcomes_follow_the_final_status` | M02 | 実 DB・プロキシ | 通常の成功、`ROLLBACK` タグ（`CommitRejected`）、COMMIT の応答・要求の喪失、照会の喪失。COMMIT 1 回、照会は最大 1 回、失敗状態の上書きなし、確定した接続だけ再利用（接続 1 本のプールの PID） |
| `repository::a_stalled_status_query_is_unknown_within_its_deadline` | M03 | 実 DB・プロキシ | 照会の応答が保留されたことを確認後、COMMIT の成功後・エラー後とも 5 秒以上 6 秒未満で `CommitOutcomeUnknown`。後続の一覧が 2 秒以内に新しい接続で実行される |
| `repository::a_cancelled_write_never_returns_its_connection_to_the_pool` | M03 | 実 DB・プロキシ | COMMIT・照会の応答が保留されたことを確認してから Future を破棄。接続 1 本のプールで後続が 2 秒以内に新しい接続で実行される。確定した接続は再利用される |
| `repository::an_unconfirmed_commit_is_unknown_and_is_not_retried`（変更） | H01 | 実 DB | スタンバイの設定前に `migrate` でスキーマを作成するよう変更 |
| `cluster::a_failed_launch_reclaims_its_child_and_the_next_launch_owns_its_processes` | M-03 | Windows・注入 | 割り当て前・再開前の失敗。保持したハンドルで子の終了（終了コード 1）、Job の稼働数 0、PID ファイルなし。次の起動の新しい Job が全プロセスを所有し、前の Job は 0 のまま |
| `cluster::a_failed_job_creation_spawns_no_child` | M-03 | Windows・注入 | Job の作成失敗で子を生成せず、PostgreSQL のログも空。次の起動は成功 |
| `cluster::unconfirmed_cleanup_keeps_the_test_directories` | M-03 | Windows・注入 | 終了処理を確認できない場合にディレクトリを残し、エラーにパスを含める |

単体試験は R1 の 42 件から 44 件（1 件を置き換え、2 件追加）。CLI 試験は 8 件で変わらない。結合試験は 63 件成功・1 件 ignored から 77 件・1 件 ignored（14 件追加）。削除した結合試験はない。変更した試験の合格条件は弱めていない。COMMIT の明示的な拒否の検証は、`SET CONSTRAINTS` で COMMIT 前に移った遅延制約の試験とは別に、COMMIT 中に実行される処理で維持した。

### R2 の障害注入

| 対象 | 方法 | 結果の出所 |
| --- | --- | --- |
| 同期レプリケーションの設定 | テスト専用クラスタだけで `ALTER SYSTEM SET synchronous_standby_names` と `pg_reload_conf()`。管理用の接続で反映を確認し、試験の最後に空へ戻す | 実 PostgreSQL |
| COMMIT 中に実行される処理 | 対象の行の遅延トリガーが、`SET CONSTRAINTS ALL IMMEDIATE` で実行されると `SET CONSTRAINTS ALL DEFERRED` を実行して別表に行を挿入し、その表の遅延トリガーが COMMIT 中に処理を実行する（[`at_commit`](../tests/postgres/support.rs#L213)） | 実 PostgreSQL |
| COMMIT の拒否・COMMIT 中の待機と終了・COMMIT 中の履歴改変 | 上記の処理で例外、ゲートの待機（`pg_stat_activity` で確認後に `pg_terminate_backend`）、`_sqlx_migrations` の変更 | 実 PostgreSQL |
| `ROLLBACK` タグの応答 | 試験用プロキシが `COMMIT` の代わりに `ROLLBACK` を送る。PostgreSQL は中止して `ROLLBACK` タグで応答し、SQLx は成功を返す | 実 PostgreSQL の応答（要求をプロキシが置換） |
| COMMIT 要求の喪失 | プロキシが `COMMIT` を送らずに接続を閉じる。PostgreSQL は未反映 | プロキシ |
| COMMIT 応答の喪失 | プロキシが COMMIT の `CommandComplete` を捨てて接続を閉じる。PostgreSQL はコミット済み | プロキシ |
| コミット後の `ERROR` | R1 と同じく、コミット済みの COMMIT の応答をプロキシが `ERROR`（`XX000`）に置き換える。PostgreSQL 内部でコミット記録後に起きる `ERROR` は実 DB で再現していない | プロキシ |
| 状態照会・設定の取得・解錠の確認の喪失と応答停止 | プロキシが該当の文を送らずに接続を閉じる、または送った後のその接続の応答を保留する | プロキシ |
| 照会が始まったことの確認 | プロキシが記録した文の数と、PostgreSQL の応答を保留した回数を、停止・破棄の前後で比較する | プロキシ |
| 成功履歴の改変 | `_sqlx_migrations` の BEFORE INSERT トリガー、`INSERT` 後の文、遅延トリガー | 実 PostgreSQL |
| Windows の起動・終了処理 | 上記の `Fault`。Win32 の自然な失敗は発生させていない | 注入 |

### R2 の対応中に検出した問題

- `a_history_changed_at_commit_stops_the_run` の当初の想定では、COMMIT 中に次のバージョンの正しい成功記録を書き込まれた場合、再実行が拒否するはずだった。実際には、その実行のファイルごとの検査では検出できるが（`Unexpected`）、後の実行からは適用済みのファイルと区別できない。試験は再実行が何もしないことを確認する内容に改め、この制約を [詳細設計](phase-2.md#残存する制約と未確認事項) に記載した。
- 設定の取得に失敗した場合、ロックを要求していないのに解錠できなかった旨を報告していた。報告しないよう修正し、試験の期待値を合わせた。
- 最終検証を Claude Code の Bash ツール（Git Bash）から実行したところ、全 feature 試験 4 回すべてで `shutdown::serve_shuts_down_cleanly_on_os_signals` と `shutdown::preloaded_stderr_allows_http_and_bounds_shutdown` が「ie did not shut down at its deadline」で失敗した。単独でも再現し、PowerShell ツールからは成功した。Ctrl+C を無視する設定（`SetConsoleCtrlHandler(NULL, TRUE)`）は子プロセスに継承される（[SetConsoleCtrlHandler](https://learn.microsoft.com/en-us/windows/console/setconsolectrlhandler)）。Bash から、この設定を解除する中間プロセスを経由すると成功し、PowerShell から設定してから実行すると失敗した。Bash ツールから起動したプロセスがこの設定を継承し、`ie serve` が Ctrl+C を受け取らなかったと判断した。Bash 自体と Claude Code の起動方法のどちらによる設定かは確認していない。製品コードと試験は変更せず、最終検証は R1 と同じ PowerShell ツールから実行し直した。失敗した実行は下表に記録する。

## R2 の独立再レビューと R3-L01 の対応

Codex による R2 の独立再レビューの結果を、ユーザーの「Integration Engine — Phase 2 R3-L01 対応」の指示に基づいて記録する。対象の作業ツリー、環境、各試験の手順と詳細な結果は Codex の R2 独立再レビュー報告にあり、本記録にはこの指示に記載された範囲だけを転記した。

| 項目 | 結果 |
| --- | --- |
| R2 の 6 項目（R2-H01、R2-M01、R2-M02、R2-M03、R2-L01、M-03 の残件） | すべて Resolved |
| R1 の残件 4 項目（R1 の独立再レビューで Partially Resolved とされた H-01、M-01、M-02、M-03） | すべて Resolved |
| 新規指摘 | Critical 0、High 0、Medium 0、Low 1（R3-L01） |
| 製品検証項目 2・6・8（R1 の独立再レビューで FAIL） | PASS |
| 判定 | 承認済みの対応範囲で、製品コードは承認可能 |

2026-12-06、ユーザーが R3-L01 について、製品コードを変更せず文書の修正だけで対応する方針を承認した。

### 独立レビュワーの検証結果

実装者の反復試験（[R2 の対応後の検証](#r2-の対応後の検証)）とは別に、独立レビュワーが実施した結果である。

| 検証 | 結果 |
| --- | --- |
| 単体試験 | 44 件成功 |
| CLI 試験 | 8 件成功 |
| 実 PostgreSQL 結合試験 | 77 件成功、内部補助 1 件 ignored |
| 全 feature 試験 | 1 回実行し成功 |
| 結合試験の反復 | 1 回実行し成功 |
| 静的検証 | PASS |
| 非 ASCII のデータベース名での Migration ロックの互換性 | 独立に検証。関連する R2-L01 は Resolved で、新規指摘なし |
| 状態照会の権限不足 | 独立に検証。関連する R2-M02 は Resolved で、新規指摘なし |
| 実 PostgreSQL が返す `ROLLBACK` タグ | 独立に検証。関連する R2-M02 は Resolved で、新規指摘なし |

最後の 3 件は、実装者の試験では確認していなかった事項である（[R2 後の未確認事項と残存リスク](#r2-後の未確認事項と残存リスク)）。実装者の `ROLLBACK` タグの試験は、試験用プロキシが要求を置き換えたものだった。

### R3-L01 の対応

R3-L01 は、Windows の Ctrl+C による停止の運用条件に関する文書の指摘である。製品コード、試験コード、依存関係、Migration ファイルは変更していない。

| 文書 | 対応 |
| --- | --- |
| [README](../README.md#ie-の起動と診断) | Windows で Ctrl+C による正常停止を行うには、通知が IE に届く起動環境が必要なことを記載した。通常の PowerShell からの起動を推奨すること、Git Bash などでは Ctrl+C を無視する属性が親プロセスから継承される場合があること、通知が届かなければ正常停止処理と 10 秒の停止期限が始まらないこと、Phase 1 からの制約で Phase 2 の回帰ではないことを含む |
| [開発・検証手順](development.md#windows-の停止試験の実行環境) | Windows の停止試験の実行元を、エージェントの PowerShell ツール、ユーザーの通常の PowerShell、Git Bash、属性を意図的に設定・解除した診断に分けた。README と同じ条件を記載した |
| 本記録 | R2 の独立再レビューの結果、Windows の Ctrl+C に関する既知の制約、残存する環境別の検証と手順 |

### Windows の Ctrl+C に関する既知の制約

Windows の IE は、停止要求として Ctrl+C の通知だけを受け取る（[`shutdown_signal`](../src/api/mod.rs#L71)）。10 秒の停止期限は停止要求を受信してから始まる。Ctrl+C を無視する属性は親プロセスから継承されるため、この属性を持つ環境から起動した IE は Ctrl+C で停止せず、正常停止処理も期限も始まらない。[SetConsoleCtrlHandler](https://learn.microsoft.com/en-us/windows/console/setconsolectrlhandler)

この処理は Phase 1 の実装で、Phase 2 では変更していない。`src/api/mod.rs` は起点コミットから差分がなく、最後の変更は Phase 1 のコミット `0ee5dae` である。

| 条件 | 状態 | 根拠 |
| --- | --- | --- |
| エージェント（Claude Code）の PowerShell ツール経由 | PASS | R2 の全 feature 5 回、全結合 5 回（[R2 の対応中の試験実行](#r2-の対応中の試験実行) の 1〜10 回目） |
| Ctrl+C を無視する属性を継承する条件（Claude Code の Bash ツール） | FAIL | R2 の全 feature 4 回で停止試験 2 件が失敗（F1〜F4）。単独の実行も失敗（D1、D3） |
| 属性を意図的に設定・解除した診断 | 診断（検証の回数に含めない） | 解除すると PASS（D5）、設定すると FAIL（D6） |
| ユーザーの通常の PowerShell | PASS | 2026-12-06 に全 feature 5 回・全結合 10 回がすべて成功（[ユーザーの通常の PowerShell での検証](#ユーザーの通常の-powershell-での検証)） |

Bash ツールで観測した継承が、Git Bash 自体によるものか Claude Code の起動方法によるものかは確認していない。すべての Git Bash 環境で失敗するとは限らない。README と開発・検証手順への運用条件の明記は、Git Bash などでの停止の失敗を検証の対象から除外する承認ではない。FAIL の記録は残す。

## 製品検証

検証の判定基準と環境は [Phase 2 の検証と完了条件](phase-2.md#検証と完了条件) を参照する。

### R2 の対応後の検証

2026-12-06、`phase-2/persistence`、起点 `f645563bc2398637edfbf637a479227445ac53be` に R2 の対応までの未コミットの差分を加えた作業ツリーで実施した。OS とツールは R1 と同じ（下記の [環境とコマンド](#環境とコマンド)）。結合試験は `IE_TEST_POSTGRES_BIN` にテスト専用の PostgreSQL 18.7、`IE_TEST_SOCKET_DIR` に `target` を指定し、Claude Code の PowerShell ツールから実行した。出力は Git 管理外の `target/phase2-r2-runs/`（`final2-*.txt`）にある。

| コマンド | 結果 |
| --- | --- |
| `cargo build --locked --bin ie` | 成功 |
| `cargo fmt --all --check` | 成功 |
| `cargo clippy --locked --all-targets -- -D warnings` | 警告なし |
| `cargo clippy --locked --all-targets --all-features -- -D warnings` | 警告なし |
| `cargo test --locked` | 単体 44 件、CLI 8 件が成功 |
| `cargo test --locked --all-features -- --nocapture` | 上記に加え結合 77 件成功、1 件は内部用で ignored。既定の並列度で 5 回連続成功 |
| `cargo test --locked --features postgres-tests --test postgres -- --nocapture` | 78 件中 77 件成功、1 件 ignored。既定の並列度で 5 回連続成功 |
| `actionlint` | 成功（R2 で workflow は変更なし） |
| `docker compose --env-file .env.example config --quiet` | 成功（R2 で Compose は変更なし） |
| `git diff --check` | 問題なし。未追跡の新規ファイル 27 件は、末尾空白・CRLF・タブがなく、末尾が改行であることを別途確認 |

#### R2 の対応中の試験実行

失敗した回と診断を含め、R2 の対応中に実行記録を保存した結合試験をすべて記録する。

| 回 | 対象・実行元 | 結果 | 失敗の内容 |
| --- | --- | --- | --- |
| R2-1 | `migration::`、Bash ツール | FAIL（全件） | `IE_TEST_POSTGRES_BIN` の設定漏れで `initdb` が見つからず、全試験が PostgreSQL の起動前に失敗（実行環境の誤り） |
| R2-2 | `migration::`、Bash ツール | FAIL（29 成功、1 失敗） | `a_history_changed_at_commit_stops_the_run` の `record_next` の期待値の誤り（試験の不備、[R2 の対応中に検出した問題](#r2-の対応中に検出した問題)） |
| R2-3 | `migration_cli::`・`repository::`、Bash ツール | PASS（25 成功） | なし |
| R2-4 | `cluster::`、Bash ツール | PASS（7 成功） | なし |
| M1 | 変異試験（`repository::` の 2 件、製品コードを一時的に変更）、Bash ツール | 想定どおり FAIL | 取り消しの試験が失敗、応答停止の試験は 60 秒以上終わらず中断。検証の回数に含めない（[接続の処分](#接続の処分とキャンセル時の安全性r2-m03)） |
| F1〜F4 | 全 feature、Bash ツール | FAIL × 4（各 75 成功、2 失敗、1 ignored） | 4 回とも `shutdown::serve_shuts_down_cleanly_on_os_signals` と `shutdown::preloaded_stderr_allows_http_and_bounds_shutdown` が「ie did not shut down at its deadline」。決定的に再現したため 5 回目以降の実行を中止 |
| D1 | 停止試験 1 件、Bash ツール | FAIL | 単独でも再現 |
| D2 | 停止試験 1 件、PowerShell ツール（`IE_TEST_SOCKET_DIR` あり） | PASS | Ctrl+C の停止 29.1 ms |
| D3 | 停止試験 1 件、Bash ツール（`IE_TEST_SOCKET_DIR` あり） | FAIL | ソケットの場所によらない |
| D4 | 停止試験 1 件、PowerShell ツール（`IE_TEST_SOCKET_DIR` なし） | PASS | 213.9 ms |
| D5 | 停止試験 1 件、Bash ツールから Ctrl+C の無視を解除する中間プロセスを経由 | PASS | 105.0 ms |
| D6 | 停止試験 1 件、PowerShell ツールから Ctrl+C の無視を設定する中間プロセスを経由 | FAIL | D5 と合わせて原因を確認 |
| 1〜5 | 全 feature、PowerShell ツール | PASS × 5（各 単体 44・CLI 8・結合 77 成功、1 ignored） | なし |
| 6〜10 | 全結合試験、PowerShell ツール | PASS × 5（各 77 成功、1 ignored） | なし |

D1〜D6 は診断で、検証の回数に含めない。F1〜F4 の前に Bash ツールから実行した build・fmt・Clippy・`cargo test --locked` は成功した。R2 の対応後の最終コードでの全 feature 試験は 1〜5 回目、全結合試験は 6〜10 回目で、既定の並列度で各 5 回連続で成功した。

| 実測（1〜10 回目） | 結果 |
| --- | --- |
| Repository の状態照会の応答停止（5 秒の期限） | COMMIT の成功後 5.012〜5.041 秒、エラー後 5.008〜5.021 秒で `CommitOutcomeUnknown` |
| Migration の状態照会の応答停止（試験用に短縮した 2 秒の期限） | 2.080〜2.190 秒で成否不明 |
| Migration の `ROLLBACK` タグ、COMMIT 要求の喪失、状態照会の喪失 | 64.7〜216.5 ms で報告 |
| Windows の Ctrl+C の停止 | 通常時 28.7〜181.8 ms で `0`、stderr 満杯時 10.010〜10.062 秒で `1` |

### ユーザーの通常の PowerShell での検証

2026-12-06、ユーザーが Claude Code の外の通常の PowerShell で、[通常の PowerShell での確認手順](#通常の-powershell-での確認手順) の R2 用のコマンドを実行した。対象は `phase-2/persistence`、起点 `f645563bc2398637edfbf637a479227445ac53be` に未コミットの差分を加えた作業ツリーである。この検証で使った製品コードと試験コードは R2 対応後の内容で、文書を除くコード指紋は R3-L01 対応時の Windows 作業ツリーと一致した（[共通の前提](#共通の前提)）。

出力は Git 管理外の `target/phase2-r2-user-runs/` に UTF-16LE で保存された。終了コードはコンソールに表示され、ログには含まれないため、ユーザーの報告に基づく。

| コマンド | 回数 | 結果 | 根拠 |
| --- | --- | --- | --- |
| `cargo test --locked --all-features -- --nocapture` | 5 | PASS × 5 | 終了コード `0`（ユーザーの報告）。詳細ログ 5 回分（`all-features-1`〜`5`）で、各回 単体 44 件・CLI 8 件・結合 77 件が成功し、内部補助 1 件が ignored |
| `cargo test --locked --features postgres-tests --test postgres -- --nocapture` | 10 | PASS × 10 | 終了コード `0`（ユーザーの報告）。詳細ログが残るのは後の 5 回分（`postgres-1`〜`5`、19:48〜19:52 に終了）で、各回 77 件が成功し、1 件が ignored。最初の 5 回分の詳細ログは、後の 5 回が同じファイル名で上書きしたため残っていない |

全 15 回の終了コードは `0` である。保存された詳細ログ 10 回分は、すべての `test result` が `ok` で、`FAILED` を含む行も `os error 5`（M-03）もない。

| 実測（詳細ログ 10 回分） | 結果 |
| --- | --- |
| Windows の Ctrl+C の通常の停止 | 28.2586〜59.3185 ms で終了コード `0` |
| stderr が満杯の場合の期限付きの停止 | 10.0126589〜10.0237631 秒で終了コード `1` |

エージェントの PowerShell ツールでの結果（[R2 の対応後の検証](#r2-の対応後の検証)）とは別の環境の結果として記録する。

#### ログ中のメッセージの確認

詳細ログ 10 回分には、次の 2 種類のメッセージが各回 1 回ずつ出ている。いずれも試験の失敗ではない。

1. `cluster::stale_pid_file_cannot_stop_another_owned_test_cluster` の `panicked at tests\postgres\cluster.rs:448:9:`（ログでは行の途中で折り返されている）と、続く `could not clean up test PostgreSQL: owned PostgreSQL already exited (exit code: 1)`。同じ試験は `ok` で成功している。エージェントの PowerShell ツールでの 10 回（`target/phase2-r2-runs/final2-*.txt`）にも各回 1 回ずつ出ている。
   - 発生元: [`stale_pid_file_cannot_stop_another_owned_test_cluster`](../tests/postgres/cluster.rs#L587) は、自身が起動・所有する PostgreSQL を `Child::kill` で強制終了し、PID ファイルの PID を、同じ試験が起動・所有する別のクラスタ（証人）の PID に書き換える。Rust 1.100.1 の標準ライブラリは Windows の `Child::kill` で `TerminateProcess` に終了コード `1` を渡し、表示の `exit code: 1` はこの強制終了による。2 回目の繰り返しでは、このクラスタを `catch_unwind` の中で破棄する。[`Drop for Cluster`](../tests/postgres/cluster.rs#L352) は停止に失敗すると [`cleanup_error`](../tests/postgres/cluster.rs#L444) でパニックし、試験はそのメッセージに `owned PostgreSQL already exited` が含まれることを確認する。ログの出力は、Rust の既定のパニック処理が捕捉の前に標準エラーへ書いたものである。
   - 後始末: 停止処理は PID ファイルではなく、保持している子プロセスで状態を確認する。既に終了しているため停止要求を送らない（[`require_running`](../tests/postgres/cluster.rs#L365)）。続く [`finish_process`](../tests/postgres/cluster.rs#L328) は、Windows では専用 Job Object に残るプロセスを終了し、所有する子プロセスの回収を確認してから一時ディレクトリを削除する。試験は、Job のプロセス数が 0 であること、データとソケットのディレクトリが残っていないこと、証人のクラスタが稼働し続けていることを確認し、最後に証人を停止する。PID ファイルの書き換えで他のプロセスを停止しないことを確かめる試験で、意図したとおりの出力である。
2. 各ログの先頭の `NativeCommandError` を含む数行。cargo が標準エラーに出力したビルド完了の行（`Finished ...`）を、PowerShell がエラーレコードとして表示したものである。試験の実行前の出力で、結果には影響しない。

### 環境とコマンド

2026-12-05、`phase-2/persistence`、起点 `f645563bc2398637edfbf637a479227445ac53be` に未コミットの実装差分を加えた作業ツリーで実施。下表は R1 の対応後の最終コードでの結果である。R1 前の結果は [Windows の結合試験の断続的な失敗](#windows-の結合試験の断続的な失敗) に残す。

| 項目 | 内容 |
| --- | --- |
| OS | Windows 11 Home 10.0.26200 |
| ツール | rustc・cargo 1.100.1、PostgreSQL 18.7（テスト専用の `initdb`・`postgres`）、actionlint 1.7.12、Docker Compose v5.8.0（単体バイナリで静的検証のみ）、Git 2.52.0 |
| Docker | Docker Engine なし |

| コマンド | 結果 |
| --- | --- |
| `cargo build --locked --bin ie` | 成功 |
| `cargo fmt --all --check` | 成功 |
| `cargo clippy --locked --all-targets -- -D warnings` | 警告なし |
| `cargo clippy --locked --all-targets --all-features -- -D warnings` | 警告なし |
| `cargo test --locked` | 単体 42 件（Phase 2 は 30 件、うち Domain 17 件）、CLI 8 件が成功 |
| `cargo test --locked --all-features -- --nocapture` | 上記に加え結合 63 件成功、1 件は内部用で ignored。1 回実行 |
| `cargo test --locked --features postgres-tests --test postgres -- --nocapture` | 64 件中 63 件成功、1 件 ignored（Phase 2 の追加は 48 件、うち R1 で 19 件）。M-03 の修正後、既定の並列度（16）で 11 回連続成功 |
| `actionlint` | 成功（R1 で workflow は変更なし） |
| `docker compose --env-file .env.example config --quiet` | 成功（R1 で Compose は変更なし） |
| `git diff --check` | 問題なし。未追跡の新規ファイルは末尾空白がないことを別途確認 |

結合試験は `IE_TEST_POSTGRES_BIN` にテスト専用の PostgreSQL 18.7、`IE_TEST_SOCKET_DIR` に `target` を指定した。各試験は専用の一時クラスタを使い、開発用の DB と Compose には接続していない。実行はすべて Claude Code の PowerShell ツールから行った。試験プロセスはエージェント環境の Job と Cargo の Job の下で動く。

#### R1 の対応中の試験実行

失敗した回を含め、R1 の対応中に実行した結合試験をすべて記録する。出力は Git 管理外の `target/phase2-r1-runs/` に保存した。

| 回 | 対象 | 結果 | 失敗の内容 |
| --- | --- | --- | --- |
| 1 | `migration::`・`repository::` | FAIL（37 成功、2 失敗） | `repository::an_error_for_a_committed_write_reports_it_as_applied` は試験の不備（接続の再利用確認）。`repository::a_session_lost_before_the_commit_record_is_unknown` は PostgreSQL の起動失敗で、出力の絞り込みにより本文は未取得（M-03 の可能性が高い） |
| 2 | 1 回目の起動失敗の試験だけ | PASS（1 成功） | 診断のための再実行 |
| 3 | `migration_cli::` と 1 回目の不備を直した試験 | FAIL（4 成功、1 失敗） | `migration_cli::migrate_cli_reports_unknown_commit_outcomes` の試験の不備（ゲートのデータベース） |
| 4 | 3 回目の失敗試験だけ | PASS（1 成功） | ゲートの修正後 |
| 5 | `repository::` と `migration::migrate_applies` | FAIL（15 成功、2 失敗） | 2 件とも os error 5 による PostgreSQL の起動失敗（M-03） |
| D1〜D3 | 全結合試験（`job.rs` に一時的な診断を追加） | FAIL（6・9・5 件失敗） | M-03 の診断用。検証の回数に含めない（[M-03 の原因と修正](#m-03-の原因と修正)） |
| 6〜11 | 全結合試験（M-03 の修正後、`job.rs` を起点に戻した後） | PASS × 6（各 63 成功、1 ignored） | なし |
| 12 | `cargo test --locked`（整形後） | PASS（単体 42、CLI 8） | なし |
| 13 | `cargo test --locked --all-features`（整形後） | PASS（単体 42、CLI 8、結合 63 成功・1 ignored） | なし |
| 14〜18 | 全結合試験（整形後の最終コード） | PASS × 5（各 63 成功、1 ignored） | なし |

6〜11 回目と 14〜18 回目の間の差分は `cargo fmt` による整形だけである。最終コードの全結合試験は 13・14〜18 回目の 6 回で、すべて成功した。

### 検証結果

R2 の対応後の最終コードで、全 feature 試験と全結合試験をそれぞれ既定の並列度で 5 回連続実行し、すべての項目を再確認した（[R2 の対応後の検証](#r2-の対応後の検証)）。R1 の独立再レビューで FAIL とされた項目 2・6・8 は、承認された R2 の契約を基準に判定した。各行の「R2:」は R2 で追加・変更した確認である。同期レプリケーション構成の事前拒否の試験と、同期スタンバイ待ちの終了による成否不明の試験（Repository）は別の試験である。

| 検証対象 | 結果 |
| --- | --- |
| Domain 単体試験。表現可能な日時の受理と、過精度・表現不能な日時の拒否を含む | PASS（Windows）。`src/domain/tests.rs` の 17 件。chrono の上限年 262142 年を含む |
| Migration の初回・追加適用、全適用済みでの再実行、互換性、COMMIT 前の確定失敗・ロールバックと適用中止。[明示的拒否・成否不明と再試行の検証](phase-2.md#追加の-migration-検証) を含む | PASS（Windows・実 PostgreSQL）。初回適用で 62 列・型・NULL 制約・主キーのみの索引・CASCADE を確認。再実行で履歴不変。明示的拒否は `pg_xact_status` が `aborted` で COMMIT 実行 1 回。コミット後の `ERROR` は適用済みとして報告。照会失敗・セッション喪失は、DB が適用済みの場合も未適用の場合も成否不明として後続を中止。成功履歴の抑止・改変は COMMIT 前に検出して未適用。R2: 同期レプリケーション構成と設定の取得失敗を、ロック・履歴テーブル・SQL の前に拒否（履歴・スキーマ・設定は不変）。SQLx の成功でも状態を照会し、`ROLLBACK` タグは未適用、照会の喪失・期限切れは成否不明（COMMIT 1 回、照会は最大 1 回）。COMMIT 中の例外は `CommitRejected`、遅延制約の拒否は COMMIT 前の未適用。COMMIT 中の履歴改変はファイルごとの検査で検出し、適用済みとして報告して後続を中止 |
| Migration の後続チェックサム不一致時に先行する未適用ファイルも実行しないこと | PASS（Windows・実 PostgreSQL）。履歴・テーブルとも不変 |
| Migration の適用履歴の途中欠損を拒否すること | PASS（Windows・実 PostgreSQL） |
| 同じ DB への同時 Migration 実行の直列化 | PASS（Windows・実 PostgreSQL）。2 本目が `pg_advisory_lock` で 1 本目に待たされることを `pg_blocking_pids` で確認。待機は `lock_timeout` で `55P03` として終わる |
| Migration 異常終了時のロック解放 | PASS（Windows・実 PostgreSQL）。セッションが使える場合は解錠を `pg_locks` で確認し、各失敗後に advisory lock が 0 件で再実行できる。使えない場合は未確認として報告し、PostgreSQL のセッション終了で解放される。IE のタスクを中断した場合も `lock_timeout` 後に解放される。R2: 解錠の確認を SQLx の Migration ロックだけに限定し、キーが SQLx と一致することを確認。同じセッションの別キー、他セッション、他データベースの同じキーに影響されず、解放もしない。ロックが残る場合（`StillHeld`）と確認の失敗（`Unconfirmed`）を区別し、いずれの後も別セッションから再取得できる。同期レプリケーション構成の拒否後と設定の取得失敗後は、ロックを要求せず advisory lock は 0 件。同期スタンバイ待ちでロックが残る経路は、この構成の事前拒否で対象外とした |
| COMMIT 後の後処理失敗の終了コードと適用状態の報告 | PASS（Windows・実 PostgreSQL・実 CLI）。適用済みとして報告。`execution_time` の更新失敗・抑止、明示的拒否、成功履歴の抑止、成否不明、ロック待ちの期限切れについて、実 CLI の終了コード `1` と標準出力・標準エラーの全行を確認。R2: COMMIT 中の履歴改変、同期レプリケーション構成の拒否、設定の取得失敗も実 CLI で確認 |
| 全公開 Repository 操作の実 PostgreSQL 結合試験。[Repository の COMMIT 検証](phase-2.md#repository-の-commit-検証) と [生成時刻の正規化・日時の保存復元](phase-2.md#日時精度の検証) を含む | PASS（Windows・実 PostgreSQL）。15 操作の正常系・未存在接続、全項目の往復、保存値の文字列表現、不正な保存値、スキーマ制約（`labels` の NULL 要素の拒否を含む）、明示的拒否、コミット後の `ERROR`（適用済み）、照会失敗・セッション喪失（成否不明）。いずれも再試行なし・失敗状態の上書きなし。ProviderMismatch は N/A（上記）。R2: SQLx の成功でも状態を照会し、`ROLLBACK` タグは `CommitRejected`、COMMIT の要求・応答の喪失と照会の喪失は `CommitOutcomeUnknown`。照会の応答停止は COMMIT の成功後・エラー後とも 5 秒の期限（実測 5.008〜5.041 秒）で `CommitOutcomeUnknown`。COMMIT 中・照会中の Future の破棄を含め、未確定の接続はプールに戻らず、接続 1 本のプールで後続が直ちに実行される。確定した接続は再利用される |
| 接続間データ分離、外部キー・CASCADE、未存在接続・未取得・正常取得 0 件の区別 | PASS（Windows・実 PostgreSQL） |
| 置換の原子性、分割一括 INSERT 途中の障害、取得失敗時のデータ・成功時刻の保持 | PASS（Windows・実 PostgreSQL）。2,500 件の 3 文目で失敗させ、既存データと状態が不変 |
| 同一リソースの書き込み直列化、異なるリソース・接続の並行書き込み、接続削除との競合 | PASS（Windows・実 PostgreSQL）。待機と待機先を明示的に確認。削除の前後どちらでも孤立行なし |
| 読み取りスナップショットの整合性 | PASS（Windows・実 PostgreSQL）。一時的に `READ COMMITTED` へ変えると失敗することも確認 |
| SQL インジェクション対策、秘密情報・入力値の漏洩防止 | PASS（Windows・実 PostgreSQL）。値はすべてバインドし、引用符・`$1`・SQL 断片を含む値が往復する。エラーと CLI 出力にパスワード・URL・保存値・入力値が含まれない。R1 で追加した `ie migrate` の失敗出力も同様。R2 で追加したエラーの文言にも文・設定値・入力値を含めない（同期レプリケーションの拒否で設定値を表示しない） |
| Phase 1 の既存機能の回帰 | PASS（Windows）。試験の前提として `serve`・`doctor` の前に `ie migrate` を追加し、`doctor` の出力に履歴確認の行を追加。合格条件と Ready の意味は不変。R1 で変更した試験基盤（プロキシ、Job Object）の上でも Phase 1 の試験はすべて成功。R2 で変更したプロキシ・クラスタの上でも、PowerShell ツールからの 10 回ですべて成功（Ctrl+C の停止は通常時 28.7〜181.8 ms で `0`、stderr 満杯時 10.010〜10.062 秒で `1`）。Bash ツールからの 4 回は停止試験 2 件が FAIL で、Ctrl+C を無視する設定の継承による（[R2 の対応中に検出した問題](#r2-の対応中に検出した問題)）。ユーザーの通常の PowerShell からの 15 回もすべて成功（通常時 28.2586〜59.3185 ms で `0`、stderr 満杯時 10.0126589〜10.0237631 秒で `1`） |
| fmt、Clippy、Windows・macOS・Ubuntu の通常 CI、Ubuntu の実 PostgreSQL 結合 CI | fmt・Clippy は Windows と macOS のローカルで PASS。CI は macOS の試験補助コード修正前の #11 と修正後の #12 で、それぞれ全 4 ジョブ PASS。[CI の検証結果](#ci-の検証結果) |
| Windows 実機の全 feature、macOS の変更に応じた重点実機検証 | Windows は PASS。M-03 の修正後、全 feature 1 回と全結合試験 11 回がすべて成功（エージェント環境）。修正前は FAIL で、記録を下記に残す。R2 の対応後は PowerShell ツールから全 feature 5 回・全結合 5 回がすべて成功。Bash ツールからの全 feature 4 回は FAIL（上記の停止試験）。ユーザーの通常の PowerShell から全 feature 5 回・全結合 10 回がすべて成功（[ユーザーの通常の PowerShell での検証](#ユーザーの通常の-powershell-での検証)）。macOS は 2026-12-06 に初回 FAIL（2 件成功、71 件失敗）。試験補助コードの修正後は実装者 2 回、独立レビュー 3 回の結合試験がすべて PASS。[macOS ネイティブでの検証](#macos-ネイティブでの検証2026-12-06) |
| Ubuntu ネイティブでの実 PostgreSQL 結合試験 | NOT RUN。環境構築未完了。Phase 2 の完了条件からの除外をユーザーが承認 |
| Docker での Migration・永続化・再起動確認 | PASS。修正済み手順で全機能、IE とスクリプトの終了コード `0`、専用リソースの回収を確認。[Docker 実機検証結果](#docker-実機検証結果) |
| OS 固有処理変更時の対象 OS での重点検証 | Windows は PASS。R1 の試験基盤の Job Object 切り替えと R2 で追加した Windows 専用の故障注入・回収試験 3 件を、エージェント環境の反復実行で確認。ユーザーの通常の PowerShell からの 15 回も PASS。macOS は試験用 PostgreSQL のロケール設定の修正後、実機の結合試験 5 回で PASS |

### Windows の結合試験の断続的な失敗

以下の 3 段落は R1 前の記録で、当時の事実として残す。原因と修正は [M-03 の原因と修正](#m-03-の原因と修正) に記録した。

Windows で結合試験を繰り返すと、一部の試験が PostgreSQL の起動前に失敗することがある。最終コードでは全体の実行 6 回中 3 回、Phase 2 の試験を `--skip` で除いた Phase 1 の試験だけの実行 8 回中 2 回で、各回 1 件が失敗した。いずれも Phase 1 の試験基盤 [tests/postgres/job.rs](../tests/postgres/job.rs) で、停止状態で生成した `postgres` を専用 Job Object に割り当てる `AssignProcessToJobObject` が `ERROR_ACCESS_DENIED`（os error 5）を返したものである。失敗する試験は回ごとに異なり、Phase 1 の試験も含む。製品コードのアサーションの失敗は一度もない。Phase 1 の試験だけでも再現するため、Phase 2 で生じた問題ではなく、Phase 1 の試験基盤に既存の問題である。

一時的な診断コード（調査後に削除済み、`job.rs` は起点コミットと同一）で次を確認した。

- 失敗時の子プロセスは稼働中（終了コード照会で `STILL_ACTIVE`）。
- 子プロセスは既に別の Job に属し、割り当て先の Job には属さず、割り当て先の Job は空。試験プロセス自体も Job に属している。
- 10 ms 後に同じ割り当てを再試行すると 1 回目で成功する。

公式資料では、この一時的な拒否の原因を特定できなかった。根拠のない再試行は追加せず、試験基盤は変更していない。対応方針（原因の追加調査、試験基盤の修正、残存リスクとしての受容）はユーザー判断とする。

R1 でユーザーが原因調査と修正を承認した。R1 の対応中も修正前に 2 回（上表の 1・5 回目）発生し、診断の 3 回で計 20 件発生した。修正後の 12 回（全結合 11 回、全 feature 1 回）では発生していない。R2 の対応中に保存したすべての実行記録（`target/phase2-r2-runs/`、R2 の全 feature 9 回と全結合 5 回を含む）にも os error 5 はない。いずれもエージェント環境での結果である。2026-12-06 のユーザーの通常の PowerShell での 15 回も成功し、保存された詳細ログ 10 回分に os error 5 はない（詳細ログのない全結合の最初の 5 回は終了コード `0` だけを確認）。

#### 通常の PowerShell での確認手順

ユーザーが通常の PowerShell（Claude Code の外）で確認する場合は、リポジトリの直下で次を実行する。出力は Git 管理外の `target/phase2-r1-user-runs/` に保存される。全回の終了コードと、失敗した回の出力を記録する。

```powershell
cargo build --locked --features postgres-tests --tests
$env:IE_TEST_POSTGRES_BIN = (Resolve-Path target\phase1-tools\postgresql\pgsql\bin).Path
$env:IE_TEST_SOCKET_DIR = (Resolve-Path target).Path
New-Item -ItemType Directory -Force target\phase2-r1-user-runs | Out-Null
1..10 | ForEach-Object {
    cargo test --locked --features postgres-tests --test postgres -- --nocapture *> "target\phase2-r1-user-runs\run-$_.txt"
    "run $_ exit=$LASTEXITCODE"
}
```

R2 の対応後に通常の PowerShell で確認する場合は、次を使う。Git Bash など、Ctrl+C を無視する設定を子プロセスに継承させる環境からは実行しない（[R2 の対応中に検出した問題](#r2-の対応中に検出した問題)）。前提は、リポジトリの直下にいること、`target\phase1-tools\postgresql\pgsql\bin` にテスト専用の PostgreSQL 18.7 があること、開発用の DB や Docker を必要としないこと。出力は Git 管理外の `target/phase2-r2-user-runs/` に保存される。全回の終了コードと、失敗した回の出力を記録する。

```powershell
$env:IE_TEST_POSTGRES_BIN = (Resolve-Path target\phase1-tools\postgresql\pgsql\bin).Path
$env:IE_TEST_SOCKET_DIR = (Resolve-Path target).Path
cargo build --locked --all-features --tests
New-Item -ItemType Directory -Force target\phase2-r2-user-runs | Out-Null
1..5 | ForEach-Object {
    cargo test --locked --all-features -- --nocapture *> "target\phase2-r2-user-runs\all-features-$_.txt"
    "all-features $_ exit=$LASTEXITCODE"
}
1..5 | ForEach-Object {
    cargo test --locked --features postgres-tests --test postgres -- --nocapture *> "target\phase2-r2-user-runs\postgres-$_.txt"
    "postgres $_ exit=$LASTEXITCODE"
}
Select-String -Path target\phase2-r2-user-runs\*.txt -CaseSensitive -Pattern 'FAILED'
```

すべての回が `exit=0` で、最後の検索で何も表示されなければ成功である。出力中の `cluster::stale_pid_file_cannot_stop_another_owned_test_cluster` の `panicked at` は、試験が意図的に起こして捕捉するパニックで、失敗ではない。

## 残存する環境別検証の手順

R3-L01 の対応時点で残っていた環境別の検証について、対象と結果を記録する。

| 環境 | 状態 | 主な対象（[検証結果](#検証結果) の項目） |
| --- | --- | --- |
| Windows の通常の PowerShell | PASS（2026-12-06、[ユーザーの通常の PowerShell での検証](#ユーザーの通常の-powershell-での検証)） | Windows 実機の全 feature、OS 固有処理、Ctrl+C の停止 |
| macOS ネイティブ | 2026-12-06 に初回 FAIL（2 件成功、71 件失敗）。試験補助コードの修正後は実装者 2 回、独立レビュー 3 回がすべて PASS（各回 73 件）。[macOS ネイティブでの検証](#macos-ネイティブでの検証2026-12-06) | 変更に応じた重点実機検証 |
| Ubuntu ネイティブ | NOT RUN（環境構築未完了）。Phase 2 の完了条件からの除外をユーザーが承認 | 実 PostgreSQL 結合の実機確認 |
| CI | PASS（試験補助コード修正後の CI #12 で全 4 ジョブ成功）。[CI の検証結果](#ci-の検証結果) | Windows・macOS・Ubuntu の通常 CI、Ubuntu の実 PostgreSQL 結合 CI |
| Docker | PASS（修正済み手順の再検証）。[Docker 実機検証結果](#docker-実機検証結果) | Migration、永続化、再起動後の動作、IE とスクリプトの終了コード、専用リソースの回収 |

### CI の検証結果

| 検証対象 | 判定 | 証跡 |
| --- | --- | --- |
| macOS の試験補助コード修正前のコミット `02d26709b9682119a6d5e11e6b275c0a1d6f96ec` | PASS | [push で起動した GitHub Actions CI #11](https://github.com/toppoun/integration-engine/actions/runs/47642269640)。Rust checks（`macos-latest`、`ubuntu-24.04`、`windows-latest`）と PostgreSQL integration and process tests（Ubuntu）の全 4 ジョブが成功 |
| 同コミットに macOS の試験補助コードの差分を加えた作業ツリー | NOT RUN | macOS ネイティブ実機検証時点はコミット前 |
| macOS の試験補助コード修正後のコミット `69c47264956725230aba0b4f43181a17ece02aaa` | PASS | [push で起動した GitHub Actions CI #12](https://github.com/toppoun/integration-engine/actions/runs/47652104706)。Rust checks（`macos-latest`、`ubuntu-24.04`、`windows-latest`）と PostgreSQL integration and process tests（Ubuntu）の全 4 ジョブが成功 |

macOS の通常 CI は rustfmt、Clippy、通常試験を実行する。macOS の実 PostgreSQL 結合試験の結果は [macOS ネイティブでの検証](#macos-ネイティブでの検証2026-12-06) に記録する。

### 共通の前提

- 検証前に `git branch --show-current`、`git rev-parse HEAD`、`git status --short`、`git diff HEAD` を確認し、対象コミットと差分を記録する。macOS の初回障害を再現するときは表の修正前、修正後の PASS を再検証するときは表の修正後を使う。
- コード指紋は `docs/` と `README.md` を除く 52 ファイルを対象とする。表の値は LF で計算した SHA-256。修正前は `git archive` で展開したコミットの内容、修正後は差分を含む作業ツリーのファイルを使った。

| 検証対象（`phase-2/persistence`） | 起点コミット | 起点からの差分 | コード指紋（LF） |
| --- | --- | --- | --- |
| 修正前の macOS 初回検証と CI | `02d26709b9682119a6d5e11e6b275c0a1d6f96ec`（2026-12-06 に push） | なし | `ce3b49d1e368177ed1ea4dd17c0d51301c27f2ae6190ef93b944474b60fb1d02` |
| 修正後の macOS 再検証（実装者と独立レビュー） | 同コミット | `tests/postgres/cluster.rs` の `postgres_command()` に macOS 限定の `LC_ALL=C` を追加。文書の差分は指紋の対象外 | `ef72c5f70aab68266cac78851a09f1274ab4a5b32e5b2568043238234a219c60` |
| 修正後の CI #12 と Docker 実機検証 | `69c47264956725230aba0b4f43181a17ece02aaa` | Docker 再検証時の未コミット差分は文書のみ | `ef72c5f70aab68266cac78851a09f1274ab4a5b32e5b2568043238234a219c60` |

Windows の既存検証で使った作業ツリーは `core.autocrlf=true` で、対象のうち 17 ファイルが CRLF だった。記録した指紋 `ee2a51774633141934dd131f680d4a03de028ce0a95f7fa72780bb3a3b0a1225` はその作業ツリーの値である。R3-L01 の対応時にこの値を LF と記した箇所は訂正済み。

作業ツリーの指紋は次のコマンドで確認する。macOS では `sha256sum` の 2 か所を `shasum -a 256` に替える。Windows では指紋の計算に Git Bash を使える。

```sh
git ls-files -co --exclude-standard -z -- . ':!docs' ':!README.md' | LC_ALL=C sort -z | xargs -0 sha256sum | sed -E 's/^([0-9a-f]{64}) [ *]/\1  /' | sha256sum | cut -c1-64
```

- 結合試験は、試験ごとに作るテスト専用の PostgreSQL クラスタを使う。開発用の DB、`.env`、Compose には接続しない。
- 記録するのは、実行日、ブランチ・コミット・差分の有無、OS とアーキテクチャ、Rust・PostgreSQL のバージョン、コマンド、全回の終了コードと試験件数、失敗した回の出力、停止の実測時間である。

### Windows の通常の PowerShell

前提: スタートメニューや Windows Terminal から開いた通常の PowerShell（Windows PowerShell 5.1 または PowerShell 7）を使う。Git Bash や、Ctrl+C を無視する属性を持つプロセスからは起動しない（[Windows の停止試験の実行環境](development.md#windows-の停止試験の実行環境)）。リポジトリの直下で、`target\phase1-tools\postgresql\pgsql\bin` にあるテスト専用の PostgreSQL 18.7 を使う。他の `cargo test` と同時に実行しない。

1. 全 feature 5 回と全結合 5 回は [通常の PowerShell での確認手順](#通常の-powershell-での確認手順) の R2 用のコマンドで実行する。期待結果は各回が `exit=0` で、単体 44 件、CLI 8 件、結合 77 件が成功し、1 件が ignored。最後の検索で何も表示されないこと。
2. 停止試験だけを実測時間とともに確認する場合は、同じ PowerShell で次を実行する。

```powershell
cargo test --locked --features postgres-tests --test postgres shutdown:: -- --nocapture
```

期待結果は `test result: ok. 3 passed; 0 failed; 1 ignored`（補助プロセスの `1 passed` の行は別に出る）。出力に次の 2 行があること。

- 通常の停止: `Ctrl+C, normal stderr: <時間>, exit exit code: 0`。時間は 10 秒未満（R2 のエージェント環境では 28.7〜181.8 ms）。
- stderr が満杯の場合の期限付きの停止: `Ctrl+C, full stderr (<バイト数> filler bytes): <時間>, exit exit code: 1`。時間は 10 秒以上 12 秒未満（同じく 10.010〜10.062 秒）。

### macOS・Ubuntu のネイティブ環境

前提: 一般ユーザー（`initdb` は root で実行できない）、`rustup`、Xcode Command Line Tools（macOS）または `build-essential`（Ubuntu）。PostgreSQL 18 のバイナリは macOS では `brew install postgresql@18`、Ubuntu では PostgreSQL Apt リポジトリの `postgresql-18` で入れる。PostgreSQL のサービスは試験に使わない。

```sh
git branch --show-current
git rev-parse HEAD
git status --short
uname -a
rustc --version
```

macOS の再検証では、実行前に [共通の前提](#共通の前提) の修正後のコミット、差分、コード指紋と照合する。

macOS では `export IE_TEST_POSTGRES_BIN="$(brew --prefix postgresql@18)/bin"`、Ubuntu では `export IE_TEST_POSTGRES_BIN=/usr/lib/postgresql/18/bin` を実行してから、同じシェルで次を実行する。

```sh
(
  set -eu
  : "${IE_TEST_POSTGRES_BIN:?set IE_TEST_POSTGRES_BIN first}"
  export IE_TEST_SOCKET_DIR="$(mktemp -d /tmp/ie-pg.XXXXXX)"
  trap 'rmdir "$IE_TEST_SOCKET_DIR"' EXIT
  "$IE_TEST_POSTGRES_BIN/postgres" --version
  cargo build --locked --bin ie
  cargo fmt --all --check
  cargo clippy --locked --all-targets -- -D warnings
  cargo clippy --locked --all-targets --all-features -- -D warnings
  cargo test --locked
  cargo test --locked --all-features -- --nocapture
  cargo test --locked --features postgres-tests --test postgres -- --nocapture
)
```

期待結果は、全コマンドが成功し、単体 44 件、CLI 8 件、結合 73 件が成功して ignored が 0 件であること。Windows 専用の 5 件（Job Object の回収試験 3 件、Ctrl+C の補助 1 件、その補助の誤起動防止 1 件）は macOS・Ubuntu ではコンパイルされない。停止試験の出力では、`TERM` と `INT` の通常の停止が `exit status: 0`、stderr が満杯の場合が 10 秒以上 12 秒未満で `exit status: 1` であること。最後の `rmdir` が成功し、試験用ソケットのディレクトリが空であること。

### macOS ネイティブでの検証（2026-12-06）

#### 環境

| 項目 | 値 |
| --- | --- |
| 検証対象 | [共通の前提](#共通の前提) の修正前と修正後。起点はいずれも `phase-2/persistence` の `02d26709b9682119a6d5e11e6b275c0a1d6f96ec` |
| OS | macOS arm64、Darwin 25.6.0 |
| Rust・Cargo | 1.100.1 |
| PostgreSQL | Homebrew `postgresql@18`、18.7 |
| 実行環境 | 通常の開発端末のシェル（エージェント環境）。`IE_TEST_POSTGRES_BIN` は `$(brew --prefix postgresql@18)/bin`、`IE_TEST_SOCKET_DIR` は `mktemp -d /tmp/ie-pg.XXXXXX` |

#### 初回の結果（修正前）: FAIL

| 項目 | 結果 |
| --- | --- |
| Build、fmt、Clippy（通常・全 feature） | PASS |
| 単体 44 件、CLI 8 件 | PASS |
| PostgreSQL 結合試験 | **FAIL**。2 件成功、71 件失敗、ignored 0 件 |

失敗した試験は共通して、試験用クラスタの `postgres` が起動直後に終了した。`postgres.log` の出力は次のとおり。

```text
FATAL:  postmaster became multithreaded during startup
HINT:  Set the LC_ALL environment variable to a valid locale.
```

修正前に `cluster::normal_stop_reaps_cluster_before_removing_files` を単独で実行しても同じ出力で FAIL した（`PostgreSQL did not start: owned PostgreSQL already exited (exit status: 1)`）。

#### 原因の調査

修正前の `postgres_command()` は `env_clear()` の後に `PATH` など許可リストの変数を引き継ぎ、`LC_ALL` や `LANG` がない状態で子プロセスを起動する。実装者と独立レビュワーはそれぞれ試験専用の一時クラスタを作成し、同じクラスタ内で `postgres` の起動時のロケール変数だけを切り替えた。`initdb` には試験と同じ `--no-sync --no-locale --encoding=UTF8 --auth=scram-sha-256` を指定し、ロケール変数を渡さずに初期化できた。

| 起動時に追加したロケール変数 | macOS の Homebrew PostgreSQL 18.7 での結果 | 確認者 |
| --- | --- | --- |
| なし | 起動時に同じ `FATAL`・`HINT` を出力し、終了コード 1 | 実装者、独立レビュワー |
| `LC_ALL=C` | 接続受付を開始し、SIGINT で終了コード 0 | 実装者、独立レビュワー |
| `LANG=en_US.UTF-8` | 接続受付を開始し、SIGINT で終了コード 0 | 実装者、独立レビュワー |
| `LC_ALL=en_US.UTF-8` | 接続受付を開始し、SIGINT で終了コード 0 | 実装者 |
| `LC_ALL=`（空文字列） | 同じ `FATAL`・`HINT` を出力し、終了コード 1 | 独立レビュワー |
| `LC_TIME=C` のみ | 同じ `FATAL`・`HINT` を出力し、終了コード 1 | 独立レビュワー |

独立レビューでは、`LC_ALL=C` で正常停止したあと、同じクラスタをロケール変数なしで起動し直して同じ障害を再現した。

#### 修正

`tests/postgres/cluster.rs` の `postgres_command()` の末尾に、macOS で試験用の PostgreSQL 子プロセスに `LC_ALL=C` を渡す設定を追加した。

```rust
#[cfg(target_os = "macos")]
command.env("LC_ALL", "C");
```

- `env_clear()` と引き継ぐ変数の一覧は変更しない。ユーザーのロケールや他の環境変数を試験に持ち込まない方針を維持した。
- 製品コード、試験の並列度、合格条件は変更していない。
- `initdb` にも同じ環境変数が渡る。クラスタの既定ロケールは既存の `--no-locale` で C に設定される。
- Windows・Ubuntu では `cfg` により従来どおり何も設定しない。Ubuntu ネイティブ実機での検証は環境構築未完了のため NOT RUN。

#### 実装者による再検証（修正後）

| 項目 | 結果 |
| --- | --- |
| `cluster::normal_stop_reaps_cluster_before_removing_files` の単独実行 | PASS（1 件成功、72 件は filter 対象） |
| [macOS・Ubuntu のネイティブ環境](#macosubuntu-のネイティブ環境) の全コマンド | 1 巡実行し、全コマンドの終了コード 0 |
| Build、fmt、Clippy（通常・全 feature、`-D warnings`） | PASS |
| 単体 | 44 件成功（通常・全 feature の両方） |
| CLI | 8 件成功 |
| PostgreSQL 結合試験 | PASS。全 feature の実行で 1 回、`--features postgres-tests --test postgres` で 1 回。各回 73 件成功、0 件失敗、ignored 0 件 |
| 通常の停止（`TERM`、`INT`） | いずれも `exit status: 0`。11.6〜12.0 ms |
| stderr が満杯の場合（`TERM`、65536 バイト） | `exit status: 1`。10.009〜10.011 秒（10 秒以上 12 秒未満） |
| 一時ソケットディレクトリの `rmdir` | 成功（空） |
| 試験後の `ie-test-pg-` プロセスの残存 | なし |

出力の `cluster::stale_pid_file_cannot_stop_another_owned_test_cluster` の `panicked at` は、試験が意図的に起こして捕捉するパニックで、失敗ではない（前述の確認手順と同じ）。

#### 独立レビューによる再検証（修正後）

2026-12-06 に Codex が macOS 26.6.2 arm64、Rust・Cargo 1.100.1、Homebrew PostgreSQL 18.7 で実施した。[共通の前提](#共通の前提) の修正後のコード指紋と一致する作業ツリーで、`cargo test --locked --features postgres-tests --test postgres -- --nocapture` を既定の並列度で順に 3 回実行した。

| 回 | 判定 | Cargo 終了コード | 成功／失敗／ignored | 通常の停止 TERM／INT（終了コード 0） | stderr 満杯の TERM（終了コード 1） |
| --- | --- | --- | --- | --- | --- |
| 1 | PASS | 0 | 73／0／0 | 12.053／11.843 ms | 10.020 秒 |
| 2 | PASS | 0 | 73／0／0 | 12.060／11.153 ms | 10.014 秒 |
| 3 | PASS | 0 | 73／0／0 | 11.289／12.031 ms | 10.013 秒 |

3 回とも同じ 73 件が成功した。stderr は 65,536 バイトで満杯にし、停止時間は全回で 10 秒以上 12 秒未満だった。各回の試験用ソケットディレクトリは空で `rmdir` が成功し、試験用 postmaster の残存は確認されなかった。独立レビューの指摘 4 件は、検証対象の明記（Medium）、ロケール条件の記載、実施状況と回数の整合、手順リンクの修正（Low 各 1 件）として本記録に反映した。

#### 未実施・未確認

- 上記の macOS の結果は Homebrew PostgreSQL 18.7 での実測である。
- macOS ネイティブ実機検証時点では、修正後の CI は NOT RUN、Docker は BLOCKED。その後、CI #12 と Docker の再検証は PASS。Ubuntu ネイティブは環境構築未完了のため NOT RUN。[環境別の検証記録](#残存する環境別検証の手順)

### Docker での Migration・永続化・再起動

前提は macOS の Docker Desktop、または Ubuntu の Docker Engine と Compose プラグイン。ローカルの Docker context で、サーバー側の Engine が 28.0.0 以上であること。リポジトリの直下で、Bash から実行する。検証専用の Compose プロジェクト（一時ディレクトリ名から作る）、その Volume、ランダムなパスワード、空いているホストポート `15432`・`18080`（`IE_VERIFY_DB_PORT`・`IE_VERIFY_HTTP_PORT` で変更可）を使う。開発用のプロジェクト、Volume、`.env` には触れない。最後に、このプロジェクトのコンテナ・ネットワーク・Volume だけを削除する。

```bash
bash <<'IE_PHASE2_COMPOSE_CHECK'
set -euo pipefail
work=''
project=''
compose_started=0
ie_pid=''
checks_complete=0

compose() {
  docker --context "$context" compose -p "$project" \
    --env-file "$root/.env.example" -f "$root/compose.yaml" "$@"
}
check_no_project_resources() {
  local remaining label="label=com.docker.compose.project=$project"
  remaining="$(
    docker --context "$context" ps -aq --filter "$label" &&
    docker --context "$context" volume ls -q --filter "$label" &&
    docker --context "$context" network ls -q --filter "$label"
  )" || return 1
  if [ -n "$remaining" ]; then
    printf '専用プロジェクト %s のリソースが残っています\n%s\n' "$project" "$remaining" >&2
    return 1
  fi
}
cleanup() {
  local status=$? cleanup_failed=0
  if [ -n "$ie_pid" ]; then
    if jobs -pr | grep -qx "$ie_pid"; then
      if ! kill -TERM "$ie_pid" || ! wait "$ie_pid"; then cleanup_failed=1; fi
    elif jobs -ps | grep -qx "$ie_pid"; then
      cleanup_failed=1
    fi
  fi
  if [ "$compose_started" -eq 1 ]; then
    if ! compose down --volumes; then cleanup_failed=1; fi
    if ! check_no_project_resources; then cleanup_failed=1; fi
  fi
  if [ -n "$work" ] && ! rmdir "$work"; then cleanup_failed=1; fi
  if [ "$cleanup_failed" -ne 0 ]; then
    echo '検証用リソースの回収に失敗しました' >&2
    if [ "$status" -eq 0 ]; then status=1; fi
  fi
  if [ "$status" -eq 0 ]; then
    if [ "$checks_complete" -eq 1 ]; then
      echo '専用コンテナ・Volume・Network・一時ディレクトリの回収を確認'
      echo 'Docker の Migration・永続化・再起動の確認: 完了'
    else
      echo '全項目を確認する前に検証が終了しました' >&2
      status=1
    fi
  fi
  exit "$status"
}
trap cleanup EXIT

root="$(pwd -P)"
context="$(docker context show)"
case "$(docker context inspect --format '{{.Endpoints.docker.Host}}' "$context")" in
  unix://*) ;;
  *) echo 'ローカルの Docker context を選択してください' >&2; exit 1 ;;
esac
engine_version="$(docker --context "$context" version --format '{{.Server.Version}}')"
printf 'Docker Engine %s\n' "$engine_version"
test "${engine_version%%.*}" -ge 28
docker --context "$context" compose version

export POSTGRES_PORT="${IE_VERIFY_DB_PORT:-15432}"
http_port="${IE_VERIFY_HTTP_PORT:-18080}"
for port in "$POSTGRES_PORT" "$http_port"; do
  if (exec 3<>"/dev/tcp/127.0.0.1/$port") 2>/dev/null; then
    echo "ポート $port は使用中です" >&2
    exit 1
  fi
done
cargo build --locked --bin ie --target-dir "$root/target"
export POSTGRES_USER=ie_phase2_check POSTGRES_DB=ie_phase2_check
POSTGRES_PASSWORD="$(od -An -tx1 -N16 /dev/urandom | tr -d ' \n')"
export POSTGRES_PASSWORD
work="$(mktemp -d /tmp/ie-phase2-docker.XXXXXX)"
project="$(basename "$work" | tr '[:upper:].' '[:lower:]-')"
printf 'Docker 検証専用プロジェクト %s\n' "$project"

db_url="postgres://$POSTGRES_USER:$POSTGRES_PASSWORD@127.0.0.1:$POSTGRES_PORT/$POSTGRES_DB?sslmode=disable"
base_url="http://127.0.0.1:$http_port"
# Call only in a subshell: it changes directory and replaces the process.
run_ie() {
  cd "$work"
  exec env -i PATH="$PATH" IE_DATABASE_URL="$db_url" IE_SERVER_PORT="$http_port" \
    "$root/target/debug/ie" "$@"
}
expect_ie() {
  local expected="$1" output
  shift
  output="$(run_ie "$@")"
  printf '%s\n' "$output"
  test "$output" = "$expected"
}
psql_db() {
  compose exec -T --interactive=false db \
    psql -v ON_ERROR_STOP=1 -U "$POSTGRES_USER" -d "$POSTGRES_DB" -At -c "$1" </dev/null
}
history_rows() {
  psql_db "SELECT version || ':' || success || ':' || encode(checksum, 'hex') FROM _sqlx_migrations ORDER BY version"
}
connection_rows() {
  psql_db "SELECT connection_id || ':' || display_name FROM connections ORDER BY connection_id"
}
expect_http() {
  local response
  response="$(curl -sS --max-time 4 --write-out '\n%{http_code}' "$base_url$1")"
  printf '%s\n%s\n' "$1" "$response"
  test "$response" = "$(printf '%s\n%s' "$3" "$2")"
}
wait_ready() {
  local attempt
  for attempt in {1..30}; do
    if curl -fs --max-time 3 "$base_url/ready" >/dev/null; then return 0; fi
    sleep 0.2
  done
  return 1
}
up_to_date='Database migrations are up to date.'
doctor_ok=$'Configuration valid. PostgreSQL is reachable.\nDatabase migrations are up to date.'

compose config --quiet
check_no_project_resources
compose_started=1
compose up -d --wait db
published="$(compose port db 5432)"
printf 'DB の公開先 %s\n' "$published"
test "$published" = "127.0.0.1:$POSTGRES_PORT"
standby_names="$(psql_db 'SHOW synchronous_standby_names')"
test -z "$standby_names"

# Migration: the first run applies 1-3, the second changes nothing.
expect_ie $'Applied migration 1.\nApplied migration 2.\nApplied migration 3.\nDatabase migrations are up to date.' migrate
expect_ie "$up_to_date" migrate
expect_ie "$doctor_ok" doctor
history="$(history_rows)"
printf '%s\n' "$history"
test "$(printf '%s\n' "$history" | grep -c ':true:')" -eq 3
psql_db "INSERT INTO connections VALUES ('01900000-0000-7000-8000-000000000001', 'todoist', 'docker-persistence-check', now(), now())"
rows="$(connection_rows)"
printf '%s\n' "$rows"

check_persisted() {
  local current_history current_rows
  current_history="$(history_rows)"
  current_rows="$(connection_rows)"
  test "$current_history" = "$history"
  test "$current_rows" = "$rows"
  expect_ie "$up_to_date" migrate
  expect_ie "$doctor_ok" doctor
}
# Persistence across a stop and start, and across a recreated container on the same volume.
compose stop db
compose up -d --wait db
check_persisted
compose down
compose up -d --wait db
check_persisted

# serve after the restarts: Ready follows the database, and SIGTERM ends it cleanly.
(run_ie serve) &
ie_pid=$!
wait_ready
expect_http /health 200 '{"status":"ok"}'
expect_http /ready 200 '{"status":"ready"}'
compose stop db
expect_http /health 200 '{"status":"ok"}'
expect_http /ready 503 '{"status":"not_ready"}'
compose up -d --wait db
wait_ready
expect_http /ready 200 '{"status":"ready"}'
jobs -pr | grep -qx "$ie_pid"
kill -TERM "$ie_pid"
exit_code=0
wait "$ie_pid" || exit_code=$?
ie_pid=''
printf 'IE の終了コード %s\n' "$exit_code"
test "$exit_code" -eq 0
check_persisted
checks_complete=1
IE_PHASE2_COMPOSE_CHECK
```

期待結果は、全機能確認と回収確認の後に「完了」の行が出て、ブロックの終了コードが `0` であること。終了コードはブロック実行直後に `printf 'Docker 検証スクリプトの終了コード %s\n' "$?"` で記録する。

- 同期スタンバイの設定は空である。
- 1 回目の `migrate` は 1〜3 を適用し、2 回目以降は何も適用しない。
- `doctor` は `0` を返す。
- 履歴 3 行（すべて成功）と試験用の接続 1 行が、DB の停止・再開とコンテナの再作成の後も変わらない。
- `serve` の Ready が DB の停止で `503`、再開で `200` になり、`SIGTERM` で `0` で終わる。

途中で終了した場合も、起動を試みた専用プロジェクトを終了処理で片付ける。Compose のプロジェクトラベルでコンテナ・Volume・Network の残存を確認し、一時ディレクトリも回収する。全機能確認に達しなかった場合や、回収・残存確認に失敗した場合は、ブロックが非 `0` で終了する。Engine・Compose のバージョン、プロジェクト名、公開アドレス、`migrate`・`doctor`・HTTP の出力、IE とブロックの終了コード、回収結果を記録する。

### Docker 実機検証結果

先行 3 回はユーザー報告。4 回目は 2026-12-06 に Codex が上記の修正済み手順を実行した。対象は `phase-2/persistence` の HEAD `69c47264956725230aba0b4f43181a17ece02aaa`。環境は macOS arm64、Docker Desktop 4.101.0、Docker Engine 29.10.1、Docker Compose v5.8.1。4 回目は macOS 26.6.2、ローカル context `desktop-linux`、PostgreSQL 18.7（linux/arm64）を使用した。[対象のコード指紋](#共通の前提)

| 回 | 判定 | スクリプトの終了コード | 確認結果 |
| --- | --- | --- | --- |
| 初回 | FAIL | 未確認 | 検証が途中で終了した。Compose の `exec` が Bash のヒアドキュメントから標準入力を消費したと推定 |
| 2 回目 | FAIL | `1` | Migration まで成功。SQL の連結結果の Boolean 表記 `:true:` と、手順の成功判定 `:t:` が一致せず終了 |
| 3 回目 | 機能 PASS、全体 BLOCKED | 未確認 | 全機能検証が成功し、IE の終了コード `0`、検証完了メッセージ、専用コンテナ・Volume・Network の回収を確認。スクリプト全体の終了コードは未確認 |
| 4 回目（修正後の再検証） | PASS | `0` | 全機能検証と IE の終了コード `0` を確認。専用コンテナ・Volume・Network・一時ディレクトリの回収確認後に完了メッセージを確認 |

4 回目の専用プロジェクトは `ie-phase2-docker-ulmnhr`。DB の公開先は `127.0.0.1:15432`、HTTP の接続先は `127.0.0.1:18080`。同期スタンバイは未設定で、初回の `migrate` で 1〜3 を適用し、以降の `migrate` と `doctor` は全回成功した。履歴 3 行の成功値・チェックサムと試験用の接続 1 行が、DB の停止・再開、同じ Volume を使ったコンテナの再作成、および IE の正常停止後も一致した。`/health` は DB 稼働時と停止時に `200`、`/ready` は停止前から復旧後まで `200` → `503` → `200`。IE は `SIGTERM` で終了コード `0`。`compose down --volumes` は成功し、プロジェクトラベルでの残存照会は 3 種類とも空、一時ディレクトリも削除できた。

Docker を使わない終了処理の試験でも、完了前の EOF・`exit 0`、Compose の削除失敗、残存リソースの検出・照会失敗、一時ディレクトリの削除失敗で、完了メッセージが出ず非 `0` で終了することを確認した。

## R1 後の未確認事項と残存リスク

R1 後に記録した未確認事項と残存リスク。Phase 2 完了時の承認内容は [レビューと完了承認](#レビューと完了承認) に記録する。

| 項目 | 内容 |
| --- | --- |
| `pg_xact_status` の `in progress`・NULL | 実 PostgreSQL では発生させられないため、単体試験だけで確認した。いずれも成否不明として扱う |
| `committed` の判定経路 | 実 PostgreSQL で自然に発生する条件は確認していない。試験用プロキシによる応答の置き換えで試験した |
| セッションが存続したままの状態照会の失敗 | 再現できていない。実 DB では照会直後に接続を閉じる方法（照会失敗）で確認した。判定は照会の失敗の種類によらず成否不明 |
| `idle_in_transaction_session_timeout`・`idle_session_timeout`・`transaction_timeout` | セッションに設定されることは実 DB で確認した。これらの期限で切断される動作自体は実 DB で試験していない。`transaction_timeout` は、短縮値から計算した IE 側の COMMIT の待機期限が切れる試験だけを行った |
| `0003` の変更 | R1 時点の `migrations/` は未コミットで、検証端末には試験の一時クラスタ以外の PostgreSQL・Docker・`.env` がなかった。使い捨ての DB のみへの適用と判断し、新しい Migration を追加せず `0003` を変更した。旧版が別環境に適用されている場合はチェックサムが一致せず、`migrate`・`serve`・`doctor` が拒否する。最終承認時に、旧版の適用先はテスト用の一時 DB のみだったことをユーザーが確認した |
| M-03 の再現環境 | 原因の推定は観測と公式説明に基づく。終了処理の状態の持続時間は公式資料に記載がない。通常の PowerShell、CI では未確認 |
| CI、macOS・Ubuntu 実機、Docker | R1 時点では CI、macOS・Ubuntu 実機は NOT RUN、Docker は BLOCKED。その後の結果は [環境別の検証記録](#残存する環境別検証の手順) を参照 |

上表は R1 時点の内容である。`committed` の判定経路と状態照会の失敗は、R2 でも実 PostgreSQL の内部ではなく試験用プロキシで発生させている。

## R2 後の未確認事項と残存リスク

R2 後に記録した未確認事項と残存リスク。Phase 2 完了時の承認内容は [レビューと完了承認](#レビューと完了承認) に記録する。

| 項目 | 内容 |
| --- | --- |
| 実行中の同期レプリケーション設定の変更 | IE は検出しない。README の運用条件で禁止した |
| 同期レプリケーション構成での Migration | 対応範囲外として拒否する。この構成で Migration を行う手順は未設計 |
| COMMIT 中の正しい成功記録の書き込み | 未適用のファイルの正しいチェックサムを持つ成功記録が COMMIT 中に書き込まれた場合、その実行のファイルごとの検査では検出するが、後の実行からは適用済みのファイルと区別できない |
| コミット記録後の `ERROR` | PostgreSQL 内部で発生させていない。試験はプロキシによる応答の置き換えで、実 PostgreSQL の内部ではコミット記録後の `ERROR` に `PANIC` が続きセッションが終わる |
| `pg_xact_status` の `in progress`・NULL | 単体試験だけで確認した |
| 状態照会に必要な権限の取り消し | 試験していない。xid の取得の失敗は COMMIT 前の失敗、照会の失敗は成否不明として扱う。R2 の独立再レビューで独立レビュワーが検証し、新規指摘はなかった（[独立レビュワーの検証結果](#独立レビュワーの検証結果)） |
| Repository の COMMIT 前の文と COMMIT 自体の期限 | 範囲外。プールと PostgreSQL の期限に従う。COMMIT の送信前に Future が破棄された接続は従来どおりプールに戻り、SQLx の ping には期限がない |
| Repository の 5 秒の期限の試験 | 実際の 5 秒で実施し、上限を 6 秒未満とした。高負荷の環境では上限の余裕が小さい |
| Migration ロックのキー | SQLx との一致は ASCII のデータベース名で確認した。非 ASCII の名前、サーバー符号化が UTF-8 以外の構成は試験していない。非 ASCII のデータベース名は R2 の独立再レビューで独立レビュワーが検証し、新規指摘はなかった。サーバー符号化が UTF-8 以外の構成は、本記録に転記した範囲では未確認 |
| 実 PostgreSQL が返す `ROLLBACK` タグ | 実装者の試験は、試験用プロキシが `COMMIT` を `ROLLBACK` に置き換えた要求に PostgreSQL が答えたもの。R2 の独立再レビューで独立レビュワーが検証し、新規指摘はなかった |
| Windows の故障注入 | 注入による失敗だけを試験した。Win32 API の自然な失敗は発生させていない。M-03 の原因のうち診断の 1 件は未確定 |
| Ctrl+C を無視する設定の継承 | この設定を継承した環境（今回の Bash ツール）から起動した `ie serve` は Ctrl+C で停止せず、Windows の停止試験が失敗する。Phase 1 からの動作で R2 では変更していない。R2 の時点では README に未記載で、開発・検証手順の記載も Bash ツールでの観測だけだった。R3-L01 で README と開発・検証手順に運用条件を記載した（[Windows の Ctrl+C に関する既知の制約](#windows-の-ctrlc-に関する既知の制約)）。記載は検証の除外ではなく、FAIL の記録は残す |
| 実行環境 | 実装者の Windows 検証は Claude Code の PowerShell ツール（エージェント環境の Job の下）から実施した。通常の PowerShell は 2026-12-06 にユーザーが実施し PASS。macOS ネイティブ実機は初回 FAIL、修正後の結合試験 5 回は PASS。修正後の CI #12 と Docker の再検証は PASS。Ubuntu ネイティブは環境構築未完了のため NOT RUN。[環境別の検証記録](#残存する環境別検証の手順) |

## レビューと完了承認

2026-12-06 にユーザーが Phase 2 を最終承認した。Phase 2 は **Completed**。

| 項目 | 状態 |
| --- | --- |
| Phase 2 製品の独立レビューと指摘対応・再検証 | R1（Codex、7 件）の対応と再検証を実施。R1 の独立再レビュー（Codex）の追加 5 件と残件 1 件を R2 で対応し、再検証を実施。R2 の独立再レビューで全項目が Resolved、新規指摘は R3-L01（Low）だけ。R3-L01 は承認された方針どおり文書の修正だけで対応した |
| macOS 修正の独立レビューと指摘対応 | Codex が独立レビューと結合試験 3 回を実施。Medium 1 件、Low 3 件の指摘を本記録に反映した。[独立レビューによる再検証](#独立レビューによる再検証修正後) |
| 主要コードの理解・実装・検証結果 | ユーザー承認済み。主要コードの理解確認は完了。[製品検証](#製品検証) · [環境別の検証記録](#残存する環境別検証の手順) |
| Ubuntu ネイティブ実機検証 | 環境構築未完了のため NOT RUN。Phase 2 の完了条件からの除外をユーザーが承認 |
| 提示した残存リスク | ユーザーが受容を承認。[R1 後の記録](#r1-後の未確認事項と残存リスク) · [R2 後の記録](#r2-後の未確認事項と残存リスク) · [詳細設計の未確認事項](phase-2.md#残存する制約と未確認事項) |
| 変更前の Migration `0003` | ユーザーが適用先はテスト用の一時 DB のみだったことを確認 |
| 後続 Phase への課題の引き継ぎ | ユーザー承認済み。[後続 Phase への引き継ぎ](#後続-phase-への引き継ぎ) |

## 後続 Phase への引き継ぎ

- Phase 4 の Provider 設計では、Todoist の Projects・Tasks の実応答と、属性の欠損・型・日時表現に関する未確認事項を扱う。[詳細設計の未確認事項](phase-2.md#残存する制約と未確認事項)
- Phase 6 の Refresh 設計では、取得中断やリソース置換の COMMIT 成否不明時の復旧、取得結果の順序制御を扱う。[詳細設計の未確認事項](phase-2.md#残存する制約と未確認事項)
- Ubuntu ネイティブ実機検証は NOT RUN として、手順とともに後続の検証へ引き継ぐ。残存リスクと検証の限界も、後続 Phase の関連する設計・検証で参照できるよう記録に残す。[ネイティブ環境の検証手順](#macosubuntu-のネイティブ環境) · [R2 後の記録](#r2-後の未確認事項と残存リスク)

## Git への最終反映

最終反映は未完了。対象は `phase-2/persistence` の HEAD `69c47264956725230aba0b4f43181a17ece02aaa`。2026-12-06 にユーザーの承認を受けて `02d26709b9682119a6d5e11e6b275c0a1d6f96ec` まで origin に push した後、macOS の試験補助コード修正を含む現在の HEAD で CI #12 と Docker 実機検証を行った。[CI の検証結果](#ci-の検証結果) · [対象のコード指紋](#共通の前提)

Docker 実機検証結果と完了承認を反映した文書差分は作業ツリーにある。最終反映のコミット・push・製品 PR 作成・`main` へのマージは別途承認待ち。

### main へのマージ（2026-12-07 追記）

上記は 2026-12-06 の記録時点の状態である。その後、検証結果と完了承認を反映した文書を `77b17b142e536aa806640f36a4a058ab88c0f166`（docs: finalize persistence layer verification、2026-12-06 22:46 +0900）としてコミットし、PR #4 で `main` にマージした。マージコミットは `daf03af4231f8ea701caf7c1580a25b207e1c55c`（2026-12-06 22:53 +0900、親は `f645563bc2398637edfbf637a479227445ac53be` と `77b17b1`）。Phase 3 はこのコミットを設計照合の基準とする。

PR の番号とマージ済みであることはユーザーの指示（2026-12-07）に基づく。コミットの親子関係と `origin/main` が同コミットを指すことは、2026-12-07 にローカルの Git で確認した。GitHub CLI が使えない環境のため、PR の画面は確認していない。[PR #4](https://github.com/toppoun/integration-engine/pull/4) · [Phase 3 の開発・検証記録](phase-3-record.md)
