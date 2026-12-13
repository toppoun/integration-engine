# Phase 4 事前調査 — HTTP 通信基盤と Todoist Provider

文書の状態は **Draft**。Phase 4 の詳細設計に向けた調査結果であり、本書の設計候補・推奨・提案値は承認済み仕様ではない。製品コード、試験コード、依存関係、Migration は変更していない。実アカウントを使う Todoist API の呼び出しは行っていない。

| 項目 | 内容 |
| --- | --- |
| 基準コミット | `ccebd980d00fcdca6e02f917a42025be245b5faa`（`main`、PR #5 のマージコミット） |
| 調査日 | 2026-12-11 |
| 対象 | HTTP 通信基盤（Transport）、Todoist Provider（Projects・アクティブな Tasks の取得と Domain 変換）、両者の試験方法 |
| 対象外 | OAuth と認証情報の永続化・接続管理（Phase 5）、Refresh の制御と DB 保存（Phase 6）、業務 HTTP API・CLI（Phase 7）、Notion・GitHub Provider、Webhook・定期 Polling |

本書の区分は次のとおり。

| 区分 | 意味 |
| --- | --- |
| 承認済み契約 | ユーザーが承認済みの設計、またはコードで確認できる現行の振る舞い（1 章） |
| 確認済みの事実 | 公式資料・公開パッケージのソースで確認した事実（2 章） |
| 未確認 | 公式資料から確認できない挙動（3 章）。推測で補わない |
| 候補・推奨・提案値 | 本書の提案。承認されるまで仕様ではない（4〜7 章） |

## 1. 既存設計から継承する契約

### 1.1 承認済みの基本方針・規約

