# Phase 2 詳細設計

永続化の基本契約と検証・完了条件は **Approved**。Todoist API との最終照合事項は下記に記載する。現在はユーザーの実装開始指示を待っており、製品コードは未着手。判断の根拠は、2026-12-04 の「Phase 2 詳細設計」にある個別の承認記録とする。[Notion の設計判断記録](https://app.notion.com/p/42b859347e84812fadafd9d80a36a475)

## 永続化の範囲と参照整合性

Phase 2 で Connections、Resource States、Todoist Projects、Todoist Tasks のスキーマ・型・保存処理と Migration 基盤を整備する。API Keys は Phase 3、Credentials は Phase 5 で必要になった段階に Migration で追加する。

| テーブル | 主キー |
| --- | --- |
| `connections` | `connection_id` |
| `resource_states` | `(connection_id, resource)` |
| `todoist_projects` | `(connection_id, project_id)` |
| `todoist_tasks` | `(connection_id, task_id)` |

- `connection_id` は Rust 側で UUID v7 を生成し、PostgreSQL の `UUID` 型で保存する。接続 ID は識別専用とする。外部サービスの ID は元の文字列表現を保持し、キャッシュ内の外部レコードには IE 独自の ID を追加しない。
- 従属テーブルの `connection_id` には `connections` への外部キーと `ON DELETE CASCADE` を設定する。外部サービス由来の `project_id`、`parent_id` などにはキャッシュへの外部キーを設けず、リソースごとの取得時刻差や参照先の未取得を許容する。
- 接続削除は `connections` の物理削除とし、従属する保存データを削除する。外部サービス上のデータは削除しない。削除後の再接続は新規登録・再取得とする。一時的な認証・通信失敗時は保存済みデータを保持する。OAuth 認可の取り消しは Phase 5、Refresh と削除の競合の扱いは Phase 6 で詳細化する。
- 初期のインデックスは主キーが自動生成するものに限る。複合主キーの先頭を `connection_id` とし、接続単位の検索・削除に使う。追加インデックスは検索要件、実行計画、性能測定に基づき Migration で追加する。

## 物理スキーマ

### Connections と Resource States

| テーブル | カラム | 型・制約 |
| --- | --- | --- |
| `connections` | `connection_id` | `UUID PRIMARY KEY` |
| `connections` | `provider`、`display_name` | `TEXT NOT NULL` |
| `connections` | `created_at`、`updated_at` | `TIMESTAMPTZ NOT NULL` |
| `resource_states` | `connection_id`、`resource` | それぞれ `UUID`、`TEXT`。複合主キーで両方必須。接続への外部キーは削除を CASCADE する |
| `resource_states` | `last_attempt_at`、`last_success_at` | `TIMESTAMPTZ`、NULL 可 |
| `resource_states` | `last_error_code`、`last_error_message` | `TEXT`、NULL 可 |

`provider` と `resource` の種別は Rust の列挙型で管理する。PostgreSQL の ENUM や値一覧を列挙する CHECK は設けず、未知の保存値は読み込みエラーとする。初期の `Provider` は Todoist のみ。初期リソースは `projects` と `tasks`。外部アカウント ID と認証状態は Phase 5 で必要に応じて追加する。

### Todoist の基本カラム候補

承認済みの保存方式では、選んだフィールドを型付きカラムに保存する。API 応答全体の JSONB 二重保存は行わない。構造化フィールドに限った JSONB は採用可能とする。以下の候補には後続の調整決定を反映している。

| テーブル | 基本カラム候補（主キー以外） |
| --- | --- |
| `todoist_projects` | `name`、`description`、`color`、`parent_id`、`workspace_id`、`folder_id`、`child_order`、`is_favorite`、`is_shared`、`is_inbox`、`is_frozen`、`view_style`、`created_at`、`updated_at`、`default_order`、`is_collapsed` |
| `todoist_tasks` | `content`、`description`、`project_id`、`section_id`、`parent_id`、`priority`、`labels`、`child_order`、`day_order`、`is_collapsed`、`user_id`、`added_by_uid`、`assigned_by_uid`、`responsible_uid`、`added_at`、`updated_at` |

Projects の `icon` と両テーブルの `order_key` は後続決定で除外された。Projects の `inbox_project` は `is_inbox` に対応させる方針とする。Tasks はラベル名とセクション ID を保持し、`day_order` の負数を許容する。Todoist の候補カラムは、個人用・チーム用の API v1 応答を含む [最終照合事項](#未確定事項) の確認後に確定する。

### Due、Deadline、Duration

Due は種別ごとの値を型付きカラムに分け、`due_kind` と値の組み合わせを CHECK で保証する。期日なしは NULL で表す。

| Due の種別 | 保存する値 |
| --- | --- |
| 日付のみ | `DATE` の日付 |
| Floating 日時 | タイムゾーンなしの `TIMESTAMP` |
| 固定日時 | `TIMESTAMPTZ` の瞬間と元のタイムゾーン |

`due_is_recurring`、`due_string`、`due_lang` で繰り返し、元の文字列表現、言語を保持する。外部応答での各フィールドの必須性・NULL 許容性・変換規則は最終照合の対象とする。

| 項目 | 保存形式 |
| --- | --- |
| Deadline | `deadline_date DATE` と `deadline_lang TEXT`。ともに NULL 可。Due とは独立した日付として扱う |
| Duration | `duration_amount INTEGER` と `duration_unit TEXT`。ともに NULL 可。元の正の量と単位（`minute` または `day`）を保持し、両方 NULL または両方非 NULL であることを CHECK で保証する |

## Domain 型と責務分担

| 型・表現 | 契約 |
| --- | --- |
| `ConnectionId(Uuid)`、`TodoistTaskId(String)`、`TodoistProjectId(String)` | 別々の Newtype とし、生成時に UUID v7 または空でない外部 ID を検証する。保存のみのセクション ID・ユーザー ID 等には、必要になるまで独自型を作らない |
| `Provider`、リソース種別、Duration の単位 | Rust の列挙型。Duration は正の量と有効な単位を持つ |
| `Priority` | 1〜4 |
| 日付・日時 | chrono を用い、`DATE` は `NaiveDate`、`TIMESTAMP` は `NaiveDateTime`、`TIMESTAMPTZ` は `DateTime<Utc>`。IE の管理時刻は UTC とする |
| `DueDate`、`Due` | `DueDate` は日付のみ・floating 日時・固定日時（UTC の瞬間と元のタイムゾーン）の3種を列挙型で表す。繰り返し・文字列表現・言語等を `Due` に保持し、未設定は `Option<Due>` とする。タイムゾーン検証・変換には必要に応じて chrono-tz を使う |

- Domain は値の意味を検証し、制約を持つ型を非公開フィールドと検証付き生成関数等で保護する。通常の文字列は `TEXT` を基本とし、根拠のない長さ上限や独自型を追加しない。
- PostgreSQL の制約と Rust の検証で、必須性、ID の空文字禁止、優先度 1〜4、Due の組み合わせ、Duration の正の量と有効な単位を保証する。provider・resource の種別と、接続のサービスが保存対象と一致することは Rust で検証する。
- 外部応答の形式と DTO は後続の Providers、値の意味は Domain、ユースケース全体の業務上の整合性は Application が担当する。Storage は接続と保存対象の照合、DB 表現と Domain 表現の変換を担う。DB からの復元にも Domain の検証を適用する。
- Domain は SQLx・Axum・reqwest から独立させる。DB の表現が Domain と異なるなど変換が必要な箇所に Row 型を置く。

承認済みのモジュール構成は次を基本とする。既存コードや分量に合わせたファイル配置の調整では、責務と依存方向を保つ。

| 層 | モジュール |
| --- | --- |
| Domain | `connection`、`resource`、`error`、`todoist/{project,task,due}` |
| Storage | 既存の PostgreSQL 接続基盤、`migration`、`connection`、`resource`、`todoist/{project,task}` |

## Migration

- SQLx Migration を使用し、SQL はリポジトリ直下の `migrations/`、適用履歴は `_sqlx_migrations` に置く。適用済みファイルは原則変更せず、後続の変更は新しい Migration で行う。
- `ie migrate` が明示的に適用する。IE を停止した状態で実行する運用を基本とする。
- `ie serve` と `ie doctor` は自動適用せず、読み取り専用の互換性確認を共有する。必要な Migration と履歴のバージョン集合・チェックサム・成功状態を比較し、未適用、未知のバージョン、チェックサム不一致、失敗記録、履歴テーブル欠如を検出する。非互換なら `serve` は起動を拒否する。`doctor` は正常なら終了コード `0`、不適合なら `1`。実テーブルの全構造を照合するドリフト検出は初期対象外とする。
- SQLx の Migration ロックを使い、ファイル単位のトランザクションで実行する。失敗したファイルをロールバックし、先に正常適用されたファイルを保持したまま後続の適用を中止して `1` で終了する。自動再試行、ダウングレード、チェックサム修復は行わない。原因を解消した後に明示的に再実行する。初期はトランザクションに対応しない DDL を使わない。

## Repository

`PostgresStore` は既存の `PgPool` を共有する。操作は責務別の Storage モジュールに配置し、差し替えが実際に必要になるまで Repository trait を導入しない。

以下の表に示す関数名は仮称である。承認済みの契約は、操作範囲と入出力の基本方針である。

| 対象 | 公開操作 |
| --- | --- |
| Connections | `create_connection`、`get_connection`、`list_connections`、`update_connection_name`、`delete_connection` |
| Resource States | `get_resource_state`、`list_resource_states`、`record_refresh_attempt`、`record_refresh_failure` |
| Todoist Tasks | `replace_todoist_tasks`、`get_todoist_task`、`list_todoist_tasks` |
| Todoist Projects | `replace_todoist_projects`、`get_todoist_project`、`list_todoist_projects` |

| 操作の種類 | 基本の戻り値 |
| --- | --- |
| 単一取得 | `Result<Option<T>, StorageError>` |
| 通常一覧 | `Result<Vec<T>, StorageError>` |
| キャッシュ一覧 | `Result<ResourceSnapshot<T>, StorageError>` |
| 書き込み | `Result<(), StorageError>` |

- 接続 ID と provider は登録後に変更しない。更新・削除の対象接続が存在しない場合は `NotFound` とする。
- 一括置換は検証済み全件のスライス参照 `&[T]` を受け取る。個別キャッシュ書き込みは公開しない。完全取得の確認は Phase 6 の Refresh が担う。
- キャッシュ一覧は接続の存在を確認し、データと取得状態を同一の DB スナップショットから返す。未存在接続、存在する接続の未取得（成功時刻なし）、正常取得 0 件（成功時刻あり・データ空）を区別する。正常な 0 件も一括置換の対象とする。
- SQL は Storage 内に置き、SQLx の通常関数 `query`、`query_as`、`query_scalar` を使用する。外部入力はパラメータバインドし、`SELECT` は原則必要なカラムを明示する。クエリのコンパイル時検証マクロと `.sqlx` メタデータは初期対象外とし、DB が不要な通常ビルドと CI を維持する。

## トランザクションと並行処理

Storage がトランザクションを管理し、Application に SQLx のトランザクションを公開しない。取得開始の記録は独立操作とし、外部 API 通信と全件取得の検証中は DB トランザクションを保持しない。

- 通常 CRUD と一括置換は `READ COMMITTED` とする。初期の置換は接続・リソース単位の `DELETE` と分割したパラメータ化一括 `INSERT` で行う。重複 ID 等は保存前に検出する。接続と provider の確認、データの置換、取得成功時刻の更新とエラーのクリアを同一トランザクションで確定する。途中失敗はロールバックし、確定した取得失敗の状態記録は別操作とする。
- キャッシュ一覧は `REPEATABLE READ READ ONLY` とし、最初のデータ参照前に分離レベルを設定する。同一トランザクション内で接続の存在、データ、取得状態を確認し、異なる世代の混在を防ぐ。

リソースの書き込み（取得状態の更新を含む）では次の順でロックを取得する。

1. `connections` の対象行を `FOR KEY SHARE` で保護する。
2. `resource_states` の対象行を `FOR UPDATE` でロックする。
3. 対象データと取得状態のうち、その操作が担当する項目を更新する。
4. `COMMIT` までロックを保持し、確定時に解放する。

これにより同一接続・同一リソースの書き込みを直列化し、接続の物理削除との競合を制御する。異なる接続・リソースの並行書き込みは許容する。取得結果自体の新旧関係は Phase 6 の Single-flight で管理する。

## 取得状態

| 操作 | 保存する状態 |
| --- | --- |
| 接続登録 | 同一トランザクションで対応する状態行を生成する。Todoist は `projects` と `tasks`。試行時刻・成功時刻・エラーはすべて NULL |
| 取得開始 | `last_attempt_at` のみ更新する。前回のエラーは保持する |
| 取得成功 | データ置換と同時に `last_success_at` を更新し、エラーコードとメッセージをクリアする |
| 取得失敗 | エラーコードとメッセージのみ更新する。最後に正常取得したデータと成功時刻を保持する |

エラー説明には秘密情報を含めない。実行中の状態はメモリで管理し、`status` や `is_fresh` は重複保存しない。リソース追加時は Migration 等で既存接続にも状態行を用意する。中断後の扱いは Phase 6 で詳細化する。

## エラー処理

`thiserror` で `DomainError`、`StorageError`、`MigrationError` を区別し、`anyhow` は CLI・起動処理等の最上位に限る。入力不正、保存済みデータ不正、整合性違反、DB エラーを区別する。StorageError の分類候補には `NotFound`、`AlreadyExists`、`ProviderMismatch`、`InvalidInput`、`InvalidStoredData`、`InvariantViolation`、`Database`、`CommitOutcomeUnknown` がある。公開エラーとログへの出力を制御し、SQLx の詳細や入力値・秘密情報の漏洩を防ぐ。

`COMMIT` の成否が不明な場合は確定した失敗と区別し、無条件の再試行や取得失敗状態の上書きを行わない。結果の再確認と具体的な復旧処理は Phase 6 で設計する。

## 検証と完了条件

| 検証対象 | 確認する結果 |
| --- | --- |
| Domain 単体 | ID・優先度・Due・Duration の正常系と不変条件、無効値の拒否 |
| Migration | 初回適用、再実行、履歴互換性の正常系と各不適合。失敗ファイルのロールバック、正常適用済みファイルの保持、後続中止。`serve`・`doctor` の読み取り専用確認と起動可否・終了コード |
| 全公開 Repository 操作 | 実 PostgreSQL で成功・異常系と読み書きの契約を確認。接続間のデータ分離、接続への外部キーと CASCADE、外部 ID によるキャッシュ間の外部キーに依存しない保存、未存在接続・未取得・正常取得 0 件の区別 |
| データ置換と取得状態 | 置換と取得成功状態の原子性。分割した一括 INSERT の途中の障害でロールバックし、取得失敗の記録後も既存データと成功時刻を保持 |
| 書き込み競合 | 同一接続・同一リソースの書き込みを直列化。異なるリソース、異なる接続の書き込みは並行可能。接続削除とリソース書き込みが競合しても孤立データや不整合が残らない |
| 読み取り競合 | 更新と重なっても、キャッシュ一覧のデータと取得状態は同じ世代のスナップショット |
| 入力と秘密情報 | SQL へのパラメータバインドによる SQL インジェクション対策。入力値・資格情報等がエラーやログに漏れない |
| Phase 1 回帰 | 既存の設定・CLI・DB 接続、Health・Ready、DB 障害と復旧、終了処理、試験環境分離の挙動を確認。互換性確認を伴う起動・診断は Phase 2 の契約に従う |

並行処理試験は明示的に同期し、意図した競合や並行区間が実際に発生したことを確認する。実 DB 試験は既存の隔離されたテスト専用 PostgreSQL 基盤を使う。

| 環境 | 検証 |
| --- | --- |
| Windows・macOS・Ubuntu の通常 CI | fmt、Clippy、DB を必要としない通常試験 |
| Ubuntu の実 PostgreSQL 結合 CI | Migration、Repository、競合と回帰の結合試験 |
| Windows 実機 | 全 feature の試験 |
| macOS 実機 | 変更内容に応じた重点検証 |
| Docker | Migration、データの永続化、再起動後の動作 |
| OS 固有処理を変更した場合 | 対象 OS での重点検証 |

fmt、Clippy、CI と上記の必要な検証を完了し、独立レビューの指摘を処理して再検証する。ユーザーが主要コードを理解したこと、検証と判断の記録が揃っていることを確認し、ユーザーの最終承認で Phase 2 を完了とする。検証の除外や残存リスクの受容にはユーザー承認が必要である。手順は [開発・検証手順](development.md)、結果は [Phase 2 の開発・検証記録](phase-2-record.md) を参照する。

## 未確定事項

- Todoist の候補カラムは公式 API v1 のプロジェクト・タスク応答と実装前に最終照合する。個人用・チーム用の差を含め、フィールド名、型・ID の表現、必須性・NULL 許容性を確認する。特に `workspace_id`・`folder_id` の数値／文字列表現、`inbox_project` からの変換、Due・Deadline・Duration の外部形式と変換規則は確認が残る。確認できた契約に従ってカラム・型・制約を確定する。
- 依存ライブラリの具体的なバージョンや feature、SQL ファイルと Rust の具体的なシグネチャ・エラー定義は、承認済みの契約を満たす形で具体化する。取得中断・COMMIT 成否不明時の復旧、取得結果の順序制御は Phase 6 の設計事項とする。

既存の DB 接続・起動経路は [Phase 1 の実装ガイド](phase-1.md)、Phase 全体の順序は [開発ロードマップ](roadmap.md) を参照する。
