# Phase 2 の開発・検証記録

## 承認と進捗

| 項目 | 状態 |
| --- | --- |
| 設計承認 | 2026-12-04 に永続化の基本契約と検証・完了条件を承認。最終調整 4 件は下記の個別承認を経て 2026-12-05 に完了。[詳細設計](phase-2.md) は **Approved** |
| 実装開始前の文書最終レビュー | R1 の M1〜M3・L1 の対応方針を 2026-12-05 に承認し、2 文書に反映。重点再レビュー待ち |
| 実装開始 | 未承認。ユーザーによる別途指示は未受領で、製品コードは未着手 |
| 実装・製品検証の完了 | 未完了。製品検証は全項目 NOT RUN |
| ユーザーによる最終承認 | 未実施 |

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
| Migration・Repository | SQLx の具体的な API、COMMIT の明示的な拒否と成否不明の判定方法、障害注入方法は実装時に確認する |

IE の保存・受理契約と、実応答で未確認の事実は [詳細設計](phase-2.md#残存する制約と未確認事項) に記載する。

## 実装・設計判断

実装開始の指示を受けた後、実際の対象ブランチ・コミット・作業ツリー、変更ファイルと責務、実装時の判断と根拠、主要型・関数への参照を記録する。

## 製品検証

検証の判定基準と環境は [Phase 2 の検証と完了条件](phase-2.md#検証と完了条件) を参照する。

| 検証対象 | 結果 |
| --- | --- |
| Domain 単体試験。表現可能な日時の受理と、過精度・表現不能な日時の拒否を含む | NOT RUN |
| Migration の初回・追加適用、全適用済みでの再実行、互換性、COMMIT 前の確定失敗・ロールバックと適用中止。[明示的拒否・成否不明と再試行の検証](phase-2.md#追加の-migration-検証) を含む | NOT RUN |
| Migration の後続チェックサム不一致時に先行する未適用ファイルも実行しないこと | NOT RUN |
| Migration の適用履歴の途中欠損を拒否すること | NOT RUN |
| 同じ DB への同時 Migration 実行の直列化 | NOT RUN |
| Migration 異常終了時のロック解放 | NOT RUN |
| COMMIT 後の後処理失敗の終了コードと適用状態の報告 | NOT RUN |
| 全公開 Repository 操作の実 PostgreSQL 結合試験。[Repository の COMMIT 検証](phase-2.md#repository-の-commit-検証) と [生成時刻の正規化・日時の保存復元](phase-2.md#日時精度の検証) を含む | NOT RUN |
| 接続間データ分離、外部キー・CASCADE、未存在接続・未取得・正常取得 0 件の区別 | NOT RUN |
| 置換の原子性、分割一括 INSERT 途中の障害、取得失敗時のデータ・成功時刻の保持 | NOT RUN |
| 同一リソースの書き込み直列化、異なるリソース・接続の並行書き込み、接続削除との競合 | NOT RUN |
| 読み取りスナップショットの整合性 | NOT RUN |
| SQL インジェクション対策、秘密情報・入力値の漏洩防止 | NOT RUN |
| Phase 1 の既存機能の回帰 | NOT RUN |
| fmt、Clippy、Windows・macOS・Ubuntu の通常 CI、Ubuntu の実 PostgreSQL 結合 CI | NOT RUN |
| Windows 実機の全 feature、macOS の変更に応じた重点実機検証 | NOT RUN |
| Docker での Migration・永続化・再起動確認 | NOT RUN |
| OS 固有処理変更時の対象 OS での重点検証 | NOT RUN |

実施後は [開発・検証手順](development.md) に従い、実行日、対象ブランチ・コミット・差分、環境、コマンド、判定と証跡を記録する。競合試験では明示的な同期と意図した競合の確認結果も残す。Phase 1 の既存結果と今回限りの検証除外は [Phase 1 の開発記録](phase-1-record.md) を参照する。

## レビューと完了承認

| 項目 | 状態 |
| --- | --- |
| Phase 2 製品の独立レビューと指摘対応・再検証 | 未実施 |
| ユーザーによる主要コードの理解確認 | 未実施 |
| 検証の記録と合格条件の照合 | 未実施 |
| ユーザーによる Phase 2 の最終承認 | 未実施 |

実施後は指摘・対応と再検証、ユーザーの理解確認、検証除外・残存リスクの受容判断があればその承認、最終承認、Git 上の反映を個別に記録する。
