# Phase 2 詳細設計

文書の状態は **Approved**。Inbox 属性の承認日は 2026-12-04、Due の `lang`、順序キー、Migration の安全性の承認日は 2026-12-05。最終調整 4 件の完了日と、最終設計レビュー R1（M1〜M3・L1）の対応方針承認日はともに 2026-12-05。現在は重点再レビュー待ち。製品コードは未着手で、実装開始にはユーザーの別途指示が必要である。[永続化の基本契約の承認記録](https://app.notion.com/p/42b859347e84812fadafd9d80a36a475) · [Phase 2 の開発・検証記録](phase-2-record.md)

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

### 日時の保存精度

IE が定義する日時カラムは、タイムゾーンなしを `TIMESTAMP(6)`、UTC の瞬間を保持するものを `TIMESTAMPTZ(6)` とし、保存精度をマイクロ秒に統一する。`DATE` は暦日を保持する。[PostgreSQL 18 の日時型](https://www.postgresql.org/docs/18/datatype-datetime.html)

- 呼び出し元や外部サービスから渡された日時は、保存先の型で正確に表現できる場合のみ受理する。小数秒のナノ秒部分が 1,000 で割り切れない値、うるう秒、保存型の表現範囲外の日時は拒否する。
- IE が生成する接続の作成・更新時刻、取得の試行・成功時刻などは、生成時にマイクロ秒未満を明示的に切り捨てる。
- 入力の精度と表現可能性を、丸めや切り捨てが起こり得る変換より前に検証する。暗黙の丸めや SQLx による精度の欠落に依存せず、保存・復元の前後で Floating は同じローカル日時、`TIMESTAMPTZ(6)` は UTC の同じ瞬間として扱う。

### Connections と Resource States

| テーブル | カラム | 型・制約 |
| --- | --- | --- |
| `connections` | `connection_id` | `UUID PRIMARY KEY` |
| `connections` | `provider`、`display_name` | `TEXT NOT NULL` |
| `connections` | `created_at`、`updated_at` | `TIMESTAMPTZ(6) NOT NULL` |
| `resource_states` | `connection_id`、`resource` | それぞれ `UUID`、`TEXT`。複合主キーで両方必須。接続への外部キーは削除を CASCADE する |
| `resource_states` | `last_attempt_at`、`last_success_at` | `TIMESTAMPTZ(6)`、NULL 可 |
| `resource_states` | `last_error_code`、`last_error_message` | `TEXT`、NULL 可 |

`provider` と `resource` の種別は Rust の列挙型で管理する。PostgreSQL の ENUM や値一覧を列挙する CHECK は設けず、未知の保存値は読み込みエラーとする。初期の `Provider` は Todoist のみ。初期リソースは `projects` と `tasks`。外部アカウント ID と認証状態は Phase 5 で必要に応じて追加する。

### Todoist API v1 の取得範囲

- `GET https://api.todoist.com/api/v1/projects` は利用者のアクティブなプロジェクトを返す。任意の `folder_id`、`workspace_id` は整数の検索パラメータで、両方指定すると `folder_id` が優先される。応答内の両 ID は下表の文字列契約に従う。IE の全件取得では絞り込まない。ワークスペース内の未参加プロジェクトまで列挙する専用 API は対象外とする。[Get Projects](https://developer.todoist.com/api/v1/#tag/Projects/operation/get_projects_api_v1_projects_get) · [ワークスペース専用の一覧](https://developer.todoist.com/api/v1/#tag/Workspace/operation/active_projects_api_v1_workspaces__workspace_id__projects_active_get)
- `GET https://api.todoist.com/api/v1/tasks` は利用者のアクティブなタスクを返す。任意の `project_id`、`section_id`、`parent_id`、`label`、`ids`（カンマ区切り）で絞り込める。IE の全件取得では絞り込まず、完了済みタスクの専用 API は対象外とする。[Get Tasks](https://developer.todoist.com/api/v1/#tag/Tasks/operation/get_tasks_api_v1_tasks_get)
- 両一覧の `results` は必須かつ非 NULL の配列、`next_cursor` は必須の文字列または明示的な `null`。初回は `cursor` を省略し、以降は同じ利用者・同じ条件で直前の `next_cursor` をそのまま渡す。`limit` は 1〜200、既定値は 50。終了は `next_cursor: null` で判定し、件数やカーソルの欠損を終了条件にしない。ページ間の更新による重複や取りこぼしは公式ガイドに記載されている。IE は全ページ取得・検証後にリソース単位で置換し、重複 ID は保存前に検出する。ページング・失敗時の制御は Providers と Phase 6 の Refresh が担う。[OpenAPI の両一覧の 200 応答](https://developer.todoist.com/openapi.json) · [Pagination](https://developer.todoist.com/api/v1/#tag/Pagination)

保存は選んだフィールドを型付きカラムで行う。API 応答全体の JSONB 二重保存は行わない。構造化フィールドに限った JSONB は採用可能とする。以下の「必須」「省略可」は対象 GET の OpenAPI 3.1 の `required`、「または `null`」は値型を指す。必須かつ NULL 可の属性では、明示的な `null` を SQL NULL に変換する。欠損は文書化された例外ごとに扱い、必須属性の一般的な既定値は設けない。型不一致・未承認の形式を検証で検出した場合は取得失敗とし、最後の正常データを保持する。Provider の具体的なデコード処理は Phase 4 の設計対象である。

### Todoist Projects

個人用とワークスペース用は同じ `todoist_projects` の 20 カラムに保存する。出典は `PaginatedList_AnyProjectSyncViewResponse_` → `AnyProjectSyncViewResponse` → `PersonalProjectSyncView` / `WorkspaceProjectSyncView`。OpenAPI の `anyOf` に明示的な discriminator はなく、SDK は `workspaceId` キーの有無で分岐する。生 JSON の各形式は下表に従い、ワークスペース用では有効な文字列の `workspace_id` を要する。[OpenAPI](https://developer.todoist.com/openapi.json) · [公式 SDK の Projects 型](https://github.com/todoist/todoist-sdk-typescript/blob/9f1a21be2d0346bec777686271dff23cc8ed6167/src/types/projects/types.ts#L8-L78) · [公式 SDK の分岐](https://github.com/todoist/todoist-sdk-typescript/blob/9f1a21be2d0346bec777686271dff23cc8ed6167/src/types/projects/types.ts#L151-L163)

| IE カラム | PostgreSQL 型 | NULL 可 | 生 JSON の属性と型・必須性 | IE での変換 |
| --- | --- | --- | --- | --- |
| `connection_id` | `UUID` | 不可 | IE の接続 ID | 対象接続の UUID v7 |
| `project_id` | `TEXT` | 不可 | `id`、文字列・必須 | 空でない外部 ID を元の文字列で保持 |
| `name` | `TEXT` | 不可 | `name`、文字列・必須 | そのまま保持 |
| `description` | `TEXT` | 不可 | `description`、文字列・必須 | 空文字を含めそのまま保持 |
| `color` | `TEXT` | 不可 | `color`、文字列・必須 | 色名を保持 |
| `parent_id` | `TEXT` | 可 | 個人用は `parent_id` が必須の文字列または `null`。ワークスペース用は省略可で `null` のみ | 個人用は親 ID を保持し、ルートは NULL。ワークスペース用は省略・`null` とも NULL |
| `workspace_id` | `TEXT` | 可 | ワークスペース用の `workspace_id` は文字列・必須。個人用の定義に属性なし | ワークスペース ID は文字列のまま保持。個人用は NULL |
| `folder_id` | `TEXT` | 可 | ワークスペース用の `folder_id` は必須の文字列または `null`。個人用の定義に属性なし | フォルダー ID は文字列のまま保持。ワークスペース直下の `null` と個人用は NULL |
| `child_order` | `INTEGER` | 不可 | `child_order`、整数・必須 | 32 bit 符号付き整数の範囲を検証して保持 |
| `default_order` | `INTEGER` | 不可 | `default_order`、整数・必須 | 32 bit 符号付き整数の範囲を検証して保持 |
| `order_key` | `TEXT` | 可 | `order_key`、必須の文字列または `null` | 文字列をそのまま保持。明示的な `null` は SQL NULL |
| `default_order_key` | `TEXT` | 可 | `default_order_key`、必須の文字列または `null` | 文字列をそのまま保持。明示的な `null` は SQL NULL |
| `is_collapsed` | `BOOLEAN` | 不可 | `is_collapsed`、真偽値・必須 | そのまま保持 |
| `is_favorite` | `BOOLEAN` | 不可 | `is_favorite`、真偽値・必須 | そのまま保持 |
| `is_shared` | `BOOLEAN` | 不可 | `is_shared`、真偽値・必須 | そのまま保持 |
| `is_inbox` | `BOOLEAN` | 不可 | 個人用の `inbox_project` は OpenAPI 上で真偽値・必須。ワークスペース用の定義に属性なし | [IE の Inbox 変換規則](#inbox-属性の変換) に従って `bool` を保存 |
| `is_frozen` | `BOOLEAN` | 不可 | `is_frozen`、真偽値・必須 | そのまま保持 |
| `view_style` | `TEXT` | 不可 | `view_style`、文字列・必須 | 文字列を保持 |
| `created_at` | `TIMESTAMPTZ(6)` | 可 | `created_at`、必須の日時文字列または `null` | 日時を UTC の瞬間へ変換。明示的な `null` は SQL NULL |
| `updated_at` | `TIMESTAMPTZ(6)` | 可 | `updated_at`、必須の日時文字列または `null` | 日時を UTC の瞬間へ変換。明示的な `null` は SQL NULL |

数字だけで構成された ID も元の文字列表現を保つ。応答内の `workspace_id` と `folder_id` は公開応答スキーマの文字列型に従う。[OpenAPI](https://developer.todoist.com/openapi.json)

#### Inbox 属性の変換

| プロジェクトの種別 | 生 JSON の `inbox_project` | IE の `is_inbox` |
| --- | --- | --- |
| 個人用 | `true` | `true` |
| 個人用 | `false` | `false` |
| 個人用 | 属性欠損 | `false` |
| 個人用 | 明示的な `null` または真偽値以外の型 | 変換エラー |
| ワークスペース用 | 属性欠損 | `false` |
| ワークスペース用 | 属性あり（値を問わない） | 仕様との不整合として変換エラー |

個人用の欠損を受理するのは、公式 SDK の挙動を根拠とした限定的な互換処理である。Sync ガイドには Inbox 以外での省略が記載されている。対象 GET の実応答で省略が生じる条件は未確認。JSON からの変換実装は Phase 4 の Provider 層が担当する。[Sync の Projects](https://developer.todoist.com/api/v1/#tag/Sync/Projects) · [公式 SDK の個人用スキーマ](https://github.com/todoist/todoist-sdk-typescript/blob/9f1a21be2d0346bec777686271dff23cc8ed6167/src/types/projects/types.ts#L35-L46)

### Todoist Tasks

基本 19 カラムと次節の日時関連 12 カラムの計 31 カラムを `todoist_tasks` に保存する。出典は `PaginatedList_ItemSyncView_` → `ItemSyncView`。表の API 属性はすべてレスポンスで必須。書き込み API の引数名や省略時の規則は GET 応答の契約に適用しない。[Get Tasks](https://developer.todoist.com/api/v1/#tag/Tasks/operation/get_tasks_api_v1_tasks_get) · [OpenAPI](https://developer.todoist.com/openapi.json)

| IE カラム | PostgreSQL 型 | NULL 可 | 生 JSON の属性と型 | IE での変換 |
| --- | --- | --- | --- | --- |
| `connection_id` | `UUID` | 不可 | IE の接続 ID | 対象接続の UUID v7 |
| `task_id` | `TEXT` | 不可 | `id`、文字列 | 空でない外部 ID を元の文字列で保持 |
| `content` | `TEXT` | 不可 | `content`、文字列 | そのまま保持 |
| `description` | `TEXT` | 不可 | `description`、文字列 | 空文字を含めそのまま保持 |
| `priority` | `SMALLINT` | 不可 | `priority`、整数。説明上は 1（通常）〜4（緊急） | 生値を保持し、Domain と DB で 1〜4 を保証 |
| `labels` | `TEXT[]` | 不可 | `labels`、ラベル名の文字列配列。要素も非 NULL | ラベル名を保持。ラベルなしの `[]` は空配列 |
| `project_id` | `TEXT` | 不可 | `project_id`、文字列 | 所属プロジェクト ID を保持 |
| `section_id` | `TEXT` | 可 | `section_id`、文字列または `null` | セクション ID を保持 |
| `parent_id` | `TEXT` | 可 | `parent_id`、文字列または `null` | 親タスク ID を保持 |
| `child_order` | `INTEGER` | 不可 | `child_order`、整数 | 兄弟タスク間の順序値を範囲検証して保持 |
| `day_order` | `INTEGER` | 不可 | `day_order`、整数。Sync ガイドと更新 API は符号付き 32 bit | 日別ビューの順序値を範囲検証して保持。負数可 |
| `order_key` | `TEXT` | 可 | `order_key`、文字列または `null` | 文字列をそのまま保持。明示的な `null` は SQL NULL |
| `is_collapsed` | `BOOLEAN` | 不可 | `is_collapsed`、真偽値 | そのまま保持 |
| `user_id` | `TEXT` | 不可 | `user_id`、文字列 | タスク所有者 ID を保持 |
| `added_by_uid` | `TEXT` | 可 | `added_by_uid`、文字列または `null` | 作成者 ID を保持 |
| `assigned_by_uid` | `TEXT` | 可 | `assigned_by_uid`、文字列または `null` | 割り当てを行った利用者 ID を保持 |
| `responsible_uid` | `TEXT` | 可 | `responsible_uid`、文字列または `null` | 担当者 ID を保持 |
| `added_at` | `TIMESTAMPTZ(6)` | 可 | `added_at`、日時文字列または `null` | 日時を UTC の瞬間へ変換 |
| `updated_at` | `TIMESTAMPTZ(6)` | 可 | `updated_at`、日時文字列または `null` | 日時を UTC の瞬間へ変換 |

### Due、Deadline、Duration

`ItemSyncView` は外側の `due`、`deadline`、`duration` を必須のオブジェクトまたは `null` とする。明示的な `null` はその項目の全カラムを SQL NULL とする。OpenAPI は内部の名前や必須性を列挙せず、`due` は自由なオブジェクト、`deadline` は値が文字列または `null`、`duration` は値が整数または文字列のオブジェクトを許す。内部の契約は公式ガイド、応答例、SDK 型がそれぞれ示す範囲を併記する。[OpenAPI](https://developer.todoist.com/openapi.json) · [Due dates](https://developer.todoist.com/api/v1/#tag/Due-dates) · [Deadlines](https://developer.todoist.com/api/v1/#tag/Deadlines) · [Sync の Items](https://developer.todoist.com/api/v1/#tag/Sync/Items) · [公式 SDK の Tasks 型](https://github.com/todoist/todoist-sdk-typescript/blob/9f1a21be2d0346bec777686271dff23cc8ed6167/src/types/tasks/types.ts#L6-L81)

| IE カラム | PostgreSQL 型 | NULL 可 | 生 JSON の属性と根拠 | IE での変換 |
| --- | --- | --- | --- | --- |
| `due_kind` | `TEXT` | 可 | `due.date` の文字列形式と `due.timezone`。公式 Due ガイド | Date、Floating、Fixed を識別 |
| `due_date` | `DATE` | 可 | Date の `due.date` は `YYYY-MM-DD` | `NaiveDate`。Date でのみ非 NULL |
| `due_local_datetime` | `TIMESTAMP(6)` | 可 | Floating の `due.date` は `YYYY-MM-DDTHH:MM:SS` 形式。小数秒の例あり、オフセットなし | `NaiveDateTime`。Floating でのみ非 NULL |
| `due_datetime` | `TIMESTAMPTZ(6)` | 可 | Fixed の `due.date` は UTC の RFC 3339 文字列。末尾 `Z`、小数秒の例あり | `DateTime<Utc>`。Fixed でのみ非 NULL |
| `due_timezone` | `TEXT` | 可 | 公式ガイドは Date・Floating で `null`、Fixed でゾーン名の文字列。GET の Date の例は属性を省略 | Fixed は空でないゾーン名を必須とし、元の値を保持。Date・Floating は SQL NULL |
| `due_is_recurring` | `BOOLEAN` | 可 | `due.is_recurring` は公式ガイドの例で真偽値、SDK では必須・非 NULL | Due があれば真偽値を必須とし、そのまま保持 |
| `due_string` | `TEXT` | 可 | `due.string` は公式ガイドの例で文字列、SDK では必須・非 NULL | Due があれば文字列を必須とし、元の値を保持 |
| `due_lang` | `TEXT` | 可 | `due.lang` は公式ガイドの例で言語コード、SDK では文字列・省略可・NULL 可 | 文字列を保持。欠損・`null` は `None` として SQL NULL |
| `deadline_date` | `DATE` | 可 | 公式 Deadline ガイドの `deadline.date` は単独の日付文字列。SDK では文字列・必須 | Deadline があれば `NaiveDate`。Due とは独立 |
| `deadline_lang` | `TEXT` | 可 | GET の例に `deadline.lang` があり、公式ガイドの日付単独例では省略。SDK は文字列・必須 | 言語があれば保持。省略または `null` は SQL NULL とする IE の保存契約 |
| `duration_amount` | `INTEGER` | 可 | Sync ガイドの `duration.amount` は必須の正の整数 | 正の 32 bit 符号付き整数として保持 |
| `duration_unit` | `TEXT` | 可 | Sync ガイドの `duration.unit` は必須の `minute` / `day` | 元の単位を保持 |

Date と Floating は暦日またはローカル日時のまま扱う。Date のゾーンは明示的な `null` と GET の例の欠損を SQL NULL に写像する。Fixed は UTC の瞬間とゾーン名の両方を必須とする。IE では不正な日時形式や型、必須の内部属性の欠損・`null` を変換エラーとする。ユーザーの言語やタイムゾーンによる推測補完は行わない。SDK の `timezone` と `datetime` の省略・NULL 許容性は SDK 側の型である。対象 GET の実応答として確認できていない形式と欠損条件は [残存する制約と未確認事項](#残存する制約と未確認事項) に記録する。

Deadline がオブジェクトとして存在する場合は暦日を必須とする。`deadline.date` の欠損・`null` はオブジェクト全体の `null` と区別する。GET の全件で `deadline.lang` が省略・`null` になり得るかは未確認で、言語を任意にするのは IE の保存契約である。Duration が存在する場合、`amount` と `unit` をともに検証する。

| 状態 | Domain と DB で保証する条件 |
| --- | --- |
| Due なし | `Option<Due>` は `None`。関連 8 カラムをすべて NULL |
| Date | 種別と `due_date` が非 NULL。`due_local_datetime`、`due_datetime`、`due_timezone` は NULL |
| Floating | 種別と `due_local_datetime` が非 NULL。`due_date`、`due_datetime`、`due_timezone` は NULL |
| Fixed | 種別、`due_datetime`、空でない `due_timezone` が非 NULL。`due_date`、`due_local_datetime` は NULL |
| Due ありのメタデータ | 三種すべてで `due_is_recurring` と `due_string` は非 NULL。`due_lang` は NULL 可で Domain の `None` に対応 |
| Deadline | 日付がなければ言語も NULL。日付があれば言語は任意 |
| Duration | 両方 NULL または両方非 NULL。非 NULL なら `amount > 0`、単位は `minute` / `day` |

PostgreSQL の CHECK は式が `TRUE` または `NULL` のとき通過する。Due の CHECK は `due_kind IS NULL` なら残りの 7 列すべてに `IS NULL` を要求する。種別がある場合は対応する日時・メタデータの条件を適用し、`due_lang` の NULL を許容する。未知の種別は拒否し、必須列・非該当列の NULL 判定を明示して不正な行が評価結果 `NULL` で通過することを防ぐ。Deadline の条件は `deadline_date IS NOT NULL OR deadline_lang IS NULL` で判定できる。Duration は非 NULL 側の分岐で両列に `IS NOT NULL` を要求した上で値域・単位を検査する。DB からの復元時も Domain の組み合わせを検証する。[PostgreSQL 18 の CHECK 制約](https://www.postgresql.org/docs/18/ddl-constraints.html#DDL-CONSTRAINTS-CHECK-CONSTRAINTS)

### 順序フィールドと保存対象外の属性

| 対象 | 公式仕様と初期保存範囲への影響 |
| --- | --- |
| Projects の `order_key` | GET の両形式で必須の文字列または `null`。定義の説明では個人用の同じ親の下で辞書順に比較し、移行前は `null`。ワークスペース用は常に `null` と説明される |
| Projects の `default_order_key` | GET の両形式で必須の文字列または `null`。ワークスペース内のプロジェクトとフォルダーに共通の辞書順キー。説明では個人用および未移行のワークスペース用は `null`。Sync ガイドは移行中のワークスペース用 `default_order` をキー順に合わせる旧整数値と説明する |
| Tasks の `order_key` | GET で必須の文字列または `null`。同じプロジェクト・セクション・親を共有する兄弟タスクに使い、移行前は `null` |
| 既存の順序整数 | Projects の `child_order`・`default_order`、Tasks の `child_order`・`day_order` は現行 GET で必須、`deprecated` 指定は見当たらない。Sync の別リソース `day_orders` は非推奨で、後継は `user_item_orders`。GET の各タスクの `day_order` の削除時期は未確認 |

既存の順序整数と順序キーを保存・復元する。Phase 2 の範囲は取得値の保存・復元であり、キー生成、並び替え、フォルダーの取得・保存、Todoist 画面上の順序の完全再現は対象外。将来キーを比較する際はロケール依存の照合順序を使わず、具体的なソート契約は必要になる段階で設計する。OpenAPI の自動生成例には、説明上は NULL の個人用 `default_order_key` に文字列が入る例がある。[OpenAPI](https://developer.todoist.com/openapi.json) · [Sync の Projects](https://developer.todoist.com/api/v1/#tag/Sync/Projects) · [Sync の Items](https://developer.todoist.com/api/v1/#tag/Sync/Items)

- Projects の `icon` は表示用で、アクティブ一覧を保存する初期範囲では `is_archived`・`is_deleted` の保存も不要。`creator_uid`、`can_assign_tasks`、`can_comment`、`public_key`、`access`、`role`、ワークスペース固有の `status`、`collaborator_role_default`、`is_invite_only`、`is_link_sharing_enabled`、`is_pending_default_collaborator_invites`、`is_project_insights_enabled` は初期の保存対象外である。[OpenAPI](https://developer.todoist.com/openapi.json)
- Tasks の `checked`、`is_deleted`、`completed_at`、`completed_by_uid` は完了・削除状態、`completed_count`・`postponed_count` は統計であり、初期のアクティブ一覧キャッシュに保存しない。`note_count` は現行 OpenAPI で非推奨かつ常に 0 と説明される。`url`、`is_uncompletable` は対象 GET の定義に含まれず、SDK が ID 等やタスク本文から導出する。本文は元の値を保存する。[OpenAPI](https://developer.todoist.com/openapi.json) · [公式 SDK の Tasks 型](https://github.com/todoist/todoist-sdk-typescript/blob/9f1a21be2d0346bec777686271dff23cc8ed6167/src/types/tasks/types.ts#L47-L82)
- SDK は生 JSON のキーを camelCase に変換し、作成・更新日時等を JavaScript の `Date` に変換する。`nextCursor`、`workspaceId`、`inboxProject`、`isRecurring` は変換後の名前である。SDK の省略許容、既定値、生成したフィールドは対象 GET の生 JSON にそのまま適用しない。[公式 SDK の HTTP 変換](https://github.com/todoist/todoist-sdk-typescript/blob/9f1a21be2d0346bec777686271dff23cc8ed6167/src/transport/http-client.ts) · [Projects 型](https://github.com/todoist/todoist-sdk-typescript/blob/9f1a21be2d0346bec777686271dff23cc8ed6167/src/types/projects/types.ts) · [Tasks 型](https://github.com/todoist/todoist-sdk-typescript/blob/9f1a21be2d0346bec777686271dff23cc8ed6167/src/types/tasks/types.ts)

## Domain 型と責務分担

| 型・表現 | 契約 |
| --- | --- |
| `ConnectionId(Uuid)`、`TodoistTaskId(String)`、`TodoistProjectId(String)` | 別々の Newtype とし、生成時に UUID v7 または空でない外部 ID を検証する。保存のみのセクション ID・ユーザー ID 等には、必要になるまで独自型を作らない |
| `Provider`、リソース種別、Duration の単位 | Rust の列挙型。Duration は正の量と有効な単位を持つ |
| `Priority` | 1〜4 |
| Todoist Projects の `is_inbox` | `bool`。JSON 属性の欠損と値の検証は Phase 4 の Provider 層で扱う |
| Todoist の順序キー | Projects の `order_key` と `default_order_key`、Tasks の `order_key` をそれぞれ `Option<String>` とする。取得値を保存・復元する |
| 日付・日時 | chrono を用い、`DATE` は `NaiveDate`、`TIMESTAMP(6)` は `NaiveDateTime`、`TIMESTAMPTZ(6)` は `DateTime<Utc>`。IE の管理時刻は UTC とし、日時は [日時の保存精度](#日時の保存精度) を満たす |
| `DueDate`、`Due` | `DueDate` は Date、Floating、Fixed の 3 種を列挙型で表す。Fixed は `DateTime<Utc>` とゾーン名を必須とする。`Due` に `is_recurring: bool`、`string: String`、`lang: Option<String>` を保持し、Due の有無は `Option<Due>` で表す。タイムゾーン検証・変換には必要に応じて chrono-tz を使う |

- Domain は値の意味を検証し、制約を持つ型を非公開フィールドと検証付き生成関数等で保護する。通常の文字列は `TEXT` を基本とし、根拠のない長さ上限や独自型を追加しない。
- PostgreSQL の制約と Rust の検証で、必須性、ID の空文字禁止、優先度 1〜4、Due・Deadline の組み合わせ、Duration の正の量と有効な単位を保証する。provider・resource の種別と、接続のサービスが保存対象と一致することは Rust で検証する。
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

### 適用履歴の事前検査

既存の適用履歴は、バージョン順で埋め込み Migration 一覧の正常な先頭部分と一致することを要する。履歴の件数分だけ一覧の先頭から各バージョン・チェックサム・成功状態を照合する。適用済みの途中に未適用バージョンがある、未知のバージョンがある、チェックサムが異なる、失敗記録がある、のいずれかに該当するときは、新しい Migration を一件も適用する前に拒否する。

履歴テーブルが存在しない場合と空の場合は初回適用として扱う。正常な先頭部分が適用済みなら残りを順に適用する。全件適用済みなら履歴検査と解錠・接続終了を行い、全処理正常で `0` を返す。SQLx 0.9.1 の標準処理はチェックサムを適用ループ内で比較するため、たとえば後続バージョンの不一致を検出する前に先行する未適用ファイルを適用し得る。IE の事前検査は全履歴を先に照合する。[SQLx 0.9.1 の Migrator](https://github.com/transact-rs/sqlx/blob/30f4eae0793ecaafbf6808623c84ff57e8001222/sqlx-core/src/migrate/migrator.rs#L227-L295)

### ロックと接続管理

`ie migrate` は専用の DB 接続を確立し、同じ DB セッションで次の順に実行する。

1. SQLx の Migration ロックを取得する。
2. 既存の適用履歴を全件事前検査する。
3. 初回適用で必要な場合に履歴テーブルを準備する。
4. 未適用の Migration をファイルごとのトランザクションで適用する。初期はトランザクションに対応する DDL を使う。
5. 適用後の履歴を検査する。正常経路では埋め込み一覧の全件についてバージョン・チェックサム・成功状態の一致を確認する。
6. Migration ロックを解放する。
7. 専用の DB 接続を終了する。

事前検査の前に SQLx の既存のセッション advisory lock を一度だけ取得し、適用後の履歴検査まで保持する。同じロックを取る Migration 実行は直列化される。専用接続のプールへの返却を防ぐ。異常時はセッションの状態に応じて明示的に解錠し、解錠処理が失敗した場合も専用接続を終了する。PostgreSQL はセッションの終了時にそのセッションの advisory lock を解放する。`serve`・`doctor` の読み取り専用確認と通常の Repository 操作は、この Migration ロックを取得しない。[SQLx の PostgreSQL 用ロック](https://github.com/transact-rs/sqlx/blob/30f4eae0793ecaafbf6808623c84ff57e8001222/sqlx-postgres/src/migrate.rs#L186-L219) · [PostgreSQL 18 の advisory lock](https://www.postgresql.org/docs/18/explicit-locking.html#ADVISORY-LOCKS)

### Migration の失敗分類

| 状態 | DB への反映 | 終了コード |
| --- | --- | --- |
| COMMIT 前の確定失敗 | 未適用 | `1` |
| COMMIT の明示的な拒否 | 未適用 | `1` |
| COMMIT 成否不明 | 不明 | `1` |
| 適用済み・後処理失敗 | 適用済み | `1` |
| 全処理正常 | 適用済み | `0` |

`COMMIT` の送信後でも、PostgreSQL による明示的な拒否で未適用が確定した場合は確定失敗として扱う。COMMIT 前の確定失敗と同様、対象ファイルは未適用で、先行適用分を保持し、後続ファイルの適用を中止する。適用状態の判定には得られた確定情報を用いる。ロックを保持した専用セッションで履歴を再検査できる場合は、その結果も用いる。適用の成否を確定できなければ結果不明として報告する。

SQLx の PostgreSQL 用実装ではファイルの SQL と成功履歴を同じトランザクションでコミットし、その後で `execution_time` を更新する。更新でエラーが返った場合は、確定できたファイルの適用状態と後処理の失敗を報告する。SQLx のエラーが返されたことだけでロールバック済みと判断してはならない。エラー時は直ちに後続ファイルの適用を中止する。事前検査など適用前のエラーも `1` で終了する。無条件の再試行、チェックサム修復、履歴の手動改変、ダウングレードは行わない。原因と適用状態を確認したうえで明示的に再実行する。具体的な失敗分類の判定方法と SQLx API の使い方は実装時に確認する。[SQLx 0.9.1 の PostgreSQL 用適用処理](https://github.com/transact-rs/sqlx/blob/30f4eae0793ecaafbf6808623c84ff57e8001222/sqlx-postgres/src/migrate.rs#L222-L264)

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

- 通常 CRUD と一括置換は `READ COMMITTED` とする。初期の置換は接続・リソース単位の `DELETE` と分割したパラメータ化一括 `INSERT` で行う。重複 ID 等は保存前に検出する。接続と provider の確認、データの置換、取得成功時刻の更新とエラーのクリアを同一トランザクションで確定する。COMMIT 前の途中失敗はロールバックし、確定した取得失敗の状態記録は別操作とする。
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

Repository の書き込みでは、PostgreSQL が `COMMIT` を明示的に拒否し、未反映が確定した場合は確定失敗とする。成否を確定できない場合は `CommitOutcomeUnknown` 相当の型付きエラーを返す。どちらの場合も無条件に再試行せず、成否不明時は取得失敗状態による上書きも行わない。SQLx のエラーが返されたことだけでロールバック済みと判断してはならない。具体的な判定方法は実装時に確認する。リソース置換の結果の再確認と具体的な復旧処理は Phase 6 で設計する。`ie migrate` の終了コードと適用状態の報告は [Migration の失敗分類](#migration-の失敗分類) に従う。

## 検証と完了条件

| 検証対象 | 確認する結果 |
| --- | --- |
| Domain 単体 | ID・優先度・Due・Duration の正常系と不変条件、無効値の拒否。Due の三種それぞれで `lang` の有無を扱えること。[日時精度の検証](#日時精度の検証) の受理・拒否条件を含む |
| Migration | 初回適用、正常な先頭部分からの追加適用、全適用済みでの再実行、履歴互換性の正常系と各不適合。COMMIT 前の確定失敗のロールバック、正常適用済みファイルの保持、後続中止。`serve`・`doctor` の読み取り専用確認と起動可否・終了コード。[追加の Migration 検証](#追加の-migration-検証) も実施 |
| 全公開 Repository 操作 | 実 PostgreSQL で成功・異常系と読み書きの契約を確認。接続間のデータ分離、接続への外部キーと CASCADE、外部 ID によるキャッシュ間の外部キーに依存しない保存、未存在接続・未取得・正常取得 0 件の区別。順序キーと `due_lang` の文字列・NULL の保存と復元。[Repository の COMMIT 検証](#repository-の-commit-検証) と [日時精度の検証](#日時精度の検証) も実施 |
| データ置換と取得状態 | 置換と取得成功状態の原子性。分割した一括 INSERT の途中の障害でロールバックし、取得失敗の記録後も既存データと成功時刻を保持 |
| 書き込み競合 | 同一接続・同一リソースの書き込みを直列化。異なるリソース、異なる接続の書き込みは並行可能。接続削除とリソース書き込みが競合しても孤立データや不整合が残らない |
| 読み取り競合 | 更新と重なっても、キャッシュ一覧のデータと取得状態は同じ世代のスナップショット |
| 入力と秘密情報 | SQL へのパラメータバインドによる SQL インジェクション対策。入力値・資格情報等がエラーやログに漏れない |
| Phase 1 回帰 | 既存の設定・CLI・DB 接続、Health・Ready、DB 障害と復旧、終了処理、試験環境分離の挙動を確認。互換性確認を伴う起動・診断は Phase 2 の契約に従う |

並行処理試験は明示的に同期し、意図した競合や並行区間が実際に発生したことを確認する。実 DB 試験は既存の隔離されたテスト専用 PostgreSQL 基盤を使う。Migration と Repository のトランザクションの挙動は実 PostgreSQL で確認し、モックの結果と区別して記録する。障害注入の具体的な方法は実装時に判断する。

| 環境 | 検証 |
| --- | --- |
| Windows・macOS・Ubuntu の通常 CI | fmt、Clippy、DB を必要としない通常試験 |
| Ubuntu の実 PostgreSQL 結合 CI | Migration、Repository、競合と回帰の結合試験 |
| Windows 実機 | 全 feature の試験 |
| macOS 実機 | 変更内容に応じた重点検証 |
| Docker | Migration、データの永続化、再起動後の動作 |
| OS 固有処理を変更した場合 | 対象 OS での重点検証 |

fmt、Clippy、CI と上記の必要な検証を完了し、独立レビューの指摘を処理して再検証する。ユーザーが主要コードを理解したこと、検証と判断の記録が揃っていることを確認し、ユーザーの最終承認で Phase 2 を完了とする。検証の除外や残存リスクの受容にはユーザー承認が必要である。手順は [開発・検証手順](development.md)、結果は [Phase 2 の開発・検証記録](phase-2-record.md) を参照する。

### 追加の Migration 検証

- 後続 Migration の履歴にチェックサム不一致があるとき、先行する未適用ファイルも実行されないこと。
- 適用済み履歴の途中欠損を事前検査で拒否すること。
- 同じデータベースへの同時 Migration 実行が直列化されること。
- 異常終了した実行の Migration ロックが解放され、別セッションから取得できること。
- COMMIT 後の後処理失敗では `1` を返し、ロールバック済みとして報告しないこと。適用済みと確認できる場合はその状態を報告すること。
- COMMIT の明示的な拒否を確定失敗とし、対象ファイルが未適用で、先行適用分を保持し、後続適用を中止して `1` を返すこと。
- COMMIT の成否を確定できなければ、結果不明として報告し、後続適用を中止して `1` を返すこと。
- どちらの場合も無条件の再試行を行わないこと。

### Repository の COMMIT 検証

- COMMIT の明示的な拒否による確定失敗と成否不明を区別すること。
- 成否不明時は `CommitOutcomeUnknown` 相当の型付きエラーを返すこと。
- 確定失敗・成否不明のいずれも無条件に再試行せず、成否不明時には取得失敗状態による上書きも行わないこと。

### 日時精度の検証

- マイクロ秒精度で正確に表現できる日時を受理すること。
- 小数秒のナノ秒部分が 1,000 で割り切れない入力を拒否すること。
- IE が生成する時刻は、生成時にマイクロ秒未満が切り捨てられること。
- 受理した日時を実 PostgreSQL に保存・復元し、Floating のローカル日時と UTC の瞬間がそれぞれ変化しないこと。
- うるう秒や保存型の範囲外など、正確に表現できない日時を拒否すること。

## 残存する制約と未確認事項

- 公開資料のみでは、対象 GET の個人用 `inbox_project` が実際に欠損する条件や、数値の `workspace_id`・`folder_id` が出現するかを確認できていない。IE の受理・保存契約は [Todoist Projects](#todoist-projects) に従う。
- Due の実応答における `is_recurring`、`string`、`lang` の欠損・NULL 条件、Floating の `timezone` の省略、Fixed の `timezone` の欠損・NULL、`date` と別の `datetime` キーや `Z` 以外のオフセットの出現、Deadline の `lang` の省略・NULL 条件は未確認。公式の GET 定義にない日時表現とゾーン名の許容範囲は Phase 4 の Provider 設計で扱う。
- Projects の順序整数や Duration の量の上限、旧順序整数の提供期限は公開資料から確認できていない。保存時には `INTEGER` の範囲を検証する。
- SQLx の具体的な API、COMMIT の明示的な拒否と成否不明の判定方法、障害注入方法、依存ライブラリのバージョンや feature、SQL ファイルと Rust のシグネチャ・エラー定義は実装時に確認する。取得中断・リソース置換の COMMIT 成否不明時の復旧、取得結果の順序制御は Phase 6 の設計事項とする。

既存の DB 接続・起動経路は [Phase 1 の実装ガイド](phase-1.md)、Phase 全体の順序は [開発ロードマップ](roadmap.md) を参照する。
