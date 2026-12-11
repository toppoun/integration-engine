# Phase 3 の開発・検証記録

## 承認と進捗

| 項目 | 状態 |
| --- | --- |
| 設計承認 | 2026-12-07 にユーザーが統合仕様を承認。同日、実装前確認の決定事項 D1〜D12 を確定した。[詳細設計](phase-3.md) は **Approved**。D1〜D12 は詳細設計の各節に反映済み |
| 実装開始 | 2026-12-07 にユーザーの「Integration Engine — Phase 3 実装開始」の指示で開始。実装者は Claude Opus。`main` の `daf03af4231f8ea701caf7c1580a25b207e1c55c` から `phase-3/auth` を作成 |
| 実装・検証 | 2026-12-07 に実装し、macOS ネイティブの実 PostgreSQL で検証した（エージェント環境）。結果は [検証結果](#検証結果) を参照。Windows・Ubuntu・Docker・CI は NOT RUN<br>2026-12-10 追記: その後、Windows 実機、Docker Compose 実機、GitHub Actions（Ubuntu の実 PostgreSQL を含む）で検証し、すべて PASS。Ubuntu ネイティブ実機は NOT RUN で、完了条件からの除外をユーザーが承認した。[最終検証と完了承認](#最終検証と完了承認) |
| 独立レビュー | 2026-12-07 に Codex が R1 を実施。Critical 0、High 1、Medium 3、Low 2。[R1 の指摘と修正](#独立レビュー-r1-の指摘と修正)。続いて Codex が R1 の再レビューを実施し、新たな指摘 4 件（High 1、Medium 2、Low 1）と未解決 2 件（P3-03、P3-06）を報告した。[R1 の再レビューと R2 の修正](#r1-の再レビューと-r2-の修正)。さらに Codex が R2 の独立再レビューを実施し、残存指摘 4 件（R2-N01〜R2-N04、いずれも Medium）を報告した。[R2 の再レビューと R3 の修正](#r2-の再レビューと-r3-の修正)。続いて Codex が R3 の独立再レビューを実施し、製品コードに追加の修正が必要な指摘はなく、試験基盤の残存指摘 2 件（R3-N01、R3-N02、いずれも Medium）を報告した。[R3 の再レビューと R4 の修正](#r3-の再レビューと-r4-の修正)。R4 の限定独立レビューでは、試験基盤の指摘 2 件（R4-N01、R4-N02、いずれも Medium）が報告された。[R4 の限定独立レビューと R5 の修正](#r4-の限定独立レビューと-r5-の修正)。2026-12-10 に Claude Code（R5 の修正とは別のセッション）が R5 の限定独立レビューを実施し、R4-N01・R4-N02 を Resolved と判定した。新たな指摘は Critical・High・Medium 0、Low 4（L1〜L4）。これで macOS での製品コード・試験基盤の独立レビューを終えた。[R5 の限定独立レビューと macOS の検証の確定](#r5-の限定独立レビューと-macos-の検証の確定) |
| 指摘対応・再検証 | 2026-12-07 にユーザーが 6 件すべての修正方針を承認し、修正を指示した（「Integration Engine — Phase 3 R1 修正指示」）。修正し、macOS で再検証した。R1 の再レビューの後、ユーザーが 6 項目の修正方針・追加仕様・Phase 7 への引き継ぎを承認し、修正を指示した（「Integration Engine — Phase 3 R2 修正指示」）。修正し、macOS で再検証した。R2 の再レビューの後、ユーザーが残存指摘 4 件の対応、2 件の設計判断、Windows の追加検証方針を承認し、修正を指示した（「Integration Engine — Phase 3 R3 修正指示」）。修正し、macOS で再検証した。R3 の再レビューの後、ユーザーが試験基盤の残存指摘 2 件の修正方針を承認し、修正を指示した（「Integration Engine — Phase 3 R4 修正指示」）。修正し、macOS で再検証した。R4 の限定独立レビューの後、ユーザーが試験基盤の指摘 2 件の修正方針を承認し、修正を指示した（「Phase 3 R5 — 試験基盤の限定修正指示」）。2026-12-10 に修正し、macOS で再検証した。指摘は R5 の限定独立レビューの前で、Resolved とは確定していなかった。R5 の限定独立レビューの後、ユーザーが R3-N01・R3-N02・R4-N01・R4-N02 を Resolved とし、R6 のコードの修正をしないこと、Low の L1・L2 は文書だけを訂正し、L3・L4 は残存リスク・改善候補として記録して対応を延期することを承認した（2026-12-10、「Phase 3 — macOS 検証確定・Windows 実機検証への引き継ぎ」） |
| ユーザーによる主要コードの理解確認 | 完了。主要コードの理解と総合復習を終えたことを、2026-12-10 にユーザーの「Phase 3 — 最終完了記録」で確認した。[完了承認](#完了承認2026-12-10) |
| ユーザーによる最終承認 | 2026-12-10 に最終承認。Phase 3 は **Completed**。[完了承認](#完了承認2026-12-10)<br>それまでの記録: Phase 3 は **Implemented**（R5 の限定独立レビューで macOS の独立レビューを終えた。Windows の実機検証、Ubuntu ネイティブ・通常の Docker Compose・CI での検証の前。[Windows の実機検証への引き継ぎ](#windows-の実機検証への引き継ぎ)） |
| Git への反映 | 未実施。変更はすべて作業ツリーにあり、コミット・push・PR 作成・マージはしていない。ユーザーの指示でこれらは禁止されている<br>2026-12-10 追記: Windows の実機検証への引き継ぎまでの作業ツリーの変更は、WIP コミット `23fdef3713883222136cfe161b1ad55f4fedeb8d` として `phase-3/auth` にコミットされ、`origin` に push 済み。最終完了記録の文書更新は未コミット。コミット・push・PR 作成・マージはユーザーが行う。[完了時の Git の状態](#完了時の-git-の状態)<br>2026-12-11 追記: 完了。最終完了記録の文書更新は `24a56b3080bad70903ff4c3a3d1d3f6de9de0f9b` として `phase-3/auth` にコミットされ、PR #5 で `main` にマージ済み。マージコミットは `ccebd980d00fcdca6e02f917a42025be245b5faa`（2026-12-10）。[main へのマージ](#main-へのマージ2026-12-11-追記) |

照合の基準は、Phase 2 の PR #4 のマージコミット `daf03af`（2026-12-06）。承認済み仕様の原本は、ユーザーが提示した `phase-3-approved.md`（Approved 2026-12-07）。[Phase 2 の main へのマージ](phase-2-record.md#main-へのマージ2026-12-07-追記)

## 依存関係（D1）

`Cargo.toml` に次の 5 つを追加した。いずれも `default-features = false`。

| クレート | 版 | feature | 用途 |
| --- | --- | --- | --- |
| `getrandom` | 0.4.3 | なし | OS の CSPRNG から Secret の 32 バイトを得る |
| `base64` | 0.22.1 | なし | Secret の Base64URL（padding なし）。`alloc` を使わず固定長のバッファに直接エンコード |
| `sha2` | 0.11.3 | `zeroize` | キー全体の SHA-256。ハッシュの内部状態を破棄時に消去 |
| `subtle` | 2.6.1 | なし | 保存済みハッシュとの定数時間比較 |
| `zeroize` | 1.9.2 | なし | 所有する秘密バッファ（配列）の消去 |

`Cargo.lock` の差分は追加だけで、既存のパッケージの版は変わっていない。

- 新規パッケージ: `subtle 2.6.1`、`zeroize 1.9.2`。`getrandom 0.4.3`、`base64 0.22.1`、`sha2 0.11.3` は既に推移的な依存関係として固定されていた。
- 既存パッケージの依存の追加: `block-buffer 0.12.1` と `digest 0.11.3` に `zeroize`（`sha2` の `zeroize` feature による）。
- `integration-engine` の依存に上記 5 つを追加。

## 変更ファイルと責務

### 新規

| ファイル | 責務 |
| --- | --- |
| [0004_create_api_keys.sql](../migrations/0004_create_api_keys.sql) | `api_keys`。仕様どおりの列と CHECK、`key_hash` の UNIQUE |
| [0005_create_api_key_permissions.sql](../migrations/0005_create_api_key_permissions.sql) | `api_key_permissions`。1 権限 1 行、両方の FK を CASCADE。追加インデックスなし（D12） |
| [domain/api_key.rs](../src/domain/api_key.rs) | `ApiKeyId`、`ApiKeyName`、`ApiKeyMetadata`、`ApiKeyStatus`、`Permission`、`ConnectionPermissions`、`AccessDenied`、`check_access`（認可の判定表） |
| [security/mod.rs](../src/security/mod.rs) | `ApiKeySecret`（生成と原本）、`PresentedApiKey`（受信キーの形式検証）、`ApiKeyHash`（SHA-256、定数時間比較）、`AuthenticatedKey`（認証済み主体） |
| [storage/store/api_keys.rs](../src/storage/store/api_keys.rs) | 管理 6 操作、`authenticate`、`authorize_read`、`authorize_refresh`、`AccessError`、`ACCESS_TIMEOUT`、`Revocation` |
| [api/auth.rs](../src/api/auth.rs) | 認証 Middleware `authenticate`、Bearer の構文、`ApiError` と JSON 化、`AccessError` からの変換、404・405 の fallback |
| [cli/api_key.rs](../src/cli/api_key.rs) | `ie api-key` の 6 コマンド、引数の検証、出力形式、`ApiKeyCommandError` と回復手順 |
| `security/tests.rs`・`api/auth/tests.rs`・`cli/api_key/tests.rs` | 各モジュールの単体試験 |
| [tests/postgres/api_keys.rs](../tests/postgres/api_keys.rs) | 実 PostgreSQL での管理操作、制約、認証・認可、COMMIT の 3 分類、期限とキャンセル、秘密の非露出 |
| [tests/postgres/api_key_concurrency.rs](../tests/postgres/api_key_concurrency.rs) | 管理操作同士、認証・認可と管理操作の競合、同一スナップショット |
| [tests/postgres/auth_http.rs](../tests/postgres/auth_http.rs) | 試験用 Router による HTTP の認証・認可、503・500、切断、停止処理、本番 Router、TRACE ログ |
| [tests/postgres/api_key_cli.rs](../tests/postgres/api_key_cli.rs) | 実バイナリの 6 コマンド、終了コード、DB 障害、COMMIT 不明、stdout の障害、出力とログの秘密 |

### 変更

| ファイル | 変更内容 |
| --- | --- |
| `Cargo.toml`・`Cargo.lock` | D1 の依存関係 |
| [domain/connection.rs](../src/domain/connection.rs) | UUID v7 の判定と正規表記の解析を共通化。CLI 引数用に `ConnectionId` の `FromStr`（正規表記だけ）と `Display` を追加 |
| [domain/time.rs](../src/domain/time.rs) | `parse_rfc3339_utc`（D9） |
| [domain/error.rs](../src/domain/error.rs)・[domain/mod.rs](../src/domain/mod.rs) | API キーの検証エラー、モジュールの公開 |
| [storage/store/mod.rs](../src/storage/store/mod.rs)・[storage/mod.rs](../src/storage/mod.rs) | `StoreError` に `ApiKeyNotFound`・`ApiKeyAlreadyExists`・`ApiKeyInactive`。公開の追加 |
| [storage/store/connections.rs](../src/storage/store/connections.rs) | 接続 1 件の SELECT を共有し、認可のトランザクションから呼べる `read` を追加 |
| [storage/migration.rs](../src/storage/migration.rs) | 単体試験の期待値を 5 件に |
| [api/mod.rs](../src/api/mod.rs)・[cli/mod.rs](../src/cli/mod.rs)・[main.rs](../src/main.rs)・[lib.rs](../src/lib.rs) | モジュールの公開、`api-key` サブコマンド、`run_api_key`（起動時の DB・Migration 確認とプールの終了） |
| `tests/postgres.rs`・`tests/postgres/support.rs` | 新しい試験モジュール、`reexec_alone`、試験用のキー発行・権限・RLS ゲートの補助 |
| `tests/postgres/migration.rs`・`migration_cli.rs` | Migration 件数の期待値を 5 件に。Phase 2 の DB への追加適用の試験。`doctor` のロック試験の追加版を 6 に（下記） |
| 文書 | 本記録、[詳細設計](phase-3.md)、[アーキテクチャ](architecture.md)、[ロードマップ](roadmap.md)、[文書一覧](README.md)、[ルート README](../README.md)、[Phase 2 の記録](phase-2-record.md)（PR #4 のマージを追記） |

Migration 0001〜0003、`phase-2.md`、本番の Router（`api::router`）、PostgreSQL の設定、環境変数は変更していない。

## 主要な型・関数

| 型・関数 | 要点 |
| --- | --- |
| `ApiKeySecret::generate` | UUID v7 と 32 バイトの乱数から 83 バイトの固定長バッファに原本を組み立てる。乱数の取得失敗は `GenerateError`。原本の参照は `expose` だけ |
| `PresentedApiKey::parse` | 長さ 83、`ie_`、区切り、正規の小文字 UUID v7、32 バイトに復号でき再エンコードで一致する Base64URL を検証する。分割に `_` を使わず固定位置で切る |
| `ApiKeyHash` | キー全体の SHA-256。`from_stored` は 32 バイト以外を拒否。`matches` は `subtle::ConstantTimeEq` |
| `AuthenticatedKey` | 認証済みのキー ID だけを持つ。生成は crate 内（Storage の `authenticate`）に限る |
| `check_access(status, granted, required)` | 判定表。無効キー → `InvalidKey`、権限なし → `NotFound`、別の権限だけ → `Forbidden` |
| `PostgresStore::authenticate` | ID で 1 行を読み、ハッシュを定数時間比較し、失効・期限を確認する。全体を `ACCESS_TIMEOUT` で包む |
| `PostgresStore::authorize_read`・`authorize_refresh` | `REPEATABLE READ READ ONLY` の 1 トランザクションでキーと権限を 1 文で読み、Read なら同じスナップショットで接続を読む。判定は COMMIT の後 |
| `WriteConnection::unsettled` | 認証・認可でも最初の文の前に立て、トランザクションの終了後に下ろす。立ったまま破棄された接続はプールへ返さず閉じる |
| `AccessError` | `Denied(AccessDenied)`・`TimedOut`・`Store(StoreError)`。HTTP の分類（D11）の入力 |
| `api::authenticate` | Bearer を検証して `authenticate` を呼び、成功時に `AuthenticatedKey` を Extensions に入れ、`Authorization` を除く |
| `ApiError` | 7 種の HTTP エラーと JSON。401 に `WWW-Authenticate: Bearer` |
| `cli::api_key::run` | 6 コマンド。`create` は COMMIT の確認後にだけ原本を書き、COMMIT の分類と出力失敗を `ApiKeyCommandError` で報告する |

## 設計判断と根拠

| 判断 | 根拠 |
| --- | --- |
| 認証の接続を最初の文の前から「未確定」とし、全応答を読み終えたときだけ確定にする | 期限超過や Future の破棄で応答の途中の接続がプールに戻ると、次の利用者が前の応答を読む。Phase 2 の `WriteConnection` と `close_on_drop` を再利用した（D2） |
| 認可の判定を COMMIT の後に返す | 拒否（401・403・404）は通常の結果で、接続を閉じる理由がない。判定の前に COMMIT すれば、拒否でも接続を再利用できる |
| キーと権限を 1 文で読む（`ARRAY` の副問合せ） | `REPEATABLE READ` のスナップショットは最初の文で決まる。最初の文でキーと権限を読めば、「スナップショットの取得前に確定した失効・剥奪だけを反映する」境界が文の単位で明確になる |
| 接続は Read を許可した場合だけ読む | 権限のない主体の処理で接続の情報を読まない。存在の秘匿（D5）を型の流れでも保つ |
| 管理操作のロック順序を API Key → Connection → Permission に固定 | 同じキーへの書き込みをキー行で直列化し、接続削除とは Phase 2 と同じ `FOR KEY SHARE` で整合させる。異なる順序の取得によるデッドロックを避ける |
| `create` の COMMIT が `CommitAppliedWithError`・`CommitOutcomeUnknown` のときは原本を出さない | 仕様の「COMMIT 成功を確認したときだけ出力」。保存済みの可能性があるため ID と失効手順を出す |
| CLI の ID の引数は `ApiKeyId`・`ConnectionId` の `FromStr` で clap が検証する | 形式の誤りを終了コード 2 にし、DB に接続しない（D7）。正規表記だけを受け付け、1 つの ID の表記を 1 つにする |
| `list` と `permissions` に見出し行を付けない | 仕様は列だけを定める。見出しのない固定の列順は、シェルでの加工に向く。列の順序は詳細設計に明記した |
| 試験用の HTTP Router を試験コード内に置く | 本番の Router に検証用ルートを追加しない（ユーザーの制約）。Middleware と認可の関数は公開 API なので、試験から本番と同じ組み立てで使える |
| TRACE ログの試験を専用プロセスで実行する（`reexec_alone`） | `tracing` はログ地点の有効・無効をプロセス全体でキャッシュし、Subscriber が 1 つの間は最初に到達したスレッドで決める。他の試験のスレッドが先に到達した地点は、この試験でも無効のままになる（全体実行で検出、下記） |

## 承認済み契約との対応

| 決定 | 実装と検証 |
| --- | --- |
| D1 依存関係 | `Cargo.toml`。`Cargo.lock` の差分は追加だけ。`--locked` で build・test |
| D2 期限 | `ACCESS_TIMEOUT` = 2 秒。接続取得を含む。超過は `TimedOut` → 503。未確定の接続は閉じる。停止の 10 秒は変更なし。試験: `a_stalled_access_check_ends_at_its_deadline_and_frees_its_connection`、`access_deadlines_cover_the_pool_and_cancellation_closes_the_connection`、`a_disconnected_client_frees_the_connection_of_its_check`、`shutdown_during_a_stalled_check_finishes_within_its_deadline` |
| D3 管理 CLI の期限 | 新しい全体期限なし。残存リスクに記録 |
| D4 認可関数 | `authorize_read`（接続メタデータを返す）、`authorize_refresh`（何も返さない）。試験: `authorization_decides_from_one_snapshot`、`authorization_checks_the_key_again_and_returns_only_what_the_permission_allows` |
| D5 エラーの優先順位 | `route_layer` と fallback。試験: `route_and_method_are_decided_before_authentication`、`the_permission_matrix_holds_over_http` |
| D6 Bearer | `bearer_token`。試験: `the_bearer_scheme_is_case_insensitive_and_followed_by_spaces`、`other_authorization_forms_are_refused`、`requests_without_a_valid_key_never_reach_a_handler` |
| D7 CLI の入力 | clap の value parser と Domain の型。試験: `invalid_arguments_are_usage_errors`、`usage_errors_exit_with_2_before_any_database_access` |
| D8 CLI の出力 | 出力形式、6 コマンドの出力失敗、原本の直接書き込み、回復手順。試験: `cli::api_key::tests`、`output_failures_are_reported_after_the_change`、`create_never_prints_a_key_whose_commit_is_not_confirmed` |
| D9 日時の精度 | `parse_rfc3339_utc`。試験: `rfc3339_input_must_be_exact_to_the_microsecond` |
| D10 名前 | `ApiKeyName::new`。試験: `api_key_names_follow_the_approved_rules`、`the_schema_rejects_keys_and_permissions_it_cannot_hold` |
| D11 DB エラーの分類 | `From<AccessError> for ApiError`。試験: `access_errors_map_to_the_http_contract`、`database_failures_are_503_and_invalid_data_is_500` |
| D12 文書と既存試験 | 許可された文書だけを更新。`phase-2.md` は変更なし。Migration の件数の期待値を 5 件にし、検査は弱めていない。`connection_id` 先頭のインデックスなし（スキーマ試験でインデックスの一覧を固定） |

## 検証結果

### 環境とコマンド

- macOS 26.6.2（arm64）、Rust 1.100.1、PostgreSQL 18.7（Homebrew、`/opt/homebrew/opt/postgresql@18`）。エージェント環境から実行。
- 実 PostgreSQL の試験は既存の隔離基盤（試験ごとの一時クラスタ、障害注入プロキシ、試験が作ったリソースだけを操作）で実行した。
- 対象は作業ツリー（ベース `daf03af` + 未コミットの変更）。コミットしていないため、コミット ID による特定はできない。

| 検証 | コマンド | 結果 |
| --- | --- | --- |
| ビルド | `cargo build --locked --bin ie` | PASS |
| 書式 | `cargo fmt --all --check` | PASS |
| 静的検査 | `cargo clippy --locked --all-targets -- -D warnings` | PASS |
| 静的検査（全 feature） | `cargo clippy --locked --all-targets --all-features -- -D warnings` | PASS |
| 通常試験 | `cargo test --locked` | PASS |
| 実 PostgreSQL を含む全試験 | `cargo test --locked --all-features` | PASS（下記の修正後。修正前の 1 回目は FAIL） |
| 全試験の繰り返し | `cargo test --locked --all-features` を連続 3 回（修正後） | PASS（3 回とも全件成功、FAIL なし） |
| Windows 実機 | — | NOT RUN（環境なし） |
| Ubuntu ネイティブ | — | NOT RUN（環境なし） |
| Docker の PostgreSQL | — | NOT RUN |
| GitHub Actions | — | NOT RUN（push していない） |

### 全試験の 1 回目の失敗と修正

修正前の `cargo test --locked --all-features` で 2 件が FAIL した。いずれも試験側の問題で、製品コードは変更していない。

| 試験 | 原因 | 修正 |
| --- | --- | --- |
| `migration::doctor_does_not_take_the_migration_lock` | Phase 2 の試験は「埋め込みの 3 件 + 追加の版 4」でロックを保持していた。Phase 3 で埋め込みが 5 件になり、追加の版 4 が適用済みの 0004 と衝突して、履歴の確認で即座に失敗した | 追加の版を、埋め込みの 5 件の次の 6 にした。試験の意図（`doctor` が Migration のロックを待たない）と検査は変えていない |
| `auth_http::logs_at_trace_never_contain_the_key_or_its_hash` | 他の試験と同じプロセスで実行され、`tracing` のログ地点のキャッシュにより 503 の警告ログが捕捉されなかった（設計判断の表を参照）。単独実行では PASS していた | この試験を専用の子プロセスで実行する `reexec_alone` を追加した。検査の内容は変えていない |

修正後、2 件をまとめて実行して PASS、続いて全検証（上表）を再実行してすべて PASS。

### 期限・キャンセルの実測（実装者の macOS 実行）

| 事象 | 観測値 |
| --- | --- |
| 応答が止まった認証・認可 | 約 2.001〜2.002 秒で `TimedOut`。次の確認は新しいバックエンドで約 39〜59 ms 後に成功 |
| HTTP で応答が止まった認証 | 約 2.002〜2.003 秒で 503。次のリクエストは約 45〜60 ms 後に成功 |
| 認証中のクライアントの切断（プール 1 接続） | 次のリクエストが約 33 ms で成功。キャンセルで接続が閉じられ、枠が戻った |
| 停止処理と止まった認証の競合 | 503 と停止処理の完了が約 1.99 秒。停止の 10 秒の期限内 |

試験は、期限超過が 2 秒以上かつ 2 秒 + 余裕（Storage 0.5 秒、HTTP 1 秒）未満であること、切断後の次のリクエストが 2 秒未満で別のバックエンドを使うこと、停止処理が停止の期限内に終わりプールが閉じることを検査する。個々の値は環境に依存し、保証値ではない。

### 同一スナップショットの試験の有効性の確認

`authorization_decides_from_one_snapshot` は、認可の最初の文（`api_keys` の読み取り）を行レベルセキュリティのゲートで止め、その間に接続の改名・権限の剥奪・キーの失効を確定させる。`REPEATABLE READ` では元の接続を返し、試験は PASS する。製品コードを一時的に `READ COMMITTED` に変えると、改名後の値を読んで FAIL することを確認した（変異試験）。確認後、製品コードをバックアップから戻し、`cmp` で一致を確認した。最初の版はゲートを接続の読み取りに置いていたため `READ COMMITTED` でも PASS してしまい、この確認で検出して修正した。

### 実装中に検出して修正した不具合

- 試験の期待値: COMMIT の 3 分類の試験で、反映済みのキーの数を 4 と誤っていた。反映するのは `CommitAppliedWithError` と `CommitOutcomeUnknown` の 2 件で、期待値を 2 に直した。
- 試験の前提: 不正な保存値の試験で、権限行がある状態でキー ID を更新して FK に阻まれた。先に権限を消すよう直した。
- 試験の前提: 出力失敗の試験で、権限のない `permissions` は何も出力しないため成功（0）が正しい。権限を付与してから実行するよう直した。
- Clippy の指摘（冗長なクロージャ、不要な借用）を、秘密のコピーを増やさない形（`as_slice`）で修正した。

## 未検証事項

- Windows・Ubuntu ネイティブ・Docker の PostgreSQL・GitHub Actions での実行（NOT RUN）。特に Windows の停止処理と Ctrl+C、プロセス間の試験。
- 独立レビュー（未実施）。
- 乱数の品質は OS の CSPRNG と `getrandom` に依存し、試験では生成失敗の扱いと標本の非重複だけを確認した。定数時間比較は `subtle` の使用をコードで確認するだけで、時間の計測はしていない。
- 標準ライブラリの stdout のバッファ、OS、HTTP・SQLx の内部バッファに残る秘密の消去（保証範囲外）。
- 本番の業務 API が存在しないため、Read・Refresh の実処理と組み合わせた認可（Phase 6・7）。

## 残存リスク

| リスク | 内容 |
| --- | --- |
| 管理 CLI のロック待ち（D3） | 管理操作は全体期限を持たない。長いトランザクションがキー行・接続行を保持すると待ち続ける。利用者は `Ctrl+C` で中断できる |
| 中断時の COMMIT 結果の不明（D3） | COMMIT の送信後に利用者が中断すると、結果を表示できない。`list`・`permissions` で確認する必要がある |
| 期限超過後の接続の回収 | リクエストの期限（2 秒）と接続の回収（SQLx の最大 5 秒）は別。回収中はプールの枠が埋まる。合計時間を保証しない |
| プールの枯渇による DoS | 形式の正しいキーは毎回 DB を参照する。認証キャッシュ・レート制限がないため、公開運用では別途対策が必要 |
| 秘密のコピー | 標準ライブラリ、OS、HTTP、SQLx のバッファの消去は保証しない |
| 壁時計への依存 | 期限は認可時点の時刻で判定する。時計の巻き戻りで期限切れの判定が変わり得る |
| 権限の CASCADE | `connection_id` を先頭とするインデックスがないため、接続の削除時の権限の CASCADE は全走査になる（D12 で承認済み。件数が増えた場合は測定に基づき判断） |
| 同じキーへの書き込みの直列化 | 同じキーの別接続への付与もキー行のロックで直列化される（仕様どおり） |
| Phase 7 の期限の積み重ね | 認証と認可がそれぞれ 2 秒のため、1 リクエストで最大約 4 秒になり得る。Phase 7 で再検討する |
| 試験の環境依存 | 期限の試験は時間の上限を検査する。負荷の高い環境では余裕を超える可能性がある |

## Git の状態

- ブランチ `phase-3/auth`、HEAD は `daf03af4231f8ea701caf7c1580a25b207e1c55c`（`main`・`origin/main` と同じ）。
- 変更はすべて作業ツリーにある（追跡ファイルの変更 24、未追跡の新規ファイル・ディレクトリ 15）。ステージ・コミット・push・PR 作成はしていない。

## 独立レビューへの引き継ぎ

### 重点

1. 秘密の扱い: 原本・ハッシュの Debug・エラー・ログ・出力への露出、所有バッファの消去、コピーの有無（`security/mod.rs`、`cli/api_key.rs` の `write_created`）。
2. 接続の処分: 認証・認可の `unsettled` の立て下ろしの位置、拒否と期限超過・キャンセルの区別（`storage/store/api_keys.rs`）。
3. 認可の境界: 1 文目のスナップショット、Read のときだけ接続を読むこと、判定表（`authorization`、`check_access`）。
4. ロック順序と競合: 管理操作のロックの取り方と COMMIT の分類（`grant`・`ungrant`・`revoke`）。
5. HTTP: Bearer の構文、エラーの優先順位、D11 の分類、`Authorization` の除去（`api/auth.rs`）。
6. CLI: 終了コード、出力形式、COMMIT 不明と出力失敗の回復手順（`cli/api_key.rs`）。

### 読む順

1. [詳細設計](phase-3.md) の 3〜8 節
2. [domain/api_key.rs](../src/domain/api_key.rs)（型と判定表）
3. [security/mod.rs](../src/security/mod.rs)（キーの形式・ハッシュ・認証済み主体）
4. [storage/store/api_keys.rs](../src/storage/store/api_keys.rs)（管理操作・認証・認可）と、Phase 2 の [storage/store/mod.rs](../src/storage/store/mod.rs) の `WriteConnection`・COMMIT 判定
5. [api/auth.rs](../src/api/auth.rs)（Middleware と HTTP エラー）
6. [cli/api_key.rs](../src/cli/api_key.rs) と [main.rs](../src/main.rs) の `run_api_key`
7. 試験: `tests/postgres/api_keys.rs` → `api_key_concurrency.rs` → `auth_http.rs` → `api_key_cli.rs`

## 独立レビュー R1 の指摘と修正

2026-12-07 に Codex が独立レビュー R1 を行い、Critical 0、High 1、Medium 3、Low 2 を報告した。同日、ユーザーが 6 件すべての修正方針を承認し、「Integration Engine — Phase 3 R1 修正指示」で修正を指示した。修正者は Claude Opus。作業ツリーは R1 の前と同じ（`phase-3/auth`、ベース `daf03af`、未コミット）。各指摘は修正の前にコードで確認した。以上より前の節は R1 の前の記録として残し、変更していない。R1 で置き換えた記述は [前の節からの変更点](#前の節からの変更点) に示す。

### 指摘と承認された方針

| ID | 重大度 | 指摘 | 承認された方針 |
| --- | --- | --- | --- |
| P3-01 | High | SQLx の正常な返却の ping に期限がなく、応答しない接続がプールの枠を占有し続ける。停止処理も終わらない | 正常な返却に期限を設け、超過したら破棄して枠を回収する。通常時は再利用を維持し、状態不明の接続は再利用しない。2 秒・10 秒の期限は維持。PostgreSQL の設定と依存関係は変えない。外側の timeout だけで内部の返却が続く実装にしない |
| P3-02 | Medium | clap の標準のエラー文が、不正な引数の値をそのまま表示する | 値を再掲しない。終了コード 2 と DB 接続前の拒否を維持する。`--help`・`--version` を維持する。OS の引数・シェルの履歴を保護できないことを文書化する |
| P3-03 | Medium | COMMIT の成否不明の後の回復手順が、元のトランザクションの終了を確かめずに `list` の結果を根拠にしている | 公開 ID の控え → 元のトランザクションの終了の確認 → 同じ ID の再確認 → あれば失効 → 必要なら再発行。待つだけ、1 回の不在を根拠にしない。他の管理操作も同様。COMMIT の 3 分類を維持し、自動再試行・セッションの自動終了・原本の回復はしない |
| P3-04 | Medium | 保存済みハッシュを `Vec<u8>` に復号してから `ApiKeyHash` に移すため、行の他の列の復号エラーの経路でコピーが消去されない | 復号時点から Drop で消去する型で保持し、コピーを避ける。復号の順序だけに頼らない。SQLx・OS のバッファの消去は主張しない |
| P3-05 | Low | `Uuid::now_v7` が乱数源の失敗でパニックする | 既存の `uuid`・`getrandom` で型付きエラーにする。UUID v7 の要件を維持し、独自の暗号処理・依存関係を追加しない。Phase 2 の `ConnectionId` の生成は変えない |
| P3-06 | Low | RFC 3339 で表せない年（10000 年以降・紀元前）を受け付け・出力し得る | API キーの日時を UTC で 0000〜9999 年に限る。CLI の範囲外は終了コード 2、保存済みの範囲外は保存データの不整合（認証・認可では 500）。D9 の精度の規則を維持し、Phase 2 の日時を狭めない。Migration は変えない |

同じ指示で、管理 CLI の出力形式などの確認事項（`list` の 6 列、`permissions` の 2 列と `display_name` の非出力、成功時の文言、英語の診断文を固定契約にしないこと、`ConnectionId` の `FromStr`・`Display`）が承認された。[詳細設計の R1 で承認した事項](phase-3.md#r1-で承認した事項) に反映した。flush だけが失敗する場合の試験の追加も指示された。

### P3-01 SQLx の正常な返却の期限

**修正前の問題**: 1 接続のプールで、認証・認可・その他の処理が正常に終わった後、SQLx がプールに戻す前の ping に PostgreSQL が応答しないと、枠が戻らない。以後の要求は 2 秒ごとに 503 になり続け、停止処理は `Pool::close` が枠の回収を待つため 10 秒の期限を超える。

**根本原因（SQLx 0.9.1 の実装の確認）**:

- `PoolConnection` の `Drop` は、`close_on_drop` が立っていれば閉じる処理（`CLOSE_ON_DROP_TIMEOUT` = 5 秒の期限付き）を、そうでなければ `return_to_pool` を別タスクで実行する。
- `return_to_pool` は接続（`live`）と枠の保持（`DecrementSizeGuard`）を同期的に取り出して `Floating` にし、プールが閉じていれば閉じ、そうでなければ `after_release` の後に `ping` を期限なしで待つ。PostgreSQL の ping は単独の `Sync` を送り、`ReadyForQuery` を待つ。
- 応答がなければ、このタスクは枠を持ったまま止まる。`Pool::close` は全枠の取得を待つため、停止処理も終わらない。
- `Floating` を破棄すると、枠の保持（サイズの減算と枠の解放）とソケットが破棄される。返却が失敗した場合と同じ経路である。
- Phase 3 の 2 秒の期限は `ACCESS_TIMEOUT` で包んだ要求の期限で、返却は要求が終わった後に別タスクで行われるため含まれない。

**修正**:

- Phase 2 の `WriteConnection` を `PooledConnection`（新規 [storage/pooled.rs](../src/storage/pooled.rs)）に改名・移動し、`Drop` を次のようにした。
  - 未確定（`unsettled`）: 従来どおり `close_on_drop`。ping をせずに閉じる。
  - 確定: `self.conn.return_to_pool()` で SQLx 自身の返却の Future を同期的に受け取り（接続と枠の所有が Future に移り、`self.conn` の破棄では何も返さない）、`tokio::time::timeout(RETURN_TIMEOUT, returning)` を実行するタスクを起動する。期限に達すると Future が破棄され、所有する接続が閉じ、枠が戻る。WARN ログを 1 行出す（接続情報・秘密なし）。
  - 実行時がない場合は Future をそのまま破棄する（閉じて枠を戻す）。
- `RETURN_TIMEOUT` = 5 秒（[storage/mod.rs](../src/storage/mod.rs)）。SQLx が未確定の接続を閉じる上限 `CLOSE_ON_DROP_TIMEOUT` と同じ値で、新しい設定項目ではない。最悪の場合、認証・認可の 2 秒 + 返却の 5 秒 = 約 7 秒で枠が戻り、停止処理の 10 秒に収まる。2 秒・10 秒の期限、PostgreSQL の設定、プールの設定、依存関係は変えていない。
- プールの接続を取る経路を `PooledConnection` に揃えた。`PostgresStore::acquire`（管理操作・認証・認可・Phase 2 の書き込み）に加え、`list_api_keys`・`list_api_key_permissions`、`storage::check`（起動時と `/ready`）、`migration::read_history_read_only`（`serve`・`doctor`・`api-key` の起動時の履歴確認）。
- 契約の変更はない。返却の期限の値と根拠は [詳細設計](phase-3.md#接続の取得返却破棄r1-p3-01) に記載した。

**所有権とキャンセル**: 返却の Future は `PooledConnection` の `Drop` の中で作られ、起動したタスクだけが所有する。要求側の Future の破棄（クライアントの切断、`ACCESS_TIMEOUT`）は返却のタスクに影響しない。返却のタスクが期限で破棄されても、実行時の終了で破棄されても、Future が所有する `Floating` の破棄で接続が閉じて枠が戻る。枠が失われる経路はない（`DecrementSizeGuard` が唯一の枠の保持者）。

**枠の回復の経路**: 正常な返却 → ping 応答 → アイドルとしてプールへ（再利用）。ping 無応答 → 5 秒で Future の破棄 → `Floating` の破棄 → ソケットを閉じ、サイズを減らし、枠を解放 → 次の取得で新しい接続。

**Phase 1・2 の接続管理の調査**: `ie migrate` はプールを使わない専用の `PgConnection`。Phase 2 の書き込みは `acquire` を共有するため、この修正が適用される。Phase 2 の読み取り（`get_connection`・`list_connections`・`get_resource_state`・`list_resource_states`・`get_todoist_project`・`get_todoist_task`・`list_todoist_projects`・`list_todoist_tasks`、`begin_snapshot`）は `&PgPool` または `pool.acquire()` を直接使い、SQLx の期限のない返却のまま残した。現時点では `serve` と CLI から呼ばれず（試験だけ）、`begin_snapshot` は `Transaction<'static>` を返す形のため、移すには構造の変更が要る。最小限の共通修正の範囲外とし、Phase 7 に引き継いだ。

**回帰試験**（試験用プロキシに、正常な返却の ping だけを止める障害注入を追加した。単独の `Sync` で、直前の要求が拡張問合せの P・B・D・E・C・H でないものを ping と判定し、文の後の最初の ping を返却の ping とする）:

| 試験 | 確認内容 |
| --- | --- |
| `api_keys::a_stalled_return_of_a_check_frees_its_slot_by_its_deadline` | 1 接続で、認証・`authorize_read`・`authorize_refresh` の後の返却の ping を止める。確認自体は成功し、枯渇中の次の確認は 2〜2.5 秒で `TimedOut`、枠は `RETURN_TIMEOUT` −0.1〜+1 秒で戻り、次の確認は別のバックエンドで成功する。ping を止めた事実を確認する。通常の返却では同じバックエンドを再利用する |
| `api_keys::a_stalled_return_of_other_pooled_work_frees_its_slot_by_its_deadline` | `storage::check`、`migration::check_history`、`grant`（Phase 2 の書き込みと同じ経路）の返却で同じ確認。通常時の再利用も確認 |
| `api_keys::a_return_dropped_with_its_runtime_frees_its_slot` | 返却中に実行時を終了し（返却のタスクの破棄）、別の実行時で同じプールの枠が使えることを確認 |
| `auth_http::a_stalled_return_is_503_until_its_slot_is_freed` | HTTP で、枯渇中は 2〜3 秒で 503、枠の回復後に別のバックエンドで成功 |
| `auth_http::shutdown_during_a_stalled_return_finishes_within_its_deadline` | 返却が止まった状態で停止処理を始め、10 秒の期限内にサーバーが止まりプールが閉じる。返却の開始から `RETURN_TIMEOUT` + 1 秒未満 |

**修正前後の結果**: 修正前のコードで上記 5 件を実行し、4 件が FAIL した（3 件は「解放された枠を待って時間切れ」、1 件は停止処理が期限を超過 `Elapsed(())`）。`a_return_dropped_with_its_runtime_frees_its_slot` は修正前も PASS した（SQLx の返却も実行時の終了で破棄されるため。修正後も同じ性質を保つことの回帰試験）。修正後は 5 件とも PASS（連続 5 回を含む）。

**実測**（修正後の最終の作業ツリー、macOS、`--test-threads=1 --nocapture`。値は環境に依存し保証値ではない）:

| 経路 | 確認の時間 | 枯渇中の要求 | 枠の回復（処理の終了から） | 回復後の要求 |
| --- | --- | --- | --- | --- |
| `authenticate` | 286 µs | 2.0024 秒で `TimedOut` | 5.0120 秒 | 60 ms |
| `authorize_read` | 842 µs | 2.0015 秒で `TimedOut` | 5.0064 秒 | 56 ms |
| `authorize_refresh` | 529 µs | 2.0021 秒で `TimedOut` | 5.0111 秒 | 61 ms |
| HTTP の認証 | 524 µs | 2.0033 秒で 503 | 5.0094 秒 | 67 ms |
| `storage::check` | — | — | 5.0083 秒 | — |
| `check_history` | — | — | 5.0133 秒 | — |
| `grant` | — | — | 5.0079 秒 | — |

停止処理: サーバーの停止 82 µs、プールのクローズ 4.990 秒（返却の開始から 5.002 秒）。修正後の初回の計測（同じ試験）も、確認 0.3〜0.6 ms、枯渇 2.002 秒、回復 5.004〜5.014 秒、回復後 39〜60 ms、プールのクローズ 5.003 秒で、同じ傾向だった。回復後の要求の時間は新しい接続の確立を含む。

**残存リスク**: `return_to_pool` は SQLx の `#[doc(hidden)]` の公開関数で、SQLx の更新で変わり得る（コンパイルで検出）。Phase 2 の読み取りは期限のない返却のまま（Phase 7）。返却の期限中（最大 5 秒）は枠が埋まる。

### P3-02 引数の誤りの診断での値の再掲

**修正前の問題**: `ie api-key revoke <キーの原本>` のように秘密を誤って引数に置くと、clap の標準のエラー文（`invalid value '...' for '<ID>'`、`unexpected argument '...' found` など）が値を stderr に再掲した。

**根本原因**: `Cli::parse()`（clap の標準）が、エラーの文脈（`ContextKind::InvalidValue`・`InvalidArg` など）に入力された文字列を含めて表示する。

**修正**: [cli/mod.rs](../src/cli/mod.rs) に `cli::parse` と `cli::usage_error` を追加し、[main.rs](../src/main.rs) は `cli::parse()` を使う。

- `--help`・`--version`・引数なしのヘルプ（`DisplayHelp`・`DisplayVersion`・`DisplayHelpOnMissingArgumentOrSubcommand`）は clap の `exit()` のまま。
- それ以外は `usage_error` の文を stderr に書き、`error.exit_code()`（2）で終了する。DB に接続する前である。
- `usage_error` は `ErrorKind` ごとの許可リストで組み立てる。不正な値・検証エラーは定義済みの引数名と、許される値の一覧または `DomainError` の固定の理由だけを出す。未知の引数・サブコマンド・競合は固定の文だけを出す（文脈が入力を含むため引数名も出さない）。値の数の誤りと `=` の欠落は引数名だけ。必須の引数の欠落は定義済みの名前。その他は固定の文。
- 名前・権限・期限・未知のオプション・余分な引数の各経路を調べ、すべてこの許可リストで扱われることを試験で確認した。

**回帰試験**: `cli::tests::usage_errors_never_repeat_what_was_typed`（11 の経路）、`usage_errors_name_the_defined_arguments`、`help_and_version_are_left_to_clap`。`tests/cli.rs` の `usage_errors_never_show_a_key_or_hash_typed_as_an_argument`（実バイナリ、ダミーのキーとハッシュを ID・名前・権限・期限・未知のオプション・余分な引数など 15 の位置 × 2 に置き、`IE_LOG_LEVEL=trace` で stdout・stderr に現れないこと、終了コード 2、接続先に置いた待受へ一度も接続しないこと、`--help`・`--version` の回帰）。

**修正前後の結果**: 試験は修正と同時に追加した。修正前のコードでの実行は記録していない（NOT RUN）。修正前の振る舞いはコードと clap の文脈の確認による。修正後は PASS。

**残存リスク**: OS のプロセスの引数とシェルの履歴は保護できない（README・詳細設計に記載）。clap の更新で新しい `ErrorKind` が増えた場合は固定の文になる（値は出ない）。

### P3-03 COMMIT の成否不明の後の回復手順

**修正前の問題**: `create` の成否不明の診断と README は「`list` で ID を確認し、あれば失効」としていた。PostgreSQL のバックエンドが COMMIT をまだ処理している間（同期レプリケーションの待機など）は、`list` に現れず、後で現れる。1 回の `list` で見つからないことを、保存されていない根拠にしてしまう。

**根本原因**: 手順に「元のトランザクションの終了の確認」がなかった。CLI の接続を閉じても、サーバー側の COMMIT は続き得る。

**修正**: [cli/api_key.rs](../src/cli/api_key.rs)。

- `CreateOutcomeUnknown { id, at }`: 公開 ID と時刻 T を診断に含め、「IE の DB ロールで T 以前に始まったトランザクションがなくなった後で、`list` で ID を確認し、あれば失効、新しいキーを発行」と案内する。
- 他の管理操作の成否不明は `OutcomeUnknown { action, at }` とし、同じ確認の後で `list`・`permissions` で確認して必要なら再実行するよう案内する。
- 終了の確認には `pg_stat_activity` の照会（同じロール・同じ DB・`xact_start <= T`）を使う。詳細設計と README に手順と SQL を記載した。
- COMMIT の 3 分類、自動再試行なし、セッションの自動終了なし、原本を出さないことは維持した。Phase 2 の `StoreError` は変えていない。

**回帰試験**:

- 既存の `api_key_cli::create_never_prints_a_key_whose_commit_is_not_confirmed`（COMMIT の後の応答の喪失）を維持した。`revoke` の成否不明の期待する文を新しい文に合わせただけで、検査は変えていない。
- 追加の `api_key_cli::an_unknown_create_is_checked_after_its_transaction_has_ended`:
  - 試験用 DB に遅延制約トリガー（COMMIT 中に advisory lock を取る）を置き、ゲートを閉じる。プロキシで COMMIT を転送した直後に CLI の接続を切る。
  - CLI は終了コード 1、空の stdout、成否不明の診断（公開 ID、RFC 3339 の T、`revoke` の案内）を出す。
  - COMMIT 中のバックエンドがゲートで待つ間、照会は そのバックエンドだけを返し、`list` に ID はない。
  - ゲートを開けると照会が 0 行になり、`list` に `active` で現れ、`revoke` で `revoked` になる。
- 単体試験 `unknown_outcomes_say_how_to_confirm_the_end_of_the_transaction`、`rejected_writes_report_their_action`。

**修正前後の結果**: 追加の試験は修正と同時に作成した。修正前のコードでの実行は NOT RUN。修正後は PASS。

**残存リスク**: 時刻による確認は、IE と PostgreSQL の時計が一致する前提（現行のローカル構成）。同じロールの他の長いトランザクションがあると待ちが長くなる（誤って終了とはしない）。セッションが応答しない場合は DB の管理者の判断が必要。xid による確認（`pg_xact_status`）は `StoreError` の形の変更を要するため採用せず、必要なら承認を得て後続で検討する。

**R2 追記（2026-12-07）**: 上記の `pg_stat_activity` による終了の確認は、R1 の再レビューで確定条件として不十分と判定され、R2 で撤回した（A 案）。[R2 P3-03](#r2-p3-03-commit-の成否不明の診断と運用手順)

### P3-04 保存済みハッシュの復号エラーの経路での消去

**修正前の問題**: `authenticate` は行を `FromRow`（`StoredCredential`）で復号し、`key_hash` を `Vec<u8>` に読んでいた。復号が成功した場合は `ApiKeyHash::from_stored` でコピーした後に `Vec<u8>` を `zeroize` していたが、`FromRow` の中で同じ行の `expires_at`・`revoked_at` の復号が失敗すると、復号済みの `Vec<u8>` が消去されずに解放された。

**根本原因**: ハッシュを、秘密型でない中間の所有バッファで受け取り、消去を成功の経路でだけ行っていた。

**修正**: [storage/store/api_keys.rs](../src/storage/store/api_keys.rs) の `StoredCredential::decode`、[security/mod.rs](../src/security/mod.rs) の `ApiKeyHash`。

- 行を `PgRow` として取り、期限・失効時刻を先に復号して範囲を確認（`KeyValidity::checked`）した後、`key_hash` を `&[u8]` として借用し、`ApiKeyHash::from_stored` で 1 回だけコピーする。中間の所有バッファはない。
- `ApiKeyHash` を `Box<[u8; 32]>` にした。ゼロのバッファをヒープに確保してからコピーするため、移動でスタックにコピーが残らない。`Drop` で `zeroize` して破棄時に消去する。
- 消去は型の所有で保証する。復号の順序（ハッシュを最後に読む）は、失敗時にコピーを作らないための追加の措置で、それだけに頼らない。SQLx の行バッファ・受信バッファ・OS のコピーの消去は保証しない。

**回帰試験**: `api_keys::invalid_stored_keys_are_reported_without_their_values`（正しいハッシュと復号できない日時 `infinity` を `expires_at`・`revoked_at` に置いた行）。`auth_http::logs_at_trace_never_contain_the_key_or_its_hash`（同じ行のキーで HTTP 500、TRACE のログと応答に 2 つのキーの原本・ハッシュがない）。エラーの経路での消去は、上記のコードと型の構造（中間のコピーがなく、唯一のコピーが `ApiKeyHash` にあること）で確認した。解放済みのメモリを読む試験は行っていない。

**修正前後の結果**: 追加の検査の修正前のコードでの実行は NOT RUN。修正後は PASS。

**残存リスク**: SQLx・OS のバッファに残るハッシュ（保証範囲外）。

### P3-05 乱数源の失敗でのパニック

**修正前の問題**: `ApiKeyId::generate` が `Uuid::now_v7()` を使っていた。uuid は乱数の取得に失敗するとパニックする。Secret の乱数の失敗は型付きエラーだったが、ID の失敗はパニックだった。

**根本原因**: 乱数の取得を uuid に任せ、失敗を受け取れない API を使っていた。

**修正**: [security/mod.rs](../src/security/mod.rs) の `ApiKeySecret::generate`・`generate_with`・`new_id`、[domain/api_key.rs](../src/domain/api_key.rs) の `ApiKeyId::from_parts`。

- ID の 10 バイトを `getrandom::fill` で取得し、`uuid::Builder::from_unix_timestamp_millis(ミリ秒, &乱数)` で UUID v7 を組み立てる（既存の依存関係だけ）。失敗は `GenerateError::Random`。
- 時刻が UNIX 元期より前、または 48 ビットを超える場合は `GenerateError::Clock`。
- ID の乱数を先に取得し、失敗した場合は Secret の乱数を取得しない。`ApiKeyId::generate` は削除した（呼び出し元は `generate` だけ）。`ConnectionId` の生成は変えていない。
- 失敗の注入は `generate_with` に乱数源の関数を渡して行う。実 OS の乱数源は変えない。

**回帰試験**: `security::tests::a_failing_random_source_is_an_error_without_fallback`（1 回目＝ID、2 回目＝Secret の取得を別々に失敗させ、`GenerateError::Random`）。`generated_ids_are_uuid_v7_of_the_time_and_the_random_source`（固定の時刻と乱数から期待する UUID v7 と原本、取得の長さ 10・32、`Clock` では乱数を取得しないこと）。`domain::tests::ids_accept_only_the_canonical_text`（`from_parts` の版と表記）。`cli::api_key::tests::a_failing_random_source_creates_nothing`（ID・Secret の各失敗で `create` が `Generate(Random)` を返し、出力がなく、プールが DB に一度も接続しないこと）。

**修正前後の結果**: 修正前のコードでの実行は NOT RUN（修正前の API では ID の乱数源を注入できない）。修正後は PASS。CLI の終了コード 1 は、`ApiKeyCommandError` をすべて終了コード 1 にする `main` の経路による。乱数の失敗を実バイナリで起こす方法がないため、実バイナリでは確認していない。

**残存リスク**: 乱数の品質は OS の CSPRNG と `getrandom` に依存する（前の節と同じ）。

### P3-06 RFC 3339 の年の範囲

**修正前の問題**: chrono は 10000 年以降や紀元前を表せるが、RFC 3339 の年は 4 桁である。CLI の期限、保存済みの値が範囲外だと、`list` などの出力が RFC 3339 として解釈できない。

**根本原因**: D9 の検証（精度・閏秒・chrono の範囲）に、RFC 3339 の年の範囲が含まれていなかった。

**修正**: [domain/time.rs](../src/domain/time.rs) の `check_rfc3339_utc`・`check_optional_rfc3339_utc`、[domain/error.rs](../src/domain/error.rs) の `DomainError::Rfc3339Year`。

- CLI の `--expires-at`（`parse_expires_at`）、`ApiKeyMetadata::restore`（`list`）、認証・認可と管理操作の期限・失効の判定（`KeyValidity::checked`）で範囲を検証する。
- 保存済みの範囲外は `StoreError::InvalidStoredData`（HTTP 500）。
- Phase 2 の日時の検証（`check_utc`）は変えていない。Migration も変えていない。

**回帰試験**: `domain::tests::api_key_times_stay_within_the_years_rfc3339_shows`（9999 年の末の UTC、オフセットで 10000 年になる値、0000 年の始め、その 1 µs 前）。`cli::api_key::tests::invalid_arguments_are_usage_errors` と `api_key_cli::usage_errors_exit_with_2_before_any_database_access`（範囲外は終了コード 2）。`api_key_cli::the_latest_expiry_is_printed_as_rfc3339`（オフセット付きの最終の期限を `create` と `list` が出力し、RFC 3339 として再解析できる）。`api_keys::stored_times_rfc3339_cannot_show_are_invalid_data`（`created_at`・`expires_at`・`revoked_at` に 10000 年と紀元前 2 年を保存し、`list`・認証・認可・`revoke`・`grant` が保存データの不整合）。`auth_http::database_failures_are_503_and_invalid_data_is_500`（10000 年の期限で 500）。

**修正前後の結果**: 修正前のコードでの実行は NOT RUN。修正後は PASS。

**残存リスク**: DB には範囲の CHECK がないため、DB を直接書き換えれば範囲外を保存できる（読み取り時に不整合として扱う）。

### flush だけが失敗する場合（指示 9）

- 単体: `output_failures_of_every_writer_are_returned` に、書き込みはすべて成功し flush だけが失敗する出力先（`FlushFailingWriter`）の場合を追加した。`list`・`permissions`・`revoke`・汎用の 1 行のいずれも、全体を書き込んだ後にエラーを返す。`a_failed_flush_after_the_whole_key_is_reported_with_the_id_only`: `create` の出力の全体が書き込まれた後に flush が失敗するとエラーになり、`KeyNotWritten` の診断は ID と `revoke` の案内を含み、原本の Secret を含まない。
- 実 PostgreSQL: `api_key_cli::a_failed_flush_is_reported_after_the_change`。`create`（`KeyNotWritten`、出力された原本の ID が診断の ID と一致、DB に保存済み、診断に Secret なし）、`grant`・`revoke`（`ResultNotWritten`、変更は反映済み）、`list`・`permissions`（`Output`）。
- `KeyNotWritten` の文を「一部が書き込まれた可能性」から「一部または全部が書き込まれた可能性」に改めた。既存の試験の期待する文を合わせた。
- 結果: PASS。

### 前の節からの変更点

| 前の節の記述 | R1 後 |
| --- | --- |
| `WriteConnection`（`storage/store/mod.rs`）、`WriteConnection::unsettled` | `PooledConnection`（`storage/pooled.rs`）。`unsettled` の意味は同じで、確定した接続の返却に期限を追加 |
| `ApiKeySecret::generate` は UUID v7 と 32 バイトの乱数から原本を組み立てる | `generate_with` に時刻と乱数源を渡す形にし、ID も `getrandom` から型付きエラーで生成 |
| `ApiKeyHash` は固定長配列 | `Box<[u8; 32]>`。保存済みの値は行から借用して 1 回だけコピー |
| 引数の誤りは clap の標準動作 | 終了コードは clap の値のまま、文は `cli::usage_error` |
| 成否不明の `create` は `list` で確認 | 元のトランザクションの終了を確認してから `list` |

Phase 2 の [phase-2.md](phase-2.md) と [Phase 2 の記録](phase-2-record.md) にある `WriteConnection` の記述は、Phase 2 の時点の名前として変更していない。

### R1 の変更ファイル

| ファイル | 変更 | 指摘 |
| --- | --- | --- |
| [storage/pooled.rs](../src/storage/pooled.rs)（新規） | `PooledConnection` と `Drop`（返却の期限、未確定の破棄） | P3-01 |
| [storage/mod.rs](../src/storage/mod.rs) | `RETURN_TIMEOUT`、`check` が `PooledConnection` を使う | P3-01 |
| [storage/migration.rs](../src/storage/migration.rs) | `read_history_read_only` が `PooledConnection` を使う | P3-01 |
| [storage/store/mod.rs](../src/storage/store/mod.rs) | `WriteConnection` を削除し `PooledConnection` を使う（`acquire`・`begin_write`・`finish_commit`） | P3-01 |
| [storage/store/api_keys.rs](../src/storage/store/api_keys.rs) | 一覧の 2 操作の接続、`StoredCredential::decode`、`KeyValidity::checked` | P3-01・P3-04・P3-06 |
| [security/mod.rs](../src/security/mod.rs) | `generate_with`・`new_id`・`GenerateError::Clock`、`ApiKeyHash` の `Box` | P3-04・P3-05 |
| [domain/api_key.rs](../src/domain/api_key.rs) | `ApiKeyId::from_parts`（`generate` を削除）、`restore` の年の範囲 | P3-05・P3-06 |
| [domain/time.rs](../src/domain/time.rs)・[domain/error.rs](../src/domain/error.rs) | `check_rfc3339_utc`・`check_optional_rfc3339_utc`・`Rfc3339Year` | P3-06 |
| [cli/mod.rs](../src/cli/mod.rs)・[main.rs](../src/main.rs) | `cli::parse`・`cli::usage_error` | P3-02 |
| [cli/api_key.rs](../src/cli/api_key.rs) | `CreateOutcomeUnknown`・`OutcomeUnknown` の時刻と手順、`KeyNotWritten` の文、`create` の生成関数の引数、期限の範囲 | P3-03・P3-05・P3-06・指示 9 |
| `src/cli/tests.rs`（新規）、`cli/api_key/tests.rs`、`security/tests.rs`、`domain/tests.rs` | 単体試験 | 各指摘 |
| `tests/postgres/proxy.rs` | 返却の ping の検出と停止、COMMIT の転送後の切断（`StatementFault::CloseAfter`） | P3-01・P3-03 |
| `tests/postgres/support.rs` | `all_idle` | P3-01 |
| `tests/postgres/api_keys.rs`・`auth_http.rs`・`api_key_cli.rs`、`tests/cli.rs` | 結合試験・実バイナリの試験 | 各指摘 |
| 文書 | [詳細設計](phase-3.md)、本記録、[ルート README](../README.md)、[開発・検証手順](development.md)、[文書一覧](README.md)、[ロードマップ](roadmap.md) | — |

依存関係、`Cargo.toml`・`Cargo.lock`、Migration、本番の Router、PostgreSQL の設定、環境変数は R1 で変更していない。

### R1 の検証結果

環境: macOS 26.6.2（arm64）、Rust 1.100.1、PostgreSQL 18.7（Homebrew）。エージェント環境から実行。対象は作業ツリー（ベース `daf03af` + 未コミットの変更。コミット ID なし）。実 PostgreSQL の試験は既存の隔離基盤で実行した。

| 検証 | コマンド | 結果 |
| --- | --- | --- |
| ビルド | `cargo build --locked --bin ie` | PASS |
| 書式 | `cargo fmt --all --check` | PASS（初回は R1 で追加したコードの書式差分で FAIL、`cargo fmt --all` で修正後に PASS） |
| 静的検査 | `cargo clippy --locked --all-targets -- -D warnings` | PASS |
| 静的検査（全 feature） | `cargo clippy --locked --all-targets --all-features -- -D warnings` | PASS |
| 通常試験 | `cargo test --locked` | PASS（単体 84、CLI 9） |
| 実 PostgreSQL を含む全試験 | `cargo test --locked --all-features` | 1 回目 FAIL（下記、環境の資源の枯渇）。対処後に連続 3 回 PASS（各 215 件、FAIL なし） |
| P3-01 の試験の繰り返し | 返却の 5 件を連続 5 回 | PASS |
| 空白の検査 | `git diff --check`（追跡ファイル）、未追跡ファイルの行末の空白・CR・末尾の改行の確認 | PASS |
| Windows 実機・Ubuntu ネイティブ・Docker の PostgreSQL・GitHub Actions | — | NOT RUN |

障害注入が実際に起きたことは、各試験が確認する（返却の ping の停止が消費されたこと、COMMIT の切断が消費されたこと、advisory lock で COMMIT 中のバックエンドが待っていること、別のバックエンドへの切り替え）。

### R1 の全試験の失敗（共有メモリの上限）

1 回目の `cargo test --locked --all-features` で、`shutdown::serve_shuts_down_cleanly_on_os_signals` が FAIL した（他の 118 件は PASS）。試験用の PostgreSQL が起動時に `could not create shared memory segment: No space left on device`（`shmget`、56 バイト）で終了した。

- 原因: macOS の System V 共有メモリの上限 `kern.sysv.shmmni` = 32。Phase 2 の `cluster::stale_pid_file_cannot_stop_another_owned_test_cluster` は PostgreSQL を SIGKILL で止めるため、後片付けをする postmaster がなく、1 回の実行ごとに PostgreSQL の 56 バイトの共有メモリが 2 つ残る。この作業での全試験の繰り返しで 24 個がたまり、並行する試験のクラスタの分が足りなくなった。この試験を単独で実行して 2 つ残ることを確認した。R1 の変更による失敗ではない。
- 対処: 残っていた 24 個が試験の作ったものであることを確認した（すべて 56 バイト、`NATTCH` 0、作成プロセスが終了済み、PostgreSQL のプロセスが 1 つも動いていない、キー（PostgreSQL がデータディレクトリの inode から作る）が Homebrew のデータディレクトリの inode より新しい、作成時刻が全試験の実行時刻に 2 つずつ対応）。この 24 個だけを `ipcrm -m` で削除した。以後の各実行の後は、その実行中に作られ同じ条件を満たすもの（各回 2 個）だけを削除した。
- 製品コード・試験コードは変更していない（R1 の範囲外）。手順は [開発・検証手順](development.md#postgresql-結合試験) に記載した。試験の修正（強制終了したクラスタの `postmaster.pid` に記録された共有メモリを試験が削除する、など）は、承認を得て別途行う候補とする。

**R2 追記（2026-12-07）**: R1 の再レビューで、上記の削除の際の持ち主の確認方法（サイズ、接続数、作成プロセスの終了、作成時刻、キーと inode の比較）では、各共有メモリが試験のものであることを十分に証明できないと判定された（R1-N01）。上記の記録は、実際に行った操作の記録として変更せずに残す。R2 では、試験が PostgreSQL を強制終了しない形に直し、削除の手順は撤回した。[R2 R1-N01](#r2-r1-n01-共有メモリの残留)

### R1 の未検証事項

- 前の節の未検証事項（Windows・Ubuntu・Docker・CI、乱数の品質、標準ライブラリ・OS・SQLx のバッファ）は変わらない。
- P3-02〜P3-06 の新しい試験の、修正前のコードでの実行（NOT RUN。各節を参照）。
- 乱数の失敗の、実バイナリでの終了コード 1（関数の単位で注入。実バイナリでは NOT RUN）。
- Phase 2 の読み取りの返却の期限（Phase 7 に引き継ぎ。現時点では `serve`・CLI から呼ばれない）。
- R1 の再レビュー（未実施）。

### R1 の残存リスク

| リスク | 内容 |
| --- | --- |
| SQLx の非公開に近い API | `return_to_pool` は `#[doc(hidden)]` の公開関数。SQLx の更新で変わり得る。コンパイルで検出し、更新時に [詳細設計](phase-3.md#接続の取得返却破棄r1-p3-01) の前提を再確認する |
| 返却中の枠の占有 | 返却の ping が応答しない間、最大 5 秒は枠が埋まる。認証・認可の 2 秒と合わせて最大約 7 秒。合計時間は保証値としない |
| Phase 2 の読み取り | SQLx の期限のない返却のまま。Phase 7 で業務 API に使う前に移す |
| 成否不明の確認の前提 | 時刻による確認は時計の一致が前提。同じロールの長いトランザクションで待ちが長くなる。応答しないセッションは DB の管理者が判断する |
| 引数の保護の限界 | OS のプロセスの引数、シェルの履歴、端末の表示は保護できない |
| 試験基盤の共有メモリ | macOS で全試験を繰り返すと、Phase 2 の試験が残す共有メモリで上限に達し得る（上記）。試験の修正は未実施 |

### R1 の Git の状態

- ブランチ `phase-3/auth`、HEAD は `daf03af4231f8ea701caf7c1580a25b207e1c55c`。
- 変更はすべて作業ツリーにある（追跡ファイルの変更 27、未追跡のファイル・ディレクトリ 17）。ステージ・コミット・push・PR 作成・マージはしていない（指示により禁止）。

### R1 の再レビューへの引き継ぎ

重点:

1. P3-01: `PooledConnection::drop` の所有権の移り方（`return_to_pool` の後の `self.conn` の破棄が何も返さないこと）、期限での Future の破棄が枠を戻すこと、未確定の接続を ping しないこと、適用範囲と残した経路（Phase 2 の読み取り）。
2. P3-02: `usage_error` の許可リストが入力を含む文脈を出さないこと、終了コード、ヘルプ・バージョン。
3. P3-03: 診断の時刻 T の取り方と、`pg_stat_activity` による終了の確認の正しさ（同じロールの可視性、自動コミット、時計の前提）。
4. P3-04: `StoredCredential::decode` で中間のコピーがないこと、`ApiKeyHash` の `Box` と消去。
5. P3-05・P3-06: `generate_with` の取得の順序とエラー、年の範囲の検証の位置（入力・保存済み・判定）。

読む順: [詳細設計](phase-3.md) の 6 節の [接続の取得・返却・破棄](phase-3.md#接続の取得返却破棄r1-p3-01) と 7 節 → [storage/pooled.rs](../src/storage/pooled.rs) → [storage/store/mod.rs](../src/storage/store/mod.rs) の `acquire`・`begin_write`・`finish_commit` → [storage/store/api_keys.rs](../src/storage/store/api_keys.rs) の `StoredCredential`・`KeyValidity::checked` → [security/mod.rs](../src/security/mod.rs) → [cli/mod.rs](../src/cli/mod.rs) の `usage_error` → [cli/api_key.rs](../src/cli/api_key.rs) の `ApiKeyCommandError` → 試験（`tests/postgres/proxy.rs` の ping の検出 → `api_keys.rs`・`auth_http.rs` の返却の試験 → `api_key_cli.rs` の成否不明・flush の試験 → `tests/cli.rs`）。

## R1 の再レビューと R2 の修正

2026-12-07 に Codex が R1 の独立再レビューを行った。

| 判定 | 項目 |
| --- | --- |
| 解決（Resolved） | P3-01、P3-02、P3-04（秘密ハッシュの消去）、P3-05（UUID 生成の乱数・時計のエラー）、flush の失敗 |
| 未解決 | P3-03（COMMIT の成否不明の手順。R1 の重大度 Medium）、P3-06（保存済み日時の検証漏れ。R1 の重大度 Low） |
| 新規 | R1-N01（High）、R1-N02（Medium）、R1-N03（Low）、R1-N04（Medium） |

ユーザーは、6 項目の修正方針、名前の追加の規則、Phase 7 への引き継ぎ事項を承認し、「Integration Engine — Phase 3 R2 修正指示」で修正を指示した。修正者は Claude Opus。作業の開始時の Git の状態は再レビューの時点と同じで、ブランチ `phase-3/auth`、HEAD `daf03af`、追跡ファイルの変更 27、未追跡 18 ファイル、ステージ済み 0 だった。各指摘は修正の前にコードで確認した。

承認された引き継ぎ事項:

- SQLx の `return_to_pool`（`#[doc(hidden)]`）を使う方式を許容する。SQLx を更新するときは、コンパイルの成功だけで互換性を判断しない。次の検証を再実行する。
  - 接続と枠の所有の移り方
  - 正常時の再利用
  - 返却の ping の停止時の枠の回復
  - キャンセル
  - Tokio の実行時の内と外での破棄
  - 停止処理
- Phase 2 の未公開の Read Repository の期限付き返却への移行は、Phase 7 まで延期する。条件は次のとおり。
  - 最初の本番利用の前に必ず移す。
  - それまでは現在の本番の経路から呼ばれない状態を保つ。
  - [詳細設計](phase-3.md#接続の取得返却破棄r1-p3-01) と [ロードマップ](roadmap.md#phase-3-の進捗) に記載した。

### R2 R1-N01 共有メモリの残留

**問題**: `cluster::stale_pid_file_cannot_stop_another_owned_test_cluster` は、postmaster を SIGKILL で終了させていた。そのため、PostgreSQL の System V 共有メモリが 1 回の実行ごとに 2 つ残った（macOS と Linux で再現）。R1 で development.md に記載した削除の手順は、持ち主を十分に証明できなかった。

**根本原因**: PostgreSQL は Unix で、起動時に 56 バイトの System V 共有メモリを作り、postmaster の終了処理で削除する。SIGKILL で止めるとこの終了処理が走らず、共有メモリが残る。試験の目的は「クラッシュした後の古い PID ファイルで、別の生存中のクラスタを止めないこと」である。クラッシュそのもの（SIGKILL）は目的に必要ではなかった。

**修正**（[tests/postgres/cluster.rs](../tests/postgres/cluster.rs)）:

- 対象の試験は、所有する PostgreSQL を `Postmaster::shutdown`（試験基盤の正常停止、Unix は SIGINT による fast shutdown）で止める。成功を確かめ、PostgreSQL が PID ファイルと共有メモリを自分で削除したことを確かめる。
- その後、停止前に読んだ PID ファイルを元に、先頭の PID を生存中の別のクラスタ（witness、同じ試験が所有）に書き換えた古い PID ファイルを、試験専用のデータディレクトリの中に再構成する。
- 明示的な停止（`try_stop` が「owned PostgreSQL already exited」を返す）と `Drop` の経路のどちらでも、witness が動き続けていることを確かめる。所有権の確認、合格条件、Windows の Job Object の検査は変えていない。
- 試験基盤に、所有する postmaster の共有メモリの検査を加えた。
  - `Cluster` の `shared_memory`、`SharedMemory::recorded`・`SharedMemory::exists`、`Cluster::shared_memory_removed`、`finish_process` から呼ぶ。
  - 準備完了の時点で、PID ファイルの 7 行目の共有メモリのキーと ID を控える。PostgreSQL はここに `%9lu %9lu` の形式で記録する。
  - postmaster を回収した後、その共有メモリが残っていないことを確かめる。
  - 残っていれば、キーと ID を示して停止をエラーにする（試験は失敗する）。自動では削除しない。
- 対象の試験と `normal_stop_reaps_cluster_before_removing_files` は、停止前に共有メモリが存在し、停止後に存在しないことも直接確かめる。
- development.md の削除の手順を撤回し、上記の方針に置き換えた。

**既存のプロセスの所有権の検査を保てる根拠**:

- 停止の対象は、従来どおり試験基盤が所有する子プロセス（`Child`）だけである。PID ファイルの PID は使わない。正常停止の要求は、所有する子プロセスの PID に送る。その子プロセスがまだ回収されていない（`try_wait` で確認済み）ため、PID が再利用されることはない。
- 再構成した古い PID ファイルは、試験が作った一時ディレクトリの中にだけ書く。その PID は、同じ試験が起動して所有する witness のものだけである。
- 修正前と同じく、`try_stop` と `Drop` は PID ファイルを読まずに「所有する postmaster はすでに終了」と報告する。witness は動き続ける。Windows の経路（Job Object への割り当てと終了の確認）は変えていない。

**共有メモリを観測する方法の安全性と持ち主の根拠**:

- 観測する共有メモリは、試験基盤が起動して所有する postmaster が、自分の PID ファイルに記録したキーと ID のものだけである。PID ファイルは、従来の準備完了の確認で持ち主を確かめている。子プロセスの PID、データディレクトリ、起動時刻、ポート、ソケットのロックファイルとの一致である。
- 観測は `shmget(key, 0, 0)` で行う。作成フラグなしでキーを照会するだけで、作成・接続・変更・削除はしない。
  - 照会の結果が控えた ID なら、共有メモリは残っている。
  - `ENOENT`、別の ID、`EACCES`（別の持ち主）なら、試験の共有メモリは残っていない。
- 自動の削除、システム全体の削除、OS の上限の変更は行わない。サイズ、時刻、PID、接続数だけから持ち主を判断しない。
- 全体の実行の前後には、`ipcs -m` の個数、`postgres` のプロセス数、一時ディレクトリの数も読み取り専用で数えた。これは補助の観測で、持ち主の根拠にはしない。

**検証**:

| 検証 | 環境 | 結果 |
| --- | --- | --- |
| `cluster::` の 4 件 | macOS | PASS。実行前後とも共有メモリ 0 個 |
| 対象の試験の単独実行を連続 10 回 | macOS | PASS。共有メモリ 0 個のまま、PostgreSQL のプロセスなし |
| 明示停止と `Drop` の経路、witness の生存、witness の共有メモリの存続と停止後の削除 | macOS | PASS（対象の試験の中で検査） |
| 既定の並列度の全 feature 試験を連続 3 回 | macOS | PASS（各 223 件）。各回の後も共有メモリ・プロセス・一時ディレクトリは 0 |
| PostgreSQL の振る舞い | Linux（Docker 29.10.1、ローカルの `postgres:18.7` イメージ、`--ipc private --network none --rm`、専用の IPC 名前空間） | fast shutdown の後に共有メモリは残らない。postmaster の SIGKILL の後は 56 バイトの共有メモリが残る。キーと ID は PID ファイルの 7 行目と一致した。コンテナと名前空間は実行後に破棄された |
| Rust の試験 | Linux | NOT RUN。イメージに Rust のツールチェーンがなく、取得には承認が要るため |
| Windows | — | NOT RUN |

修正前の結果は R1 の記録にある（この試験の単独実行で 2 つ残った）。R2 では修正前の試験を再実行していない。再実行すると、持ち主を証明して削除する手順がないまま共有メモリが残るためである。R2 の開始時点で、この Mac の共有メモリは 0 個だった。

**残存リスク**:

- 起動の失敗などで `reap_or_kill` が postmaster を強制終了する経路では、共有メモリが残り得る。試験基盤はキーと ID を示して試験を失敗させる。自動では削除しない。
- Windows・Linux の Rust の試験は未実施。

### R2 R1-N02 Tokio の外での接続の破棄

**問題**: 実行途中の認証・認可の Future を、Tokio の実行時のコンテキストの外で破棄すると panic した。

**根本原因**（SQLx 0.9.1 で確認）:

- `PooledConnection` の `Drop` は、未確定の接続に `close_on_drop` を立てていた。
- `PoolConnection::drop` は、このフラグがあると `crate::rt::spawn(self.take_and_close())` を呼ぶ（sqlx-core の `pool/connection.rs` 202 行）。
- `rt::spawn` は `tokio::runtime::Handle::try_current()` に失敗すると `missing_rt` で panic する（「this functionality requires a Tokio context」）。
- 確定した接続の経路は、R1 の時点ですでに実行時がなければ返却の Future を破棄していた。

**修正**（[storage/pooled.rs](../src/storage/pooled.rs) の `PooledConnection::drop`）:

- 先に `Handle::try_current()` を確かめる。
- 実行時がなければ、確定・未確定を問わず、`self.conn.return_to_pool()` が返す Future をポーリングせずに破棄する。
- 実行時があれば、従来どおりにする（未確定は `close_on_drop`、確定は `RETURN_TIMEOUT` 付きの返却）。

**Tokio の外でも安全に接続と枠を回収できる根拠**（SQLx 0.9.1 の実装の確認による）:

1. `PoolConnection::return_to_pool` は、Future を作る時点で `self.live.take()` により接続を取り出し、`float` で `Floating { inner: Live { raw, .. }, guard: DecrementSizeGuard }` にして、async ブロックに移す。この動きは、実行されない Future でも接続が失われないように設けられている（コード中で sqlx#1396 を参照）。
2. ポーリングされていない async ブロックを破棄すると、捕捉した `Floating` が破棄される。
   - `raw`（`PgConnection`）の破棄は、ソケットを閉じるだけである。sqlx-postgres 0.9.1 で実行時を要する `Drop` は `PgListener` だけで、`PgConnection` にはない。
   - `DecrementSizeGuard` の `Drop` は、プールのサイズを減らし、セマフォの許可を返す。どちらも同期的で、実行時を要しない。
3. その後の `PoolConnection::drop` は、接続がなく `close_on_drop` も立っていない。IE のプールは `min_connections` を設定しない（0）ため、タスクを起動しない。
4. 接続はプールのアイドルの列に入らないため、再利用されない。破棄された Future が持っていた `Transaction` の `Drop` は、ROLLBACK を書き込みバッファに積むだけ（同期的）で、送られずに捨てられる。サーバーのバックエンドは、ソケットの切断を検出した時点で終わる。
5. panic の捕捉で問題を隠していない（試験は破棄の panic の有無を検査するだけ）。

**回帰試験**: `api_keys::work_dropped_outside_a_runtime_frees_its_slot`。

- 1 接続のプールと行レベルセキュリティのゲートを使い、`authenticate`（未確定）、`authorize_read`（未確定）、`list_api_keys`（確定）を実行の途中で止める。止まったことは `pg_stat_activity` の advisory lock の待機で同期して確かめる。
- 実行時のコンテキストの外で Future を破棄し、次を確かめる。
  - panic しないこと。
  - プールのサイズとアイドル数がその場で 0 になること（再利用されない）。
  - ゲートを開けると放棄されたバックエンドが終わること。
  - 別の実行時での後続の認証が、別のバックエンドで成功すること。

**修正前後の結果**:

- 修正前の `Drop` で実行すると FAIL した。sqlx-core の `connection.rs:202` で「this functionality requires a Tokio context」の panic が起きた（`authenticate` の場合）。
- 修正後は PASS した。既存の正常返却・返却の ping の停止・実行時の終了・キャンセル・切断・停止処理の 9 件と合わせて、10 件すべて PASS した。

**残存リスク**:

- `min_connections` を 1 以上にすると、SQLx の `Drop` が実行時なしでタスクを起動しようとする。コードと詳細設計に前提として記載した。
- SQLx の更新時は、承認された検証を再実行する。

### R2 P3-03 COMMIT の成否不明の診断と運用手順

**再レビューの指摘**: R1 の手順と CLI の診断は、`pg_stat_activity` の照会が 0 行になったことを、元のトランザクションが終わった証明としていた。しかし次の場合は、COMMIT が続いていても 0 行になる。

- 活動の追跡（`track_activities`）が無効な場合。
- 参照する権限が足りない場合。
- IE と DB の時計がずれている場合。

**修正**（A 案。xid による新しい事後確認は実装しない）:

- [cli/api_key.rs](../src/cli/api_key.rs) の `CreateOutcomeUnknown`・`OutcomeUnknown` の文から、誤った確定の条件を除いた。
  - `create`: IE には COMMIT の終わりが分からない。`list` に ID がなくても未保存とは言えない。ID を控え、`list` で見つかったら失効させ、必要なら新しいキーを発行する。
  - 他の操作: 今の状態は成否を示さない。目的の状態でなければ、他の変更を考慮して再実行する。再実行は同じキーの変更を待つ。
  - 時刻 T は「IE の時計による成否不明の時刻」として、調査の補助情報に残した。
- 詳細設計と README の手順を書き直した。次の 3 つを区別し、根拠にならないものを列挙した。
  - 元の COMMIT が反映されたか。
  - 元の処理が終わったか。
  - 今の状態が目的の状態か。
- COMMIT の 3 分類、`StoreError`、Phase 2 の COMMIT 判定のインターフェースは変えていない。自動の再試行・セッションの自動終了はない。xid による事後確認は後続の改善候補として記録した。

**回帰試験**:

- 単体 `unknown_outcomes_keep_the_outcome_unknown`: 必要な案内を含み、誤った確定の条件（「Once no session」「started at or before」）と「no change was applied」を含まないこと。
- 実 PostgreSQL `an_unknown_create_stays_unknown_whatever_can_be_seen`（R1 の `an_unknown_create_is_checked_after_its_transaction_has_ended` を置き換えた）。
  - COMMIT の確定前に CLI の接続を切る。CLI は終了コード 1、空の stdout、成否不明の診断を出す。
  - その後、活動の追跡の有効・無効のそれぞれで、COMMIT がゲートで待っている間（`pg_locks` で確認。活動の追跡に依存しない）に次を確かめる。
    - `list` に ID がないこと。
    - `revoke ID` が終了コード 1（キーが存在しない）を返すこと。
    - `pg_stat_activity` の照会が 0 行になること。追跡の無効、別のロール（活動情報の権限なし）からの照会、1 時間遅れた T の各場合。
    - 追跡が有効で、IE のロールが正しい T で照会すると、そのセッションが見えること（対照）。
  - 確かめた後も COMMIT がまだ待っていることを確かめる。ゲートを開けるとキーが `active` で現れ、`revoke` で `revoked` になる。
- 実 PostgreSQL `a_rerun_waits_for_an_unknown_change_to_the_same_key`。
  - `grant` の成否不明の後、`permissions` にはまだ現れない。
  - 同じ `grant` の再実行は、元のバックエンドに `FOR UPDATE` で待たされる（`pg_blocking_pids` で確認）。その間は終了しない。
  - ゲートを開けると、再実行は成功し、権限がある。
- 既存の `create_never_prints_a_key_whose_commit_is_not_confirmed`（COMMIT の後の応答の喪失）を維持した。

**修正前後の結果**: R1 の試験は、0 行を終了の証明とする手順を正しいものとして検査していた。R2 の試験は、その条件が成り立たない場合を示す。修正後は PASS。

**残存リスク**:

- 発行された可能性のあるキーは、無権限で原本も出力されていない。ただし、見つけて失効させるまで有効なキーとして残り得る。
- IE は成否を確定できない。利用者は ID を控え続ける必要がある。

### R2 R1-N03 argv[0] の秘密の再出力

**問題と根本原因**: clap は `bin_name` が未設定だと、`argv[0]` のファイル名を Usage とヘルプのプログラム名に使う。`argv[0]` は起動する側が任意に決められ、秘密を含み得る。修正前に `argv[0]` を印の文字列にして実行すると、`--help`、`api-key --help`、引数なしのヘルプに現れた。

**修正**: [cli/mod.rs](../src/cli/mod.rs) の `Cli` に `#[command(bin_name = "ie")]` を加えた。バージョンは以前から `name`（`ie`）を使っている。ヘルプ・バージョン・終了コードは変わらない。

**回帰試験**: `tests/cli.rs` の `the_program_name_never_comes_from_argv0`（Unix、`CommandExt::arg0`）。`argv[0]` にダミーのキーとハッシュを置き、次の 8 経路でダミーが出力されず、`ie` の名前と終了コード（2 または 0）が保たれることを確かめた。

- 不正な ID
- 必須引数の欠落
- 未知のオプション
- 引数なし
- `--help`
- `api-key --help`
- `api-key create --help`
- `--version`

**修正前後の結果**: 修正前のコードでは FAIL した（`api-key create` の Usage が `ie` で始まらない）。修正後は PASS した。

**OS の制約**: Windows では、標準ライブラリに `argv[0]` をプログラムのパスと別に指定する手段がない（`CommandExt::arg0` は Unix だけ）。Windows での実行は NOT RUN。`bin_name` を固定すると、clap は `argv[0]` を名前に使わない（clap の実装）。

### R2 R1-N04 名前の欄に貼り間違えた秘密

**修正**（承認された追加仕様）:

- [security/mod.rs](../src/security/mod.rs) に `is_secret_shaped` を加えた。名前の全体が次のいずれかに一致するかを判定する。復号したバイトは消去する。
  - 正規の 83 文字の API キー（`PresentedApiKey::parse` を再利用）
  - 64 文字の 16 進数（大小文字を問わない）
  - 32 バイトの正規の Base64。標準・URL-safe の alphabet、padding あり（44 文字）・なし（43 文字）。既存の `base64` クレートで復号と再符号化を行う。
- `ApiKeyName::new` がこれを呼び、一致すれば `DomainError::ApiKeyNameSecret` で拒否する。
- 再構築（`list`）も `ApiKeyName::new` を通るため、同じ規則が適用される。
- 依存関係・Migration は変えていない。
- 形式の知識は `security` にあるため、Domain から `security` の純粋な判定関数を呼ぶ形にした。

**回帰試験**:

- 単体 `security::tests::secret_shapes_are_recognised_as_a_whole`。拒否 10 例と受理 13 例（境界）を確かめる。
- 単体 `domain::tests::api_key_names_follow_the_approved_rules`。拒否と、それに近い名前の受理を確かめる。
- 実バイナリ `secret_shaped_names_are_refused_before_any_database_access`。7 形式で、終了コード 2、待ち受けた DB に接続しないこと、stdout が空、stderr・TRACE ログに値がないことを確かめる。
- 実 PostgreSQL `api_key_cli::secret_shaped_names_are_never_stored`。4 形式で、終了コード 2、DB の件数が変わらないこと、通常の名前で発行できることを確かめる。
- 実 PostgreSQL `api_keys::invalid_stored_keys_are_reported_without_their_values`。保存済みの名前を 16 進数のハッシュにすると、保存データの不整合になり、値を含まないことを確かめる。

**修正前後の結果**: 新しい試験は修正と同時に作成した。修正前のコードでの実行は NOT RUN（修正前は判定がないため、拒否の検査は成り立たない）。修正後は PASS。

**残存リスク**:

- 名前の一部に含まれた秘密や、他の形式の秘密は検出しない。
- 正当な名前でも、これらの形式に一致すれば拒否される（承認済み）。

### R2 P3-06 保存済み日時の検証の統一

**再レビューの指摘**:

- 認証、Read 認可、Refresh 認可、管理操作のキー行のロックは、`created_at` を読んでいなかった。
- `revoke` は、時計から得た失効時刻を検証せずに書き込んでいた。

**修正**:

- [domain/api_key.rs](../src/domain/api_key.rs) に `check_times` を加えた。3 つの時刻を検証し、`ApiKeyMetadata::restore` もこれを使う。
  - UTC で 0000〜9999 年
  - マイクロ秒精度
  - 閏秒でないこと
  - `expires_at > created_at`
- [storage/store/api_keys.rs](../src/storage/store/api_keys.rs) の `KeyValidity` に `created_at` を加え、`checked` で `check_times` を使う。認証・認可・`lock_key` の SQL に `created_at` を加えた。
- `revoke_api_key_with_clock(id, clock)` を加えた。`revoke_api_key(id)` はこれに `time::now` を渡す。キー行のロックの後に時計を読み、`check_times` に違反すれば何も書き込まずに `StoreError::InvalidInput` を返す。時計を注入するために、公開のメソッドを 1 つ加えた。既存の `revoke_api_key` の形と意味は変えていない。
- Phase 2 の日時、Migration、`StoreError` は変えていない。

**回帰試験**:

- `api_keys::stored_times_rfc3339_cannot_show_are_invalid_data` を、各時刻を単独で範囲外にした 5 例に広げた。2 BC の期限は DB の CHECK で保存できない。それぞれで、`list`・`authenticate`・`authorize_read`・`authorize_refresh`・`revoke`・`grant`・`ungrant` が保存データの不整合になることを確かめる。
- `api_keys::a_revocation_time_from_a_wrong_clock_is_never_written`。次の 4 つの異常な時刻を注入し、DB の `revoked_at` が NULL のまま、キーが使えることを確かめる。その後、正常な時刻で失効できることを確かめる。
  - 10000 年
  - 紀元前
  - 閏秒
  - マイクロ秒未満
- `auth_http::database_failures_are_503_and_invalid_data_is_500` で、5 例 × 3 経路（Read、Refresh、認証だけ）がすべて 500 で、日時とキーを含まないことを確かめる。Handler の実行数の期待値は、追加した 5 回の正常な要求の分だけ増やした（4 から 4 + 5）。
- `api_key_cli::stored_times_out_of_range_fail_the_commands_safely`。5 例で、`list`・`revoke`・`grant`・`ungrant` が終了コード 1、空の stdout、秘密なしであること、`permissions`（日時を読まない）が使えることを確かめる。
- 既存の年の境界、RFC 3339 の再解析、精度の試験は維持した。
- 試験用プロキシで止める文の接頭辞を、`SELECT k.expires_at` から `SELECT k.created_at` に直した。認可の SQL の変更に合わせたもので、検査の内容は変えていない。

**修正前後の結果**:

- 変異試験を行った。製品コードの `KeyValidity::checked` から作成時刻の検査を一時的に外すと（修正前の挙動）、拡張した試験は FAIL した（`created_at` が 10000 年でも認証が成功）。確認後にコードを戻し、`cmp` で一致を確かめた。
- 修正後は PASS した。

**残存リスク**: DB に範囲の CHECK はない。読み取り時に保存データの不整合として扱う。

### R1 で解決済みの項目の回帰

P3-04（`invalid_stored_keys_are_reported_without_their_values`、`logs_at_trace_never_contain_the_key_or_its_hash`）、P3-05（`a_failing_random_source_is_an_error_without_fallback` ほか）、flush の失敗（`a_failed_flush_is_reported_after_the_change` ほか）の試験は、R2 の全試験の実行でいずれも PASS した。これらの設計は変えていない。

### R2 の変更ファイル

| ファイル | 変更 | 指摘 |
| --- | --- | --- |
| `tests/postgres/cluster.rs` | 正常停止と PID ファイルの再構成、共有メモリの検査 | R1-N01 |
| [storage/pooled.rs](../src/storage/pooled.rs) | Tokio の外での破棄 | R1-N02 |
| [cli/api_key.rs](../src/cli/api_key.rs)・`cli/api_key/tests.rs` | 成否不明の診断 | P3-03 |
| [cli/mod.rs](../src/cli/mod.rs) | `bin_name = "ie"` | R1-N03 |
| [security/mod.rs](../src/security/mod.rs)・`security/tests.rs`、[domain/api_key.rs](../src/domain/api_key.rs)、[domain/error.rs](../src/domain/error.rs)、`domain/tests.rs` | `is_secret_shaped`、`ApiKeyNameSecret`、`check_times` | R1-N04・P3-06 |
| [storage/store/api_keys.rs](../src/storage/store/api_keys.rs) | `created_at` の検証、`revoke_api_key_with_clock` | P3-06 |
| `tests/postgres/support.rs` | `app_pool` | R1-N02 |
| `tests/postgres/api_keys.rs`・`auth_http.rs`・`api_key_cli.rs`、`tests/cli.rs` | 回帰試験 | 各指摘 |
| 文書 | [詳細設計](phase-3.md)、本記録、[開発・検証手順](development.md)、[ロードマップ](roadmap.md)、[文書一覧](README.md)、[ルート README](../README.md) | — |

依存関係、`Cargo.toml`・`Cargo.lock`、Migration、本番の Router、PostgreSQL の設定、環境変数、OS の設定は変更していない。

### R2 の検証結果

環境: macOS 26.6.2（arm64）、Rust 1.100.1、PostgreSQL 18.7（Homebrew）。Linux の確認には Docker 29.10.1 とローカルの `postgres:18.7` イメージを使った。対象は作業ツリー（ベース `daf03af` + 未コミットの変更）。

| 検証 | コマンド | 結果 |
| --- | --- | --- |
| ビルド | `cargo build --locked --bin ie` | PASS |
| 書式 | `cargo fmt --all --check` | PASS（初回は R2 で追加したコードの書式差分で FAIL、`cargo fmt --all` の後に PASS） |
| 静的検査 | `cargo clippy --locked --all-targets -- -D warnings` | PASS |
| 静的検査（全 feature） | `cargo clippy --locked --all-targets --all-features -- -D warnings` | PASS |
| 通常試験 | `cargo test --locked` | PASS（96 件: 単体 85、CLI 11） |
| 全 feature 試験 | `cargo test --locked --all-features` を既定の並列度で連続 3 回 | PASS（各 223 件: 単体 85、CLI 11、実 PostgreSQL 124、子プロセスでの再実行 3） |
| リソース | 実行前後の `ipcs -m`、`postgres` のプロセス、一時ディレクトリ（`ie-test-pg-*`・`ie-*`） | 実行前・各回の後とも 0 |
| 空白 | `git diff --check`、未追跡 18 ファイルの行末の空白・CR・末尾の改行 | PASS |
| Windows 実機・Ubuntu ネイティブ・Docker の PostgreSQL での Rust の試験・GitHub Actions | — | NOT RUN |

### R2 の未検証事項

- Linux・Windows での Rust の試験（R1-N01 の Linux は PostgreSQL の振る舞いだけを確認）。
- R1-N03 の Windows（`argv[0]` を別に指定する手段が標準ライブラリにない）。
- R1-N04 の新しい試験の、修正前のコードでの実行（NOT RUN）。
- R2 の再レビュー（未実施）。

### R2 の残存リスク

| リスク | 内容 |
| --- | --- |
| 成否不明のキー | 発行された可能性のあるキーは、無権限で原本も出力されていない。ただし、見つけて失効させるまで有効なキーとして残り得る。IE は成否を確定できない |
| `min_connections` の前提 | Tokio の外での破棄は、IE のプールの `min_connections` が 0 であることに依存する |
| SQLx の更新 | `return_to_pool` の前提は、承認された検証の再実行で確かめる |
| 名前の判定の範囲 | 全体の一致だけを判定する。名前の一部にある秘密や、他の形式の秘密は検出しない |
| 試験基盤の強制終了の経路 | 起動の失敗時の `reap_or_kill` は共有メモリを残し得る。試験はキーと ID を示して失敗し、自動では削除しない |
| Phase 2 の読み取り | Phase 7 で、最初の本番利用の前に移す（承認済み） |

### R2 の Git の状態

- ブランチ `phase-3/auth`、HEAD は `daf03af4231f8ea701caf7c1580a25b207e1c55c`。
- 変更はすべて作業ツリーにある（追跡ファイルの変更 28、未追跡 18 ファイル、ステージ済み 0）。ステージ・コミット・push・PR 作成・マージはしていない（指示により禁止）。

### R2 の再レビューへの引き継ぎ

重点:

1. R1-N01: `SharedMemory::recorded`・`exists` と `finish_process` の検査、対象の試験の正常停止と再構成が試験の目的を保つこと、所有権の検査が変わっていないこと。
2. R1-N02: `PooledConnection::drop` の Tokio の外の経路が、接続と枠を確実に手放すこと（SQLx 0.9.1 の `return_to_pool`、`Floating`、`DecrementSizeGuard`、`PoolConnection::drop` の条件）。
3. P3-03: 診断と文書に、誤った確定の条件が残っていないこと。再実行が元の操作を待つという記述の根拠。
4. R1-N04: `is_secret_shaped` の受理・拒否の境界。
5. P3-06: `check_times` の適用箇所と、`revoke_api_key_with_clock` の検証の位置。

読む順:

1. [詳細設計](phase-3.md) の 4 節・6 節・7 節
2. [storage/pooled.rs](../src/storage/pooled.rs)
3. [storage/store/api_keys.rs](../src/storage/store/api_keys.rs) の `KeyValidity`・`revoke_api_key_with_clock`
4. [domain/api_key.rs](../src/domain/api_key.rs) の `check_times`・`ApiKeyName::new`
5. [security/mod.rs](../src/security/mod.rs) の `is_secret_shaped`
6. [cli/api_key.rs](../src/cli/api_key.rs) の成否不明の文、[cli/mod.rs](../src/cli/mod.rs)
7. `tests/postgres/cluster.rs`
8. 試験（`api_keys.rs` の `work_dropped_outside_a_runtime_frees_its_slot`・`stored_times_…`・`a_revocation_time_…` → `api_key_cli.rs` の成否不明・名前・日時の試験 → `auth_http.rs` → `tests/cli.rs`）

## R2 の再レビューと R3 の修正

2026-12-07 に Codex が R2 の独立再レビューを行った。

| 判定 | 項目 |
| --- | --- |
| 解決（Resolved） | P3-03（COMMIT の成否不明の A案）、R1-N03（`argv[0]` の再出力）、P3-04（秘密ハッシュの消去）、P3-05（UUID の乱数・時計のエラー）、flush の失敗 |
| 残存（いずれも Medium） | R2-N01（共有メモリの解放の確認）、R2-N02（外部プールの利用条件）、R2-N03（拒否した名前の秘密のコピー）、R2-N04（`permissions` の日時の検証） |
| 設計判断 | Domain から Security の判定を使う構造、時計の注入の公開範囲 |

ユーザーは、残存指摘 4 件の対応、2 件の設計判断、Windows の追加検証方針を承認し、「Integration Engine — Phase 3 R3 修正指示」で修正を指示した。承認の内容は次のとおり。

- R2-N02 は A案: IE が受け入れるプールを `min_connections = 0` に限り、任意の設定への対応は対象外とする。
- 設計判断 1: `ApiKeyName` が Security の副作用のない秘密形状の判定を使う現行の構造を採用する。正規のキー形式の検証を重複実装しない。
- 設計判断 2: `revoke_api_key_with_clock` の公開範囲を縮小する。本番の公開インターフェースは `revoke_api_key` とし、時計の注入は内部の実装と検証に限る。Clock trait や汎用の DI 基盤は設けない。
- Windows の追加検証: 共通の stale PID 試験の強制終了の経路が R2 でなくなったため、Windows の実機で Job Object による回収、強制終了後の子プロセスの回収、stale PID による誤停止のないこと、明示停止・Drop の両経路を確かめる。既存の Windows 専用の試験で足りなければ専用の回帰試験で補う。
- 承認済みの残存リスクと引き継ぎ（SQLx 0.9.1 の内部の返却処理への限定的な依存、SQLx 更新時の再試験、Phase 2 の Read Repository の Phase 7 での移行、xid の事後確認、管理 CLI の長時間のロック待ち、名前に埋め込まれた秘密の検出の対象外）は維持する。

修正者は Claude Opus。作業の開始時の Git の状態は再レビューの時点と同じで、ブランチ `phase-3/auth`、HEAD `daf03af`、追跡ファイルの変更 28、未追跡 18 ファイル、ステージ済み 0 だった。各指摘は修正の前にコードで確認した。

### R3 R2-N01 共有メモリの解放の確認

**根本原因**: R2 の `SharedMemory::exists` は、控えた key で `shmget(key, 0, 0)` を呼び、ENOENT と EACCES を「ない」と扱っていた。EACCES は、その key のセグメントに呼び出し元がアクセスできないことを示すだけで、セグメントがないことを示さない。さらに key は同じデータディレクトリの再起動で再利用されるため、key による照会では古いセグメントと新しいセグメントを区別できない。

**修正**（`tests/postgres/cluster.rs`）:

| 関数・型 | 内容 |
| --- | --- |
| `SharedMemory::state` | 控えた ID に `shmctl(IPC_STAT)` を呼ぶ。記述をコピーするだけで、作成・接続・変更・削除をしない |
| `SharedMemory::classify` | 答えを判定する。EINVAL と EIDRM は `Segment::Removed`。成功して key が控えた key と同じなら `Segment::Present`。成功して key が異なる場合、EACCES、その他のエラーは、key と ID を示すエラー（試験の失敗）にする |
| `segment_key` | `ipc_perm` の key を読む。libc のフィールド名が C ライブラリごとに違う（macOS は `_key`、Linux は `__key`）。他の Unix では `compile_error!` で止める |
| `Cluster::shared_memory_removed` | 回収の後に `state()` を呼ぶ。`Present` は「left its shared memory segment」の失敗、観測のエラーもそのまま失敗として返す |

- セグメントは存続中に ID を変えない。そのため、ID にセグメントがないこと（EINVAL）は、控えたセグメントがないことを意味する。Linux の `shmctl(2)` は EINVAL を「有効な識別子でない」、EIDRM を「削除された識別子」とし、macOS の `shmctl(2)` は EINVAL を「有効な共有メモリの識別子でない」とする。macOS は EIDRM を返さない。
- 成功して key が異なる場合を解放と数えないのは、Linux では接続が残ったまま削除されたセグメントの key が IPC_PRIVATE（0）になり、セグメント自体はまだ残っているためである。
- 控えるのは R2 と同じく、`wait_until_ready` で PID ファイルの持ち主を確かめた後に限る。起動時の所有権の確認は変えていない。削除（`IPC_RMID`）の機能は加えていない。
- `IPC_STAT` が書き込む `shmid_ds` の大きさは、macOS 26（arm64）で SDK の `<sys/shm.h>` と libc 0.2.191 を比べた。どちらも 76 バイトで、`shm_perm._key` のオフセット（20）と他のフィールドのオフセットも一致した（libc に「64-bit wrong align」の FIXME の注記があるため確認した）。Linux の libc の構造体は libc の試験で glibc のヘッダーと照合されている。

**OS の答えの実測**（Linux、Docker の専用 IPC 名前空間。`docker run --rm --ipc private --network none postgres:18.7`。perl の `shmctl` で `IPC_STAT` だけを呼んだ。コンテナの終了とともに名前空間ごと消え、ホストの IPC には触れない）:

| 状態 | 呼び出し元 | 答え |
| --- | --- | --- |
| 稼働中（記録 key 10987、ID 4） | 所有者（postgres） | 成功、key 10987 |
| 稼働中 | 別のユーザー（nobody） | EACCES（13）。セグメントは存在する |
| 正常停止（SIGINT）の後 | 所有者・nobody | EINVAL（22） |
| 再起動（key 10987、ID 5）して SIGKILL の後 | 所有者 | 成功、key 10987。セグメントは残る |

EACCES は存在するセグメントでも返ること、同じ key が別の ID で再利用されることを確かめた。macOS では、試験が稼働中の `Present` と正常停止後の `Removed`（EINVAL）を観測する。macOS の EACCES は、別のユーザーのセグメントを安全に作れないため実測せず、分類の単体試験で確かめた。

**回帰試験**:
- `cluster::only_a_missing_shared_memory_id_counts_as_removed`（新規）: 同じ key の成功は `Present`、EINVAL・EIDRM は `Removed`、key 0・別の key・EACCES・EPERM・EFAULT・EOVERFLOW・ENOMEM・OS のコードのないエラーは、key と ID を含むエラー。
- `cluster::stale_pid_file_cannot_stop_another_owned_test_cluster`・`normal_stop_reaps_cluster_before_removing_files`: 起動中の `Present`、正常停止後の `Removed`、stale PID の明示停止・Drop の両経路、witness の生存（`Present`）と停止後の `Removed`。

**修正前後**: 分類に EACCES を `Removed` として加える変異で、新しい単体試験は FAIL した（`tests/postgres/cluster.rs` の EACCES の行で panic）。復元して `cmp` で一致を確かめた後は PASS。修正後、`cluster::` の 5 試験を 10 回連続で実行し、すべて PASS、各回の後の共有メモリ・プロセス・一時ディレクトリは 0 だった。

### R3 R2-N02 外部プールの利用条件

**根本原因**: R2 の Tokio の外での破棄は、プールの `min_connections` が 0 であることを前提とする。SQLx 0.9.1 の `PoolConnection::drop` は、`live.is_some() || min_connections > 0` のとき `rt::spawn` を呼び（`sqlx-core/src/pool/connection.rs` の 207〜209 行）、実行時の外では panic する。ところが `PostgresStore::new(PgPool)`、`storage::check(&PgPool)`、`migration::check_history(&PgPool, …)` は任意のプールを受け付けていた。IE 自身のプールが SQLx の既定値の 0 だっただけで、条件はコードで保証されていなかった。

**修正**:

| ファイル・関数 | 内容 |
| --- | --- |
| [storage/pooled.rs](../src/storage/pooled.rs) の `check_pool` | `pool.options().get_min_connections() != 0` なら `StorageError::PoolMinConnections` |
| 同 `PooledConnection::acquire` | 接続を取る前に `check_pool` を呼ぶ。戻り値の型を `sqlx::Error` から `StorageError` に変えた（`pub(super)`、内部） |
| [storage/store/mod.rs](../src/storage/store/mod.rs) の `PostgresStore::new` | `Result<Self, StorageError>` を返し、`check_pool` で拒否する |
| [storage/mod.rs](../src/storage/mod.rs) | `StorageError::PoolMinConnections` を追加。`connect` で `min_connections(0)` を明示。`check` は `acquire` のエラーをそのまま返す |
| [storage/migration.rs](../src/storage/migration.rs) の `read_history_read_only` | `StorageError` を返す。`check_history` は `HistoryCheckError::Database(StorageError::PoolMinConnections)` を返す |
| [main.rs](../src/main.rs) の `run_api_key` | `PostgresStore::new` の拒否を文脈付きのエラー（終了コード 1）にする |

- SQLx 0.9.1 のプールの設定は生成時に `PoolInner` に固定され、変更する API がない（`set_connect_options` は接続先の設定だけを変える）。複製したプールも同じ `PoolInner` を共有する。そのため、受け取った時点の 1 回の確認が以後も成り立つ。`PooledConnection` を作る唯一の関数が同じ確認をするため、プールを受け取るどの公開の入口からも、条件を満たさないプールの接続は作られない。
- `api::serve` は戻り値を変えていない。条件を満たさないプールでも起動するが、`/ready` は `storage::check` の失敗として 503 を返す。製品の `serve` は IE 自身のプールだけを使う。

**公開インターフェースへの影響**: `PostgresStore::new` の戻り値（`Self` → `Result<Self, StorageError>`）と、公開の `StorageError` への `PoolMinConnections` の追加。製品コードの呼び出し箇所は `main.rs` の 1 か所で、他は試験（`src/cli/api_key/tests.rs`、`src/api/auth/tests.rs`、`tests/postgres/` の `support.rs`・`api_keys.rs`・`api_key_cli.rs`・`auth_http.rs`・`concurrency.rs`・`repository.rs`・`migration.rs`）の `unwrap()` である。`storage::check` と `check_history` の引数は変えていない。

**回帰試験**: `pools_that_keep_connections_open_are_refused`（新規、`tests/postgres.rs`）。
- IE 自身のプールは `min_connections` が 0 で、`min_connections(0)` を明示したプールとともに `PostgresStore::new`・一覧・`check`・`check_history` が成功する。
- `min_connections` が 1・2 のプールは、`PostgresStore::new`・`check`・`check_history` が panic せずに型付きエラーを返す。`serve` の `/ready` は 503、`/health` は 200、停止処理でプールが閉じる。

既存の `work_dropped_outside_a_runtime_frees_its_slot`（Tokio の外での破棄）、`a_stalled_return_of_a_check_frees_its_slot_by_its_deadline`・`a_stalled_return_of_other_pooled_work_frees_its_slot_by_its_deadline`（返却の ping の停止と通常時の再利用）、`a_return_dropped_with_its_runtime_frees_its_slot`、`auth_http::shutdown_during_a_stalled_return_finishes_within_its_deadline`、`shutdown::` の試験、CLI・サーバーの試験はすべて PASS した。

**修正前後**:
- `check_pool` を無効にする変異: 新しい試験は FAIL した。
- さらに `connect` を `min_connections(1)` にする変異: `work_dropped_outside_a_runtime_frees_its_slot` が SQLx の `connection.rs:208` の「this functionality requires a Tokio context」で panic した。根本原因を実測で確かめた。
- 復元して `cmp` で一致を確かめた後は PASS。

### R3 R2-N03 拒否した名前の秘密のコピー

**根本原因**: 名前を検証する前に、IE が所有する `String` を作っていた。
- CLI の `parse_name` は `name.to_owned()` してから `ApiKeyName::new(String)` を呼んでいた。
- 保存行の再構築（`list`）は `FromRow` の `KeyRow { name: String }` で名前をコピーしてから検証していた。後の列（時刻）の復号に失敗した場合も、コピーは通常の `Drop` で解放されていた。
- 加えて、形状の判定（`is_canonical_secret`・`is_canonical_base64_of_32_bytes`）の一時バッファは、関数の最後で `zeroize()` を呼ぶ方式だった。

**修正**:

| 経路 | 関数 | 内容 |
| --- | --- | --- |
| Domain | [domain/api_key.rs](../src/domain/api_key.rs) の `ApiKeyName::new` | 引数を `&str` に変えた。すべての規則を借用したまま判定し、受理した後に `to_owned` する |
| CLI | [cli/api_key.rs](../src/cli/api_key.rs) の `parse_name` | clap が渡す `&str` をそのまま渡す |
| 保存行 | [storage/store/api_keys.rs](../src/storage/store/api_keys.rs) の `restore_key`（`KeyRow` を置き換え） | ID と 3 つの時刻を先に復号し、名前は `row.try_get::<&str, _>` で行のバッファから借用して検証する |
| 判定の一時バッファ | [security/mod.rs](../src/security/mod.rs) の `is_canonical_secret`・`is_canonical_base64_of_32_bytes` | 配列を作った時点から `Zeroizing` で囲む。どの出口でも消去される |

- 拒否した名前は、どの経路でも IE の `String` にならない。時刻の復号の失敗との組み合わせでは、時刻が先に失敗すれば名前に触れず、時刻が復号でき名前が拒否されれば借用のまま終わる。受理した名前は秘密ではないため、通常の `String` として扱う。
- 消去の保証は型と所有の構造による（`&str` の借用、`Zeroizing`）。解放済みのメモリを読む試験は行わない。
- clap は値の検証に失敗した値を、そのエラーの文脈（`ContextKind::InvalidValue`）に `to_owned` で保持する（clap_builder 4.6.10 の `Fn(&str)` の値パーサー）。IE はこれを表示しない（R1 P3-02）。clap・SQLx の行バッファ・OS のコピーの消去は保証しない。
- 名前の契約（1〜100 文字、空白だけ・`Cc`・`Bidi_Control` の拒否、キー・16 進数・Base64 の全体の一致の拒否、通常の空白の許可、トリム・正規化なし）は変えていない。

**公開インターフェースへの影響**: `ApiKeyName::new(String)` → `ApiKeyName::new(&str)`。呼び出し箇所は `parse_name`・`restore_key` と試験。

**回帰試験**:
- `invalid_stored_keys_are_reported_without_their_values` を拡張した。保存済みの名前を、キー・16 進数・標準 Base64・URL-safe Base64 のそれぞれにして、次の 3 つの場合を確かめる。
  - 単独: `ApiKeyNameSecret`。
  - 範囲外の `revoked_at` との組み合わせ: `ApiKeyNameSecret`。
  - 復号できない `revoked_at`（`infinity`）との組み合わせ: 原因なしの保存データの不整合。
  - いずれもエラーの表示と Debug に名前もハッシュも出ない。
- CLI の拒否（終了コード 2、DB に接続しない、保存しない、stdout・stderr・TRACE に出さない、通常の名前は使える）は、R2 の `secret_shaped_names_are_refused_before_any_database_access`・`secret_shaped_names_are_never_stored` と domain・security の単体試験で維持した。

**修正前後**: 観測できる結果（エラーの種類と非表示）は修正前後で同じで、修正は所有の構造の変更である。修正前のコードで新しい組み合わせの試験は実行していない（NOT RUN。結果は同じになる見込みで、試験はコピーの有無を観測できない）。

### R3 R2-N04 permissions の日時の検証

**根本原因**: `list_api_key_permissions` は、キーの存在（`SELECT 1`）だけを確かめてから権限を読んでいた。保存済みの時刻の不整合を検出せず、R2 の試験は不整合のキーで `permissions` が成功することを期待していた。

**修正**: [storage/store/api_keys.rs](../src/storage/store/api_keys.rs) の `list_api_key_permissions`。
- `REPEATABLE READ READ ONLY` のトランザクションの最初の文で、`created_at`・`expires_at`・`revoked_at` を `KeyValidity` として読む。この文がスナップショットをとる。
- 既存の `KeyValidity::checked`（`check_times`）で検証してから、同じスナップショットで権限を読む。
- 不整合は `StoreError::InvalidStoredData`（CLI は終了コード 1、stdout は空、診断に秘密なし）。時刻が正しい期限切れ・失効済みのキーの権限は、これまでどおり表示する。調査のための例外的な表示は設けない。

**回帰試験**:

| 試験 | 内容 |
| --- | --- |
| `api_keys::permissions_are_listed_only_for_keys_with_sound_times`（新規） | `created_at`・`expires_at`・`revoked_at` の範囲外、`expires_at = created_at`、`expires_at < created_at`（スキーマの CHECK を外して保存）で不整合。正しい有効・期限切れ・失効済みのキーの権限、権限なしのキー、未知のキー |
| `api_key_concurrency::permissions_are_listed_from_one_snapshot`（新規） | 最初の文を行レベルセキュリティのゲートで止めている間に、`refresh` の付与と `created_at` の破損を確定させる。止めていた一覧は、スナップショットの時点の権限（`read` だけ）を返す。後から始めた一覧は不整合になる |
| `api_keys::stored_times_rfc3339_cannot_show_are_invalid_data` | 5 つの範囲外の場合に `permissions` も不整合になることを追加 |
| `api_keys::invalid_stored_keys_are_reported_without_their_values` | 復号できない時刻（`infinity`）で `permissions` も不整合になることを追加 |
| `api_key_cli::stored_times_out_of_range_fail_the_commands_safely` | `permissions` も終了コード 1、stdout は空、秘密なしに変更。`expires_at = created_at` の場合を追加（5 コマンドとも終了コード 1）。各場合の後、正しい時刻に戻すと `permissions` が権限を表示する |

R2 の CLI の試験は、不整合のキーで `permissions` が権限を表示することを期待していた。承認された契約に合わせて変更した。

**修正前後**:
- 存在の確認だけに戻す変異: 新しい 2 試験と、拡張した 2 試験（`stored_times_…`、CLI）が FAIL した。
- `permissions` のトランザクションを READ COMMITTED（`BEGIN READ ONLY`）にする変異: スナップショットの試験が FAIL し、ゲートの間に確定した `refresh` を含む `{Read, Refresh}` を返した。試験が同一スナップショットを検証できていることを確かめた。
- 復元して `cmp` で一致を確かめた後は PASS。

### R3 の設計判断

1. **Domain から Security の判定を使う構造**: 承認に従い、変更していない。`ApiKeyName::new` は `security::is_secret_shaped`（副作用のない判定）を使う。正規のキー形式の検証を Domain に重複実装しない。
2. **時計の注入の公開範囲**（[storage/store/api_keys.rs](../src/storage/store/api_keys.rs)）:

   | 関数 | 公開範囲 | 内容 |
   | --- | --- | --- |
   | `revoke_api_key` | 公開 | 本番のインターフェース。IE の時計（`time::now`）を使う |
   | `revoke_with_clock` | 非公開 | 時計を受け取る実装。未失効の場合だけ時計を読む |
   | `revoke_api_key_with_clock` | `postgres-tests` feature のビルドだけ（`#[doc(hidden)]`） | 実 DB の試験の入口 |

   - `Cargo.toml` の `postgres-tests` feature に、PostgreSQL の試験とその試験の入口のための feature で、配布するビルドでは有効にしないことを注記した（依存関係の変更はない。`Cargo.lock` は R1 の差分から変わっていない）。
   - 確認: スクラッチの外部クレートから `revoke_api_key_with_clock` を呼ぶと、既定の feature では `E0599`（メソッドがない）でコンパイルできず、`postgres-tests` を有効にするとコンパイルできた。
   - `a_revocation_time_from_a_wrong_clock_is_never_written` を維持し、失効の後は時計を読まず（読めば panic する時計で確認）、初回の失効時刻を返すことを追加した。

### R3 Windows の追加検証

R2 で共通の stale PID 試験を正常停止に変えたため、Windows の強制終了の経路の試験がなくなった。既存の Windows 専用の試験は、次の 3 つを確かめる。いずれも起動の失敗と後片付けの確認が対象で、子プロセスが動いている postmaster の強制終了は含まない。

- `a_failed_launch_reclaims_its_child_and_the_next_launch_owns_its_processes`: 停止状態の子プロセスの回収。
- `a_failed_job_creation_spawns_no_child`
- `unconfirmed_cleanup_keeps_the_test_directories`

そのため、Windows 専用の `cluster::a_killed_postmaster_has_its_remaining_processes_reclaimed_by_its_job` を追加した。R2 の前の共通試験の強制終了の経路を、Windows に限って戻したものである。

- 実行した postmaster を `Child::kill` で終了させ、残った PID ファイルを witness の PID に書き換える。
- 明示停止・Drop の両経路で、次を確かめる。
  - 「owned PostgreSQL already exited」になること。
  - 終了させたクラスタの Job の稼働プロセスが 0 になること。
  - 一時ディレクトリが消えること。
  - witness が稼働を続け、その Job に複数のプロセスがあること。
- 最後に witness を停止し、その Job が空になることを確かめる。

強制終了の直後に子プロセスが残っていることは確かめない。子プロセスは postmaster の終了を検出して自ら終わり得るため、時間に依存するからである。

結果は NOT RUN。この環境に Windows がなく、Windows のターゲットも導入されていないため、この試験はコンパイルも確かめていない。Windows の実機で確かめる事項は次のとおり。macOS の結果を Windows の PASS としない。

1. 上記の試験と、既存の Windows 専用の 3 試験が PASS すること。
2. 共通の `stale_pid_file_cannot_stop_another_owned_test_cluster`・`normal_stop_reaps_cluster_before_removing_files` が PASS すること。
3. 全 feature の試験の前後に、試験の Job・`postgres.exe`・一時ディレクトリが残らないこと。

### R3 で解決済みの項目の回帰

R3 の全試験の実行で、次の試験はいずれも PASS した。これらの設計は変えていない。

| 項目 | 試験 |
| --- | --- |
| P3-03 | `an_unknown_create_stays_unknown_whatever_can_be_seen`、`a_rerun_waits_for_an_unknown_change_to_the_same_key`、`unknown_outcomes_keep_the_outcome_unknown` |
| R1-N03 | `the_program_name_never_comes_from_argv0` |
| P3-04 | `invalid_stored_keys_are_reported_without_their_values`、`logs_at_trace_never_contain_the_key_or_its_hash` |
| P3-05 | `a_failing_random_source_is_an_error_without_fallback`、`a_failing_random_source_creates_nothing` |
| flush の失敗 | `a_failed_flush_is_reported_after_the_change`、`a_failed_flush_after_the_whole_key_is_reported_with_the_id_only` |

P3-04 の `ApiKeyHash` と鍵の生成の消去（明示の `zeroize()`）は、名前の経路ではないため変えていない。

### R3 の変更ファイル

| ファイル | 変更 | 指摘 |
| --- | --- | --- |
| `tests/postgres/cluster.rs` | `SharedMemory::state`・`classify`、`Segment`、`segment_key`、分類の単体試験、Windows の強制終了の試験 | R2-N01、Windows |
| [storage/pooled.rs](../src/storage/pooled.rs)、[storage/mod.rs](../src/storage/mod.rs)、[storage/store/mod.rs](../src/storage/store/mod.rs)、[storage/migration.rs](../src/storage/migration.rs)、[main.rs](../src/main.rs) | `check_pool`、`PoolMinConnections`、`PostgresStore::new` の戻り値 | R2-N02 |
| [domain/api_key.rs](../src/domain/api_key.rs)、[cli/api_key.rs](../src/cli/api_key.rs)、[security/mod.rs](../src/security/mod.rs) | `ApiKeyName::new(&str)`、`parse_name`、`Zeroizing` | R2-N03 |
| [storage/store/api_keys.rs](../src/storage/store/api_keys.rs) | `restore_key`、`list_api_key_permissions` の時刻の検証、`revoke_with_clock` | R2-N03、R2-N04、設計判断 2 |
| `Cargo.toml` | `postgres-tests` feature の注記（コメントだけ） | 設計判断 2 |
| `tests/postgres.rs` | `pools_that_keep_connections_open_are_refused` | R2-N02 |
| `tests/postgres/api_keys.rs`・`api_key_concurrency.rs`・`api_key_cli.rs` | 回帰試験 | R2-N03、R2-N04、設計判断 2 |
| `tests/postgres/support.rs`・`auth_http.rs`・`concurrency.rs`・`repository.rs`・`migration.rs`、`src/cli/api_key/tests.rs`、`src/api/auth/tests.rs`、`src/domain/tests.rs` | `PostgresStore::new` の `unwrap`、`ApiKeyName::new` の引数 | R2-N02、R2-N03 |
| 文書 | [詳細設計](phase-3.md)、本記録、[開発・検証手順](development.md)、[ロードマップ](roadmap.md)、[文書一覧](README.md)、[ルート README](../README.md) | — |

依存関係、`Cargo.lock`、Migration、本番の Router、PostgreSQL の設定、環境変数、OS の設定は変更していない。

### R3 の検証結果

環境: macOS 26.6.2（arm64）、Rust 1.100.1、PostgreSQL 18.7（Homebrew）。Linux の OS の答えの確認には Docker 29.10.1 とローカルの `postgres:18.7` イメージを使った。対象は作業ツリー（ベース `daf03af` + 未コミットの変更）。

| 検証 | コマンド | 結果 |
| --- | --- | --- |
| ビルド | `cargo build --locked --bin ie` | PASS |
| 書式 | `cargo fmt --all --check` | PASS（初回は R3 で変えた試験の書式差分で FAIL、`cargo fmt --all` の後に PASS） |
| 静的検査 | `cargo clippy --locked --all-targets -- -D warnings` | PASS |
| 静的検査（全 feature） | `cargo clippy --locked --all-targets --all-features -- -D warnings` | PASS |
| 通常試験 | `cargo test --locked` | PASS（96 件: 単体 85、CLI 11） |
| 全 feature 試験 | `cargo test --locked --all-features` を既定の並列度で連続 3 回 | PASS（各 224 件: 単体 85、CLI 11、実 PostgreSQL 128。別に子プロセスでの実行 3 回が各回 PASS） |
| リソース | 各回の前後に、このユーザーの System V 共有メモリ（`ipcs -m`）、`postgres`・`ie` のプロセスと試験バイナリ（`pgrep`）、`ie-test-pg-*`・`ie-*` の一時ディレクトリを読み取りだけで数えた | 実行前・各回の後とも 0 |
| 共有メモリの試験の繰り返し | `cargo test --locked --all-features --test postgres -- cluster::` を 10 回 | PASS（各 5 件）、各回の後のリソース 0 |
| 空白 | `git diff --check`、未追跡 18 ファイルの行末の空白・CR・末尾の改行 | PASS |
| Linux の `IPC_STAT` の答え | Docker の専用 IPC 名前空間 | PASS（上記の表のとおり） |
| 時計の注入の公開範囲 | スクラッチの外部クレートの `cargo check` | PASS（既定の feature で `E0599`、`postgres-tests` でコンパイル可） |
| 修正前後（変異） | 各節に記載 | 変異で FAIL、復元後に PASS |
| Windows 実機（新しい試験を含む）・Ubuntu ネイティブ・Docker の PostgreSQL での Rust の試験・GitHub Actions | — | NOT RUN |

件数の数え方: 各テストバイナリの親の実行の `test result` 行（`0 filtered out`）だけを合計した（単体 85、ドキュメント試験 0、CLI 11、実 PostgreSQL 128、ドキュメント試験 0）。子プロセスでの実行は各回 3 回ある。`auth_http::logs_at_trace_never_contain_the_key_or_its_hash` が自分を再実行する 1 回（`reexec_alone`）と、`inherited_pg_settings_are_isolated_from_test_connections` が `PG*` の環境変数を付けて `storage_connects_and_reports_authentication_failure` を起動し、その子が `PG*` を外して自分を再実行する 2 回である。子の `test result` 行（`1 passed; 127 filtered out`）も出力に現れるが、件数には含めない。R2 の記録の「各 223 件」は、この子の 3 行を含めた合計で、異なる試験は 220 件（単体 85、CLI 11、実 PostgreSQL 124）だった。R2 の記録は改変せず、ここで訂正する。実 PostgreSQL の 124 件から 128 件への増加は、R3 の新規 4 試験（`only_a_missing_shared_memory_id_counts_as_removed`、`pools_that_keep_connections_open_are_refused`、`permissions_are_listed_only_for_keys_with_sound_times`、`permissions_are_listed_from_one_snapshot`）である。Windows 専用の試験は macOS の件数に含まれない。

変異の確認では、変えたファイルを試験の前にスクラッチにコピーし、試験の後に戻して `cmp` で一致を確かめた。

### R3 の未検証事項

- Windows の全試験。R3 の Windows 専用の試験は、コンパイルも確かめていない。
- Linux での Rust の試験（イメージに Rust のツールチェーンがない）。Linux では PostgreSQL と `IPC_STAT` の答えだけを確かめた。
- macOS の `IPC_STAT` の EACCES の実測（別のユーザーのセグメントを安全に作れない。分類の単体試験と Linux の実測で確認）。
- R2-N03 の新しい組み合わせの試験の、修正前のコードでの実行。
- GitHub Actions。
- R3 の再レビュー（未実施）。

### R3 の残存リスク

| リスク | 内容 |
| --- | --- |
| SQLx の更新 | `return_to_pool` と `PoolConnection::drop` の条件（承認済み）。`check_pool` は SQLx の `get_min_connections` に依存する。更新時は承認された検証を再実行する |
| `serve` に渡すプール | `api::serve` は条件を満たさないプールでも起動し、`/ready` が 503 を返す。製品の `serve` は IE 自身のプールだけを使う |
| clap・SQLx・OS のコピー | clap は拒否した値をエラーに保持する。SQLx の行バッファや OS のコピーとともに、消去を保証しない |
| 名前の判定の範囲 | 全体の一致だけを判定する（承認済み） |
| 共有メモリの判定不能 | カーネルが EINVAL・EIDRM 以外を返す、または別の key で答えると、試験は失敗し、自動では削除しない。利用者が状況を確認する必要がある |
| Windows | 新しい試験と既存の Windows の試験は R3 で実行していない |
| 成否不明のキー、xid、管理 CLI の長時間のロック待ち、Phase 2 の読み取り | R2 から変わらない（承認済み） |

### R3 の Git の状態

- ブランチ `phase-3/auth`、HEAD は `daf03af4231f8ea701caf7c1580a25b207e1c55c`。
- 変更はすべて作業ツリーにある（追跡ファイルの変更 30、未追跡 18 ファイル、ステージ済み 0）。R3 で `tests/postgres/concurrency.rs`・`repository.rs` が新たに変更の対象になった。ステージ・コミット・push・PR 作成・マージはしていない（指示により禁止）。

### R3 の再レビューへの引き継ぎ

重点:

1. R2-N01: `SharedMemory::classify` の判定の表、`shmctl` の安全性の注記、観測のエラーが失敗になる経路（`finish_process` → `shared_memory_removed`）。
2. R2-N02: `check_pool` を通らずに `PooledConnection` を作る経路がないこと、`PostgresStore::new` の契約と呼び出し箇所。
3. R2-N03: 拒否した名前が IE の `String` にならないこと（`ApiKeyName::new`、`parse_name`、`restore_key`）、`Zeroizing` の範囲。
4. R2-N04: `list_api_key_permissions` の最初の文と `checked()` の位置、スナップショットの試験。
5. 設計判断 2: `revoke_api_key_with_clock` の `cfg` と、既定のビルドでの非公開。
6. Windows の新しい試験の内容（実機での実行は未実施）。

読む順:

1. [詳細設計](phase-3.md) の 4 節（時計の注入）、6 節（外部プールの利用条件）、7 節（名前の所有化、`permissions`）
2. [storage/pooled.rs](../src/storage/pooled.rs)、[storage/store/mod.rs](../src/storage/store/mod.rs) の `PostgresStore::new`
3. [storage/store/api_keys.rs](../src/storage/store/api_keys.rs) の `restore_key`・`list_api_key_permissions`・`revoke_with_clock`
4. [domain/api_key.rs](../src/domain/api_key.rs) の `ApiKeyName::new`、[security/mod.rs](../src/security/mod.rs) の `is_canonical_secret`・`is_canonical_base64_of_32_bytes`
5. `tests/postgres/cluster.rs` の `SharedMemory`
6. 試験（`tests/postgres.rs` の `pools_that_keep_connections_open_are_refused` → `api_keys.rs` → `api_key_concurrency.rs` → `api_key_cli.rs`）

## R3 の再レビューと R4 の修正

2026-12-07 に Codex が R3 の独立再レビューを行った。製品コードには、追加の修正が必要な指摘はなかった。試験基盤に次の残存指摘 2 件（いずれも Medium）があった。

| 指摘 | 内容 | Codex の再現 |
| --- | --- | --- |
| R3-N01 | macOS で、接続が残ったまま削除された共有メモリを解放済みと判定する | 実 PostgreSQL で、`IPC_STAT` が EINVAL を返す一方、`ipcs` では記録済みの ID と NATTCH=1 が見える状態を再現した |
| R3-N02 | 起動確認が共有メモリの ID の記録前に失敗すると、強制終了に進み共有メモリが残る | 試験用のパスに `..` を含めると、ソケットの所有権の確認が失敗し、共有メモリが 1 件残った |

ユーザーは、2 件の修正方針を承認し、「Integration Engine — Phase 3 R4 修正指示」で修正を指示した。承認の内容は次のとおり。

- R3-N01: macOS では `IPC_STAT` の EINVAL などを、共有メモリの実際の解放の十分条件としない。削除待ちのセグメントも観測できる読み取り専用の手段で、記録済みの ID が消えたことを確かめる。観測できない場合は判定不能とし、予期しない出力やエラーは試験の失敗とする。
- R3-N02: PostgreSQL の起動前に試験用のパスを正規化し、正規化に失敗したら起動前にエラーにする。起動確認に失敗した場合も、所有する子プロセスへの期限付きの正常停止を優先し、止まらない場合だけ既存の安全な強制回収に進む。元の起動エラーを保持し、後片付けの失敗も診断に含め、安全な回収を確認できない場合は証跡を残す。
- 共有メモリの扱い: R3 の再レビューで残った 1 件は個別の持ち主を証明できないため削除しない。`IPC_RMID` による削除機能、持ち主の不明な共有メモリやシステム全体の共有メモリの削除、上限や OS の設定の変更、無関係なプロセスの停止は禁止する。
- 修正の範囲: `tests/postgres/cluster.rs`、必要最小限の試験用ヘルパー、回帰試験、本記録、[開発・検証手順](development.md)、進捗と検証の記録。製品コード、API 契約、Migration、依存関係、`Cargo.lock` は変更しない。

修正者は Claude Opus。作業の開始時の Git の状態は再レビューの時点と同じで、ブランチ `phase-3/auth`、HEAD `daf03af`、追跡ファイルの変更 30、未追跡 18 ファイル、ステージ済み 0 だった。

### R4 R3-N01 macOS の共有メモリの解放の判定

**根本原因**: R3 の `SharedMemory::classify` は、控えた ID への `IPC_STAT` の EINVAL を「その ID のセグメントがない」とみなしていた。macOS の `IPC_STAT` は、`IPC_RMID` で削除済みの印が付いたセグメントにも、まだ接続が残っていて領域が解放されていなくても EINVAL を返す。PostgreSQL は正常終了時にセグメントを `IPC_RMID` で削除する。そのため、試験基盤の外のプロセスが接続していると、領域が残っているのに `Removed` と判定していた。R3 の記録の「ID にセグメントがないこと（EINVAL）は、控えたセグメントがないことを意味する」は、macOS では成り立たなかった。R3 の記録は改変せず、ここで訂正する。

**修正**（`tests/postgres/cluster.rs`）:

| 関数・型 | 内容 |
| --- | --- |
| `Segment::RemovedButAttached` | 新設。控えた ID のセグメントが key IPC_PRIVATE（0）で残る状態。削除済みだが接続が残り、未解放 |
| `SharedMemory::state` | `held_key` で控えた ID のセグメントの key（なければ `None`）を読み、`classify` で判定する。観測のエラーは key と ID を付けたエラー |
| `SharedMemory::classify` | `None` は `Removed`、控えた key は `Present`、IPC_PRIVATE は `RemovedButAttached`、その他の key は判定不能のエラー |
| `SharedMemory::held_key`（macOS） | `ipcs_listing` の一覧から `listed_key` で控えた ID を探す |
| `SharedMemory::held_key`（Linux）、`held_by_stat` | R3 と同じ `IPC_STAT`。成功は key、EINVAL・EIDRM は `None`、EACCES を含むその他のエラーはエラー |
| `ipcs_listing`・`listing`・`output_within`（macOS） | `/usr/bin/ipcs -m` を、環境変数を空にして `LC_ALL=C` で、10 秒の期限で実行する。起動の失敗、0 以外の終了コード、UTF-8 でない出力、期限切れはエラー。期限切れでは子プロセスを kill して回収する。標準出力と標準エラーは 1 つのスレッドが順に読む |
| `listed_key`（macOS） | 見出し 3 行（`IPC status from …`、`T ID KEY MODE OWNER GROUP`、`Shared Memory:`）と各行の形式（`m`、10 進の ID、`0x` の 16 進の key、6 列）を厳密に確かめる。形式の違いと同じ ID の重複はエラー。形式どおりの一覧に ID がない場合だけ `None` |
| `SharedMemory::stat` | R3 の `IPC_STAT` の呼び出しを分けたもの。Linux の判定と、macOS の回帰試験での `IPC_STAT` の答えの確認に使う |
| `Cluster::shared_memory_removed` | `RemovedButAttached` を「removed but still attached, so it is not released」の失敗にする |

**判定の根拠**: macOS でも Linux でも、セグメントは領域を解放するまで ID を変えず、`IPC_RMID` の後に接続が残る間は key を IPC_PRIVATE にして残る。macOS の `ipcs` の一覧は、カーネルが解放していないセグメントを、削除済みで接続が残るものも含めて列挙する。そのため、形式どおりの一覧に控えた ID がないことは、控えたセグメントが解放されたことを意味する。どちらも実測で確かめた（下表）。`ipcs` は読み取りだけのコマンドで、権限は要らない。

**macOS の実測**（macOS 26.6.2、実 PostgreSQL 18.7。回帰試験に一時的に出力を加えて 1 回実行し、元に戻して `cmp` で一致を確かめた）:

| 状態 | `IPC_STAT`（控えた ID） | `ipcs -m` の控えた ID の行 |
| --- | --- | --- |
| 正常停止の後、観測プロセスが接続中 | EINVAL（22） | `m 138870784 0x00000000 --rw-------`（key 0 で残る） |
| 観測プロセスが切り離した後 | EINVAL（22） | なし |

2 回目（Drop による切り離し）も同じ結果だった（ID 139198464）。`IPC_STAT` の答えは両状態で同じで、`ipcs` だけが区別できる。

**Linux の実測**（Docker の専用 IPC 名前空間。`docker run --rm --ipc private --network none postgres:18.7`。perl で読み取り専用の接続と `IPC_STAT` を行った。コンテナの終了とともに名前空間ごと消え、ホストの IPC には触れない）:

| 状態 | `IPC_STAT` | `/proc/sysvipc/shm` |
| --- | --- | --- |
| 稼働中、観測プロセスが接続中（記録 key 10977、ID 4） | 成功、key 10977、SHM_DEST なし | key 10977、接続数 10 |
| fast shutdown の後、観測プロセスが接続中 | 成功、key 0、モード 1600（SHM_DEST あり） | key 0、接続数 1 |
| 観測プロセスが切り離した後 | EINVAL（22） | なし |

Linux の `IPC_STAT` は削除済みで接続が残るセグメントにも答えるため、R3 の判定のままでも解放とは数えなかった（R3 では key の違いによる判定不能の失敗）。R4 ではこれを `RemovedButAttached` として区別する。

**観測プロセス**: 試験バイナリ自身を子プロセスとして起動し、`OBSERVER_TEST`（`cluster::an_attached_segment_is_not_taken_for_released`）だけを観測の役割で実行させる。役割と ID は、libtest がどの試験名にも一致しない絞り込みとして受け取る引数（`ie-shared-memory-observer=<ID>`）で渡す。新しい環境変数は使わない。

- 子（`hold_attached`）: `shmat(SHM_RDONLY)` で接続し、標準出力の独立した行で接続を知らせる。標準入力が閉じるまで待ち、`shmdt` で切り離す。
- 親（`Observer`）: 接続の知らせを最大 20 秒待つ。`detach` は標準入力を閉じ、子の正常終了を待つ。`Drop` は、`detach` を通らなかったすべての経路（試験の panic を含む）で同じことを行い、期限内に終わらなければ子を kill して回収する。
- 子は、この試験プロセスだけが待機する未回収の子プロセスである。PID が再利用されないため、kill は子にだけ届く。終了したプロセスの接続はカーネルが外す。

**回帰試験**:

| 試験 | 内容 |
| --- | --- |
| `cluster::an_attached_segment_is_not_taken_for_released`（Unix、新規） | 指示の手順 1〜7。起動、記録、観測プロセスの接続、正常停止・回収（`try_stop` は「removed but still attached」のエラー、postmaster は回収済み）、`RemovedButAttached`、切り離し、`Removed`、一時ディレクトリの削除。macOS では、接続中に `IPC_STAT` が EINVAL を返すことも確かめる。Linux では key IPC_PRIVATE を返すことを確かめる。明示の `detach` と Drop の両経路 |
| `cluster::a_stuck_observer_is_killed_and_its_segment_detached`（Unix、新規） | 観測プロセスを SIGSTOP で止め、200 ms の期限で kill・回収されること（SIGKILL）を確かめる。その後の正常停止で、セグメントが解放されることを確かめる |
| `cluster::only_a_missing_shared_memory_id_counts_as_removed`（Unix、更新） | `classify` の判定の表。Linux では `held_by_stat` の EINVAL・EIDRM と、EACCES などのエラー |
| `cluster::ipcs_output_is_read_strictly`（macOS、新規） | 控えた key、key 0、負の key、ID がない一覧、空の一覧。空の出力、機能なし、見出しの違い 3 種、key・ID・列数・種別の違い、ID の重複はエラー。この環境の実際の `ipcs` の出力が形式どおりであること |
| `cluster::a_listing_that_cannot_be_read_is_an_error`（macOS、新規） | 存在しないプログラム（NotFound）、終了コード 3（終了コードと標準エラーをエラーに含む）、UTF-8 でない出力、期限切れ（TimedOut、30 秒の sleep を 200 ms で止め、10 秒以内に戻る） |

**修正前後**: macOS の判定を R3 の `IPC_STAT`（EINVAL を解放とみなす）に戻す変異で、`an_attached_segment_is_not_taken_for_released` が FAIL した（`try_stop` が成功し、`unwrap_err` で panic）。このとき観測プロセスは Drop で切り離され、実行後の共有メモリの一覧は実行前と同じだった。復元して `cmp` で一致を確かめた後は PASS。

### R4 R3-N02 起動確認の失敗時の共有メモリの残留

**根本原因**: 次の 2 つが重なっていた。

1. パスの不一致: R3 の `initialize` は、ソケットの基点を `std::path::absolute` で絶対パスにし、データディレクトリは `tempfile::tempdir()`（OS の一時ディレクトリのまま）に作っていた。Unix の `std::path::absolute` は `..` を残す。PostgreSQL はデータディレクトリを `.`・`..` を除いた形で PID ファイルとソケットのロックファイルに記録する。そのため、基点に `..` があると、所有権の確認（`owner != config_path(&data)`）が一致せず、「test PostgreSQL socket ownership mismatch」で起動確認が失敗した。
2. 失敗時の後片付け: 起動確認の失敗は `finish_process` から `reap_or_kill` に進み、まだ動いている postmaster を SIGKILL で終了させていた。強制終了された PostgreSQL は共有メモリを削除できない。ID の記録前の失敗のため、試験基盤は残りを検出することもできなかった。

**修正**（`tests/postgres/cluster.rs`）:

| 関数 | 内容 |
| --- | --- |
| `Cluster::initialize_in`、`resolved` | 基点（ソケット、データ）を、ディレクトリを作る前に OS が解決するパスにする。Unix は `fs::canonicalize`（`..` はシンボリックリンクをたどるため、名前だけでは解決できない）。Windows は `std::path::absolute`（Win32 は `..` を名前だけで解決し、正規のパスの `\\?\` は PostgreSQL が受け付けない）。解決できない場合は、ディレクトリを作る前、`initdb`・PostgreSQL の実行前に panic する。`initialize` は環境変数と OS の一時ディレクトリから基点を決め、`initialize_in` を呼ぶ。データディレクトリも解決した基点に作る |
| `Cluster::abandon_start` | 新設。`wait_until_ready` の失敗の後に呼ぶ。postmaster がまだ動いていれば、まず `Postmaster::shutdown`（SIGINT の fast shutdown、20 秒の期限、正常終了の確認。Windows はシグナルのパイプと Job が空になるまでの待機）で止める。成功すれば `finish_process` で回収し、元のエラーだけを返す。すでに自分で終了していた postmaster は R3 と同じく回収だけを行う |
| 同上（強制の経路） | 正常停止に失敗した場合だけ `reap`（既存の `reap_or_kill`、Windows は Job の終了）で回収する。エラーは「元のエラー; the owned postmaster did not stop normally, so it is ended by force: 停止の失敗」の順。回収を確認できなければ、その事実と保持した一時ディレクトリを続ける。回収できた場合、Unix では記録していない共有メモリが残り得るので、一時ディレクトリ（残ったセグメントを示す PID ファイルを含む）を残し、「its shared memory segment was not recorded and may remain; kept …」を続ける |
| `Cluster::reap`、`keep_directories`、`finish_process`、`with_note` | R3 の `finish_process` を、回収（`reap`）と共有メモリの確認に分けた。回収を確認できなかった場合に、元のエラーを捨てていた（R3 では「could not confirm …」だけを返していた）のを、元のエラーの後に続けるようにした。エラーの種類（`ErrorKind`）は元のエラーのものを保つ |
| `wait_until_ready` | 記録の解析（`SharedMemory::recorded`）の後、`Fault::BeforeRecord` の注入点を置き、その後で `shared_memory` に記録する。注入された場合は、試験のためにセグメントを `retained_segment` に残す |
| `Fault`、`injected`、`wait_within` | 障害の注入を Unix でも使えるようにした（Windows の 4 種は `cfg(windows)`、新しい `BeforeRecord`・`FailedStartStop` は `cfg(unix)`）。子プロセスの期限付きの待機を、postmaster・観測プロセス・`ipcs` で共有する関数にした |

**所有する子だけを安全に回収できる根拠**:

- 信号を送る相手は、`Postmaster` が保持する `std::process::Child` だけである。試験基盤は、SIGCHLD が既定の扱いであることを確かめる（`ensure_child_reaping`）。そのため、この子を待機するのは試験基盤だけで、回収するまで PID は再利用されない。SIGINT（正常停止）も SIGKILL（強制）もこの子にだけ届く。
- PID ファイルの PID は照合に使うだけで、信号を送る相手にしない。stale PID の試験で、別のクラスタが止まらないことを確かめている。
- 終了は `try_wait`・`wait` による回収で確かめる。正常停止は、正常な終了コードであることも確かめる。
- 起動確認の失敗では、共有メモリの ID を信頼して控える前の段階のこともある。そのため、ID を推測して観測や削除をしない。PostgreSQL 自身が正常終了時にセグメントを削除することに依拠する。強制した場合は証跡を残す。

**回帰試験**:

| 試験 | 内容 |
| --- | --- |
| `cluster::base_paths_with_dot_dot_are_resolved_before_postgres_starts`（共通、新規） | ソケット・データの基点を、試験が作ったディレクトリの `sub/..` にする。起動が成功し（所有権の照合が通る）、作ったディレクトリが解決済みの基点の直下にあり、`resolved` で変わらないこと、PID ファイルとソケットのロックファイルの 2 行目がデータディレクトリと一致すること、起動中の `Present`、停止後の `Removed`、ディレクトリの削除 |
| `cluster::an_unresolvable_base_path_fails_before_anything_is_created`（共通、新規） | 空のパスと、Unix では存在しないディレクトリの後の `..` を、ソケット・データのそれぞれの基点に与える。「could not resolve the test base directory」で panic し、基点の親に何も作られないこと |
| `cluster::a_start_failing_before_its_segment_is_recorded_stops_postgres_normally`（Unix、新規） | 稼働中の witness を用意し、PostgreSQL の準備完了と記録の照合の後、共有メモリの記録の前に `Fault::BeforeRecord` で失敗させる。エラーが「injected test fault: BeforeRecord」だけであること（停止・回収の失敗の追記がない）、postmaster が回収済みであること、記録しなかったセグメントが `Removed`、PID ファイルが消え、ログに「database system is shut down」があること（正常停止の証拠）、witness が稼働を続け、そのセグメントが `Present` であること。その後、同じディレクトリで再起動・停止でき、ディレクトリが削除され、witness の停止後に `Removed` |
| `cluster::a_failed_start_that_does_not_stop_normally_keeps_its_evidence`（Unix、新規） | 記録前の状態（記録を外し、プロキシを止めた稼働中のクラスタ）で、`Fault::FailedStartStop`（実際の fast shutdown の後に失敗を報告）を注入して `abandon_start` を呼ぶ。エラーが元のエラー、停止の失敗、記録していない共有メモリ、保持したディレクトリの順であること、postmaster が回収済みであること、セグメントが `Removed`、Drop の後もディレクトリが残ること、witness が稼働を続けること。最後に試験が作ったディレクトリを削除する |

既存の `failed_postgres_start_leaves_no_owned_process`（設定の誤りで postmaster が自分で終了する場合）は変えず、PASS した。

**修正前後**:

| 変異 | 結果 |
| --- | --- |
| 基点の解決を R3 の `std::path::absolute` に戻す | `base_paths_with_dot_dot_are_resolved_before_postgres_starts` が「test PostgreSQL socket ownership mismatch」で FAIL（Codex の再現と同じ失敗）。新しい後片付けで止めたため、実行後の共有メモリの一覧は実行前と同じだった。`an_unresolvable_base_path_fails_before_anything_is_created` も FAIL（`missing/..` が解決を通り、後のディレクトリの作成で別のエラーになる） |
| 強制の経路で一時ディレクトリを残さない | `a_failed_start_that_does_not_stop_normally_keeps_its_evidence` が FAIL |
| 起動確認の失敗の後片付けを R3 の強制終了に戻す | NOT RUN。実行すると postmaster が SIGKILL され、削除できない共有メモリがホストに残るため。強制終了でセグメントが残ることは、R3 の Linux の実測（SIGKILL の後に残存）と Codex の再現で確かめられている |

いずれも復元して `cmp` で一致を確かめた後は PASS。

### R4 の共有メモリの扱い

- R3 の再レビューで残った 1 件（ID 57868293、key 0x03e8039b、56 バイト、接続数 0、作成 19:20:43）は、個別の持ち主を証明できないため削除していない。R4 の作業の開始時から終了時まで、同じ ID・key で残っている。
- R4 の検証では、システム全体の数ではなく、各実行の前後の一覧（ID、key、所有者）を比べた。全 feature の試験の 3 回とも、実行前と実行後の一覧は同じで、このセグメントだけだった。試験自身が作ったセグメントは、試験基盤が停止ごとに記録済みの ID の解放を確かめる（失敗すれば試験が失敗する）。
- `IPC_RMID` による削除、上限や OS の設定の変更は行っていない。Linux の強制終了の挙動は、Docker の専用 IPC 名前空間だけで確かめた。

### R4 での既存試験の維持

次の試験の条件は変えていない。いずれも R4 の全試験の実行で PASS した（Windows 専用の試験は NOT RUN）。

| 条件 | 試験 |
| --- | --- |
| stale PID で別のクラスタを止めない、明示停止と Drop の両経路、子プロセスの所有権の確認、共有メモリの存在・消滅の確認 | `stale_pid_file_cannot_stop_another_owned_test_cluster`、`normal_stop_reaps_cluster_before_removing_files` |
| 異常時の資源の回収 | `failed_postgres_start_leaves_no_owned_process` と R4 の新しい試験 |
| Windows の Job Object による回収、R3 の強制終了の試験 | `a_killed_postmaster_has_its_remaining_processes_reclaimed_by_its_job` ほか Windows 専用の 3 試験（NOT RUN） |

R4 の変更のうち、Windows のビルドに含まれるものは次のとおり。いずれも Windows でコンパイル・実行していない。

- 起動確認の失敗後の正常停止（`abandon_start`）
- `reap` の分割と、元のエラーの保持
- データディレクトリの基点の解決（`std::path::absolute`）
- 共通の新しい 2 試験
- `Fault` の `cfg` の付け替え

Windows の既存の試験が確かめるエラーの文言と、ディレクトリの保持は変わらない。

### R4 の変更ファイル

| ファイル | 変更 | 指摘 |
| --- | --- | --- |
| `tests/postgres/cluster.rs` | 上記の関数・型・回帰試験（R3 の修正後からの差分で 825 行の追加、109 行の削除） | R3-N01、R3-N02 |
| 本記録、[開発・検証手順](development.md) | R4 の記録、共有メモリの観測方法、パスの解決、起動確認の失敗時の後片付け、試験件数の数え方 | — |
| [詳細設計](phase-3.md)、[ロードマップ](roadmap.md)、[文書一覧](README.md)、[ルート README](../README.md) | 進捗の記載だけ | — |

**製品コードの同一性**: `src/`・`migrations/` の追跡・未追跡のファイル、`Cargo.toml`、`Cargo.lock` の 43 ファイル（`src` 36、`migrations` 5、`Cargo.toml`、`Cargo.lock`）の SHA-256 を、R4 の修正前と、修正・検証・文書の更新の後に計算した。43 ファイルすべてが一致した（ハッシュの一覧のファイル自体の SHA-256 は、前後とも `2649f0b756d3ea9c65239a64e60a1321cdf6abf7a288366df2cb1d14a45b3789`）。依存関係、Migration、API 契約、本番の Router、PostgreSQL の設定、環境変数、OS の設定は変更していない。

### R4 の検証結果

環境: macOS 26.6.2（arm64）、Rust 1.100.1、PostgreSQL 18.7（Homebrew）。Linux の OS の答えの確認には Docker 29.10.1 とローカルの `postgres:18.7` イメージを使った。対象は作業ツリー（ベース `daf03af` + 未コミットの変更）。

| 検証 | コマンド | 結果 |
| --- | --- | --- |
| ビルド | `cargo build --locked --bin ie` | PASS |
| 書式 | `cargo fmt --all --check` | PASS |
| 静的検査 | `cargo clippy --locked --all-targets -- -D warnings` | PASS |
| 静的検査（全 feature） | `cargo clippy --locked --all-targets --all-features -- -D warnings` | PASS |
| 通常試験 | `cargo test --locked` | PASS（96 件: 単体 85、CLI 11） |
| 全 feature 試験 | `cargo test --locked --all-features` を既定の並列度で連続 3 回 | PASS（各 232 件: 単体 85、CLI 11、実 PostgreSQL 136。別に子プロセスでの実行 3 回が各回 PASS） |
| 資源 | 各回の前後に、共有メモリの一覧（ID、key、所有者）、`postgres`・`ie` のプロセスと試験バイナリ、`ie-test-pg-*`・`ie-*` の一時ディレクトリを読み取りだけで確かめた | 一覧は各回の前後で同じ（既存の 1 件だけ）。プロセス・ディレクトリは 0 |
| クラスタ管理の試験の繰り返し | `cargo test --locked --all-features --test postgres -- cluster::` を 10 回 | PASS（各 13 件）。前後の資源は同じ |
| 空白 | `git diff --check`、未追跡 18 ファイルの行末の空白・CR・末尾の改行 | PASS |
| macOS の削除済みで接続が残るセグメント | 上記の実測 | PASS（`ipcs` だけが区別できることを確認） |
| Linux の削除済みで接続が残るセグメント | Docker の専用 IPC 名前空間 | PASS（上記の表のとおり） |
| 修正前後（変異） | 各節に記載 | 実行した 3 種は FAIL、復元後に PASS。1 種は NOT RUN |
| 製品コードの同一性 | 43 ファイルの SHA-256 | PASS（すべて一致） |
| Windows 実機（R3・R4 の変更を含む）・Linux での Rust の試験・GitHub Actions | — | NOT RUN |

件数の数え方は R3 と同じで、各テストバイナリの親の実行の `test result` 行（`0 filtered out`）だけを合計した（単体 85、ドキュメント試験 0、CLI 11、実 PostgreSQL 136、ドキュメント試験 0）。子プロセスでの実行（各回 3 回）は件数に含めない。R4 の観測プロセスも試験バイナリの子プロセスだが、その出力は親の試験がパイプで読むため、`cargo test` の出力に現れず、件数にも含まれない。実 PostgreSQL の 128 件から 136 件への増加は、R4 の新規 8 試験である。

- R3-N01: `an_attached_segment_is_not_taken_for_released`、`a_stuck_observer_is_killed_and_its_segment_detached`、`ipcs_output_is_read_strictly`、`a_listing_that_cannot_be_read_is_an_error`
- R3-N02: `base_paths_with_dot_dot_are_resolved_before_postgres_starts`、`an_unresolvable_base_path_fails_before_anything_is_created`、`a_start_failing_before_its_segment_is_recorded_stops_postgres_normally`、`a_failed_start_that_does_not_stop_normally_keeps_its_evidence`

Linux では、macOS 専用の 2 試験を除いた 6 試験が対象になる。

### R4 の未検証事項

- Windows の全試験。R4 の Windows のビルドに含まれる変更も、コンパイルを確かめていない（Windows のターゲットは指示により導入していない）。
- Linux での Rust の試験。ローカルのイメージに Rust のツールチェーンがなく、ツールチェーンやターゲットの取得はダウンロードを伴うため行っていない。Linux では PostgreSQL と共有メモリの OS の答えだけを確かめた。Linux 専用のコード（`held_by_stat`、`segment_key` の Linux 版、試験の Linux の分岐）はコンパイルも確かめていない。
- 起動確認の失敗の後片付けを R3 の強制終了に戻す変異の実行（ホストに削除できない共有メモリを残すため）。
- 強制の経路で実際に動いている postmaster を kill する場合（同じ理由。試験では、実際に正常停止した後に失敗を報告させて経路を確かめた）。
- Linux の EIDRM の実測（カーネルの実装と `shmctl(2)` の記述による）。
- GitHub Actions。
- R4 の限定独立レビュー（未実施）。

### R4 の残存リスク

| リスク | 内容 |
| --- | --- |
| macOS の `ipcs` | 判定は `/usr/bin/ipcs -m` の出力の形式と、削除済みで接続が残るセグメントも列挙する挙動に依存する（macOS 26.6.2 で実測）。macOS の更新で形式が変われば、判定は失敗側に倒れ、試験が失敗する。解放と誤判定する方向には倒れない |
| 記録前の失敗の強制の経路 | 正常停止できずに kill した場合、記録していない共有メモリが残り得る。試験基盤は推測で観測・削除せず、一時ディレクトリを証跡として残し、エラーで知らせる。利用者が持ち主を確かめる必要がある |
| 自分で異常終了した postmaster | 起動中に postmaster が信号などで自分で終了した場合、記録前のセグメントは確かめられない。エラーは終了の状態を示す（R3 から変わらない） |
| 既存の残留 | R3 の再レビューで残った 1 件は、OS の再起動までセグメントの枠を 1 つ使う（macOS の既定の上限は 32） |
| 観測プロセスの起動 | 試験バイナリの再実行と、libtest の名前の絞り込みの扱いに依存する。試験名を変えると観測プロセスが接続せず、試験は「did not attach」で失敗する |
| Windows・Linux | R4 の変更は、Windows・Linux で実行していない |
| R3 までの残存リスク | 変わらない（承認済みを含む） |

### R4 の Git の状態

- ブランチ `phase-3/auth`、HEAD は `daf03af4231f8ea701caf7c1580a25b207e1c55c`。
- 変更はすべて作業ツリーにある（追跡ファイルの変更 30、未追跡 18 ファイル、ステージ済み 0）。R4 で新たに変更の対象になったファイル・新規ファイルはない。ステージ・コミット・push・PR 作成・マージはしていない（指示により禁止）。

### R4 の限定独立レビューへの引き継ぎ

重点:

1. R3-N01: `SharedMemory::held_key`（macOS・Linux）、`listed_key` の厳密さ、`output_within` の期限と回収、`classify` の判定の表、観測プロセスの片付け（`Observer::end`・`Drop`）。
2. R3-N02: `resolved` と `initialize_in`、`abandon_start` の経路（正常停止、自分で終了済み、強制）、`reap` の分割とエラーの順序、信号を送る相手が保持する子プロセスに限られること。
3. Windows のビルドに含まれる変更（実機での実行とコンパイルは未実施）。

読む順:

1. [開発・検証手順](development.md) の共有メモリと後片付けの節
2. `tests/postgres/cluster.rs` の `initialize_in`・`resolved` → `try_start`・`abandon_start` → `finish_process`・`reap` → `shared_memory_removed`・`SharedMemory`・`Segment` → macOS の `ipcs_listing`・`listing`・`output_within`・`listed_key` → `Observer`・`hold_attached`
3. 回帰試験（`an_attached_segment_is_not_taken_for_released` → `a_start_failing_before_its_segment_is_recorded_stops_postgres_normally` → `a_failed_start_that_does_not_stop_normally_keeps_its_evidence` → `base_paths_with_dot_dot_are_resolved_before_postgres_starts` → 単体試験）

## R4 の限定独立レビューと R5 の修正

R4 の限定独立レビューで、試験基盤に次の指摘 2 件（いずれも Medium）が報告された。

| 指摘 | 内容 | レビューでの再現 |
| --- | --- | --- |
| R4-N01 | 不正な `ipcs` の一覧から、共有メモリを解放済みと判定できる | 隔離したプローブで、照会の対象でない ID の重複、不正な MODE、終了コード 0 で標準エラーに診断があり標準出力が見出しだけの出力が、いずれも `Ok(None)`（解放済み）になった |
| R4-N02 | 標準出力と標準エラーを順に読むため、子プロセスが止まり得る | 標準エラーに 1 MiB を書く子プロセスが、正常に終了できるのに期限切れになった |

ユーザーは、2 件の修正方針を承認し、「Phase 3 R5 — 試験基盤の限定修正指示」で修正を指示した。承認の内容は次のとおり。

- 変更の範囲: `tests/postgres/cluster.rs` と、関連する設計・レビュー・検証の記録。製品コード（`src/`）、Migration、`Cargo.toml`、`Cargo.lock`、公開 API・CLI の契約、既存の認証・認可・トランザクションの契約、Linux の共有メモリの観測方式、Windows のプロセスの回収方式は変更しない。既存の試験の合格条件を弱めない。大きな再設計、無関係なリファクタリング、依存関係の追加はしない。
- R4-N01: 一覧全体の形式、照会の対象に限らない全 ID の一意性、MODE を含む各行の列、一覧の終端の欠落・途中の切断を確かめる。終了コード 0 でも標準エラーの診断を観測の失敗とする。対象の ID が見つかっても残りを確かめ、全体が正常と確かめた後にだけ不存在を返す。実際の macOS の正常な出力を根拠なく拒否する制約は加えない。
- R4-N02: 標準出力と標準エラーを並行して読む。10 秒の期限を保ち、読み取りの終了待ちでも無期限に止まらない。期限切れでは、所有権を確認できる子プロセスだけを止めて回収し、読み取りスレッドや子プロセスを残さない。新しい汎用のプロセス管理の基盤は作らない。
- 安全性: 所有権を確認できないプロセスを止めない。PID ファイルだけを根拠にプロセスを止めない。所有権を確認できない共有メモリを削除せず、`ipcrm` による推測の削除をしない。既存の共有メモリ（ID 57868293、key 0x03e8039b）を削除しない。PostgreSQL の設定の変更で問題を回避しない。
- Git: add、commit、push、PR の作成、merge、reset、clean、stash はしない。Phase 3 は **Implemented** のままとし、R5 の限定独立レビューの前に指摘を Resolved と確定しない。

修正者は Claude Opus（2026-12-10）。

### R5 の作業前の確認

- Git: ブランチ `phase-3/auth`、HEAD `daf03af4231f8ea701caf7c1580a25b207e1c55c`、追跡ファイルの変更 30、未追跡 18 ファイル、ステージ済み 0。指示の想定どおり。
- 製品コード: `src/`・`migrations/` の追跡・未追跡のファイル、`Cargo.toml`、`Cargo.lock` の 43 ファイル（`src` 36、`migrations` 5、`Cargo.toml`、`Cargo.lock`）の SHA-256 の一覧の SHA-256 は `2649f0b756d3ea9c65239a64e60a1321cdf6abf7a288366df2cb1d14a45b3789` で、R4 の記録の修正前・修正後の値と一致した。R3 の記録には指紋がない。R4 の修正前の値は R3 の再レビューの時点の作業ツリーから計算したものなので、R3 のレビュー済みのスナップショットとの一致は、R4 の記録を介した間接的な確認である。
- `tests/postgres/cluster.rs` の作業前の SHA-256 は `05608fb60b44c0a6c4ec262207c3c6c048113d7ac8658aab4cd6b7a3e2e3a12c`（R4 の修正後のファイル。R4 の記録にはこのファイルの指紋がない）。修正前後の比較のため、スクラッチに退避した。
- 既存の設計・記録・試験: R3・R4 の節、[開発・検証手順](development.md) の共有メモリの節、`cluster.rs` の `SharedMemory`・`listed_key`・`listing`・`output_within`・`wait_within` と回帰試験を読み、今回の範囲と矛盾しないことを確かめた。
- 資源: 共有メモリは既存の 1 件（ID 57868293、key 0x03e8039b、所有者は作業ユーザー）だけ。`postgres`・`ie`・試験バイナリのプロセスは 0。試験基盤の一時ディレクトリ（`ie-test-pg-*`、`ie-*`、`ie-paths-*`）は 0。`/private/tmp` には過去のレビュー作業のディレクトリが 6 件（`ie-phase3-r1.*`、`ie-phase3-r2.*`、`ie-phase3-r3.*`、`ie-phase3-review.*`、`ie-r4-*`、`ie-review.*`）あり、読み取り以外では触れていない。

### R5 R4-N01 `ipcs` の一覧の検証

**根本原因**: R4 の `listed_key` は、見出し 3 行と、各行の種別・ID・key・列の数だけを確かめていた。ID の重複は照会の対象の ID についてだけ検出し、MODE・OWNER・GROUP は列の数を数えるだけだった。空行は読み飛ばし、`lines()` で読むため一覧の終わりを確かめなかった。そのため、照会の対象でない ID の重複、不正な MODE、途中で切れた一覧（見出しだけのものを含む）を形式どおりの一覧として受け付け、対象の ID がなければ `None`（解放済み）を返していた。また `listing` は終了コードだけを確かめ、終了コード 0 であれば標準エラーの診断を無視していた。

**macOS の `ipcs -m` の出力形式の根拠**: Apple の公開ソース（apple-oss-distributions の system_cmds）の `main` に `ipcs` がなく、ソースは取得できなかった。そのため、この環境の `/usr/bin/ipcs`（macOS 26.6.2、arm64e）の文字列と逆アセンブル（`strings`、`otool -tV`。読み取りだけ）と、実際の出力で確かめた。

| 部分 | バイナリの内容 | 実際の出力 |
| --- | --- | --- |
| 見出し | `IPC status from <running system> as of %s`、`T     ID     KEY        MODE       OWNER    GROUP`（`-m` だけではオプションの列はない）、`puts("\nShared Memory:")` | 3 行 |
| 各行 | 割り当て済み（`shm_perm.mode` の 0x0800）のセグメントごとに `printf("m %6d 0x%08x %s %8s %8s", …)` と `putchar('\n')`。OWNER・GROUP は `user_from_uid`・`group_from_gid`（名前か番号） | `m 57868293 0x03e8039b --rw------- takahashik    staff` |
| MODE | `fmt_perm(mode, 'w')`。1・2 文字目は常に `-`。続く 3 文字の組が所有者・グループ・その他で、それぞれ `r` か `-`、`w` か `-`、常に `-`。11 文字 | `--rw-------` |
| 終端 | 列挙の `sysctlbyname` が ENOENT・ERANGE で終わると `putchar('\n')`（空行） | 最後の行の後に空行 |
| 列挙の失敗 | ENOENT・ERANGE 以外の errno では `errx(1, …)`（標準エラーに診断、終了コード 1） | — |

空の一覧は「見出し 3 行と空行」になり、途中で切れた一覧は空行で終わらない。そのため、終端の空行で両者を区別できる。

**追記（2026-12-10、R5 の限定独立レビュー、L1）**: 上の「ソースは取得できなかった」は、R5 の実装時の調査の結果として残す。`ipcs` は system_cmds ではなく file_cmds に含まれる（バイナリの `@(#)PROGRAM:ipcs  PROJECT:file_cmds-479`）。独立レビューでは Apple の公開ソース `file_cmds-479/ipcs/ipcs.c` を取得し、次がこの環境の arm64e のバイナリの逆アセンブルと実際の出力に一致することを確かめた。`fmt_perm(u_short mode, char write_char)` は 0・1・4・7・10 文字目に常に `-` を書く。`print_kshmheader` は `T     ID     KEY        MODE       OWNER    GROUP` の後に `"\nShared Memory:\n"` を出す。`print_kshmptr` は `"m %6d 0x%08x %s %8s %8s"` に `fmt_perm(mode, 'w')` を渡し、行の終わりに改行を出す。列挙の後は、errno が ENOENT・ERANGE のときだけ `printf("\n")` で終端の空行を出し、EPERM とその他の errno では `errx(1, …)` で終わる。`-m` の経路には、標準エラーに出力して終了コード 0 で終わる箇所はない（`perror` は `-Q`・`-S`・`-T` の集計の経路だけ）。上の表の内容は、このソースと一致する。[R5 の限定独立レビュー](#r5-の限定独立レビューと-macos-の検証の確定)

**修正**（`tests/postgres/cluster.rs`）:

| 関数 | 内容 |
| --- | --- |
| `listed_key` | 出力が `\n\n`（最後の行の改行と終端の空行）で終わることを確かめ、そうでなければ「may be cut short」のエラーにする。見出し 3 行の後のすべての行を `segment_line` で確かめ、全 ID を `HashMap` に入れて、照会の対象に限らず重複をエラーにする。対象の ID が見つかっても残りの行を確かめ、全体を確かめた後にだけ key か `None` を返す |
| `segment_line`（新設） | 6 列: `m`、10 進の ID（`%d` の正規の表記。`+` や先頭の 0 は拒否）、`0x` と小文字の 16 進 8 桁の key（`%08x`）、MODE（上の 11 文字の形式）、OWNER、GROUP。空行を含むその他の行は `None` |
| `listing` | 終了コードが 0 でも標準エラーに出力があれば、「exited successfully but printed a diagnostic」と診断の内容を含むエラーにする。0 以外の終了コード、UTF-8 でない出力、起動の失敗、期限切れのエラーは R4 と同じ |

OWNER と GROUP は、空白を含まない 1 語であることだけを確かめる（名前か番号のため）。日付の書式は確かめない。いずれも、実際の正常な出力を拒否しないためである。

変えていないもの: `classify` の判定（Present、RemovedButAttached、Removed、別の key での判定不能）、`/usr/bin/ipcs -m` の使用、環境変数の消去と `LC_ALL=C`、10 秒の期限、読み取りだけの観測、Linux の `IPC_STAT` による観測。

**回帰試験**:

| 試験 | 内容 |
| --- | --- |
| `cluster::ipcs_listings_are_checked_whole`（macOS、新規） | 正常な一覧: 対象あり、対象なし、空、MODE の 5 種。途中で切れた一覧 6 種（見出しだけ、行の後に終端なし、行の途中で切断など）は「may be cut short」。不正な行 22 種（MODE 10 種: 10・12 文字、`x`・`a` の位置、1・2 文字目の `D`、`r-x`、8 進の数字など。その他 12 種: 空行、列の過不足、種別 `q`、ID の `+`・先頭の 0・数字以外、key の 7・9 桁・大文字・`0X`・`0x` なし）を、対象の行の前、対象の行の後、対象のない一覧のそれぞれに置き、エラーがその行を示すこと。終端の後の行 2 種。ID の重複 6 種（対象の ID、対象の ID の別の key、対象でない ID を対象なし・対象ありの一覧で、前後の位置を変えて） |
| `cluster::a_listing_with_a_diagnostic_is_an_error`（macOS、新規） | 終了コード 0 で標準エラーに診断があり、標準出力が見出しだけ・完全な空の一覧・空の場合にエラーで、診断の内容を含むこと。改行だけ・U+FFFD・UTF-8 でない診断もエラー。診断がなければ同じ一覧を読み、`None` を返すこと |
| `cluster::ipcs_output_is_read_strictly`（macOS、入力を更新） | 下記の「既存の試験の入力の変更」。この環境の実際の `ipcs` の出力が新しい検証を通ることも確かめる |
| `cluster::a_listing_that_cannot_be_read_is_an_error`（macOS、変更なし） | 起動の失敗（NotFound）、0 以外の終了コード、UTF-8 でない出力、期限切れ |
| `cluster::an_attached_segment_is_not_taken_for_released`（Unix、変更なし） | 実 PostgreSQL で、接続が残ったまま削除されたセグメントを解放済みとしないこと |

**既存の試験の入力の変更**: `ipcs_output_is_read_strictly` の入力のうち、負の key の正常な一覧と、不正な入力 10 種のうち 8 種は、実際の出力にある終端の空行を欠いていた。そのままでは、正常な一覧は終端の欠落でエラーになり、不正な入力は意図した欠陥ではなく終端の欠落で失敗する。そこで終端の空行を補い、各入力が意図した欠陥だけで失敗するようにした。期待する結果（`Some(-1)`、エラー）は変えていない。

### R5 R4-N02 標準出力と標準エラーの並行読み取り

**根本原因**: R4 の `output_within` は、1 つのスレッドで標準出力を終わりまで読んでから標準エラーを読んでいた。標準出力の終わりは、子プロセス（とパイプを持つすべてのプロセス）が終了するまで来ない。子が標準エラーにパイプの容量を超えて書くと、子は書き込みで止まり、スレッドは標準出力の読み取りで止まったまま、期限切れになっていた。また、子の終了を期限付きで待った後のスレッドの join には期限がなく、子が起動したプロセスがパイプを持ち続けると、そのプロセスが終わるまで戻らなかった（隔離したコピーで 3.31 秒。持ち続ければ無期限）。

**修正**（`tests/postgres/cluster.rs`）:

| 関数 | 内容 |
| --- | --- |
| `output_within` | 期限（起動の時刻 + `limit`）を、読み取りと子の終了待ちの両方にかける。`read_to_end_within` で両方のパイプを終わりまで読み、残りの時間で `wait_within` を待つ。どちらかが失敗・期限切れになれば、`kill_and_reap` で子を止めて回収し、元のエラーを返す。回収に失敗すれば「could not end …」を後ろに続ける |
| `read_to_end_within`（新設） | 呼び出したスレッド自身が `poll(2)` で両方のパイプを待ち、データか終わりが来たパイプを 1 回ずつ読む。読み取りのスレッドは作らない。終わりに達したパイプは poll の対象から外す（macOS の poll(2) は負の fd の扱いを記述していないため、-1 は使わない）。EINTR は再試行する。期限までに両方が終わらなければ TimedOut（「did not close its output」）。パイプは関数から戻るときに閉じる |
| `kill_and_reap`（新設） | 子がまだ動いていれば kill し、回収する。子は試験プロセスだけが待機する未回収の子なので、PID は再利用されず、kill はその子にだけ届く（R4 と同じ根拠）。子が起動したプロセスには信号を送らない |

`unsafe` は `libc::poll` の 1 か所。poll は呼び出しの間だけ `polled` の `polled.len()` 個の要素を読み書きし、その fd は関数の終わりまで `stdout`・`stderr` が開いたまま保持する。poll がデータ・終わり・エラーを報告したパイプへの 1 回の `read` はブロックしない。

方式を選んだ理由: 2 本の読み取りスレッドでも並行に読めるが、子が起動したプロセスがパイプを持ち続けると、そのスレッドを期限内に止める安全な手段がなく、スレッドが残る。poll であれば、期限で読み取りを打ち切ってパイプを閉じるだけで済み、スレッドもプロセスも残らない。std の `Child::wait_with_output` も内部で並行に読むが、期限がなく、子の所有権を渡すため、期限切れで kill する相手を PID でしか指定できない。

**回帰試験**:

| 試験 | 内容 |
| --- | --- |
| `cluster::a_listing_reads_both_of_its_pipes_at_once`（macOS、新規） | 標準出力だけに 1 MiB、標準エラーだけに 1 MiB、標準出力の後に標準エラー、標準エラーの後に標準出力、両方に同時（2 つの書き手）の 5 通り。`ipcs` と同じ 10 秒の期限で、終了コード 0、各パイプの全量（バイト数と内容）、期限内に戻ること |
| `cluster::a_listing_past_its_limit_is_ended_and_reaped`（macOS、新規） | (1) 両方のパイプに終わりなく書く子を 500 ms で TimedOut にし、子が回収されたこと（子が書いた PID に `kill(pid, 0)` が ESRCH を返す。信号は送らない。未回収のゾンビには成功することを事前に確かめた）。(2) すぐに終了する子が起動したプロセスがパイプを持ち、最大 3 秒書き続ける場合に、500 ms で TimedOut（「did not close its output」）になり、2 秒以内に戻ること。そのプロセスは試験プロセスの子ではないため信号を送らず、パイプが閉じた後の最初の書き込み（SIGPIPE）で終わる |
| `cluster::a_listing_that_cannot_be_read_is_an_error`（macOS、変更なし） | 期限切れ（`exec sleep 30` を 200 ms で kill・回収） |
| `cluster::a_stuck_observer_is_killed_and_its_segment_detached`（Unix、変更なし） | 観測プロセスの kill と回収（`Observer` は変えていない） |

### R5 の修正前後

隔離した環境で確かめた。作業ツリーを `.git` と `target` を除いてスクラッチにコピーし、別の `target` ディレクトリで `--offline` でビルドした。「修正前」は、退避した R4 の `cluster.rs` に、新規の試験 4 件と補助関数をそのまま加えたもの。「修正後」は作業ツリーのコピー。どちらにも、各入力の判定を表示するだけの観察用の試験を加えた（隔離したコピーだけ。作業ツリーには加えていない）。製品コードの変更を伴う変異試験は行っていない（指示により不要）。

| 新規の試験 | 修正前 | 修正後 |
| --- | --- | --- |
| `ipcs_listings_are_checked_whole` | FAIL（照会の対象でない ID の重複が通る） | PASS |
| `a_listing_with_a_diagnostic_is_an_error` | FAIL（診断付きの見出しだけの出力が通る） | PASS |
| `a_listing_reads_both_of_its_pipes_at_once` | FAIL（標準エラーに 1 MiB で 10 秒の期限切れ） | PASS |
| `a_listing_past_its_limit_is_ended_and_reaped` | FAIL（孫がパイプを持つ間 3 秒待って成功扱い） | PASS |

**追記（2026-12-10、R5 の限定独立レビュー、L2）**: 上の表の「修正前」の失敗の内容は、R5 の実装時の観測として残す。独立レビューの再現（R4 の `cluster.rs` に新規の試験 4 件と補助関数を加え、専用の `target` でビルド）では、`ipcs_listings_are_checked_whole` は、照会の対象でない ID の重複を確かめる段より前の、途中で切れた一覧の段で失敗した。見出しだけの一覧を `Ok(None)` と判定し、`unwrap_err()` が失敗した。どちらも R4-N01 の欠陥で、修正前に FAIL・修正後に PASS という結論は変わらない。ほかの 3 件の失敗の内容は、上の表と一致した（診断付きの見出しだけの出力が `Ok`、標準エラーに 1 MiB で 10.14 秒後に「did not exit」、孫がパイプを持つ間 3.93 秒待って `Ok`）。[R5 の限定独立レビュー](#r5-の限定独立レビューと-macos-の検証の確定)

| 入力（観察用の試験） | 修正前 | 修正後 |
| --- | --- | --- |
| 正常な一覧（対象あり・対象なし・空） | key・`None`・`None` | 同じ |
| 照会の対象の ID の重複 | エラー | エラー（ID の重複） |
| 対象でない ID の重複（対象なし） | `None`（解放済み） | エラー |
| 対象でない ID の重複（対象あり） | key | エラー |
| 不正な MODE（対象の行、他の行で対象あり、他の行で対象なし） | key、key、`None` | エラー |
| 列の不足（対象の行の後） | エラー | エラー |
| 見出しだけ、行の後に終端なし | `None` | エラー（may be cut short） |
| 行の途中で切断 | エラー | エラー（may be cut short） |
| 一覧の途中の空行、終端の後の行 | key | エラー |
| 終了コード 0 と診断（見出しだけ、完全な空の一覧） | `None` | エラー |
| 診断のない完全な空の一覧 | `None` | `None` |
| UTF-8 でない出力、終了コード 3 | エラー | エラー |
| 標準出力に 1 MiB | 成功（75 ms） | 成功（57 ms） |
| 標準エラーに 1 MiB | 期限切れ（10.07 秒） | 成功（44 ms） |
| 標準出力の後に標準エラー（各 1 MiB） | 期限切れ（10.05 秒） | 成功（82 ms） |
| 両方に同時（各 1 MiB） | 期限切れ（10.08 秒） | 成功（45 ms） |
| 両方に終わりなく書く（期限 500 ms） | 期限切れ（510 ms） | 期限切れ（500 ms） |
| 子は終了し、孫がパイプを 3 秒持つ（期限 500 ms） | 成功（3.31 秒、出力の 150 バイト） | 期限切れ（501 ms） |

修正前・修正後とも、実行の前後で共有メモリ・プロセス・一時ディレクトリの一覧は同じだった。

### R5 での既存試験の維持

既存の試験の合格条件は変えていない。`ipcs_output_is_read_strictly` の入力だけを上記のとおり補った。次の試験は、R5 の全試験の実行で PASS した（Windows 専用の試験は NOT RUN）。

| 条件 | 試験 |
| --- | --- |
| 共有メモリの判定の表 | `only_a_missing_shared_memory_id_counts_as_removed` |
| 削除待ちのセグメントの実 PostgreSQL での観測、観測プロセスの kill と回収 | `an_attached_segment_is_not_taken_for_released`、`a_stuck_observer_is_killed_and_its_segment_detached` |
| `ipcs` の読み取りの失敗（起動の失敗、0 以外の終了コード、UTF-8 でない出力、期限切れ） | `a_listing_that_cannot_be_read_is_an_error` |
| stale PID で別のクラスタを止めない、所有権の確認、明示停止と Drop | `stale_pid_file_cannot_stop_another_owned_test_cluster`、`normal_stop_reaps_cluster_before_removing_files` |
| 起動確認の失敗時の正常停止と証跡、パスの解決 | `failed_postgres_start_leaves_no_owned_process`、R4 の新規 4 試験 |

R5 の変更（試験基盤と試験）は、すべて `cfg(target_os = "macos")` の中にある。Linux・Windows のビルドに含まれるコードは変えていない。

### R5 の共有メモリと資源の残留

- 既存の 1 件（ID 57868293、key 0x03e8039b）は、作業の開始時から終了時まで同じ ID・key で残っている。削除していない。`ipcrm`、`IPC_RMID`、上限や OS の設定の変更は使っていない。
- 資源の確認は、システム全体の数ではなく、各実行の前後の一覧を読み取りだけで比べた: 共有メモリ（ID、key、所有者）、作業ユーザーの `postgres`・`ie`・試験バイナリ・観測プロセスのプロセス、OS の一時ディレクトリと `/private/tmp` の `ie-test-pg-*`・`ie-*`・`ie-paths-*`・`ie-pg.*` のディレクトリ。
- 全 feature の試験の 3 回、クラスタ管理の試験の 10 回、新規の試験の個別の実行、シンボリックリンク経由の実行、隔離したコピーでの修正前後の実行のすべてで、実行前と実行後の一覧は同じだった（共有メモリは既存の 1 件だけ、プロセスは 0、試験基盤のディレクトリは 0）。プロセスの一覧は、コマンドラインに `postgres`（実 PostgreSQL の試験バイナリを含む）、`ie`、観測プロセスの引数を含むものに絞った。すべての実行の後に、作業ツリーと隔離したコピーの `target` の下の試験バイナリ、`/bin/sh -c`、`sleep 0.1`、`head -c 1048576` をコマンドラインに含むプロセスも別に探し、0 件だった。
- `a_listing_past_its_limit_is_ended_and_reaped` の 2 つ目の場面で子が起動するプロセス（`/bin/sh` のサブシェルと `sleep 0.1`）は、パイプが閉じた後の最初の書き込みで終わる。上記の一覧の絞り込みには `/bin/sh`・`sleep` が入らないため、この試験を個別に実行した直後と 0.3 秒後・1 秒後に `ps` で別に確かめ、いずれも 0 件だった。

### R5 の変更ファイル

| ファイル | 変更 | 指摘 |
| --- | --- | --- |
| `tests/postgres/cluster.rs` | R4 の修正後からの差分で 445 行の追加、53 行の削除（試験基盤 158・44、試験 287・9）。`listed_key`・`segment_line`・`listing`（R4-N01）、`output_within`・`read_to_end_within`・`kill_and_reap`（R4-N02）、新規 4 試験と補助（`IPCS_HEAD`、`ipcs_line`、`ipcs_listed`）、`ipcs_output_is_read_strictly` の入力 | R4-N01、R4-N02 |
| 本記録、[開発・検証手順](development.md) | R5 の記録、macOS の `ipcs -m` の形式と観測の失敗の条件 | — |
| [詳細設計](phase-3.md)、[ロードマップ](roadmap.md)、[文書一覧](README.md)、[ルート README](../README.md) | 進捗の記載だけ | — |

**製品コードの同一性**: 43 ファイルの SHA-256 を、R5 の作業前と、修正・検証・文書の更新の後に計算した。43 ファイルすべてが一致した（ハッシュの一覧のファイル自体の SHA-256 は、前後とも `2649f0b756d3ea9c65239a64e60a1321cdf6abf7a288366df2cb1d14a45b3789`。R4 の記録の値と同じ）。`cluster.rs`・`docs/`・`README.md` 以外の追跡・未追跡の 67 ファイル（製品の 43 ファイルを含む）も、作業中に控えた指紋から変わっていない。作業後の `cluster.rs` の SHA-256 は `4f8e0bfc25c3cc08cd359738dc552a1f1a2ef8d235718b20cee3be177d2037ec`。依存関係、Migration、API・CLI の契約、PostgreSQL の設定、環境変数、OS の設定は変更していない。

### R5 の検証結果

環境: macOS 26.6.2（arm64）、Rust 1.100.1、PostgreSQL 18.7（Homebrew）。対象は作業ツリー（ベース `daf03af` + 未コミットの変更）。

| 検証 | コマンド | 結果 |
| --- | --- | --- |
| ビルド | `cargo build --locked --bin ie` | PASS |
| 書式 | `cargo fmt --all --check` | PASS（初回は新しいコードの書式差分で FAIL。差分は `cluster.rs` だけで、そのファイルだけを `rustfmt --edition 2024` で整形した後に PASS） |
| 静的検査 | `cargo clippy --locked --all-targets -- -D warnings` | PASS |
| 静的検査（全 feature） | `cargo clippy --locked --all-targets --all-features -- -D warnings` | PASS（初回の `cargo build --tests` で `unused_mut` の警告 1 件を直した後） |
| 通常試験 | `cargo test --locked` | PASS（96 件: 単体 85、CLI 11） |
| 全 feature 試験 | `cargo test --locked --all-features` を既定の並列度で連続 3 回 | PASS（各 236 件: 単体 85、CLI 11、実 PostgreSQL 140。別に子プロセスでの実行 3 回が各回 PASS）。所要 70・62・57 秒 |
| クラスタ管理の試験の繰り返し | `cargo test --locked --all-features --test postgres -- cluster::` を 10 回 | PASS（各 17 件） |
| 新規の回帰試験の個別の実行 | `-- --exact cluster::<名前>` で 4 件を 1 件ずつ | PASS（4 件） |
| シンボリックリンク経由 | `IE_TEST_SOCKET_DIR` を、スクラッチのディレクトリへのシンボリックリンク（`alias/link -> pg/sub`）にして、`base_paths_with_dot_dot_are_resolved_before_postgres_starts` と `cluster::` 全体を実行（R4 のレビューと同じ形） | PASS（1 件、17 件）。リンク先に何も残らない |
| 修正前後 | 隔離したコピー（上記） | 修正前は新規 4 件が FAIL、修正後は PASS |
| 資源 | 上記 | 各実行の前後で同じ |
| 空白 | `git diff --check`、未追跡 18 ファイルの行末の空白・CR・末尾の改行 | PASS |
| 製品コードの同一性 | 43 ファイルの SHA-256 | PASS（すべて一致） |
| Linux・Windows 実機・通常の Docker Compose・GitHub Actions | — | NOT RUN（指示により今回の必須の対象外） |

件数の数え方は R3・R4 と同じで、各テストバイナリの親の実行の `test result` 行（`0 filtered out`）だけを合計した（単体 85、`src/main.rs` 0、CLI 11、実 PostgreSQL 140、ドキュメント試験 0）。子プロセスでの実行（各回 3 回の `1 passed; 139 filtered out`）は含めない。観測プロセスの出力は `cargo test` の出力に現れない。実 PostgreSQL の 136 件から 140 件への増加は、R5 の新規 4 試験（`ipcs_listings_are_checked_whole`、`a_listing_with_a_diagnostic_is_an_error`、`a_listing_reads_both_of_its_pipes_at_once`、`a_listing_past_its_limit_is_ended_and_reaped`）である。クラスタ管理の試験の 13 件から 17 件への増加も同じ 4 件で、いずれも macOS 専用のため、Linux では対象にならない。

### R5 の未検証事項

- Linux・Windows・通常の Docker Compose・GitHub Actions での実行（NOT RUN）。R5 の変更は macOS 専用のコードだが、Linux・Windows でのコンパイルも確かめていない。R4 の未検証事項（Windows の全試験、Linux での Rust の試験など）は変わらない。
- Apple の `ipcs` のソースによる確認。ソースは取得できず、この版のバイナリの逆アセンブルと実際の出力で確かめた。（追記: R5 の限定独立レビューで、公開ソース `file_cmds-479/ipcs/ipcs.c` との一致を確認した。L1）
- 実際の `ipcs` が終了コード 0 で標準エラーに診断を出す場面。この版では列挙の失敗は `errx(1, …)` で終了コード 1 になるため再現できず、代わりのプログラム（`/bin/sh`）で確かめた。（追記: 公開ソースでも、`-m` の経路にこの場面はない）
- `poll` の EINTR、パイプの読み取りのエラー、`kill_and_reap` の kill・回収の失敗の経路。試験で起こす安全な手段がなく、試験していない。（追記: R5 の限定独立レビューで、隔離したコピーへの注入により確かめた。作業ツリーの試験には含まれず、自然に起きた場合の確認ではない）
- 実際の `ipcs` に一覧の途中の切断や ID の重複を起こさせること（試験は合成した出力で確かめた）。
- R5 の限定独立レビュー（未実施）。（追記: 2026-12-10 に実施。[R5 の限定独立レビューと macOS の検証の確定](#r5-の限定独立レビューと-macos-の検証の確定)）

### R5 の残存リスク

| リスク | 内容 |
| --- | --- |
| macOS の `ipcs` の形式 | 判定は macOS 26.6.2 の `/usr/bin/ipcs -m` の形式（MODE の 11 文字、`%08x` の小文字、終端の空行など）に依存する。macOS の更新で形式が変われば、試験は観測の失敗として落ちる。解放と誤判定する方向には倒れない |
| OWNER・GROUP | ユーザー名・グループ名に空白があると列の数が変わり、観測の失敗になる（失敗側） |
| 子が起動したプロセス | 子が起動したプロセスがパイプを持ち続けると、期限で読み取りを打ち切って観測の失敗にする。そのプロセスは試験プロセスの子ではないため止めない。パイプを閉じた後も書かずに動き続けるプロセスは、自分で終わるまで残る（`ipcs` は子プロセスを起動しない） |
| 試験の時間の条件 | `a_listing_past_its_limit_is_ended_and_reaped` は、500 ms の期限に対して 2 秒以内に戻ることを確かめる。負荷が非常に高い環境では誤って失敗し得る（全 feature の 3 回、クラスタ管理の 10 回では発生しなかった） |
| 回収の確認の `kill(pid, 0)` | 信号は送らない。回収の直後に同じ PID が別のプロセスに割り当てられると、試験が誤って失敗し得る（誤って合格する方向ではない） |
| R4 までの残存リスク | 変わらない（承認済みを含む） |

### R5 の Git の状態

- ブランチ `phase-3/auth`、HEAD は `daf03af4231f8ea701caf7c1580a25b207e1c55c`。
- 変更はすべて作業ツリーにある（追跡ファイルの変更 30、未追跡 18 ファイル、ステージ済み 0）。R5 で新たに変更の対象になったファイル・新規ファイルはない。add・commit・push・PR の作成・merge・reset・clean・stash はしていない（指示により禁止）。

### R5 の限定独立レビューへの引き継ぎ

指摘 R4-N01・R4-N02 は修正済みだが、このレビューの前は Resolved と確定しない。

重点:

1. R4-N01: `listed_key` が終端の空行の確認、全行の検証、全 ID の重複の検出の後にだけ答えること。`segment_line` の列・ID・key・MODE の制約が、上記の `ipcs` の形式の根拠に沿い、実際の正常な出力を拒否しないこと。`listing` の標準エラーの扱い。
2. R4-N02: `read_to_end_within` の `poll` の使い方（終わりに達したパイプを外す、EINTR、期限の切り上げ）と `unsafe` の根拠。期限が読み取りと終了待ちの両方にかかること。失敗・期限切れで `kill_and_reap` が所有する子だけを止めて回収し、元のエラーを保つこと。スレッドを作らないこと。
3. 試験: 新規 4 件が修正前の失敗を捉えること（上記の表）、`ipcs_output_is_read_strictly` の入力の変更が合格条件を弱めていないこと。

読む順:

1. [開発・検証手順](development.md) の共有メモリの節の macOS の行と、その後の段落
2. `tests/postgres/cluster.rs` の `ipcs_listing` → `listing` → `output_within` → `read_to_end_within` → `kill_and_reap` → `listed_key` → `segment_line`
3. 回帰試験（`ipcs_listings_are_checked_whole` → `a_listing_with_a_diagnostic_is_an_error` → `a_listing_reads_both_of_its_pipes_at_once` → `a_listing_past_its_limit_is_ended_and_reaped` → `ipcs_output_is_read_strictly`）

## R5 の限定独立レビューと macOS の検証の確定

2026-12-10 に、ユーザーの「Phase 3 R5 限定独立レビュー」の指示で、R5 の修正（R4-N01・R4-N02）の限定独立レビューを実施した。レビュー者は Claude Code（Claude Opus 5.5）で、R5 の修正をしたセッションとは別のセッションである。対象は作業ツリー（ベース `daf03af` + 未コミットの変更）で、R4 の限定独立レビューで保存したスナップショットからの差分（`tests/postgres/cluster.rs` と関連する文書）を中心に確かめた。レビューでは読み取り、隔離したコピーでの検証、報告だけを行い、製品コード・試験コード・文書を変えていない。この節と関連する文書の更新は、後述の承認の後に文書だけに対して行った。

環境: macOS 26.6.2（arm64）、Rust 1.100.1、PostgreSQL 18.7（Homebrew）。

### R5 の限定独立レビューの判定

| 指摘 | 判定 | 根拠 |
| --- | --- | --- |
| R4-N01 | Resolved | `listed_key` は、終端の空行（`\n\n`）を確かめ、見出しの後のすべての行を `segment_line` で確かめ、照会の対象に限らず全 ID の重複を検出した後にだけ答える。`listing` は、終了コード 0 でも標準エラーへの出力をエラーにする。行の形式の制約は、Apple の公開ソース・この環境のバイナリ・実際の出力に一致し、正常な出力を拒否しない。R4 の限定独立レビューのプローブの入力（照会の対象でない ID の重複、不正な行、終了コード 0 と診断）は、R4 では `Ok(None)`（解放済み）だったが、R5 ではすべてエラーになった |
| R4-N02 | Resolved | `read_to_end_within` は、呼び出したスレッド自身が `poll` で 2 本のパイプを待ち、終わりに達したパイプを poll の対象から外し、EINTR では残りの時間を計算し直す。期限は読み取りと終了待ちに共通である。失敗・期限切れでは、`kill_and_reap` が、試験プロセスだけが待機する未回収の子だけを止めて回収し、元のエラーを保つ。回収の失敗は注記を付けてエラーにする。回収済みの子には、std の `Child::kill` が信号を送らない。試験バイナリには、`waitpid(-1)`、SIGCHLD のハンドラ、tokio の process 機能がない |
| R3-N01 | Resolved | R4 の修正の観測の経路に残っていた R4-N01・R4-N02 が解消した。`an_attached_segment_is_not_taken_for_released`・`a_stuck_observer_is_killed_and_its_segment_detached` は、個別の実行と、クラスタ管理の試験の 3 回の実行で PASS |
| R3-N02 | Resolved | R4 で修正済み。R5 は該当するコード（`resolved`、`initialize_in`、`abandon_start` など）を変えていない。関連する 4 試験は 3 回とも PASS |

新たな指摘は Critical・High・Medium 0、Low 4（L1〜L4。下記の「L1〜L4 の扱い」）。

### ユーザーの承認（2026-12-10）

R5 の限定独立レビューの結果を受け、ユーザーが「Phase 3 — macOS 検証確定・Windows 実機検証への引き継ぎ」で次を承認した。

- R3-N01・R3-N02・R4-N01・R4-N02 を Resolved とする。
- macOS における製品コード・試験基盤の独立レビューを終える。
- R6 のコードの修正はしない。
- L1・L2 は文書だけを訂正する。L3・L4 は残存リスク・改善候補として記録し、対応を延期する。
- Windows の実機検証への引き継ぎを準備する。
- 今回の変更は文書の更新と引き継ぎの準備だけとする。製品コード、試験コード、Migration、`Cargo.toml`、`Cargo.lock`、CI の設定、公開 API・CLI の契約は変えない。過去のレビューの記録と検証の結果は残す。Phase 3 は **Implemented** のままとする。

### R5 の限定独立レビューの検証結果

| 検証 | 方法 | 結果 |
| --- | --- | --- |
| `ipcs -m` の形式の根拠 | Apple の公開ソース `file_cmds-479/ipcs/ipcs.c`、この環境の `/usr/bin/ipcs`（arm64e）の文字列と逆アセンブル、実際の出力（188 バイト、終了コード 0、標準エラー 0 バイト） | 一致（L1） |
| 製品コードの同一性 | 43 ファイルを、R3 の再レビューと R4 の限定独立レビューで保存したスナップショット（ファイルの一覧とファイルの複製）と直接比べた | PASS（43 ファイルすべて一致。一覧の SHA-256 は `2649f0b7…3789`） |
| R5 の変更の範囲 | R4 の限定独立レビューのスナップショットと比べた | `tests/postgres/cluster.rs` と文書 6 件（`README.md`、`docs/README.md`、`docs/development.md`、`docs/phase-3-record.md`、`docs/phase-3.md`、`docs/roadmap.md`）だけ |
| ビルド・書式・静的検査 | 作業ツリーと、隔離したコピーの新しい `target` で、`cargo build --locked --bin ie`、`cargo fmt --all --check`、`cargo clippy --locked --all-targets -- -D warnings`、同じく `--all-features` | PASS（警告 0）。作業ツリーの Clippy はキャッシュからすぐに終わったため、隔離したコピーの新しい `target` でも実行した |
| 通常試験 | `cargo test --locked`（作業ツリー、隔離したコピー） | PASS（96 件: 単体 85、`src/main.rs` 0、CLI 11、ドキュメント試験 0） |
| 全 feature 試験 | `cargo test --locked --all-features`（作業ツリー、隔離したコピー） | PASS（236 件: 上記に実 PostgreSQL の試験バイナリの 140 件を加えた件数。子プロセスでの実行の 3 回は含めない） |
| クラスタ管理の試験 | `cargo test --locked --all-features --test postgres -- cluster::` を 3 回 | PASS（各 17 件） |
| 個別の実行 | 新規の 4 試験、`an_attached_segment_is_not_taken_for_released`、`a_stuck_observer_is_killed_and_its_segment_detached`、`ipcs_output_is_read_strictly` を `--exact` で 1 件ずつ | PASS（7 件） |
| 修正前後 | 「修正前」は、R4 の `cluster.rs` に新規の 4 試験と補助関数をそのまま加え、専用の `target` でビルドしたもの | 修正前は 4 件とも FAIL、修正後は PASS（L2） |
| R4 の限定独立レビューのプローブの再生 | 保存されていたプローブの入力を R5 の実装に与えた | R4 で `Ok(None)` だった 3 種はすべてエラー。標準エラーに 1 MiB を書く子は 57 ms で成功 |
| 差分ファジング | 下記 | 判定の値の不一致 0 |
| 実際の `ipcs` | `ipcs_listing` を 50 回、`SharedMemory::state` | 既存の ID 57868293 は Present、存在しない ID は Removed |
| EINTR | 隔離したコピーで、何もしない SIGUSR1 のハンドラ（SA_RESTART なし）を設定し、試験のスレッドに約 200 µs ごとに信号を送った | poll の EINTR 2,111 回（信号 3,356 回）。両方のパイプに各 1 MiB を同時に書く子 5 回で全量を回収。期限 300 ms の 2 つの場面は 300.4 ms・300.1 ms で TimedOut |
| 読み取りのエラー・回収の失敗 | 隔離したコピーの `read_to_end_within`・`kill_and_reap` に注入用のフックを加えた | 読み取りのエラーは元のエラーのまま返り、子は回収された（動き続ける子、終了済みの子）。回収の失敗では、元のエラーの種別（TimedOut）と内容を保ち、「could not end …」の注記が付いた。注入で残した子は、自分の未回収の子であることを `waitpid(WNOHANG)` で確かめてから kill・回収した |
| 期限 | 期限 50 ms・100 ms・300 ms・1 s のそれぞれで、パイプを持って動き続ける子、パイプを閉じて動き続ける子、終わりなく書く子、終了した子の孫がパイプを持つ場合 | すべて TimedOut で、子は回収された。期限の超過は、読み取りの経路で最大 2 ms、終了待ちの経路で最大 20.6 ms（L3） |
| 出力の量 | 0・1・65,535・65,536・65,537 バイト、1 MiB、16 MiB を両方のパイプに同時に書く | 全量を欠損なく回収 |
| 終わったパイプの扱い | 標準出力を先に閉じ、標準エラーに 300 ms 書き続ける子 | poll は 8 回（閉じたパイプを poll し続けない） |
| 孫のプロセス | `a_listing_past_its_limit_is_ended_and_reaped` の実行中に、`ps` を約 90 ms ごとに観測 | 直接の子は期限で kill・回収された。孫（親が launchd に付け替わったサブシェル）は、パイプが閉じられた後の最初の書き込みで自分で終了した。試験は孫に信号を送っていない |
| 資源 | 各実行の前後の一覧（共有メモリ、セマフォ、メッセージキュー、プロセス、一時ディレクトリ）を比べた | 39 回の実行のすべてで前後が同じ。共有メモリは既存の 1 件（ID 57868293、key 0x03e8039b）だけ。既存のセマフォ 363 件と、OS の一時ディレクトリの既存の `.tmp*` 248 件は、件数・内容とも変わらない。対象のプロセスと `ie-*` の一時ディレクトリは 0。`ipcrm` は使っていない |
| 作業ツリー | 79 ファイルの SHA-256 と `git status` を、レビューの開始時と終了時に比べた | 同一 |
| 空白 | `git diff --check`、未追跡の 18 ファイルの行末の空白・CR・末尾の改行 | PASS |
| Linux・Windows・通常の Docker Compose・GitHub Actions | — | NOT RUN（今回の必須の対象外） |

**差分ファジング**: 隔離したコピーで、正常な一覧 5 種に 1〜3 回の変異（1 バイトの削除・挿入・置換、途中での切断、行の複製・削除・入れ替え、別の key での行の追加）を加えた 40 万件を、`listed_key` と、file_cmds-479 の C の書式（`"m %6d 0x%08x %s %8s %8s"` の桁揃えを含む）から独立に書いた厳密な判定器に与えた。

| 分類 | 件数 | 内容 |
| --- | --- | --- |
| 両方が受理し、答えが一致 | 40,072 | — |
| 両方が拒否 | 337,220 | — |
| 両方が受理し、答えが異なる | 0 | — |
| `listed_key` は受理し、判定器は拒否 | 22,497 | すべて、`listed_key` が読んだ内容を正規の書式に描き直すと、判定器が受理し、同じ答えになった。差は、見出しの 1 行目の `IPC status from ` より後の文字列、空白の量・種類、ID・OWNER・GROUP の桁揃え、OWNER・GROUP の名前だけである。`listed_key` はこれらを意図的に確かめない（[R5 R4-N01 `ipcs` の一覧の検証](#r5-r4-n01-ipcs-の一覧の検証)） |
| `listed_key` は拒否し、判定器は受理 | 211 | OWNER・GROUP の名前の中に CR・タブ・垂直タブを含む入力。判定器はこれらを名前の一部として扱ったが、`listed_key` は空白として列を分けるため、列の数が合わずにエラーになる。拒否は失敗側に倒れる。実際の名前はこれらの文字を含まない |

解放と誤判定する入力（判定器が拒否し、`listed_key` が描き直しても同じ答えにならない形で `None` を返す入力）はなかった。

**修正前の初回の結果の扱い**: 初回は、修正前と修正後のコピーで `target` を共有した。修正前のコピーの `cluster.rs` の更新時刻が既存のバイナリより古かったため、Cargo は再ビルドせず、修正後のバイナリを実行した。4 件とも PASS になったが、ログに修正前のコピーの `Compiling` がなかった。この結果は無効とし、修正前のコピーを専用の `target` でビルドし直して再実行した結果（4 件とも FAIL）を採用した。

**件数の注意**: 実 PostgreSQL の試験バイナリ（`tests/postgres.rs`、`postgres-tests` feature）の 140 件は試験バイナリの件数で、140 件すべてが実 PostgreSQL を起動するわけではない。たとえばクラスタ管理の試験の 17 件には、`ipcs` の出力の解析や子プロセスの出力の読み取りだけを確かめ、PostgreSQL を起動しない試験（`ipcs_listings_are_checked_whole` など）が含まれる。

**証跡**: レビュー作業の一時ディレクトリ `/private/tmp/claude-501/s/602289433054/scratchpad/r5/logs`。OS の再起動などで消え得るため、永続の保存先ではない。

### L1〜L4 の扱い

| 指摘 | 内容 | 対応（ユーザーの承認） |
| --- | --- | --- |
| L1（Low、文書） | R5 の記録は、Apple の `ipcs` のソースを取得できなかったとしていた。`ipcs` は file_cmds に含まれ、`file_cmds-479/ipcs/ipcs.c` は公開されている | 文書だけを訂正した。R5 の実装時の調査の記述は残し、独立レビューで確かめた事実を追記した（[R5 R4-N01 `ipcs` の一覧の検証](#r5-r4-n01-ipcs-の一覧の検証)、[R5 の未検証事項](#r5-の未検証事項)、[開発・検証手順](development.md) の共有メモリの節） |
| L2（Low、文書） | R5 の記録は、修正前の `ipcs_listings_are_checked_whole` が「照会の対象でない ID の重複が通る」ことで失敗するとしていた。独立レビューの再現では、その前の段で、見出しだけの一覧を `Ok(None)` と判定して失敗した | 文書だけを訂正した。R5 の実装時の観測は残し、独立レビューの再現の結果を区別して追記した（[R5 の修正前後](#r5-の修正前後)） |
| L3（Low、R5 の前から） | `wait_within` は 20 ms（`POLL_INTERVAL`）ごとに子の終了を確かめ、残りの時間に合わせて待機を短くしない。そのため、パイプを閉じて動き続ける子では、期限を最大で約 20 ms 超え得る（実測 20.6 ms）。期限切れで kill した後の `child.wait()` には期限がない | 残存リスクとして記録し、対応を延期した。R5 で新たに入った問題ではない。独立レビューでは完了を妨げないと判断した。ユーザーの承認により、今回のコードの修正の対象から外した |
| L4（Low、試験の精度） | `ipcs_output_is_read_strictly` の不正な入力の段は `is_err()` だけを確かめ、失敗の理由を確かめない | 試験の精度の改善候補として記録し、対応を延期した。合格条件は R4 から変わっておらず、既存の契約を弱めたものではない。独立レビューのプローブで、10 種のうち 8 種が意図した欠陥（見出し、行、ID の重複）で失敗し、残る 2 種（空の出力、無関係な 1 行）は終端の欠落で失敗することを確かめた。ユーザーの承認により、今回のコードの修正の対象から外した |

### R5 の限定独立レビュー後の残存リスク

| リスク | 内容 |
| --- | --- |
| 期限の精度（L3） | 期限は厳密な上限ではない。期限の超過は、実測で、読み取りの経路では数 ms、終了待ちの経路では約 20 ms だった。期限切れで kill した後の回収の待機には期限がなく、子が kill の後に終了しなければ戻らない（実測では起きていない） |
| 試験の精度（L4） | `ipcs_output_is_read_strictly` の不正な入力が、意図と異なる理由で失敗しても、この試験は気付かない。新規の `ipcs_listings_are_checked_whole` は、不正な行のエラーの内容を確かめる |
| 解析の寛容さ | `listed_key` は、空白の量・種類、ID・OWNER・GROUP の桁揃え、見出しの 1 行目の `IPC status from ` より後、OWNER・GROUP の名前を確かめない。差分ファジングでは、これらの差は答えを変えなかった |
| R5 までの残存リスク | 変わらない（[R5 の残存リスク](#r5-の残存リスク) と、それ以前の承認済みのもの） |

### R5 の限定独立レビュー後の未検証事項

- Windows の実機検証（[Windows の実機検証への引き継ぎ](#windows-の実機検証への引き継ぎ)）。R3〜R5 の変更のうち Windows のビルドに含まれるものは、コンパイルも確かめていない。2026-12-10 追記: その後 PASS。[Windows の実機検証](#windows-の実機検証)
- Ubuntu ネイティブでの Rust の試験、通常の Docker Compose、GitHub Actions（NOT RUN）。2026-12-10 追記: 通常の Docker Compose と GitHub Actions は、その後 PASS。Ubuntu ネイティブ実機は NOT RUN のまま、完了条件からの除外をユーザーが承認した。[最終検証と完了承認](#最終検証と完了承認)
- 実際の `ipcs` に、一覧の途中の切断や ID の重複を起こさせること。
- EINTR、読み取りのエラー、回収の失敗が自然に起きた場合（注入でだけ確かめた）。

## Windows の実機検証への引き継ぎ

macOS で独立レビューを終えた作業ツリーを、同じ内容のまま Windows の実機で検証する。2026-12-10 に、作業ツリーの状態とファイルの指紋を記録し、転送用のアーカイブをリポジトリの外に作った。作業ツリーの状態は、この節を含む文書の更新の後のものである。

### 引き継ぐスナップショット

| 項目 | 値 |
| --- | --- |
| ブランチ | `phase-3/auth` |
| HEAD | `daf03af4231f8ea701caf7c1580a25b207e1c55c`（Phase 2 の PR #4 のマージコミット。`origin/main` に含まれる） |
| ステージ済み | 0 ファイル |
| 対象のファイル | 79（追跡 61、うち変更 30。未追跡 18） |
| 追跡ファイルの変更（30） | `Cargo.lock`、`Cargo.toml`、`README.md`、`docs/README.md`、`docs/architecture.md`、`docs/development.md`、`docs/phase-2-record.md`、`docs/roadmap.md`、`src/api/mod.rs`、`src/cli/mod.rs`、`src/domain/connection.rs`、`src/domain/error.rs`、`src/domain/mod.rs`、`src/domain/tests.rs`、`src/domain/time.rs`、`src/lib.rs`、`src/main.rs`、`src/storage/migration.rs`、`src/storage/mod.rs`、`src/storage/store/connections.rs`、`src/storage/store/mod.rs`、`tests/cli.rs`、`tests/postgres.rs`、`tests/postgres/cluster.rs`、`tests/postgres/concurrency.rs`、`tests/postgres/migration.rs`、`tests/postgres/migration_cli.rs`、`tests/postgres/proxy.rs`、`tests/postgres/repository.rs`、`tests/postgres/support.rs` |
| 未追跡（18） | `docs/phase-3-record.md`、`docs/phase-3.md`、`migrations/0004_create_api_keys.sql`、`migrations/0005_create_api_key_permissions.sql`、`src/api/auth.rs`、`src/api/auth/tests.rs`、`src/cli/api_key.rs`、`src/cli/api_key/tests.rs`、`src/cli/tests.rs`、`src/domain/api_key.rs`、`src/security/mod.rs`、`src/security/tests.rs`、`src/storage/pooled.rs`、`src/storage/store/api_keys.rs`、`tests/postgres/api_key_cli.rs`、`tests/postgres/api_key_concurrency.rs`、`tests/postgres/api_keys.rs`、`tests/postgres/auth_http.rs` |

### 指紋の生成方法と対象範囲

- 対象: `git ls-files`（追跡）と `git ls-files --others --exclude-standard`（無視されていない未追跡）の和集合の 79 ファイル。`.git` と、`.gitignore` で無視される `target/` は含まない。この作業ツリーで無視されているのは `target/` だけである。
- 各ファイル: 内容のバイト列そのものの SHA-256。改行コードなどの変換はしない。パスはリポジトリのルートからの相対パスで、区切りは `/`。
- 一覧: 1 行に「SHA-256 の小文字の 16 進 64 桁、空白 2 つ、相対パス」（`shasum -a 256`・`sha256sum` の形式）を、パスのバイト順（`LC_ALL=C sort`）に並べ、各行を LF で終える。
- 区分の指紋: 区分ごとの一覧のテキストの SHA-256。

| 区分 | ファイル数 | 一覧の SHA-256 |
| --- | --- | --- |
| 製品（`src/` 36、`migrations/` 5、`Cargo.toml`、`Cargo.lock`） | 43 | `2649f0b756d3ea9c65239a64e60a1321cdf6abf7a288366df2cb1d14a45b3789` |
| 試験（`tests/`） | 16 | `9e0c557d1b8a21dbcdf8258a7c5602a2ab78655f0d8a1463903634a3682f241c` |
| 設定・規約（`.env.example`、`.gitattributes`、`.github/workflows/ci.yml`、`.gitignore`、`AGENTS.md`、`CLAUDE.md`、`build.rs`、`compose.yaml`、`rust-toolchain.toml`） | 9 | `7effd77635dca151da20696235f66f40ba49e3c6af485d66d03f7ef0ba5d318e` |
| 文書以外の全体（上の 3 区分） | 68 | `85da909f81cd5ca67105f8ac7e3e2b279ca6d6d93fc19900aff7a1ea4150460f` |
| 文書（`docs/` の 10 ファイル、`README.md`） | 11 | 転送用アーカイブの `MANIFEST.sha256` に記録する。文書は自分自身の指紋を含められないため |

- 製品 43 ファイルの一覧の指紋は R4・R5 の記録と同じ値で、R3 の再レビュー・R4 の限定独立レビューのスナップショットとも直接一致した。文書以外の 68 ファイルは、R5 の限定独立レビューの開始時から変わっていない。
- 改行コード: 79 ファイルはすべて LF で、CR を含むファイルはない。`.gitattributes` が LF を固定しているのは `migrations/*.sql` だけである。Windows で改行を変換するチェックアウト（`core.autocrlf=true`）をすると、ほかのファイルが CRLF になり、指紋が一致しなくなる。下記の手順では変換をしない。

### 文書以外の 68 ファイルの SHA-256

```text
d431a645eeacc1477e097cf17c9ee849852407095c9f0003eb90f1e5a0eccbae  .env.example
f4f44990cd327500de170d1114c471e16ebe0b29321c169c3d9b7f484764f8bc  .gitattributes
d3be8028a85a98876440a4ff430e3394c1f9155f1fc275693a2704f87c4958b8  .github/workflows/ci.yml
aea8ee5624d6700db3c730ae4e47497e75888a312f79f4f74432cea81f6076a5  .gitignore
c18a4adc428f4cd5ac2092a3d9759e6a4b6a4d768dbd97edce40707f7365878b  AGENTS.md
336cc4fbf19beaada7ccf9986414fa91851a8d7a07dfb3ccbe800a69eed0ab49  CLAUDE.md
7e4d10856799f65e96e1484b2ca0e2fb9fd1e07df1c60c332dc1a37f0dca5935  Cargo.lock
52ae696a03ac2defd225f0bb7d874676a014d0e2b2e3323f2c518ba4138e188d  Cargo.toml
6d6e7ec9d0e455c283b2bde178daff04cd4ed83ce71e2f9941fc46e7319e2ccc  build.rs
fd1fbc74ad2caf4980290d362ec8b2074fdbe66cc7890ef3347391a3e6903cbc  compose.yaml
f0e8652a4e33789f201961f2629d1f8e89ab1fb028ff77d00c9314c0555245a7  migrations/0001_create_connections.sql
85d3d50fd9b2b5a2b9f8be3c0d893053745a4fb69d14e57327692710522264df  migrations/0002_create_resource_states.sql
c69abe328f963d84bf3172de46a177b366447eff5f393335a8e7b32189d899f9  migrations/0003_create_todoist_tables.sql
e60c7901378d94dce92516f019d0a0dfcdf5bc2afaaa433776375fc334ef7198  migrations/0004_create_api_keys.sql
f8128b67e807e6371d112a257d11b5dd052b856fb6be708159c3cf4df2bf4848  migrations/0005_create_api_key_permissions.sql
7b16a1848c7f6d33fa6f19eb638f590069b46300c8e247c59802b858b4c48cf9  rust-toolchain.toml
06ef916528ecf6cadd67bcd40ba788950f9dc8c50568ca6a8f2951156fcd5c3f  src/api/auth.rs
6bd1101513052c60aa4406a36e5b6edb0aa115d5470f4a57689ad697f9399521  src/api/auth/tests.rs
c1c25dc7953d89ccb2c240da6c69907383c830abcafb5d4db6821e3b983e1a4a  src/api/mod.rs
58fc61cef5b23bfa406dd950cfaea4663b4fc7b782514d505958f2660d8e60e8  src/api/tests.rs
5bcd77a089b6b7413306357651cca87fa487a6ae4b5813dcdcd33c60702c911e  src/cli/api_key.rs
22c30e387571fa54a897e378e212ca8db4ff965615da82dd78f53c7e7c22ff1b  src/cli/api_key/tests.rs
1080bfea5b7214192e192f5c8ff5f665cdd24f94fc8535ffa28feb51da1e4458  src/cli/mod.rs
8bcbe98d4d9b1592a6d9e6d97bb2051fe70b7d799c199f0c494cc9b4244c7018  src/cli/tests.rs
eabd8b32a0ecec1a590ceba13ba5a6dc56c2effa7ed5472161100e254bbb52f5  src/config/mod.rs
675558284c6df66db7798b735b873cec85302c878e7f66d7840e0a5f0674558d  src/config/tests.rs
988fc94cf9c60bf1df7a9738011519e168f19a3ca38cf35d32a35b5a64bc678e  src/domain/api_key.rs
6270cb05db454e14999249c51cb6663a906ec38a54ea2e2fff51425176f9d325  src/domain/connection.rs
6420bc89b5f566b0ff2f306699fb7062e66ac2a99aeb5eee215426bf5b3cf1d4  src/domain/error.rs
3fcdc77031592b57c2f9b6b356c8e7abf47d29778f407c5ed349bad5053f67a0  src/domain/mod.rs
0c737ab858eb9ef30350ab3aa3de34012418a9fd7f3eef63c1ca22f6b5781709  src/domain/resource.rs
723fa5b42622b9d4468a406ed4fae8e3a71e7eeb39eb0a991344bfe732ce0036  src/domain/tests.rs
7aff625f1f0d7db1d06df3365a4be6cc71b004743539918275dd88495740dab8  src/domain/time.rs
629c8eed522a97876b7e5611069fc8d948ca4c76db273ebbe359ef8ebd6ff8c6  src/domain/todoist/due.rs
a45804fd4dc57aceb213faa0a1fbf769cc6fa1c20510e0071f7c330029d8f668  src/domain/todoist/mod.rs
581258c9a86d51cfb1239c3ffe85e5ac309561d4009bd186e491488eb22fc73f  src/domain/todoist/project.rs
ad4656e6b9be5f7fbf70abd9735314e6ffb1c443fb107096919ea28533f7b7c9  src/domain/todoist/task.rs
dffeb3aea0c98fecfa4d985eb11b7c2bd056b548c738a0397b48b9d3d37e45fe  src/lib.rs
c88eddeffb1e568496e2e9db86e2f1a667fa5e9cb61327593c78b219250ff1f4  src/main.rs
bf78c4626a33002a3b9ebcbcff3db1fa95e19f212a89716bf13ab0fad0864091  src/security/mod.rs
b80be636aa6e9c1cc863bc3dd3f38a1d72e93ddf88e03e2dd2998c24bb43f936  src/security/tests.rs
ebac04167ea006eaaa97c5c41c932a802a2bf28724553e836cee82473acb3d39  src/storage/commit.rs
2af6546f88ee9af5eaac73e06c0a26cc5b4163f323e28e8c50f48b27231a2f9f  src/storage/connection.rs
85d087fb190d4bbb59cd13b8c41f17bdd4ecdcccc06f046c21ba375bc10eb5a6  src/storage/migration.rs
91d5701cb8e0e4c9a0f00e18f965773489cf2e52d3686c954bc79399b6185dc2  src/storage/mod.rs
64d735b197590884d2f655ef321eeba59b28d1a61e97e286b4a5d333333a2272  src/storage/pooled.rs
191ab1d08fcb9b578bbc425e354b7d9448c7bf944dd98e2d64b80f043c4f5068  src/storage/store/api_keys.rs
6ff096a01b98dd0f0904b45fa8229d0b6d8a139f9bad14f874f058daffc5b315  src/storage/store/connections.rs
3b9bd529b368243aab6b9771f271ff5b7eab0da0205502cc2225dd4f61bcd0fc  src/storage/store/mod.rs
3c476104f4089122fd51245a5e5559257c29be43f4340ea1d4e6b75d758a0217  src/storage/store/resource_states.rs
e08b3edfed6fb816f7bec46a63d1c50924c9966a3e4ced4449c7d3f8e13a950b  src/storage/store/todoist_projects.rs
79a690bf45f191a5abd8ba3d765beaacff0f74e2dd6c35e2756dde56108fb558  src/storage/store/todoist_tasks.rs
6bc1e1d2636300c3f1ca0547ff0787611006561431361e7e11d08637aea7bf70  tests/cli.rs
bda8606250db99f6200e8136c523ea4f4b8fe534df0ed9164802526698b50559  tests/common/mod.rs
4ab700c7a94d097bfdd9ba58e538deb6e515dc9e777e48988ef24e2987a4df96  tests/postgres.rs
b22e5f3c9e1a4c73777e99b2454842b9603d85909e3af0ae24b3a4f32d2283c3  tests/postgres/api_key_cli.rs
3ac02ac13619b32f4e4889a9ef3b619d7ac270c0b31cb6d117a4a51da8844bd8  tests/postgres/api_key_concurrency.rs
2b4f3e865115ccfd7ed3ed50316ffca751dff232039e98877064c0334ac9731f  tests/postgres/api_keys.rs
691cc3ba24f358399c44d6a8954444fe47390866c95049598d7a448bb74a8ef0  tests/postgres/auth_http.rs
4f8e0bfc25c3cc08cd359738dc552a1f1a2ef8d235718b20cee3be177d2037ec  tests/postgres/cluster.rs
a434061e13f8cd0d3e8729e7a1f02ad163e956779026f5b00ddeb69cbe6cd1e7  tests/postgres/concurrency.rs
c5c04df4650ec709fbfb797b5ad417a0671cc5a4bce09887678e7baa9e1b27f1  tests/postgres/job.rs
5e654d4f43bc0704d4b67031698e0ed43112e23a03ee6e6a361e47efed3fed6d  tests/postgres/migration.rs
d63a5de7977979bca5de4808dac267acc68076a5e7928ed41a220cd96ab4ced0  tests/postgres/migration_cli.rs
d8321423185ad2d2b2564f3270a78ff8ddd0b51ccd9553939eb4711769152f66  tests/postgres/proxy.rs
31b579b75ffe6dbe98f7e7537198fed7ccc405b1d9effd1ffa64a2621ea4e4ff  tests/postgres/repository.rs
e78347a28c9294cfbc68ef0b1da6f7a389a08723de9e488261b4a57dede7bb64  tests/postgres/shutdown.rs
ee1abae7686956d183d5766159791819f4858b3bb8927caa24e5a15e4c707b11  tests/postgres/support.rs
```

### 転送用アーカイブ

| 項目 | 内容 |
| --- | --- |
| ファイル | `ie-phase3-r5-handoff-20261210.zip`。リポジトリの外（作業用の Mac の `~/ie-handoff/`）に置いた |
| アーカイブの指紋 | 同じディレクトリの `ie-phase3-r5-handoff-20261210.zip.sha256`。アーカイブはこの文書を含むため、この文書には書かない |
| 内容 | `ie-phase3-r5-handoff-20261210/integration-engine/` に 79 ファイル。同じフォルダに、`MANIFEST.sha256`（79 ファイルの一覧。上の形式）、`GIT-STATE.txt`（ブランチ、HEAD、変更・未追跡・ステージ済みのファイルの一覧、`git status`）、`verify-manifest.ps1`（照合用の PowerShell スクリプト） |
| 含まないもの | `.git`、`target/`、無視されるファイル（`.env` など）、ビルドの成果物、データベースの実体、認証情報。`.env.example` は最初のコミットから追跡されている例示用のファイルで、HEAD から変わっていない |

`verify-manifest.ps1` は、この環境に PowerShell がないため実行していない（NOT RUN）。`MANIFEST.sha256` の形式は、macOS の `shasum -a 256 -c` で照合できることを確かめた。

### Windows での手順

既存の Windows の作業ツリーには展開・上書きしない。すべて新しいディレクトリで行う。

1. アーカイブと `.zip.sha256` を Windows に移す。`(Get-FileHash -Algorithm SHA256 <アーカイブ>).Hash.ToLower()` が `.zip.sha256` の値と一致することを確かめる。
2. 新しいディレクトリに展開する: `Expand-Archive -LiteralPath <アーカイブ> -DestinationPath <展開先>`。
3. 別の新しいディレクトリに、改行を変換せずにリポジトリを複製し、HEAD を合わせる。複製元は `origin` か、既存のローカルの複製（読み取るだけ）とする。
   - `git clone -c core.autocrlf=false <複製元> <検証用ディレクトリ>`
   - `git -C <検証用ディレクトリ> switch -c phase-3/auth daf03af4231f8ea701caf7c1580a25b207e1c55c`
   - `git -C <検証用ディレクトリ> rev-parse HEAD` が `daf03af4231f8ea701caf7c1580a25b207e1c55c` であること。
4. 展開した 79 ファイルを検証用ディレクトリに重ねる: `robocopy <展開先>\ie-phase3-r5-handoff-20261210\integration-engine <検証用ディレクトリ> /E`。削除はしない。robocopy の終了コードは 0〜7 が成功である。
5. 照合する: `<展開先>\ie-phase3-r5-handoff-20261210\verify-manifest.ps1 -Root <検証用ディレクトリ>`。79 ファイルすべてが一致し、不足と余分なファイル（`.git`・`target` を除く）がないこと。スクリプトは、CRLF への変換だけによる差も不一致として数え、その旨を表示する。実行ポリシーでスクリプトが止まる場合は、そのプロセスに限って `powershell -NoProfile -ExecutionPolicy Bypass -File <スクリプト> -Root <検証用ディレクトリ>` で実行するか、Git Bash で `cd <検証用ディレクトリ> && sha256sum -c <MANIFEST.sha256 のパス>` を使う（`sha256sum -c` は余分なファイルを確かめない）。
6. `git -C <検証用ディレクトリ> status --short --untracked-files=all` が、追跡ファイルの変更 30（` M`）と未追跡 18（`??`）だけであること。`git -C <検証用ディレクトリ> diff --check` が PASS であること。
7. [開発・検証手順](development.md) に従って検証する。実行日、ブランチ・コミット・未コミットの差分の有無、OS・Rust・PostgreSQL のバージョン、コマンド、判定、件数、証跡を記録する。停止試験（`shutdown::`）は、ユーザーの通常の PowerShell から実行する（[Windows の停止試験の実行環境](development.md#windows-の停止試験の実行環境)）。

照合で差が見つかった場合は、改行コードの変換によるものを含め、差を無視して検証を進めない。差の内容（ファイル、期待と実際の SHA-256、CRLF だけの差か）を記録して報告する。

### Windows で重点的に確かめる事項

1. Windows ネイティブでのコンパイル（`cargo build --locked --bin ie`、`cargo clippy --locked --all-targets -- -D warnings`、同じく `--all-features`）。R3〜R5 の変更のうち Windows のビルドに含まれるものは、まだコンパイルも確かめていない。
2. 通常の試験と全 feature の試験。件数は OS 固有の試験によって変わるため、macOS の 96 件・236 件を固定の合格条件にしない。各テストバイナリの親の `test result` 行（`0 filtered out`）で数え、子プロセスでの実行は別に記録し、実行された試験の一覧を残す。macOS 専用・Unix 専用の試験（`ipcs` の解析、共有メモリの観測など）は Windows では対象外となる。
3. 実 PostgreSQL での認証・認可・トランザクションの試験（`api_keys`、`api_key_cli`、`api_key_concurrency`、`auth_http`、`concurrency`、`repository` など）。
4. Job Object による所有権の管理（`tests/postgres/cluster.rs` の `start_in_job`・`replace_job`、`tests/postgres/job.rs`）。
5. `TerminateJobObject` の実際の分岐（`tests/postgres/job.rs`）と、強制終了の後の所有プロセスの回収: `a_killed_postmaster_has_its_remaining_processes_reclaimed_by_its_job`、`a_failed_launch_reclaims_its_child_and_the_next_launch_owns_its_processes`、`a_failed_job_creation_spawns_no_child`、`unconfirmed_cleanup_keeps_the_test_directories`（[R3 Windows の追加検証](#r3-windows-の追加検証)）。
6. 無関係なプロセスを止めないこと: `stale_pid_file_cannot_stop_another_owned_test_cluster`、`normal_stop_reaps_cluster_before_removing_files`、witness のプロセスが動き続けること。
7. 残留がないこと: 全 feature の試験の前後に、試験の Job、`postgres.exe`、`ie.exe`、一時クラスタのディレクトリ（`ie-test-pg-*` など）の一覧を比べる。
8. Windows 固有のパスの処理: `resolved`（Windows では `std::path::absolute`。`\\?\` を付けない）、`IE_TEST_SOCKET_DIR`、`..` を含む基点（`base_paths_with_dot_dot_are_resolved_before_postgres_starts`、`an_unresolvable_base_path_fails_before_anything_is_created`）。
9. macOS で検証した製品コードとの同一性: 上の手順の照合（79 ファイル）と、製品 43 ファイルの一覧の指紋 `2649f0b7…3789`。

Ubuntu ネイティブ、通常の Docker Compose、GitHub Actions での検証は、引き続き NOT RUN である。

2026-12-10 追記: 上記は引き継ぎの時点の状態である。Windows の実機検証、通常の Docker Compose、GitHub Actions の結果は [最終検証と完了承認](#最終検証と完了承認) を参照する。

## 最終検証と完了承認

2026-12-10 に、ユーザーの「Phase 3 — 最終完了記録」の指示で、Windows 実機・Docker Compose 実機・GitHub Actions の検証結果と、Phase 3 の完了承認を記録した。この節の更新は文書だけに対して行い、製品コード・試験コード・設定は変えていない。前の各節にある NOT RUN の記述は、それぞれの時点の記録として残す。

### 完了承認（2026-12-10）

ユーザーが次を承認した。

- Phase 3 の最終完了。Phase 3 の状態を **Completed** にする。
- W-1 の対応の延期（[完了時の残存リスクと改善候補](#完了時の残存リスクと改善候補)）。
- Ubuntu ネイティブ実機検証を完了条件から除外すること。
- 製品・試験コードの追加の修正はしない。

主要コードの理解と総合復習は、ユーザーが完了した。独立レビュー R1〜R5 は完了している（[承認と進捗](#承認と進捗)）。Phase 4 は未着手のままとし、設計・実装を開始しない。

### 検証対象

| 項目 | 値 |
| --- | --- |
| ブランチ | `phase-3/auth` |
| コミット | `23fdef3713883222136cfe161b1ad55f4fedeb8d`（wip: implement API key authentication and authorization、2026-12-10 21:29 +0900。親は `daf03af`） |
| コードの同一性 | このコミットの製品 43・試験 16・設定 9 ファイルの一覧の指紋は、[Windows の実機検証への引き継ぎ](#指紋の生成方法と対象範囲) の値と一致する（[文書の最終更新と照合](#文書の最終更新と照合)） |

### 最終検証結果

| 項目 | 結果 |
| --- | --- |
| R1〜R5 の独立レビュー | 完了 |
| 主要コードの理解・総合復習 | 完了 |
| macOS の通常試験 | PASS（96 件。[R5 の限定独立レビューの検証結果](#r5-の限定独立レビューの検証結果)） |
| macOS の全 feature 試験 | PASS（236 件） |
| Windows の通常試験 | PASS（95 件） |
| Windows の全 feature 試験 | PASS（229 件。内部の補助の試験 1 件は ignored） |
| Windows の全 feature 試験の反復 | PASS（3 回） |
| Windows のクラスタ管理の試験 | PASS（10 件 × 10 回） |
| ユーザーの通常の PowerShell | PASS |
| `TerminateJobObject` の実際の分岐 | 確認済み（[Windows の実機検証](#windows-の実機検証)） |
| Docker Compose の実機検証 | PASS（62 項目） |
| Ubuntu の CI での PostgreSQL の試験 | PASS（134 件） |
| GitHub Actions | PASS（全 4 ジョブが成功） |
| Ubuntu ネイティブ実機 | NOT RUN。完了条件からの除外をユーザーが承認 |

件数は各テストバイナリの親の `test result` 行で数え、試験が子プロセスとして試験バイナリを起動した再実行は件数に加えない（[開発・検証手順](development.md#独立レビューと実機検証)）。Windows の件数は OS 固有の試験の有無で macOS と異なる。

### Windows の実機検証

ユーザーが提出した検証報告に基づいて記録する。

| 項目 | 結果 |
| --- | --- |
| macOS とのファイルの同一性 | 改行を変換しない LF の検証用の複製で、製品 43・試験 16・設定 9 の計 68 ファイルが macOS と一致した |
| 元の作業ツリーの CRLF | 元の Windows の作業ツリーのファイルは CRLF だった。Git の改行の変換の設定による環境の差で、コードの差ではない（E-1） |
| `TerminateJobObject` の実際の分岐 | 15 回の実行で、明示的な停止の経路で通過 8 回、Drop の経路で通過 12 回、いずれかの経路で通過 13 回 |
| 無関係なプロセス | 試験が所有していない witness のプロセスを誤って止めなかった |
| 資源の残留 | 最終的に、新たに残った資源はなかった |
| ユーザーの通常の PowerShell | 停止試験 3 件と全 feature の試験 229 件が PASS |
| 文書 11 ファイルの `MANIFEST.sha256` との照合 | NOT RUN |

### Docker Compose の実機検証

ユーザーが提出した検証報告に基づいて、62 項目の結果を記録する。最終的に 62 項目すべてが PASS した。主な確認項目は次のとおり。

- Migration 0001〜0005 の適用と、再実行で何も変更しないこと。
- API キーの管理と権限の管理。
- `/health`・`/ready`。
- DB の停止時の動作と、DB の再起動後の復旧。
- Volume の永続性。
- SIGINT・SIGTERM による正常停止。
- 秘密情報が漏れないこと。
- 検証専用の資源の後片付け。

初回の実行では 3 項目が FAIL した。原因は検証スクリプトの判定の誤りで、製品の不具合ではない。スクリプトを修正し、62 項目すべてを再実行して PASS した。初回の FAIL は記録として残す。

接続の登録は Phase 5 の範囲で未実装のため、権限の検証に使う接続は、検証専用の DB に SQL で直接作成した。

### GitHub Actions の検証

R5 の限定独立レビューまでの記録では、push していないため NOT RUN としていた。その後、WIP コミットの push で CI が実行され、全ジョブが成功した。

| 項目 | 値 |
| --- | --- |
| Run | <https://github.com/toppoun/integration-engine/actions/runs/48546523286> |
| 対象コミット | `23fdef3713883222136cfe161b1ad55f4fedeb8d` |
| Rust checks (ubuntu-24.04) | 成功 |
| Rust checks (macos-latest) | 成功 |
| Rust checks (windows-latest) | 成功 |
| PostgreSQL integration and process tests (Ubuntu) | 成功。PostgreSQL 18.7、134 passed、0 failed、0 ignored。子プロセスでの再実行 3 件は件数に含めない。[Job](https://github.com/toppoun/integration-engine/actions/runs/48546523286/job/149152020700) |

結果はユーザーの報告に基づく。この記録の作成環境では GitHub CLI が認証されていないため、Run の画面と API は確認していない。ローカルの `origin/phase-3/auth` が上記のコミットを指すことは Git で確認した。

### 完了時の残存リスクと改善候補

次は完了を妨げない。いずれもユーザーの承認により、対応を延期する。

| 項目 | 内容 |
| --- | --- |
| L3（Low） | 試験基盤の待機の期限は厳密な上限ではない（[L1〜L4 の扱い](#l1l4-の扱い)） |
| L4（Low） | `ipcs_output_is_read_strictly` は不正な入力のエラーの理由を確かめない（[L1〜L4 の扱い](#l1l4-の扱い)） |
| W-1 | Job Object の試験は、PASS しただけでは `TerminateJobObject` の実際の分岐を通ったことを保証しない。15 回の実行のうち 2 回は、どちらの経路でも分岐を通らなかった |

E-1（Windows の作業ツリーの CRLF）は、Git の改行の変換の設定による環境の差として記録する。コードの差ではなく、残存リスクとしては扱わない。

これまでの各節で記録し、承認された残存リスクは変わらない（[R5 の限定独立レビュー後の残存リスク](#r5-の限定独立レビュー後の残存リスク) と、それ以前のもの）。

### 完了時の未検証事項

次は実施していない。PASS として扱わない。

- Ubuntu ネイティブ実機での検証（NOT RUN。完了条件からの除外を承認済み）。
- Ubuntu 上の Docker Engine での検証（NOT RUN）。
- 別の端末からの LAN の到達性の確認（NOT RUN）。
- Windows での文書 11 ファイルの `MANIFEST.sha256` との照合（NOT RUN）。
- [R5 の限定独立レビュー後の未検証事項](#r5-の限定独立レビュー後の未検証事項) のうち、実際の `ipcs` での一覧の切断・ID の重複、自然に起きた EINTR・読み取りのエラー・回収の失敗。

### 文書の最終更新と照合

更新した文書は `README.md`、`docs/README.md`、`docs/roadmap.md`、`docs/phase-3.md`、`docs/phase-3-record.md`、`docs/development.md` の 6 件と、Phase 3 の状態の記述が古かった `docs/architecture.md`（ユーザーの承認により修正）の計 7 件で、過去の設計判断、修正の履歴、独立レビューの記録は削除していない。コードを変えていないため、実機の試験は再実行していない。

| 確認 | 結果 |
| --- | --- |
| 製品 43 ファイルの一覧の指紋 | 不変（`2649f0b756d3ea9c65239a64e60a1321cdf6abf7a288366df2cb1d14a45b3789`） |
| 試験 16 ファイルの一覧の指紋 | 不変（`9e0c557d1b8a21dbcdf8258a7c5602a2ab78655f0d8a1463903634a3682f241c`） |
| 設定 9 ファイルの一覧の指紋 | 不変（`7effd77635dca151da20696235f66f40ba49e3c6af485d66d03f7ef0ba5d318e`） |
| 文書以外の 68 ファイルの一覧の指紋 | 不変（`85da909f81cd5ca67105f8ac7e3e2b279ca6d6d93fc19900aff7a1ea4150460f`） |
| 変更の範囲 | 上記の文書 7 件だけ |
| `git diff --check` | PASS |
| 秘密情報 | 追加なし |

指紋は [指紋の生成方法と対象範囲](#指紋の生成方法と対象範囲) と同じ方法で、文書の更新の前と後に計算した。

### 完了時の Git の状態

- ブランチ `phase-3/auth`、HEAD `23fdef3713883222136cfe161b1ad55f4fedeb8d`（`origin/phase-3/auth` と同じ）。
- 最終完了記録の文書更新（上記の 7 件）は未コミットで、ステージしていない。
- コミット、push、PR 作成、マージはユーザーが行う。

#### main へのマージ（2026-12-11 追記）

上記は 2026-12-10 の完了記録の時点の状態である。その後、最終完了記録の文書更新を `24a56b3080bad70903ff4c3a3d1d3f6de9de0f9b`（docs: finalize authentication and authorization verification、2026-12-10 22:27 +0900、親は `23fdef3`）として `phase-3/auth` にコミットし、PR #5 で `main` にマージした。マージコミットは `ccebd980d00fcdca6e02f917a42025be245b5faa`（2026-12-10 22:35 +0900、親は `daf03af4231f8ea701caf7c1580a25b207e1c55c` と `24a56b3`）。Phase 4 はこのコミットを設計照合の基準とする。

PR の番号とマージ済みであることはユーザーの指示（2026-12-11）に基づく。コミットの親子関係と `origin/main` が同コミットを指すことは、2026-12-11 にローカルの Git で確認した。GitHub CLI が使えない環境のため、PR の画面は確認していない。[PR #5](https://github.com/toppoun/integration-engine/pull/5) · [Phase 4 の詳細仕様](phase-4.md)

### 後続 Phase への引き継ぎ

後続 Phase に引き継ぐ事項は [詳細設計の 11 節](phase-3.md#11-後続-phase-への引き継ぎ) と [ロードマップ](roadmap.md#phase-3-の完了と引き継ぎ) のとおりで、変更はない。Phase 4 は未着手である。
