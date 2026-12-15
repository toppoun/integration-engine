# Phase 4 — HTTP 通信基盤・Todoist Provider 詳細仕様

文書の状態は **Approved**（2026-12-11、P-15 の承認。最終レビュー指摘 F-1〜F-4 を反映して確定）。本書は次の 3 つを、Phase 0〜3 の承認済み契約、基準コミットのコード、[事前調査](phase-4-research.md) と照合して詳細仕様にまとめた。
- 2026-12-11 にユーザーが示した Phase 4 の主要な設計判断
- 追加判断 P-1〜P-14、Q-1〜Q-13、N-1〜N-3、4B の実装中の追加判断 B4-1〜B4-6
- レビュー指摘 R-1〜R-8、再レビュー指摘 R2-1〜R2-5、最終レビュー指摘 F-1〜F-4

2026-12-11 にユーザーが P-15（本書の［案］全体）を承認し、F-1〜F-4 の反映と Phase 4A の実装開始を指示した。設計承認・実装開始の指示・検証の記録は [Phase 4 の記録](phase-4-record.md) に残す。

同日、Phase 4A の独立レビューの指摘（H1・M1・M2・L1・L2・L3）への対応として、承認済みの契約を変えずに、試行の期限の扱いと保証範囲（H1）、試験項目、実装時に見つかった事実の訂正・記録（A-1〜A-3）を反映した（[16.A 節](#16a-4a-の独立レビューへの対応2026-12-11)）。続く独立再レビュー R2 の指摘（R2-H1・R2-M1・R2-L1）への対応として、期限による採否と取得済みの情報の記録を分け、保証範囲の記述を正確にした（[16.B 節](#16b-4a-の独立再レビュー-r2-への対応2026-12-11)）。ユーザーは R2 の修正方針・`Timed<T>`・期限の保証の明確化を承認し、期限の後に得た応答の再試行の判定を既存の契約と一致させる追加修正を指示した（[16.C 節](#16c-r2-対応後の追加修正2026-12-11)）。追加修正で報告した B-1 は、選択肢 (b)（`StopReason::NonRetryableStatus` の追加）を採用した（[16.D 節](#16d-b-1-の対応2026-12-11)）。独立再レビュー R3 の Low 1 件（文書の記述差）に対応し、3.1 節の `last_status` と 10.2 節の期限をまたいだ結果の記述を訂正した（[16.E 節](#16e-独立再レビュー-r3-の-low-への対応2026-12-11)）。

2026-12-15、Phase 4B の実装中に報告した B4-1〜B4-6 のうち、ユーザーが B4-1〜B4-4 の判断を承認した。Fixed の `due.date` の区切り（B4-1）、個人用 Project の `folder_id`（B4-2）、`DomainError` の列挙子の追加（B4-3）を明記し、未知の属性の読み飛ばしに関する事実を serde_json 1.0.154 のソースと試験に基づいて訂正した（B4-4）。B4-5・B4-6 は記録だけで、契約は変えていない（[16.F 節](#16f-4b-の追加判断-b4-1b4-6-の反映2026-12-15)）。同日、4B の独立レビュー R1 の Low 3 件（R1-N01〜N03）への対応をユーザーが承認した。未知の属性の読み飛ばしのヒープの見積もりを訂正し（N01）、ページの最上位の属性の重複の分類を明記し（N02）、`LabelBudget` の消費を引数のない `accept()` に改めた（N03、案 (b)）（[16.G 節](#16g-4b-の独立レビュー-r1-への対応2026-12-15)）。独立再レビュー R2 の前に、ユーザーの承認を受けて、R1 の報告の計測値を追記し、7.4 節の `todoist.invalid_json` の深さの記述を訂正し、serde 1.0.229 の yanked への対応を 4B の完了後・4C の開始前の依存関係の保守に回した（[16.H 節](#16h-4b-の-r2-前の文書の最終修正2026-12-15)）。

| 項目 | 内容 |
| --- | --- |
| 基準コミット | `main` の `ccebd980d00fcdca6e02f917a42025be245b5faa`（PR #5 のマージコミット、2026-12-10） |
| 事前調査 | [phase-4-research.md](phase-4-research.md)（調査記録。本書の承認済み事項が調査の推奨案に優先する） |
| 継承する契約 | [AGENTS.md](../AGENTS.md)、[architecture.md](architecture.md)、[Phase 2 の詳細設計](phase-2.md)、[Phase 3 の詳細設計](phase-3.md) |
| 対象 | Transport（HTTP 通信、期限、再試行、レート制限、同時通信数、本文サイズ、通信エラー）、外部アクセストークンの秘密型、HTTP の Config、Todoist Provider（Projects・アクティブな Tasks の取得、ページング、DTO、Domain 変換、サービス固有エラー） |
| 対象外 | OAuth・認証情報の暗号化保存・接続管理（Phase 5）、Refresh の制御・DB 保存・取得処理の受付と同時実行数・メモリ予算（Phase 6）、業務 HTTP API・CLI（Phase 7）、実 Todoist アカウントでの試験（Phase 8）、Notion・GitHub Provider、Webhook・定期 Polling |

## 0. 表記

| 表記 | 意味 |
| --- | --- |
| **［承認］** | 2026-12-11 の主要な設計判断、または Phase 0〜3 の承認済み契約 |
| **［承認 P-n］・［承認 Q-n］・［承認 N-n］** | 追加判断 P-1〜P-14・Q-1〜Q-13・N-1〜N-3 |
| **［案］** | 承認済み事項を実現するための本書の詳細案。根拠を併記する。2026-12-11 に P-15 で承認済み（F-1〜F-4 の反映を含む） |
| **［事実］** | 公式資料・公開パッケージのソースで確認した事実。出典は 15 章と事前調査 |
| **保証** | IE の実装が常に満たし、試験の合格基準とする事項 |
| **観測** | IE が制御できず、負荷試験などで測定・記録するだけの事項 |

変更点は [16 章](#16-変更履歴) に、承認済み 30 項目の反映先は [17 章](#17-承認済み事項の反映先) にまとめる。

## 1. 承認済み事項

### 1.1 主要な設計判断（2026-12-11）

| 区分 | 承認済み事項 | 本書の章 |
| --- | --- | --- |
| 責務 | Transport は HTTP 通信、期限、再試行、レート制限、本文サイズ制限、通信エラー。Provider はサービス固有の URL、パラメータ、ページング、DTO、Domain 変換、サービス固有エラー。両者は具体型で、共通 trait を作らない。Provider は Storage を呼ばない。Domain は外部 API・HTTP ライブラリから独立 | 2 |
| HTTP Client | プロセスで 1 つの reqwest Client を共有し、reqwest 内部の Arc と接続プールを使う。トークンは Client・Provider に保持させず要求ごとに設定。reqwest 0.13.5、`default-features = false`、rustls + aws-lc-rs + platform verifier。TLS 証明書・ホスト名の検証を無効化しない。本番は HTTPS のみ。`no_proxy()`。自動リダイレクト無効。HTTP/1.1 のみ | 3.2 |
| タイムアウト | 接続 10 秒、1 試行 30 秒（接続から本文読み取り完了まで）、1 リソースの取得全体は暫定 300 秒。単調増加時計の Instant。呼び出し側が絶対期限を渡す。各試行の期限は 30 秒と残り時間の短い方。全体の期限は待機・レート制限・リトライ・全ページの取得と検証を含む。残り時間がなければ通信しない | 3.4 |
| リトライ | 読み取り専用 GET、ページ単位で初回を含め最大 3 試行、通常の待機 1 秒・2 秒。対象は一時的な接続失敗、通信タイムアウト、応答途中の切断、429・500・502・503・504。認証失敗、権限不足、要求不正、TLS 証明書検証失敗、JSON 不正、本文サイズ超過などは対象外。`Retry-After` は秒数と HTTP 日付に対応し、通常の待機と大きい方を採用。60 秒超または残り時間不足なら打ち切る。待機を短縮しない。Transport が一元管理し、reqwest の自動再試行は可能な範囲で無効化し、下位の内部再送と試行回数の定義を明記する | 3.5〜3.6、3.11 |
| レート制限 | Connection ID ごとの Token Bucket、毎秒 1 トークン、最大 5、HTTP 試行ごとに 1 消費（再試行も消費）、メモリで管理。数値は Todoist の公式制限ではなく IE 独自の暫定値 | 3.7 |
| 同時通信数 | IE 全体の同時 HTTP 通信数を Config で変更可能にし、Semaphore で制御。リトライ待機中に通信枠を占有しない | 3.8、5 |
| 資源管理 | 正常本文 32 MiB、エラー本文 64 KiB、1 リソースの累積本文 128 MiB、最大 100,000 件、最大 1,000 ページ、1 ページ 200 件。内部定数で Config 化しない。`Content-Length` と逐次読み取りの両方で制限。上限内で完了できなければ取得失敗で、途中のデータを成功として返さない。HTTP の同時通信数と取得処理全体の同時実行数を区別し、後者とメモリ予算は Phase 6 | 3.9、6.6 |
| 外部アクセストークン | Security の秘密型。呼び出しごとに参照を渡す。`Debug` はマスク、`Display`・`Clone`・`Serialize` なし、所有する秘密メモリは破棄時にゼロ化。ヘッダーは Sensitive。ログ・エラーに原文を含めない。HTTP スタック内のコピーの消去は保証しない | 4 |
| エラー | `TransportError` と `TodoistError` を分離、`thiserror`、安定したコードと固定メッセージ。ステータス、既知の安全な外部エラー識別子、通信時間、試行回数を記録可能。生の reqwest エラー、外部エラー本文、URL 全体、カーソル、トークンを公開・記録しない。source chain・`Debug` からの漏洩にも注意。`resource_states` への保存は Phase 6 | 7 |
| DTO と Domain | Provider 内の非公開 serde DTO で構造・型・存在を検証し、Domain の生成関数で意味を検証。所有権の移動でコピーを避ける。必須の欠損、許容されない null、型不一致、既知属性の重複を拒否。欠損と null を必要な箇所で区別。Phase 2 の欠損例外を維持。暗黙の型変換・根拠のない既定値の補完をしない。未知フィールドは無視 | 6.4、6.5 |
| 日時 | Date は日付のみ、Floating はオフセットなし、Fixed の `due.date` は UTC の `Z` 形式のみ。Phase 3 のマイクロ秒精度の契約（小数秒 10 桁以上、マイクロ秒未満の非ゼロ部分、閏秒、範囲外を拒否、丸め・切り捨てなし）。タイムゾーン名は空でない文字列として保持し、IANA 名と照合せず chrono-tz を追加しない。共通 RFC 3339 パーサーのオフセット許容契約は変更しない | 6.5 |
| ページング | `GET /api/v1/projects`・`GET /api/v1/tasks`、絞り込みなし、`limit=200`、逐次、初回は `cursor` 省略、明示的な `null` だけで終了。カーソルは非空の不透明な文字列として適切に URL エンコードしてそのまま渡す。欠損・空文字・型不一致・循環を拒否。ページ内・ページ間の重複 ID を拒否し、専用コードで識別。取りこぼしを検出できない残存リスクを明記。全ページの取得・検証の成功時だけ結果を返し、途中失敗では破棄 | 6.2、6.3 |
| 試験 | 新規のモック用依存は原則追加しない。Axum・Tokio・socket2、生 TCP、Tokio の仮想時間。差し替えは `cfg(test)` に限定し、本番ビルドに試験専用の入口を含めない。3 OS の通常 CI。実 Todoist アカウントは Phase 8 | 10 |
| 依存・配置 | reqwest を追加、serde_json を通常依存へ、httpdate・url は必要に応じて直接依存。その他は理由を示して承認を求める。User-Agent は `integration-engine/<Cargo パッケージバージョン>` で、ユーザー名・Connection ID を含めない。`src/transport`、`src/providers/todoist`、`src/security` を基本とする | 2、3.2 |

### 1.2 追加判断（P-1〜P-14）

| ID | 決定 | 本書の章 |
| --- | --- | --- |
| P-1 | 300 秒・毎秒 1 トークン・バースト 5・最大 100,000 件・1,000 ページを維持する。安全上限と実効上限は独立。Phase 6 で見直す | 6.6、9 |
| P-2 | hyper を直接依存化し、エラーの識別に限定して使う | 2.3、3.5 |
| P-3 | DNS エラーは再試行しない | 3.5 |
| P-4 | 不正・曖昧・重複した `Retry-After` は再試行せず取得を打ち切る | 3.6 |
| P-5 | 503 の待機は要求単位とし、Connection 全体のクールダウンにしない | 3.7.4 |
| P-6 | Transport 独自の待機件数の上限は設けない。Phase 6 の取得処理の受付・同時実行数・メモリ予算で制限する。待機の期限は維持する | 3.7.6 |
| P-7 | `IE_HTTP_MAX_CONCURRENT_REQUESTS` は既定 16、範囲 1〜128。起動時に検証し、再起動で反映する。負荷試験の後に再評価する | 5 |
| P-8 | Client の `serve` への組み込みは Phase 6。Phase 4 は Config・生成処理・試験まで | 5 |
| P-9 | 管理者向けログに Connection ID を記録する。`event_id` や外部サービス固有の ID は記録しない | 8 |
| P-10 | serde_path_to_error を直接依存化する。既知のフィールド名と配列インデックスに限った安全なエラー位置を記録する | 6.4、7.2 |
| P-11 | rcgen・tokio-rustls を dev-dependency に追加し、動的に生成した証明書による TLS の自動試験を採用する | 10.4 |
| P-12 | rustls を直接依存化する。確実に識別できる TLS 障害は `transport.tls_error` とし、再試行しない | 3.5 |
| P-13 | JSON 解析・Domain 変換は非同期タスク内で直接実行する。`spawn_blocking` は実測で問題が確認された場合に再検討する | 6.7 |
| P-14 | 設計上の不変条件を必須の合格基準とする。性能の数値基準は初回測定の後に決める | 10.5 |

### 1.3 追加判断（Q-1〜Q-13）

| ID | 決定 | 本書の章 |
| --- | --- | --- |
| Q-1 | 429 の `Retry-After` が欠損・不正・曖昧な場合、Connection 全体に 60 秒のクールダウンを設定する | 3.6、3.7.4 |
| Q-2 | クールダウンの終了時は最大 1 トークンから再開する。その後は毎秒 1 トークン、最大 5 まで補充する | 3.7.4 |
| Q-3 | Connection ごとに FIFO の送信許可の順序を設ける。通信中は順序用の Mutex を保持しない | 3.7.3 |
| Q-4 | レート制限の状態数の上限は 65,536 件。安全に回収できない場合は新しい状態の作成を拒否する | 3.7.5 |
| Q-5 | 正常な数値形式でも表現可能な時刻の範囲を超える `Retry-After` は `UntilRestart` として扱う | 3.6、3.7.4 |
| Q-6 | カーソルは 1,024 バイト、エンコード後の URL 全体は 4,096 バイトを上限とする | 6.2 |
| Q-7 | `error_tag` の許可リストは提案された 4 種類（`INVALID_ARGUMENT_VALUE`・`UNAUTHORIZED`・`NOT_FOUND`・`PREMIUM_ONLY`）を採用する | 6.3 |
| Q-8 | アイドル接続の上限は接続先ホストごとに同時通信数の設定値と同じ。保持時間は 90 秒。専用の Config は追加しない | 3.2、3.8 |
| Q-9 | 外部アクセストークンは 1〜4,096 バイトで、RFC 6750 の `b64token` に準拠する | 4 |
| Q-10 | レート制限・クールダウンによる待機にも 60 秒の上限を適用する。FIFO・Semaphore の待機は全体の期限までとする | 3.7.3 |
| Q-11 | 429・500・502・503・504 のすべてで `Retry-After` を使う。共有のクールダウンは 429 だけ | 3.6、3.7.4 |
| Q-12 | DTO の全属性を `Field<T>` で受ける。Domain の既存の契約は変更しない | 6.4 |
| Q-13 | Todoist の Fixed の `due.date` は末尾の大文字の `Z` だけを受理する。共通 RFC 3339 パーサーは変更しない | 6.5 |

### 1.4 追加判断（N-1〜N-3）

| ID | 決定 | 本書の章 |
| --- | --- | --- |
| N-1 | 1 タスクあたりの `labels` は最大 1,024 件とし、デコード完了後ではなくデコード中に上限を適用する。他の可変長配列も同様の問題がないかを確認する。上限は IE 独自の防御値で、Config 化しない。上限超過時は取得全体を失敗させる。境界値、型不一致、巨大な配列、秘密情報の漏洩防止の試験を追加する。個々の取得処理の資源制限は Phase 4、複数の取得処理による全体のメモリ予算は Phase 6 の責務とする。本文サイズ・配列件数の上限が厳密なヒープ使用量の上限を保証しないことを明記する | 6.4、6.6、10.2 |
| N-2 | エラーの分類は DNS、TLS、タイムアウトの順に判定する。識別できる DNS エラーは再試行しない。接続の期限に達した段階を識別できない場合は、通常のタイムアウトとして扱う。独自の DNS Resolver は導入しない | 3.5 |
| N-3 | 1 リソースの取得全体で、ラベルの累積件数を最大 1,000,000 件とする。N-1 の 1 タスクあたり 1,024 件の上限も維持する。ページをまたいで累積件数を管理する。デコード中に上限を検証し、上限を超えるラベルを生成しない。Config 化せず、IE 独自の暫定的な防御値とする。上限超過時は取得全体を失敗させる。累積件数の計算のオーバーフローを防止する。エラーコード、付帯情報、ログの契約を明記する | 6.2、6.4、6.6、7、8、10.2 |

推奨案から変わった決定は次のとおり。
- 初回 Draft の推奨案から: P-10・P-12
- 改訂 1 の推奨案から: Q-2（「空にする」から「最大 1 トークンから再開」）、Q-6（URL 上限を 2,048 から 4,096 バイト）
- 改訂 2 の推奨案から: N-1（上限を設けず残存リスクとする案から、`labels` を 1,024 件に制限する案）
- 改訂 3 の報告事項から: N-3（取得全体のラベルの累積件数の上限を追加）

## 2. 構成と依存関係

### 2.1 依存の向き

```text
Application（Phase 6 以降）
  ├──> providers::todoist ──> transport ──> reqwest（hyper・rustls はエラーの識別だけ）
  │          │                   │
  │          │                   ├──> security（ExternalAccessToken）
  │          │                   └──> domain（ConnectionId）
  │          └──> domain（Todoist 型、time）
  └──> storage（Provider からは呼ばない）
config ──> transport（MaxConcurrentRequests の値だけを渡す）
```

- **［承認］** Provider は Storage を呼ばない。Domain は reqwest・serde・serde_json に依存しない。
- **［案］** Transport はレート制限のキーに `domain::ConnectionId` を直接使う。将来、外部アカウント単位に変える場合にキーの型を見直す。
- **［案］** `transport` と `providers` は `pub(crate)` のモジュールにする（`src/lib.rs` の既存のモジュールは `pub`）。外部アクセストークンを送る `HttpClient::get` をクレートの外から呼べないようにし、送信先を組み立てる箇所を Provider に限る（6.1 節）。

### 2.2 ファイル配置（案）

| ファイル | 責務 |
| --- | --- |
| `src/transport/mod.rs` | `HttpClient`、`HttpRequest`、`HttpResponse`、`AttemptReport`、再輸出 |
| `src/transport/client.rs` | reqwest Client の構成、1 試行の送信、本文の読み取り |
| `src/transport/classify.rs` | 通信エラーの分類（3.5 節） |
| `src/transport/retry.rs` | 再試行の判定、待機時間、`Retry-After` の解析 |
| `src/transport/rate_limit.rs` | Connection ごとの状態（GCRA、クールダウン、送信の順番）、状態の上限と回収、送信の許可 |
| `src/transport/error.rs` | `TransportError`、コード、付帯情報 |
| `src/providers/mod.rs` | `pub(crate) mod todoist;` だけ |
| `src/providers/todoist/mod.rs` | `TodoistClient`、`FetchRequest`、`Fetched`、固定の接続先 |
| `src/providers/todoist/paging.rs` | ページングの制御、カーソル・URL・ID・件数の検査 |
| `src/providers/todoist/dto.rs` | 非公開 DTO、`Field<T>`、オブジェクトだけを受理する読み取り、件数上限付きの配列（`results` 200 件）、Tasks のページ・要素・`labels` の `DeserializeSeed`（`labels` 1 タスク 1,024 件、取得全体 1,000,000 件） |
| `src/providers/todoist/decode.rs` | serde_path_to_error によるデコード、安全なエラー位置、エラーの分類、ラベルの累積件数（`LabelBudget`） |
| `src/providers/todoist/convert.rs` | DTO → Domain の変換 |
| `src/providers/todoist/error.rs` | `TodoistError`、`ErrorTag`（許可リスト）、コード |
| `src/security/external_token.rs` | `ExternalAccessToken`（`security/mod.rs` から再輸出） |
| `src/domain/time.rs` | 日付と Floating のローカル日時の解析関数を追加（既存の関数は変更しない） |
| `src/config/mod.rs` | `IE_HTTP_MAX_CONCURRENT_REQUESTS` の読み込みと検証 |

試験は各モジュールの `tests.rs`（既存の慣行）とする。モックサーバーと試験用 TLS の補助は `src/transport/test_support.rs`（`#[cfg(test)]`）に置く。

### 2.3 依存関係の変更（実装時）

| 依存 | 区分 | 指定（案） | 追加する区分 | 用途と注意 |
| --- | --- | --- | --- | --- |
| reqwest | ［承認］ | `version = "0.13.5", default-features = false, features = ["rustls"]` | 4A | `rustls` は aws-lc-rs と rustls-platform-verifier を含む。`http2`・`system-proxy`・`charset`・`json`・`query` は有効にしない |
| httpdate | ［承認］ | `version = "1.0.3"` | 4A | `Retry-After`・`Date` の HTTP 日付の解析。Cargo.lock に既存 |
| hyper | ［承認 P-2］ | `version = "1.13", default-features = false, features = ["client", "http1"]` | 4A | `hyper::Error::is_incomplete_message` の識別だけ。この関数は `http1` と `client` の両方が無効だと常に偽を返す［事実］ため、reqwest が有効にしている 2 つの feature を明示し、feature の統合に依存しない。新たなコードは増えない |
| rustls | ［承認 P-12］ | `version = "0.23", default-features = false` | 4A | `rustls::Error` の識別だけ。暗号プロバイダーは reqwest の `rustls` feature が有効にする |
| rcgen | ［承認 P-11］ | `[dev-dependencies]`、`version = "0.14.12", default-features = false, features = ["aws_lc_rs"]` | 4A | 試験時の証明書生成。既定の `ring` を有効にしない |
| tokio-rustls | ［承認 P-11］ | `[dev-dependencies]`、`version = "0.26", default-features = false` | 4A | 試験用の TLS サーバー。Cargo.lock には reqwest 経由で入る |
| serde_json | ［承認］ | dev-dependency から `[dependencies]` へ移す | 4B | DTO のデコード |
| serde_path_to_error | ［承認 P-10］ | `version = "0.1.20"` | 4B | デコードのエラー位置。Cargo.lock に既存（Axum 経由） |
| url | ［承認］ | 既存の直接依存（2.5.9） | — | URL の組み立てとクエリのエンコード |
| tokio | 既存 | 変更なし（`sync`・`time` は有効、試験の `test-util` も有効） | — | Semaphore・Mutex・時刻 |

- **追加しない依存［案］**: 本文の型に `bytes::Bytes` を使わず `Vec<u8>` とし、bytes を直接依存にしない。
- **型の同一性の確認［案］**: hyper と rustls のエラーは `downcast_ref` で識別するため、reqwest と同じクレートのインスタンスでなければならない。4A の終了条件として、`cargo tree -d` で hyper・rustls・tokio-rustls が各 1 バージョンであることを確認する。さらに識別そのものを試験する（応答の前・ヘッダーの途中の切断の試験が `is_incomplete_message` を、TLS の試験が `rustls::Error` を通ること）。本文が `Content-Length` に足りない切断は、hyper 1.13 では `is_incomplete_message` ではなく、種類 `UnexpectedEof` の `io::Error`（内側は `IncompleteBody`）を通る［事実、A-1］。
- **版の重複［事実、A-3］**: reqwest の経由で有効になる hyper-util 0.1.21 の Proxy 対応が base64 0.23.1 を使い、IE と sqlx の 0.22.1 と重複する。推移依存による重複で、無理に統一しない。IE は `no_proxy()` で Proxy を使わない。上の終了条件（hyper・rustls・tokio-rustls が各 1 版）の対象外で、コンパイル時の重複だけである。
- **zeroize［事実］**: 現行の zeroize は feature なしで解決されている（`alloc` が無効）。`Vec<u8>`・`String` の `Zeroize` 実装と `Zeroizing<String>` は使えない。本書の案は `alloc` を必要としない（4 章）。

## 3. Transport

### 3.1 公開インターフェース（案）

```rust
/// プロセスで 1 つ作り、clone して共有する。内部は Arc。
#[derive(Clone)]
pub(crate) struct HttpClient { inner: Arc<Inner> }

struct Inner {
    client: reqwest::Client,               // reqwest の Arc と接続プール
    permits: Arc<tokio::sync::Semaphore>,   // IE 全体の同時通信数
    limiter: RateLimiter,                  // Connection ごとの状態（3.7 節）
    limits: Limits,                        // 本番は定数。cfg(test) だけ差し替え
}

/// 1〜128 の範囲を型で保証する。フィールドは非公開で、生成は new だけ。
#[derive(Clone, Copy, Debug)]
pub struct MaxConcurrentRequests(NonZeroU32);
impl MaxConcurrentRequests {
    pub const DEFAULT: Self = /* 16 */;
    pub fn new(value: u32) -> Result<Self, OutOfRange>; // 1..=128 以外は Err
}

/// 1 ページの GET。トークンは所有せず参照で持つ。
pub(crate) struct HttpRequest<'a> {
    pub url: Url,
    pub token: &'a ExternalAccessToken,
    pub connection: ConnectionId,
    pub deadline: tokio::time::Instant,
}

/// 1 リソースの取得全体で共有する累積本文の残量（128 MiB から減らす）。
pub(crate) struct BodyBudget { remaining: u64 }

pub(crate) struct HttpResponse {
    pub status: StatusCode,
    pub body: ResponseBody,
    pub report: AttemptReport,
}

pub(crate) enum ResponseBody {
    Complete(Vec<u8>), // 2xx、または上限内で読めた 2xx 以外の本文
    TooLarge,          // 2xx 以外の本文が 64 KiB を超えた（ステータスは保持）
    Unavailable,       // 2xx 以外の本文の読み取りに失敗した（ステータスは保持）
    NotRead,           // 再試行対象のステータスで、再試行できずに打ち切った
}

/// 成功・失敗のどちらの経路にも付く、1 ページ分の試行の記録（7.5 節）。
#[derive(Clone, Debug)]
pub struct AttemptReport {
    pub attempts: u8,                    // reqwest の send を呼んだ回数（3.11 節）。0 は送信前の失敗
    pub last_status: Option<StatusCode>, // 最後に受けたステータス
    pub retry_after: Option<RetryAfterKind>,
    pub stopped: Option<StopReason>,     // 再試行を続けなかった理由
    pub waited: WaitBreakdown,           // 順番・レート制限・クールダウン・通信枠・再試行の待機
    pub elapsed: Duration,               // get の開始からの経過時間
    pub body_bytes_read: u64,            // このページの全試行で chunk() から受け取ったバイト数（3.9 節）
    pub body_bytes_stored: u64,          // そのうちバッファに格納したバイト数。BodyBudget の消費量
}

impl HttpClient {
    pub fn new(max: MaxConcurrentRequests) -> Result<Self, TransportError>;
    pub(crate) async fn get(&self, request: &HttpRequest<'_>, budget: &mut BodyBudget)
        -> Result<HttpResponse, TransportError>;
}
```

- **結果の契約［案］** `Ok(HttpResponse)` は「最後の試行で HTTP 応答を受けた」ことを表し、意味付けは Provider が行う。2xx 以外や再試行対象のステータスで打ち切った場合も `Ok` である。`Err(TransportError)` は次の 2 つの場合に返す。
  - 最後の試行が通信の失敗で終わった場合
  - 最初の試行を送る前に失敗した場合

  どちらの経路も `AttemptReport` を持つ（`TransportError` は `report` を持つ。7.3 節）。そのため、再試行の待機の後に送信の許可を得られなかった場合も、それまでのステータス・試行回数・打ち切り理由を失わない。

| 状況 | 戻り値 | `report` |
| --- | --- | --- |
| 最終応答（2xx、または再試行対象外のステータス） | `Ok`、本文は `Complete`・`TooLarge`・`Unavailable` | `stopped = None` |
| 再試行対象のステータスで再試行しない（試行の上限、待機 60 秒超、残り時間不足、`Retry-After` の不正、次の試行の送信許可を得られない） | `Ok`、最後のステータス、本文は `NotRead` | `stopped` に理由 |
| 最後の試行が通信の失敗（タイムアウト、切断など）で、再試行しない | `Err`、最後の通信の失敗のコード | `stopped` に理由。`last_status` は最後に取得した HTTP ステータス（以前の試行に限らない。例えば、同じ試行で 200 のヘッダーを得た後に本文がタイムアウトした場合は 200） |
| 最初の試行を送る前の失敗（期限、レート制限、クールダウン、状態の上限） | `Err`、送信前の失敗のコード | `attempts = 0` |
| 本文の上限超過（2xx の 32 MiB、累積 128 MiB） | `Err` | `last_status` に超過した応答のステータス |
| 最後の試行が期限の後に得た応答（3.4 節） | `Err(transport.timeout)` | `last_status`・`retry_after` にその応答の値。`stopped` に理由: 再試行の対象のステータス（429・5xx）と 2xx は 3.6 節の打ち切り理由、再試行の対象外のステータス（3xx、400・401・403・404 など）は `NonRetryableStatus`［承認 B-1］ |

- **記録の項目の意味（R2 の追加修正で明記）**:
  - 最終のエラー（`TransportError` のコード）: 最後の試行の結果。期限の後に得た応答は `transport.timeout` である。
  - `last_status`: 最後に取得した HTTP 応答のステータス。期限内・期限の後を問わない。結果ではない。
  - `retry_after`: その応答の `Retry-After` の種類（ない場合は `None`）。
  - `stopped`: 取得が再試行されずに終わった理由。
    - 再試行の対象になる結果（再試行の対象のステータス、再試行の対象の通信の失敗、期限の後の 2xx）を再試行しなかった場合は、3.6 節・3.7.3 節の理由。
    - 期限の後に得た再試行の対象外のステータスの応答で `transport.timeout` として終わった場合は `NonRetryableStatus`（B-1）。理由のステータスは `last_status` にある。
    - 期限内の最終応答（成功、再試行の対象外のステータス）と、再試行の対象外の通信の失敗（DNS・TLS など）は `None`。
- **［案］** `get` は GET だけを提供する。メソッドを引数にせず、読み取り専用 GET 以外の再試行を構造的に起こさない。
- **［案］** URL（カーソルを含むクエリ）は Provider が組み立てる。Transport は URL をエラー・ログに含めない。
- **`Debug`［案］（R-4）** `HttpRequest`、`HttpResponse`、`ResponseBody`、`BodyBudget`、`HttpClient` は `Debug` を実装しない。URL・カーソル・本文・トークンへの参照を含み得るため。`AttemptReport`・`MaxConcurrentRequests` は固定の列挙値・数値・ステータスだけを持つので、`Debug` を derive してよい。

### 3.2 reqwest Client の構成

| 設定 | 値 | 区分 |
| --- | --- | --- |
| 生成 | `Client::builder()...build()` の失敗を `transport.client_build` にする。`Client::new()`（失敗時に panic）は使わない | ［案］ |
| TLS | rustls + aws-lc-rs + platform verifier。`tls_danger_*`・`tls_certs_only`・`tls_certs_merge`・`add_root_certificate` は本番で使わない | ［承認］ |
| HTTPS の強制 | `https_only(true)` | ［承認］ |
| Proxy | `no_proxy()`（環境変数と OS 設定のどちらも使わない） | ［承認］ |
| リダイレクト | `redirect(Policy::none())`。3xx は応答として Provider に返る | ［承認］ |
| HTTP のバージョン | `http1_only()` を明示的に呼び、`http2` feature を有効にしない。feature の統合で `http2` が有効になっても HTTP/1.1 だけを使う | ［承認］の実装案 |
| 接続タイムアウト | `connect_timeout(10 秒)`。名前解決・TCP・TLS をまとめて覆う（3.5 節）［事実］ | ［承認］ |
| 試行のタイムアウト | 要求ごとに `RequestBuilder::timeout(min(30 秒, 残り時間))`。接続から本文読み取り完了までに適用される［事実］ | ［承認］の実装案 |
| reqwest の再試行 | `retry(reqwest::retry::never())` | ［承認］の実装案 |
| User-Agent | `concat!("integration-engine/", env!("CARGO_PKG_VERSION"))` | ［承認］ |
| Referer | `referer(false)` | ［案］ |
| 展開 | 展開の feature を有効にしない。`Accept-Encoding` を送らない | ［案］ |
| アイドル接続 | `pool_max_idle_per_host(同時通信数の設定値)`、`pool_idle_timeout(90 秒)` を明示する。専用の Config は設けない | ［承認 Q-8］ |
| `connection_verbose` | 使わない | ［案］ |

### 3.3 1 回の `get` の手順（案）

1. 初回は `not_before = now` とする。
2. 送信の許可を得る（3.7.3 節の `acquire_send_slot`）。次をこの中で扱う。
   - `not_before` までの待機
   - Connection ごとの順番、レート制限、クールダウン
   - 同時通信枠、期限

   失敗した場合の戻り値は 3.1 節の表に従う。
3. 許可の直後に `now` を取得し、試行の期限を絶対時刻 `attempt_deadline = min(now + 30 秒, deadline)` として決める（長さは `min(30 秒, deadline − now)` と同じ）。`now >= deadline` なら reqwest の `send` を呼ばずに通信枠を返し、送信前の期限切れとする（消費済みのトークンは返さない。F-2）。
4. URL を複製し、トークンを機密ヘッダーとして設定して要求を組み立てる。組み立ての後にもう一度 `attempt_deadline` と比べ、過ぎていれば 3 と同じく `send` を呼ばない（`attempts` は増えない。H1）。過ぎていなければ reqwest の `send` を呼ぶ。`AttemptReport.attempts` はこの呼び出しの回数を数える（3.11 節）。`send` の Future と本文の読み取りは、同じ `attempt_deadline` で打ち切る（3.4 節）。
5. 応答のヘッダーを受けたら、受信時刻を記録する。ステータスと `Retry-After` を取り出す。429 なら、その場で Connection のクールダウンを記録する（3.7.4 節）。試行の期限の後に得た応答も、ここまでは同じに扱う（`last_status`・`retry_after` の記録と 429 のクールダウンを含む）。その応答は成功とせず、本文を読まずに破棄する。試行の結果は `transport.timeout` とし、再試行の可否は取得したステータスと `Retry-After` により期限内と同じ規則で決める（3.4 節・3.6 節）。
6. 本文を読む（3.9 節）。読み終えた時点、または失敗・破棄の時点で通信枠を返す。
7. 結果を分類する（3.5 節）。再試行する場合は次のようにする。
   - 待機時間 `w` を計算する（3.6 節）。
   - `not_before = 受信時刻 + w`（通信の失敗なら失敗の時刻 + w）として 2 へ戻る。
   - 待機の間は通信枠も順番も持たない。

### 3.4 期限

- **［承認］** 時刻は `tokio::time::Instant` を使う。これは `std::time::Instant` の単調増加時計で、試験では Tokio の仮想時間で進められる。
  - 呼び出し側が、1 リソースの取得全体の絶対期限を渡す。
  - 各試行の期限は、30 秒と残り時間の短い方とする。
  - 待機・レート制限・リトライ、全ページの取得と検証を全体の期限に含む。
- **［案］** 待機（順番、レート制限、クールダウン、通信枠、再試行）はすべて `deadline` を上限とする。送信の可否の最終判定（3.7.3 節）で `now >= deadline` なら送らない。
- **［案］** 期限切れの段階（順番の待ち、レート制限、クールダウン、通信枠、再試行の待機、送信前、Provider の処理）を `AttemptReport.stopped` に記録する。
- **［案］** Provider は成功を返す直前にも期限を確認し、期限の後に成功を返さない（6.2 節）。
- **試行の期限の管理（H1）**: 試行の期限は、許可の直後に絶対時刻 `attempt_deadline` として 1 回だけ決め、送信の開始と本文の読み取りの両方に同じ時刻を使う（3.3 節）。相対時間のタイマーの開始時刻のずれで期限を延ばさないためである。
  - **［事実］** reqwest の `RequestBuilder::timeout` は相対時間で、`send` の中で URL の変換と要求の組み立てを同期的に終えてからタイマーを作る（reqwest 0.13.5 の `execute_request`）。そのため、許可から `send` までの時間だけ、reqwest のタイマーは `attempt_deadline` より後に終わる。3.2 節の設定は残すが、試行を打ち切るのは IE の `attempt_deadline` である。reqwest のタイマーは許可より前に始まらないため、IE の期限より先に切れることはない。
  - **［事実］** `tokio::time::timeout`・`timeout_at` は内側の Future を先にポーリングし、その後にタイマーを見る。ポーリングの中の同期処理で期限を過ぎた後に内側が完了すると、期限の後でも期限内の結果として返す。このため IE は `timeout_at` で包むだけにせず、`deadline::before` で内側の Future をポーリングする前と完了した時点の両方で `attempt_deadline` と比べる。
  - **3 つの判断の分離（R2）**: 期限で決めることを次の 3 つに分ける。期限の後の成功は禁止するが、取得済みの情報は無条件に捨てない。
    1. 新しい通信処理を始める・続けるか: `send` の前と、内側の Future の各ポーリングの前に確かめる。期限に達していれば始めない・続けない。
    2. 取得済みの応答・チャンクをどう記録するか: 完了した時点で期限を過ぎていても、得た応答・チャンクは呼び出し側に渡し、下の契約で記録する。
    3. 成功として返してよいか: 完了した時点で期限内のものだけ。
  - **`deadline::before` の結果**: `InTime(結果)`（期限内に完了）、`Late(結果)`（完了したが、完了を確かめた時点で期限を過ぎていた。結果は記録に使い、成功にしない）、`Expired`（完了の前に期限に達した。結果はない）の 3 つ。内側が起床を通知しなくても、`before` 自身のタイマーで期限に終わる。
  - **期限の後に得た応答（R2-H1、追加修正）**: 試行の結果と、再試行の可否を分けて扱う。
    - 記録: ステータス・`Retry-After` を記録し（`last_status`・`retry_after`）、429 ならクールダウンを記録する。クールダウンの記録は、ログ・通信枠の返却・応答の破棄より前で、既存のクールダウンを短縮・解除せず、再試行の可否や取得の成否にかかわらない（3.7.4 節）。
    - 結果: 成功とせず、本文を読まずに応答を破棄する。試行の結果は `transport.timeout` とする。
    - 再試行の可否: 期限内と同じ規則で、取得したステータスと `Retry-After` で決める。タイムアウトと分類したことで `Retry-After` の判定を迂回しない。
      - 429・500・502・503・504: 期限内と同じく、`Retry-After` と通常の待機の大きい方を使い、不正・曖昧・重複なら再試行しない（P-4）。60 秒超、表現範囲の超過、全体の期限の不足でも打ち切る（3.6 節）。500・502・503・504 の待機はその要求だけに効く（Q-11）。
      - 2xx: 期限内なら成功になる応答のため、通常のタイムアウトと同じく再試行の対象とする（通常の待機だけ）。
      - それ以外（3xx、400・401・403・404 など）: 期限内と同じく再試行しない。取得は `transport.timeout` で終わり、`stopped` は `NonRetryableStatus` とする（B-1）。期限内の同じステータスは最終応答で、`stopped = None` のままである。
    - 取得が再試行されずに終わると、結果は `Err(transport.timeout)` になる。再試行して送信の許可を得られない場合も同じ（3.1 節の表）。
  - **期限の後に得たチャンク（R2-M1）**: `body_bytes_read` に加え、格納しない。`body_bytes_stored` と `BodyBudget` は変えず、それまでに格納・計上した分は保つ。読み取りは `transport.timeout` とする（2xx 以外では本文の読み取り失敗、`ResponseBody::Unavailable`）。本文の上限は格納し得るバイトに適用するため、期限の後のチャンクには適用しない（上限を超えるチャンクでもタイムアウト）。本文の終わりを期限の後に確かめた場合もタイムアウトとする。
  - **期限の後に得たエラー**: 成功ではないため、期限内のエラーと同じく分類する（3.5 節）。
  - **IE が保証する範囲（R2-L1）**:
    - `send` の前の確認の時点で期限に達していれば、`send` を呼ばない。
    - ポーリングの前の確認の時点で期限に達していれば、内側の Future をポーリングしない。
    - 完了の時点の確認で期限を過ぎていれば、成功を返さない。取得済みの応答情報と本文の計数は、上の契約に従って処理する。
    - 消費済みのトークンと、格納済みの分の `BodyBudget` は返さない（F-2・F-3）。
  - **IE が保証しない範囲（下位ライブラリ・OS）**:
    - 確認とその後の関数の呼び出しは不可分ではない。確認の後に OS がスレッドを止めれば、期限の後に `send` の呼び出しやポーリングが起き得る。そのため、期限の直後の通信を物理的に完全に禁止することはできない。その結果は完了の時点の確認で期限の後と判明し、成功にしない。
    - Future の 1 回のポーリングの中の同期処理（reqwest の URL の変換、Resolver の呼び出しなど）は、途中で中断できない。期限を過ぎていれば次のポーリングの前の確認で打ち切る。
    - 既定の Resolver（`getaddrinfo` を Tokio のブロッキングスレッドで実行する）は、Future の破棄の後も OS の処理が終わるまで続く。
    - カーネルの送信バッファにある要求、接続を閉じる時期、サーバー側の処理は、3.10 節・3.11 節のとおり観測の対象である。

### 3.5 再試行の分類（R-7、R2-4）

**［承認］** 読み取り専用 GET、ページ単位で初回を含め最大 3 試行。DNS エラーは再試行しない［P-3］。確実に識別できた TLS 障害は再試行しない［P-12］。通常の通信タイムアウトは再試行する。

ステータスによる分類:

| 応答 | 分類 |
| --- | --- |
| 429、500、502、503、504 | 再試行対象。本文を読まずに応答を破棄する |
| それ以外（2xx、3xx、400、401、403、404 など） | 最終応答 |

**ライブラリの挙動［事実］**（reqwest 0.13.5、hyper 1.13.0、tokio-rustls 0.26.6、Rust 1.100.1 で確認）:

| 事実 | 分類への影響 |
| --- | --- |
| reqwest の `connect_timeout` は、名前解決・TCP 接続・TLS ハンドシェイクを含むコネクター全体を `tokio::time::timeout` で包む。期限に達すると内側の Future を破棄し、reqwest 内部の `TimedOut` だけを返す（`src/connect.rs` の `with_timeout`） | 接続の期限切れは、どの段階で起きても `is_timeout()` が真、`is_dns()` が偽になる。名前解決が応答しないまま 10 秒が過ぎた場合も、DNS エラーではなく通信タイムアウトになる |
| reqwest は Resolver が返したエラーを `DnsError` に包む（`src/dns/resolve.rs`）。`is_dns()` は source chain に `DnsError` があるかを調べる | Resolver がエラーを返した場合だけ `is_dns()` が真 |
| `is_timeout()` は source chain に `TimedOut`、`hyper::Error::is_timeout`、または種類が `TimedOut` の `io::Error` があれば真を返す | Resolver が種類 `TimedOut` の `io::Error` を返すと、`is_dns()` と `is_timeout()` が同時に真になり得る |
| tokio-rustls は `rustls::Error` を `io::Error::new(InvalidData, err)` で包む。読み取りの期限切れは内側を破棄して `TimedOut` を返すため、`rustls::Error` と `TimedOut` は同じ chain に並ばない | TLS とタイムアウトは同時には成立しない。ただし判定順で TLS を先にし、仮に並んでも再試行しない側に倒す |
| `io::Error::source()` は、包んだエラー自体ではなく、その `source()` を返す（Rust 1.100.1 で試験して確認）。包んだエラーは `io::Error::get_ref()` で得る | `source()` だけをたどると、`io::Error` に包まれた `rustls::Error` を見落とす |
| platform verifier は macOS で、一部の検証失敗（期限切れを含む）を `rustls::Error::InvalidCertificate(CertificateError::Other(..))` として返す（`src/verification/apple.rs`） | TLS の識別は `rustls::Error` の型で行い、内側の種類（`Expired` など）に依存しない |

**source chain の走査［案］**:

- 走査は `reqwest::Error` から始める。各ノードで型を調べ、`std::error::Error::source()` で次へ進む。
- ノードが `io::Error` で `get_ref()` が `Some` の場合は、`source()` より先に `get_ref()` の内側を次のノードとして調べる。
- 走査するノードは `get_ref()` の内側を含めて最大 16 個とする（循環した chain や異常に深い chain への対策）。上限に達したら、そこまでで識別できたものだけを使う。
- 識別は型（`downcast_ref`）と `io::ErrorKind` だけで行う。`Display`・`Debug`・エラーメッセージは使わない。

**判定順［承認 N-2］・判定の条件［案］**: DNS、TLS、タイムアウトの順に判定し、最初に当てはまったものを採る。

| 順 | 識別方法 | 分類 | コード |
| --- | --- | --- | --- |
| 1 | `reqwest::Error::is_dns()` | 再試行しない［承認 P-3］ | `transport.dns_failed` |
| 2 | 走査で `rustls::Error` が見つかる | 再試行しない［承認 P-12］ | `transport.tls_error` |
| 3 | `reqwest::Error::is_timeout()`（接続・試行のタイムアウト） | 再試行 | `transport.timeout` |
| 4 | `is_connect()` が真で、走査で見つかった `io::Error` の種類が `ConnectionRefused`・`ConnectionReset`・`ConnectionAborted`・`HostUnreachable`・`NetworkUnreachable` のいずれか | 再試行 | `transport.connect_failed` |
| 5 | `is_connect()` が真で、1〜4 に当たらない（`rustls::Error` を伴わない `InvalidData`、ハンドシェイク中の EOF などを含む） | 再試行しない | `transport.connect_error` |
| 6 | 送信後・本文の読み取りのエラーで、走査で `hyper::Error` が見つかり `is_incomplete_message()` が真、または `io::Error` の種類が `ConnectionReset`・`ConnectionAborted`・`BrokenPipe`・`UnexpectedEof` | 再試行 | `transport.connection_lost` |
| 7 | 1〜6 に当たらない送信・応答のエラー（HTTP の構文違反など） | 再試行しない | `transport.response_error` |

- **順序の根拠［案］**
  - DNS（1）を最初に置く。Resolver のエラーが種類 `TimedOut` の `io::Error` を含む場合も、再試行しない契約（P-3）を守るためである。
  - TLS（2）をタイムアウト（3）より前に置き、TLS 障害が再試行に入る経路を残さない。
  - 4 の一覧からは、改訂 1 にあった `TimedOut` を除いた。種類 `TimedOut` は 3 で必ず先に当たるためである。
- **接続のタイムアウトと DNS［承認 N-2］**: 名前解決が 10 秒以内に終わらず接続の期限に達した場合、reqwest は段階を区別できる情報を返さない（上記の事実）。IE はこれを通常の通信タイムアウト（3）として再試行する。再試行しない DNS エラー（P-3）は、Resolver がエラーを返し `is_dns()` で識別できる場合である。独自の DNS Resolver は導入せず、本番は reqwest の既定の Resolver を使う（試験で使う `dns_resolver` の差し替えは `cfg(test)` だけ。10.1 節）。
- **［案］** 分類に使った値（エラーの種類）だけを残し、`reqwest::Error` は保持しない（7.1 節）。

### 3.6 待機時間と Retry-After

**承認済み事項**:

- ［承認］通常の待機は、1 回目の再試行の前に 1 秒、2 回目の前に 2 秒とする。
- ［承認］`Retry-After` があれば、通常の待機と大きい方を採用する。待機が 60 秒を超える場合、または残り時間が足りない場合は打ち切る。サーバーの指定を短縮しない。
- ［承認 P-4］不正・曖昧・重複した `Retry-After` は、再試行せずに取得を打ち切る。
- ［承認 Q-11］429・500・502・503・504 のすべてで `Retry-After` を使う。
- ［承認 Q-5］表現可能な時刻の範囲を超える指定は `UntilRestart` とする。

**解析（案）**: `Retry-After` の解析結果を次の 4 種類に分ける。

| 入力 | 結果 |
| --- | --- |
| ヘッダーなし | `Missing` |
| 1 個のヘッダーで、値（前後の空白を除く）が 1 文字以上の ASCII 数字だけ（RFC 9110 の delay-seconds） | 数字列を `u64` として読めれば `Valid(Duration::from_secs(n))`。数字だけだが `u64` に収まらなければ `Unrepresentable` |
| 1 個のヘッダーで、値が HTTP 日付（`httpdate::parse_http_date` が受理する 3 形式） | 指定時刻までの時間（下記の時計差の扱い）。過去の時刻は `Valid(0)` |
| 空、どちらの形式でもない、`+`・`-`・小数点を含む、2 個以上のヘッダー、カンマで区切った複数値、ASCII 以外 | `Invalid`（不正・曖昧・重複） |

- **時計差［案］**: HTTP 日付の待機時間は、サーバーの時計を基準に計算する。
  - 応答の `Date` ヘッダーが 1 個あり、HTTP 日付として解析できる場合は `Retry-After − Date` とする。
  - それ以外は `Retry-After − 受信時の SystemTime` とする。差が負なら 0 とする。
  - `Date` がない場合の時計のずれは残存リスクとする。
- **表現範囲の統一［案］（オーバーフロー）**:

| 段階 | 範囲を超えた場合 |
| --- | --- |
| delay-seconds の数字列が `u64` を超える | `Unrepresentable`（数値としては正しい。`Invalid` とは区別する） |
| `u64` 秒から `Duration` を作る | `Duration::from_secs` は全範囲を表現できるため、溢れない |
| 受信時刻 + 待機時間（`Instant::checked_add`） | `None` なら `Unrepresentable` と同じに扱う |

**各ステータスでの扱い（案）**: `w = max(通常の待機, Retry-After の時間)` とする。

| `Retry-After` の結果 | 現在の取得（429・500・502・503・504 で共通） | 429 の Connection 全体のクールダウン（3.7.4 節） |
| --- | --- | --- |
| `Missing` | `w = 通常の待機` | 60 秒［承認 Q-1］ |
| `Valid(d)` で `w <= 60 秒` | `w` 待って再試行する（試行の上限・期限の範囲で） | `d`（60 秒以下） |
| `Valid(d)` で `w > 60 秒` | 打ち切る（`stopped = WaitTooLong`） | `d` の全期間を記録する |
| `Unrepresentable` | 打ち切る（`stopped = WaitTooLong`） | `UntilRestart`［承認 Q-5］ |
| `Invalid` | 打ち切る（`stopped = InvalidRetryAfter`）［承認 P-4］ | 60 秒［承認 Q-1］ |

- 500・502・503・504 は Connection 全体のクールダウンを記録しない［承認 P-5・Q-11］。
- `受信時刻 + w` が期限以降なら、再試行せずに打ち切る（`stopped = DeadlineExceeded`）。
- 試行の回数を使い切った場合は打ち切る（`stopped = AttemptsExhausted`）。この場合も、429 のクールダウンは記録する。
- **打ち切り理由の優先順位（R2 の追加修正で明記。期限内・期限の後で同じ）**: 打ち切りの条件が同時に成り立つ場合、`stopped` には次の順で最初に当てはまるものを記録する。
  0. 期限の後に得た応答のステータスが再試行の対象外: `NonRetryableStatus`（B-1）。試行の回数・`Retry-After`・期限を判定しない（期限内なら最終応答で、打ち切りにならない）
  1. 試行の回数を使い切った: `AttemptsExhausted`（1〜5 は `retry::next` の判定順）
  2. `Retry-After` が `Invalid`（不正・曖昧・重複）: `InvalidRetryAfter`。`Unrepresentable`: `WaitTooLong`
  3. `w` が 60 秒を超える: `WaitTooLong`
  4. `受信時刻 + w` が表現できない: `WaitTooLong`
  5. `受信時刻 + w` が全体の期限以降: `DeadlineExceeded(Backoff)`

  再試行を決めた後に送信の許可を得られない場合は、その理由（3.7.3 節）を記録する。どの場合も再試行せず、取得済みの `last_status`・`retry_after` と 429 のクールダウンは失わない。例えば、不正な `Retry-After` と全体の期限の不足が同時に成り立てば `InvalidRetryAfter` である。
- 401 の `Retry-After` は使わず、再試行しない［承認］。Todoist の本文の `error_extra.retry_after` は使わない。
- **重複加算しない［案］**: `w` とクールダウンは、どちらも絶対時刻（`not_before`、クールダウンの終了時刻）で扱う。最終的な送信可能時刻は、すべての制約を満たす最も早い時刻とし、待機時間を足し合わせない。各制約とは、`not_before`、レート制限、クールダウン、順番、通信枠、期限である。
  - 例: 429 で `Retry-After` が欠損した場合、`not_before = 受信 + 1 秒`、クールダウンの終了は `受信 + 60 秒` になる。次の送信は受信の 60 秒後で、61 秒後ではない。

### 3.7 レート制限・クールダウン・送信の順番

#### 3.7.1 方式の比較（R-1）

**［承認］** Connection ID ごとの Token Bucket、毎秒 1 トークン、最大 5、HTTP 試行ごとに 1 消費。

初回 Draft は、GCRA で送信可能時刻を予約してから同時通信枠を待つ方式だった。この方式では、枠の待ちの間に予約済みの許可が積み上がり、枠が空いた時点でバースト 5 を超えて送信し得る。そこで次の方式に改めた。
- GCRA の計算は維持する。
- 通信枠を得た後、送信の直前に、最終判定とトークンの消費を同じ排他区間で行う。

| 観点 | 予約方式（初回 Draft） | 送信直前の許可方式（本書） |
| --- | --- | --- |
| トークンを消費する時点 | 通信枠を待つ前 | 通信枠を得た後、送信の直前 |
| 通信枠の待ちによる遅延 | 予約が古くなり、枠の解放時に積み上がった許可が一斉に送られ得る | 枠を得た時点の時刻で判定するため、許可は積み上がらない |
| 待機中のクールダウン | 予約時に確定し、後から設定されたクールダウンを見ない | 最終判定でクールダウンを見る |
| 待機中の通信枠 | 占有しない | 占有しない（判定で送れなければ枠を返して待つ） |
| 同じ Connection の要求の順序 | 予約順 | Connection ごとの FIFO の順番［承認 Q-3］ |

#### 3.7.2 状態と時刻計算（案）

GCRA（Token Bucket と等価な仮想スケジューリング）で計算する。補充間隔は `T = 1 秒`、許容は `τ = (5 − 1) × T = 4 秒` とする。

```rust
struct ConnState {
    turn: tokio::sync::Mutex<()>,     // 同じ Connection の送信許可の順番（FIFO）
    bucket: std::sync::Mutex<Bucket>, // 判定と消費の排他区間（区間内で await しない）
}

struct Bucket {
    tat: Instant,        // 次のトークンの理論上の到着時刻
    cooldown: Cooldown,  // 429 によるクールダウン
}

enum Cooldown { None, Until(Instant), UntilRestart }

enum Ready { At(Instant), Never }

impl Bucket {
    /// 状態を変えずに、送信を判定できる最も早い時刻を返す。
    /// max(now, max(tat, now) − τ, クールダウンの終了)。UntilRestart なら Never。
    /// max(tat, now) − τ は checked_sub で求め、下回る場合は now とする。
    fn ready_at(&self, now: Instant) -> Ready;

    /// 最終判定とトークンの消費。呼び出し側は bucket のロックを取った後に now を取得して渡す。
    fn try_consume(&mut self, now: Instant) -> Decision {
        match self.ready_at(now) {
            Ready::At(t) if t <= now => match max(self.tat, now).checked_add(T) {
                Some(next) => { self.tat = next; Decision::Granted }
                None => { self.cooldown = Cooldown::UntilRestart; Decision::Refused }
            },
            Ready::At(t) => Decision::NotYet(t),
            Ready::Never => Decision::Refused,
        }
    }
}
```

- 新しい Connection の状態は `tat = now`（満杯）、`cooldown = None` で作る。`ready_at` は `max(tat, now)` を使う。そのため `tat <= now` の状態はすべて満杯と同じ判定になる。
- **溢れ［案］**: `Instant` の加算はすべて `checked_add` で行う。結果を表現できない場合は、その Connection を `UntilRestart` にする（送信を止める側に倒す）。クールダウンを短縮したり、panic したりしない。
- **［事実］** tokio の `Mutex` は FIFO で、`Semaphore` は要求した順に許可を渡す（公平）。

#### 3.7.3 送信の許可の擬似コード（案）

```rust
async fn acquire_send_slot(
    &self, conn: ConnectionId, not_before: Instant, deadline: Instant,
) -> Result<SendSlot, AcquireError> {
    // (0) 再試行の待機。通信枠も順番も持たない（P-5: 503 の待機は要求単位）。
    if not_before >= deadline { return Err(AcquireError::Deadline(Stage::Backoff)); }
    sleep_until(not_before).await;

    // (1) 状態の取得。表のロック中に Arc を複製する（3.7.5 節の回収と排他）。
    let state: Arc<ConnState> = self.limiter.state(conn)?; // 上限なら RateStateExhausted

    // (2) 同じ Connection の順番。待機の上限は全体の期限だけ（Q-10）。
    let turn = timeout_at(deadline, state.turn.lock()).await
        .map_err(|_| AcquireError::Deadline(Stage::Turn))?;

    // このページの試行でレート制限・クールダウンのために待った時間の累計（Q-10 の 60 秒上限）。
    let mut limited_wait = Duration::ZERO;
    loop {
        // (3) 状態を変えずに待つべき時刻を求め、通信枠を持たずに待つ（最終判定ではない）。
        let (ready, now) = {
            let bucket = state.bucket.lock()?;
            let now = Instant::now();
            (bucket.ready_at(now), now)
        };
        let at = match ready {
            Ready::Never => return Err(AcquireError::CoolingDown),        // UntilRestart
            Ready::At(at) => at,
        };
        let extra = at.saturating_duration_since(now);
        if limited_wait + extra > MAX_WAIT /* 60 秒 */ {
            return Err(AcquireError::WaitTooLong(reason_of(at)));        // トークンを消費しない
        }
        if at >= deadline { return Err(AcquireError::Deadline(Stage::RateLimit)); }
        limited_wait += extra;
        sleep_until(at).await;

        // (4) 同時通信枠を得る。待機の上限は全体の期限だけ（Q-10）。
        let permit = timeout_at(deadline, self.permits.clone().acquire_owned()).await
            .map_err(|_| AcquireError::Deadline(Stage::Permit))??;

        // (5) 最終判定。ロックを取った後に時刻を取得し、期限・クールダウン・レート制限の
        //     確認とトークンの消費を同じ排他区間で行う（区間内で await しない）。
        let decision = {
            let mut bucket = state.bucket.lock()?;
            let now = Instant::now();
            if now >= deadline { Decision::Expired } else { bucket.try_consume(now) }
        };
        match decision {
            Decision::Granted => {
                drop(turn); // 通信中は順番を保持しない（Q-3）
                return Ok(SendSlot { permit, state });
            }
            Decision::NotYet(_) => drop(permit), // 枠を返し、(3) から待ち直す
            Decision::Expired => return Err(AcquireError::Deadline(Stage::BeforeSend)),
            Decision::Refused => return Err(AcquireError::CoolingDown),
        }
    }
}
```

- **時刻の取得（R2-2）**
  - (5) の最終判定では、`bucket` のロックを取った後に `Instant::now()` を呼ぶ。期限の確認とトークンの消費は、同じ排他区間で同じ時刻を使う。ロックの前に取った時刻では確定しない。
  - (3) の時刻は待機の目安にだけ使う。ここで消費や拒否の確定はしない。ただし、60 秒・期限を超える場合の拒否は (3) で行う。時間は単調増加なので、古い時刻で求めた待機時間は実際の待機時間以下になり、上限を超える判定を見逃す方向には働かない。
- **60 秒の上限（Q-10）**
  - `limited_wait` は、このページの試行でレート制限・クールダウンのために計画した待機時間の累計である。ループのたびに加算し、減らさない。
  - そのため、待機中にクールダウンが延長され、待機時間を再計算しても、累計で 60 秒を超えた時点で打ち切る（上限を回避できない）。
  - 順番 (2) と通信枠 (4) の待機は累計に含めず、全体の期限だけを上限とする。
  - 再試行の待機 (0) は、3.6 節の `w <= 60 秒` で別に制限する。(0) の後に残るクールダウンだけが `limited_wait` に入るため、重複して数えない。
- `reason_of(at)` は、待機の原因がクールダウンの終了なら `cooling_down`、そうでなければ `rate_limit_wait_exceeded` を返す。
- `state.bucket.lock()?` は Mutex の poison を `transport.internal` にする。排他区間には panic し得る処理（索引、`unwrap`、溢れる演算）を置かない。
- 順番を持つ要求がいる間、同じ Connection の他の要求は通信枠の待ちに進まない。そのため、同じ Connection の多数の要求が枠の解放を一斉に待つことはない。枠を得ても送れずに返す (5) の `NotYet` は、通信枠の待ちの間にクールダウンが設定された場合などに限られる。
- **失敗時の付帯情報**: `get` は `AcquireError` を 3.1 節の表に従って戻り値に変える。初回なら `Err`（`attempts = 0`）とする。再試行なら、前の試行の結果に `stopped` を付けて返す。

#### 3.7.4 429 のクールダウン（R-2、R2-1）

**［承認 P-5］** 503 の待機は要求単位で、Connection 全体のクールダウンにしない。**［承認 Q-1・Q-2・Q-5・Q-11］**

**［案］** 429 を受けた要求は、応答のステータスとヘッダーを受けた時点で、次の更新を `bucket` の排他区間で行う。本文を読む前、応答を破棄する前、再試行するかどうかの判定の前に行う。

```rust
fn on_429(state: &ConnState, retry_after: RetryAfter) -> Result<(), Internal> {
    let mut bucket = state.bucket.lock()?;
    let now = Instant::now(); // 記録時刻。ロックの後に取得し、受信時刻以降の値で終了を早めない
    let until = match retry_after {
        RetryAfter::Valid(d) => now.checked_add(d),
        RetryAfter::Missing | RetryAfter::Invalid => now.checked_add(DEFAULT_429_COOLDOWN), // 60 秒
        RetryAfter::Unrepresentable => None,
    };
    match until {
        Some(end) => {
            bucket.cooldown = later_of(bucket.cooldown, Cooldown::Until(end)); // 短縮しない
            // 終了時点で最大 1 トークン相当から再開する（Q-2）
            match end.checked_add(τ) {
                Some(t) => bucket.tat = max(bucket.tat, t),               // 既存の制約を短縮しない
                None => bucket.cooldown = Cooldown::UntilRestart,
            }
        }
        None => bucket.cooldown = Cooldown::UntilRestart,
    }
    Ok(())
}
```

`later_of` は、`UntilRestart` を最も遅いものとして、遅い方を返す。

**再開時のトークン（R2-1）**: クールダウンの終了時刻を `E` とする。`tat = max(tat, E + τ)` により、時刻 `E` の判定可能時刻は `max(E, tat − τ)` で、`tat` が `E + τ` のままなら `E` になる。そのため、終了時点で最大 1 件の許可を出せる。その後は 1 秒ごとに 1 件で、長く使われなければ 5 件まで戻る。既存の `tat` が `E + τ` より後の場合（クールダウンの前に多く送っていた場合など）は、その制約を短縮しない。終了の直後にも送れないことがあるため、「最大 1 トークン相当」とする。

| 要件 | 対応 |
| --- | --- |
| クールダウン中は新たな許可を出さない | `try_consume` が `cooldown` を見る |
| 待機中の要求も再確認する | 全要求が、通信枠を得た後の `try_consume` で判定される（3.7.3 節の (5)） |
| 既存のクールダウンを短縮しない | `later_of` で遅い方を残す。`tat` も `max` で短縮しない |
| 正常な `Retry-After` が 60 秒を超えても保持する | 現在の取得は打ち切るが、クールダウンには指定の全期間を記録する |
| 表現範囲を超える指定 | `UntilRestart`［承認 Q-5］ |
| 再試行の回数を使い切った場合も反映する | 記録は再試行の判定より前に行う |
| 速やかに更新する | ヘッダーの受信直後、本文を読む前に記録する |
| 429 の後に別の取得が直ちに送信を続ける問題 | 同じ Connection の全取得は同じ状態を参照する。記録の後の許可はすべてクールダウンの後になる。`Retry-After` が欠損・不正・曖昧でも 60 秒を記録する［承認 Q-1］ |
| 現在の取得を打ち切っても維持する | クールダウンは Connection の状態にあり、取得の打ち切りで消えない。状態は 3.7.5 節の条件を満たすまで回収されない |

**時刻の区別（F-1）**:

| 時刻 | 定義 | 用途 |
| --- | --- | --- |
| 受信時刻 | 429 の応答のステータスとヘッダーを受けた時点の `Instant` | 現在の取得の再試行の待機（`not_before = 受信時刻 + w`）、`AttemptReport` |
| 記録時刻 | `on_429` が `bucket` のロックを取った後に取得した `Instant`。受信時刻以降 | クールダウンの終了時刻 `E = 記録時刻 + d`（`d` は `Retry-After` の時間、または 60 秒） |

**保証範囲（保証、F-1）**: IE が保証するのは、記録時刻から終了時刻 `E` より前までの間、`try_consume` がその Connection に新しい許可を出さないことである。
- `E` 以降は、クールダウンによる禁止は終わる。ただし、`tat`（Q-2 の最大 1 トークン相当）・順番・通信枠・期限の制約があるため、`E` ちょうどに必ず送信できるとは限らない。
- `UntilRestart` の場合は、プロセスの終了まで禁止する。
- 記録時刻より前に許可を得た要求は、送信を止められない。

| 状態 | 429 の記録時刻以降の挙動 |
| --- | --- |
| 記録の前に許可を得て、送信の準備中・送信中 | 止めない（送信済みの要求は取り消せない） |
| 記録の前に許可を得て、応答を待っている | 止めない。その応答が 429 なら同じ規則で記録する |
| 許可を得る前（再試行の待機、順番、レート制限、通信枠の各待ち） | `E` より前には許可を得ない。`E` 以降の許可を待つか、累計 60 秒・期限を超えるなら打ち切る |

記録の時点で許可を得ていて未完了の要求は、同じ Connection で高々 `5 + 30 = 35` 件である。これは、許可が 1 秒あたり 1 件（バースト 5）で、試行が 30 秒で終わるためで、理論上の上限である。実際には逐次のページングで 1〜2 件になる。

#### 3.7.5 状態の上限と回収（R-3）

**［承認 Q-4］** 状態数の上限は 65,536 件。安全に回収できない場合は新しい状態の作成を拒否する。

**［案］** Connection ごとの状態は `std::sync::Mutex<HashMap<ConnectionId, Arc<ConnState>>>` の表に置く。

| 項目 | 契約 |
| --- | --- |
| 状態の大きさ | 1 件あたり数百バイト程度（キー、Arc、2 つの Mutex、`Instant` 2 個）。上限まで使っても数十 MiB 以下。実測は負荷試験で行う（観測） |
| 回収の条件 | 次のすべてを満たす状態だけを表から除く。(a) `Arc::strong_count == 1`（表以外に参照がない。待機中・処理中の要求は Arc を持つ）。(b) `tat <= now`（バケットが満杯）。(c) クールダウンがない、または終了済み（`UntilRestart` は回収しない） |
| 回収が挙動を変えない根拠 | (b)・(c) を満たす状態は、新しく作る状態（`tat = now`、クールダウンなし）と同じ判定をする。回収・再生成でトークンが余分に補充されることはない |
| 回収の契機 | 状態の取得で新しいキーを追加するときに走査する。表の件数が閾値（初期 64、回収の後は `max(64, 残りの件数 × 2)`）以上の場合が対象。閾値が上限を超える場合は上限で走査する。上限に達している場合の頻度は次の行による |
| 上限到達時の走査の頻度（F-4） | 上限に達した状態で走査しても上限未満にならなかった場合、次の走査は前回の走査から 1 秒以上経った後の新しいキーの要求まで行わない。その間の新しいキーの要求は、走査せずに直ちに `transport.rate_state_exhausted` で失敗させる（O(1)）。既存のキーの取得は常に O(1) で、走査の頻度の制御の影響を受けない |
| 頻度の制御の採用理由（F-4） | 上限で毎回走査すると、新しいキーの要求ごとに 65,536 件の走査を表のロック中に行い、既存の Connection の状態の取得も待たせる。状態が回収可能になる契機は、時間の経過（`tat`・クールダウンの終了。GCRA の補充間隔は 1 秒）と参照の解放である。1 秒に 1 回の走査に制限すると、走査の費用は 1 秒あたり 1 回分に抑えられ、代わりに回収可能になってから最大約 1 秒、新しいキーが拒否され得る。検討した代替案のうち、回収可能になる時刻の索引を持つ案は、参照の解放を検知する仕組みが必要で構成が複雑になるため採らない。安全に回収できない状態の強制的な削除・追い出しは行わない［承認 Q-4］ |
| 上限に達した場合 | 回収しても上限以上なら、新しい Connection の要求を送らずに `transport.rate_state_exhausted` で失敗させる。既存の状態は追い出さない（クールダウン・残りのトークンを失わないため） |
| 時刻（R2-2） | 走査では、表のロックを取った後に取得した `now` を使い、各状態の `bucket` のロック中に (b)・(c) を判定する。`bucket` の更新は表のロックとは独立に起こり得るが、更新は `tat` とクールダウンを後ろへ進める方向だけで、ロックの中で判定するため見落とさない。時刻が実際より古い場合は (b)・(c) を満たしにくくなり、回収が減る方向（安全側）に働く。新しい状態の `tat` に古い時刻を使っても、`ready_at` が `max(tat, now)` を使うため満杯と同じ判定になる |
| ロックの順序 | 表 → `bucket` の順だけを許す。`bucket` のロック中に表をロックしない。どちらのロック中も `await` しない |
| 削除と再取得の競合 | `RateLimiter::state` による Arc の取得は表のロック中に行われるため、回収の判定と排他になる。要求が取得済みの Arc を drop する際に表のロックは不要なので、走査中も `strong_count` は減り得る。`strong_count > 1` と判定した状態はその走査では保持し、直後に最後の要求が Arc を解放した場合は次回以降の回収候補になる。`strong_count == 1` を観測した時点では表が唯一の所有者なので、同じ表のロック内で (b)・(c) を確認して回収できる。回収後に同じキーで作られた状態は、(b)・(c) により回収前と同じ送信許可の判定をする |
| Connection の削除・再登録 | Phase 2 の契約で、再登録は新しい UUID v7 になり、古い状態と衝突しない。同じ Todoist 利用者を再登録するとクールダウンは引き継がれない（残存リスク） |
| 再起動 | 状態はメモリだけにあり、再起動で失われる［承認］ |

#### 3.7.6 待機件数（P-6 との区別）

- **［承認 P-6］** Transport 独自の**待機件数**の上限は設けない。待機は期限で必ず終わる。件数は Phase 6 の取得処理の受付・同時実行数・メモリ予算で抑える。
- 3.7.5 節の上限は Connection の**状態数**の上限で、待機件数の上限とは別である。待機中の要求は自分の状態を参照しているため、状態数の上限で待機中の要求が失敗することはない。影響を受けるのは新しい Connection の要求だけである。

#### 3.7.7 許可の時刻と実際の送信時刻

- **許可・消費・送信の区別（F-2）**: 送信の許可とトークンの消費は、3.7.3 節の (5) の同じ排他区間で同時に起こる。reqwest の `send` の呼び出しは、その後に 3.3 節の手順 3〜4 で行う。許可の後でも、次の場合は実際にネットワークへ送信しないことがある。消費済みのトークンはどの場合も返さない。
  - 許可の直後、または要求の組み立ての後に、試行の期限を過ぎている（`send` を呼ばない。`attempts` は増えない。3.3 節、H1）
  - `send` の呼び出しの後、要求の書き込み前に Future が破棄された、または試行のタイムアウトに達した（`attempts` は増えるが、サーバーには届かない）
  - したがって、許可の数 ≧ `send` の呼び出しの数（`attempts`）≧ サーバーが観測した要求の数（hyper-util の内部再送を除く）である。
- **保証**: IE が保証するのは、許可を出した時刻（3.7.3 節の (5)）の間隔である。GCRA により、任意の長さ `t` の区間で同じ Connection に出す許可は、高々 `5 + ⌊t / 1 秒⌋` 件になる。
- **観測**: 実際にネットワークへ要求を書き込む時刻は、許可の後の接続の確立（名前解決、TCP、TLS。最大 10 秒）とプールの状況に左右される。新しい接続を作る要求の後に、プールの接続を再利用する要求が許可されると、サーバーに届く間隔は 1 秒より短くなり得る。IE はサーバー側で観測される送信間隔を保証しない。

### 3.8 同時通信数（R-6、R2-3）

- **［承認］** IE 全体の同時 HTTP 通信数を `tokio::sync::Semaphore` で制御し、上限は Config で変更できる。リトライ待機中は通信枠を持たない。
- **保証**: IE 内部の通信枠の占有数は、設定値以下である。通信枠は `OwnedSemaphorePermit` で持つ。送信の許可を得てから、本文の読み取りの完了・失敗・破棄までの間だけ持ち、破棄（キャンセルを含む）で返る。デコード・変換の間は持たない。
- **観測**: ソケット数、アイドル接続数、サーバー側の処理数は、Semaphore の上限と一致することを保証しない。

| 区分 | Semaphore との関係 |
| --- | --- |
| 通信中の要求の接続 | 通信枠の数以下 |
| アイドル接続（プール） | 通信枠とは独立。1 ホストあたり設定値まで、90 秒で破棄［承認 Q-8］。複数ホストを扱う将来は、合計がホスト数に比例する |
| 接続の確立中 | hyper-util は既定で happy eyeballs（300 ms）を使う［事実］。確立中は、1 要求あたり一時的に 2 本のソケットを開き得る |
| キャンセル・失敗・再試行対象の応答の破棄の後 | reqwest・hyper が接続を閉じる時期、OS 上の終了処理（TIME_WAIT など）は IE が制御しない |
| サーバー側の処理 | IE が破棄した要求も、サーバー側では処理が続き得る |

ソケット数・ファイル記述子数は負荷試験で観測する（10.5 節）。Config の上限 128 は、資源の安全性を保証する値ではない。

### 3.9 本文の読み取りと上限（R-8）

**［承認］** 正常本文 32 MiB、エラー本文 64 KiB、1 リソースの累積本文 128 MiB。`Content-Length` の事前確認と逐次読み取りの両方で制限する。

**［案］**:

| 項目 | 契約 |
| --- | --- |
| 1 応答の上限 | 2xx は `min(32 MiB, 累積の残り)`、2xx 以外は `min(64 KiB, 累積の残り)` |
| 事前確認 | `Content-Length` が上限を超えたら本文を読まない |
| 逐次読み取り | `Response::chunk()` で読む。チャンクを受け取るたびに、このページで受け取ったバイト数（`body_bytes_read`）に加える。次に、格納済みのバイト数とチャンクの和を `u64::checked_add` で求め、1 応答の上限または累積の残りを超えるなら、そのチャンクを格納せずに読み取りを中止し、応答を破棄する。上限ちょうどは受理する。溢れは上限超過として扱う |
| 3 つのバイト数（F-3） | (1) サーバーが送信したバイト数: モックだけが観測する。IE は数えない。(2) Transport が読み取ったバイト数（`body_bytes_read`）: `chunk()` が返したバイトの合計。HTTP/1.1 のチャンク転送の枠を除いた後のバイトで、展開しない。上限超過を検出したチャンクと、試行の期限の後に得たチャンクも含む。(3) バッファに格納したバイト数（`body_bytes_stored`）: 上限内として受理し、バッファに加えたバイトの合計。上限超過を検出したチャンクと、期限の後に得たチャンクは含まない。常に (3) ≦ (2) ≦ (1) |
| 上限超過を検出したチャンク | (2) には加え、(3) と `BodyBudget` には加えない。チャンクは破棄する |
| 試行の期限の後に得たチャンク（R2-M1） | (2) には加え、(3) と `BodyBudget` には加えない。それまでに格納・計上した分は保つ。上限の判定はせず、読み取りはタイムアウトとする（3.4 節） |
| 計数の対象 | (2)・(3) とも、Transport が読んだすべての試行を対象とする。2xx、最終の 2xx 以外、途中で失敗した試行（切断・タイムアウトまでに読んだ分）を含む。`BodyBudget` は (3) の分だけ減る（失敗した試行で格納した分を含む）。本文を読まない応答（再試行対象のステータス、`Content-Length` による事前の超過）は (2)・(3) とも 0 |
| 計数しないもの（観測） | ヘッダー、チャンクの枠、TLS のレコード、IE が中止した後に hyper・OS が既に受信していた分。ネットワークの受信量は計数より多い。hyper は 1 接続あたり最大約 400 KiB（`8192 + 4096 × 100` バイト）の読み取りバッファを持つ［事実］ |
| 2xx の超過 | 1 応答の上限なら `transport.body_too_large`、累積なら `transport.resource_bytes_exceeded`。再試行しない |
| 2xx 以外の超過 | 1 応答の上限なら `ResponseBody::TooLarge`。累積の超過なら `transport.resource_bytes_exceeded` とし、`report.last_status` と `report.retry_after` を残す |
| 2xx 以外の読み取り失敗 | `ResponseBody::Unavailable`。ステータスを保持する |
| ステータス・`Retry-After` の保持 | どちらも本文を読む前に取り出す。本文の結果にかかわらず失わない |
| 再試行対象のステータス | 本文を読まずに破棄する。計数は 0 |
| バッファ | `Content-Length` があればその値（上限以下）で予約する。なければ、容量を 1 応答の上限で頭打ちにして伸ばし、容量が上限を超えないようにする |
| ヒープ使用量との関係 | 本文のバイト上限はヒープ使用量の上限ではない。`Vec` の伸長中は古い確保と新しい確保が同時に存在する（一時的に上限の約 1.5 倍）。DTO・Domain 値・ID の集合も加わる（6.6 節） |

### 3.10 キャンセル（案）

| 資源 | 呼び出し側が Future を破棄した場合 | 区分 |
| --- | --- | --- |
| 同時通信枠 | `OwnedSemaphorePermit` の破棄で直ちに返る | 保証 |
| 順番（`turn`） | `MutexGuard` の破棄で返り、次の要求が進む | 保証 |
| Connection の状態 | Arc の破棄で参照が減る。3.7.5 節の条件を満たせば回収の対象になる | 保証 |
| 消費済みのトークン | 返さない（送信間隔を縮めない側に倒す）。許可の後に破棄された場合も同じ（F-2） | 保証 |
| 待機 | `sleep`・`timeout_at` の破棄で終わる | 保証 |
| 本文のバッファ | 破棄で解放する | 保証 |
| ヘッダー値の一時バッファ | 破棄時に消去する（4 章） | 保証 |
| 接続・ソケット | reqwest・hyper が閉じる。閉じる時期、プールへ戻さないこと、サーバー側の処理の継続は IE の保証の外にある | 観測 |

Provider は DB を扱わないため、Provider の Future を破棄しても、IE 側に後始末は残らない。

### 3.11 下位ライブラリの内部再送と試行回数（R-7）

- **［案］** IE の「試行」は、`HttpClient::get` の中で送信の許可（3.7.3 節）を得て、reqwest に 1 回送信を依頼すること（`RequestBuilder::send` の 1 回の呼び出し）と定義する。最大 3 試行と `AttemptReport.attempts` はこの呼び出しの回数で数える。トークンは許可のときに 1 つ消費し、`send` を呼ばなかった場合も返さない（3.7.7 節、F-2）。
- **［事実］** `retry(reqwest::retry::never())` で reqwest の再試行ポリシーを無効にできる。HTTP/2 を使わないため、reqwest の既定の再送の対象（HTTP/2 の GOAWAY・REFUSED_STREAM）はもともと生じない。
- **［事実］** 下位の hyper-util は `retry_canceled_requests`（既定 true）により、再利用したアイドル接続が「要求の書き込みを始める前に」使えないと判明した場合、要求を別の接続で送り直す（hyper-util の文書）。reqwest 0.13.5 はこの設定を公開しておらず、IE から無効にできない。
- **保証範囲** IE が保証するのは、IE の試行回数とトークンの消費が上記の定義に従うことだけである。
  - hyper-util の内部再送は、IE の試行回数・トークンに数えない。
  - サーバー側で観測される要求の回数を、IE は断定しない（観測）。
  - 書き込みの開始後に接続が切れた場合は、hyper-util の文書では内部再送の対象外とされる。これは IE の再試行（試行回数とトークンを消費する）として扱う。

## 4. 外部アクセストークン（R-5）

**［承認］** 外部アクセストークンについて、次のことが承認済みである。
- Security の秘密型とし、呼び出しごとに参照を渡す。
- `Debug` はマスクし、`Display`・`Clone`・`Serialize` を実装しない。
- 所有する秘密メモリは、破棄時にゼロ化する。
- ヘッダーは Sensitive にする。原文をログ・エラーに含めない。
- HTTP スタック内のコピーの消去は保証しない。
- OAuth の更新・暗号化保存・接続管理は Phase 5 で扱う。

**［承認 Q-9］** 1〜4,096 バイトで、RFC 6750 の `b64token` に準拠する。

**Rust の API とメモリの挙動［事実］**:

- `String::into_bytes` は、同じ確保をそのまま `Vec<u8>` として返し、複製しない。
- `Vec::into_boxed_slice` は、容量が長さより大きい場合に縮小のため再確保する。再確保では内容が移り、古い確保は消去されずに解放され得る。
- `Zeroizing<T>` は内側の値を取り出す関数を持たない。現行の zeroize は `alloc` が無効で、`Zeroizing<String>`・`Zeroizing<Vec<u8>>` は使えない（2.3 節）。
- zeroize は `alloc` なしでも、`[u8]` と `[MaybeUninit<u8>]` の消去を提供する。

**［案］** 実装契約:

| 項目 | 契約 |
| --- | --- |
| 所有型 | `ExternalAccessToken { bytes: Vec<u8> }`（非公開）。生成後に伸長・縮小・複製をしない |
| 生成 | `ExternalAccessToken::new(value: String) -> Result<Self, InvalidExternalToken>`。`into_bytes` で確保をそのまま受け取り、その場で検証する。複製・再確保をしない |
| 検証失敗 | 受け取ったバッファを容量ごと消去してから、エラーを返す |
| 消去 | `Drop` で `bytes.as_mut_slice().zeroize()` と `bytes.spare_capacity_mut().zeroize()` を行い、容量の全体を消去する。zeroize の `alloc` を必要としない |
| 長さ | 1〜4,096 バイト［承認 Q-9］ |
| 文字種 | RFC 6750 の `b64token = 1*( ALPHA / DIGIT / "-" / "." / "_" / "~" / "+" / "/" ) *"="`。先頭から 1 文字以上の許可文字（英数字と `-` `.` `_` `~` `+` `/`）が続き、その後に 0 個以上の `=` だけが続く。`=` だけの値、`=` の後に許可文字がある値、空白・制御文字・ASCII 以外を拒否する［承認 Q-9］ |
| エラー | `InvalidExternalToken`。長さか文字種かだけを示す固定メッセージで、値・位置を含めない |
| `Debug` | `ExternalAccessToken(<redacted>)` の固定表示 |
| ヘッダー | 次の手順で作る。reqwest の `bearer_auth`（内部で消去されない `String` を作る）は使わない。<br>1. `Vec::with_capacity(7 + len)` に `Bearer ` とトークンを入れる。容量が足りるため再確保しない。<br>2. `HeaderValue::from_bytes` で作り、`set_sensitive(true)` を付ける。<br>3. 一時バッファを容量ごと消去する。 |
| 公開範囲 | バイト列を返す関数は `pub(crate)` にし、Transport だけが使う |

| 区分 | 範囲 |
| --- | --- |
| IE が消去する（保証） | `ExternalAccessToken` が所有する確保（容量の全体）、ヘッダー値を作る一時バッファ |
| IE が消去できない | 呼び出し元が `String` を作る過程で残した確保（伸長の前の領域など）、`HeaderValue` の内部の確保（`from_bytes` が複製する）、hyper・rustls・OS の送信バッファ、スワップ・コアダンプ |

## 5. Config

**［承認 P-7・P-8］**:

| 項目 | 内容 |
| --- | --- |
| 設定名 | `IE_HTTP_MAX_CONCURRENT_REQUESTS` |
| 既定値・範囲 | 既定 16、範囲 1〜128。負荷試験の後に再評価する |
| 検証・反映 | 起動時に読み、検証し、再起動で反映する |
| 組み込み | Phase 4 は Config の読み込み・検証、`HttpClient::new`、試験まで。`ie serve` への組み込みは Phase 6 |

**［案］**:

| 項目 | 案 |
| --- | --- |
| 型 | `Config.http_max_concurrent_requests: MaxConcurrentRequests`（3.1 節） |
| 範囲の強制 | `MaxConcurrentRequests` のフィールドは非公開で、生成は範囲を検査する `new` と `DEFAULT` だけにする。`HttpClient::new` は `MaxConcurrentRequests` だけを受け取る。そのため、直接生成で 1〜128 の検証を回避できない。試験も同じ `new` を使う |
| 検証 | 既存の設定と同じく、OS 環境変数・`.env` から読み、10 進の整数として解析する。範囲外・数値以外は `ConfigError::Invalid`（`expected: "a request count from 1 to 128"`）で拒否する |
| Compose | 現行の `compose.yaml` は PostgreSQL だけを起動し、IE はホストで動くため、Compose への反映は不要。`.env.example` とルート README の設定表に追加する（4A） |
| 範囲の意味 | 128 は、IE が同時に通信中として扱う処理数の上限である。ソケット数・ファイル記述子数の上限を保証しない（3.8 節） |

## 6. Todoist Provider

### 6.1 公開インターフェースと接続先（案）

```rust
/// 本番の接続先。コンパイル時の定数で、実行時に変更できない。
const TODOIST_API_BASE: &str = "https://api.todoist.com/";

#[derive(Clone)]
pub(crate) struct TodoistClient {
    http: HttpClient,
    base_url: Url, // new では TODOIST_API_BASE。cfg(test) の生成関数だけが差し替える
}

pub(crate) struct FetchRequest<'a> {
    pub connection: ConnectionId,
    pub token: &'a ExternalAccessToken,
    pub deadline: tokio::time::Instant,
}

impl TodoistClient {
    pub fn new(http: HttpClient) -> Self;
    #[cfg(test)]
    fn with_base_url(http: HttpClient, base_url: Url) -> Self;
    pub async fn fetch_projects(&self, request: FetchRequest<'_>)
        -> Result<Fetched<TodoistProject>, TodoistError>;
    pub async fn fetch_tasks(&self, request: FetchRequest<'_>)
        -> Result<Fetched<TodoistTask>, TodoistError>;
}

pub(crate) struct Fetched<T> {
    items: Vec<T>,       // 全ページの検証済み Domain 値
    report: FetchReport, // 7.5 節
}
```

- **［承認］** 具体型とし、共通 trait を作らない。Storage を呼ばず、トークンを保持しない。
- **接続先の契約［案］**:
  - Provider は、固定の接続先（定数の `TODOIST_API_BASE`）と固定のパス（`api/v1/projects`・`api/v1/tasks`）から URL を組み立てる。
  - 可変なのはクエリ（`limit` と `cursor`）だけで、`query_pairs_mut().append_pair` で加える。クエリのエンコードは、スキーム・ホスト・パスを変えられない。
  - 呼び出し側が URL を渡す公開の経路はない。
  - 試験用の接続先の差し替えは `cfg(test)` の `with_base_url` だけで、本番ビルドに含まれない。
- **任意の URL への送信［案］**: `HttpClient::get` は型の上では任意の `Url` を受け取れる。外部アクセストークンを任意の送信先へ送れないことは、次の 3 点で担保する。
  - `HttpClient::get`・`HttpRequest` を `pub(crate)` にし、クレートの外から呼べないようにする。
  - クレート内で `get` を呼ぶのは Provider だけとし、独立レビューで確認する。
  - 本番の Client は `https_only(true)` とリダイレクトの無効化により、HTTPS 以外の送信先とリダイレクト先へ送らない。

  Transport は接続先のホストを検査しない（サービスを知らないため）。
- **［案］** `Fetched::into_items` で `Vec<T>` を取り出し、Phase 6 が `replace_todoist_*(&items)` に渡す。`TodoistClient`・`FetchRequest`・`Fetched` は `Debug` を実装しない（`Fetched` は利用者データを含む）。`FetchReport` は数値だけを持つので、`Debug` を derive してよい。

### 6.2 ページング（案）

1. `BodyBudget` を 128 MiB で作る。カーソルの集合、ID の集合、結果の `Vec` を空で作る。Tasks の取得では、ラベルの累積件数の残りを持つ `LabelBudget` を 1,000,000 件で 1 つ作り、全ページで共有する［承認 N-3］。
2. URL は `{base}api/v1/projects` または `{base}api/v1/tasks`、クエリは `limit=200` とする。2 ページ目以降は `cursor=<前回の next_cursor>` を `append_pair` で加える（`application/x-www-form-urlencoded` のエンコード）。絞り込みパラメータは送らない。
3. `HttpClient::get` を呼び、6.3 節でステータスを分類する。
4. 2xx の本文をページ DTO にデコードする（6.4 節）。`results` の件数が 200 を超えると `todoist.invalid_page`、1 タスクの `labels` が 1,024 件を超えると `todoist.invalid_field`、取得全体のラベルが 1,000,000 件を超えると `todoist.too_many_labels` になる。いずれもデコード中に判定する。デコードの後、本文の `Vec<u8>` を破棄する。
5. 累計が 100,000 件を超えたら `todoist.too_many_items` とする。
6. 各要素を Domain に変換する（6.5 節）。ID がページ内・ページ間で重複したら `todoist.duplicate_id` とする。
7. `next_cursor` を確認する。
   - 明示的な `null` なら 9 へ進む。
   - 文字列の場合、空文字または 1,024 バイト超［承認 Q-6］なら `todoist.invalid_cursor`、既出なら `todoist.cursor_cycle` とする。
   - ページ数が 1,000 に達していれば `todoist.too_many_pages` とする。
8. 次の URL を組み立てる。エンコード後の URL 全体（`Url::as_str()` のバイト数）が 4,096 バイトを超えたら、`todoist.invalid_cursor` とする［承認 Q-6］。期限を確認して 2 へ戻る。
9. 期限を確認する。過ぎていれば `todoist.deadline_exceeded` とし、全ページが揃っていても成功を返さない。期限内なら `Fetched` を返す。

- 途中のどの失敗でも、それまでの結果を破棄してエラーを返す［承認］。
- カーソルは、要求パラメータのパターンでは検証しない［承認］。Todoist の例のカーソルは 40 文字台で、要求ヘッダーの合計の上限は 65 KiB である［事実］。
- 重複は拒否し、同一内容の重複除去は行わない［承認］。

### 6.3 ステータスの分類（案）

| ステータス | 扱い | コード |
| --- | --- | --- |
| 200 | ページとして処理する | — |
| 200 以外の 2xx、3xx、その他 | 想定外の応答（リダイレクトは追従しない） | `todoist.unexpected_status` |
| 400 | 要求不正 | `todoist.bad_request` |
| 401 | 認証失敗。再試行しない。トークンの更新は Phase 5・6 | `todoist.unauthorized` |
| 403 | 権限不足 | `todoist.forbidden` |
| 404 | 見つからない | `todoist.not_found` |
| 429 | Transport の再試行・打ち切りの後の最終応答 | `todoist.rate_limited` |
| 5xx | Transport の再試行・打ち切りの後の最終応答 | `todoist.server_error` |

200 だけを成功とするのは、両一覧の OpenAPI が 200 だけを成功として宣言するため［事実］。

**外部エラー識別子（R-4）［承認 Q-7］**:
- 2xx 以外で本文が `Complete` の場合だけ、JSON の `error_tag` を読む。
- 値が次の許可リストに完全一致する場合だけ、`ErrorTag` の列挙値として記録する。それ以外は原文を保持せず、`ErrorTag::Unknown` とする。
- `error`（文言）、`error_extra`、`event_id` は読まない。
- 本文の JSON が不正でも、ステータスによる分類は変えない。

| `ErrorTag` | Todoist の値 | 許可の根拠（公式資料の記載） |
| --- | --- | --- |
| `InvalidArgumentValue` | `INVALID_ARGUMENT_VALUE` | Pagination ガイドの、不正なカーソル・`limit` のエラー例 |
| `Unauthorized` | `UNAUTHORIZED` | Authorization ガイドの、期限切れトークンのエラー例 |
| `NotFound` | `NOT_FOUND` | Migrating from v9 の、REST のエラー応答の例 |
| `PremiumOnly` | `PREMIUM_ONLY` | OpenAPI に `error_tag` として記載 |
| `Unknown` | 上記以外 | 原文を記録しない |

新しい識別子は、公式資料で固定の語彙であることを確認し、承認を得てから追加する。

### 6.4 DTO とデコード（案）

**［承認］** Provider 内の非公開 serde DTO で、構造・型・存在を検証する。
- 必須の欠損、許容されない null、型不一致、既知属性の重複を拒否する。
- 未知フィールドは無視する。
- 暗黙の型変換・根拠のない既定値の補完をしない。

**［承認 P-10］** serde_path_to_error で、既知のフィールド名と配列インデックスに限った安全なエラー位置を記録する。**［承認 Q-12］** 全属性を `Field<T>` で受け、Domain の既存の契約は変更しない。

**serde の挙動［事実］**:
- serde_json の `deserialize_struct` は、JSON のオブジェクトに加えて配列も受け付け、配列は derive した構造体のフィールドの順に読む（`src/de.rs`）。
- serde の derive は、`#[serde(default)]` のフィールドが配列の要素に足りない場合、既定値で埋める。
- そのため、全属性を `#[serde(default)]` の `Field<T>` にすると、`[]` や `[1, 2]` がオブジェクトとして受理されてしまう。

| 項目 | 契約 |
| --- | --- |
| 3 状態 | `enum Field<T> { Missing, Null, Value(T) }`。`#[serde(default)]`（既定は `Missing`）と、`Option<T>` として読んで `Null`・`Value` にするデシリアライズ関数を組み合わせる |
| オブジェクトの保証 | 最上位のページと各要素（`due`・`deadline`・`duration` の入れ子のオブジェクトを含む）を、オブジェクトだけを受理する読み取りで読む。derive した DTO は、ラッパーの `Deserialize` が `deserialize_map` を呼び、その `visit_map` が `serde::de::value::MapAccessDeserializer` を通して読む。Tasks のページと要素は、手動の `DeserializeSeed` が `deserialize_map` を呼ぶ（下記）。配列・数値・文字列などのオブジェクト以外は型不一致になる |
| 要素の属性 | すべて `Field<T>` で受け、存在・NULL の検査は変換で行う［承認 Q-12］。欠損した属性の名前を、serde のメッセージを解析せずに固定の名前で報告できる。<br>- 必須・非 NULL は `Value` だけを受け付ける。<br>- 必須・NULL 可は `Null`・`Value` を受け付ける。<br>- Phase 2 の欠損例外は、その表に従う。 |
| ページ | `struct PageDto<T> { results: Field<BoundedVec<T, 200>>, next_cursor: Field<String> }`。`results` が `Missing`・`Null` なら `todoist.invalid_page`、`next_cursor` が `Missing` なら `todoist.invalid_cursor` |
| 1 ページ 200 件の上限 | `BoundedVec<T, N>` の `visit_seq` は、N 件までを読む。N + 1 件目は `next_element::<IgnoredAny>()` で存在だけを確認し、あれば `invalid_length` のエラーにする。N + 1 件目以降の値を作らず、`size_hint` で事前に確保しない（容量は最大 N 件分）。`results` は `N = 200`。デコードの後に件数を検査する方式は、32 MiB の本文に小さな要素が多数あると、DTO が本文の何倍ものメモリを使うため採らない |
| 1 タスクあたりの `labels` の上限 | 1 タスクあたり最大 1,024 件［承認 N-1］。1,024 件ちょうどは受理し、1,025 件目の存在を `IgnoredAny` で確認した時点でデコードを失敗させる。1,025 件目の `String` は作らない。超過・型不一致（配列でない、要素が文字列でない、要素が `null`）はエラー位置 `results[i].labels`（要素の型不一致は `results[i].labels[j]`）の `todoist.invalid_field` で、取得全体を失敗させる。値（ラベル名）はエラー・ログに含めない。Config 化しない |
| 取得全体のラベルの累積件数の上限 | 1 リソースの取得全体で最大 1,000,000 件［承認 N-3］。1,000,000 件ちょうどは受理し、1,000,001 件目の存在を確認した時点でデコードを失敗させる。1,000,001 件目の `String` は作らない。コードは `todoist.too_many_labels`、エラー位置は `results[i].labels`。Config 化しない暫定の防御値 |
| ラベルの読み取り（N-1・N-3） | 次の手順で、両方の上限をデコード中に検証する。<br>- `LabelBudget { remaining: Cell<u32>, exceeded: Cell<Option<LabelLimit>> }` を、取得ごとに 1 つ作る（`remaining` の初期値 1,000,000）。`LabelLimit` は `PerTask`・`Total` の 2 値。<br>- serde の derive はフィールドに状態を渡せないため、Tasks のページ・要素・`labels` は `DeserializeSeed` を手動で実装し、`&LabelBudget` を渡す（ページ → `results` → 要素 → `labels`）。Projects は derive のままとする。<br>- `labels` の `visit_seq` は、各要素を読む前に (1) このタスクの件数が 1,024 件に達したか、(2) `remaining` が 0 かを確認する。<br>- どちらかに当てはまれば `next_element::<IgnoredAny>()` で次の要素の有無だけを確認する。あれば、`exceeded` に `PerTask`（(1) を優先）または `Total` を記録してデコードを失敗させ、なければ終える。<br>- どちらにも当てはまらなければ `next_element::<String>()` で 1 件読み、読めた場合だけ件数に 1 を加え、`LabelBudget::accept()` で残りを 1 件減らす。<br>- `remaining` を変えるのは `accept()` だけで、内部の `checked_sub(1)` で 1 件だけ減らす。0 のときは状態を変えずに `Err(LabelLimit::Total)` を返し、panic・折り返しを起こさない（(2) を確認済みのため、`labels` の読み取りでは起きない）。呼び出し側が残りを任意の値に設定する手段はなく、残りは増えない。試験だけが `#[cfg(test)]` の `with_remaining`（`TOTAL` 以下に限る）で途中の残りから始める［R1-N03］。<br>- 件数・残りは `u32` で、減算は上限との比較の後に行う。累積件数（`accepted()`）は `1,000,000 − remaining` で求め、残りが 1,000,000 を超えないため溢れない。<br>- 4C は取得ごとに `LabelBudget::new()` で作り、各ページの `decode::tasks` に共有参照で渡し、失敗の時点の `labels_before` と `FetchReport` の累積件数に `accepted()` を使う（7.2・7.5 節）。<br>- 手動の `visit_map` は、既知のキーを `&'static str` の一覧と照合する。重複したキーは `duplicate_field` のエラーにし、未知のキーは `IgnoredAny` で読み飛ばす。欠損した属性は `Field::Missing` とする（Q-12 の契約は変えない） |
| 二重計数の防止 | `LabelBudget` は 2xx の最終応答の本文をデコードするときだけ減る。Transport の再試行（3.5 節）はデコードの前に完了し、失敗した試行や再試行対象の応答の本文はデコードしないため、同じページのラベルを 2 回数えない。デコードに失敗した場合は取得全体が失敗するため、残りを戻す処理は不要 |
| 型 | 整数は保存型（`i32`、優先度は `i16`）で受け、範囲外は serde のエラーとする。真偽値は `bool`（0・1 を拒否）。文字列は `String`。数値の文字列や文字列の数値を変換しない |
| 重複キー | derive した構造体は、同じキーを `duplicate field` で拒否する。手動の `visit_map` も同じキーを `duplicate_field` で拒否する。`#[serde(flatten)]`・untagged enum は使わない |
| 未知フィールド | `deny_unknown_fields` を付けない |
| Projects の 2 形式 | 両形式の属性を 1 つの DTO に `Field<T>` で持ち、`workspace_id` の有無で判別する。各形式の必須・禁止属性は変換で検査する。個人用の `folder_id` は欠損だけを受理し、`null` を含めて属性があれば `todoist.invalid_field`（位置 `results[i].folder_id`）とする［承認 B4-2］。ワークスペース用の `folder_id` は必須の文字列または `null`（Phase 2 のまま） |
| `Debug` | DTO は `Debug` を derive しない（利用者データを含む） |
| 所有権 | DTO の `String`・`Vec` を `into_iter` と構造体の分解で Domain へ移し、複製しない |

**可変長の値の確認（N-1）［案］**: Todoist の応答で、件数・長さが入力によって変わる値を次のとおり確認した。

| 値 | 上限 | 適用する時点 |
| --- | --- | --- |
| ページの `results` | 200 件［承認］ | デコード中（`BoundedVec`） |
| 1 タスクの `labels` | 1,024 件［承認 N-1］ | デコード中（`labels` の `DeserializeSeed`） |
| 取得全体のラベル | 1,000,000 件［承認 N-3］ | デコード中（`LabelBudget` をページ間で共有） |
| Projects・Tasks のその他の既知の属性 | 配列の属性はない（[Phase 2 の属性表](phase-2.md#todoist-projects) で配列は `labels` だけ）。`due`・`deadline`・`duration` は固定の属性を持つオブジェクト | — |
| 未知のフィールド（配列・オブジェクトを含む） | 値を保持しない。serde の derive と手動の `visit_map` は、未知のフィールドを `IgnoredAny` で読み飛ばし、値を作らない［事実］。読み飛ばしは入れ子の深さを数えず、128 段の制限を受けない。IE 独自の深さの上限は設けない［承認 B4-4］。資源の消費は下記の「未知の属性の入れ子」のとおりで、本文の大きさに比例するが、本文の上限（32 MiB）はヒープの厳密な上限ではない［R1-N01］ | デコード中 |
| 2xx 以外の本文 | 64 KiB［承認］。`error_tag` だけを読み、他は `IgnoredAny` で読み飛ばす | 読み取り中・デコード中 |
| 文字列の長さ（`content`・`description`・ラベル名・カーソルなど） | 個別の上限は設けない（カーソルは 1,024 バイト［承認 Q-6］）。長さは本文の上限（32 MiB・累積 128 MiB）で抑えられ、1 本文バイトあたり 1 バイトを超えて増えない（確保の端数を除く） | 読み取り中 |
| カーソルの集合、ID の集合 | 1,000 件［承認］、100,000 件［承認］ | ページごと |

**デコードの手順［案］**:

```rust
let mut de = serde_json::Deserializer::from_slice(&body);
let page: PageDto<ItemDto> = serde_path_to_error::deserialize(&mut de)
    .map_err(classify_decode_error)?;
de.end().map_err(|_| TodoistError::InvalidJson)?; // 末尾の余分な JSON を拒否（空白だけは許す）
```

- **［事実］** `serde_json::Deserializer::end` は、値の後に空白以外のデータが残っていればエラーを返す。`serde_json::from_slice` が行う検査と同じで、serde_path_to_error を使っても末尾のデータは受理しない。
- **［事実］** serde_json は既定で、値を読むときの入れ子の深さを 128 に制限する（下記の「未知の属性の入れ子」の 1）。`IgnoredAny` による未知の属性の読み飛ばしには適用されない（同 2）。

**未知の属性の入れ子［事実・承認 B4-4］**: serde_json 1.0.154 の `src/de.rs` と 4B の試験で確かめた。IE は `unbounded_depth` の feature を有効にしていない。

1. **通常のデシリアライズの深さの制限**: 値を読む `deserialize_seq`・`deserialize_map` などは、`check_recursion!` で残りの深さ（初期値 128）を 1 つ減らしてから再帰する。0 になると `RecursionLimitExceeded`（`classify()` は `Syntax`）になる。配列を 127 段入れ子にした値は `serde_json::Value` に読めるが、128 段は失敗する。IE が値を読む属性の入れ子は最大 4 段（ページ → `results` → 要素 → `due` などのオブジェクト・`labels`）で、この制限には届かない。
2. **`IgnoredAny` による読み飛ばし**: `deserialize_ignored_any` は `ignore_value` を呼ぶ。`ignore_value` は再帰せずに 1 つのループで値を読み飛ばし、深さを数えない。このため、未知の属性の下の 128 段を超える入れ子も受理する。構文は検査する（括弧の対応、区切り、キーが文字列であること、リテラル、数値の形式、文字列の終わり）。数値の範囲は検査しない（`1e400` も読み飛ばす）。読み飛ばした値の下の位置は記録されず、エラーの位置は未知のキーの `?` になる。
3. **ヒープの使用量［R1-N01 で訂正］**: 読み飛ばしはコールスタックを使わない代わりに、開いている配列・オブジェクトの種類を Deserializer の内部バッファ（`scratch: Vec<u8>`）に 1 段 1 バイトで積む。
   - 論理的な使用量（積んだバイト数）は、その時点で開いている入れ子の段数に等しい。正常な（閉じた）入れ子では、段数は本文のバイト数の半分以下である。閉じ括弧を欠いた不正な入力（`[` だけが続く本文など）では、段数は本文のバイト数近くに達し得る。
   - 実際の確保容量は論理的な使用量と区別する。`Vec` の容量は伸長のたびに倍になるので、使用量の最大約 2 倍になり得る。伸長で領域が移るときは、旧・新の領域が一時的に並存する。これに、アロケーターの管理領域と、ページ単位で確保される RSS の増加が加わる。
   - 計測は次の 2 つがあり、測定条件・指標が異なり得るため、値を比べたり合わせたりしない。条件をそろえた計測は 4D の S12 で行う（10.5 節）。
     - **独立レビュー R1 の報告値**（serde_json 1.0.154 を使う別のクレートでの計測。指標は報告の「確保量のピーク」。そのほかの測定条件は本書では確かめていない）: 閉じた入れ子は本文 8,388,608 B で 4,194,304 B、閉じない入れ子は本文 8,388,608 B で 8,388,656 B、本文 33,554,431 B で 33,554,480 B（`Eof` で失敗）。IE を通して、未知の属性の下に閉じない開き括弧を 1,000,000 個置いた本文は、位置 `?` の `todoist.invalid_json` になった。
     - **実装担当の再現の計測**（serde_json 1.0.154、macOS、リリースビルド。IE のコードではなく、同じ Deserializer の組み合わせ。指標は確保の要求の最大と最大 RSS）: 32 MiB 弱の本文で、閉じた入れ子（約 1,678 万段）は確保の要求の最大が 24.0 MiB、ピーク RSS の増加が約 32 MiB だった。閉じ括弧のない入れ子（約 3,355 万段）は確保の要求の最大が 48.0 MiB、ピーク RSS の増加が約 64 MiB で、本文の終わりで `Eof`（`todoist.invalid_json`）になった。
     - どちらの値も [Phase 4 の記録](phase-4-record.md#4b-の-r2-前の文書の最終修正) にある。
   - このため、32 MiB の本文の上限は、このバッファの確保量の厳密な上限を保証しない。閉じ括弧のない本文では、どちらの計測でもそれぞれの指標の値が本文の大きさを上回った（R1 の報告値は本文 33,554,431 B に 33,554,480 B、再現の計測は 32 MiB 弱の本文に 48.0 MiB）。本文の上限はプロセス全体のヒープの上限でもない（6.6 節）。バッファの容量はデコードの終わり（Deserializer の破棄）まで残る。
4. **CPU 時間**: 読み飛ばしは本文を先頭から 1 回たどるだけで、時間は読み飛ばすバイト数に比例する。32 MiB の本文の全体が深い入れ子でも、ページのデコードの時間に含まれ、6.7 節の期限の保証の限界（1 ページ分）の内側にある。

再帰しないことは、資源を消費しないことを意味しない。深い入れ子を持つ本文と、閉じ括弧を欠いた不正な本文の解析時間・メモリ使用量・エラー分類は、負荷試験 S12 で測る（10.5 節）。IgnoredAny の使い方、本文の上限、製品コードは変えない［R1-N01］。

**エラーの分類の根拠［案］**:
- serde_path_to_error は、エラーが起きた位置を `Segment`（`Seq { index }`・`Map { key }`・`Enum { variant }`・`Unknown`）の並びで返す。
- 分類はこの位置と `serde_json::Error::classify()` で行い、エラーのメッセージは使わない。

| `classify()` | 位置 | 分類 |
| --- | --- | --- |
| `Syntax`・`Eof`・`Io` | 問わない | `todoist.invalid_json` |
| `Data` | 空（最上位がオブジェクトでない、最上位の既知の属性 `results`・`next_cursor` の重複） | `todoist.invalid_page`（エラー位置なし） |
| `Data` | `results`（配列でない、201 件以上） | `todoist.invalid_page` |
| `Data` | `next_cursor`（文字列・`null` でない） | `todoist.invalid_cursor` |
| `Data` | `results[i]`（要素がオブジェクトでない、属性の重複） | `todoist.invalid_field` |
| `Data` | `results[i].<属性>` 以下（`labels` の 1,025 件以上を含む） | `todoist.invalid_field` |
| `Data` | 上記以外 | `todoist.invalid_page` |

**最上位の属性の重複［R1-N02］**: ページの最上位で既知の属性（`results`・`next_cursor`）が重複すると、derive・手動の `visit_map` はどちらも値を読む前に `duplicate_field` を返す。このとき位置は最上位（空）なので、エラー位置なしの `todoist.invalid_page` になる。`results` の重複も `next_cursor` の重複も同じである。`next_cursor` の値の型不一致は従来どおり `todoist.invalid_cursor`（位置 `next_cursor`）、`results` の要素の属性の重複は従来どおり `todoist.invalid_field`（位置 `results[i]`）である。

**ラベルの上限の分類［案］**: デコードのエラーでは、上の表より先に `LabelBudget.exceeded` を確認する。`Total` なら `todoist.too_many_labels`、`PerTask` なら `todoist.invalid_field` とし、どちらもエラー位置は `results[i].labels` とする。serde のエラーのメッセージは使わない。

欠損・許容されない `null` は、`Field<T>` により変換で検出し、固定の属性名で `todoist.invalid_field` とする（serde のエラーにならない）。

**安全なエラー位置（R-4）［案］**: 記録する位置は次の規則で作る。パス全体を無条件に出力しない。

| 要素 | 記録 |
| --- | --- |
| `Seq { index }` | 数値の添字 |
| `Map { key }` で、key が DTO の既知の属性名（`&'static str` の許可リストと完全一致） | 許可リストの `&'static str`（入力の文字列は保持しない） |
| `Map { key }` で既知でない、`Enum`、`Unknown` | `?` に置き換える |

例: `results[17].due.date`、`results[3].?`。記録する位置は固定の文字列と数値だけで作り、入力の断片を含まない。

### 6.5 Domain への変換（案）

属性の扱いは [Phase 2 の Todoist Projects・Tasks・Due の表](phase-2.md#todoist-projects) を正とする。変換では次の生成関数を通す。
- `TodoistProjectId::new`、`TodoistTaskId::new`
- `Priority::new`、`Due::new`、`Deadline::new`
- `Duration::new`（単位は `DurationUnit::from_str`）
- `TodoistProject::new`、`TodoistTask::new`

Domain の検証失敗は `todoist.invalid_value` とする。source には `DomainError` を持つ（`DomainError` は値を含まない）。

日時の解析（**［承認］** の契約に対する実装案）:

| 対象 | 受理する形式 | 解析 |
| --- | --- | --- |
| `created_at`・`updated_at`・`added_at` | RFC 3339 | 既存の `time::parse_rfc3339_utc`。オフセット許容の契約は変更しない |
| Date の `due.date`、`deadline.date` | `YYYY-MM-DD`（10 文字、各位置が数字と `-`） | 新設の `time::parse_date`。形式を文字単位で確認してから chrono で解析し、`check_date` を通す。失敗は `DomainError::Date`（フィールド名だけを持つ）［承認 B4-3］ |
| Floating の `due.date` | `YYYY-MM-DDTHH:MM:SS` と任意の `.` 小数（1〜9 桁）。オフセットなし | 新設の `time::parse_local_datetime`。小数が 10 桁以上なら chrono の前に拒否し、`check_local` でマイクロ秒未満・閏秒・範囲外を拒否する。形式の失敗は `DomainError::LocalDateTime`（フィールド名だけを持つ）［承認 B4-3］ |
| Fixed の `due.date` | `YYYY-MM-DDTHH:MM:SS` と任意の小数、末尾が `Z`。日付と時刻の区切りの `T` と末尾の `Z` は、どちらも大文字だけ［承認 Q-13・B4-1］ | Provider で、11 文字目（10 文字の日付の直後）が大文字の `T` であることと、末尾が大文字の `Z` であることを確認してから `time::parse_rfc3339_utc` を呼ぶ。小文字の `t`・空白などの区切り、`+00:00`・小文字の `z`・その他のオフセットは `todoist.invalid_field` とする［承認 Q-13・B4-1］。共通の RFC 3339 パーサーは変更しない（他の属性のために小文字の `t`・空白の区切りとオフセットを受理する）。精度・閏秒・範囲は、パーサーの既存の契約で検査する |

Due の種別の判定:

| `due.date` の形式 | `timezone` | 結果 |
| --- | --- | --- |
| 日付だけ | `null` または欠損 | Date |
| オフセットなしの日時 | `null` | Floating |
| 区切りが大文字の `T`、末尾が大文字の `Z` の日時 | 空でない文字列 | Fixed（ゾーン名は文字列のまま保持） |
| 上記以外の組み合わせ（Floating の `timezone` の欠損・文字列、Fixed の `timezone` の欠損・`null`・空文字、Fixed の小文字の `t`・空白などの区切り、`Z` 以外のオフセット、解析できない形式） | — | `todoist.invalid_field` または `todoist.invalid_value` |

Floating の `timezone` の欠損を拒否するのは、Phase 2 が `timezone` の欠損を許したのは Date だけであるため。

### 6.6 資源の上限とメモリ

**［承認］** 正常本文 32 MiB、エラー本文 64 KiB、累積本文 128 MiB、最大 100,000 件、最大 1,000 ページ、1 ページ 200 件。Config 化しない。**［承認 P-1］** 安全上限と実効上限は独立で、Phase 6 で見直す。

**保証**: 件数・ページ数・バイト数の上限は、上記の値で検査する。加算は `checked_add` で行い、上限ちょうどは受理する。

**観測**: ヒープの使用量はバイト上限に比例するが、上限ではない。1 リソースの取得で上限まで使った場合の目安を次に示す。

| 項目 | 目安 |
| --- | --- |
| 1 ページの本文 | 32 MiB（伸長中は一時的に約 1.5 倍。デコード後に破棄） |
| 1 ページの DTO | 最大 200 要素。各要素の大きさは本文に比例する |
| Domain 値の `Vec` | 累積本文 128 MiB から作られる量と同程度が目安（`String` などの付帯の確保を含む） |
| ID の集合 | 最大 100,000 件の ID の複製 |
| カーソルの集合 | 最大 1,000 件 × 1,024 バイト以下 |

- ピークは「Domain 値の累積 + 1 ページの本文 + 1 ページの DTO」で、200 MiB を超え得る。
- **責務の分担［承認 N-1］**: 1 つの取得処理の資源制限（本文サイズ、件数、ページ数、1 タスクの `labels` の件数、取得全体のラベルの累積件数）は Phase 4 の責務である。複数の取得処理による全体のメモリ予算と同時実行数は、Phase 6 の責務である。
- **ヒープの上限ではないこと［承認 N-1］**: 本文サイズ・配列の件数の上限は、厳密なヒープ使用量の上限を保証しない。短い値が多い本文では、本文 1 バイトあたりのヒープ使用量が数倍から十数倍になり得る。例えば空のラベルは本文の 3 バイト（`"",`）で、`String` は 24 バイトになる。
- **ラベルの上限で抑えられる範囲（観測の目安）**:
  - 1 ページの DTO のラベルは高々 `200 × 1,024 = 204,800` 個（`String` の本体で約 4.7 MiB と、各ラベルの確保）に抑えられる［承認 N-1］。
  - 1 つの取得処理全体のラベルは高々 1,000,000 個に抑えられる［承認 N-3］。`String` の本体で約 23 MiB（1 個 24 バイト）になる。これに、空でないラベルごとの確保（内容のバイト数は本文の上限内、確保の端数は割り当て器に依存）と、タスクごとの `Vec<String>` の容量が加わる。
  - 改訂 3 で記載した「累積本文 128 MiB から約 4,470 万個、`String` の本体だけで約 1 GiB」の最悪値は、N-3 により生じない。
  - それでも、ラベル以外の値（タスクごとの固定の属性、ID の集合、確保の端数、`Vec` の伸長）があるため、ヒープの使用量は本文と件数の上限からは厳密に決まらない。実測は負荷試験 S4 で行い、Phase 6 のメモリ予算の前提にする。

### 6.7 同期処理と期限

- **［承認 P-13］** JSON の解析・Domain の変換は、非同期タスク内で直接実行する。`spawn_blocking` は、実測で問題が確認された場合に再検討する。
- **［事実］** `serde_json` のデコードと Domain の変換は同期処理で、途中で中断できない。
- **［案］** 期限は、デコードの前、各ページの変換の後、成功を返す前に確認する。
  - デコード・変換に要する時間（最大 32 MiB の本文 1 ページ分）だけ期限を超え得る。これを期限の保証の限界とする。
  - 期限の超過後に成功は返さない（保証）。
  - 超過量とランタイムの停滞は、負荷試験で測る（観測）。

## 7. エラー型とエラーコード

### 7.1 共通の契約

- **［承認］** `TransportError` と `TodoistError` を `thiserror` で分離し、固定メッセージと安定したコードを持つ。生の reqwest エラー、外部エラー本文、URL 全体、カーソル、トークンを公開・記録しない。source chain・`Debug` からの漏洩にも注意する。
- **［案］** 次のエラー型を保持しない。分類に必要な値だけを取り出して破棄する。
  - `reqwest::Error`、`hyper::Error`、`rustls::Error`、`io::Error`
  - `serde_json::Error`、`serde_path_to_error::Error`
- **［案］** `TodoistError` の source は `TransportError` と `DomainError`（値を含まない）だけである。
- **［案］** エラー型は `Debug` を derive してよい。保持するのは次の値だけだからである。
  - 固定の列挙値、ステータス、時間、回数
  - `ErrorTag`（列挙値）
  - 安全なエラー位置（固定の文字列と数値）
- **［案］** コードは `code() -> &'static str` で返す。Phase 6 は、これを `resource_states.last_error_code` に保存する。`Display` の固定文は `last_error_message` に使える。

### 7.2 付帯情報（案）

| 項目 | 型 | 内容 |
| --- | --- | --- |
| `report` | `AttemptReport` | 失敗したページの試行の記録（3.1 節）。`attempts`、`last_status`、`retry_after`、`stopped`、`waited`、`elapsed`、`body_bytes_read`、`body_bytes_stored` |
| `totals` | `FetchTotals` | 取得の開始から失敗までの全ページ（失敗したページを含む）の累積。ページ数、件数、ラベルの累積件数、試行回数の合計、待機時間の内訳の合計、`body_bytes_read`・`body_bytes_stored` の合計、所要時間（F-3）。成功の経路の `FetchReport` と同じ型 |
| `error_tag` | `Option<ErrorTag>` | 6.3 節の許可リストの列挙値 |
| `page` | `u32` | 失敗したページの番号（1 始まり） |
| `items_before` | `u32` | 失敗の前に検証を終えた件数（結果は返さない） |
| `labels_before` | `u32` | Tasks の取得で、失敗の時点までにデコードで受理したラベルの累積件数（`1,000,000 − remaining`）。Projects では 0。`todoist.too_many_labels` では 1,000,000 になる |
| `elapsed` | `Duration` | 取得開始からの経過時間 |
| `position` | `Option<SafePath>` | デコードのエラー位置（6.4 節） |

`StopReason` は次の 7 つである（3.4 節、3.6 節、3.7.3 節）。
- `AttemptsExhausted`
- `WaitTooLong`
- `InvalidRetryAfter`
- `DeadlineExceeded(Stage)`
- `CoolingDown`
- `RateLimitWaitExceeded`
- `NonRetryableStatus`: 試行の期限の後に得た応答のステータスが再試行の対象外（3xx、400・401・403・404 など）で、取得が `transport.timeout` で終わった（3.4 節、B-1）。期限内の同じステータスは最終応答で、この値を使わない

### 7.3 TransportError（案）

`TransportError { kind: TransportErrorKind, report: AttemptReport }`。コードは `kind` で決まる。

| コード | 意味 | 再試行 |
| --- | --- | --- |
| `transport.client_build` | reqwest Client の生成に失敗した | — |
| `transport.deadline_exceeded` | 最初の試行の送信前に、全体の期限に達した | — |
| `transport.rate_limit_wait_exceeded` | 最初の試行のレート制限の待ちが、累計 60 秒または期限を超える。送信していない | — |
| `transport.cooling_down` | 最初の試行のクールダウンの待ちが累計 60 秒または期限を超える、または `UntilRestart`。送信していない | — |
| `transport.rate_state_exhausted` | Connection の状態数が上限に達し、安全に回収できず、新しい状態を作れない。送信していない | — |
| `transport.timeout` | 試行のタイムアウト（接続を含む） | 対象 |
| `transport.connect_failed` | 識別できた一時的な接続失敗 | 対象 |
| `transport.connection_lost` | 送信後・応答途中の切断 | 対象 |
| `transport.dns_failed` | Resolver が返した名前解決の失敗 | 対象外［承認 P-3］ |
| `transport.tls_error` | `rustls::Error` として識別できた TLS の失敗 | 対象外［承認 P-12］ |
| `transport.connect_error` | その他の接続の失敗 | 対象外 |
| `transport.response_error` | その他の送信・応答のエラー | 対象外 |
| `transport.body_too_large` | 2xx の本文が 32 MiB を超えた | 対象外 |
| `transport.resource_bytes_exceeded` | 累積本文が 128 MiB を超えた | 対象外 |
| `transport.internal` | 内部状態の不整合（Mutex の poison、Semaphore の閉鎖） | 対象外 |

- 再試行対象のコードで終わった `Err` は、再試行しなかった理由を `report.stopped` に持つ。
- 試行の期限の後に得た、再試行の対象外のステータスの応答で終わった `Err(transport.timeout)` は、`report.stopped = NonRetryableStatus` を持つ。ステータスは `report.last_status`、`Retry-After` の種類は `report.retry_after` にある（3.4 節、B-1）。
- 再試行の前に送信の許可を得られなかった場合（クールダウン、レート制限、期限）、コードは最後の試行の通信の失敗のままとする。許可を得られなかった理由は `stopped` に残す。

### 7.4 TodoistError（案）

`TodoistError { kind: TodoistErrorKind, context: FailureContext }`。`FailureContext` は 7.2 節の項目を持つ。

| コード | 意味 |
| --- | --- |
| （`TransportError` のコード） | Transport の失敗。内側のコードをそのまま返し、`report` を `context` に移す |
| `todoist.bad_request` | 400 |
| `todoist.unauthorized` | 401 |
| `todoist.forbidden` | 403 |
| `todoist.not_found` | 404 |
| `todoist.rate_limited` | 429 の最終応答（`report.stopped` に打ち切り理由） |
| `todoist.server_error` | 5xx の最終応答（`report.stopped` に打ち切り理由） |
| `todoist.unexpected_status` | 200 以外の 2xx、3xx、その他 |
| `todoist.invalid_json` | JSON の構文違反、UTF-8 以外、途中で終わる、末尾の余分なデータ、通常のデシリアライズ（値を読む属性）での serde_json の再帰の深さの制限（128）の超過。分類の規則として、深さの制限の超過は `todoist.invalid_json` とする（`classify()` は `Syntax`）。未知の属性の `IgnoredAny` による読み飛ばしは反復で行われ、この深さの制限は適用されない。現在の DTO の構造で深さの制限に達する経路があるかどうかは、この分類の規則とは別の問題である（6.4 節の「未知の属性の入れ子」の 1・2） |
| `todoist.invalid_page` | ページの構造の不正（最上位がオブジェクトでない、最上位の `results`・`next_cursor` の重複（エラー位置なし。R1-N02）、`results` の欠損・`null`・型不一致、1 ページ 200 件超） |
| `todoist.invalid_cursor` | `next_cursor` の欠損・型不一致・空文字・1,024 バイト超、次の URL が 4,096 バイト超 |
| `todoist.cursor_cycle` | 既出のカーソル |
| `todoist.invalid_field` | 要素がオブジェクトでない、属性の欠損、許容されない `null`、型不一致、属性の重複、形式・組み合わせの不正、1 タスクの `labels` が 1,024 件超 |
| `todoist.invalid_value` | Domain の検証失敗 |
| `todoist.duplicate_id` | ページ内・ページ間の重複 ID |
| `todoist.too_many_items` | 累計 100,000 件超 |
| `todoist.too_many_labels` | 取得全体のラベルの累積件数が 1,000,000 件超［承認 N-3］。付帯情報は `page`、`items_before`、`labels_before`、`position`（`results[i].labels`）。ラベル名は含めない |
| `todoist.too_many_pages` | 1,000 ページを超えて続く |
| `todoist.deadline_exceeded` | Provider の処理の後に期限に達した |

### 7.5 成功・失敗の経路と記録の整合（案）

| 記録 | 成功の経路 | 失敗の経路 |
| --- | --- | --- |
| `LabelBudget` | Tasks の取得全体で 1 つ。各ページの最終応答のデコードで受理したラベルの分だけ減る | 失敗の時点の累積件数を `context.labels_before` に移し、破棄する |
| `BodyBudget` | 取得全体で 1 つ。各ページの全試行（失敗した試行を含む）で格納した本文の分だけ減る | 失敗の時点までの消費量は `context.totals.body_bytes_stored` と一致する。破棄する |
| `AttemptReport` | 各ページの `HttpResponse.report` を `FetchTotals` に加算する | 失敗したページの `report` を `context.report` に移し、同じ値を `context.totals` にも加算する（`Ok` の 2xx 以外の応答・`Err` のどちらでも） |
| `FetchTotals` | `FetchReport` として返す。ページ数、件数、ラベルの累積件数（Tasks）、試行回数の合計、待機時間の内訳の合計、`body_bytes_read`・`body_bytes_stored` の合計、所要時間 | `context.totals` として返す。失敗したページまでの同じ項目（F-3） |
| 返すデータ | 全ページの検証済み Domain 値 | 返さない（途中の結果は破棄する）［承認］ |
| ログ（8 章） | 取得の完了を 1 件 | 取得の失敗を 1 件（コード、`stopped`、ページ番号を含む） |

試験では、両方の経路で次の値が一致することを確認する（10.2 節）。
- `body_bytes_stored` の合計と `BodyBudget` の消費量が一致する。
- 本文を最後まで読んだ応答だけの条件では、`body_bytes_read`・`body_bytes_stored` の合計が、モックが送った本文のバイト数の合計と一致する。本文を読まない応答・途中の切断・上限超過・期限の後に得たチャンクを含む条件では、`body_bytes_stored` ≦ `body_bytes_read` ≦ モックが送ったバイト数とし、本文を読まない応答の分は 0 とする（F-3）。
- 試行回数（`send` の呼び出しの回数）と、モックが受けた要求の数。許可の後に送信しない場合を含む条件では、許可の数 ≧ 試行回数 ≧ モックが受けた要求の数とする（F-2）。
- ラベルの累積件数と、モックが返した最終応答のラベルの数の合計（再試行の前に失敗した試行の分を含まない）

この確認は、制御された試験（内部再送が起きない条件）で行う。

## 8. 観測

**［承認］** HTTP ステータス、既知の安全な外部エラー識別子、通信時間、試行回数を記録可能とする。**［承認 P-9］** 管理者向けログに Connection ID を記録し、`event_id` や外部サービス固有の ID は記録しない。

**［案］**:

- `tracing` のイベントを、`integration_engine::transport`・`integration_engine::providers::todoist` のターゲットで出す（既存のフィルターで出力される）。reqwest・hyper・rustls の `log` の記録は、現行どおり `tracing` に転送しない。
- **［事実、A-2］** hyper-util は `log` ではなく `tracing` に直接記録し、DEBUG・TRACE で接続先（ホスト名とポート）を出す。パス・クエリ・ヘッダーは出さない。本番のログの設定（`cli::log_targets`）は `ie`・`integration_engine` のターゲットだけを出力するため、hyper-util などの依存のイベントは出力されない。本番のフィルターそのものを使う試験で確認する（10.2 節）。
- 記録する項目:
  - Connection ID、Provider 名、リソース、ページ番号
  - 試行回数、ステータス、`ErrorTag`（列挙値）、エラーコード、打ち切り理由、安全なエラー位置
  - 送信から完了までの時間、待機時間の内訳、通信枠の待ち時間
  - ページの件数とバイト数、取得全体の件数・バイト数・所要時間
  - ラベルの累積件数（`labels_before`・`FetchReport`）。`todoist.too_many_labels` の失敗は `warn` で 1 件記録し、コード、ページ番号、`items_before`、`labels_before`、エラー位置を含める
- 記録しない項目:
  - URL、クエリ、カーソル、トークン、ヘッダー、本文
  - Todoist の `error`・`error_extra`・`event_id`
  - タスク・プロジェクトの ID と本文などの利用者データ
  - 未知の `error_tag` の原文
  - ラベル名（上限超過の失敗を含む）
- `tracing` のフィールドに、Domain 値・DTO・`HttpRequest` を `?`（`Debug`）で渡さない。Domain の Todoist 型は既存の derive による `Debug` で利用者データを出すため、ログに渡すことを禁止事項として実装の規約にする。
- ログのレベル:
  - 試行ごとは `debug`、再試行と 429 は `info`、取得の失敗は `warn` とする。
  - レート制限の表の件数を、回収時に `debug` で記録する。
- メトリクスの依存は追加しない。

## 9. 承認済み事項との照合で見つかった問題と扱い

| ID | 問題 | 扱い |
| --- | --- | --- |
| I-1 | 毎秒 1 要求（バースト 5）では、300 秒の期限内に約 300 試行（約 60,000 件）までしか送れず、最大 100,000 件・1,000 ページに届かない | ［承認 P-1］安全上限と実効上限は独立として維持し、Phase 6 で見直す。負荷試験 S2 は期限近傍の動作確認とする |
| I-2 | 応答途中の切断の一部は、hyper の直接依存なしでは識別できない | ［承認 P-2］で解消。feature を明示する（2.3 節） |
| I-3 | hyper-util の内部再送は、reqwest から無効にできない | 3.11 節の定義と保証範囲で扱う |
| I-4 | DNS の失敗の扱い | ［承認 P-3］再試行しない。接続のタイムアウトとの境界は［承認 N-2］ |
| I-5 | `Retry-After` の不正値・重複 | ［承認 P-4・Q-1］ |
| I-6 | Fixed の `due.date` の小文字の `z` | ［承認 Q-13］ |
| I-7 | Client の `serve` への組み込み | ［承認 P-8］Phase 6 |
| I-8 | 予約方式のレート制限で、許可が積み上がる（R-1） | 送信直前の許可方式に改めた（3.7 節） |
| I-9 | `Zeroizing<String>` から `Box<[u8]>` へ複製なしで移す案は、実現できない（R-5） | 所有型を `Vec<u8>` に変えた（4 章） |
| I-10 | 正規表現だけの `error_tag` の検証では、秘密を記録し得る（R-4） | 許可リストに改めた（6.3 節） |
| I-11 | `io::Error::source()` は包んだエラーを返さず、TLS の識別を見落とし得る（R2-4） | `get_ref()` で内側を調べる（3.5 節） |
| I-12 | derive した DTO は JSON の配列もオブジェクトとして受理する | オブジェクトだけを受理する読み取りにする（6.4 節） |
| I-13 | 200 件の上限をデコード後に検査すると、小さな要素が多数あるページでメモリを大量に使い得る | デコード中に適用する（6.4 節） |
| I-14 | `HttpConfig` を直接生成すると、範囲 1〜128 の検証を回避できた | `MaxConcurrentRequests` の非公開フィールドで防ぐ（5 章） |
| I-15 | 1 タスクの `labels` の件数に上限がなく、短いラベルが多数並ぶとヒープを大量に使い得た | ［承認 N-1］1,024 件をデコード中に適用する（6.4 節）。他の可変長の値も確認した |
| I-16 | 1 タスク 1,024 件の上限だけでは、取得全体で約 4,470 万個のラベルを保持し得た（改訂 3 の報告事項） | ［承認 N-3］取得全体で 1,000,000 件をデコード中に適用する（6.4 節） |

## 10. 試験

### 10.1 方針

**承認済み事項**:
- ［承認］新規のモック用依存は原則追加しない。Axum のモックサーバー、生 TCP、Tokio の仮想時間を使う。
- ［承認］差し替えは `cfg(test)` に限定し、本番ビルドに試験専用の入口を含めない。
- ［承認］3 OS の通常 CI で実行する。実 Todoist アカウントは Phase 8 で使う。
- ［承認 P-11］rcgen・tokio-rustls による TLS の自動試験を行う。
- ［承認 P-14］設計上の不変条件を必須の合格基準とする。

**［案］**:

- 試験はすべて `src` 内の単体試験（`#[cfg(test)]`）とする。`tests/` の結合試験は使わない。
- `cfg(test)` の生成関数で、次のものを与える。本番の生成関数とは別の関数にし、本番の値は定数から変えられない。
  - ベース URL（`http://127.0.0.1:<port>/`）と `https_only(false)`
  - 短い制限値
  - 試験用 CA（`tls_certs_only`）
  - 失敗する・応答しない Resolver（`ClientBuilder::dns_resolver`。DNS の失敗と停滞を、外部のネットワークなしで再現する。試験専用で、本番は独自の Resolver を使わない［承認 N-2］）
- モックの Client も `no_proxy()` を使う。
- サーバー側の受信・送信の時点を `Notify`・チャネルで同期し、意図した区間で障害が起きたことを確認する。
- GCRA・クールダウン・回収・待機時間の計算は、ソケットを使わない単位で、`tokio::time::pause` の仮想時間で検証する。実ソケットと仮想時間を混ぜない。
- 試験用のトークン・カーソル・本文には、試験専用の目印の文字列を使う。

### 10.2 試験項目

| 区分 | 検証すること | 区分 |
| --- | --- | --- |
| Client の構成 | 本番の生成関数について次を確認する。<br>- `http` の URL を送信前に拒否する。<br>- User-Agent の値が正しい。<br>- Authorization が Sensitive である。<br>- 3xx を追従しない（転送先のモックに要求が届かない）。<br>- HTTP/1.1 で送る（モックが受けたバージョン）。 | 4A |
| 期限 | - 残り時間がなければ送らない。<br>- 試行の期限は `min(30 秒, 残り)`。<br>- 接続前・ヘッダー前・本文途中の停滞でも、期限内に終わる。<br>- 最終判定の時点で期限を過ぎていれば送らない。<br>- 試行の期限（H1）: 許可の後、要求の組み立ての間に期限を過ぎた場合に送らず、`attempts` が増えず、トークンが返らない。組み立てに時間がかかっても、試行は `attempt_deadline` で終わり（応答なし・期限の後の応答・本文途中の停滞）、期限の後の応答を成功としない。`timeout_at` が期限の後の結果を返す事実と、IE の期限の確認（`before`）がそれを `Late` として保持し、必要な記録・状態更新（`last_status`・`retry_after`・429 のクールダウン・本文の読み取りの計数）を行うが、成功として採用しないことの単体試験。最大長（65,534 バイト）の合成 URL と、呼び出しを通知する Resolver で、送信が始まり期限で終わること。<br>- 期限をまたいだ完了（R2）: `before` が期限の後の結果を `Late` として保ち、結果のない期限切れを `Expired` とし、起床を通知しない Future も自身のタイマーで終えること（単体試験）。応答の取得の直後に期限をまたいだ 200・404 が成功にならず、ステータスが残り、本文を読まず、全体の期限を使い切っていれば再試行しないこと。試行の期限と全体の期限の区別（試行の期限だけの超過は再試行し、全体の期限の超過は再試行しない）。<br>- 期限の後の応答の再試行の判定（R2 の追加修正。全体の期限と残りの試行に余裕がある条件）: 期限の後の 200 は再試行する。400・401・403・404・3xx・501 は 1 試行で終わり、`stopped = NonRetryableStatus`（B-1。期限内の同じステータスは `stopped = None`）。429・500・502・503・504 は、正常・欠損・不正・重複・60 秒超・表現範囲超過の `Retry-After` で期限内と同じに再試行・打ち切りし、有効な `Retry-After` より早く再試行しない。不正な `Retry-After` の 429 はクールダウンの終了後も再試行せず、別の取得にはクールダウンが適用される。期限の後に得た DNS・TLS のエラーは再試行しない。<br>- 許可・試行回数の不一致（F-2）: 許可の後の時刻で残り時間がゼロの場合に `send` を呼ばず `attempts` が増えないこと（試行の期限の計算の単体試験）、`send` の呼び出しの後に要求がサーバーに届かない場合（受け付けない待ち受けへの接続の期限切れ、送信中の破棄）に `attempts` とサーバーの観測が一致しないこと、どちらでも消費したトークンが返らないこと。 | 4A |
| 再試行 | - 対象の各ステータス・各通信エラーでは、最大 3 試行する。<br>- 対象外（400・401・403・404、DNS、TLS、接続のその他、JSON 不正、本文超過）は 1 試行で終わる。<br>- 試行ごとにトークンを消費する。 | 4A |
| エラーの分類（R2-4・N-2） | - 失敗する Resolver で `transport.dns_failed` になる。Resolver が種類 `TimedOut` の `io::Error` を返す場合も同じで、`timeout`・`connect_failed` にならない。<br>- 応答しない Resolver で、接続の期限切れが `transport.timeout` になり、再試行の対象になる。<br>- TLS の失敗で `transport.tls_error` になる。`io::Error` の `get_ref()` の中の `rustls::Error` を識別する。<br>- 応答の前・ヘッダーの途中の切断で `transport.connection_lost` になる（`is_incomplete_message` を通る）。本文の `Content-Length` 不足の切断も `transport.connection_lost` になる（種類 `UnexpectedEof` の `io::Error` を通る。A-1）。<br>- 接続の拒否で `transport.connect_failed` になる。<br>- 分類の関数の単体試験として、深さ 17 以上の chain と、`get_ref()` の入れ子で上限 16 を守る。 | 4A |
| Retry-After | - 秒数、HTTP 日付（3 形式）、`Date` ヘッダーの有無、過去の日付、0、60 秒ちょうどと超過。<br>- `u64` を超える数字（`Unrepresentable`）と `Instant` の範囲を超える値。数値として解析できても受信時刻に加算できない値は `Unrepresentable` とし、`AttemptReport`・429 のログ・クールダウンが一致する。`UntilRestart` は 429 だけに適用する（L1）。<br>- 空、`+5`・`5.0`・`-1`、2 個のヘッダー、カンマ区切り、ASCII 以外（`Invalid`）。<br>- 通常の待機と大きい方を採る。<br>- 残り時間不足で打ち切る。<br>- 500・502・503・504 でも `Retry-After` を使う。 | 4A |
| GCRA | - 5 回までは即時で、以後は 1 秒間隔。<br>- 任意の区間で許可が `5 + ⌊t / 1 秒⌋` 件以下。<br>- Connection 間は独立。<br>- 累計 60 秒・期限を超える待ちを拒否し、拒否ではトークンを消費しない。<br>- 待機中にクールダウンが延長されても、累計で 60 秒を超えたら打ち切る（上限を回避できない）。 | 4A |
| 送信直前の判定（R-1・R2-2） | - 同じ Connection の多数の要求が通信枠で待つ場合と、通信枠が一斉に空いた場合のどちらでも、許可がバースト 5 を超えない。<br>- 待機中に通信枠を持たない。<br>- 順番が FIFO である。<br>- 許可の後は順番を保持しない（通信中に次の要求が待ちを始める）。 | 4A |
| クールダウン（R-2・R2-1） | - 試験の時刻は記録時刻を基準にする（F-1）。<br>- 記録時刻から終了の直前までは許可しない。<br>- 終了時刻ちょうどに 1 件だけ許可する（他の制約がない条件）。<br>- 既存の `tat`・通信枠の制約がある条件では、終了時刻ちょうどには許可されず、制約の解消後に許可される。<br>- その後は 1 秒ごとに 1 件。<br>- 複数の 429 は遅い方に延長し、短い指定で短縮しない。<br>- 既存の `tat` が `E + τ` より後なら短縮しない。<br>- 長く使われなければ通常の満杯（5 件）に戻る。<br>- 記録の後は、待機中の要求（順番・レート制限・通信枠の各待ち）がクールダウンの前に許可を得ない。<br>- 60 秒超の `Retry-After` を全期間保持する。<br>- `Unrepresentable` で `UntilRestart` になる。<br>- 再試行を使い切った 429 も記録する。<br>- `Retry-After` の欠損・不正・曖昧で 60 秒を記録する。<br>- 503 などはクールダウンを記録しない。<br>- 429 のクールダウンは、応答についてのログ、通信枠の返却、再試行の判定より前に記録する（L2）。期限の後に得た 429 も同じ順で記録する（R2-H1）。<br>- 応答の取得の直後に期限をまたいだ 429（有効・欠損・不正・表現範囲超過の `Retry-After`）が、クールダウン・`last_status`・`retry_after` を記録し、取得はタイムアウトで失敗し、同じ Connection がクールダウン中に許可を得ないこと。試行の期限だけを使い切った場合は、クールダウンの後に再試行して成功し得ること（R2-H1）。<br>- 別の取得がクールダウン中に送らない。<br>- 欠損の 429 の次の送信は受信の 60 秒後で、61 秒後ではない（重複加算しない）。 | 4A |
| 溢れ | `tat + T`・`E + τ`・受信時刻 + 待機時間が `Instant` の範囲を超える場合、`UntilRestart` になり、panic せず、クールダウンを短縮しない。 | 4A |
| 状態の回収（R-3） | - 回収の条件の各組み合わせ（参照あり、バケットが満杯でない、クールダウン中、`UntilRestart`）では回収しない。<br>- 回収・再生成の前後で許可の時刻が同じ。<br>- 上限では、新しい Connection を `transport.rate_state_exhausted` で拒否し、既存の状態を追い出さない。<br>- 上限到達時の走査の頻度（F-4）: 走査で上限未満にならなかった後 1 秒未満の新しいキーの要求は走査しない（`cfg(test)` の走査回数で確認）。1 秒後の要求は走査し、回収可能になった状態を回収する。既存のキーの取得は走査の頻度に影響されない。<br>- 回収と状態の取得の競合（明示的に同期した並行実行）。 | 4A |
| 同時通信数（R2-3） | - 必須: IE 内部の通信枠の占有数が設定値以下（`cfg(test)` で Semaphore の残数から観測）。<br>- 検証対象: キャンセル・タイムアウトのない制御された試験（応答を全量返し、本文を読み切る）で、モックが観測した同時処理数が設定値以下。<br>- 再試行の待機中は枠を持たない。 | 4A |
| 本文の上限 | - `Content-Length` の超過では本文を読まない。<br>- チャンク転送の超過で中止する。<br>- 上限ちょうどと 1 バイトの超過。<br>- 失敗した試行で読んだバイトも累積に数える。<br>- 3 つのバイト数（F-3）: 本文を読まない応答（`body_bytes_read`・`body_bytes_stored` とも 0）、途中の切断（`body_bytes_read` = `body_bytes_stored` = 切断までに受け取った分 ≦ 送信した分）、上限超過（`body_bytes_stored` ≦ 上限 < `body_bytes_read`、`BodyBudget` は格納した分だけ減る）。<br>- 累積 128 MiB の境界。<br>- 2xx 以外の本文の超過・読み取り失敗・累積超過でも、ステータスと `Retry-After` を保持する。<br>- 期限の後に得たチャンク（R2-M1）: `body_bytes_read` に加え、格納せず、`body_bytes_stored` と `BodyBudget` はそれまでの格納分のまま、タイムアウトになる。1 応答の上限・累積の上限を同時に超えるチャンクでも、期限の後ならタイムアウト（期限内なら上限超過）で、計数と資源の解放が一致する。 | 4A |
| 切断 | 応答前、ヘッダー途中、本文途中、`Content-Length` 不足、RST（`socket2` の `SO_LINGER` 0） | 4A |
| キャンセル | - 必須: 順番・レート制限・通信枠・送信・本文の各待ちで Future を破棄すると、通信枠と順番が直ちに返る。状態の参照が減り、後続の要求が進む。<br>- 必須（M1）: 送信の開始は Resolver の呼び出しの通知で確かめ、許可の数から推定しない。応答ヘッダーと本文の一部を読んだ後の破棄で、格納した分の `BodyBudget` とトークンが返らない。<br>- 観測: モック側の接続の終了・処理の継続（10.3 節）。 | 4A |
| TLS（P-11、R2-5） | 10.4 節の 4 つの場合 | 4A |
| トークン（R-5） | - 長さ 0・1・4,096・4,097。<br>- 許可外の文字、`=` だけ、`a=`、`a==`、`a=b`、`=a`。<br>- `Debug` のマスク。<br>- 生成で確保が移る（ポインタと容量が変わらない）。<br>- 検証失敗で入力を消去する。<br>- 破棄で容量の全体を消去する。`unsafe` を使わずに観測できる範囲で確認し、観測できない部分は試験の限界として記録する。 | 4A |
| Config | - 既定 16、1 と 128、0 と 129、数値以外。<br>- `.env` と OS 環境変数の優先順位。<br>- `MaxConcurrentRequests::new` が範囲外を拒否する。 | 4A |
| Proxy | `HTTPS_PROXY` などを設定し、`NO_PROXY`・`no_proxy`・`REQUEST_METHOD` を除いた子プロセスで試験バイナリを再実行し、Proxy を使わないことを確認する。対照として、環境変数を読む reqwest の既定の Client が試験用の Proxy に届くこと（HTTP と HTTPS）を同じ子プロセスで確認する（L3）。 | 4A |
| 秘密情報（R-4） | 目印のトークン・カーソル・本文・未知の `error_tag`・未知の属性名が、次のどこにも現れない。<br>- エラーの `Display`・`Debug`<br>- source chain の全段<br>- `tracing` の記録（試験用の書き込み先。全ターゲットを捕捉する）<br>本番のログのフィルター（`cli::log_targets`）を使う試験で、IE のイベントが出力され、hyper-util などの対象外のイベントと接続先が出力されないことも確認する（L3、A-2）。 | 4A・4C |
| DTO | - Phase 2 の表の全属性で、必須の欠損、許容されない `null`、型不一致、範囲外の整数、属性の重複、未知の属性の無視、`labels` の `null` 要素。<br>- 最上位・要素・入れ子のオブジェクトの位置に、配列（`[]`・`[1, 2]`）・数値・文字列を置いた場合の拒否。<br>- 200 件ちょうどの受理と、201 件の `todoist.invalid_page`（201 件目の DTO を作らない）。<br>- 末尾の余分な JSON。<br>- エラー位置が許可リストの属性名と添字だけで、不明な要素が `?` になる。<br>- `classify()` と位置による分類（6.4 節の表の全行）。<br>- 未知の属性の深い入れ子［B4-4］: ページ・要素・入れ子のオブジェクトの未知の属性に、128 段を超える配列・オブジェクト・その混在を置いても受理し、その前後の既知の属性を正しく読む。その中の不正な JSON（括弧の不一致・途中で終わる本文・不正なリテラル・末尾のカンマ・文字列でないキー・コロンの欠落など）は `todoist.invalid_json`。 | 4B |
| `labels` の上限（N-1） | - 0 件・1 件・1,024 件の受理と、1,025 件の拒否（`todoist.invalid_field`、位置 `results[i].labels`、取得全体の失敗）。<br>- 型不一致: `labels` が文字列・数値・オブジェクト・`null`、要素が数値・`null`・配列・オブジェクト。<br>- 巨大な配列: 1 タスクに本文の上限内で 100 万件の空文字列を並べても、1,025 件目で失敗し、`Vec` の容量が 1,024 件分を超えない（`cfg(test)` の観測用の関数で容量を確認する）。<br>- 200 タスクがそれぞれ 1,024 件を持つページの受理（上限の組み合わせ）。<br>- 秘密情報: 目印のラベル名が、エラーの `Display`・`Debug`・source chain・`tracing` の記録に現れない。 | 4B・4C |
| ラベルの累積件数（N-3） | - 4B: `LabelBudget` を共有して複数のページの本文を順にデコードし、累積 999,999 件・1,000,000 件の受理と、1,000,001 件の `todoist.too_many_labels` を確認する。1,000,001 件目の `String` を作らない（`cfg(test)` の観測用の関数で、受理した件数と `Vec` の容量を確認する）。<br>- 4B: N-1 と N-3 の独立した適用。どのタスクも 1,024 件以下のまま累積だけが超える場合は `too_many_labels`、累積が 1,000,000 件未満のまま 1 タスクが 1,025 件の場合は `invalid_field`。両方が同じ要素で成立する場合は `invalid_field`（N-1 を優先）。<br>- 4B: `remaining` が 0 の状態で空の `labels` と `labels` のないタスクは受理する（溢れ・誤判定がない）。<br>- 4C: ページをまたいだ超過。1〜4 ページ目で 819,200 件、5 ページ目の途中で 1,000,001 件目に達し、取得全体が失敗する。途中までの結果を返さず、`labels_before` が 1,000,000、`page` が 5 になる。<br>- 4C: 再試行による二重計数がない。ラベルを含む本文の途中で切断した試行（`transport.connection_lost`）と、503 の試行の後の再試行で、累積がちょうど 1,000,000 件の取得が成功する。<br>- 4C: 失敗の記録とログに、目印のラベル名が現れない。 | 4B・4C |
| 変換 | - Inbox の変換表の全行、個人用・ワークスペース用の判別。<br>- Due の種別の判定表の全行、Deadline・Duration の各状態。<br>- 日時の小数 0〜9 桁と 10 桁、マイクロ秒未満、閏秒、範囲外。<br>- `Z` 以外のオフセット、`+00:00`、小文字の `z`。<br>- Fixed の区切り［B4-1］: 大文字の `T` と `Z` の受理と、小文字の `t`・空白・その他の区切りの拒否（`todoist.invalid_field`）。大文字の `T`・`Z` でも精度・閏秒・範囲の契約が保たれること。<br>- 個人用 Project の `folder_id`［B4-2］: 欠損の受理と、`null`・文字列（空文字を含む）・他の型の `todoist.invalid_field`。ワークスペース用の契約（欠損は拒否、`null`・文字列は受理）が変わらないこと。 | 4B |
| ページング | - 1 ページ・複数ページ・0 件。<br>- `limit=200` と `cursor` の受け渡し（エンコードを含む）。絞り込みを送らない。<br>- `next_cursor` の欠損・型不一致・空文字・1,024 バイトの境界・循環（A→A、A→B→A）。<br>- URL 4,096 バイトの境界。<br>- 100,000 件・1,000 ページの境界。<br>- ページ内・ページ間の重複。<br>- 途中失敗で結果を返さない。<br>- 期限の超過後に成功を返さない。<br>- 接続先が `cfg(test)` 以外で変えられない（本番の生成関数が定数を使う）。 | 4C |
| ステータス | - 6.3 節の全行。<br>- 2xx 以外の本文が JSON でない・上限超過でも分類できる。<br>- `error_tag` の許可リスト（既知の 4 種、未知、許可された文字種だけの未知の値）。 | 4C |
| 記録の整合 | 7.5 節の表について、成功・失敗の両経路で次を確認する。<br>- 7.5 節の一致・大小関係（F-2・F-3）。<br>- 再試行の後に送信許可を得られない場合も、`last_status`・`attempts`・`stopped` が残る。<br>- 失敗の経路の `context.totals` が、失敗したページまでの全ページの試行回数・待機時間・バイト数の合計と一致する（F-3）。 | 4C |

### 10.3 キャンセルの確認方法

- **必須**: 同時通信数 1 の Client で、要求の受信の通知を待ってから Future を破棄する。破棄の直後に、通信枠の残数が戻り、次の要求が許可を得ることを確認する。
- **必須（M1）**: 送信の開始は、Resolver の呼び出しの通知、または `BodyBudget` に格納した分が計上された通知を同期点にして確かめ、時間差や許可の数で推定しない。並行の試験の待機には試験用の期限を設け、回帰で試験が止まらないようにする（M2）。
- **観測**: モックサーバー側で、破棄の後に読み取りが EOF・エラーになるまでの時間と、ハンドラーの処理が続いたかを記録する。接続が直ちに閉じることは保証の対象にしない。

### 10.4 TLS 証明書の検証の試験（P-11、R2-5）

- 試験時に、rcgen（`aws_lc_rs`）で次のものを生成する。秘密鍵はメモリにだけ置き、リポジトリに保存しない。
  - 試験用 CA
  - `127.0.0.1`・`localhost` を対象とする正常なサーバー証明書
  - 別名（`example.invalid`）のサーバー証明書
  - 有効期間が過去で終わったサーバー証明書
  - 試験用 CA とは無関係の自己署名証明書
- 各証明書を tokio-rustls のサーバーで応答させる。

| 場合 | Client | 期待 | 検証経路 |
| --- | --- | --- | --- |
| 正常な信頼済み証明書 | 試験用 CA を `tls_certs_only` に与えた `cfg(test)` の Client | 接続でき、200 を受ける（試験の成立の確認） | webpki |
| 信頼されていない証明書 | (a) 本番設定の Client（platform verifier）で、試験用 CA の証明書<br>(b) 試験用 CA の Client で、無関係の自己署名証明書 | どちらも `transport.tls_error`、1 試行 | (a) platform verifier（macOS・Windows は OS の検証機能、Linux は webpki）<br>(b) webpki |
| ホスト名の不一致 | 試験用 CA の Client で、別名の証明書 | `transport.tls_error`、1 試行 | webpki |
| 有効期限切れ | 試験用 CA の Client で、期限切れの証明書 | `transport.tls_error`、1 試行 | webpki |

- **検証経路の違い（記録する事項）**:
  - 本番の platform verifier で確認できるのは「信頼されていない証明書の拒否」だけである。ホスト名の不一致と有効期限切れは、信頼されていない証明書としての拒否が先に起きるため、本番の経路では区別して確認できない。
  - 本番の経路で正常な証明書を受理することの確認は、OS の信頼ストアを変更しないため、Phase 4 では NOT RUN とし、Phase 8 の実 Todoist の試験で確認する。
  - 期待値は `transport.tls_error` のコードと試行回数で確認し、`rustls::CertificateError` の種類には依存しない。macOS の platform verifier は、期限切れなどを `CertificateError::Other` として返す［事実］ため。
- 試験は 3 OS の通常 CI で実行する。OS の信頼ストアを変更しない。

### 10.5 負荷試験（P-14、R2-3）

**［案］** 4D で実施する。CI では実行せず（`#[ignore]` の試験として手動で実行し）、結果を記録に残す。

| 条件 | 内容 |
| --- | --- |
| S1 多数の Connection | 100 Connection が各 5 ページを同時に取得する。モックは 1 応答 200 ms の遅延 |
| S2 期限近傍 | 1 Connection で 60,000 件（300 ページ）前後を取得し、期限の近くでの打ち切り・成功の境界を確認する。60,000 件の取得の成功は必須条件にしない |
| S3 429 の連続 | 一部の Connection に 429 と `Retry-After`（秒数・日付・欠損・不正）を返す |
| S4 大きな本文 | 32 MiB に近いページと、各タスクが短い `labels` を 1,024 件持つページを含む取得。ラベルの累積件数を 1,000,000 件の直前まで増やす取得と、超過で失敗する取得を含める。ピーク RSS を本文のバイト数・ラベルの累積件数と比べて記録する（観測。6.6 節） |
| S5 キャンセル | S1 の途中で半数の取得を破棄する |
| S6 同時通信数の比較 | S1 を同時通信数 4・16・32・64・128 で実行する |
| S7 同一 Connection の多数の要求 | 1 Connection に 50 件の取得を同時に開始し、通信枠の待ちと順番を観測する |
| S8 通信枠の一斉解放 | 通信枠を使い切った状態で、モックが全応答を同時に返して枠を一斉に空ける |
| S9 429 と待機中の要求の競合 | 同じ Connection の要求が各待ちにある間に 429 を返す |
| S10 状態の回収・再生成の競合 | 状態数の上限を小さくした `cfg(test)` の設定で、多数の Connection の生成・回収と取得を並行させる。上限に達した後に新しいキーの要求を連続して送り、走査の回数・時間と、既存の Connection の送信許可の待ち時間（P50・P95）への影響を測る（F-4） |
| S11 キャンセル後の資源 | S5 の後に、通信枠・順番・状態の参照が元に戻ること、ソケット数の推移を確認する |
| S12 深い入れ子の未知の属性［B4-4、R1-N01］ | ページ・要素の未知の属性に、深い入れ子（128 段を超える配列・オブジェクト。32 MiB に近い本文の全体を占める入れ子を含む）を持つページを取得する。32 MiB に近い、閉じ括弧を欠いた不正な JSON（未知の属性の値として `[` だけが続く本文）も含める。JSON 解析の時間、メモリ使用量（ピーク RSS と確保量）、エラー分類（不正な JSON は `todoist.invalid_json`）を、本文のバイト数・入れ子の段数と比べて記録する（観測。6.4 節）。独立レビュー R1 の報告値と 4B の再現の計測は測定条件・指標が異なり得るため、S12 では同じ条件・同じ指標で測り直す |

| 測定項目 | 方法 |
| --- | --- |
| 所要時間 | 取得ごとの P50・P95、スループット（ページ／秒） |
| 待機時間の内訳 | 順番・レート制限・クールダウン・通信枠・再試行（`AttemptReport`） |
| JSON 解析・変換時間 | ページごとに計測する |
| ランタイムの停滞 | 一定間隔のタイマーの遅れ（試験用の監視タスク） |
| 期限の超過量 | 期限から取得の終了までの時間 |
| ピーク RSS・CPU | macOS は `/usr/bin/time -l`、Linux は `/usr/bin/time -v`、Windows は PowerShell の `Get-Process` |
| ソケット数・ファイル記述子数 | macOS・Linux は `lsof -p`、Windows は `Get-NetTCPConnection` |
| サーバー側の同時処理数 | モックのハンドラーの入口・出口で数える |

**必須の不変条件（すべての条件で常に満たす。保証）**:

1. IE 内部の通信枠の占有数が、設定値以下。
2. 各 Connection の許可が、任意の区間で `5 + ⌊t / 1 秒⌋` 件以下。
3. クールダウンの記録時刻から終了時刻の前までに、その Connection の新しい許可が出ない（F-1）。
4. 期限の後に送信を始めない。期限の後に成功を返さない。
5. 試験の終了時に、通信枠がすべて返り、順番がすべて空き、待機中の要求が残らない。
6. 秘密情報の目印がログに現れない。

**検証対象（キャンセル・タイムアウト・再試行対象の応答の破棄がない条件だけで合否を判定する）**:

- S1・S6・S7・S8 のうち、上記の条件を満たす実行で、モックが観測した同時処理数が設定値以下。

**観測（合否を判定せず、値を記録する）**:

- キャンセル・タイムアウトの後の、サーバー側の処理の継続と接続の終了までの時間
- ソケット数・ファイル記述子数の最大値と推移
- ピーク RSS、CPU、ランタイムの停滞、期限の超過量

性能の数値基準は、初回測定の後に決める［承認 P-14］。

## 11. 実装区分

**［案］** ロードマップの Phase 4 は分割せず、次の区分で段階的に進める。各区分の終了時に、fmt・Clippy・通常試験を 3 OS の CI で確認する。依存は、その区分で初めて使うものだけを追加する（2.3 節）。

| 区分 | 依存 | 追加する依存 | 実装対象 | 主な試験 | 終了条件 |
| --- | --- | --- | --- | --- | --- |
| 4A Transport・外部トークン・Config | なし | reqwest、httpdate、hyper、rustls、（dev）rcgen、tokio-rustls | `security::ExternalAccessToken`、`config` の同時通信数、`transport` 全体、`.env.example` とルート README の設定表 | 10.2 節の 4A の行、10.4 節 | 4A の試験が 3 OS の CI で PASS。`cargo tree -d` で hyper・rustls・tokio-rustls が各 1 バージョン |
| 4B Todoist DTO・Domain 変換 | 4A と独立 | serde_json（通常依存へ移す）、serde_path_to_error | `providers::todoist` の DTO・デコード・変換、`domain::time` の解析関数。上限は `BoundedVec` による `results`、`DeserializeSeed` による `labels`（1 タスク 1,024 件）、`LabelBudget` の型と、渡された `LabelBudget` によるページ単位の累積件数の検証（1,000,000 件）。ラベルの上限の分類 | 10.2 節の 4B の行、`labels` の上限の行、ラベルの累積件数の行の 4B の項目 | Phase 2 の変換表・状態表の全行と、6.4 節の分類表の全行に対応する試験が PASS |
| 4C Todoist Provider・ページング | 4A・4B | なし | `TodoistClient`、ページング、ステータスの分類、`ErrorTag`、`TodoistError`、記録の整合。`fetch_tasks` ごとに `LabelBudget` を 1 つ作ってページ間で共有すること、`todoist.too_many_labels` の付帯情報（`labels_before` など）とログ、`FetchReport` のラベルの累積件数 | 10.2 節の 4C の行、ラベルの累積件数の行の 4C の項目 | 4C の試験が 3 OS の CI で PASS |
| 4D 統合検証・独立レビュー・実機検証 | 4A〜4C | なし | 記録（`phase-4-record.md`）、負荷試験、独立レビューの指摘の修正 | 全試験、負荷試験 S1〜S12、Windows・macOS の実機での通常試験 | 必須の不変条件の PASS、独立レビューの Critical・High の解消、検証結果の記録、ユーザーによる主要コードの理解と最終承認 |

4A と 4B は並行に進められる。

4B の完了後・4C の開始前に、serde 1.0.229 の yanked（4B の独立レビュー R1 の観察）への対応を、独立した依存関係の保守作業として行う。更新先の版は別途調査し、ユーザーの承認を受ける。4B では `Cargo.toml`・`Cargo.lock` を変えない［承認 2026-12-15］。

## 12. 引き継ぎ

| Phase | 引き継ぐこと |
| --- | --- |
| 5 | `ExternalAccessToken` の生成元（暗号化保存からの復号。`String` を作る過程の複製を最小にする方法）、401 のときのトークン更新、外部アカウント ID によるレート制限のキーの見直し |
| 6 | 取得全体の期限と実効上限（I-1）、`HttpClient` の生成と `serve` への組み込み、取得処理の受付・同時実行数・複数の取得処理による全体のメモリ予算（P-6・N-1・N-3。6.6 節の目安と負荷試験 S4 の実測を前提にする）、エラーコードと `FailureContext` の `resource_states` への保存、429・クールダウン中の Refresh の扱い |
| 8 | 実 Todoist での取得、本番の TLS 経路での正常な証明書の受理、個人用 Project の応答に `folder_id` がないこと（B4-2）と Fixed の `due.date` の区切り・末尾が大文字の `T`・`Z` であること（B4-1）の実応答との照合、429 の実応答（`Retry-After` の有無と形式）、`error_tag` の許可リストの見直し、レート制限の暫定値とラベルの累積件数の上限の見直し、Docker 配備での CA バンドル |

## 13. 残存リスク・未確認事項

- ページ間のデータ変動による取りこぼしは検出できない。重複は検出して失敗させるが、欠落は次回の取得まで残る。
- Todoist の REST のレート制限値は非公開で、IE の暫定値で 429 を避けられる保証はない。429 の `Retry-After` の有無・形式は未確認（Phase 8）。
- IE が保証するのは許可の時刻の間隔で、サーバーに届く間隔ではない（3.7.7 節）。
- クールダウンの記録の前に許可を得た要求は、429 の後にもサーバーへ届き得る（3.7.4 節の保証範囲）。
- Token Bucket とクールダウンはメモリだけにあり、再起動や同じ Todoist 利用者の再登録で失われる。
- HTTP 日付の `Retry-After` は、`Date` ヘッダーがなければ IE のホストの時計に依存する。
- トークンの複製（呼び出し元の確保の履歴、`HeaderValue`、HTTP スタック、OS）は消去できない。
- デコード・変換の同期処理の間は、期限を厳密に守れない（1 ページ分）。
- Future の 1 回のポーリングの中の同期処理（URL の変換、Resolver の呼び出しなど）は期限で中断できず、その長さだけ試行が期限を超え得る。期限の確認とその後の呼び出しは不可分ではなく、確認の後に OS がスレッドを止めれば、期限の後に `send` の呼び出しやポーリングが起き得る。その結果は成功にしない。既定の Resolver の `getaddrinfo` は、破棄の後も OS の処理が終わるまで続く（3.4 節、H1・R2-L1）。
- hyper-util の内部再送は無効にできない。サーバーが観測する要求の回数は、IE の試行回数と一致する保証がない。
- 識別できない通信エラーは再試行しない。一時的な障害でも、1 試行で失敗する場合がある。
- 名前解決が応答しない場合は、段階を識別できないため通信タイムアウトとして再試行する［承認 N-2］。
- 安全上限（100,000 件・1,000 ページ）と実効上限（期限とレート制限による約 60,000 件）が異なる［承認 P-1］。
- ソケット数・アイドル接続数・サーバー側の処理数は、同時通信数の設定と一致しない（3.8 節）。キャンセルの後に接続が閉じる時期は保証しない。
- 本文サイズ・配列の件数の上限は、厳密なヒープ使用量の上限ではない［承認 N-1］。ラベルは 1 タスク 1,024 件・取得全体 1,000,000 件に抑える［承認 N-3］が、ラベル以外の値や確保の端数によるヒープの使用量は、負荷試験 S4 で実測するまで確定しない（6.6 節）。全体のメモリ予算は Phase 6 で扱う。
- 1,000,000 件の上限は暫定の防御値で、実際の利用者のラベルの総数（1 タスクのラベル数 × タスク数）がこれを超えると取得が失敗する。Phase 8 の実データと Phase 6 の見直しで確認する。
- 本番の TLS 経路（platform verifier）では、正常な証明書の受理、ホスト名の不一致・期限切れの区別を Phase 4 で試験しない（10.4 節）。
- `get` は型の上では任意の URL を受け取れる。トークンの送信先は、モジュールの公開範囲とレビューで担保する（6.1 節）。
- Domain の Todoist 型の `Debug` は利用者データを含む。ログに渡さない規約で防ぐが、型では強制しない。
- 上限に達した状態数の表では、状態が回収可能になってから最大約 1 秒、新しい Connection の要求が拒否され得る（3.7.5 節、F-4）。
- 未知の属性の値は深さを数えずに読み飛ばす［承認 B4-4］。コールスタックは使わないが、入れ子の段数に比例するヒープ（serde_json の内部バッファ）と、読み飛ばすバイト数に比例する CPU 時間を使う。閉じ括弧を欠いた不正な本文では段数が本文のバイト数近くに達し、`Vec` の伸長で確保量・RSS は本文の大きさを超え得る（独立レビュー R1 の報告値では本文 33,554,431 B に確保量のピーク 33,554,480 B、実装担当の再現の計測では 32 MiB 弱の本文に確保の要求の最大 48.0 MiB・RSS の増加 約 64 MiB。2 つは測定条件・指標が異なり得る）。本文の上限はこのヒープの厳密な上限ではなく、条件をそろえて S12 で実測するまで値は確定しない（6.4 節、R1-N01）。
- 個人用 Project の `folder_id` を、属性があれば拒否する（B4-2）。Todoist が個人用の応答に `folder_id` を含めるようになると、その Project の取得全体が失敗する。Phase 8 の実応答で確認する。
- 本書のライブラリの事実は、2.3 節の版のソースで確認した。版を上げる場合は再確認が必要である。

## 14. 追加承認が必要な事項

P-1〜P-14、Q-1〜Q-13、N-1〜N-3 と P-15（本書の［案］全体）はすべて承認済みである（2026-12-11）。最終レビュー指摘 F-1〜F-4 は、承認済み事項を変えずに記述を確定するもので、本書に反映した。4A の R2 対応後の追加修正で次の B-1 の確認が必要になり、ユーザーは選択肢 (b) を承認した（2026-12-11）。4B の実装中に B4-1〜B4-6 を報告し、2026-12-15 にユーザーが B4-1〜B4-4 の判断を承認した。B4-5・B4-6 は記録だけで、契約を変えない。同日、4B の独立レビュー R1（総合判定 READY、Critical・High・Medium 0 件、Low 3 件）の Low 3 件への対応をユーザーが承認した（R1-N01〜N03）。さらに同日、独立再レビュー R2 の前の文書の最終修正 3 件をユーザーが承認した（下の表の「R1 の計測値」「7.4 の深さ」「serde の yanked」）。追加承認が必要な事項は残っていない。serde の更新先の版は、4B の完了後に別途調査して承認を受ける。実装中に仕様の変更が必要になった場合は、本書を独断で変更せずに報告する。

| ID | 事項 | 判断 | 経緯 |
| --- | --- | --- | --- |
| B-1 | 期限の後に得た、再試行の対象外のステータス（3xx、400・401・403・404 など）の応答で終わった取得の `stopped` | 承認（2026-12-11）: 選択肢 (b)。`StopReason::NonRetryableStatus` を追加し、この場合に設定する。`last_status`・`retry_after`・`attempts` の契約、期限内の最終応答（`stopped = None`）、DNS・TLS のエラーの扱いは変えない（3.1・3.4・3.6・7.2・7.3 節） | R2 の追加修正で `stopped = None` と実装し、7.3 節の「再試行対象のコードで終わった `Err` は、再試行しなかった理由を `report.stopped` に持つ」と 3.1 節の表に文言上当てはまらないこと、既存の 6 つの `StopReason` に該当がないことを報告した。選択肢は (a) 7.3 節に例外を書き加える、(b) `StopReason` に値を加える（公開の列挙型の変更） |
| B4-1 | Fixed の `due.date` の日付と時刻の区切り。共通の `parse_rfc3339_utc`（chrono）は小文字の `t`・空白も受理する | 承認（2026-12-15）: 選択肢 (b)。Provider で区切りが大文字の `T`、末尾が大文字の `Z` であることを確かめ、小文字の `t`・空白・小文字の `z`・数値のオフセットを `todoist.invalid_field` とする。`parse_rfc3339_utc` は変えず、精度・閏秒・範囲の契約を保つ（6.5 節） | 4B の実装で、6.5 節の形式の列と共通のパーサーの受理範囲の差を報告した。選択肢は (a) 共通のパーサーの受理範囲のまま、(b) Provider で大文字の `T` も確かめる |
| B4-2 | 個人用 Project に `folder_id` がある場合（Phase 2 は「個人用の定義に属性なし」とだけ記す） | 承認（2026-12-15）: 選択肢 (a)。欠損だけを受理し、`null` を含めて属性があれば `todoist.invalid_field`。ワークスペース用の契約は変えない（6.4 節、[Phase 2](phase-2.md#todoist-projects)）。実応答との整合は Phase 8 で確認する | 4B の実装は (a)（`inbox_project` の規則と対称）。選択肢は (a) 拒否、(b) 値を無視して NULL |
| B4-3 | `parse_date`・`parse_local_datetime` の失敗を表す `DomainError` の列挙子 | 承認（2026-12-15）: `Date(&'static str)`・`LocalDateTime(&'static str)` を追加する。既存の列挙子の意味は変えず、入力値を保持・出力しない契約を保つ（6.5 節） | 公開の列挙型への追加のため確認を求めた。IE の中に `DomainError` の網羅的な `match` はなく、渡す名前は固定の `due.date`・`deadline.date` だけ |
| B4-4 | 6.4 節の「未知の属性の入れ子は 128 段で制限される」という記述 | 承認（2026-12-15）: 選択肢 (a)。未知の属性は引き続き `IgnoredAny` で読み飛ばし、IE 独自の深さの上限を設けない。記述を serde_json 1.0.154 のソースと試験に基づいて訂正し、深い入れ子の解析時間・メモリを 4D の S12 で測る（6.4 節、10.5 節） | 4B の試験で、未知の属性の下の 10,000 段の入れ子が受理されることを確かめ、記述の訂正を提案した |
| B4-5 | 構文エラーの位置 | 記録だけ（2026-12-15）。位置は、serde_json と serde_path_to_error が解析の失敗の時点で報告した位置による（`{` だけなら `?`、`[,]` なら `results[0]`）。分類は 6.4 節の表のとおり `todoist.invalid_json`。位置は許可リストの規則で作るため、入力を含まない | 6.4 節の表は `Syntax`・`Eof` の位置を「問わない」とする |
| B4-6 | `next_cursor` の空文字・長さ・循環の検査 | 記録だけ（2026-12-15）。6.2 節の手順 7 のとおり Phase 4C のページングで検査する。4B は欠損を `todoist.invalid_cursor`、`null` を終端とし、文字列をそのまま返す | 4B の範囲の確認 |
| R1-N01 | 6.4 節の「未知の属性の入れ子」のヒープの見積もり（段数は本文の半分以下で、本文の上限で抑えられる） | 承認（2026-12-15）: 文書だけを直す。閉じた入れ子と閉じ括弧を欠いた入力の段数、論理的な使用量と確保容量、`Vec` の伸長とアロケーターの管理領域を区別し、本文の上限がヒープの厳密な上限でないことを明記する。S12 に 32 MiB に近い閉じ括弧のない不正な JSON を加える。`IgnoredAny`・本文の上限・製品コードは変えない（6.4、10.5、13） | 独立レビュー R1 の Low。閉じ括弧のない本文では段数が本文の大きさ近くになり、確保量はさらに伸長の分だけ増える |
| R1-N02 | ページの最上位の既知の属性の重複の分類 | 承認（2026-12-15）: 文書だけを直す。`results`・`next_cursor` の重複は、エラー位置なしの `todoist.invalid_page`。`next_cursor` の型不一致は `todoist.invalid_cursor`、要素の属性の重複は `todoist.invalid_field` のまま。製品コード・分類・試験の期待値は変えない（6.4、7.4） | 独立レビュー R1 の Low。実装と試験（`a_repeated_attribute_is_rejected`）はこの分類だったが、6.4 節の表と 7.4 節に書かれていなかった |
| R1-N03 | `LabelBudget::accept(after)` が、呼び出し側の渡した値をそのまま残りに設定できた | 承認（2026-12-15）: 案 (b)。`accept(after)` を廃止し、引数のない `accept()` が内部の `checked_sub(1)` で 1 件だけ減らす。0 では状態を変えずに失敗する。試験の途中の残りは `#[cfg(test)]` の `with_remaining`（`TOTAL` 以下）だけで作る。`labels` の読み取りの順序と上限の契約は変えない（6.4） | 独立レビュー R1 の Low。誤った値を渡すと残りが増え、累積件数の不変条件が型で守られていなかった |
| R1 の計測値 | 独立レビュー R1 の報告にある計測値の記録 | 承認（2026-12-15）: R1 の報告値（閉じた入れ子 8,388,608 B → 4,194,304 B、閉じない入れ子 8,388,608 B → 8,388,656 B・33,554,431 B → 33,554,480 B（`Eof`）、IE を通した閉じない開き括弧 1,000,000 個で位置 `?` の `todoist.invalid_json`）を記録に追記する。実装担当の再現の計測とは測定条件・指標が異なり得るため混同せず、確かめていない条件は推測で補わない。条件をそろえた計測は 4D の S12 で行う（6.4、10.5、13） | R1-N01 の対応の時点では、R1 の報告が作業環境に渡っていなかった |
| 7.4 の深さ | 7.4 節の `todoist.invalid_json` の「入れ子が深すぎる」 | 承認（2026-12-15）: 通常のデシリアライズで再帰の深さの制限に達した場合は `todoist.invalid_json` に分類すること、`IgnoredAny` による未知の属性の反復的な読み飛ばしにはその制限が適用されないこと、現在の DTO の構造で制限に達する経路の有無は分類の規則とは別の問題であることを区別して書く。分類と製品コードは変えない（7.4） | R1-N01 の対応の後の報告で、承認の範囲外として残していた |
| serde の yanked | serde 1.0.229 がローカルの crates.io の索引で yanked と表示される（R1 の観察） | 承認（2026-12-15）: 4B の完了後・4C の開始前に、独立した依存関係の保守作業として扱う。4B では `Cargo.toml`・`Cargo.lock` を変えない。更新先の版は別途調査し、承認を受ける（11） | `--locked` のビルドと試験は `Cargo.lock` の版をそのまま使うため、4B の検証には影響しない |

## 15. 参照

- [Phase 4 の事前調査](phase-4-research.md)（公式資料の事実、参照日、出典の一覧）
- [AGENTS.md](../AGENTS.md) · [architecture.md](architecture.md) · [roadmap.md](roadmap.md) · [Phase 2 の詳細設計](phase-2.md) · [Phase 3 の詳細設計](phase-3.md) · [開発・検証手順](development.md)
- 本書で確認したライブラリの事実（いずれも crates.io の公開パッケージのソース、2026-12-11）:
  - reqwest 0.13.5
    - `src/async_impl/client.rs`: hyper-util の `retry_canceled_requests` を公開していないこと、`http1_only`、`pool_max_idle_per_host`、`pool_idle_timeout`、`tls_certs_only`、`dns_resolver`
    - `src/connect.rs`: `with_timeout` が接続全体を包み、期限切れで `TimedOut` を返すこと
    - `src/error.rs`: `is_dns`・`is_timeout`・`is_connect` の判定、`DnsError` の `source`
    - `src/dns/resolve.rs`: Resolver のエラーを `DnsError` に包むこと
  - hyper 1.13.0
    - `src/error.rs`: `is_incomplete_message` が `http1` と `client`・`server` の feature に依存すること、`is_timeout`
    - `src/proto/h1/io.rs`: 読み取りバッファの既定の上限 `8192 + 4096 × 100`
  - hyper-util 0.1.21
    - `src/client/legacy/client.rs`: `retry_canceled_requests` の意味と既定値
    - `src/client/legacy/connect/http.rs`: happy eyeballs の既定 300 ms
  - tokio-rustls 0.26.6
    - `src/common/mod.rs`: rustls のエラーを `io::ErrorKind::InvalidData` に包むこと
  - rustls-platform-verifier 0.7.1
    - `src/verification/apple.rs`・`windows.rs`・`mod.rs`: 検証失敗の `rustls::Error` への対応付け
  - tokio 1.54.1
    - `src/sync/semaphore.rs`: `Semaphore` の公平性
    - `src/sync/mutex.rs`: `Mutex` の FIFO
  - serde_json 1.x
    - `src/de.rs`: `deserialize_struct` が配列も受け付けること、`Deserializer::end`
  - zeroize 1.9.2
    - `src/lib.rs`: `Vec`・`String` の実装が `alloc` を要すること、`[MaybeUninit<u8>]` の消去、`Zeroizing` に取り出す関数がないこと。IE の解決済みの feature は `cargo metadata` で確認
  - rcgen 0.14.12: feature（既定の `ring`、`aws_lc_rs`）
  - Rust 1.100.1 の `io::Error::source()` の挙動は、試験用の小さなプログラムで確認した（リポジトリには含めない）
- Todoist の `error_tag` の記載（`INVALID_ARGUMENT_VALUE`、`UNAUTHORIZED`、`NOT_FOUND`、`PREMIUM_ONLY`）: [OpenAPI](https://developer.todoist.com/openapi.json)（`Last-Modified: Thu, 10 Dec 2026 23:09:12 GMT`、2026-12-11 参照）

## 16. 変更履歴

### 16.H 4B の R2 前の文書の最終修正（2026-12-15）

4B の独立再レビュー R2 の前に、2026-12-15 にユーザーが文書の最終修正 3 件を承認した。文書だけの修正で、エラー分類・製品コード・試験・依存関係は変えていない。記録は [Phase 4 の記録](phase-4-record.md#4b-の-r2-前の文書の最終修正) にある。

| 箇所 | 16.G の後 | R2 前の修正の後 | 契機 |
| --- | --- | --- | --- |
| 冒頭 | — | R2 前の修正と 16.H 節を示す | R2 前 |
| 6.4 節（未知の属性の入れ子の 3） | 4B の再現の計測だけ | 独立レビュー R1 の報告値を加え、再現の計測と分けて書く。2 つは測定条件・指標が異なり得ることと、条件をそろえた計測は S12 で行うことを明記 | R1 の計測値 |
| 7.4 節（`todoist.invalid_json`） | 入れ子が深すぎる | 通常のデシリアライズでの深さの制限の超過は `invalid_json` に分類すること、`IgnoredAny` の読み飛ばしには制限が適用されないこと、DTO の構造で制限に達する経路の有無は分類の規則と別の問題であることを区別 | 7.4 の深さ |
| 10.5 節（S12） | 32 MiB に近い閉じ括弧のない不正な JSON を含む | 同じ条件・同じ指標で測り直すことを明記 | R1 の計測値 |
| 11 章 | — | serde 1.0.229 の yanked への対応を、4B の完了後・4C の開始前の依存関係の保守作業とする | serde の yanked |
| 13 章 | 再現の計測の値 | R1 の報告値を並べ、2 つの条件・指標が異なり得ることを明記 | R1 の計測値 |
| 14 章 | R1-N01〜N03 まで | R1 の計測値・7.4 の深さ・serde の yanked の判断と経緯 | R2 前 |
| 17 章 | — | 上の 3 件の反映先 | R2 前 |

### 16.G 4B の独立レビュー R1 への対応（2026-12-15）

4B の独立レビュー R1 の総合判定は READY で、Critical・High・Medium は 0 件、Low は 3 件だった。2026-12-15 にユーザーが Low 3 件すべてへの対応を承認した。N01・N02 は文書だけ、N03 は `LabelBudget` の消費のインターフェースの変更（案 (b)）で、上限・分類・処理順序の契約は変えていない。実装・試験・検証は [Phase 4 の記録](phase-4-record.md#4b-の独立レビュー-r1-への対応) にある。

| 箇所 | 16.F の後 | R1 への対応の後 | 契機 |
| --- | --- | --- | --- |
| 冒頭 | — | R1 への対応と 16.G 節を示す | R1 |
| 6.4 節（表、ラベルの読み取り） | `remaining` から 1 を引く（`checked_sub`） | 引数のない `LabelBudget::accept()` が 1 件だけ減らし、0 では状態を変えずに失敗する。残りを設定する手段は試験専用の `with_remaining` だけ。4C の使い方（`new`・`accepted`） | R1-N03 |
| 6.4 節（可変長の値、未知のフィールド） | 本文の上限（32 MiB）で抑えられる | 本文の大きさに比例するが、本文の上限はヒープの厳密な上限ではない | R1-N01 |
| 6.4 節（未知の属性の入れ子の 3） | 段数は本文のバイト数の半分以下で、本文の上限で抑えられる | 閉じた入れ子と閉じ括弧を欠いた入力の段数、論理的な使用量と確保容量、`Vec` の伸長・アロケーターの管理領域を区別し、再現の計測を示す | R1-N01 |
| 6.4 節（分類表と最上位の属性の重複） | 空（最上位がオブジェクトでない） | 最上位の `results`・`next_cursor` の重複を加え、エラー位置なしと明記。`next_cursor` の型不一致と要素の属性の重複は変わらないことを明記 | R1-N02 |
| 7.4 節（`todoist.invalid_page`） | — | 最上位の `results`・`next_cursor` の重複（エラー位置なし） | R1-N02 |
| 10.5 節（S12） | 深い入れ子の未知の属性 | 32 MiB に近い閉じ括弧のない不正な JSON を加え、メモリ使用量とエラー分類も記録する | R1-N01 |
| 13 章 | 上限は本文の上限だけ | 閉じ括弧のない本文で確保量・RSS が本文の大きさを超え得ること | R1-N01 |
| 14 章 | B4 まで | R1-N01〜N03 の判断と経緯 | R1 |
| 17 章 | — | R1-N01〜N03 の反映先 | R1 |

### 16.F 4B の追加判断 B4-1〜B4-6 の反映（2026-12-15）

Phase 4B の実装中に報告した B4-1〜B4-6 について、2026-12-15 にユーザーが B4-1〜B4-4 の判断を承認した。B4-5・B4-6 は記録だけで、契約は変えていない。ほかの承認済み事項は変えていない。判断の理由は 14 章、実装・試験・検証は [Phase 4 の記録](phase-4-record.md#4b-の追加判断-b4-1b4-6-の反映) にある。

| 箇所 | 16.E の後 | B4 の反映の後 | 契機 |
| --- | --- | --- | --- |
| 冒頭 | 追加判断は P・Q・N | B4-1〜B4-6 を加え、16.F 節を示す | B4 |
| 6.4 節（表、Projects の 2 形式） | 各形式の必須・禁止属性は変換で検査する | 個人用の `folder_id` は欠損だけを受理し、`null` を含めて属性があれば `todoist.invalid_field` | B4-2 |
| 6.4 節（可変長の値、未知のフィールド） | 入れ子の深さは serde_json の既定の 128 で制限される | 読み飛ばしは深さを数えず、128 段の制限を受けない。IE 独自の上限は設けない | B4-4 |
| 6.4 節（［事実］、未知の属性の入れ子） | serde_json は既定で、入れ子の深さを 128 に制限する | 通常のデシリアライズの深さの制限、`IgnoredAny` の反復的な読み飛ばし、内部バッファのヒープ、入力の大きさに比例する CPU 時間を区別して記述 | B4-4 |
| 6.5 節（日時の表） | Fixed は末尾が大文字の `Z` | 区切りの `T` と末尾の `Z` がどちらも大文字。小文字の `t`・空白などの区切りは `todoist.invalid_field`。Date・Floating の解析関数の失敗は `DomainError::Date`・`LocalDateTime` | B4-1、B4-3 |
| 6.5 節（Due の種別の判定） | 大文字の `Z` 付きの日時 | 区切りが大文字の `T`、末尾が大文字の `Z` の日時。上記以外に小文字の `t`・空白などの区切りを追加 | B4-1 |
| 10.2 節（DTO、変換） | — | 未知の属性の深い入れ子、Fixed の区切り、個人用 Project の `folder_id` の試験 | B4-1、B4-2、B4-4 |
| 10.5 節 | S1〜S11 | S12（深い入れ子の未知の属性の解析時間とピーク RSS）を追加 | B4-4 |
| 11 章（4D） | 負荷試験 S1〜S11 | S1〜S12 | B4-4 |
| 12 章（Phase 8） | — | 個人用 Project の `folder_id` と Fixed の区切り・末尾の実応答との照合 | B4-1、B4-2 |
| 13 章 | — | 未知の属性の読み飛ばしの資源消費、個人用 `folder_id` の拒否による取得の失敗 | B4-2、B4-4 |
| 14 章 | B-1 だけ | B4-1〜B4-6 の判断と経緯 | B4 |
| 17 章 | — | B4-1〜B4-4 の反映先 | B4 |
| [Phase 2](phase-2.md) | — | Projects の表の `folder_id`、Due の表の Fixed の形式、未確認事項に 2026-12-15 の追記（保存の契約は変えない） | B4-1、B4-2 |

### 16.E 独立再レビュー R3 の Low への対応（2026-12-11）

独立再レビュー R3 は、前回までの指摘をすべて RESOLVED とし、新規の指摘は Low 1 件（文書の記述差）だった。ユーザーは Phase 4A の CI 実行候補化を承認し、Low の訂正を指示した。契約・製品コード・試験コード・依存関係は変えていない。記録は [Phase 4 の記録](phase-4-record.md#4a-の独立再レビュー-r3-と-ci-実行候補) にある。

| 箇所 | 16.D の後 | 訂正の後 | 契機 |
| --- | --- | --- | --- |
| 3.1 節（表、通信の失敗の行） | `last_status` はそれ以前の試行で受けたステータス | 最後に取得した HTTP ステータス（同じ試行で 200 のヘッダーを得た後に本文がタイムアウトした場合は 200）。3.1 節の「記録の項目の意味」と同じ | R3 Low |
| 10.2 節（期限の行） | IE の期限の確認が期限の後の結果を「捨てる」単体試験 | `Late` として保持し、必要な記録・状態更新を行うが、成功として採用しない単体試験（R2 の `Timed<T>` と一致） | R3 Low |

### 16.D B-1 の対応（2026-12-11）

ユーザーは B-1 に選択肢 (b) を採用した。ほかの設計判断は変えていない。実装と検証は [Phase 4 の記録](phase-4-record.md#4a-の-b-1-の対応) にある。

| 箇所 | 16.C の後 | B-1 の対応の後 | 契機 |
| --- | --- | --- | --- |
| 3.1 節（表、記録の項目の意味） | 期限の後の再試行の対象外のステータスは `stopped = None`［要確認 B-1］ | `stopped = NonRetryableStatus` | B-1 (b) |
| 3.4 節 | 期限の後の 3xx・4xx などは再試行しない | 加えて `stopped = NonRetryableStatus`。期限内は `None` のまま | B-1 (b) |
| 3.6 節 | 打ち切り理由の優先順位 1〜5 | 0 として `NonRetryableStatus` を先頭に追加 | B-1 (b) |
| 7.2 節 | `StopReason` は 6 つ | 7 つ（`NonRetryableStatus`） | B-1 (b) |
| 7.3 節 | — | 期限の後の再試行の対象外のステータスで終わった `Err(transport.timeout)` の `stopped` | B-1 (b) |
| 10.2 節 | 期限の後の最終ステータスは `stopped = None` | `stopped = NonRetryableStatus` | B-1 (b) |
| 14 章 | B-1 確認待ち | B-1 承認済み。追加承認が必要な事項なし | B-1 (b) |
| 17 章 | — | B-1 の反映先 | B-1 (b) |

### 16.C R2 対応後の追加修正（2026-12-11）

ユーザーは R2-H1・R2-M1・R2-L1 の修正方針、`Timed<T>` の採用、期限の保証の明確化を承認し、期限の後に得た HTTP 応答の再試行の判定と既存の契約との不整合の解消を指示した。承認済みの設計判断（P-4、Q-11、3.6 節の表、F-2）は変えていない。実装と検証は [Phase 4 の記録](phase-4-record.md#4a-の-r2-対応後の追加修正) にある。

| 箇所 | 16.B の後 | 追加修正の後 | 契機 |
| --- | --- | --- | --- |
| 3.3 節（手順 5）、3.4 節 | 期限の後の応答は、ステータスにかかわらずタイムアウトとして既存の再試行の条件（通常の待機）に従う | 結果は `transport.timeout` のまま、再試行の可否は取得したステータスと `Retry-After` で期限内と同じに決める（2xx だけタイムアウトとして再試行） | 追加修正 1・2 |
| 3.1 節 | — | 表に期限の後の応答の行。最終のエラー・`last_status`・`retry_after`・`stopped` の意味 | 追加修正 1 |
| 3.6 節 | 打ち切り理由の優先順位が未記載 | `retry::next` の判定順として明記 | 追加修正 2 |
| 10.2 節 | — | 期限の後の各ステータス・`Retry-After`・DNS・TLS の試験 | 追加修正 4 |
| 14 章 | 追加承認が必要な事項なし | B-1（期限の後の再試行の対象外のステータスの `stopped`） | 7.3 節との文言の不一致 |

### 16.B 4A の独立再レビュー R2 への対応（2026-12-11）

独立再レビュー R2 では、前回の指摘 6 件のうち 5 件が RESOLVED、H1 が PARTIALLY RESOLVED とされ、新たに R2-H1・R2-M1・R2-L1 が指摘された。期限による取得結果の採否と、取得済みの情報の処理を分けて対応した。承認済みの契約（3.1 節の型と戻り値、試行回数の定義と消費済みのトークン（F-2）、エラーコード、上限）は変えていない。実装と検証は [Phase 4 の記録](phase-4-record.md#4a-の独立再レビュー-r2-への対応) にある。

| 箇所 | 16.A の後 | 対応後 | 契機 |
| --- | --- | --- | --- |
| 3.3 節（手順 5）、3.4 節 | 期限の後に得た結果は捨てて `transport.timeout` | 3 つの判断（始める・続けるか、取得済みの記録、成功として返すか）を分ける。`before` の結果は `InTime`・`Late`・`Expired`。期限の後に得た応答は記録し、429 ならクールダウンを記録してから、タイムアウトとして既存の再試行の条件に従う | R2-H1 |
| 3.4・3.9 節、7.5 節 | 期限の後のチャンクの扱いが未定義 | `body_bytes_read` に加え、格納・計上しない。上限の判定より期限を優先し、タイムアウト | R2-M1 |
| 3.4 節、13 章 | 「期限の後に `send` を呼ばない」「期限の後にポーリングしない」 | 確認の時点の条件として記述。確認と呼び出しは不可分ではなく、OS がスレッドを止め得ること。1 回のポーリングの中の同期処理は中断できないこと。期限の直後の通信を物理的に完全に禁止できるとは書かない | R2-L1 |
| 10.2 節 | — | 期限をまたいだ 429・200・404・チャンク、試行の期限と全体の期限の区別、起床を通知しない Future の試験を追加 | R2-H1・R2-M1 |

### 16.A 4A の独立レビューへの対応（2026-12-11）

Phase 4A の独立レビュー（Critical 0、High 1、Medium 2、Low 3）への対応。承認済みの契約（3.1 節の型と戻り値、試行回数の定義、トークンの消費、エラーコード、上限）は変えていない。実装の詳細と検証は [Phase 4 の記録](phase-4-record.md#4a-の独立レビューへの対応) にある。

| 箇所 | 確定版 | 対応後 | 契機 |
| --- | --- | --- | --- |
| 冒頭 | — | レビューへの対応を記載 | — |
| 3.3・3.4・3.7.7 節、13 章 | 試行の期限を `min(30 秒, 残り)` の長さで記述。送信前の期限の確認は許可の直後だけ | 絶対時刻 `attempt_deadline` として保持し、送信と本文に同じ時刻を使う。組み立ての後の再確認。reqwest の相対タイマーと `timeout_at` のポーリング順の事実。IE が保証する範囲と下位ライブラリ・OS の範囲 | H1 |
| 10.2・10.3 節 | 期限・キャンセル・Retry-After・クールダウン・Proxy・秘密情報の試験項目 | 組み立て中の期限切れ、Resolver の呼び出しを同期点にした破棄、本文の一部の後の破棄、試験の待機の期限、`Unrepresentable` の正規化、429 の記録の順序、Proxy の対照経路と `NO_PROXY` の除去、本番のフィルターの試験を追加 | H1・M1・M2・L1・L2・L3 |
| 2.3 節、10.2 節（エラーの分類） | `Content-Length` 不足の切断が `is_incomplete_message` を通る | 応答の前・ヘッダーの途中の切断は `is_incomplete_message`、`Content-Length` 不足は `UnexpectedEof` の `io::Error`。分類の結果は同じ | A-1 |
| 8 章 | reqwest・hyper・rustls の `log` を転送しない | hyper-util は `tracing` に直接、DEBUG・TRACE で接続先を記録し、本番のフィルターで除外されること | A-2 |
| 2.3 節 | — | base64 の推移依存による版の重複を記録（統一しない） | A-3 |

### 16.0 改訂 4 から確定版への変更（F-1〜F-4、2026-12-11）

| 箇所 | 改訂 4 | 確定版 | 契機 |
| --- | --- | --- | --- |
| 冒頭・0 章・14 章 | Draft（改訂 4）、P-15 は未承認 | Approved。P-15 の承認、［案］の承認、追加承認が必要な事項なし | P-15 |
| 3.7.4 節、10.2・10.5 節 | 「記録した時点より後に許可を出さない」 | 禁止は記録時刻から終了時刻の前まで。受信時刻と記録時刻の区別。終了時刻ちょうどに必ず送信できるとは限らないこと。試験は記録時刻を基準にする | F-1 |
| 3.1・3.3・3.7.7・3.10・3.11 節、10.2 節 | 許可と試行の関係が未定義 | 許可・トークン消費・`send` の呼び出しの区別。許可の後に送信しない場合。`attempts` は `send` の呼び出しの回数。不一致の試験 | F-2 |
| 3.1・3.9・7.2・7.5 節、10.2 節 | `body_bytes` の 1 種類、`bytes_read`、失敗の経路は失敗したページの記録だけ | サーバーの送信・読み取り・格納の 3 つのバイト数。上限超過のチャンクの計数。`FetchTotals` を成功・失敗の両経路で共有。試験の期待値の修正 | F-3 |
| 3.7.5 節、10.2・10.5 節、13 章 | 上限で新しいキーごとに走査 | 上限到達時の走査を 1 秒に 1 回に制限し、採用理由を記録。S10 に上限到達後の連続した新しいキーの要求を追加 | F-4 |

### 16.1 改訂 3 から改訂 4 への変更

| 箇所 | 改訂 3 | 改訂 4 | 契機 |
| --- | --- | --- | --- |
| 冒頭・0 章・1.4 節 | Draft（改訂 3）、N-1〜N-2 | Draft（改訂 4）、N-3 を追加 | N-3 |
| 2.2 節 | `labels` は `BoundedVec` | Tasks のページ・要素・`labels` の `DeserializeSeed`、`LabelBudget` | N-3 |
| 6.2 節 | — | `LabelBudget` の作成とページ間の共有、デコード中の 3 つの件数上限 | N-3 |
| 6.4 節 | `labels` は `BoundedVec<String, 1024>` | `DeserializeSeed` と `LabelBudget` による N-1・N-3 の検証手順、溢れの防止、二重計数の防止、ラベルの上限の分類、可変長の値の表に取得全体のラベルを追加 | N-3 |
| 6.6 節 | 取得全体で約 4,470 万個・約 1 GiB に達し得る | 取得全体で高々 1,000,000 個（`String` の本体で約 23 MiB）。ヒープの上限ではないことは維持 | N-3 |
| 7 章 | — | `todoist.too_many_labels`、`labels_before`、`FetchReport` のラベルの累積件数、`LabelBudget` の記録の整合 | N-3 |
| 8 章 | — | ラベルの累積件数の記録、上限超過のログ、ラベル名を記録しないこと | N-3 |
| 9 章 | — | I-16 を追加 | N-3 |
| 10 章 | — | ラベルの累積件数の試験（999,999・1,000,000・1,000,001、ページをまたいだ超過、N-1 との独立、再試行で二重計数しない、途中の結果を返さない）。S4 の条件 | N-3 |
| 11 章 | 4B に `labels` の上限 | 4B は DTO と `LabelBudget` による検証、4C は取得ごとの `LabelBudget` の管理・エラー・ログ | N-3 |
| 12〜14 章 | — | 引き継ぎ（上限の見直し）、残存リスクの更新、P-15 の範囲 | N-3 |
| 17 章 | 29 項目 | 30 項目（N-3 を追加） | N-3 |

### 16.2 改訂 2 から改訂 3 への変更

| 箇所 | 改訂 2 | 改訂 3 | 契機 |
| --- | --- | --- | --- |
| 冒頭・0 章 | Draft（改訂 2）、［要判断 N-n］の表記 | Draft（改訂 3）。N-1・N-2 を承認済みとし、［要判断］の表記を削除 | N-1・N-2 |
| 1.4 節 | なし | N-1・N-2 の決定。推奨案から変わった決定の一覧 | N-1・N-2 |
| 3.5 節 | 接続の期限切れと DNS の扱いは要判断 | 承認済み。独自の DNS Resolver を導入しないこと、試験の Resolver は `cfg(test)` だけであることを明記 | N-2 |
| 6.4 節 | `labels` の件数の上限なし | `labels` を `BoundedVec<String, 1024>` でデコード中に制限。可変長の値の確認の表 | N-1 |
| 6.6 節 | 増幅は要判断（上限を設けず受容する案） | Phase 4・6 の責務の分担、ヒープの上限ではないことの明記、`labels` の上限で抑えられる範囲と抑えられない範囲の目安 | N-1 |
| 7.4 節 | — | `todoist.invalid_field` に `labels` の超過を追加 | N-1 |
| 9 章 | — | I-15 を追加。I-4 を承認済みに更新 | N-1・N-2 |
| 10 章 | — | `labels` の上限の試験（境界、型不一致、巨大な配列、秘密情報）。S4 の条件。応答しない Resolver の試験の期待 | N-1・N-2 |
| 11〜14 章 | N-1・N-2 は要判断 | 4B に `labels` の上限を追加。引き継ぎと残存リスクを更新。残る判断は P-15 だけ | N-1・N-2 |
| 17 章 | 27 項目 | 29 項目（N-1・N-2 を追加） | 最終確認 |

### 16.3 改訂 1 から改訂 2 への変更

| 箇所 | 改訂 1 | 改訂 2 | 契機 |
| --- | --- | --- | --- |
| 1.3 節 | Q-1〜Q-13 は要判断 | 承認済みとして記載 | Q-1〜Q-13 |
| 2.1・6.1 節 | 公開範囲の規定なし | `transport`・`providers` を `pub(crate)`。固定の接続先、`cfg(test)` だけの差し替え、任意の URL への送信の担保 | 最終確認（通信先） |
| 2.3 節 | hyper の feature の指定なし。依存と区分の対応なし | hyper に `client`・`http1` を明示。追加する区分の列。bytes を使わない | 最終確認（依存） |
| 3.1 節 | `HttpConfig` の公開フィールド、`Err` に付帯情報なし、本文は `Bytes` | `MaxConcurrentRequests`、`AttemptReport` を両経路に付ける、戻り値の表、本文は `Vec<u8>` | 最終確認（Config、記録の整合） |
| 3.2 節 | HTTP/1.1 は feature だけで担保、アイドル接続は要判断 | `http1_only()` を明示、`pool_max_idle_per_host`・`pool_idle_timeout(90 秒)` | 最終確認（HTTP/1.1）、Q-8 |
| 3.3 節 | 再試行の待機の後に送信の許可へ進む | `not_before` を渡し、待機を絶対時刻で扱う | 最終確認（待機） |
| 3.5 節 | タイムアウト → DNS → TLS の順 | DNS → TLS → タイムアウトの順。ライブラリの事実、`get_ref()` による走査、走査の上限、接続の期限切れと DNS（N-2） | R2-4 |
| 3.6 節 | `u64` を超える数字は「60 秒超」 | `Unrepresentable` と `Invalid` を区別し、表現範囲の扱いを統一。各ステータスの扱いの表、重複加算しないこと | Q-1・Q-5・Q-11、最終確認（オーバーフロー） |
| 3.7.2・3.7.3 節 | ロックの前の時刻で判定、60 秒の上限は 1 回の待ちごと | ロックの後に時刻を取得、期限の確認と消費を同じ区間で行う。待機の累計で 60 秒を判定。順番・通信枠は期限だけ。再試行の待機は順番の外 | R2-2、Q-3・Q-10 |
| 3.7.4 節 | 「バケットを空にする」 | 「最大 1 トークン相当から再開」。`Unrepresentable` で `UntilRestart`、溢れの扱い | R2-1、Q-2・Q-5 |
| 3.7.5 節 | 上限は要判断 | 65,536 件で確定。回収での時刻の扱い | Q-4、R2-2 |
| 3.8・3.10 節 | 破棄した接続は閉じると記載 | 保証と観測を区別。接続の終了は観測 | R2-3 |
| 3.9 節 | 計数と受信量の区別なし | 計数するバイト・しないバイト、バッファの容量の頭打ち | 最終確認（本文） |
| 4 章 | 文字種は要判断 | Q-9 の確定。`=` の前に 1 文字以上 | Q-9、最終確認（トークン） |
| 6.2 節 | URL 2,048 バイト、200 件はデコード後に検査 | URL 4,096 バイト、200 件はデコード中に適用 | Q-6、最終確認（資源） |
| 6.4 節 | オブジェクトの保証なし | オブジェクトだけを受理する読み取り、`BoundedVec` | 最終確認（DTO） |
| 6.6 節 | ヒープの増幅の記載なし | 小さな値の増幅（N-1） | 最終確認（資源） |
| 7 章 | `TransportError` に試行の記録なし | `report`、`FailureContext`、7.5 節（両経路の整合）、`StopReason` | 最終確認（記録の整合） |
| 10 章 | 同時受信数を必須の不変条件とした。TLS は 3 つの場合 | 保証・検証対象・観測を区別。TLS は 4 つの場合（有効期限切れを追加）と検証経路の記録。R2-1・R2-2・R2-4 の試験を追加 | R2-1〜R2-5 |
| 11 章 | 依存の追加先が曖昧 | 区分ごとの追加する依存 | 最終確認（依存） |
| 14 章 | Q-1〜Q-13 | N-1・N-2 と P-15 | — |
| 17 章 | なし | 承認済み 27 項目の反映先 | 最終確認 |

### 16.4 初回 Draft から改訂 1 への変更（要約）

- 送信直前の許可方式（R-1）
- 429 のクールダウン（R-2）
- 状態の上限と回収（R-3）
- `error_tag` の許可リストと安全なエラー位置（R-4）
- トークンの所有型を `Vec<u8>` に変更（R-5）
- 同時通信数の保証範囲（R-6）
- エラー分類と内部再送の保証範囲（R-7）
- 本文・カーソル・JSON の検査（R-8）
- P-1〜P-14 の反映、負荷試験 S6〜S11 の追加

## 17. 承認済み事項の反映先

| ID | 本文 | 擬似コード・型 | エラーコード・記録 | 試験 |
| --- | --- | --- | --- | --- |
| P-1 | 6.6、9 | — | `todoist.too_many_items`・`too_many_pages` | ページングの境界、S2 |
| P-2 | 2.3、3.5 | 3.5 節の判定 6 | `transport.connection_lost` | エラーの分類、切断 |
| P-3 | 3.5 | 3.5 節の判定 1 | `transport.dns_failed` | エラーの分類（失敗する Resolver） |
| P-4 | 3.6 | `RetryAfter::Invalid` | `StopReason::InvalidRetryAfter` | Retry-After |
| P-5 | 3.6、3.7.4 | 3.7.3 節の (0)、`on_429` は 429 だけ | — | クールダウン（503 は記録しない） |
| P-6 | 3.7.6 | — | — | S7 |
| P-7 | 5 | `MaxConcurrentRequests` | `ConfigError::Invalid` | Config、S6 |
| P-8 | 5、12 | — | — | — |
| P-9 | 8 | — | ログの項目 | 秘密情報 |
| P-10 | 6.4 | `SafePath` | `FailureContext.position` | DTO |
| P-11 | 10.4 | — | — | TLS |
| P-12 | 3.5 | 3.5 節の判定 2 | `transport.tls_error` | エラーの分類、TLS |
| P-13 | 6.7 | — | — | S4（解析・変換時間、停滞） |
| P-14 | 10.5 | — | — | 必須の不変条件 |
| Q-1 | 3.6、3.7.4 | `on_429` の `DEFAULT_429_COOLDOWN` | — | クールダウン（欠損・不正・曖昧） |
| Q-2 | 3.7.4 | `on_429` の `tat = max(tat, E + τ)` | — | クールダウン（終了の前後、1 秒ごと） |
| Q-3 | 3.7.3 | `turn` と `drop(turn)` | — | 送信直前の判定（FIFO、通信中は保持しない） |
| Q-4 | 3.7.5 | `limiter.state` | `transport.rate_state_exhausted` | 状態の回収、S10 |
| Q-5 | 3.6、3.7.4 | `RetryAfter::Unrepresentable`、`Cooldown::UntilRestart` | `transport.cooling_down` | Retry-After、溢れ |
| Q-6 | 6.2 | — | `todoist.invalid_cursor` | ページング（1,024・4,096 の境界） |
| Q-7 | 6.3 | `ErrorTag` | `FailureContext.error_tag` | ステータス |
| Q-8 | 3.2、3.8 | Client の構成 | — | S6・S11（ソケット数の観測） |
| Q-9 | 4 | `ExternalAccessToken::new` | `InvalidExternalToken` | トークン |
| Q-10 | 3.7.3 | `limited_wait`、`timeout_at(deadline, ..)` | `transport.rate_limit_wait_exceeded`・`cooling_down` | GCRA（累計 60 秒、延長での回避の防止） |
| Q-11 | 3.6 | 3.6 節の各ステータスの表 | `report.retry_after` | Retry-After（500・502・503・504） |
| Q-12 | 6.4 | `Field<T>` | `todoist.invalid_field` | DTO |
| Q-13 | 6.5 | Fixed の解析 | `todoist.invalid_field`・`invalid_value` | 変換（`+00:00`・小文字の `z`） |
| N-1 | 6.4、6.6、12、13 | `labels` の `DeserializeSeed`（1 タスク 1,024 件） | `todoist.invalid_field`（位置 `results[i].labels`） | `labels` の上限、ラベルの累積件数（独立した適用）、S4 |
| N-2 | 3.5、10.1 | 3.5 節の判定順 1〜3 | `transport.dns_failed`・`transport.timeout` | エラーの分類（失敗する・応答しない Resolver） |
| N-3 | 6.2、6.4、6.6、7.2、7.4、7.5、8、11、12、13 | `LabelBudget`、`labels` の `DeserializeSeed` | `todoist.too_many_labels`、`labels_before`、`FetchReport`、ログ | ラベルの累積件数、S4 |
| B-1 | 3.1、3.4、3.6、7.2、7.3 | `RetryBasis::FinalStatus`、`decide_retry` | `StopReason::NonRetryableStatus` | 期限の後の最終ステータス（`late_final_statuses_are_not_retried`、`a_late_response_is_recorded_but_never_a_success`） |
| B4-1 | 6.5、12 | `convert_due` の `is_fixed_form` | `todoist.invalid_field`（位置 `results[i].due.date`） | 変換（`a_fixed_due_date_is_written_with_upper_case_t_and_z`） |
| B4-2 | 6.4、12、13、[Phase 2](phase-2.md#todoist-projects) | `convert_project` の `absent(&folder_id, ..)` | `todoist.invalid_field`（位置 `results[i].folder_id`） | 変換（`a_personal_project_has_no_folder_id`） |
| B4-3 | 6.5 | `DomainError::Date`・`DomainError::LocalDateTime` | `todoist.invalid_value` の source | `domain` の日時の解析、変換 |
| B4-4 | 6.4、10.2、10.5、13 | 未知の属性の `IgnoredAny`（IE の上限なし） | `todoist.invalid_json`（不正な JSON） | DTO（`unknown_attributes_are_skipped_at_any_depth`）、S12 |
| R1-N01 | 6.4、10.5、13 | — | — | S12（閉じ括弧のない不正な JSON を含む） |
| R1-N02 | 6.4、7.4 | — | `todoist.invalid_page`（エラー位置なし） | DTO（`a_repeated_attribute_is_rejected`） |
| R1-N03 | 6.4 | `LabelBudget::accept()`・`is_exhausted()`、試験専用の `with_remaining` | — | デコード（`a_budget_only_goes_down_one_label_at_a_time`、`a_test_budget_never_starts_above_the_total`）、DTO（`only_labels_that_were_read_are_counted`） |
| R1 の計測値 | 6.4、10.5、13 | — | `todoist.invalid_json`（閉じない入れ子） | 既存（`decode::unknown_attributes_are_skipped_at_any_depth`: 未知の属性の下の 1,000 段の入れ子の不正な JSON（閉じ括弧が 1 つ足りないものなど）が位置 `?` の `invalid_json`）、S12（4D） |
| 7.4 の深さ | 7.4 | — | `todoist.invalid_json`（分類は変えない） | 既存（`decode::unknown_attributes_are_skipped_at_any_depth`: 値を読む入れ子は 128 段で `Syntax`、読み飛ばしは深さを数えない） |
| serde の yanked | 11 | — | — | — （4B の完了後・4C の開始前の依存関係の保守） |