| 項目 | 継承する契約 | 出典 |
| --- | --- | --- |
| 責務 | Providers はサービス固有の API 契約、ページング、取得データの変換と検証。Transport は外部 HTTP 通信、タイムアウト、有限回のリトライ、レート制限。HTTP クライアントは reqwest を使用予定 | [architecture.md の責務分離](architecture.md#責務分離承認済みの設計方針) |
| Domain の独立 | Domain は SQLx・Axum・reqwest から独立させる。外部応答の形式と DTO は Providers、値の意味は Domain、業務上の整合性は Application | [Phase 2 の Domain 型と責務分担](phase-2.md#domain-型と責務分担) |
| 取得と保存 | Refresh は全ページを取得・検証してからリソース単位で原子的に保存する。外部通信中に DB トランザクションを保持しない。失敗時は最後の正常データを保持する | [architecture.md のデータ取得と参照](architecture.md#データ取得と参照承認済みの設計方針) |
| 外部通信の安全性 | タイムアウト、有限回のリトライ、レート制限を設ける。TLS 証明書検証などを無効化して問題を回避しない。外部 API の契約は公式資料で確認し、根拠のない推測やフォールバックを禁止する | [AGENTS.md](../AGENTS.md) |
| 秘密情報 | 秘密情報をログに出さない。外部向けエラーに外部トークンを含めない。全ログレベルで Authorization を出さない | [AGENTS.md](../AGENTS.md)・[Phase 3 の 9 節](phase-3.md#9-秘密情報セキュリティ) |
| 外部トークン | Phase 4 では外部トークンを入力として扱う。接続登録・暗号化保存は Phase 5 | [Phase 3 の 11 節](phase-3.md#11-後続-phase-への引き継ぎ) |
| 外部の日時 | 外部 API の日時にも D9 の小数秒の扱い（10 桁以上を chrono に渡す前に拒否、マイクロ秒未満・閏秒・範囲外を拒否、切り捨てない）を適用する | [Phase 3 の 11 節](phase-3.md#11-後続-phase-への引き継ぎ)・[D9](phase-3.md#入力検証と終了コードd7d9d10) |
| エラー | `thiserror` で層ごとの型付きエラー。`anyhow` は CLI・起動処理などの最上位に限る | [Phase 2 のエラー処理](phase-2.md#エラー処理) |
| 依存関係 | 未承認の依存関係は追加しない | [AGENTS.md](../AGENTS.md) |
| 試験 | 外部 API 通信はモックサーバーで検証する。モックと実環境の結果を区別する。OS 固有の処理は対象 OS で検証する | [AGENTS.md](../AGENTS.md) |

### 1.2 Todoist の取得・保存契約（Phase 2）

| 項目 | 継承する契約 |
| --- | --- |
| エンドポイント | `GET https://api.todoist.com/api/v1/projects`、`GET https://api.todoist.com/api/v1/tasks`。全件取得では絞り込みパラメータを使わない |
| ページング | `results` は必須・非 NULL の配列、`next_cursor` は必須の文字列または明示的な `null`。初回は `cursor` を省略し、以降は直前の `next_cursor` をそのまま渡す。`limit` は 1〜200（既定 50）。終了は `next_cursor: null` で判定し、件数やカーソルの欠損を終了条件にしない |
| 重複 | 重複 ID は保存前に検出する。Storage の一括置換も重複を `StoreError::InvalidInput` で拒否する（`check_unique_ids`） |
| 必須・NULL | OpenAPI の `required` と値型に従う。必須かつ NULL 可の明示的な `null` は SQL NULL。必須属性の一般的な既定値は設けない。欠損は文書化された例外（Inbox、Due の `lang`・Date の `timezone`、Deadline の `lang`）ごとに扱う |
| 失敗 | 型不一致・未承認の形式は取得失敗とし、最後の正常データを保持する |
| 変換表 | Projects 20 カラム・Tasks 31 カラムの対応、Inbox 属性の変換表、Due・Deadline・Duration の状態表 |
| Provider の担当 | JSON からのデコードと変換、Inbox 属性の欠損と値の検証、公式の GET 定義にない日時表現とゾーン名の許容範囲 |

詳細は [Phase 2 の Todoist API v1 の取得範囲](phase-2.md#todoist-api-v1-の取得範囲) 以降の表を正とし、本書では再掲しない。

### 1.3 コードで確認できる現行の振る舞い（基準コミット）

| 対象 | 現行の振る舞い | Phase 4 での利用 |
| --- | --- | --- |
| Domain の Todoist 型 | `TodoistProject::new`、`TodoistTask::new`、`Due::new`、`Deadline::new`、`Duration::new`、`Priority::new`、`TodoistProjectId::new`、`TodoistTaskId::new` が不変条件を検証する（[domain/todoist](../src/domain/todoist/mod.rs)） | Provider は DTO をこれらの生成関数へ渡して Domain 値を得る |
| 日時の検証 | `time::parse_rfc3339_utc` は小数秒 10 桁以上を拒否し、`check_utc` でマイクロ秒未満・閏秒・範囲外を拒否する。Floating（オフセットなし）用の文字列パーサーはない（[time.rs](../src/domain/time.rs)） | `added_at` などの RFC 3339 には既存関数を使える。Floating の `due.date` には同じ規則のパーサーが新たに必要 |
| `DomainError` | メッセージはフィールド名だけで、入力値を含めない | Provider のエラーも同じ方針にする |
| Storage | `replace_todoist_projects`・`replace_todoist_tasks` は検証済み全件の `&[T]` を受け取る。`ResourceState` は `last_error_code`・`last_error_message`（TEXT）を持つ | Provider は全件の `Vec<T>` を返す。失敗の記録は Phase 6 |
| Config | `IE_*` の OS 環境変数と `.env` を読む。`.env` の値は IE 内部の表に読み込み、プロセスの環境変数には設定しない。SQLx の PG 環境変数を検出すると起動を拒否する（[config](../src/config/mod.rs)） | 外部 HTTP の設定項目は現在ない。reqwest が読む Proxy 環境変数は `.env` からは届かない |
| ログ | `tracing` のターゲット `ie`・`integration_engine` だけを出力する。`log` クレートの記録を `tracing` へ転送する設定はない（[cli/mod.rs](../src/cli/mod.rs)） | reqwest・hyper が `log` で出す記録は現行設定では出力されない |
| Security | API キーの秘密型（固定の `Debug`、`Display`・`Clone` なし、破棄時の消去）の実装例がある（[security](../src/security/mod.rs)） | 外部トークン型に同じ方針を適用できる |
| 依存関係 | `serde`（derive）は通常依存。`serde_json` は dev-dependency のみ。reqwest、TLS 関連は未導入。`hyper 1.13.0`、`hyper-util 0.1.21`、`http 1.6.0`、`tower 0.5.3`、`url 2.5.9`、`tokio 1.54.1` は Axum・SQLx 経由で Cargo.lock にある | DTO のデコードには `serde_json` の通常依存化が必要 |
| 試験基盤 | `src` 内の単体試験、`tests/cli.rs`、`postgres-tests` feature の実 PostgreSQL 結合試験。`tests/postgres/proxy.rs` は PostgreSQL プロトコルを解釈する TCP プロキシ。`src/api/tests.rs` などに `tokio::net::TcpListener` をループバックで使う試験がある。dev-dependency は `serde_json`、`socket2`、`tempfile`、`tokio`（`test-util`） | 4.10 節と 7 章 |
| CI | Ubuntu・macOS・Windows で fmt、Clippy、`cargo test`。Ubuntu で実 PostgreSQL の結合試験（[ci.yml](../.github/workflows/ci.yml)） | DB 不要の HTTP 試験は 3 OS の通常試験で実行できる |

### 1.4 まだ決まっていない項目

Phase 4 の詳細設計で決める項目は次のとおり。選択肢と推奨は 4〜6 章に示す。

- Transport の公開インターフェース、Provider の具体型、モジュール配置
- reqwest のバージョン・feature、TLS バックエンド、HTTP/2 の有無
- タイムアウト・リトライ・レート制限・レスポンスサイズの方針と値
- リダイレクト、Proxy、User-Agent の扱い
- 外部トークンの型と受け渡し
- DTO の方式、欠損と NULL の区別、未知フィールド、カーソルの検証、ページ間の重複・カーソル循環の扱い
- Fixed の Due のオフセット、タイムゾーン名の検証範囲
- エラー型の分割と、Phase 6 が保存するエラーコードの語彙
- 試験用の依存関係と、試験でのベース URL・平文 HTTP の扱い

## 2. 公式資料から確認できた事実

### 2.1 reqwest

crates.io の最新安定版は **0.13.5**（2026-09-08 公開）で、MSRV は 1.85、edition 2021。IE の Rust 1.100.1・edition 2024 から利用できる。以下は crates.io の公開パッケージ（0.13.5）のソースとドキュメントコメント、および GitHub の CHANGELOG で確認した。

#### バージョンと既存依存との互換性

| 依存 | reqwest 0.13.5 の要求 | IE の Cargo.lock | 互換性 |
| --- | --- | --- | --- |
| hyper | `1.1` 以上（`http1`、`client`） | 1.13.0 | 満たす |
| hyper-util | `0.1.12` 以上（`client-legacy`、`client-proxy`、`tokio` など） | 0.1.21 | 満たす |
| http | `1` | 1.6.0 | 満たす |
| tower | `0.5.2` 以上（`retry`、`timeout`、`util`） | 0.5.3 | 満たす |
| url | `2` | 2.5.9 | 満たす |
| tokio | `1.0`（`net`、`time`） | 1.54.1 | 満たす |

新たに入る主なクレートは、TLS（`rustls 0.23`、`tokio-rustls 0.26`、`hyper-rustls 0.27`、`rustls-platform-verifier 0.6〜0.7`、`aws-lc-rs`・`aws-lc-sys`）、`tower-http 0.6.8`（`follow-redirect`）、feature に応じて `h2`（`http2`）、`encoding_rs`・`mime`（`charset`）、OS の Proxy 設定の読み取り（`system-proxy`）である。

0.13.0（2025-12-30）の破壊的変更は次のとおり。既定の TLS バックエンドが native-tls から rustls に変わった。rustls の暗号プロバイダーの既定が ring から aws-lc に変わった。証明書の検証は既定で rustls-platform-verifier を使う。`query`・`form` は既定で無効の feature になった。0.13.3 でリゾルバーのログが URL 全体でなくホストだけを出すよう修正され、0.13.4 でスキームが変わるリダイレクトでも機密ヘッダーを除去するよう修正された。0.13.5 で `Error::is_dns()` と `ClientBuilder::http1_max_headers`（既定 100）が追加された。

#### feature

既定の feature は `default-tls`（= `rustls`）、`charset`、`http2`、`system-proxy`。`json`、`query`、`form`、`gzip` などの展開、`stream`、`blocking`、`cookies` は既定で無効。`default-tls` は既定で有効なため、特定のバックエンドだけを使うには `default-features = false` を指定する必要がある（tls モジュールの文書）。

#### 項目別の提供機能と IE 側で必要な実装

| 項目 | reqwest 0.13.5 が提供すること（既定値） | IE 側で実装・決定が必要なこと |
| --- | --- | --- |
| Client の共有・接続プール | `Client` は内部に接続プールを持ち、内部で `Arc` を使うため、1 つ作って `clone` で共有するよう文書が推奨する。アイドル接続の保持は既定 90 秒（`pool_idle_timeout`）、ホストごとのアイドル接続数は既定で無制限（`pool_max_idle_per_host`） | プロセスで 1 つの Client を作り共有する。生成の失敗は型付きエラーにする（`Client::new()` は失敗時に panic するため使わない） |
| TLS バックエンド | 既定は rustls + aws-lc-rs + rustls-platform-verifier。`tls_version_min`、`tls_certs_only`、`add_root_certificate` がある。`tls_danger_accept_invalid_certs`・`tls_danger_accept_invalid_hostnames` もあるが、IE の規約で使用禁止 | バックエンドの選択（D1）。危険な TLS 設定を使わない |
| 接続タイムアウト | `connect_timeout`。既定なし。tokio のタイマーが必要 | 値の決定（D4） |
| リクエスト全体のタイムアウト | `ClientBuilder::timeout`（全体の期限）、`RequestBuilder::timeout`（要求単位で上書き）。接続開始からレスポンスボディの読み終わりまでに適用する。既定なし | 試行ごとの期限と、ページング全体の期限から残り時間を渡す仕組み（4.8 節） |
| ボディ読み取りの期限 | 全体の期限はボディの読み取りにも適用される。`read_timeout` は読み取り 1 回ごとの期限で、読めるたびにリセットされる。既定なし | 停滞検出に `read_timeout` を使うかの決定（D4） |
| キャンセル | 送信は Future で、破棄すると処理は進まなくなる（Rust の Future の性質）。破棄時の接続の扱いを保証する記述は文書に見当たらない | 破棄しても IE 側に後始末が残らない設計（レート制限の許可などは RAII で解放）。挙動は試験で確認する（3 章） |
| リダイレクト | 既定で最大 10 回追従する。`Policy::none()`、`Policy::limited(n)`、`Policy::custom` がある。ホスト・ポート・スキームの異なる転送先へは `Authorization`、`Cookie`、`Proxy-Authorization`、`WWW-Authenticate` を除去する。`Referer` の自動付与は既定で有効 | 方針の決定（D3） |
| Proxy と環境変数 | 既定でシステムの Proxy を使う。環境変数 `HTTP_PROXY`、`HTTPS_PROXY`、`ALL_PROXY`、`NO_PROXY`（小文字も可）は feature によらず読む（hyper-util の `Matcher::from_system` は `from_env` を含む）。macOS・Windows の OS 設定は `system-proxy` feature のときだけ読む。`proxy()` を追加するとシステムの Proxy は無効、`no_proxy()` は全 Proxy を消しシステムの Proxy も無効にする | 方針の決定（D2）。試験は環境に左右されないよう Proxy を無効にする |
| レスポンスサイズの制限 | ボディサイズの上限機能はない。`content_length()` は既知の場合だけ返す。`bytes()`・`json()` は全体を読む。`chunk()` で逐次読み取りできる。HTTP/1 の応答ヘッダー数は既定 100 まで | `Content-Length` の事前確認と、`chunk()` による累積バイト数の上限確認（D7） |
| 展開 | `gzip`・`brotli`・`zstd`・`deflate` は feature を有効にしない限り行わない。0.12.26 以降、`Accept-Encoding` は reqwest で設定した値だけを送る | 展開の feature を有効にしない（展開による過大化を避ける） |
| リトライ | `retry` モジュールがある。既定ではプロトコル上安全に再送できる失敗（HTTP/2 の GOAWAY `NO_ERROR`、`REFUSED_STREAM` など）だけを再送する。ポリシーは既定で 20% の再送予算と、1 要求あたり 2 回までの再送を持つ。**待機（バックオフ）と `Retry-After` の扱いはない**（ソースに TODO として記載）。下位の hyper-util は、再利用したアイドル接続が書き込み前に使えないと判明した要求を再送する（`retry_canceled_requests`、既定 true） | 待機・`Retry-After`・期限内での再試行は IE が実装する（4.4 節） |
| レート制限 | 機能なし | IE が実装する（4.5 節） |
| HTTP エラーの表現 | 2xx 以外のステータスは `error_for_status()` を呼ばない限りエラーにならない。`reqwest::Error` は `is_builder`、`is_redirect`、`is_status`、`is_timeout`、`is_request`、`is_connect`、`is_dns`、`is_body`、`is_decode`、`is_upgrade` で分類できる。`Display`・`Debug` は URL（クエリを含む）を出力する。`without_url()` で URL を外せる | IE のエラー型へ分類して変換し、reqwest のメッセージをそのまま公開・記録しない |
| 秘密情報の保護 | `bearer_auth` は `Authorization` を機密ヘッダー（`HeaderValue::set_sensitive`）として設定する。機密ヘッダーは `Debug` でマスクされる。`bearer_auth` は内部で `format!` による一時文字列を作る。`connection_verbose` は `log` の TRACE で読み書きを記録する | トークンを機密ヘッダーとして設定し、`connection_verbose` を使わない。HTTP スタック内のコピーは消去できない（Phase 3 と同じ制約） |
| HTTPS の強制 | `https_only(true)` で `https` 以外の URL を送信前に拒否する。既定 false | 本番の Client は `https_only(true)`。試験での平文 HTTP の扱い（D20） |

#### macOS・Windows・Linux の互換性

| 項目 | 確認した事実 |
| --- | --- |
| 証明書検証 | rustls-platform-verifier は Windows で OS の証明書ストアと Windows API による検証（失効確認あり）、macOS で Security.framework（失効確認あり）、Linux で OS の CA バンドルを rustls-native-certs と openssl-probe で探し webpki で検証（失効確認なし）。Linux では起動時に一度だけ読み込む |
| ビルド | aws-lc-rs は C/C++ コンパイラが必要。非 FIPS ビルドでは CMake・bindgen・Go は不要。Windows x86-64 では NASM が必要だが、NASM がない場合は事前生成のオブジェクトを使える。rustls の `aws_lc_rs` feature は aws-lc-rs の `prebuilt-nasm` を有効にする |
| Proxy | macOS・Windows の OS の Proxy 設定は `system-proxy` feature のときだけ読む。環境変数は全 OS で読む |
| Docker（Linux） | コンテナに OS の CA バンドルがなければ証明書を検証できない。配備は Phase 8 の範囲 |

### 2.2 Todoist API v1

`https://developer.todoist.com/openapi.json`（OpenAPI 3.1.0、サーバー `https://api.todoist.com/`、`Last-Modified: Thu, 10 Dec 2026 23:09:12 GMT`、1,567,691 バイト）と、そこに含まれる各ガイド（タグの説明文）を 2026-12-11 に参照した。

#### Projects・Tasks の取得（Phase 2 との照合）

| 項目 | 確認した事実 | Phase 2 との差分 |
| --- | --- | --- |
| `GET /api/v1/projects` | 任意の `folder_id`・`workspace_id`（正の整数）、`cursor`、`limit`。200 の本文は `PaginatedList_AnyProjectSyncViewResponse_` | なし |
| `GET /api/v1/tasks` | 任意の `project_id`・`section_id`・`parent_id`・`label`・`ids`、`cursor`、`limit`。200 の本文は `PaginatedList_ItemSyncView_` | なし |
| 宣言された応答 | 両一覧とも 200、400、401、403、404 だけを宣言する。他の一部のエンドポイントは 429（Rate limit exceeded）や 503（Rate limiter temporarily unavailable）を宣言している | Phase 2 は未記載。両一覧に 429・5xx の宣言はない |
| `limit` | 整数、0 より大きく 200 以下、既定 50。200 を超えると 400 の検証エラー | なし |
| `cursor`（要求パラメータ） | 文字列、最小長 1、パターン `^[0-9a-zA-Z_-]+\.[0-9a-zA-Z_-]+$`。前回と同じパラメータで使う不透明な文字列 | **追加情報**。応答の `next_cursor` は `string | null` で、パターンの指定はない |
| ページ応答 | `results`（配列）と `next_cursor`（`string | null`）がともに必須 | なし |
| 各要素の必須属性 | `ItemSyncView`、`PersonalProjectSyncView`、`WorkspaceProjectSyncView` の必須・NULL 可は Phase 2 の表と一致する。日時の属性は `string | null` で、`format` の指定はない | なし（2026-12-11 に再確認） |
| 未知フィールド | 3 つの要素スキーマに `additionalProperties` の指定はない。将来の属性追加を禁じる記述もない | Phase 2 は未記載 |

#### ページング

- カーソル方式。`next_cursor` が `null` で終了。初回は `cursor` を省略する。
- カーソルは利用者とパラメータに依存し、同じ利用者・同じパラメータでだけ使える。デコード・加工せず、そのまま渡す。長期保存しない（直後のページング専用）。
- ページング中のデータ変更（本人や共同作業者による追加・削除）で、要素が重複したり飛ばされたりし得る。整合性が重要なら重複除去を実装するよう推奨している。
- 不正・改ざんされたカーソルは 400、`error_tag: INVALID_ARGUMENT_VALUE`、`error_code: 20`、`error_extra.argument: "cursor"`。

#### 認証

- `Authorization: Bearer <token>`。個人用 API トークンと OAuth のアクセストークン。読み取り専用のスコープ `data:read` がある。
- 新しく作成したアプリケーションは既定でリフレッシュトークンが有効で、アクセストークンの `expires_in` は例で 3600 秒。旧来のアプリケーションは 10 年の互換値と、リフレッシュトークンなし。
- 無効・期限切れのトークンでは 401、`error_tag: UNAUTHORIZED`、`error_code: 477`、RFC 6750 の `WWW-Authenticate: Bearer error="invalid_token"` を返す。`Retry-After` ヘッダーと `error_extra.retry_after` を含む場合があるが、同じトークンのまま待って再試行してはならず、トークンを更新するか再認可する。

#### エラー応答とステータス

- エラー本文は JSON で、`error`（説明）、`error_code`（数値）、`error_tag`（機械可読な識別子）、`http_code`、`error_extra`（種類により異なる）を持つ。旧 REST v2 の `text/plain` のエラーは v1 で JSON に統一された。
- `error_extra` の共通項目に `retry_after`（待機秒数の整数）と `event_id`（問い合わせ用 ID）などがある。`retry_after` は 429 に限らず他のエラーでも返り得る。
- 一般的なステータスの表は 200、400、401、403、404、429（一定時間内の要求が多すぎる）、500、503。5xx は内部の、一時的な可能性があるエラーと説明される。
- API は要求 ID・相関ヘッダーに対応せず、`X-Request-Id` は無視される。

#### 制限

| 項目 | 確認した事実 |
| --- | --- |
| レート制限 | 文書化されているのは Sync だけで、利用者ごとに 15 分あたり部分同期 1,000 回、完全同期 100 回 |
| 処理のタイムアウト | 通常の要求 15 秒、アップロード 5 分 |
| ヘッダー | 要求ヘッダーの合計は 65 KiB まで |
| 要求本文 | POST の本文は 1 MiB まで |
| 文字列の長さ | タスク作成（`POST /api/v1/tasks`）の本文スキーマは `content` の最小長 1 だけを定め、`content`・`description`・`labels` の上限を定めない。テンプレート用の `ContentItem`（`TemplateContent` から参照）には `content` 2,048 文字、`description` 16,383 文字、`labels` 100 個の上限がある。GET 応答の要素の長さ・ページのバイト数の上限は定義されていない |

#### 日時・Due・Deadline

Phase 2 で記録した内容から変化はない。Date は `YYYY-MM-DD`、Floating は `YYYY-MM-DDTHH:MM:SS` 形式（例は小数 6 桁、末尾 `Z` なし）、Fixed は `YYYY-MM-DDTHH:MM:SSZ` 形式（例は小数 6 桁）で UTC、`timezone` はゾーン名。Date・Floating の `timezone` は常に `null`。Deadline の `lang` は出力だけに含まれ、将来の互換性のためで現在は使われない。なお Floating の例の日付 `2016-12-0T12:00:00.000000` は日が 1 桁で、例として誤っている。

#### その他

- ID はサーバーが割り当てる不透明な文字列で、リソースにより base32 または数字。`tmp-` で始まる ID はクライアント側の一時 ID で、サーバー側の ID として有効でない。
- 同時編集は後勝ちで、条件付き書き込みはない。

### 2.3 公式 TypeScript SDK

`todoist/todoist-sdk-typescript` の `main`（`49fb38029e6eaabd349a30d92fe42040413ab46a`、2026-12-09、v24.3.0）を参照した。

- Phase 2 が参照した `9f1a21be2d0346bec777686271dff23cc8ed6167` との比較で、`src/types/projects`、`src/types/tasks`、`src/transport` に変更はない（9 コミット先行、13 ファイル変更）。Phase 2 の SDK に関する記述はそのまま有効である。
- 試行ごとのタイムアウトは 30 秒。リトライは 3 回までで、条件はネットワークエラーとタイムアウトだけ（`isNetworkError`）。待機は 1 回目 0 ms、以降 500 ms。HTTP の 429・5xx は再試行しない。`Retry-After` は扱わない。
- 401 と 403 を認証エラー（`isAuthenticationError`）として扱う。

SDK の挙動は参考であり、IE の契約の根拠にはしない。

## 3. 未確認事項

公開資料から確認できず、実アカウントを使わない本調査では確定できない事項は次のとおり。推測で補わず、設計では「起こり得るもの」として安全側に扱う候補を 4 章に示す。

| 区分 | 未確認事項 | 設計・検証への影響 |
| --- | --- | --- |
| レート制限 | REST の `GET /projects`・`GET /tasks` の上限値、Sync の上限との共有の有無 | 能動的な制限の値に公式の根拠がない（D6） |
| 429 | `Retry-After` ヘッダーの有無と形式（秒数か HTTP 日付か）、`error_extra.retry_after` の有無 | 待機時間の決め方（D5） |
| 5xx | 本文が JSON か、CDN などの HTML か。`Retry-After` の有無 | 5xx の本文を解析しない設計が安全 |
| リダイレクト | 両一覧が 3xx を返す条件 | 3xx を想定外の応答として扱うか（D3） |
| ページ | 1 ページの最大バイト数、タスクの `content`・`description` とラベル名の長さの上限、全件数の上限、ページ間の並び順 | サイズ上限・最大ページ数に公式の根拠がない（D7） |
| カーソル | `next_cursor` が空文字や要求パラメータのパターン外になり得るか、同じカーソルが繰り返されるか | カーソルの検証・循環検出（D9） |
| 重複・欠落 | ページ間で重複・欠落が起こる頻度。欠落を検出する手段（総件数など）はない | 重複の扱い（D8）と残存リスク |
| トークン | 失効・権限不足のトークンで 401 と 403 のどちらになるか | 401・403 の分類 |
| Phase 2 から継続 | 個人用 `inbox_project` の欠損条件、数値の `workspace_id`・`folder_id`、Due の `is_recurring`・`string`・`lang` の欠損・NULL、Floating の `timezone` の省略、Fixed の `timezone` の欠損・NULL、`Z` 以外のオフセット、`datetime` キー、Deadline の `lang` の省略・NULL、順序整数・Duration の量の上限 | Phase 2 の受理契約を維持し、本書の D11 で範囲を決める |
| reqwest | Future を破棄したときに接続をプールへ戻さず閉じることの保証。HTTP/1 の応答ヘッダーのバイト数上限 | 試験で挙動を確認する |
| HTTP/2 | `api.todoist.com` が HTTP/2 を提供するか | HTTP/1 に限定する場合は影響しない（D16） |

## 4. 設計候補の比較

### 4.1 責務と依存関係

承認済みの責務分離に沿った候補は次のとおり。矢印は依存の向き。

```text
Application（Phase 6 以降） ──> Providers::todoist ──> Transport ──> reqwest
        │                         │        │               │
        │                         │        └──> Security（外部トークン型）
        │                         └──> Domain（Todoist 型・時刻の検証）
        └──> Storage（Phase 6 で保存。Provider からは呼ばない）
```

| 責務 | Phase 4 の担当範囲（案） | 持たないもの |
| --- | --- | --- |
| Transport | reqwest の Client の生成と共有、URL・ヘッダーの組み立ての補助、試行ごとのタイムアウト、全体の期限の適用、リトライと待機、レート制限、レスポンスサイズの上限、リダイレクト・Proxy・TLS の方針、reqwest のエラーの分類 | Todoist の URL・JSON・`error_tag` の意味 |
| Providers::todoist | エンドポイントとパラメータ、ページングの制御（終了判定、循環・最大ページ数）、ステータスの意味付け、エラー本文の限定的な解析、DTO へのデコード、Domain への変換、ページ間の重複検出 | HTTP の再送・待機、DB、OAuth |
| Todoist DTO | 生 JSON の形（型、必須、NULL 可、欠損）を表す非公開の型 | 値の意味（優先度の範囲、日時の精度など） |
| Domain | 値の意味と不変条件。Floating の日時パーサーの追加候補 | serde、reqwest |
| Security | 外部トークンの秘密型（マスクした `Debug`、`Display`・`Clone` なし、破棄時の消去） | トークンの保存・更新（Phase 5） |
| Config | 外部 HTTP の値は内部定数を基本とする（4.10 節） | — |
| Application（将来） | 認可、取得開始の記録、トークンの取得、期限の決定、Provider の呼び出し、置換、失敗の記録 | Phase 4 では実装しない |

### 4.2 Transport のインターフェース

| 案 | 内容 | 利点 | 欠点 |
| --- | --- | --- | --- |
| T1：具体型の薄いラッパー | `HttpClient` 構造体が reqwest の Client と制限値・レート制限の状態を持ち、`get(要求) -> Result<応答, TransportError>` を提供する。応答は最終ステータス、`Retry-After`、上限内の本文 | 承認済みの責務（タイムアウト・リトライ・レート制限）を 1 か所に集められる。trait なし。試験はループバックのモックサーバーで実通信と同じ経路を通る | モックサーバーの用意が必要 |
| T2：Provider が reqwest を直接使う | Transport の型を作らない | 最小のコード量 | タイムアウト・上限・秘密情報の扱いが Provider ごとに分散する。承認済みの責務分離と合わない |
| T3：trait による抽象化 | `trait HttpTransport` を定義し、試験ではメモリ内の偽実装を注入する | HTTP なしで Provider を試験できる | 実装が 1 つのうちは YAGNI。偽実装はタイムアウト・切断・サイズ上限など Transport の挙動を試験できない |
| T4：tower の Service・Layer で構成 | reqwest の `connector_layer` や tower の retry・timeout を組み合わせる | 汎用的 | 構成が複雑で、期限・`Retry-After`・秘密情報の扱いを追いにくい |

推奨は **T1**。Transport は 2xx 以外の最終応答も `Ok` で返し、ステータスの意味付けは Provider が行う。再試行の対象（4.4 節）の待機と再送だけは Transport が行う。

公開インターフェースの形の例（案。名前と引数は未決定）:

```rust
pub struct HttpClient { /* reqwest::Client、制限値、レート制限の状態 */ }

pub struct GetRequest<'a> {
    pub url: Url,
    pub token: &'a ExternalAccessToken,
    pub rate_key: RateKey,
    pub deadline: tokio::time::Instant,
}

pub struct HttpResponse {
    pub status: StatusCode,
    pub retry_after: Option<Duration>,
    pub body: Bytes, // 上限内であることを確認済み
}

impl HttpClient {
    pub async fn get(&self, request: GetRequest<'_>) -> Result<HttpResponse, TransportError>;
}
```

### 4.3 Provider の具体型と trait の必要性

| 案 | 内容 | 利点 | 欠点 |
| --- | --- | --- | --- |
| P1：具体型 | `TodoistClient` が `fetch_projects`・`fetch_tasks` を持つ | 単純。Todoist 固有の型をそのまま返せる | 2 つ目の Provider の追加時に呼び出し側の分岐が増える |
| P2：共通 trait | `trait Provider` で取得処理を抽象化する | 見かけ上の拡張性 | リソースの種類と Domain 型がサービスごとに異なり、共通化できる部分が薄い。実装 1 つでは YAGNI |
| P3：列挙型による分岐 | `enum ProviderClient { Todoist(TodoistClient) }` | trait なしで複数サービスを扱える | 現時点では要素が 1 つで不要 |

推奨は **P1**。Notion・GitHub の追加時に、Application の呼び出し方に応じて P3 を検討する。`Provider` 列挙型（Domain）は既にあり、分岐の基準に使える。

### 4.4 リトライの責任範囲

承認済みの方針では、有限回のリトライは Transport の責務である。

| 案 | 内容 | 利点 | 欠点 |
| --- | --- | --- | --- |
| R1：Transport が汎用の HTTP 規則で再試行 | 接続の失敗、試行のタイムアウト、送信後の切断、429・5xx の一部を、`Retry-After` ヘッダーと指数的な待機で、全体の期限内に有限回再試行する。ページ単位で再試行し、ページングは最初からやり直さない | 責務が承認済みの方針と一致する。Provider は再試行を意識しない | Todoist 固有の本文 `error_extra.retry_after` を使えない |
| R2：R1 に Provider の待機ヒントを加える | Provider が「応答から待機時間を読む関数」を Transport に渡す | 本文の `retry_after` を使える | インターフェースが複雑になる。429 の本文の形式は未確認 |
| R3：Provider が再試行 | Todoist の意味を知る層で判断する | 本文を使える | 承認済みの責務分離と異なる。サービスごとに重複する |
| R4：Application が取得全体を再実行 | Refresh 単位で再実行 | 単純 | ページングを最初からやり直すため要求数とページ間の変動が増える。Phase 6 の範囲 |
| R5：reqwest の `retry` モジュール | `retry::for_host` と分類関数 | 依存の機能を使える | 待機と `Retry-After` がなく、期限との連携もない |

推奨は **R1**。reqwest の既定の再送（プロトコル上安全な再送）はそのまま残し、IE の再試行と二重に数えない。401 は Todoist の文書どおり再試行しない。R2 は 429 の実応答の形式が確認できた段階で再検討する。再試行の条件・回数・待機は D5 で決める。

### 4.5 レート制限の管理単位

REST の上限値は未確認で、文書化された数値は Sync の利用者ごとの上限だけである。

| 案 | 内容 | 利点 | 欠点 |
| --- | --- | --- | --- |
| L1：能動的な制限なし | 429 と `Retry-After` に従うだけ | 根拠のない数値を置かない | AGENTS.md の「レート制限を設ける」を満たすか疑問。429 を受けるまで送り続ける |
| L2：接続ごと | 接続 ID をキーとしてプロセス内で制限する（トークンバケットなど）。429 を受けたらそのキーの送信を `Retry-After` まで止める | Todoist の上限は利用者単位で、接続はおおむね利用者に対応する | 同じ Todoist 利用者を 2 つの接続で登録すると上限を共有できない（外部アカウント ID は Phase 5） |
| L3：Provider（ホスト）ごと | `api.todoist.com` 全体で制限する | IE 全体の送信量を抑えられる | 利用者間で不要に待たせる |
| L4：L2 と全体の同時実行数の上限を併用 | 接続ごとの制限に加え、Transport 全体の同時要求数をセマフォで抑える | 利用者単位の上限と IE の資源の両方を守る | 値を 2 種類決める必要がある |

推奨は **L4**。キーは接続 ID を基本とし、Phase 5 で外部アカウント ID が得られたら再検討する。状態はメモリだけで持ち、単一インスタンスを前提とする（初期 MVP の範囲）。実装は tokio のタイマーと標準の同期型で足り、新しい依存は不要。値は D6 で決める。

### 4.6 トークンの受け渡し

| 案 | 内容 | 利点 | 欠点 |
| --- | --- | --- | --- |
| K1：呼び出しごとに参照で渡す | `fetch_*(&ExternalAccessToken, ...)`。Transport が機密ヘッダーとして設定する | トークンの保持期間が最短。Phase 5 のトークン更新と独立 | 呼び出しのたびに引数が必要 |
| K2：Provider が保持する | 接続ごとに `TodoistClient` を作る | 引数が減る | 秘密の保持期間が延びる。更新のたびに作り直す |
| K3：トークンの取得関数・trait | Provider が必要なときに取得する（401 で更新して再試行など） | トークン更新を Provider 内で完結できる | Phase 5 の設計を先取りする。YAGNI |

推奨は **K1**。トークン型は Security に置き、Phase 3 の秘密型と同じ方針（マスクした `Debug`、`Display`・`Serialize`・`Clone` なし、破棄時の消去）にする。Todoist のトークン形式は公式に定義されていないため、空でないこと、HTTP ヘッダー値として送れる可視 ASCII であることだけを検証する。`Bearer ` を付けたヘッダー値の一時バッファは消去できる型で作るが、`HeaderValue` と HTTP スタック内のコピーは消去できない（Phase 3 と同じ制約として記録する）。

### 4.7 HTTP 応答から Domain 型への変換

| 案 | 内容 | 利点 | 欠点 |
| --- | --- | --- | --- |
| C1：serde の DTO と変換関数の 2 段階 | 非公開の DTO を `#[derive(Deserialize)]` で定義し、形（型・必須・NULL 可・欠損）を検証する。`TryFrom` 相当の変換で Domain の生成関数を呼び、意味を検証する | 宣言的で、Phase 2 の表と 1 対 1 に対応させやすい。型不一致は serde が検出する | 欠損と `null` の区別に小さな補助型が必要 |
| C2：`serde_json::Value` を手で走査 | 値の木を手書きで検査する | エラー位置を細かく制御できる | 冗長で誤りやすい |
| C3：Domain に直接デシリアライズ | Domain 型に `Deserialize` を実装する | 型が 1 つで済む | Domain が外部形式に依存し、承認済みの方針に反する |

推奨は **C1**。確認した serde・serde_json の挙動と、それに基づく設計上の注意は次のとおり。

- serde の derive は `Option<T>` のフィールドについて、欠損と `null` をともに `None` にする。Phase 2 の「必須かつ NULL 可」（存在必須）と、Inbox・Due の `lang` など欠損を許す属性を区別するため、欠損・`null`・値の 3 状態を表す補助型（例: `Field<T>`）と専用のデシリアライズ関数が必要になる。
- serde_json のエラーの表示には入力値の断片が含まれ得る（タスク本文などの利用者データ）。Provider はエラーの種類とフィールド名（DTO の位置）だけを固定のメッセージで返し、serde_json のメッセージを公開・記録しない。
- serde_json は既定で入れ子の深さを 128 に制限する。過大な入れ子は本文サイズの上限と合わせて拒否される。
- 構造体へのデシリアライズでは、同じキーの重複は `duplicate field` のエラーになる。未知のキーは `deny_unknown_fields` を付けなければ無視される（D10）。
- `child_order` などを `i32` として受け取れば、32 bit の範囲外は型エラーになる。`priority` は整数で受け取り `Priority::new` で 1〜4 を検証する。`labels` を `Vec<String>` として受け取れば、`null` の要素は型エラーになる。
- 日時は文字列で受け取り、RFC 3339 には既存の `time::parse_rfc3339_utc` を使う。Floating 用のパーサーは D9 と同じ規則で新設する（Domain の `time` に置く案と、Provider に置く案がある）。

### 4.8 ページング全体の期限

| 案 | 内容 | 利点 | 欠点 |
| --- | --- | --- | --- |
| G1：試行ごとのタイムアウトだけ | 各ページに期限、全体は無制限 | 単純 | ページ数に比例して時間が延び、全体の上限がない |
| G2：全体の期限を引数で渡す | 呼び出し側が `deadline` を渡し、各試行の期限は「試行の上限」と「残り時間」の短い方。再試行の待機も残り時間を超えない | 期限切れの原因を区別して報告できる。Phase 6 が値を決められる | 引数が 1 つ増える |
| G3：呼び出し側が `tokio::time::timeout` で包む | Future の破棄で中断する | Provider の実装が単純 | 期限切れが外側の汎用エラーになり、どの段階で止まったかを報告できない |

推奨は **G2**。あわせて、最大ページ数（または最大件数）の上限、カーソルの循環検出（既出のカーソルを記録）を Provider に設ける。Provider は DB を扱わないため、呼び出し側による Future の破棄（キャンセル）でも後始末は不要にできる。レート制限の許可などは破棄で解放されるようにする。

### 4.9 エラー型の分離

| 案 | 内容 | 利点 | 欠点 |
| --- | --- | --- | --- |
| E1：層ごとのエラー型 | `TransportError`（接続、DNS、TLS、試行のタイムアウト、全体の期限切れ、切断、リダイレクト、本文の上限超過、Proxy・ビルド）と `TodoistError`（`Transport(TransportError)`、認証失敗、権限なし、404、429 の上限到達、5xx、想定外のステータス、本文の形式不正、ページング不正、カーソル循環、最大ページ数超過、重複 ID、Domain の検証失敗）に分ける | 責務と一致する。Phase 6 が Provider のエラーから保存用の安定したコードを得られる | 型が 2 つ増える |
| E2：外部通信共通の 1 つのエラー型 | Transport と Providers で共有 | 型が少ない | サービス固有の分類が Transport に漏れる |
| E3：`anyhow` | 文字列で扱う | 実装が速い | 承認済みの方針（`anyhow` は最上位だけ）に反する |

推奨は **E1**。メッセージは固定文とし、URL（クエリのカーソルを含む）、トークン、本文、serde_json のメッセージを含めない。Phase 6 が `resource_states.last_error_code` に保存する安定したコードの語彙（例: `todoist.unauthorized`、`transport.timeout`）を Phase 4 で定めるかは D15 で決める。

### 4.10 Config と試験での差し替え

| 項目 | 候補 | 推奨 |
| --- | --- | --- |
| タイムアウト・リトライ・上限の値 | 内部定数（Phase 2 の Migration の時間制限と同じ扱い）／`IE_*` の環境変数 | 内部定数。運用の要件が出た段階で設定項目化を検討する |
| ベース URL | 定数 `https://api.todoist.com`／設定項目 | 本番は定数 |
| 試験でのベース URL・制限値 | `#[cfg(test)]` の生成関数と `src` 内の単体試験／試験用 feature（`postgres-tests` と同様）と `tests/` の結合試験 | `#[cfg(test)]` の生成関数。本番のビルドに試験用の入口を含めない |
| 試験での平文 HTTP | 試験用の Client だけ `https_only(false)` でループバックの平文 HTTP を許可／自己署名証明書の TLS モックサーバー | 平文 HTTP を基本とし、TLS の拒否の試験は D13 で決める |

## 5. 推奨構成と根拠

### 5.1 構成

| 項目 | 推奨 | 根拠 |
| --- | --- | --- |
| モジュール | `src/transport/`（`HttpClient`、`TransportError`、再試行、レート制限）、`src/providers/todoist/`（`TodoistClient`、DTO、変換、`TodoistError`）、`src/security/` に外部トークン型。Domain は Floating の日時パーサーの追加のみを候補とする | 承認済みの責務分離と既存の配置規則 |
| reqwest | `0.13.5`、`default-features = false`、`features = ["rustls"]` | 最新安定版。既存の hyper・tower と互換。`json`・`query` は不要（本文は上限付きで自前に読み、URL は既存の `url` で組み立てる）。`charset` は不要（JSON は UTF-8 として扱う）。`http2`・`system-proxy` は D2・D16 の決定に従う |
| serde_json | dev-dependency から通常の依存に移す | DTO のデコードに必要。Cargo.lock には既にある |
| Client の設定 | `https_only(true)`、`redirect(Policy::none())`、`connect_timeout`、Proxy の方針（D2）、展開の feature なし、`connection_verbose` なし | 2.1 節の事実と 1.1 節の安全規約 |
| 1 回の取得 | `limit=200` で `next_cursor` が `null` になるまで順に取得。全ページの検証後に `Vec<T>` を返す | 要求数を最小にする。Phase 2 の契約 |
| 本文の読み取り | `Content-Length` が上限超過なら読まずに失敗。`chunk()` で累積を数え、上限を超えたら中断 | reqwest に上限機能がない |
| 再試行 | R1。ページ単位、全体の期限内、有限回、`Retry-After`（ヘッダー）を尊重 | reqwest の `retry` に待機と `Retry-After` がない |
| レート制限 | L4。接続ごとの制限と全体の同時実行数の上限、429 後の待機 | Todoist の文書化された上限は利用者単位 |
| 期限 | G2。呼び出し側が全体の期限を渡す | 期限切れの段階を報告できる。値は Phase 6 が決められる |
| 変換 | C1。DTO で形、Domain の生成関数で意味を検証する | Phase 2 の責務分担 |
| エラー | E1。固定のメッセージと安定した分類 | 秘密情報・利用者データを漏らさない |
| 試験の依存 | 新規の dev-dependency なしを基本とする（7 章） | Axum・tokio・socket2 でモックサーバーと障害注入を作れる |

### 5.2 処理の流れ（案）

1. 呼び出し側（Phase 6）が接続 ID、外部トークン、全体の期限を渡して `fetch_projects`・`fetch_tasks` を呼ぶ。
2. Provider が URL（`limit=200`、2 ページ目以降は `cursor`）を組み立て、Transport の `get` を呼ぶ。
3. Transport がレート制限の許可を得て、試行の期限（試行の上限と残り時間の短い方）で送信し、本文を上限内で読む。再試行の対象なら待機して再送する。
4. Provider がステータスを分類する。2xx 以外は Todoist のエラー本文から `error_tag` だけを限定的に読み、エラーに変換する。
5. Provider がページを DTO にデコードし、要素を Domain 型に変換する。重複 ID とカーソルの循環を確認し、`next_cursor` が `null` になるまで繰り返す。
6. 全ページの検証後に `Vec<TodoistProject>`・`Vec<TodoistTask>` を返す。保存と失敗の記録は呼び出し側（Phase 6）が行う。

### 5.3 提案値（要承認）

公式資料に根拠のある値はわずかで、多くは IE の防御的な上限である。根拠の種類を併記する。

| 項目 | 提案値 | 根拠 |
| --- | --- | --- |
| 接続タイムアウト | 10 秒 | IE の防御値 |
| 試行ごとの全体タイムアウト | 30 秒 | Todoist の通常要求の処理タイムアウト 15 秒に転送時間の余裕を加える。公式 SDK も 30 秒 |
| 読み取りごとのタイムアウト | 設けない（試行の全体タイムアウトで停滞も検出） | 処理に最大 15 秒かかる場合と誤検出の境界が近い |
| 試行回数 | 最初の送信を含め 3 回まで | reqwest の既定の再送上限（2 回）と公式 SDK（3 回）に近い有限値 |
| 再試行の待機 | 1 秒、2 秒（`Retry-After` があればそれに従う）。1 回の待機は 60 秒まで、かつ残り時間まで | IE の防御値 |
| 再試行の条件 | 接続の失敗、試行のタイムアウト、応答完了前の切断、429、500、502、503、504 | GET は冪等。Todoist は 5xx を一時的な可能性があるとする |
| 全体の期限の既定 | 1 リソースあたり 300 秒（Phase 6 で見直す） | IE の防御値 |
| 接続ごとのレート制限 | 毎秒 1 要求、バースト 5 | 文書化された唯一の利用者単位の上限（Sync の部分同期 15 分 1,000 回 ≒ 毎秒 1.1 回）を下回る値。REST の上限は未確認 |
| 全体の同時要求数 | 4 | IE の防御値 |
| 2xx の本文の上限 | 32 MiB | IE の防御値。タスクの文字列の長さとページのバイト数の上限は公式資料から確認できない。参考までに、テンプレート用 `ContentItem` の上限（`content` 2,048 文字、`description` 16,383 文字）を当てはめると、JSON のエスケープ（1 文字最大 6 バイト）込みで 1 件あたり約 108 KiB、200 件で約 21 MiB になる（ラベル名などは含まない）。正当なページが上限を超えた場合は、本文の上限超過として取得失敗になる |
| 2xx 以外の本文の上限 | 64 KiB | エラー本文は小さい JSON。超えたら本文を解析しない |
| 最大ページ数 | 1 リソースあたり 1,000 ページ（200,000 件） | IE の防御値。Todoist のプラン上限は未確認 |

## 6. 利用者が決定すべき設計項目

| ID | 項目 | 選択肢 | 推奨 |
| --- | --- | --- | --- |
| D1 | TLS バックエンド | (a) reqwest の `rustls`（aws-lc-rs、platform verifier）／(b) `rustls-no-provider` と ring（rustls を直接依存に追加し起動時にプロバイダーを設定）／(c) native-tls（Linux は OpenSSL） | (a)。追加の直接依存なし。Windows は事前生成の NASM オブジェクトで C コンパイラだけで構築できる |
| D2 | Proxy | (a) `no_proxy()` で環境変数も OS 設定も使わない／(b) 環境変数だけ（`system-proxy` を無効）／(c) 環境変数と OS 設定（既定） | (a)。`.env` と OS 環境変数の扱いの差による想定外の経路を避け、Config の明示的な方針と一致させる。必要になれば明示的な設定項目を後で追加する |
| D3 | リダイレクト | (a) 追従しない（3xx は想定外の応答としてエラー）／(b) 同一ホストに限り有限回 | (a)。両一覧の文書にリダイレクトの記載がない |
| D4 | タイムアウトの値 | 5.3 節の提案値／別の値 | 5.3 節 |
| D5 | 再試行 | 条件、回数、待機、`Retry-After` の形式（秒数のみ／HTTP 日付も解釈）、本文の `retry_after` を使うか（R1／R2） | R1、5.3 節の値。`Retry-After` は秒数を解釈し、HTTP 日付は解釈しない場合の扱い（待機の既定値を使う）を明示する。HTTP 日付も解釈するなら `httpdate`（Cargo.lock に既存）の直接依存化が必要 |
| D6 | レート制限 | 管理単位（L1〜L4）と値 | L4、5.3 節の値 |
| D7 | サイズ・ページ数の上限 | 2xx・2xx 以外の本文の上限、最大ページ数、`limit` の値 | 5.3 節の値、`limit=200`。`limit` を下げて本文の上限を小さくする組み合わせもある |
| D8 | ページ間の重複 ID | (a) 取得失敗（Phase 2 の「保存前に検出」をそのまま適用）／(b) 内容が同一の重複だけ 1 件にまとめ、異なれば失敗（Phase 2 の契約の変更） | (a)。公式ガイドは重複除去を推奨するが、(b) は承認済み契約の変更になる。欠落は検出できない残存リスクとして記録する |
| D9 | カーソル | (a) 空でない不透明な文字列としてそのまま渡す／(b) 要求パラメータのパターンでも検証する | (a) と循環検出。パターンは要求側の定義で、応答の `next_cursor` には指定がない |
| D10 | 未知フィールド | (a) 無視する／(b) 拒否する | (a)。OpenAPI は追加を禁じておらず、拒否すると属性の追加で取得が止まる |
| D11 | 日時とタイムゾーン | Fixed の `due.date` に `Z` 以外のオフセットを許すか、Floating の小数秒の桁、`timezone` を空でない文字列だけで検証するか IANA 名として検証するか（chrono-tz の追加が必要） | `Z` だけを受理し、小数秒は D9 の規則。`timezone` は空でない文字列だけを検証（新しい依存なし） |
| D12 | トークンの受け渡し | K1〜K3 | K1 |
| D13 | 試験の依存 | (a) 追加しない（Axum・tokio・socket2 で自作）／(b) wiremock を追加／(c) TLS 拒否の試験に rcgen と tokio-rustls を追加 | (a)。TLS 証明書の拒否を自動試験で確認するなら (c) を追加する |
| D14 | 依存の追加 | reqwest 0.13.5（feature は D1・D2・D16 に従う）と serde_json の通常依存化 | 5.1 節 |
| D15 | 保存用のエラーコード | Phase 4 で語彙を定める／Phase 6 で定める | Phase 4 でエラー型と対応する固定のコードを定め、保存は Phase 6 |
| D16 | HTTP/2 | (a) 無効（HTTP/1.1 のみ）／(b) 有効 | (a)。逐次のページングでは多重化の利点が小さく、依存（h2）が減る |
| D17 | User-Agent | (a) 送らない（reqwest の既定）／(b) `integration-engine/<バージョン>` を送る | (b)。個人情報を含めない固定値。Todoist の要件ではない |
| D18 | 外部エラーの記録 | ステータス、`error_tag`（英大文字と `_` だけを許可）、`event_id` のどれを記録するか | ステータスと検証済みの `error_tag`。本文、`error` の文言、URL、トークンは記録しない |
| D19 | モジュール名と配置 | `transport`・`providers::todoist` など | 5.1 節 |
| D20 | 試験での差し替え | `#[cfg(test)]` の生成関数／試験用 feature | `#[cfg(test)]` の生成関数 |

## 7. 試験計画案

### 7.1 方針

- Todoist に接続しない。応答はループバック（`127.0.0.1:0`）のモックサーバーが返す。フィクスチャは OpenAPI のスキーマと Phase 2 の表から作り、実応答ではないことを記録する。実アカウントでの E2E は Phase 8 の範囲とする。
- DTO から Domain への変換の大部分は、HTTP を使わない純粋な単体試験で網羅する。
- HTTP の正常系・ステータス・ヘッダーは Axum で作るモックサーバー、接続の切断・不完全な応答・停滞は `tokio::net::TcpListener` で生のバイトを書くサーバーで再現する。RST による切断には `socket2`（既存の dev-dependency）で `SO_LINGER` を 0 にする。
- タイムアウトの試験は、試験用の生成関数で短い制限値（数百ミリ秒）を与え、実時間で検証する。待機の計算とレート制限はタイマーだけを使う単位に分け、`tokio::time::pause`（既存の `test-util`）で時間を進めて検証する。
- サーバーが要求を受けたこと、ヘッダーを送ったことなどを `Notify`・チャネルで明示的に同期し、意図した区間で障害が起きたことを確認する。
- Proxy の環境変数に左右されないよう、試験用の Client は Proxy を無効にする。
- 3 OS の通常 CI（`cargo test`）で実行できる。DB と新しい試験用 feature は不要。

### 7.2 試験項目

| 区分 | 検証すること | 方法 | 基盤 |
| --- | --- | --- | --- |
| 正常な応答 | 1 ページ・複数ページ・0 件。`limit=200`、2 ページ目以降の `cursor` が前回の `next_cursor` と一致すること、`Authorization: Bearer` が送られること、絞り込みパラメータを送らないこと | Axum のモックが要求を記録 | 既存（Axum、tokio） |
| 個人用・ワークスペース用 | 両形式の判別、Inbox 属性の変換表の全行 | 単体（DTO→Domain） | 既存（serde_json） |
| タイムアウト | 接続の確立前（応答しない待受）、ヘッダー前の停滞、ボディ途中の停滞、全体の期限切れ。期限内に型付きエラーで終わること。再試行の待機が残り時間を超えないこと | 生 TCP のモックと短い制限値 | 既存（tokio） |
| 接続切断 | 応答前の切断、ヘッダー途中・ボディ途中の切断、`Content-Length` 不足、RST。再試行の対象と回数 | 生 TCP のモック、`socket2` | 既存（tokio、socket2） |
| 429・5xx | `Retry-After`（秒数・HTTP 日付・不正値・上限超過）の扱い、指定回数での打ち切り、期限を超える待機を行わないこと。401・403・404・400 を再試行しないこと。2xx 以外の本文が上限超過・JSON 以外でも分類できること | Axum のモックが応答列を返す | 既存 |
| 不正 JSON | 空の本文、途中で切れた JSON、JSON 以外、最上位が配列、UTF-8 以外、深すぎる入れ子、重複キー | 単体とモック | 既存 |
| 欠損・NULL・型不一致 | Phase 2 の表の全属性について、必須の欠損、NULL 可でない `null`、型不一致、範囲外の整数、`labels` の `null` 要素、Due・Deadline・Duration の各状態、日時の小数秒・閏秒・範囲外・オフセット | 単体（表に基づく網羅） | 既存 |
| 不正なページング | `results` の欠損・`null`・配列以外、`next_cursor` の欠損・型不一致・空文字 | 単体とモック | 既存 |
| カーソル循環 | 同じ `next_cursor` が再び返ること、A→B→A の循環、最大ページ数の超過 | モック | 既存 |
| 重複 ID | ページ内とページ間の重複（D8 の決定に従う） | モック | 既存 |
| 過大なレスポンス | `Content-Length` が上限超過（本文を読まないこと）、`Content-Length` なしのチャンク転送で上限超過（途中で中断すること）、上限ちょうどと 1 バイト超過の境界 | モック | 既存 |
| 秘密情報の非漏洩 | 試験用の目印のトークンが、エラーの `Display`・`Debug`、トークン型の `Debug`、記録したログに現れないこと。URL のカーソルや本文がエラーに現れないこと | `tracing-subscriber` の書き込み先を試験用のバッファにして記録を検査 | 既存（tracing-subscriber） |
| リダイレクト | 301・302・307・308 を追従せずエラーにすること。転送先のモックに要求が届かないこと | 2 つのモック | 既存 |
| キャンセル | 応答の停滞中に Future を破棄（`abort`・`select!`）すると、モック側が接続の終了を検出すること、レート制限の許可が解放され後続の要求が直ちに進むこと | モックと明示的な同期 | 既存 |
| HTTPS の強制 | 本番設定の Client が `http` の URL を送信前に拒否すること | 単体 | 既存 |
| TLS 証明書の拒否 | 自己署名証明書のサーバーへの接続を拒否すること（検証を無効化していないこと） | TLS のモックサーバー | 新規（D13 の (c)：rcgen、tokio-rustls） |
| レート制限 | 接続ごとの間隔とバースト、接続間の独立、全体の同時実行数、429 後の待機 | `tokio::time::pause` による単体 | 既存 |
| Proxy | 環境変数 `HTTPS_PROXY` を設定しても Proxy を使わないこと（D2 の (a) の場合） | 環境変数を設定した子プロセスで試験バイナリを再実行する（Rust 2024 の `set_var` は `unsafe` でプロセス全体に影響するため） | 既存（標準ライブラリ） |

### 7.3 既存の試験基盤と新規依存の区別

| 区分 | 内容 |
| --- | --- |
| そのまま使える | `tokio`（`net`、`time`、`test-util`）、Axum（通常依存）によるモックサーバー、`socket2` による RST、`serde_json`（フィクスチャ）、`tracing-subscriber`（ログの検査）、3 OS の CI ジョブ |
| 参考にできるが流用しない | `tests/postgres/proxy.rs` は PostgreSQL のプロトコルを解釈するため HTTP には使えない。応答の保留・解放、障害の 1 回だけの注入、実行の記録という構造は参考になる |
| 新規が必要になり得る | TLS 証明書の拒否の自動試験（rcgen、tokio-rustls）。宣言的なモックの利便性を求める場合の wiremock（0.6.5。接続の切断や不完全な応答は再現できないため、生 TCP のモックは別に必要） |
| 製品の依存として必要 | reqwest、serde_json の通常依存化（D14） |

## 8. 参考資料と参照日

参照日はすべて 2026-12-11（JST）。

### Todoist

- [Todoist API v1 OpenAPI](https://developer.todoist.com/openapi.json)（`Last-Modified: Thu, 10 Dec 2026 23:09:12 GMT`。`/api/v1/projects`・`/api/v1/tasks` の GET、`PaginatedList_*`、`ItemSyncView`、`PersonalProjectSyncView`、`WorkspaceProjectSyncView`、`POST /api/v1/tasks` の本文スキーマ、テンプレート用 `ContentItem` の長さ制限）
- [Pagination](https://developer.todoist.com/api/v1/#tag/Pagination)
- [Request limits](https://developer.todoist.com/api/v1/#tag/Request-limits)
- [Authorization](https://developer.todoist.com/api/v1/#tag/Authorization)（Refreshing access tokens、Detecting an expired access token）
- [Sync の応答とステータスコード、エラー形式](https://developer.todoist.com/api/v1/#tag/Sync)
- [Migrating from v9](https://developer.todoist.com/api/v1/#tag/Migrating-from-v9)（REST のエラー応答の JSON 化、ID、ページング対象のエンドポイント）
- [Due dates](https://developer.todoist.com/api/v1/#tag/Due-dates) · [Deadlines](https://developer.todoist.com/api/v1/#tag/Deadlines)
- [公式 TypeScript SDK（49fb380）](https://github.com/todoist/todoist-sdk-typescript/tree/49fb38029e6eaabd349a30d92fe42040413ab46a)：[fetch-with-retry.ts](https://github.com/todoist/todoist-sdk-typescript/blob/49fb38029e6eaabd349a30d92fe42040413ab46a/src/transport/fetch-with-retry.ts)、[http-client.ts](https://github.com/todoist/todoist-sdk-typescript/blob/49fb38029e6eaabd349a30d92fe42040413ab46a/src/transport/http-client.ts)、[errors.ts](https://github.com/todoist/todoist-sdk-typescript/blob/49fb38029e6eaabd349a30d92fe42040413ab46a/src/types/errors.ts)、[Phase 2 の参照コミットとの比較](https://github.com/todoist/todoist-sdk-typescript/compare/9f1a21be2d0346bec777686271dff23cc8ed6167...49fb38029e6eaabd349a30d92fe42040413ab46a)

### reqwest と関連クレート

crates.io の公開パッケージのソースとドキュメントコメントを参照した（docs.rs は同じコメントを表示する）。

- [reqwest 0.13.5（crates.io）](https://crates.io/crates/reqwest/0.13.5) · [docs.rs](https://docs.rs/reqwest/0.13.5/reqwest/) · [CHANGELOG](https://github.com/seanmonstar/reqwest/blob/master/CHANGELOG.md)
  - `src/lib.rs`（Proxy、TLS、feature）、`src/async_impl/client.rs`（`ClientBuilder` の各設定と既定値、`Client` の共有、`https_only`）、`src/async_impl/request.rs`（`bearer_auth`、要求単位の `timeout`）、`src/async_impl/response.rs`（`content_length`、`chunk`、`bytes`）、`src/async_impl/body.rs`（全体・読み取りの期限をボディに適用）、`src/retry.rs`（既定の再送、予算、待機の未実装）、`src/redirect.rs`（既定の追従、機密ヘッダーの除去）、`src/error.rs`（分類、URL の表示、`without_url`）、`src/tls.rs`（バックエンド）
- [hyper-util 0.1.21](https://docs.rs/hyper-util/0.1.21/hyper_util/)：`src/client/proxy/matcher.rs`（`from_env`・`from_system`）、`src/client/legacy/client.rs`（`retry_canceled_requests`）
- [rustls-platform-verifier 0.7.1 の README](https://github.com/rustls/rustls-platform-verifier)
- [aws-lc-rs 1.19.0 の README](https://github.com/aws/aws-lc-rs) · aws-lc-sys 0.47.0 の README（NASM と事前生成オブジェクト） · rustls 0.23.46 の `Cargo.toml`（`aws_lc_rs` feature）
- serde_json 1.0.154 の `src/de.rs`（入れ子の深さの既定値）

### crates.io の最新版（試験用依存の候補、cargo info で確認）

wiremock 0.6.5、httpmock 0.9.0、mockito 1.7.2、rcgen 0.14.12、tokio-rustls 0.26.6、governor 0.10.4、serde_json 1.0.157。

### リポジトリ内

[architecture.md](architecture.md)、[roadmap.md](roadmap.md)、[phase-2.md](phase-2.md)、[phase-2-record.md](phase-2-record.md)、[phase-3.md](phase-3.md)、[AGENTS.md](../AGENTS.md)、[Cargo.toml](../Cargo.toml)、Cargo.lock、`src/domain`、`src/storage/store`、`src/config`、`src/security`、`src/cli`、`src/api/tests.rs`、`tests/postgres/proxy.rs`、[ci.yml](../.github/workflows/ci.yml)（いずれも基準コミット）。
