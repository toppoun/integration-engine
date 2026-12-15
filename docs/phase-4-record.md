# Phase 4 の開発・検証記録

## 承認と進捗

| 項目 | 状態 |
| --- | --- |
| 設計承認 | 2026-12-11 にユーザーが P-15（[詳細仕様](phase-4.md) の［案］全体）を承認した。同時に、最終レビュー指摘 F-1〜F-4 の反映を指示した。F-1〜F-4 を反映し、詳細仕様を **Approved** として確定した（[変更履歴 16.0](phase-4.md#160-改訂-4-から確定版への変更f-1f-42026-12-11)）。既存の承認事項（P-1〜P-14、Q-1〜Q-13、N-1〜N-3）は変更していない |
| 実装開始 | 2026-12-11 にユーザーの「Phase 4A 実装開始」の指示で開始。実装者は Claude Code（Claude Opus）。`main` の `ccebd980d00fcdca6e02f917a42025be245b5faa`（Phase 3 の PR #5 のマージコミット）から `phase-4/4a-transport` を作成し、未コミットの文書の変更を引き継いだ |
| 実装・検証（4A） | 2026-12-11 に実装し、macOS で検証した（エージェント環境）。結果は [4A の検証結果](#4a-の検証結果) を参照。3 OS の CI、Windows 実機は NOT RUN<br>2026-12-11 追記: 独立再レビュー R3 の後、ユーザーが CI 実行候補化を承認した。最終検証は [R3 と CI 実行候補](#4a-の独立再レビュー-r3-と-ci-実行候補) を参照。3 OS の CI は、この記録を含むコミットで実行する（結果は作業報告と次の記録で示す）<br>2026-12-11 追記: `b3ab1cc8531fdc5052a6e95b2fe8bf5dd95f700c` の CI で全 4 ジョブが成功し、4A の実装・独立レビュー・CI の終了条件を満たした（[CI の結果](#4a-の-ci-の結果と終了条件)） |
| 最終候補の CI（4A） | 承認対象 `b4d9b26085b5489c75c16ed3815995d5934b0081` で、CI #48955523282 の macOS・Windows・Ubuntu・PostgreSQL の全 4 ジョブが PASS（[最終検証と完了承認](#4a-の最終検証と完了承認)） |
| 実装開始（4B） | 2026-12-15 に、Phase 4B の設計確認 9 項目の完了を受けて、ユーザーが実装開始を承認した。実装者は Claude Code（Claude Opus 5.5）。`main` の `5e2ec47f06ac3c317803b926be84d24edf28603c`（Phase 4A の PR #6 のマージコミット）から `phase-4/4b-todoist-dto` を作成した |
| 実装・検証（4B） | 2026-12-15 に実装し、macOS で検証した（エージェント環境、未コミット）。結果は [4B の実装と検証](#4b-の実装と検証) を参照。独立レビュー、3 OS の CI、ユーザーによる主要コードの理解確認と最終承認は未実施で、4B は Completed ではない<br>2026-12-15 追記: ユーザーが追加判断 B4-1〜B4-4 を承認した。反映して再検証した（[B4 の反映](#4b-の追加判断-b4-1b4-6-の反映)）。4B は Completed ではない<br>2026-12-15 追記: 独立レビュー R1 は READY（Critical・High・Medium 0 件、Low 3 件）。ユーザーが Low 3 件への対応を承認し、対応して再検証した（[R1 への対応](#4b-の独立レビュー-r1-への対応)）。独立再レビュー R2、3 OS の CI、主要コードの理解確認と最終承認は未実施で、4B は Completed ではない<br>2026-12-15 追記: R2 の前に、ユーザーが承認した文書の最終修正 3 件を反映して検証した（[R2 前の文書の最終修正](#4b-の-r2-前の文書の最終修正)）。コードの指紋は変わらない。4B は Completed ではない<br>2026-12-15 追記: 独立再レビュー R2 は READY（R1 の 3 件はすべて Resolved、新たな指摘は Low 2 件）。ユーザーが 2 件への対応を承認し、対応して再検証した（[R2 への対応](#4b-の独立再レビュー-r2-への対応)）。差分に限った独立の最終確認、3 OS の CI、主要コードの理解確認と最終承認は未実施で、4B は Completed ではない |
| 4C・4D | 未着手。4D の統合負荷試験は NOT RUN |
| 独立レビュー | 2026-12-11 に実施（Critical 0、High 1、Medium 2、Low 3）。ユーザーの指示で全件（H1・M1・M2・L1・L2・L3）に対応し、A-1〜A-3 を採用して文書に反映し、再検証した（[独立レビューへの対応](#4a-の独立レビューへの対応)）。同日の独立再レビュー R2 では 5 件が RESOLVED、H1 が PARTIALLY RESOLVED で、新たな指摘 R2-H1・R2-M1・R2-L1 に全件対応し、再検証した（[R2 への対応](#4a-の独立再レビュー-r2-への対応)）。ユーザーは R2 の修正方針・`Timed<T>`・期限の保証の明確化を承認し、期限の後の応答の再試行の判定について追加修正を指示した。対応して再検証した（[追加修正](#4a-の-r2-対応後の追加修正)）。追加修正で報告した B-1 は、ユーザーの判断で選択肢 (b)（`StopReason::NonRetryableStatus`）を実装し、再検証した（[B-1 の対応](#4a-の-b-1-の対応)）。独立再レビュー R3（2026-12-11）は、前回までの指摘をすべて RESOLVED とし、新規の指摘は Low 1 件（文書の記述差）で、3 OS の CI の実行候補として承認可能と判定した。Low は文書を訂正した（[R3 と CI 実行候補](#4a-の独立再レビュー-r3-と-ci-実行候補)） |
| ユーザーによる主要コードの理解確認（4A） | 主要製品コードの読解、`HttpClient::attempts()` の全体通読、理解度確認 6 問を完了 |
| ユーザーによる最終承認（4A） | 2026-12-13 にユーザーが `b4d9b26085b5489c75c16ed3815995d5934b0081` を対象として正式に完了承認。Phase 4A は **Completed**（[最終検証と完了承認](#4a-の最終検証と完了承認)） |
| Git への反映 | 2026-12-11 にユーザーの指示で `77f5ed6`（Phase 2・3 の記録の追記）と `b3ab1cc8531fdc5052a6e95b2fe8bf5dd95f700c`（Phase 4A）をコミットし、`origin/phase-4/4a-transport` に通常の push を行った（[CI の結果](#4a-の-ci-の結果と終了条件)）。続く承認対象 `b4d9b26085b5489c75c16ed3815995d5934b0081` も同ブランチに反映済み。2026-12-13 のユーザー指示に基づく最終差分の反映は [最終検証と完了承認](#4a-の最終検証と完了承認) を参照 |

## 4A の依存関係

[詳細仕様 2.3 節](phase-4.md#23-依存関係の変更実装時) の 4A の行だけを、承認済みの指定のとおり追加した。serde_json の移動と serde_path_to_error は 4B のため追加していない。

| クレート | 区分 | 指定 | 解決した版 | 用途 |
| --- | --- | --- | --- | --- |
| reqwest | 通常 | `0.13.5`、`default-features = false`、`features = ["rustls"]` | 0.13.5 | HTTP クライアント |
| httpdate | 通常 | `1.0.3` | 1.0.3 | `Retry-After`・`Date` の HTTP 日付 |
| hyper | 通常 | `1.13`、`default-features = false`、`features = ["client", "http1"]` | 1.13.0 | `is_incomplete_message` の識別だけ |
| rustls | 通常 | `0.23`、`default-features = false` | 0.23.48 | `rustls::Error` の識別だけ |
| rcgen | 開発 | `0.14.12`、`default-features = false`、`features = ["aws_lc_rs"]` | 0.14.12 | 試験の証明書の生成 |
| tokio-rustls | 開発 | `0.26`、`default-features = false` | 0.26.6 | 試験用の TLS サーバー |

- `cargo tree -d` で hyper・rustls・tokio-rustls は各 1 版（4A の終了条件）。`ring` は依存グラフにない。reqwest で有効な feature は `rustls`（と内部の `__rustls`・`__rustls-aws-lc-rs`・`__tls`）だけで、`http2`・`system-proxy`・展開・`json`・`query` は無効。
- **新たな重複**: base64 0.23.1 が加わった（hyper-util 0.1.21 の Proxy 対応が reqwest の経由で有効になるため）。IE と sqlx は 0.22.1 を使う。実行時は `no_proxy()` で Proxy を使わない。コンパイル時の重複だけで、仕様の終了条件の対象外。
- `Cargo.lock` の差分は追加だけで、既存のパッケージの版は変わっていない。

## 4A の変更ファイルと責務

### 新規

| ファイル | 責務 |
| --- | --- |
| `src/security/external_token.rs` | `ExternalAccessToken`（b64token・1〜4,096 バイトの検証、確保の引き継ぎ、破棄時の容量全体の消去、固定の `Debug`）、`InvalidExternalToken`、`erase` |
| `src/transport/mod.rs` | `MaxConcurrentRequests`、`Limits`、`HttpClient` と `get` の試行ループ、`HttpRequest`、`BodyBudget`、`HttpResponse`、`ResponseBody`、`AttemptReport`、`WaitBreakdown`、`StopReason`、`Stage` |
| `src/transport/client.rs` | reqwest Client の構成（3.2 節）、`Authorization` ヘッダーの作成、本文の読み取りと 3 つのバイト数（3.9 節、F-3） |
| `src/transport/classify.rs` | reqwest エラーの分類（3.5 節）と source chain の走査（最大 16 ノード、`io::Error::get_ref` を先に調べる） |
| `src/transport/retry.rs` | `Retry-After` の解析、再試行対象のステータス、次の試行の判定（3.6 節） |
| `src/transport/rate_limit.rs` | GCRA、429 のクールダウン、送信の順番、送信の許可、状態の上限と回収（3.7 節、F-1・F-2・F-4） |
| `src/transport/deadline.rs` | 試行の絶対期限の決定と、期限を各ポーリングの前と完了時に確かめる `before`（3.4 節、レビュー H1 で追加） |
| `src/transport/error.rs` | `TransportError`、`TransportErrorKind` とコード（7.3 節） |
| `src/transport/test_support.rs` | 試験用のモック HTTP サーバー（TCP・TLS）、rcgen の証明書、Resolver、子プロセスでの再実行 |
| 各モジュールの `tests.rs` | 単体試験・結合試験（`src` 内の `#[cfg(test)]`） |

### 変更

| ファイル | 変更 |
| --- | --- |
| `Cargo.toml`・`Cargo.lock` | 4A の依存関係 |
| `src/lib.rs` | `pub(crate) mod transport`。4C まで利用者がないため、試験以外のビルドで `dead_code` を `expect` する（[設計判断](#4a-の設計判断と根拠)） |
| `src/security/mod.rs` | `ExternalAccessToken` などの再輸出 |
| `src/config/mod.rs`・`tests.rs` | `IE_HTTP_MAX_CONCURRENT_REQUESTS`（既定 16、1〜128） |
| `.env.example`・`README.md` | 設定の説明 |
| `docs/phase-4.md` | F-1〜F-4 の反映と Approved への確定。独立レビューへの対応（16.A 節） |
| `src/cli/mod.rs` | 本番のログのフィルターを `log_targets` に切り出した（動作は同じ。レビュー L3 の試験が同じ関数を使うため） |
| `docs/README.md`・`docs/roadmap.md` | 状態の更新と本記録へのリンク |

## 4A の主要な型・関数

| 型・関数 | 役割 |
| --- | --- |
| `HttpClient::get` → `attempts` | 1 ページの GET。送信の許可、試行の期限、送信、429 の記録、再試行の判定、本文の読み取りを最大 3 試行で行い、`Ok(HttpResponse)` か `Err(TransportError)` を返す。どちらも `AttemptReport` を持つ |
| `deadline::attempt_deadline`・`deadline::before`・`Timed` | 許可の直後の時刻から試行の絶対期限 `min(許可 + 30 秒, deadline)` を決める。`before` は内側の Future を、ポーリングの前と完了時に期限と比べ、`InTime`・`Late`・`Expired` を返す（レビュー H1、R2-H1） |
| `cli::log_targets` | 本番のログのフィルター（`ie`・`integration_engine` だけ）。`init_logging` と L3 の試験が使う |
| `RateLimiter::state` | Connection の状態の取得・作成。新しいキーのときだけ閾値・上限で回収を走査する。上限では F-4 の頻度制御 |
| `RateLimiter::acquire` | 3.7.3 節の (0)〜(5)。再試行の待機、順番、レート制限・クールダウンの待機（累計 60 秒）、通信枠、最終判定 |
| `Bucket::ready_at`・`try_consume`・`record_429` | GCRA の判定、最終判定と消費、クールダウンの記録（短縮しない、溢れは `UntilRestart`） |
| `RateLimiter::on_429` | ロックの後の時刻を記録時刻としてクールダウンを記録する（F-1）。待機時間が記録時刻から表せなければ `UntilRestart` にし、`false` を返す（レビュー L1） |
| `RetryAfter::parse`・`retry::next` | `Retry-After` の 4 分類と次の試行の判定。受信時刻に加算できない値は `Unrepresentable`（レビュー L1） |
| `classify::classify`・`scan` | DNS → TLS → タイムアウト → 接続 → 切断 → その他の順の分類 |
| `client::read_body` | `Content-Length` の事前確認と逐次読み取り。`body_bytes_read`・`body_bytes_stored`・`BodyBudget` を更新する |
| `client::authorization` | 再確保しない一時バッファで `Bearer` ヘッダーを作り、消去してから返す。Sensitive を付ける |
| `ExternalAccessToken::new`・`Drop` | 検証と消去 |

## 4A の設計判断と根拠

承認済みの仕様の範囲内で、仕様が明示していない次の点を決めた。仕様の変更ではないが、レビューで確認を受ける。

| 判断 | 根拠 |
| --- | --- |
| Connection の状態（`Arc<ConnState>`）を `get` の開始時に 1 回だけ取得し、再試行の間も保持する（擬似コードは毎回 (1) で取得） | 再試行の待機の間に回収されて上限に当たると、`rate_state_exhausted` が再試行で起き得るが、`StopReason` に対応がない。保持すれば 3.7.6 節（待機中の要求は状態を参照するため、状態数の上限で失敗しない）が再試行の待機にも成り立つ。初回の動作は擬似コードと同じ |
| 初回の試行では (0) の再試行の待機を行わない | 初回に `not_before >= deadline` を `Deadline(Backoff)` とすると段階が実態と合わない。初回の期限切れは (5) の最終判定（`BeforeSend`）、または順番・通信枠の待ちの期限切れになる |
| レート制限・クールダウンの待ちが期限を超える場合の段階は、待機の原因で `RateLimit` と `Cooldown` を分ける（擬似コードは `RateLimit` だけ） | 3.4 節の段階にクールダウンがあり、7.3 節の `cooling_down` が「期限を超える」を含むため。コードも原因で分ける |
| `limited_wait`（累計 60 秒）は `acquire` の呼び出しごと、つまり試行ごとに数える | 3.7.3 節の擬似コードのとおり。本文の「このページの試行で」は試行ごとと解した |
| 試行の上限と不正な `Retry-After` が同時に当てはまる場合は `AttemptsExhausted` を優先する | 仕様に定めがない。次の試行がないことが先に決まるため |
| `Authorization` の値は `get` の開始時に 1 回だけ作り、試行ごとに複製する | `HeaderValue` の複製は内部のバッファを共有し、秘密の複製を増やさない。許可の後に失敗し得る処理を減らす |
| `TransportError` の `report` を `Box` に置く | Clippy の `result_large_err`（`Err` が 128 バイト超）。公開の取得関数は `&AttemptReport` を返し、形は仕様と同じ |
| `src/lib.rs` で、試験以外のビルドに限り `transport` の `dead_code` を `expect` する | Transport は `pub(crate)` で、4C の Provider まで利用者がない。`expect` は 4C で利用者ができると「満たされない期待」の警告になり、CI（`-D warnings`）で削除を強制する |
| `IE_HTTP_MAX_CONCURRENT_REQUESTS` は `+16` を受理する | 仕様は「既存の設定と同じく 10 進の整数として解析する」。既存の数値の設定（`IE_DATABASE_MAX_CONNECTIONS` など）も `u32::from_str` で先頭の `+` を受理する |
| 1 応答と累積の両方を超える場合は、1 応答の上限（`body_too_large`）とする | 仕様に定めがない。1 応答の上限は累積の残りに依存しない固定の契約のため |

## 4A の仕様との照合で見つかった事項（報告）

報告の時点では仕様を変更しなかった。2026-12-11 にユーザーが独立レビューへの対応の指示で A-1〜A-3 の採用を指示し、[詳細仕様](phase-4.md) の 2.3 節・8 章・10.2 節に反映した（[16.A 節](phase-4.md#16a-4a-の独立レビューへの対応2026-12-11)、[反映](#a-1a-3-の反映)）。

| ID | 箇所 | 事項 | 影響 |
| --- | --- | --- | --- |
| A-1 | 10.2 節「エラーの分類」の行 | 「`Content-Length` 不足の切断で `transport.connection_lost` になる（`is_incomplete_message` を通る）」とあるが、hyper 1.13.0 は本文が `Content-Length` に足りない EOF を `io::Error`（種類 `UnexpectedEof`、内側は `IncompleteBody`）として返す（`src/proto/h1/decode.rs`）。`is_incomplete_message` を通るのは、応答の前やヘッダーの途中の切断である | 分類の結果（`connection_lost`、再試行）は同じ。試験は両方の経路を型で確認した（`lost_connections_are_identified_by_type`）。2.3 節の「応答途中の切断の試験が `is_incomplete_message` を通ること」は、ヘッダーの前・途中の切断の試験で満たす。10.2 節の括弧書きの訂正を提案する |
| A-2 | 8 章「reqwest・hyper・rustls の `log` の記録は tracing に転送しない」 | hyper-util は `log` ではなく `tracing` で直接記録し、TRACE でホスト名とポートを出す（パス・クエリ・ヘッダーは出さない）。現行のログの設定は `ie`・`integration_engine` のターゲットだけを出力するため、本番では出力されない | 漏洩はない。全ターゲットを TRACE で捕捉した試験でも、トークン・カーソル・本文は現れなかった。8 章に hyper-util の扱いを追記することを提案する |
| A-3 | 2.3 節 | base64 0.23.1 の重複が加わる（[依存関係](#4a-の依存関係)） | 終了条件の対象外。記録だけ |

## 4A の検証結果

独立レビューの前の初回の検証。レビューへの対応の後の再検証は [再検証の結果](#再検証の結果) にある。

### 環境とコマンド

- macOS 26.6.2（arm64）、rustc・cargo 1.100.1、clippy 0.1.100、PostgreSQL 18.7（Homebrew）。エージェント（Claude Code）の Bash ツールで実行した。
- 対象は `phase-4/4a-transport` の作業ツリー（基点 `ccebd980d00fcdca6e02f917a42025be245b5faa`、未コミット）。

| コマンド | 結果 |
| --- | --- |
| `cargo fmt --all --check` | PASS |
| `cargo clippy --locked --all-targets -- -D warnings` | PASS |
| `cargo clippy --locked --all-targets --features postgres-tests -- -D warnings` | PASS |
| `cargo test --locked` | PASS（ライブラリ 170 件、CLI 11 件。ライブラリのうち 2 件は子プロセスでの再実行を含む） |
| `cargo test --locked --features postgres-tests --test postgres` | PASS（140 件。Phase 3 からの回帰なし） |
| `cargo tree -d -e normal,build,dev` | PASS（hyper・rustls・tokio-rustls は各 1 版。base64 の重複は A-3） |
| `git diff --check`、未追跡ファイルの行末空白・末尾の空行 | PASS |
| Transport の試験の反復（単独 10 回、2 つ並行で 5 回 × 2） | PASS（20 回すべて 78 件 PASS） |

ライブラリの試験は Phase 3 の 85 件から 170 件になった（外部トークン 6、Config 1、Transport 78）。

### 4A の試験項目との対応

[詳細仕様 10.2 節](phase-4.md#102-試験項目) の 4A の行と、10.4 節、F-1〜F-4 の試験。

| 区分 | 主な試験 | 結果 |
| --- | --- | --- |
| Client の構成 | `the_production_client_refuses_plain_http_before_sending`、`requests_are_http_1_1_gets_with_the_approved_headers`（HTTP/1.1、User-Agent、Authorization、`Accept-Encoding`・Referer なし）、`authorization_is_a_sensitive_bearer_header`、`redirects_are_returned_not_followed` | PASS |
| 期限・F-2 | `nothing_is_sent_without_time_left`、`attempt_timeout_is_the_shorter_of_30_seconds_and_the_time_left`（許可の後に残り時間ゼロなら送らない。レビュー対応で `deadline` の単体試験に置き換えた）、`stalls_end_by_the_deadline`（名前解決・ヘッダー前・本文途中）、`the_final_check_refuses_at_the_deadline_without_spending`、`a_sent_request_may_never_reach_the_server`（受け付けない待ち受け、応答しない Resolver）、`dropping_a_fetch_after_send_keeps_the_token_spent` | PASS |
| 再試行 | `retryable_statuses_get_three_attempts`（試行ごとにトークンを消費）、`final_statuses_get_one_attempt`、`a_retry_succeeds`、`transport_failures_are_classified_and_retried_as_approved`、`a_lost_connection_keeps_the_last_status`、`a_retry_that_cannot_be_sent_returns_the_last_result` | PASS |
| エラーの分類 | `names_that_fail_to_resolve_are_not_retried`（`TimedOut` を含む）、`a_name_that_never_resolves_is_a_retried_timeout`、`lost_connections_are_identified_by_type`、`other_connect_failures_are_not_retried`、分類の単体試験（16 ノード、`get_ref` の入れ子、循環） | PASS |
| Retry-After | 解析の単体試験（秒数、3 形式の日付、`Date` の有無、過去、`u64` 超、不正・重複）、`next_*`、`retry_after_seconds_are_waited_for`、`retry_after_is_used_for_every_retryable_server_error`、`unusable_retry_after_stops_at_once`、`a_retry_after_past_the_deadline_stops` | PASS |
| GCRA・送信直前の判定 | `five_at_once_then_one_a_second`、`any_window_holds_at_most_five_plus_its_seconds`、`connections_are_independent`、`waits_over_60_seconds_or_past_the_deadline_are_refused_without_spending`、`an_extended_cooldown_cannot_stretch_the_wait_past_60_seconds`、`the_turn_is_first_in_first_out`、`the_turn_is_not_held_in_flight`、`permits_freed_at_once_never_allow_more_than_the_burst`、`the_rate_limit_wait_holds_no_permit` | PASS |
| クールダウン・F-1 | `a_cooldown_blocks_from_its_recording_until_its_end`、`a_cooldown_never_shortens_what_is_recorded`、`waiting_requests_get_no_grant_before_the_cooldown_ends`、`a_held_permit_delays_the_send_past_the_cooldown_end`、`a_429_without_retry_after_allows_the_next_send_60_seconds_after_receipt`、`a_429_cools_the_connection_down_for_every_fetch`、`the_last_429_is_recorded_even_without_attempts_left`、`an_unrepresentable_429_stops_the_connection_until_restart`。時刻は記録時刻を基準にした | PASS |
| 溢れ | `overflows_stop_the_connection_instead_of_panicking`、`next_treats_an_unrepresentable_time_as_too_long` | PASS |
| 状態の回収・F-4 | `only_states_like_new_ones_are_reclaimed`（参照、満杯でない、クールダウン中、`UntilRestart`、poison）、`a_reclaimed_state_grants_at_the_same_times`、`at_the_cap_new_keys_fail_and_existing_states_stay`、`at_the_cap_a_fruitless_sweep_is_not_repeated_within_a_second`、`below_the_cap_the_sweep_threshold_doubles`、`reclamation_races_never_split_or_drop_a_needed_state`（4 スレッド、`Barrier` で同時に開始） | PASS |
| 同時通信数 | `requests_in_flight_never_exceed_the_limit`（モックの同時処理数 = 2 = 設定値）、`the_retry_wait_holds_no_permit` | PASS |
| 本文の上限・F-3 | `body_limits_hold_at_their_boundaries`、`the_resource_budget_spans_attempts_and_keeps_the_status`、`the_production_body_limit_is_32_mib`、`limits_accept_exactly_the_limit`、`a_resource_budget_spans_four_full_responses`、`the_buffer_never_grows_past_its_limit` | PASS |
| 切断 | 応答前、ヘッダー途中、本文途中（`Content-Length` 不足）、RST（`SO_LINGER` 0） | PASS |
| キャンセル | 必須: `dropping_a_waiting_acquire_frees_everything`（再試行の待機・順番・レート制限・通信枠）、`dropping_a_fetch_in_flight_frees_its_permit_and_turn_at_once`。観測: 破棄の後、モックが接続の終了を検出するまで約 0.13 ms（1 回の実行、macOS） | PASS |
| TLS（10.4 節） | `tls_certificates_are_verified`: 正常な信頼済み証明書で 200、(a) 本番の Client（platform verifier）と試験用 CA、(b) 無関係の自己署名、ホスト名の不一致、有効期限切れで `transport.tls_error`・1 試行 | PASS（macOS） |
| トークン | 長さ 0・1・4,096・4,097、許可外の文字、`=` の位置、`Debug`、確保の引き継ぎ（ポインタと容量）、消去 | PASS。限界: 検証失敗時の入力の消去と、容量の未初期化部分の消去は、`unsafe` を使わずに観測できない |
| Config | 既定 16、1・128、0・129・数値以外など、`.env` と OS 環境変数の優先順位、`MaxConcurrentRequests::new` | PASS |
| Proxy | `proxy_settings_in_the_environment_are_ignored`（`HTTP_PROXY`・`HTTPS_PROXY`・`ALL_PROXY` と小文字を設定した子プロセス、HTTP と HTTPS） | PASS |
| 秘密情報 | `secrets_never_reach_logs_errors_or_reports`（子プロセスで全ターゲットを TRACE で捕捉。エラーの `Display`・`Debug`・source、`AttemptReport`、ログに目印のトークン・カーソル・本文がない） | PASS |

## 4A の未検証事項

初回検証時点の記録。最新の状態は [4A の最終検証と完了承認](#4a-の最終検証と完了承認) を参照する。

| 項目 | 結果 | 理由・予定 |
| --- | --- | --- |
| 3 OS（macOS・Windows・Ubuntu）の通常 CI | NOT RUN | push をしていない。4A の終了条件。コミットと push はユーザーの指示による |
| Windows・Linux での TLS の (a)（platform verifier） | NOT RUN | 上の CI で確認する |
| Windows 実機での通常試験 | NOT RUN | 4D |
| 負荷試験 S1〜S11（S10 の F-4 の測定を含む）とソケット数の観測 | NOT RUN | 4D（10.5 節） |
| 本番の経路で正常な公開証明書を受理すること | NOT RUN | OS の信頼ストアを変更しないため。Phase 8 の実 Todoist の試験（10.4 節） |
| 実 Todoist への通信 | N/A | 4A の対象外。ユーザーの指示で禁止 |
| 再試行の対象外の「JSON 不正」 | N/A | Provider の責務（4B・4C） |

## 4A の残存リスク

- hyper-util の内部再送は無効にできない（3.11 節）。IE の試行回数とトークンの消費は、IE の定義どおりである。
- `HeaderValue` が持つトークンの複製、hyper・rustls・OS のバッファは消去できない（4 章）。
- 状態数が上限に達した状態では、状態が回収可能になってから最大約 1 秒、新しい Connection の要求が拒否され得る（F-4）。
- `Date` ヘッダーのない応答の HTTP 日付の `Retry-After` は、ローカルの時計に依存する（3.6 節）。
- 実ソケットの試験は時間に依存する。期限の境界の許容幅は CI の遅延を考えて 1 秒、即時の拒否の判定は 0.5 秒とした。
- 試験以外のビルドの `dead_code` の `expect` は、4C で Provider が Transport を使った時点で外す必要がある（CI が警告で知らせる）。

## Git の状態（4A の初回の検証時点）

- ブランチ `phase-4/4a-transport`、HEAD `ccebd980d00fcdca6e02f917a42025be245b5faa`（`main` と同じ。コミットなし）。
- 変更（未ステージ）: `.env.example`、`Cargo.lock`、`Cargo.toml`、`README.md`、`docs/README.md`、`docs/phase-2.md`、`docs/phase-3-record.md`、`docs/roadmap.md`、`src/config/mod.rs`、`src/config/tests.rs`、`src/lib.rs`、`src/security/mod.rs`。`docs/phase-2.md`・`docs/phase-3-record.md` の変更は Phase 4 の作業の前からある。
- 未追跡: `docs/phase-4-research.md`、`docs/phase-4.md`、`docs/phase-4-record.md`、`src/security/external_token.rs`、`src/security/external_token/`、`src/transport/`。

## 4A のレビューへの引き継ぎ

### 重点

- 送信の許可（`RateLimiter::acquire`）と 429 の記録（`on_429`）の排他区間、時刻の取得位置、ロックの順序（表 → `bucket`）、`await` をまたぐロックがないこと。
- `get` の試行ループの戻り値の表（3.1 節）との一致。特に、再試行の送信許可を得られなかった場合に前の試行の結果を返す経路。
- 本文の 3 つのバイト数と `BodyBudget` の一致（F-3）。
- 分類の判定順と source chain の走査。
- [設計判断](#4a-の設計判断と根拠) と [報告事項](#4a-の仕様との照合で見つかった事項報告) A-1〜A-3。

### 読む順

1. `src/transport/mod.rs`（型と `get` の試行ループ）
2. `src/transport/rate_limit.rs`（GCRA、クールダウン、送信の許可、回収）
3. `src/transport/retry.rs`（`Retry-After` と再試行の判定）
4. `src/transport/client.rs`（Client の構成、ヘッダー、本文の読み取り）
5. `src/transport/classify.rs`（エラーの分類）
6. `src/transport/error.rs`（コード）
7. `src/security/external_token.rs`、`src/config/mod.rs`
8. 試験: `src/transport/rate_limit/tests.rs`、`src/transport/tests.rs`、`src/transport/test_support.rs`

## 4A の独立レビューへの対応

2026-12-11 の独立レビューの指摘（Critical 0、High 1、Medium 2、Low 3）に、ユーザーの指示で全件対応した。Phase 4B 以降には進んでいない。承認済みの設計判断、Domain・Storage の契約、DB スキーマ・Migration、依存関係は変えていない（`Cargo.toml`・`Cargo.lock` の差分は初回の検証の時点と同じ）。`serve` への組み込みはしていない。実 Todoist への通信はしていない。

### 指摘と対応

| ID | 指摘の要旨 | 対応 | 結果 |
| --- | --- | --- | --- |
| H1 | 試行の期限が相対時間で、reqwest のタイマーは `send` の中の URL の変換の後に始まる。`timeout_at` は内側を先にポーリングし、期限の後の成功を返し得る | 試行の期限を許可の直後に絶対時刻 `attempt_deadline` として決め、要求の組み立ての後に再確認する（過ぎていれば `send` を呼ばず、`attempts` を増やさず、トークンを返さない）。`send` の Future と本文の各チャンクを、同じ時刻で `deadline::before`（ポーリングの前と完了時に確認）で打ち切る。2xx の本文の完了の後にも同期的に確認する | 対応済み |
| M1 | 期限・キャンセルの試験が不足。許可の数で送信の開始を推定している | 組み立て中の期限切れ、Resolver の呼び出しを同期点にした破棄、ヘッダーと本文の一部の後の破棄の試験を追加。通信枠・順番・状態の参照の解放、`BodyBudget`・トークンが返らないこと、同じ Connection の後続の要求が進むことを確認する | 対応済み |
| M2 | 並行の試験が時間差・反復の譲りに依存し、回帰で止まり得る | 503 と 429 の競合を通知で順序づけた。FIFO などの試験は、要求を 1 回ポーリングして待ちの登録（`Pending`）を確かめてから次を始める。`wait_for_requests` などの待機と子プロセスに試験用の期限を設けた。反復実行した | 対応済み |
| L1 | 数値として解析できても `Instant` に加算できない `Retry-After` が `Seconds` と記録され、クールダウン（`UntilRestart`）と食い違う | `RetryAfter::parse` に受信時刻を渡し、加算できなければ `Unrepresentable` とする。記録時刻からの加算や `+ τ` で溢れた場合も `on_429` が知らせ、記録を `Unrepresentable` にそろえる。`UntilRestart` は 429 だけ | 対応済み |
| L2 | 429 の記録より前にログを出している | ステータスと `Retry-After` を取り出した直後、ログより前に `on_429` を呼ぶ。排他区間にはログも `await` もない。記録は短縮しない（既存の `later`・`max`）。通信枠の返却と再試行の判定は記録とログの後 | 対応済み |
| L3 | 秘密情報の試験が本番のフィルターを使っていない。Proxy の試験に `NO_PROXY` の影響と対照経路がない | 本番のフィルター（`cli::log_targets`）を使う試験を追加し、全ターゲットを捕捉する既存の試験は維持した。Proxy の試験の子プロセスから `NO_PROXY`・`no_proxy`・`REQUEST_METHOD` を除き、reqwest の既定の Client が試験用の Proxy に届く対照経路（HTTP と HTTPS の CONNECT）を加えた | 対応済み |

### 絶対期限の管理と保証範囲

- **管理**: 許可（`RateLimiter::acquire`）の直後に `granted_at` を取り、`attempt_deadline = min(granted_at + 30 秒, deadline)` を決める（`deadline::attempt_deadline`。`granted_at >= deadline` なら送らない）。URL の複製と `Authorization` の設定の後に `Instant::now() >= attempt_deadline` を確かめ、過ぎていれば `send` を呼ばない。過ぎていなければ `attempts` を増やして `send` を呼び、その Future を `deadline::before(attempt_deadline, …)` で待つ。本文の各 `chunk()` も同じ `attempt_deadline` で待つ。
- **reqwest のタイマー**: 承認済みの 3.2 節どおり `RequestBuilder::timeout` も設定する。値は `attempt_deadline − granted_at` で、タイマーは `send` の中で許可より後に始まるため、IE の期限より先には切れない。試行を打ち切るのは IE の `attempt_deadline` である。
- **`before`**: ポーリングの前に期限を確かめ、過ぎていれば内側をポーリングしない。内側が完了したらもう一度確かめ、期限の後なら結果を捨てる（R2 で、捨てずに `Late` として記録に使う形に改めた。[R2 への対応](#4a-の独立再レビュー-r2-への対応)）。どちらも `transport.timeout` になり、再試行の判定（期限を超えるため `DeadlineExceeded(Backoff)`）に進む。`tokio::time::timeout_at` は内側を先にポーリングするため使わない（単体試験で事実を確認した）。
- **保証する範囲**: 期限の後に `send` を呼ばない。`send` と本文の読み取りを期限の後にポーリングしない。期限の後に得た応答・本文を成功にしない。消費済みのトークンと `BodyBudget` は返さない。（R2-L1 で、確認の時点の条件として正確にした。確認と呼び出しは不可分ではない。[R2 への対応](#保証範囲と残存リスクr2)）
- **保証しない範囲**: 1 回のポーリングの中の同期処理（reqwest の URL の変換、Resolver の呼び出し）は中断できず、超過はその長さに限られる。既定の Resolver の `getaddrinfo` はブロッキングスレッドで実行され、破棄の後も続く。カーネルのバッファ、接続を閉じる時期、サーバー側の処理は観測の対象である。

### 変更したファイル・型・関数（対応分）

| ファイル | 変更 |
| --- | --- |
| `src/transport/deadline.rs`・`deadline/tests.rs`（新規） | `attempt_deadline`、`before`、`Expired`。単体試験 6 件 |
| `src/transport/mod.rs` | 試行ループ: 絶対期限、組み立ての後の再確認、`before` による送信、429 の記録をログの前へ、`Retry-After` の正規化、2xx の完了の後の確認。`attempt_timeout` を削除。`BodyBudget::charge`（格納した分を減らす。試験では計上を通知する）。`cfg(test)` の組み立ての後のフック |
| `src/transport/client.rs` | `read_body` に `attempt_deadline` を渡し、各チャンクを `before` で待つ。期限切れは `Failed(Timeout)` |
| `src/transport/retry.rs` | `RetryAfter::parse(headers, received, received_at)`。加算できない値を `Unrepresentable` にする |
| `src/transport/rate_limit.rs` | `on_429`・`record_429` が、表せない待機時間を `false` で知らせる。`cfg(test)` の `idle`・`cooling_down` |
| `src/transport/test_support.rs` | `Reply::Gate`、`SignallingResolver`、`bounded`・`eventually`（試験の待機の期限 20 秒）、`wait_for_requests` の期限、子プロセスの期限（180 秒、自分が起動した子だけを `kill`）と環境変数の除去（`run_child`・`is_child`） |
| `src/transport/tests.rs`・`rate_limit/tests.rs`・`retry/tests.rs` | 下の試験 |
| `src/cli/mod.rs` | `log_targets` の切り出し（動作は同じ） |

### 設計判断（対応分）

| 判断 | 根拠 |
| --- | --- |
| 組み立ての後の再確認は reqwest の `send` の呼び出しの前に置き、`send` の中の URL の変換は `before` のポーリング前の確認で扱う | 承認済みの定義（3.11 節、F-2）は「`attempts` は `RequestBuilder::send` の呼び出しの回数」。`send` を呼んでから数えない形にすると定義が変わる。`send` の中で期限を過ぎた場合は、3.7.7 節の「`send` の呼び出しの後、要求の書き込み前に試行のタイムアウトに達した」（`attempts` は増えるが、サーバーには届かない）に当たる |
| reqwest の `timeout` は残し、値を `attempt_deadline − granted_at` とする | 承認済みの 3.2 節の設定を変えない。許可より後に始まるため IE の期限より先に切れず、分類の結果が IE の期限と一致する |
| 期限の後の結果は `transport.timeout` とする | reqwest の試行のタイムアウトと同じ分類（3.5 節）。新しいコードを増やさない |
| 2xx の本文の完了の後に同期的に期限を確かめる | `before` の確認から返却までに `await` はないが、期限の後に成功を返さないことを返却の直前でも保つ |
| `Unrepresentable` への正規化は全ステータスに適用し、`UntilRestart` は 429 だけ | 記録（`AttemptReport`・ログ）と再試行の判定（`WaitTooLong`）を一致させる。クールダウンは 429 だけが記録する（承認済み） |
| 試験の観測のための `cfg(test)` のフック（組み立ての後の関数、`BodyBudget` の計上の通知、`idle`・`cooling_down`）を製品のコードに置く | 時間差に頼らず、送信の開始・本文の途中・状態の解放を同期点として観測する（M1・M2）。本番のビルドには含まれない |
| 本番のログのフィルターを `cli::log_targets` に切り出す | 試験が本番と同じフィルターの値を使うため。`init_logging` の動作は変えない |

### 追加・変更した試験と検出する契約違反

| 試験 | 検出する違反 |
| --- | --- |
| `deadline::tests::timeout_at_returns_a_result_that_arrives_after_the_deadline` | 事実の確認: `timeout_at` は期限の後の結果を返す（`before` が必要な理由） |
| `deadline::tests::before_drops_a_result_that_arrives_after_the_deadline`・`before_does_not_poll_a_future_whose_deadline_has_passed`・`before_ends_exactly_at_the_deadline`・`before_returns_a_result_that_arrives_in_time` | 期限の後の成功、期限の後のポーリング、期限ちょうどの扱いの誤り |
| `deadline::tests::the_attempt_deadline_is_the_earlier_of_30_seconds_and_the_fetch_deadline` | 試行の期限の計算の誤り、残り時間ゼロでの送信、溢れでの panic |
| `a_request_built_after_the_deadline_is_not_sent` | 組み立て中に期限を過ぎた要求の送信（Resolver が呼ばれる）、`attempts` の増加、トークンの返却、通信枠・順番・状態の解放漏れ（H1・M1） |
| `slow_construction_cannot_extend_the_attempt`（応答なし、期限の後の 200、本文の停滞） | 相対タイマーの開始のずれによる期限の延長、期限の後の成功（H1） |
| `a_long_url_cannot_extend_the_attempt` | 最大長（65,534 バイト）の合成 URL と通知する Resolver で、送信が始まり、期限で終わること（H1）。この長さの変換は数ミリ秒のため、遅い組み立ての再現は上のフックの試験が担う |
| `dropping_a_fetch_after_send_keeps_the_token_spent`（書き換え） | Resolver の呼び出しを同期点にした破棄で、通信枠・順番・状態の解放漏れ、トークンの返却、後続の要求の停止（M1） |
| `dropping_a_fetch_mid_body_keeps_what_it_spent` | ヘッダーと本文 10 バイトの格納の後の破棄で、`BodyBudget`・トークンの返却、解放漏れ、後続の要求の停止（M1） |
| `dropping_a_fetch_in_flight_frees_its_permit_and_turn_at_once`（強化） | 状態の参照と順番の解放漏れ（`idle`） |
| `a_retry_that_cannot_be_sent_returns_the_last_result`（書き換え） | 503 と 429 の順序を通知で固定し、時間差に依存しない（M2） |
| `rate_limit::tests::the_turn_is_first_in_first_out` ほか（`spawn_acquire`・`spawn_waiting`） | 待ちの登録を確かめてから次の要求を始める。FIFO の違反を確実に検出する（M2） |
| `retry::tests::a_wait_past_the_end_of_time_is_unrepresentable`、`delay_seconds`（`u64::MAX` 秒） | 加算できない値の `Seconds` としての記録、分類・クールダウン・再試行の判定の不一致（L1） |
| `unusable_retry_after_stops_at_once`（`18446744073709551615` を追加）、`an_unrepresentable_429_stops_the_connection_until_restart`（2 つの値） | 503 での `UntilRestart`、429 での記録と停止の不一致（L1） |
| `rate_limit::tests::overflows_stop_the_connection_instead_of_panicking`（強化） | 溢れの通知の誤り、既存のクールダウンの短縮 |
| `a_429_is_recorded_before_anything_is_logged`（子プロセス） | ログの時点でクールダウンが未記録、またはロック中のログ（ログの層が `try_lock` で確かめる）。通信枠の返却が記録の前（受信・記録のログでは通信枠を保持、打ち切りのログでは返却済み）。`u64::MAX` 秒の 429 のログ・報告・クールダウンの不一致（L2・L1） |
| `the_production_log_filter_keeps_only_ie_records`（子プロセス） | 本番のフィルターが hyper-util などのイベントや接続先（`127.0.0.1`）を出す、または IE のイベントを落とす。全ターゲットの捕捉には hyper-util と接続先が現れることを対照として確かめる（L3・A-2） |
| `proxy_settings_in_the_environment_are_ignored`（書き換え） | `NO_PROXY` などによる見かけの合格。対照の Client が Proxy に届く（`GET http://127.0.0.1:…`、`CONNECT 127.0.0.1:…`）こと、IE の試験用・本番の Client が直接接続し、Proxy が対照の 2 件以外を受けないこと（L3） |
| `secrets_never_reach_logs_errors_or_reports` | 変更なし（全ターゲットを TRACE で捕捉） |

### 欠陥の再導入による試験の確認

試験が違反を検出できることを、製品のコードに欠陥を一時的に入れて確かめた（スクリプトで適用し、実行の後に元に戻した。作業ツリーに残していない）。

| 入れた欠陥 | 失敗した試験 |
| --- | --- |
| 組み立ての後の再確認をしない | `a_request_built_after_the_deadline_is_not_sent` |
| `send` を `before` で待たない | `slow_construction_cannot_extend_the_attempt` |
| 本文のチャンクを `before` で待たない | `slow_construction_cannot_extend_the_attempt` |
| `before` を `timeout_at` と同じ順序にする | `deadline` の単体試験 3 件 |
| 429 の記録の前にログを出す | `a_429_is_recorded_before_anything_is_logged` |
| `Unrepresentable` への正規化をしない | `unusable_retry_after_stops_at_once` ほか |
| `no_proxy()` を外す | `proxy_settings_in_the_environment_are_ignored` |
| 本番のフィルターに `hyper_util` を加える | `the_production_log_filter_keeps_only_ie_records` |

初回の対応では、`send` を `before` で待たない欠陥が検出されなかった（本文の読み取りの確認が代わりに打ち切っていた）。応答のない場合を試験に加え、検出できることを確かめた。

### A-1〜A-3 の反映

| ID | 反映先 |
| --- | --- |
| A-1 | 詳細仕様 2.3 節（識別の試験の対象）と 10.2 節（エラーの分類）。応答の前・ヘッダーの途中の切断は `is_incomplete_message`、本文の `Content-Length` 不足は `UnexpectedEof` の `io::Error`。分類の結果（`connection_lost`、再試行）は変わらない |
| A-2 | 詳細仕様 8 章。hyper-util は `tracing` に直接、DEBUG・TRACE で接続先を記録し、本番のフィルターで除外される。10.2 節の秘密情報の行に本番のフィルターの試験を追加 |
| A-3 | 詳細仕様 2.3 節。base64 0.23.1 と 0.22.1 の推移依存による重複を記録し、統一しない |

### 再検証の結果

環境は初回と同じ（macOS 26.6.2 arm64、rustc・cargo 1.100.1、clippy 0.1.100、PostgreSQL 18.7 Homebrew。エージェントの Bash ツール）。対象は `phase-4/4a-transport` の作業ツリー（基点 `ccebd980d00fcdca6e02f917a42025be245b5faa`、未コミット）。

| コマンド | 結果 |
| --- | --- |
| `cargo fmt --all --check` | PASS |
| `cargo clippy --locked --all-targets -- -D warnings` | PASS |
| `cargo clippy --locked --all-targets --features postgres-tests -- -D warnings` | PASS |
| `cargo test --locked` | PASS（ライブラリ 182 件、CLI 11 件。ライブラリのうち 4 件は子プロセスでの再実行を含む） |
| `cargo test --locked --features postgres-tests --test postgres`（`IE_TEST_POSTGRES_BIN` に Homebrew の PostgreSQL 18.7） | PASS（140 件。回帰なし） |
| Transport の試験の反復（試験バイナリを `transport` で絞って実行。各回 90 件） | PASS: 単独 20 回、3 つ並行で 8 回（24 回）、6 つ並行で 2 回（12 回）。計 56 回すべて PASS。各回の所要時間は約 4.8 秒 |
| 独立レビューへの対応の再現試験（上の表） | PASS。欠陥の再導入では 8 件すべてを検出 |
| `cargo tree -d --locked` | PASS（重複は初回と同じ。hyper・rustls・tokio-rustls は各 1 版。base64 0.22.1・0.23.1 は A-3） |
| `git diff --check`、未追跡ファイルの行末空白 | PASS |

ライブラリの試験は 170 件から 182 件になった（Transport 78 件から 90 件。追加 13 件、`attempt_timeout` の単体試験 1 件を `deadline` の単体試験に置き換えて削除）。

### 未検証事項・残存リスク（対応分）

| 項目 | 結果 | 理由・予定 |
| --- | --- | --- |
| 3 OS の CI での新しい試験（子プロセス 4 件、`spawn_blocking` で Proxy を動かす試験を含む） | NOT RUN | push をしていない。コミットと push はユーザーの指示による |
| Windows での期限の試験の許容幅（期限 + 0.5 秒） | NOT RUN | 上の CI で確認する。初回の試験の許容幅（1 秒）より狭い。組み立てを 1 秒遅らせて延長（+1 秒）を検出するため |
| 独立レビューで合成した URL と Resolver そのものによる試験 | NOT RUN | 指示にレビューの試験のコードが含まれていなかった。同じ目的の試験（最大長の合成 URL と通知する Resolver、組み立てを遅らせるフック）を作成した。レビューのコードがあれば追加する |

- 1 回のポーリングの中の同期処理と、既定の Resolver の `getaddrinfo` は期限で中断できない（詳細仕様 3.4 節・13 章）。
- 期限の試験は実時間に依存する。組み立ての遅延 1 秒に対し、期限の超過の許容は 0.5 秒とした。
- `cfg(test)` のフックは製品のコードの中にある。本番のビルドには含まれないが、試験の観測点の追加・変更はレビューで確認する。

### Git の状態（レビュー対応の時点）

- ブランチ `phase-4/4a-transport`、HEAD `ccebd980d00fcdca6e02f917a42025be245b5faa`（コミットなし）。
- 変更（未ステージ）: `.env.example`、`Cargo.lock`、`Cargo.toml`、`README.md`、`docs/README.md`、`docs/phase-2.md`、`docs/phase-3-record.md`、`docs/roadmap.md`、`src/cli/mod.rs`、`src/config/mod.rs`、`src/config/tests.rs`、`src/lib.rs`、`src/security/mod.rs`。
- 未追跡: `docs/phase-4-research.md`、`docs/phase-4.md`、`docs/phase-4-record.md`、`src/security/external_token.rs`、`src/security/external_token/`、`src/transport/`（`deadline.rs`・`deadline/` を含む）。

### 再レビューへの引き継ぎ

1. `src/transport/deadline.rs`（`attempt_deadline`・`before`）
2. `src/transport/mod.rs` の試行ループ（許可の直後から本文の後の確認まで）
3. `src/transport/client.rs` の `read_body`
4. `src/transport/retry.rs` の `RetryAfter::parse` と `src/transport/rate_limit.rs` の `on_429`・`record_429`
5. 試験: `src/transport/deadline/tests.rs`、`src/transport/tests.rs` の上の表の試験、`src/transport/test_support.rs` の同期の部品

## 4A の独立再レビュー R2 への対応

2026-12-11 の独立再レビュー R2 では、前回の指摘 6 件のうち 5 件が RESOLVED、H1 が PARTIALLY RESOLVED とされ、新たに R2-H1・R2-M1・R2-L1 が指摘された。ユーザーの指示で全件に対応した。Phase 4A の完了承認と CI 候補化は保留。Phase 4B 以降には進んでいない。依存関係、既存の契約、Domain・Storage・Migration は変えていない。実アカウントへの通信、コミット・push・マージはしていない。

### 指摘と対応（R2）

| ID | 指摘の要旨 | 対応 | 結果 |
| --- | --- | --- | --- |
| R2-H1 | 内側の Future が応答を返した直後に期限をまたぐと、完了時の確認で応答ごと捨てられ、取得済みの 429 のクールダウン、`last_status`、`Retry-After` が失われる | `before` の結果を `InTime`・`Late`・`Expired` の 3 つにした。`Late` の応答は期限内と同じく記録し（429 ならログ・通信枠の返却・応答の破棄より前にクールダウンを記録）、成功とせず、本文を読まずに破棄し、試行のタイムアウトとして既存の再試行の条件に従う | 対応済み |
| R2-M1 | チャンクを得た後に期限切れを検出すると、そのチャンクの計数が契約と合わない | `Late` のチャンクは `body_bytes_read` に加え、格納・計上せず、それまでの格納分を保ち、タイムアウトとする。上限の判定より期限を優先する | 対応済み |
| R2-L1 | 「期限の後に `send` を呼ばない」などの保証は、確認と呼び出しが不可分でない以上、成り立たない | 詳細仕様 3.4 節・13 章と本記録の保証範囲を、確認の時点の条件として書き直した。OS によるスレッドの停止と、1 回のポーリングの中の同期処理を中断できないことを明記した | 対応済み |

### `deadline::before` の新しい契約と採用理由

```rust
pub(super) enum Timed<T> {
    InTime(T), // 完了し、完了を確かめた時点で期限内
    Late(T),   // 完了したが、完了を確かめた時点で期限を過ぎていた。記録に使い、成功にしない
    Expired,   // 完了の前に期限に達した。結果はない
}
pub(super) async fn before<F: Future>(deadline: Instant, future: F) -> Timed<F::Output>;
```

- 各ポーリングの前に期限を確かめ、達していれば内側をポーリングせず `Expired` を返す。内側が完了したら期限を確かめ、`InTime` か `Late` を返す。内側が起床を通知しなくても、自身のタイマーで期限に `Expired` を返す。
- **採用理由**:
  - 3 つの値が、レビューの示した 3 つの判断（始める・続けるか、取得済みをどう記録するか、成功として返すか）にそのまま対応する。
  - 列挙型の網羅的な `match` により、呼び出し側は取得済みの結果の扱いを必ず書く。旧来の `Result<T, Expired>` では、期限の後の結果が型の上で失われていた。
  - `Result<T, Expired>` に「遅れた」フラグを並べる形や、試行ループに 429 専用の例外を加える形は、取得済みの結果を無視する経路が残るため採らなかった。送信と本文の読み取りが同じ型を使い、契約を 1 か所で決められる。
  - 新しい依存も、`tokio::time::timeout_at` への依存もない。
- **期限の後に得たエラー**（`Late(Err)`）: 成功ではないため、期限内のエラーと同じく分類する。分類を `transport.timeout` に置き換えると、再試行の対象外の失敗（DNS、TLS など）を再試行し得るためである。reqwest の試行のタイムアウトは、分類でも `transport.timeout` になる。

### 期限をまたいだ応答・本文の処理フロー

> この節の期限の後の応答の再試行の判定（処理フローの 3、整合の表の期限の後の 429・200・404 の行、設計判断の 1・2 行目）は、R2 対応後の追加修正で改めた（期限内と同じ規則で、取得したステータスと `Retry-After` で決める）。[追加修正](#4a-の-r2-対応後の追加修正) を参照。

1. **送信**: `before(attempt_deadline, builder.send())`。
   - `InTime(Ok)`: 通常の処理。
   - `Late(Ok)`: 次の手順 2 へ（`late = true`）。
   - `InTime(Err)`・`Late(Err)`: 分類して、再試行の判定（`after_failure`）。
   - `Expired`: `transport.timeout` として再試行の判定。
2. **応答の記録**（期限内・期限の後で共通）: 受信時刻、ステータス、`Retry-After` を取り出し、`last_status` を記録する。429 なら、ここで `on_429` によりクールダウンを記録する（短縮・解除しない。表せなければ `Unrepresentable` にそろえる）。次に `retry_after` を記録し、ログを出す。
3. **期限の後の応答**: 応答を破棄し（本文は読まない）、通信枠を返し、`transport.timeout` として `after_failure` に進む。再試行は、対象であること、残りの試行、全体の期限（`retry::next`）、送信の許可の待ち（クールダウン、`acquire` の期限）に従う。
4. **本文**: 各チャンクを `before(attempt_deadline, response.chunk())` で待つ。
   - `InTime(Some)`: 上限を確かめて格納する。
   - `Late(Some)`: `body_bytes_read` に加え、上限を判定せず `Failed(Timeout)`。
   - `InTime(None)`: 完了。
   - `Late(None)`・`Expired`: `Failed(Timeout)`。
   - `Err`: 分類する。
5. **2xx の完了の後**: 返却の直前に期限を確かめ、過ぎていれば `transport.timeout` とする（格納済みの分は返さない）。

### エラー分類と試行の記録の整合

| 場合 | 結果 | `attempts` | `last_status`・`retry_after` | `stopped` | `body_bytes_read`・`stored`・`BodyBudget` | トークン・クールダウン |
| --- | --- | --- | --- | --- | --- | --- |
| 期限内の 429（再試行の余地なし） | `Ok(429, NotRead)` | 1 | 429・種類 | 再試行の判定の理由 | 0・0・不変 | 消費・記録 |
| 期限の後の 429、全体の期限も使い切り | `Err(timeout)` | 1 | 429・種類 | `DeadlineExceeded(Backoff)` | 0・0・不変 | 消費・記録 |
| 期限の後の 429、試行の期限だけ、クールダウンが全体の期限を超える | `Err(timeout)` | 1 | 429・種類 | `DeadlineExceeded(Cooldown)`（`UntilRestart` なら `CoolingDown`） | 0・0・不変 | 消費・記録。後続の取得も許可を得ない |
| 期限の後の 429、試行の期限だけ、クールダウンが全体の期限内 | 再試行の結果 | 2 以上 | 最後の応答 | 再試行の結果 | 再試行の分 | 試行ごとに消費・記録 |
| 期限の後の 200・404 | `Err(timeout)` | 1 | 200・404 | 全体の期限による | 0・0・不変 | 消費 |
| 期限の後のチャンク（2xx） | `Err(timeout)`（全体の期限内なら再試行） | 1 | 2xx | 再試行の判定による | 加える・不変・不変 | 消費 |
| 期限の後のチャンク（2xx 以外） | `Ok(状態, Unavailable)` | 1 | 状態 | なし | 加える・不変・不変 | 消費 |
| 期限の後のチャンクが上限も超える | 期限の後のチャンクと同じ（タイムアウト） | 1 | 2xx | 同上 | 加える・不変・不変 | 消費 |
| 結果のない期限切れ（`Expired`） | `Err(timeout)` | 1 | 前の応答 | 再試行の判定による | 不変 | 消費 |
| 送信前の確認で期限切れ | `Err(deadline_exceeded)` | 増えない | 前の応答 | `DeadlineExceeded(BeforeSend)` | 不変 | 消費（F-2） |

F-2（許可の数 ≧ `attempts` ≧ サーバーが観測した要求の数、消費済みのトークンは返さない）と F-3（`body_bytes_stored` ≦ `body_bytes_read`、`BodyBudget` は格納した分だけ減る）は、どの場合も成り立つ。

### 設計判断（R2）

| 判断 | 根拠 |
| --- | --- |
| 期限の後に得た応答は、ステータスにかかわらず試行のタイムアウト（再試行の対象）とする | 期限の後の結果は採用しない（成功にも最終の状態にもしない）。試行の結果を期限切れとし、再試行の可否は既存の条件（全体の期限、残りの試行、クールダウン）に任せる。期限の後の 404 も、全体の期限内なら再試行され得る |
| 期限の後の 429 の再試行の待機は、`Retry-After` ではなく、タイムアウトの既定の待機と送信の許可の待ち（記録したクールダウン）で決める | 試行の結果はタイムアウトで、`Retry-After` の効果はクールダウンとして送信の許可に反映される。このため、期限の後の 429 の打ち切り理由は、期限内の 429 と異なり得る（例: 不正な `Retry-After` は期限内なら `InvalidRetryAfter`、期限の後なら 60 秒のクールダウンによる `DeadlineExceeded(Cooldown)`）。クールダウンの記録は同じ |
| 期限の後のチャンクには上限を適用しない | 上限は格納し得るバイトの制限で、期限の後のチャンクは格納しない。分類を 1 つ（タイムアウト）に決め、計数・資源の解放を期限内の上限超過と同じ形にする |
| 3 か所の失敗の後の再試行の判定を `after_failure` にまとめた | 送信の失敗、期限の後の応答、2xx の本文の失敗で同じ判定（再試行の対象か、`retry::next`、打ち切り理由の記録）を使う。動作は変えていない |
| 期限をまたぐ完了の再現に、試験専用のスレッドごとの仕掛け（`deadline::late::arm`）を使う | 「内側が完了した直後に期限をまたぐ」は実時間では再現できない（確認との間は数マイクロ秒）。`before` の中、完了と確認の間で、期限の直後までスレッドを止める。`cfg(test)` だけで、スレッドごとのため並行の試験に影響しない。1 回で解除される |

### 追加・変更した試験（R2）

| 試験 | 検出する違反 |
| --- | --- |
| `deadline::tests::before_keeps_a_result_that_arrives_after_the_deadline_as_late`（旧 `before_drops_…`） | 期限の後の結果の消失、期限内としての扱い |
| `deadline::tests::the_timer_ends_a_future_that_never_wakes` | 起床を通知しない Future で期限を過ぎても終わらない、期限の後のポーリング |
| `deadline::tests::the_late_seam_crosses_the_deadline_once` | 試験の仕掛けが 1 回で解除されない、他のスレッドに漏れる |
| `deadline` の既存の単体試験（3 値に更新） | 期限ちょうどの扱い、期限の後のポーリング、`timeout_at` の事実 |
| `a_late_429_still_cools_the_connection_down`（`Retry-After` が有効・欠損・不正・表現範囲超過） | 期限の後の 429 のクールダウン・`last_status`・`retry_after` の消失、期限の後の成功、後続の取得への許可、資源の解放漏れ |
| `a_late_429_with_time_left_is_retried_after_its_cooldown` | 試行の期限だけの超過で再試行しない、クールダウンを待たない |
| `a_late_response_is_recorded_but_never_a_success`（200・404） | 期限の後の成功、ステータスの消失、本文の読み取り、全体の期限を使い切った後の再試行 |
| `the_attempt_deadline_and_the_fetch_deadline_are_distinct` | 試行の期限と全体の期限の混同 |
| `a_late_chunk_is_counted_as_read_only` | 期限の後のチャンクの格納・計上、`body_bytes_read` への不算入、既存の格納分の消失 |
| `a_late_chunk_over_a_limit_is_a_timeout`（1 応答の上限・累積の上限、期限の後と期限内） | 期限と上限が同時に成り立つ場合の分類・計数・解放の不一致 |
| `a_429_is_recorded_before_anything_is_logged`（期限の後の 429 を追加） | 期限の後の 429 で、ログ・通信枠の返却の後にクールダウンを記録する |

レビューが示した確認項目との対応:

| 項目 | 試験 |
| --- | --- |
| 期限内の 429 | `a_429_cools_the_connection_down_for_every_fetch`、`a_429_is_recorded_before_anything_is_logged` |
| 応答の取得の直後に期限をまたいだ 429 | `a_late_429_still_cools_the_connection_down`、`a_429_is_recorded_before_anything_is_logged` |
| 有効・欠損・不正・表現範囲超過の `Retry-After` の 429 | `a_late_429_still_cools_the_connection_down`（期限内は既存の試験） |
| 期限をまたいだ 429 の後、クールダウン中に許可を得ない | `a_late_429_still_cools_the_connection_down`（許可の数が 1 のまま） |
| 期限をまたいだ 200 が成功にならない | `a_late_response_is_recorded_but_never_a_success` |
| 期限をまたいだチャンクの読み取り・格納バイト数、部分本文の予算消費の維持 | `a_late_chunk_is_counted_as_read_only`、`a_late_chunk_over_a_limit_is_a_timeout`、`dropping_a_fetch_mid_body_keeps_what_it_spent` |
| 結果を取得せずに期限切れ | `stalls_end_by_the_deadline`、`before_ends_exactly_at_the_deadline`、`the_attempt_deadline_and_the_fetch_deadline_are_distinct` |
| 起床が通知されない場合のタイマーによる終了 | `the_timer_ends_a_future_that_never_wakes` |
| 試行の期限と全体の期限の区別 | `the_attempt_deadline_and_the_fetch_deadline_are_distinct`、`a_late_429_with_time_left_is_retried_after_its_cooldown`、`a_late_response_is_recorded_but_never_a_success` |
| キャンセル時の資源の解放 | `dropping_a_fetch_after_send_keeps_the_token_spent`、`dropping_a_fetch_mid_body_keeps_what_it_spent`、`dropping_a_fetch_in_flight_frees_its_permit_and_turn_at_once`、`dropping_a_waiting_acquire_frees_everything` |
| 以前の H1〜L3 の回帰 | 既存の試験すべてと、下の欠陥の再導入の A1〜E |

### 欠陥の再導入による試験の確認（R2）

製品のコードに欠陥を 1 つずつ一時的に入れ、試験が検出することを確かめた。スクリプトで適用し、実行の後に元に戻した（作業ツリーに残していない）。

| 入れた欠陥 | 失敗した試験 |
| --- | --- |
| R2a: 期限の後の応答を記録せずに捨てる（旧来の動作） | `a_late_429_still_cools_the_connection_down` |
| R2b: 期限の後の応答を期限内として扱う | `a_late_response_is_recorded_but_never_a_success` |
| R2c: 期限の後の 429 のクールダウンを記録しない | `a_late_429_still_cools_the_connection_down` |
| R2d: 期限の後のチャンクを格納する | `a_late_chunk_is_counted_as_read_only` |
| R2e: 期限の後のチャンクを `body_bytes_read` に加えない | `a_late_chunk_is_counted_as_read_only` |
| R2f: 期限より先に上限を判定する | `a_late_chunk_over_a_limit_is_a_timeout` |
| R2g: `before` が期限の後の完了を `InTime` とする | `deadline` の単体試験 2 件、期限の後の 429・応答・チャンクの試験、`a_429_is_recorded_before_anything_is_logged` ほか |
| R2h: 期限の後の応答の再試行の判定に、全体の期限を使わない | 検出されない（下記） |
| A1〜E（前回の 8 件。型の変更に合わせて適用の形を更新） | すべて検出（前回と同じ試験） |

- **R2h は等価な変異**: 再試行の判定が全体の期限を見なくても、次の送信の許可（`RateLimiter::acquire`）が `not_before >= deadline` で拒否し、打ち切り理由も同じ `DeadlineExceeded(Backoff)` になる。観測できる差は「再試行する」の `info` ログが 1 件増えることだけで、期限の後に新たな試行は始まらない。期限の確認が 2 層あることによる。（補足: 取得の結果と資源の消費では等価だが、ログには差がある。[B-1 の対応](#4a-の-b-1-の対応) を参照）
- R2g の 1 回目の実行で `secrets_never_reach_logs_errors_or_reports`（子プロセス）も失敗した。同じ欠陥での 2 回の再実行と、欠陥のないコードでの 56 回の反復では再現しなかった。負荷による一過性の失敗と見ているが、原因は特定していない（期限を扱わない試験で、期限は 5 秒）。（訂正: 試験の失敗ではなく、欠陥の再導入のスクリプトの集計の誤りと判断した。[B-1 の対応](#4a-の-b-1-の対応) を参照）

### 再検証の結果（R2）

環境は前回と同じ（macOS 26.6.2 arm64、rustc・cargo 1.100.1、clippy 0.1.100、PostgreSQL 18.7 Homebrew。エージェントの Bash ツール）。対象は `phase-4/4a-transport` の作業ツリー（基点 `ccebd980d00fcdca6e02f917a42025be245b5faa`、未コミット）。

| コマンド | 結果 |
| --- | --- |
| `cargo fmt --all --check` | PASS |
| `cargo clippy --locked --all-targets -- -D warnings` | PASS |
| `cargo clippy --locked --all-targets --features postgres-tests -- -D warnings` | PASS |
| `cargo test --locked` | PASS（ライブラリ 190 件、CLI 11 件。ライブラリのうち 4 件は子プロセスでの再実行を含む） |
| `cargo test --locked --features postgres-tests --test postgres` | PASS（140 件。回帰なし） |
| Transport の試験の反復（試験バイナリを `transport` で絞って実行。各回 98 件） | PASS: 単独 20 回、3 つ並行で 8 回（24 回）、6 つ並行で 2 回（12 回）。計 56 回すべて PASS。各回の所要時間は約 5.7 秒 |
| 欠陥の再導入 | R2a〜R2g と A1〜E を検出。R2h は等価な変異（上記） |
| `cargo tree -d --locked` | PASS（重複は前回と同じ。hyper・rustls・tokio-rustls は各 1 版、`ring` なし） |
| `git diff --check`、未追跡ファイルの行末空白・末尾 | PASS |

ライブラリの試験は 182 件から 190 件になった（Transport 90 件から 98 件。`deadline` の単体試験 2 件と結合試験 6 件を追加、1 件を改名）。

### 保証範囲と残存リスク（R2）

- **保証する範囲**: `send` の前の確認の時点で期限に達していれば `send` を呼ばない。ポーリングの前の確認の時点で期限に達していれば内側の Future をポーリングしない。完了の時点の確認で期限を過ぎていれば成功を返さない。取得済みの応答情報（ステータス、`Retry-After`、429 のクールダウン）と本文の計数は、上の契約どおりに記録する。消費済みのトークンと格納済みの `BodyBudget` は返さない。
- **保証しない範囲**: 確認と呼び出しは不可分ではなく、確認の後に OS がスレッドを止めれば、期限の後に `send` の呼び出しやポーリングが起き得る。期限の直後の通信を物理的に完全に禁止することはできない（その結果は成功にしない）。1 回のポーリングの中の同期処理は中断できない。既定の Resolver の `getaddrinfo` は破棄の後も続く。
- 期限をまたぐ完了は、試験の仕掛けでスレッドを止めて再現した。実際の OS のスケジューリングによる停止は決定的に再現できない。
- 期限の後の 429 の打ち切り理由は、期限内の 429 と異なり得る（設計判断を参照）。
- 試験は実時間に依存する（試行の期限 300 ミリ秒、全体の期限 0.5〜5 秒）。

### 未検証事項（R2）

| 項目 | 結果 | 理由・予定 |
| --- | --- | --- |
| 3 OS の CI | NOT RUN | push をしていない。CI 候補化はユーザーの指示で保留 |
| 独立再レビューで再現した試験のコードそのもの | NOT RUN | 指示に試験のコードが含まれていなかった。同じ場合（429 の取得の直後に期限をまたぐ）を、`deadline::late` の仕掛けで決定的な試験にした |

### Git の状態（R2 対応の時点）

- ブランチ `phase-4/4a-transport`、HEAD `ccebd980d00fcdca6e02f917a42025be245b5faa`（コミットなし）。
- 変更（未ステージ）: `.env.example`、`Cargo.lock`、`Cargo.toml`、`README.md`、`docs/README.md`、`docs/phase-2.md`、`docs/phase-3-record.md`、`docs/roadmap.md`、`src/cli/mod.rs`、`src/config/mod.rs`、`src/config/tests.rs`、`src/lib.rs`、`src/security/mod.rs`。
- 未追跡: `docs/phase-4-research.md`、`docs/phase-4.md`、`docs/phase-4-record.md`、`src/security/external_token.rs`、`src/security/external_token/`、`src/transport/`。
- R2 で変更したファイル: `src/transport/deadline.rs`・`deadline/tests.rs`、`src/transport/mod.rs`、`src/transport/client.rs`、`src/transport/test_support.rs`、`src/transport/tests.rs`、`docs/phase-4.md`、`docs/phase-4-record.md`、`docs/README.md`・`docs/roadmap.md`（状態の表示）。

### 再レビュー R3 への引き継ぎ

1. `src/transport/deadline.rs`（`Timed`、`before`、`late`）
2. `src/transport/mod.rs` の試行ループ（`Late` の応答の記録と打ち切り、`after_failure`）
3. `src/transport/client.rs` の `read_body`（`Late` のチャンク）
4. 試験: `src/transport/deadline/tests.rs`、`src/transport/tests.rs` の `a_late_*`・`the_attempt_deadline_and_the_fetch_deadline_are_distinct`・`split_body`

## 4A の R2 対応後の追加修正

2026-12-11 にユーザーが R2-H1・R2-M1・R2-L1 の修正方針、`Timed<T>` の採用、期限の保証の明確化を承認した。そのうえで、期限の後に得た HTTP 応答の再試行の判定と既存の契約との不整合（ステータスにかかわらずタイムアウトとして再試行し得た。不正な `Retry-After` の判定（P-4）を迂回し得た）の解消を指示した。承認済みの設計判断、依存関係、4B 以降、コミット・push・マージには触れていない。

### 指摘と対応（追加修正）

| 指示 | 対応 |
| --- | --- |
| 期限の後の応答は `transport.timeout` のまま、取得したステータスによる再試行の禁止を保つ | 再試行の可否を結果の分類から分け、`RetryBasis`（`Final`・`Failure`・`Status(RetryAfter)`）で表した。期限の後の 3xx・400・401・403・404 などは `Final`（再試行しない）、2xx は `Failure`（通常のタイムアウト）、429・500・502・503・504 は `Status`（`Retry-After` と通常の待機） |
| `Retry-After` の契約（P-4、60 秒超、表現範囲超過、全体の期限、Q-11、429 のクールダウン）を期限内・期限の後で保つ | 期限内の再試行の対象のステータスと、期限の後のすべての応答が、同じ `decide_retry`（`retry::next` を呼ぶ）を通る。クールダウンの記録は再試行の判定より前で、判定の結果にかかわらない |
| DNS・TLS の分類と再試行の禁止を変えない | 期限の後に得たエラーは分類どおり（R2 のまま）。`RetryBasis::of_failure` で再試行の対象外は `Final` |
| 最終のエラー・`last_status`・`retry_after`・`stopped` の意味の区別 | 詳細仕様 3.1 節に明記した（下記） |
| 打ち切り理由の優先順位 | 詳細仕様 3.6 節に `retry::next` の判定順として明記した（下記） |
| `after_failure` の共通化の確認 | `after_failure` を `decide_retry(basis)` に置き換え、送信の失敗、期限内の再試行の対象のステータス、期限の後の応答、2xx の本文の失敗の 4 か所がすべて同じ関数を通る。期限内・期限の後で条件が分かれる構造は、`RetryBasis::of_response` の 2xx の 1 行だけである |

### 再試行の判定の構造

```rust
pub(super) enum RetryBasis { Final, Failure, Status(RetryAfter) }  // retry.rs
RetryBasis::of_failure(kind)                       // 再試行の対象の失敗 → Failure、他 → Final
RetryBasis::of_response(status, retry_after, late) // 429・5xx → Status、期限の後の 2xx → Failure、他 → Final
fn decide_retry(connection, attempt, basis, at, deadline, limits, report) -> Option<Instant>  // mod.rs
```

- `decide_retry` は `Final` なら `None`。それ以外は `retry::next` に `Retry-After`（`Failure` は `Missing`）を渡し、再試行ならその時刻、打ち切りなら `stopped` を記録して `None` を返す。
- 取得の結果は `Previous`（`Status`・`Failed`）で表し、打ち切りのときは `Previous::outcome` を返す。期限の後の応答は `Failed(Timeout)`、期限内の再試行の対象のステータスは `Status`（`Ok(状態, NotRead)`）。

| 期限の後に得た応答 | 結果 | 再試行 | `stopped`（再試行しない場合） | 429 のクールダウン |
| --- | --- | --- | --- | --- |
| 2xx | `transport.timeout` | 通常の待機で再試行（残りの試行・全体の期限の範囲） | `AttemptsExhausted`・`DeadlineExceeded` など | — |
| 429 | `transport.timeout` | 期限内と同じ（`Retry-After` と通常の待機の大きい方。不正・重複は再試行しない） | 3.6 節の優先順位 | 記録する（判定の前、判定にかかわらない） |
| 500・502・503・504 | `transport.timeout` | 期限内と同じ（待機はその要求だけ、Q-11） | 3.6 節の優先順位 | 記録しない |
| 3xx、400・401・403・404、501 など | `transport.timeout` | しない | `None`（B-1。[B-1 の対応](#4a-の-b-1-の対応) で `NonRetryableStatus` に改めた） | — |
| DNS・TLS などのエラー | 分類どおり | しない | `None` | — |

### 記録の項目の意味

| 項目 | 意味 |
| --- | --- |
| 最終のエラー（`TransportError` のコード） | 最後の試行の結果。期限の後に得た応答は `transport.timeout` |
| `last_status` | 最後に取得した HTTP 応答のステータス（期限内・期限の後を問わない）。結果ではない |
| `retry_after` | その応答の `Retry-After` の種類（ない場合は `None`） |
| `stopped` | 再試行の対象になる結果を再試行しなかった理由。結果が再試行の対象でない場合（成功、再試行の対象外のステータス、DNS・TLS などの失敗）は `None`（[B-1 の対応](#4a-の-b-1-の対応) で、期限の後の再試行の対象外のステータスを `NonRetryableStatus` に改めた） |

### 打ち切り理由の優先順位

`retry::next` の判定順で、最初に当てはまるものを `stopped` に記録する。期限内・期限の後で同じで、どれでも再試行せず、取得済みの `last_status`・`retry_after` と 429 のクールダウンは失わない。

1. 試行の回数を使い切った: `AttemptsExhausted`
2. `Retry-After` が `Invalid`（不正・曖昧・重複）: `InvalidRetryAfter`。`Unrepresentable`: `WaitTooLong`
3. 待機が 60 秒を超える: `WaitTooLong`
4. `受信時刻 + 待機` が表現できない: `WaitTooLong`
5. `受信時刻 + 待機` が全体の期限以降: `DeadlineExceeded(Backoff)`

再試行を決めた後に送信の許可を得られない場合は、その理由（`DeadlineExceeded(Cooldown)`、`CoolingDown` など）。

### 報告事項 B-1

期限の後に得た、再試行の対象外のステータスの応答で終わった取得は、`Err(transport.timeout)` で `stopped = None` とした。詳細仕様 7.3 節の「再試行対象のコードで終わった `Err` は、再試行しなかった理由を `report.stopped` に持つ」と、3.1 節の表の「最後の試行が通信の失敗で、再試行しない → `stopped` に理由」に、文言上は当てはまらない。再試行しない理由はステータスで、既存の 6 つの `StopReason` に該当がない。

- (a) 現在の実装のまま、7.3 節に「期限の後に得た応答で、ステータスが再試行の対象外なら `stopped = None`（理由は `last_status`）」を書き加える。
- (b) `StopReason` に値を加える（公開の列挙型の変更で、承認が必要）。

追加修正の指示（`stopped` の意味の区別）に沿って (a) の形で実装し、7.3 節の文言は変えずに詳細仕様 14 章に B-1 として記録した。ユーザーの判断を待つ。→ ユーザーは (b) を採用した（[B-1 の対応](#4a-の-b-1-の対応)）。

### 追加・変更した試験（追加修正）

| 試験 | 検出する違反 |
| --- | --- |
| `late_retryable_statuses_follow_their_retry_after`（429・500・502・503・504 × 正常・欠損・不正・重複・60 秒超・表現範囲超過の 30 通り。全体の期限 5 秒、試行の期限 200 ミリ秒、残り 2 試行。ステータスごとに別のスレッドで実行） | 期限の後の応答で `Retry-After` の判定を迂回する（不正・重複・60 秒超・表現範囲超過で再試行する）、有効な `Retry-After`（1 秒）より早く再試行する、`last_status`・`retry_after`・`stopped` の不一致、5xx でクールダウンを記録する、429 で記録しない、別の取得に 429 のクールダウンが適用されない、不正な `Retry-After` の 429 でクールダウンの終了後に再試行する |
| `late_final_statuses_are_not_retried`（301・302・400・401・403・404・501。`Retry-After: 1` 付き） | 期限の後の再試行の対象外のステータスを再試行する、401 の `Retry-After` を使う、`stopped` の誤り |
| `a_late_success_is_retried_as_a_timeout` | 期限の後の 200 を再試行しない、成功として返す |
| `late_dns_and_tls_errors_are_not_retried` | 期限の後の DNS・TLS のエラーを `transport.timeout` に置き換えて再試行する |
| `a_late_429_still_cools_the_connection_down`（期待値の更新） | 期限の後の 429 の打ち切り理由が `Retry-After` の判定どおり（30 秒は `DeadlineExceeded(Backoff)`、不正は `InvalidRetryAfter`、表現範囲超過は `WaitTooLong`、欠損は 60 秒のクールダウンで `DeadlineExceeded(Cooldown)`） |
| `a_late_response_is_recorded_but_never_a_success`（期待値の更新） | 全体の期限を使い切った 200 は `DeadlineExceeded(Backoff)`、404 は `stopped = None` |
| `a_late_429_with_time_left_is_retried_after_its_cooldown`（期待値の更新） | `Retry-After` の 1 秒より早く再試行する |

既存の期限の境界・本文の計数・キャンセルの試験はすべて通る（下の再検証）。

### 欠陥の再導入による試験の確認（追加修正）

製品のコードに欠陥を 1 つずつ一時的に入れて試験を実行し、元に戻した（作業ツリーに残していない）。

| 入れた欠陥 | 失敗した試験 |
| --- | --- |
| F1: 期限の後の応答はステータスにかかわらず `Failure`（R2 の動作） | `late_final_statuses_are_not_retried`、`late_retryable_statuses_follow_their_retry_after`、`a_late_429_still_cools_the_connection_down`、`a_late_response_is_recorded_but_never_a_success` |
| F2: 期限の後の 429・5xx の `Retry-After` を使わない | `late_retryable_statuses_follow_their_retry_after`、`a_late_429_still_cools_the_connection_down` |
| F3: 期限の後の 2xx を再試行しない | `a_late_success_is_retried_as_a_timeout` |
| F4: 期限の後のエラーを `transport.timeout` に置き換える | `late_dns_and_tls_errors_are_not_retried` |
| R2a〜R2g、A1〜E（前回までの欠陥） | すべて検出 |
| R2h: `decide_retry` が全体の期限を使わない | 検出されない（等価な変異。下記） |

### R2h を等価な変異と判断する根拠

欠陥 R2h は、`decide_retry` から `retry::next` に渡す全体の期限を `deadline + 10 秒` にするものである。`retry::next` の判定のうち、全体の期限を使うのは最後の `not_before >= deadline` の比較だけで、その前の判定（試行の回数、`Retry-After`、60 秒、表現の溢れ）は期限に依存しない。したがって結果が変わるのは、`deadline <= not_before < deadline + 10 秒` の場合だけである。

- 欠陥のないコード: `Stop(DeadlineExceeded(Backoff))` → `stopped = DeadlineExceeded(Backoff)`、結果は `Previous::outcome`（期限の後の応答・失敗なら `Err(kind)`、期限内のステータスなら `Ok(状態, NotRead)`）。
- 欠陥のあるコード: `Retry(not_before)` → `info` の「再試行する」のログ → 次の `RateLimiter::acquire` が最初に `not_before >= deadline` を確かめ（`rate_limit.rs` の `acquire` の (0)。待機もトークンの消費もしない）、`Refusal::Deadline(Stage::Backoff)` を返す → `stopped = refusal.stop_reason()` = `DeadlineExceeded(Backoff)`、結果は `give_up(previous)` = 同じ `Previous::outcome`。
- 違いは `info` のログ 1 件だけで、試行の回数、トークン、送信、結果、`stopped`、`last_status`、所要時間は同じである。（訂正: ログは 1 件増えるのではなく置き換わる。[B-1 の対応](#4a-の-b-1-の対応) を参照）期限の確認が `retry::next` と `acquire` の 2 層にあるため、片方を外しても契約は破れない。
- 実測: R2h を入れた状態で Transport の試験の全体（102 件。期限内・期限の後の両方の経路を含む）がすべて通った。

### 秘密情報の試験の一過性の失敗（R2 で報告）の調査

- 利用可能なログはなかった。R2 の欠陥の再導入のスクリプトは失敗した試験の名前だけを出力し、出力の全体を保存していなかった。
- 同じ欠陥（R2g）で、その後 8 回（R2 で 2 回、追加修正で欠陥の再導入の一覧の 1 回と、出力の全体を保存した 5 回）実行し、秘密情報の試験はすべて通った。保存した 5 回で失敗したのは、R2g で失敗すべき子プロセスの試験（`a_429_is_recorded_before_anything_is_logged`）だけだった。（訂正: これは出力の最初の `test result` 行（子プロセスの出力）だけを見た誤り。実際の失敗は各回 9 件で、R2g で失敗すべき試験だけだった。[B-1 の対応](#4a-の-b-1-の対応) を参照）
- 欠陥のないコードでは、R2 の 56 回と追加修正の 56 回の反復（並行を含む）で一度も失敗していない。
- 原因は特定できていない。期限を扱わない試験（全体の期限 5 秒）で、R2g の欠陥の影響を受ける経路は通らないため、負荷による一過性の失敗の可能性が高いと見ているが、確証はない。以後の欠陥の再導入では出力の全体を保存する。（訂正: 原因は欠陥の再導入のスクリプトの集計の誤りと判断した。[B-1 の対応](#4a-の-b-1-の対応) を参照）

### 再検証の結果（追加修正）

環境は前回と同じ（macOS 26.6.2 arm64、rustc・cargo 1.100.1、clippy 0.1.100、PostgreSQL 18.7 Homebrew。エージェントの Bash ツール）。対象は `phase-4/4a-transport` の作業ツリー（基点 `ccebd980d00fcdca6e02f917a42025be245b5faa`、未コミット）。

| コマンド | 結果 |
| --- | --- |
| `cargo fmt --all --check` | PASS |
| `cargo clippy --locked --all-targets -- -D warnings` | PASS（1 回目は試験の型の複雑さ `type_complexity` で FAIL。表の型を構造体 `LateCase` にして PASS） |
| `cargo clippy --locked --all-targets --features postgres-tests -- -D warnings` | PASS |
| `cargo test --locked` | PASS（ライブラリ 194 件、CLI 11 件。ライブラリのうち 4 件は子プロセスでの再実行を含む） |
| `cargo test --locked --features postgres-tests --test postgres` | PASS（140 件） |
| Transport の試験の反復（試験バイナリを `transport` で絞って実行。各回 102 件） | PASS: 単独 20 回、3 つ並行で 8 回（24 回）、6 つ並行で 2 回（12 回）。計 56 回すべて PASS。各回の所要時間は約 6.1 秒 |
| 欠陥の再導入 | F1〜F4、R2a〜R2g、A1〜E を検出。R2h は等価な変異 |
| `cargo tree -d --locked` | PASS（重複は前回と同じ。`ring` なし） |
| `git diff --check`、未追跡ファイルの行末空白・末尾 | PASS |

ライブラリの試験は 190 件から 194 件になった（Transport 98 件から 102 件）。

### 残存リスク・未検証事項（追加修正）

- B-1 は確認待ちで、7.3 節の文言と実装の `stopped = None` が食い違ったままである。（→ [B-1 の対応](#4a-の-b-1-の対応) で解消）
- 期限の後の 2xx は再試行の対象で、期限内には起きない再試行が生じる（全体の期限と残りの試行の範囲）。
- 期限の後の応答の試験は、試験の仕掛け（`deadline::late`）でスレッドを止めて再現した。
- 3 OS の CI は NOT RUN（push をしていない。CI 候補化はユーザーの指示で保留）。

### Git の状態（追加修正の時点）

- ブランチ `phase-4/4a-transport`、HEAD `ccebd980d00fcdca6e02f917a42025be245b5faa`（コミットなし）。追跡・未追跡のファイルの一覧は R2 の時点と同じ。
- 追加修正で変更したファイル: `src/transport/retry.rs`（`RetryBasis`）、`src/transport/mod.rs`（`decide_retry`、`Previous::outcome`、応答の後の判定の統一）、`src/transport/tests.rs`、`docs/phase-4.md`（3.1・3.3・3.4・3.6・10.2 節、14 章、16.C）、`docs/phase-4-record.md`。

## 4A の B-1 の対応

2026-12-11 にユーザーが B-1 に選択肢 (b) を採用した。`StopReason::NonRetryableStatus` を追加し、期限の後に得た再試行の対象外の HTTP ステータスで取得が `transport.timeout` で終わる場合に設定する。`RetryBasis` と `decide_retry` による判定の共通化は保った。ほかの設計変更、依存関係、4B 以降、コミット・push・マージには触れていない。

### 変更（B-1）

| 指示 | 対応 |
| --- | --- |
| `StopReason::NonRetryableStatus` の追加 | `src/transport/mod.rs` の公開の列挙型に追加した。値は 7 つになった（詳細仕様 7.2 節） |
| 期限の後の再試行の対象外のステータスで `transport.timeout` で終わる場合に設定 | `RetryBasis` に `FinalStatus` を加え、`of_response` は 2xx 以外の再試行の対象外のステータスを `FinalStatus` にした。`decide_retry` は `FinalStatus` を `Stop(NonRetryableStatus)` とし、試行の回数・`Retry-After`・期限を判定しない |
| 期限内の通常の最終応答を変えない | 期限内の `FinalStatus` は `decide_retry` を通らない（応答の後の判定に入るのは「期限の後」か「再試行の対象のステータス」だけ）。結果は `Ok`、`stopped = None` のまま |
| DNS・TLS のエラーを変えない | `RetryBasis::of_failure` は変えていない。再試行の対象外の失敗は `Final`（`stopped = None`） |
| `last_status`・`retry_after`・`attempts` の契約の維持 | 記録の順序は変えていない（ステータス・`Retry-After` の記録と 429 のクールダウンは判定の前。`attempts` は `send` の回数） |
| 判定の共通化の維持 | 送信の失敗、期限内の再試行の対象のステータス、期限の後の応答、2xx の本文の失敗の 4 か所が、引き続き `decide_retry` だけを通る |

```rust
pub(super) enum RetryBasis { Final, FinalStatus, Failure, Status(RetryAfter) }  // retry.rs
RetryBasis::of_response(status, retry_after, late)
    // 429・500・502・503・504 → Status、2xx 以外 → FinalStatus、期限の後の 2xx → Failure、期限内の 2xx → Final
fn decide_retry(..) -> Option<Instant>  // mod.rs
    // Final → None（理由なし）、FinalStatus → Stop(NonRetryableStatus)、Failure・Status → retry::next
```

| 期限の後に得た応答 | 結果 | 再試行 | `stopped`（再試行しない場合） |
| --- | --- | --- | --- |
| 2xx | `transport.timeout` | 通常のタイムアウトとして再試行し得る | `AttemptsExhausted`・`DeadlineExceeded` など |
| 429・500・502・503・504 | `transport.timeout` | 期限内と同じ（`Retry-After`） | 詳細仕様 3.6 節の優先順位 |
| 3xx、400・401・403・404、501 など | `transport.timeout` | しない | `NonRetryableStatus` |
| DNS・TLS などのエラー | 分類どおり | しない | `None` |

期限内の 3xx・4xx などは最終応答（`Ok`、`stopped = None`）のままである。

記録の項目の意味（詳細仕様 3.1 節）のうち、`stopped` を次のとおり改めた。最終のエラー、`last_status`、`retry_after` の意味は変えていない。

- 再試行の対象になる結果を再試行しなかった場合: 詳細仕様 3.6 節・3.7.3 節の理由。
- 期限の後に得た再試行の対象外のステータスで `transport.timeout` として終わった場合: `NonRetryableStatus`。理由のステータスは `last_status` にある。
- 期限内の最終応答と、再試行の対象外の通信の失敗: `None`。

打ち切り理由の優先順位（詳細仕様 3.6 節）は、先頭に「0. 期限の後の再試行の対象外のステータス: `NonRetryableStatus`」を加えた。この場合は試行の回数・`Retry-After`・期限を判定しない。例えば、最後の試行で期限の後に 404 を得た場合は、`AttemptsExhausted` ではなく `NonRetryableStatus` である。1〜5（`retry::next` の判定順）は変えていない。

### 試験（B-1）

| 試験 | 変更 |
| --- | --- |
| `late_final_statuses_are_not_retried` | 期待値を `stopped = NonRetryableStatus` に更新した（301・302・400・401・403・404・501。`last_status`・`retry_after`・`attempts = 1`・送信 1 回・許可 1 回は従来どおり確認） |
| `a_late_response_is_recorded_but_never_a_success` | 404 の期待値を `stopped = NonRetryableStatus` に更新した（200 は `DeadlineExceeded(Backoff)` のまま） |
| `final_statuses_get_one_attempt`（変更なし） | 期限内の 200・204・301・400・401・403・404・409・501 が `stopped = None` のままであることを確認する（回帰の防止） |

試験の件数は変わらない（ライブラリ 194 件、Transport 102 件）。

### 欠陥の再導入による試験の確認（B-1）

製品のコードに欠陥を 1 つずつ一時的に入れて Transport の試験を実行し、元に戻した（作業ツリーに残していない）。今回から、各回の出力の全体を保存し、失敗した試験は libtest の最後の `failures:` の一覧から数える（次の「集計の誤り」を参照）。前回までの欠陥もすべて、現在のコードに当てて再実行した。

| 入れた欠陥 | 失敗した試験 |
| --- | --- |
| B1a: 期限の後の再試行の対象外のステータスで理由を記録しない（`FinalStatus` → `None`） | `a_late_response_is_recorded_but_never_a_success`、`late_final_statuses_are_not_retried` |
| B1b: 期限内の再試行の対象外のステータスにも理由を記録する（期限内の `FinalStatus` も `decide_retry` に通す） | `final_statuses_get_one_attempt`、`redirects_are_returned_not_followed`、`body_limits_hold_at_their_boundaries`、`the_resource_budget_spans_attempts_and_keeps_the_status` |
| F1: 期限の後の応答はステータスにかかわらず `Failure` | `a_late_429_still_cools_the_connection_down`、`a_late_response_is_recorded_but_never_a_success`、`late_final_statuses_are_not_retried`、`late_retryable_statuses_follow_their_retry_after` |
| F2: 期限の後の 429・5xx の `Retry-After` を使わない | `a_late_429_still_cools_the_connection_down`、`late_retryable_statuses_follow_their_retry_after` |
| F3: 期限の後の 2xx を再試行しない | `a_late_success_is_retried_as_a_timeout` |
| F4: 期限の後のエラーを `transport.timeout` に置き換える | `late_dns_and_tls_errors_are_not_retried` |
| R2a: 期限の後の応答を記録せずに捨てる | `a_late_429_still_cools_the_connection_down` |
| R2b: 期限の後の応答を成功にする | `a_late_response_is_recorded_but_never_a_success` |
| R2c: 期限の後の 429 のクールダウンを記録しない | `a_late_429_still_cools_the_connection_down` |
| R2d: 期限の後のチャンクを格納する | `a_late_chunk_is_counted_as_read_only` |
| R2e: 期限の後のチャンクを数えない | `a_late_chunk_is_counted_as_read_only` |
| R2f: 上限を期限より先に確かめる | `a_late_chunk_over_a_limit_is_a_timeout` |
| R2g: 期限の後の完了を期限内とする | `deadline::tests` の 2 件（`before_keeps_a_result_that_arrives_after_the_deadline_as_late`、`the_late_seam_crosses_the_deadline_once`）、`a_429_is_recorded_before_anything_is_logged`、`a_late_429_still_cools_the_connection_down`、`a_late_chunk_is_counted_as_read_only`、`a_late_chunk_over_a_limit_is_a_timeout`、`a_late_response_is_recorded_but_never_a_success`、`late_final_statuses_are_not_retried`、`late_retryable_statuses_follow_their_retry_after` |
| R2h: `decide_retry` が全体の期限を使わない（`deadline + 10 秒`） | なし（等価な変異。下記） |
| A1: 組み立て後の期限の確認なし | `a_request_built_after_the_deadline_is_not_sent` |
| A2: 送信を期限で区切らない | `slow_construction_cannot_extend_the_attempt` |
| A3: 本文を期限で区切らない | `slow_construction_cannot_extend_the_attempt` |
| A4: `before` を `timeout_at` と同じ意味にする | `deadline::tests` の 5 件 |
| B: 429 の記録の前にログを出す | `a_429_is_recorded_before_anything_is_logged` |
| C: L1 の正規化なし | `late_retryable_statuses_follow_their_retry_after`、`unusable_retry_after_stops_at_once` |
| D: Proxy を使う | `proxy_settings_in_the_environment_are_ignored` |
| E: 本番のフィルターが hyper_util を通す | `the_production_log_filter_keeps_only_ie_records` |

### R2h: 取得の結果・資源の消費では等価、ログには差がある

R2h（`decide_retry` が全体の期限を `deadline + 10 秒` として扱う）は、`deadline <= not_before < deadline + 10 秒` の場合にだけ判定が変わる。

| 観点 | 欠陥のないコード | R2h |
| --- | --- | --- |
| 再試行の判定 | `retry::next` が `Stop(DeadlineExceeded(Backoff))` | `retry::next` が `Retry(not_before)`。次の `RateLimiter::acquire` が最初の確認（`not_before >= deadline`）で、待機もトークンの消費もせずに `Refusal::Deadline(Stage::Backoff)` を返す |
| 取得の結果 | `Previous::outcome` | `give_up(previous)` = 同じ `Previous::outcome` |
| `stopped`・`attempts`・`last_status`・`retry_after` | `DeadlineExceeded(Backoff)`、ほかは同じ | 同じ |
| 資源の消費（送信、トークン、通信枠、待機） | なし | なし（拒否は通信枠・順番の取得より前） |
| ログ | `debug` の「not retrying the HTTP request」（`stopped = DeadlineExceeded(Backoff)` 付き） | その代わりに `info` の「retrying the HTTP request」（`wait_ms` 付き）。`acquire` の拒否はログを出さない |

- 取得の結果と資源の消費では等価で、試験では区別できない（R2h を入れた状態で Transport の試験 102 件がすべて通った）。
- ログには差がある。既定の `info` の出力では、欠陥のないコードは何も出さないが、R2h は送られない再試行について「再試行する」を出す。R2 の記録の「`info` ログが 1 件増える」は不正確で、正しくは `debug` の 1 件が `info` の 1 件に置き換わる。
- このログの差を検出する試験はない。期限の確認が `retry::next` と `acquire` の 2 層にあり、契約（送信しない、結果、記録）は片方でも守られるため、試験の追加は行っていない。

### 秘密情報の試験の「一過性の失敗」の原因（集計の誤り）

R2 で報告した `secrets_never_reach_logs_errors_or_reports` の 1 回の失敗は、試験の失敗ではなく、欠陥の再導入のスクリプトの集計の誤りと判断した。

- スクリプト（R2 の `run2.py`、追加修正の `run3.py`）は、`test ` で始まり `FAILED` で終わる行の 2 語目を、失敗した試験の名前としていた。
- libtest は試験を並行に実行し、子プロセスを使う試験などで `test X ... ` の後に別の試験の結果が続くことがある。そのとき 1 行が `test X ... test Y ... FAILED` となり、`Y` の失敗が `X` の名前で数えられる。
- 出力の全体を保存した R2g の 6 回（追加修正の 5 回と今回の 1 回）のうち 4 回に、`test transport::tests::secrets_never_reach_logs_errors_or_reports ... test transport::tests::a_late_response_is_recorded_but_never_a_success ... FAILED` の行があった。同じ回の後の行で、秘密情報の試験は `... ok` だった。libtest の最後の `failures:` の一覧では、6 回とも秘密情報の試験は含まれず、失敗は R2g で失敗すべき 9 件だけだった。
- 今回の B1a の初回の集計でも、同じ誤りで `proxy_settings_in_the_environment_are_ignored` が失敗と数えられた（出力では `ok`。`FAILED` は `a_late_response_is_recorded_but_never_a_success` のもの）。
- R2 の 1 回目の出力は保存されていないため、その回を直接確かめることはできない。ただし、同じ欠陥で同じ誤りが 6 回中 4 回起き、欠陥のないコードでの 112 回の反復と R2g での再実行で秘密情報の試験が一度も失敗していないことから、原因は集計の誤りと判断した。
- 対応: 失敗の集計を libtest の最後の `failures:` の一覧に改め、各回の出力の全体を保存した。上の表は、その方法で前回までの欠陥も含めて再実行した結果である。追加修正の時点の集計（行単位）は、R2a〜R2h・F1〜F4・A1〜E のすべてで今回の集計と一致した（その回は、交錯した行が `FAILED` で終わらなかった）。R2 の時点の表は当時のコードに対するもので、今回は再集計していない。
- 追加修正の記録の「保存した 5 回で失敗したのは `a_429_is_recorded_before_anything_is_logged` だけ」も誤りだった。出力の最初の `test result` 行（子プロセスの再実行の出力）を、親の結果と取り違えた。実際の失敗は各回 9 件である。

### 再検証の結果（B-1）

環境は前回と同じ（macOS 26.6.2 arm64、rustc・cargo 1.100.1、clippy 0.1.100、PostgreSQL 18.7 Homebrew。エージェントの Bash ツール）。対象は `phase-4/4a-transport` の作業ツリー（基点 `ccebd980d00fcdca6e02f917a42025be245b5faa`、未コミット）。手順は[開発・検証手順](development.md)に従った。

| コマンド | 結果 |
| --- | --- |
| `cargo build --locked --bin ie` | PASS |
| `cargo fmt --all --check` | PASS |
| `cargo clippy --locked --all-targets -- -D warnings` | PASS |
| `cargo clippy --locked --all-targets --features postgres-tests -- -D warnings` | PASS |
| `cargo test --locked` | PASS（ライブラリ 194 件、CLI 11 件。子プロセスでの再実行 4 回は件数に含めない） |
| `cargo test --locked --features postgres-tests --test postgres -- --nocapture` | PASS（140 件） |
| Transport の試験の反復（試験バイナリを `transport` で絞って実行。各回 102 件） | PASS: 単独 20 回、3 つ並行で 8 回（24 回）、6 つ並行で 2 回（12 回）。計 56 回すべて PASS（終了コードと `failures:` の一覧で確認）。各回の所要時間は 6.12〜6.25 秒 |
| 欠陥の再導入 | B1a・B1b、F1〜F4、R2a〜R2g、A1〜E を検出。R2h は結果・資源の消費で等価な変異 |
| `cargo tree -d --locked` | PASS（重複は前回と同じ。`ring` なし。hyper・rustls・tokio-rustls は各 1 版）。`Cargo.toml`・`Cargo.lock` は今回変更していない |
| `git diff --check`、未追跡ファイルの行末空白・末尾 | PASS |

### 残存リスク・未検証事項（B-1）

- `StopReason` は公開の列挙型で、値を追加した。現時点で `StopReason` を網羅的に `match` する利用者は Transport の外になく、4B 以降で使う側は 7 つの値を扱う。
- 期限の後の再試行の対象外のステータスでは、試行の回数を使い切っていても `stopped` は `NonRetryableStatus` になる（優先順位 0）。
- R2h のログの差は試験で検出しない（上記）。
- 期限の後の応答の試験は、試験の仕掛け（`deadline::late`）でスレッドを止めて再現した。
- 3 OS の CI は NOT RUN（push をしていない。CI 候補化はユーザーの指示で保留）。

### Git の状態（B-1 の対応の時点）

- ブランチ `phase-4/4a-transport`、HEAD `ccebd980d00fcdca6e02f917a42025be245b5faa`（コミットなし）。追跡・未追跡のファイルの一覧は R2 の時点と同じ。
- 今回変更したファイル: `src/transport/mod.rs`（`StopReason::NonRetryableStatus`、`decide_retry`）、`src/transport/retry.rs`（`RetryBasis::FinalStatus`、`of_response`）、`src/transport/tests.rs`（期待値 2 件）、`docs/phase-4.md`（3.1・3.4・3.6・7.2・7.3・10.2 節、14 章、16.D、17 章）、`docs/phase-4-record.md`、`docs/README.md`、`docs/roadmap.md`。

## 4A の独立再レビュー R3 と CI 実行候補

### R3 の結果

2026-12-11 に独立再レビュー R3（読み取り専用。作業ツリー全体、`docs/phase-4.md`、`docs/phase-4-record.md`）が実施された。レビュー担当は別のエージェント（Codex）で、macOS 26.6.2 arm64、Rust・Cargo 1.100.1、PostgreSQL 18.7 で検証した。

| 項目 | 結果 |
| --- | --- |
| 総合判定 | 3 OS の CI の実行候補として承認可能。Phase 4A の完了承認は、同一候補での macOS・Windows・Ubuntu の CI の結果の確認の後 |
| 前回までの指摘 | R1 の H1・M1・M2・L1・L2・L3、R2-H1・R2-M1・R2-L1 をすべて RESOLVED |
| 新規の指摘 | Critical 0、High 0、Medium 0、Low 1（文書の記述差。下記） |
| 独立再現試験 | 同じ 7 件を R2 の候補と R3 の候補に適用し、R2 は 5 PASS・2 FAIL、R3 は 7 PASS。3 試行目に不正な `Retry-After` を持つ期限の後の 404・429・503 を受ける独立の追加試験も PASS（404 は `NonRetryableStatus`、429・503 は `AttemptsExhausted`、共有クールダウンは 429 だけ） |
| 欠陥の再導入 | 保存済みの 22 種類のログを親の libtest の最終結果と失敗の一覧で再集計し、代表 9 種類を一時的な複製で独立に再実行した。8 種類は意図したアサーションで検出。R2h は 102 件すべて通過（結果・試行数・トークン・通信枠・待機は同じで、ログは `debug` の打ち切りから `info` の再試行予定に変わる）。CI 候補化の阻害事項にしない |
| 秘密情報の試験の過去の失敗の報告 | 保存ログと独立の再実行 3 回で、秘密情報の試験の出力行に別の試験の `FAILED` が連結される現象を確認し、親の最終の失敗の一覧は毎回想定の 9 件だった。最初の報告の回の生ログは未保存のため、その回の直接の確認は BLOCKED。集計の誤りという訂正を支持する |
| 回帰 | レート制限、FIFO、Semaphore、状態の回収、本文の予算、秘密情報の保護、TLS・Proxy・リダイレクト、Phase 0〜3 の既存の契約に回帰なし |
| R3 の検証 | 通常ビルド、fmt、Clippy（通常・`postgres-tests`）、`cargo test --locked`（ライブラリ 194 件、CLI 11 件）、PostgreSQL 試験（140 件）、Transport の反復（102 件 × 10 回）、独立試験、`cargo tree -d`、`git diff --check`、未追跡ファイルの空白: PASS。3 OS の CI と Windows・Linux での実行: NOT RUN |
| レビューの前後 | HEAD、Git の状態とインデックス、追跡・未追跡のファイルの内容、無視対象のメタデータが一致（レビューで作業ツリーを変えていない） |

### Low の訂正（文書だけ）

| 指摘 | 訂正 |
| --- | --- |
| 詳細仕様 10.2 節が、期限の後の結果を「捨てる」試験と説明している（単体試験は `Late` として保持することを検証している） | 「`Late` として保持し、必要な記録・状態更新（`last_status`・`retry_after`・429 のクールダウン・本文の読み取りの計数）を行うが、成功として採用しない」に訂正した |
| 詳細仕様 3.1 節の表の通信の失敗の行が、`last_status` を以前の試行に限定している（同じ試行で 200 のヘッダーを得た後に本文がタイムアウトした場合は、その 200 が残る） | 「最後に取得した HTTP ステータス（以前の試行に限らない）」に訂正した。3.1 節の「記録の項目の意味」と一致する |

製品コード・試験コード・依存関係は変更していない（次の同一性の確認）。変更履歴は [詳細仕様 16.E 節](phase-4.md#16e-独立再レビュー-r3-の-low-への対応2026-12-11)。

### R3 のレビュー対象との同一性

- R3 は、レビューの開始時と終了時に作業ツリーの指紋（`/tmp/ie-4a-r3.cFJAjz/before.json`・`after.json`。追跡・未追跡の 98 ファイルのパス・モード・SHA-256、HEAD、Git の状態、インデックス、無視対象のメタデータ）を保存した。両者の SHA-256 はともに `d73c2b9f814c6ff5177f3ba9d9f6286e56196a3c4362b958d494229498e012ea` で一致した。
- 本作業の開始時（文書の訂正の前）に、現在の追跡・未追跡の 98 ファイルを R3 の `after.json` と比べ、パス・モード・SHA-256 がすべて一致した。HEAD も同じ `ccebd980d00fcdca6e02f917a42025be245b5faa`。R3 の後、作業ツリーは変わっていない。
- 本作業で変えたのは `docs/phase-4.md`・`docs/phase-4-record.md`・`docs/README.md`・`docs/roadmap.md` だけで、下のコードの指紋の 77 ファイルはすべて R3 の `after.json` の値と一致する。

### コードの指紋

対象は、製品コード・試験コード・依存関係・ツールチェーンの 77 ファイル（`src` 52、`tests` 16、`migrations` 5、`build.rs`、`Cargo.toml`、`Cargo.lock`、`rust-toolchain.toml`。追跡・未追跡を含む）。次のコマンドの出力（各ファイルの SHA-256 とパスの一覧）の SHA-256 を指紋とする。

```sh
git ls-files -z --cached --others --exclude-standard -- src tests migrations build.rs Cargo.toml Cargo.lock rust-toolchain.toml \
  | xargs -0 shasum -a 256 | LC_ALL=C sort -k2 | shasum -a 256
```

指紋: `5ee686418458adc306e8654148901bb37cf6c29129f96ff422e37cf2409ed0fa`（macOS、改行の変換なし。Windows で比べる場合は [開発・検証手順](development.md) の 5 のとおり `core.autocrlf=false` の複製を使う）

<details>
<summary>対象ファイルと SHA-256（77 件）</summary>

| ファイル | SHA-256 |
| --- | --- |
| `Cargo.lock` | `e52524bb0157e2788fbdb956bd5ab2d7e5dc8500928b717f08e47f32c2f07408` |
| `Cargo.toml` | `2a41bf2e7c9f569201effcad4b34d50ec0cf95c9433d375ba0e75e35285f4925` |
| `build.rs` | `6d6e7ec9d0e455c283b2bde178daff04cd4ed83ce71e2f9941fc46e7319e2ccc` |
| `migrations/0001_create_connections.sql` | `f0e8652a4e33789f201961f2629d1f8e89ab1fb028ff77d00c9314c0555245a7` |
| `migrations/0002_create_resource_states.sql` | `85d3d50fd9b2b5a2b9f8be3c0d893053745a4fb69d14e57327692710522264df` |
| `migrations/0003_create_todoist_tables.sql` | `c69abe328f963d84bf3172de46a177b366447eff5f393335a8e7b32189d899f9` |
| `migrations/0004_create_api_keys.sql` | `e60c7901378d94dce92516f019d0a0dfcdf5bc2afaaa433776375fc334ef7198` |
| `migrations/0005_create_api_key_permissions.sql` | `f8128b67e807e6371d112a257d11b5dd052b856fb6be708159c3cf4df2bf4848` |
| `rust-toolchain.toml` | `7b16a1848c7f6d33fa6f19eb638f590069b46300c8e247c59802b858b4c48cf9` |
| `src/api/auth.rs` | `06ef916528ecf6cadd67bcd40ba788950f9dc8c50568ca6a8f2951156fcd5c3f` |
| `src/api/auth/tests.rs` | `6bd1101513052c60aa4406a36e5b6edb0aa115d5470f4a57689ad697f9399521` |
| `src/api/mod.rs` | `c1c25dc7953d89ccb2c240da6c69907383c830abcafb5d4db6821e3b983e1a4a` |
| `src/api/tests.rs` | `58fc61cef5b23bfa406dd950cfaea4663b4fc7b782514d505958f2660d8e60e8` |
| `src/cli/api_key.rs` | `5bcd77a089b6b7413306357651cca87fa487a6ae4b5813dcdcd33c60702c911e` |
| `src/cli/api_key/tests.rs` | `22c30e387571fa54a897e378e212ca8db4ff965615da82dd78f53c7e7c22ff1b` |
| `src/cli/mod.rs` | `0b5981d39db118943e1c98de298ff2faa84f86aee8b5c4fb1a91fc3de0e565b3` |
| `src/cli/tests.rs` | `8bcbe98d4d9b1592a6d9e6d97bb2051fe70b7d799c199f0c494cc9b4244c7018` |
| `src/config/mod.rs` | `1ea9414c86c65fdc1d5bfe03f5fa92ef68becca4ead119c2a0eb6388d5f15a89` |
| `src/config/tests.rs` | `8cdc0d176f8e5f8f59bdb0d35cfc409b41221b07883058ec0e8ddabdd65372a2` |
| `src/domain/api_key.rs` | `988fc94cf9c60bf1df7a9738011519e168f19a3ca38cf35d32a35b5a64bc678e` |
| `src/domain/connection.rs` | `6270cb05db454e14999249c51cb6663a906ec38a54ea2e2fff51425176f9d325` |
| `src/domain/error.rs` | `6420bc89b5f566b0ff2f306699fb7062e66ac2a99aeb5eee215426bf5b3cf1d4` |
| `src/domain/mod.rs` | `3fcdc77031592b57c2f9b6b356c8e7abf47d29778f407c5ed349bad5053f67a0` |
| `src/domain/resource.rs` | `0c737ab858eb9ef30350ab3aa3de34012418a9fd7f3eef63c1ca22f6b5781709` |
| `src/domain/tests.rs` | `723fa5b42622b9d4468a406ed4fae8e3a71e7eeb39eb0a991344bfe732ce0036` |
| `src/domain/time.rs` | `7aff625f1f0d7db1d06df3365a4be6cc71b004743539918275dd88495740dab8` |
| `src/domain/todoist/due.rs` | `629c8eed522a97876b7e5611069fc8d948ca4c76db273ebbe359ef8ebd6ff8c6` |
| `src/domain/todoist/mod.rs` | `a45804fd4dc57aceb213faa0a1fbf769cc6fa1c20510e0071f7c330029d8f668` |
| `src/domain/todoist/project.rs` | `581258c9a86d51cfb1239c3ffe85e5ac309561d4009bd186e491488eb22fc73f` |
| `src/domain/todoist/task.rs` | `ad4656e6b9be5f7fbf70abd9735314e6ffb1c443fb107096919ea28533f7b7c9` |
| `src/lib.rs` | `f4c2f3a138429d8213221d686cfd808c4d0bc5bfec572fa197f9e35e14e45f95` |
| `src/main.rs` | `c88eddeffb1e568496e2e9db86e2f1a667fa5e9cb61327593c78b219250ff1f4` |
| `src/security/external_token.rs` | `b7d7f2200cb7e598e1d8b5b1a3dc9cefb0eb86d627fe76a83c0a323bbfb67a65` |
| `src/security/external_token/tests.rs` | `e937ef50391babda4132e501826192d52a8493199b96f7f857cfe8ca9375c4d7` |
| `src/security/mod.rs` | `cffde3329fd959b5ecc2838f2397d28bece55bdb702ee545afec0982391f1c5d` |
| `src/security/tests.rs` | `b80be636aa6e9c1cc863bc3dd3f38a1d72e93ddf88e03e2dd2998c24bb43f936` |
| `src/storage/commit.rs` | `ebac04167ea006eaaa97c5c41c932a802a2bf28724553e836cee82473acb3d39` |
| `src/storage/connection.rs` | `2af6546f88ee9af5eaac73e06c0a26cc5b4163f323e28e8c50f48b27231a2f9f` |
| `src/storage/migration.rs` | `85d087fb190d4bbb59cd13b8c41f17bdd4ecdcccc06f046c21ba375bc10eb5a6` |
| `src/storage/mod.rs` | `91d5701cb8e0e4c9a0f00e18f965773489cf2e52d3686c954bc79399b6185dc2` |
| `src/storage/pooled.rs` | `64d735b197590884d2f655ef321eeba59b28d1a61e97e286b4a5d333333a2272` |
| `src/storage/store/api_keys.rs` | `191ab1d08fcb9b578bbc425e354b7d9448c7bf944dd98e2d64b80f043c4f5068` |
| `src/storage/store/connections.rs` | `6ff096a01b98dd0f0904b45fa8229d0b6d8a139f9bad14f874f058daffc5b315` |
| `src/storage/store/mod.rs` | `3b9bd529b368243aab6b9771f271ff5b7eab0da0205502cc2225dd4f61bcd0fc` |
| `src/storage/store/resource_states.rs` | `3c476104f4089122fd51245a5e5559257c29be43f4340ea1d4e6b75d758a0217` |
| `src/storage/store/todoist_projects.rs` | `e08b3edfed6fb816f7bec46a63d1c50924c9966a3e4ced4449c7d3f8e13a950b` |
| `src/storage/store/todoist_tasks.rs` | `79a690bf45f191a5abd8ba3d765beaacff0f74e2dd6c35e2756dde56108fb558` |
| `src/transport/classify.rs` | `419f87b6f1b1125172df086db48ec944e91009157d9844abc35dafa166870afc` |
| `src/transport/classify/tests.rs` | `3552a63ecaecc7ebd80ae816dabf582ef498477fcf15be4d3c00f5b4c743d5d0` |
| `src/transport/client.rs` | `a6e333dbe9695878d02ea963d604f85221aeb332d50d068aa9947b852d1f8c23` |
| `src/transport/client/tests.rs` | `3308d495c184e9240d15b11209b68e7ffd91c285ca5c54c4f5b30182f2bdd2bc` |
| `src/transport/deadline.rs` | `0245b522e1926fb35c029a4cf36a1dc0c71190d8744a35577f84c21ec2513fe6` |
| `src/transport/deadline/tests.rs` | `b63c5ba97fb5f5c720e35a1b740043839a3746965efa21228b4d7fadf83607d0` |
| `src/transport/error.rs` | `d933b2b3493faff6219ce9bf114071206e47eb94235e87f3ba60eb3e4aef144b` |
| `src/transport/mod.rs` | `c377248f8c35d54040d17b41cb947fc7707a0d8fb24d057fbc4c7ff7df00bb90` |
| `src/transport/rate_limit.rs` | `97d2b49aa760b04c29c9e51781070c206b70b012bc89c31f0682cfde6537a941` |
| `src/transport/rate_limit/tests.rs` | `57de56b8cc88d7b965daa5038a2c402478de272beaff3e273786a66fd933a97f` |
| `src/transport/retry.rs` | `28192a7ad6753a4bc872c366699fadc429f367becb94dda0443b9dc51b891655` |
| `src/transport/retry/tests.rs` | `377ce0d5c881154cf05f8a7cbe72dd86b89d37a82ed11378c033127c13ba4f57` |
| `src/transport/test_support.rs` | `d760dfdc823ddc0ac193b968b5c6c24be991d0da5b3d078bde7cdc8410f50f12` |
| `src/transport/tests.rs` | `2228d2c962b94ed1e92735eca3234fbee6018ffac479db5268724b9d1e8421dc` |
| `tests/cli.rs` | `6bc1e1d2636300c3f1ca0547ff0787611006561431361e7e11d08637aea7bf70` |
| `tests/common/mod.rs` | `bda8606250db99f6200e8136c523ea4f4b8fe534df0ed9164802526698b50559` |
| `tests/postgres.rs` | `4ab700c7a94d097bfdd9ba58e538deb6e515dc9e777e48988ef24e2987a4df96` |
| `tests/postgres/api_key_cli.rs` | `b22e5f3c9e1a4c73777e99b2454842b9603d85909e3af0ae24b3a4f32d2283c3` |
| `tests/postgres/api_key_concurrency.rs` | `3ac02ac13619b32f4e4889a9ef3b619d7ac270c0b31cb6d117a4a51da8844bd8` |
| `tests/postgres/api_keys.rs` | `2b4f3e865115ccfd7ed3ed50316ffca751dff232039e98877064c0334ac9731f` |
| `tests/postgres/auth_http.rs` | `691cc3ba24f358399c44d6a8954444fe47390866c95049598d7a448bb74a8ef0` |
| `tests/postgres/cluster.rs` | `4f8e0bfc25c3cc08cd359738dc552a1f1a2ef8d235718b20cee3be177d2037ec` |
| `tests/postgres/concurrency.rs` | `a434061e13f8cd0d3e8729e7a1f02ad163e956779026f5b00ddeb69cbe6cd1e7` |
| `tests/postgres/job.rs` | `c5c04df4650ec709fbfb797b5ad417a0671cc5a4bce09887678e7baa9e1b27f1` |
| `tests/postgres/migration.rs` | `5e654d4f43bc0704d4b67031698e0ed43112e23a03ee6e6a361e47efed3fed6d` |
| `tests/postgres/migration_cli.rs` | `d63a5de7977979bca5de4808dac267acc68076a5e7928ed41a220cd96ab4ced0` |
| `tests/postgres/proxy.rs` | `d8321423185ad2d2b2564f3270a78ff8ddd0b51ccd9553939eb4711769152f66` |
| `tests/postgres/repository.rs` | `31b579b75ffe6dbe98f7e7537198fed7ccc405b1d9effd1ffa64a2621ea4e4ff` |
| `tests/postgres/shutdown.rs` | `e78347a28c9294cfbc68ef0b1da6f7a389a08723de9e488261b4a57dede7bb64` |
| `tests/postgres/support.rs` | `ee1abae7686956d183d5766159791819f4858b3bb8927caa24e5a15e4c707b11` |

</details>

### 未コミットの変更の確認

| 変更 | 内容・由来 | 判断 |
| --- | --- | --- |
| `Cargo.toml`・`Cargo.lock` | 承認済みの依存関係（reqwest、hyper、rustls、httpdate、開発用の rcgen・tokio-rustls） | Phase 4A に含める |
| `.env.example`、`README.md`、`src/cli/mod.rs`、`src/config/`、`src/lib.rs`、`src/security/mod.rs` | `IE_HTTP_MAX_CONCURRENT_REQUESTS`、本番のログのフィルター（`log_targets`）、Transport と外部トークンのモジュールの追加 | Phase 4A に含める |
| 未追跡の `src/transport/`、`src/security/external_token.rs`・`external_token/`、`docs/phase-4.md`・`phase-4-record.md`・`phase-4-research.md` | Phase 4A の実装と Phase 4 の文書 | Phase 4A に含める |
| `docs/README.md`、`docs/roadmap.md` | Phase 4 の文書の一覧と状態の表示 | Phase 4A に含める |
| `docs/phase-2.md`、`docs/phase-3-record.md` | 2026-12-11 の追記。Phase 2 の PR #4（マージコミット `daf03af`）と Phase 3 の PR #5（`ccebd98`）で `main` にマージ済みであることを、古い「Git への最終反映は未完了」の記述に追記形式で加えた。由来は、Phase 4 の詳細仕様の改訂の指示（2026-12-11）の「Phase 2・Phase 3 の Git 最終反映に関する古い記述は、実際の履歴と照合して追記形式で訂正する」。Phase 4 の設計照合の基準（`ccebd98`）の根拠として、詳細仕様から参照される | Phase 4 の作業として指示された訂正で、無関係な変更ではないため含める。Phase 4A の実装とは性質が違うので、別のコミット（`docs:`）に分け、Phase 4A の実装のコミットの前に置く。既存の記述は書き換えず、追記だけである |

### 最終検証

環境は macOS 26.6.2 arm64、rustc・cargo 1.100.1、PostgreSQL 18.7（Homebrew）。エージェントの Bash ツール。対象は、コードの指紋 `5ee68641…d0fa` の作業ツリー（HEAD `ccebd98`、文書の訂正を含む）。手順は [開発・検証手順](development.md) に従った。

| コマンド | 結果 |
| --- | --- |
| `cargo build --locked --bin ie` | PASS |
| `cargo fmt --all --check` | PASS |
| `cargo clippy --locked --all-targets -- -D warnings` | PASS |
| `cargo clippy --locked --all-targets --features postgres-tests -- -D warnings` | PASS |
| `cargo test --locked` | PASS（ライブラリ 194 件、CLI 11 件。子プロセスでの再実行 4 回は件数に含めない） |
| `cargo test --locked --features postgres-tests --test postgres -- --nocapture` | PASS（140 件） |
| `cargo tree -d --locked` | PASS（重複は B-1 の対応の時点と同じ。`ring` なし。hyper 1.13.0・rustls 0.23.48・tokio-rustls 0.26.6 は各 1 版） |
| `git diff --check`、未追跡ファイルを含む差分の確認（行末の空白、末尾の改行） | PASS |
| 3 OS の CI | この記録を含むコミットで実行する。結果は作業報告と次の記録で示す |

### 残存リスク・未検証事項（CI 実行候補の時点）

- 3 OS の CI の結果は未確認（push の後に確認する）。Windows・Linux での Transport の試験は、CI が最初の実行になる。
- 期限の後の応答の試験は、試験の仕掛け（`deadline::late`）でスレッドを止めて再現したもので、実ネットワークの遅延ではない。
- R2h のログの差は試験で検出しない（[B-1 の対応](#4a-の-b-1-の対応)）。
- 秘密情報の試験の最初の失敗の報告の回は、生ログがなく直接の確認は BLOCKED（集計の誤りと判断）。
- Phase 4A の完了承認、ユーザーによる主要コードの理解確認は未実施。4B 以降は未着手。

## 4A の CI の結果と終了条件

2026-12-11 のユーザーの指示（「Phase 4A CI 実行候補の確定」）で、Phase 4A をコミットし、push し、CI を確認した。ユーザーは CI の成功を確認し、この記録の追記を指示した。

この節の対象は 2026-12-11 時点の `b3ab1cc` と当時の終了条件。承認対象コミットの CI とその後の最終承認は [4A の最終検証と完了承認](#4a-の最終検証と完了承認) に記録する。

### 検証対象

| 項目 | 内容 |
| --- | --- |
| コミット | `b3ab1cc8531fdc5052a6e95b2fe8bf5dd95f700c`（feat: implement shared HTTP transport and external token handling。親は `77f5ed6`） |
| 直前のコミット | `77f5ed6`（docs: record the merges of the persistence and auth phases。親は `ccebd980d00fcdca6e02f917a42025be245b5faa`）。Phase 2・3 の記録の追記だけ |
| ブランチ | `origin/phase-4/4a-transport`（新規のブランチ、通常の push。force push なし） |
| コードの指紋 | `5ee686418458adc306e8654148901bb37cf6c29129f96ff422e37cf2409ed0fa`（77 ファイル。[R3 と CI 実行候補](#4a-の独立再レビュー-r3-と-ci-実行候補) の方法）。コミットの後、Git の blob から計算し直して同じ値だった |
| R3 の対象との一致 | 77 ファイルすべてが R3 のスナップショット（`after.json`、SHA-256 `d73c2b9f…`）の値と一致する。R3 の後の変更は文書（`docs/phase-4.md`・`docs/phase-4-record.md`・`docs/README.md`・`docs/roadmap.md` の R3 の Low の訂正と記録）だけ |

### CI の結果

[CI #48767858687](https://github.com/toppoun/integration-engine/actions/runs/48767858687)（push、`b3ab1cc`、2026-12-11 10:52〜10:56 UTC）。全体の判定は success。

| ジョブ | 内容 | 結果 |
| --- | --- | --- |
| [Rust checks (macos-latest)](https://github.com/toppoun/integration-engine/actions/runs/48767858687/job/149924079235) | fmt、Clippy、`cargo test --locked` | success |
| [Rust checks (windows-latest)](https://github.com/toppoun/integration-engine/actions/runs/48767858687/job/149924079404) | fmt、Clippy、`cargo test --locked` | success |
| [Rust checks (ubuntu-24.04)](https://github.com/toppoun/integration-engine/actions/runs/48767858687/job/149924078787) | fmt、Clippy、`cargo test --locked` | success |
| [PostgreSQL integration and process tests (Ubuntu)](https://github.com/toppoun/integration-engine/actions/runs/48767858687/job/149924079295) | PostgreSQL 18 の結合試験・プロセスの試験 | success |

- 確認したのは、GitHub の公開 API で得たジョブ単位・ステップ単位の判定（すべて success）だけである。
- **各 OS の試験件数とログ本文は未確認**。ログの取得には認証が必要で（API は 403）、GitHub CLI は未ログインだった。試験件数（ローカルではライブラリ 194 件、CLI 11 件、PostgreSQL 140 件）が各 OS で同じであることは確かめていない。

### 終了条件との照合

| 条件 | 根拠 | 判定 |
| --- | --- | --- |
| 実装（詳細仕様 13 章の 4A の実装対象） | Transport、外部トークン、Config の同時通信数、`.env.example` とルート README の設定表 | 満たした |
| 4A の試験が 3 OS の CI で PASS（13 章の 4A の終了条件） | 上の CI の macOS・Windows・Ubuntu のジョブが success（件数は未確認） | 満たした |
| `cargo tree -d` で hyper・rustls・tokio-rustls が各 1 バージョン（13 章） | 最終検証で hyper 1.13.0・rustls 0.23.48・tokio-rustls 0.26.6 が各 1 版 | 満たした |
| 独立レビュー（Critical・High の解消） | R3 で前回までの指摘をすべて RESOLVED、新規は Low 1 件で、文書を訂正した | 満たした |
| ユーザーによる主要コードの理解確認 | — | **未完了** |
| ユーザーによる最終承認（Phase 4A の完了承認） | — | **未完了** |

4A の実装・独立レビュー・CI の終了条件は満たした。ユーザーによる主要コードの理解確認と最終承認は未完了で、Phase 4 は実装中のままである。4B 以降には進んでいない。

### 残存リスク（CI の時点）

- 各 OS の CI の試験件数とログ本文は未確認（上記）。
- 期限の後の応答の試験は、試験の仕掛け（`deadline::late`）でスレッドを止めて再現したもので、実ネットワークの遅延ではない。
- R2h（再試行の判定が全体の期限を使わない欠陥）で生じるログの差は、試験で検出しない（[B-1 の対応](#4a-の-b-1-の対応)）。
- 秘密情報の試験の最初の失敗の報告の回は、生ログがなく直接の確認は BLOCKED（集計の誤りと判断。R3 も同じ判断を支持）。
- 推移依存の base64 の 2 版の重複（A-3）は残す。
- Windows・macOS の実機での通常試験と負荷試験 S1〜S11 は、4D の範囲で未実施。

## コード読解ガイド確認後の記述訂正（2026-12-12）

`phase-4/4a-transport` の作業ツリー（HEAD `81cb6677fe3a80533a7ddd990bc9b7368839bc29`）で、状態回収中の Arc の解放に関する説明と、キャッシュ置換の `replace_todoist_tasks`・`replace_todoist_projects` の Rustdoc を訂正した。[開発・検証手順](development.md#コードガイドの作成と更新) にコードガイドを作成・更新する工程と Mermaid・リンクの検証手順を追加した。

[コードの指紋](#コードの指紋) の77ファイルを対象に、Windows の PowerShell で、CI 対象 `b3ab1cc8531fdc5052a6e95b2fe8bf5dd95f700c` の Git blob と、CRLF を LF にそろえた作業ツリーを比較した。CI 対象の77件は記録済みの個別 SHA-256 と一致した。差分のある2件は、対象関数の直前の `///` ブロックだけを両側から除いて比較し、残りのバイトが一致した。

| 対象 | SHA-256 |
| --- | --- |
| レビュー・CI 対象の指紋 | `5ee686418458adc306e8654148901bb37cf6c29129f96ff422e37cf2409ed0fa` |
| 訂正後の指紋 | `630b14bf6154c86f911bfdf6c465ca16e58a46edc1ce617f7c816d5fb92d856a` |
| 訂正後の `src/storage/store/todoist_projects.rs` | `d6fc906c933700e0ce94791b940723e4be9d2e9d3eaa7593ed659f6fbae3a2a6` |
| 訂正後の `src/storage/store/todoist_tasks.rs` | `875a2d00e938c1ac98e347a93aeadb274a9c0c4f341abf5922b33a6fed91a7ef` |

| 検証 | 結果 |
| --- | --- |
| 指紋の対象77件と Rustdoc の差分を照合 | PASS。75件は同一、差分のある2件は対象関数の Rustdoc のみ |
| `git diff --check`、`cargo fmt --all --check`（Rust 1.100.1） | PASS |
| `cargo rustdoc --locked --offline --lib -- -D rustdoc::broken_intra_doc_links` | PASS。変更対象外の公開 Rustdoc から非公開項目へのリンクに警告2件 |
| コードガイドと関連 Markdown の Mermaid・ローカルリンク | PASS。10文書を対象に Mermaid 11.12.2 で31図を構文解析し、ローカルリンク220件のパスと見出しアンカーを照合 |
| 製品動作試験・GitHub 上での描画 | NOT RUN |

## 4A の最終検証と完了承認

2026-12-13 に主要製品コードの読解、`HttpClient::attempts()` の全体通読、理解度確認 6 問を完了した。ユーザーは同日、`phase-4/4a-transport` の `b4d9b26085b5489c75c16ed3815995d5934b0081` を対象に正式な完了承認を行った。Phase 4A は **Completed**。

### 最終候補の CI

承認対象コミットの [CI #48955523282](https://github.com/toppoun/integration-engine/actions/runs/48955523282)（push）は全体で PASS。GitHub Actions のジョブ判定を確認した。

| ジョブ | 結果 |
| --- | --- |
| [Rust checks (macos-latest)](https://github.com/toppoun/integration-engine/actions/runs/48955523282/job/150572484967) | PASS |
| [Rust checks (windows-latest)](https://github.com/toppoun/integration-engine/actions/runs/48955523282/job/150572484996) | PASS |
| [Rust checks (ubuntu-24.04)](https://github.com/toppoun/integration-engine/actions/runs/48955523282/job/150572484942) | PASS |
| [PostgreSQL integration and process tests (Ubuntu)](https://github.com/toppoun/integration-engine/actions/runs/48955523282/job/150572484820) | PASS |

### 完了記録に伴う最終差分

[`rate_limit.rs`](../src/transport/rate_limit.rs) のモジュールコメントを訂正した。同期 Mutex の `table` と `bucket` は `await` をまたいで保持しない。非同期 Mutex の `turn` はレート制限、クールダウン、通信枠の待機を含め、送信許可を得るまで保持する。

最終検証は 2026-12-13 に Windows 11 の PowerShell で行った。対象は `phase-4/4a-transport` の承認対象コミットを HEAD とし、コメント訂正と完了記録の差分を加えた作業ツリー。[コードの指紋](#コードの指紋) と同じ 77 ファイルを対象に、コミットは Git blob、作業ツリーは CRLF を LF にそろえて SHA-256 を計算した。

| 対象 | SHA-256 |
| --- | --- |
| R3・初回 CI 対象の指紋 | `5ee686418458adc306e8654148901bb37cf6c29129f96ff422e37cf2409ed0fa` |
| ユーザー承認対象の指紋 | `630b14bf6154c86f911bfdf6c465ca16e58a46edc1ce617f7c816d5fb92d856a` |
| コメント訂正後の指紋 | `7bd3a154bcbafcf614b66bad916749b71663b568e4e763449161d04c6b4277fb` |
| 訂正後の `src/transport/rate_limit.rs` | `8f4f2e56644d8b756fc21e3386a6e5d5fb3ef9f7b114b27a5af1e51d163eb428` |

| 検証 | 結果 |
| --- | --- |
| レビュー対象 77 ファイルの差分と指紋 | PASS。R3・初回 CI 対象から承認対象までの差分は、2026-12-12 の記録にあるキャッシュ置換 2 関数の Rustdoc のみ。承認対象からの差分は 76 ファイルが同一で、`rate_limit.rs` は冒頭のモジュールコメントを除いた残りのバイトが一致。実行コードの変更は 0 件 |
| 文書間の整合性 | PASS。本記録、ロードマップ、文書一覧の完了状態を照合し、詳細仕様の後続 Phase の範囲を確認 |
| Mermaid・ローカルリンク | PASS。ルート README と `docs/` の Markdown 計 20 文書を対象に、Mermaid 11.12.2 で全 31 図を構文解析し、相対リンク 748 件のパスと見出しアンカーを照合 |
| `git diff --check` | PASS |
| `cargo fmt --all --check`（Rust 1.100.1） | PASS |

ユーザーはこの最終差分をコミットし、`origin/phase-4/4a-transport` に通常の push を行うよう指示した。コミット SHA と push 後の CI 状態は作業報告に示す。

### 後続 Phase への引き継ぎ

| 項目 | 状態 |
| --- | --- |
| Phase 4D の統合負荷試験 S1〜S11 と Windows・macOS の実機検証 | NOT RUN |
| Phase 6 の `serve` への本番配線 | 未実施 |
| Phase 8 の実 Todoist アカウント試験 | NOT RUN |

## 4B の実装と検証

2026-12-15 に、設計確認 9 項目の完了を受けてユーザーが Phase 4B の実装開始を承認した。設計確認の各項目の内容はリポジトリの文書にないため、承認の事実をユーザーの指示のとおりに記録する。開始時点で Phase 4A は Completed で、PR #6 により `main` にマージ済み（マージコミット `5e2ec47f06ac3c317803b926be84d24edf28603c`、親は `ccebd98` と `8192152`）。`main` と `origin/main` が同じコミットで作業ツリーに差分がないことを確かめ、`phase-4/4b-todoist-dto` を作成した。実装者は Claude Code（Claude Opus 5.5）。

対象は [詳細仕様 11 章](phase-4.md#11-実装区分) の 4B の行で、`providers::todoist` の DTO・デコード・Domain への変換と、`domain::time` の解析関数である。`TodoistClient`、Transport との接続、ページングとカーソルの追跡、`TodoistError`・`FetchReport`・観測との統合、HTTP ステータスの分類、4D の統合負荷試験、OAuth・接続管理、Refresh・DB 保存、`serve` への配線、実 Todoist アカウントの試験には着手していない。仕様は変更していない。仕様との照合で見つかった事項は [報告](#4b-の仕様との照合で見つかった事項報告) にまとめた。

4B は独立レビュー、3 OS の CI、ユーザーによる主要コードの理解確認と最終承認の前で、**Completed ではない**。コミット・push・PR 作成はしていない。読み方は [コード読解ガイド](code-guide/todoist-provider.md) を参照する。

### 4B の依存関係

[詳細仕様 2.3 節](phase-4.md#23-依存関係の変更実装時) の 4B の行だけを変更した。

| クレート | 変更 | 指定 | 解決した版 | 用途 |
| --- | --- | --- | --- | --- |
| serde_json | `[dev-dependencies]` から `[dependencies]` へ移動 | `1.0.154` | 1.0.154 | ページの本文のデコード |
| serde_path_to_error | `[dependencies]` に追加 | `0.1.20` | 0.1.20 | デコードの失敗の位置（`Segment` の並び） |

- `Cargo.lock` の差分は、`integration-engine` の依存の一覧に `"serde_path_to_error"` の 1 行が加わっただけである。serde_path_to_error 0.1.20 は Axum 経由ですでにロックされていた。版・チェックサム・他のパッケージは変わっていない。serde_json は開発依存として同じ一覧にあったため、移動しても行は変わらない。
- `cargo build --locked` はロックの更新が必要なため失敗する。`cargo build --offline` で更新した（ネットワークを使わず、ロック済みの版で解決）。以後の検証は `--locked` で行った。
- `cargo tree -i serde_path_to_error -e normal` は 0.1.20 の 1 版で、利用者は Axum と IE。

### 4B の変更ファイルと責務

#### 新規（4B）

| ファイル | 責務 |
| --- | --- |
| `src/providers/mod.rs` | `pub(crate) mod todoist;` だけ（2.2 節） |
| `src/providers/todoist/mod.rs` | `mod convert;`・`mod decode;`・`mod dto;` と試験の補助の宣言。公開する型はない（4C の `TodoistClient` などは置かない） |
| `src/providers/todoist/dto.rs` | `Field<T>`、`Object<T>`、`BoundedVec<T, N>`、`PageDto<T>`、5 つの DTO、Tasks の Seed（`TasksPageSeed`・`TaskSeed`・`LabelsSeed`）、`BoundedSeed`・`FieldSeed`・`KeySeed`、`read`・`read_seed`、`push_within`、属性名の許可リスト `ATTRIBUTES` |
| `src/providers/todoist/decode.rs` | `projects`・`tasks`（デコードと `end()`）、`classify`・`kind_of`（6.4 節の分類表）、`LabelBudget`・`LabelLimit`、`SafePath`・`Step`、4B の内部のエラー `PageError`・`PageErrorKind` |
| `src/providers/todoist/convert.rs` | `projects`・`tasks`、`Page<T>`、`parts`、`convert_project`・`convert_task`・`convert_due`・`convert_deadline`・`convert_duration`、補助の `required`・`nullable`・`optional`・`absent`・`timestamp`・`At` |
| `src/providers/todoist/test_support.rs` | 試験データ（個人用・ワークスペース用のプロジェクト、タスク、ページ、ラベル数を指定した本文）と判定の補助（`#[cfg(test)]`） |
| `src/providers/todoist/dto/tests.rs`・`decode/tests.rs`・`convert/tests.rs` | 単体試験（14 件・8 件・25 件） |
| `docs/code-guide/todoist-provider.md` | 4B のコード読解ガイド |

#### 変更（4B）

| ファイル | 変更 |
| --- | --- |
| `Cargo.toml`・`Cargo.lock` | 4B の依存関係 |
| `src/lib.rs` | `pub(crate) mod providers`。4C まで利用者がないため、試験以外のビルドで `dead_code` を `expect` する（4A の `transport` と同じ） |
| `src/domain/time.rs` | `parse_date`・`parse_local_datetime` と非公開の `is_date`・`is_time` を追加した。既存の関数（`parse_rfc3339_utc` など）は変更していない（差分は追加だけ） |
| `src/domain/error.rs` | `DomainError::Date`・`DomainError::LocalDateTime` を追加した。どちらもフィールド名の `&'static str` だけを持つ（[報告 B4-3](#4b-の仕様との照合で見つかった事項報告)） |
| `src/domain/tests.rs` | 日時の解析の試験 2 件を末尾に追加した（既存の試験は変更していない） |
| `docs/phase-4-record.md`・`docs/README.md`・`docs/roadmap.md` | 本記録と状態の表示 |
| `docs/code-guide/README.md`・`docs/code-guide/overview.md` | ガイドの入口、照合したソースの範囲、全体構造の依存図への `providers` の追加 |

4A の Transport・外部トークン・Config、Phase 1〜3 のコード、Migration、`tests/` は変更していない（[コードの指紋](#4b-のコードの指紋) で確認）。

### 4B の主要な型・関数と所有権

| 型・関数 | 役割 | 所有権・借用 |
| --- | --- | --- |
| `decode::tasks`・`decode::projects` → `decode` | `serde_json::Deserializer::from_slice` を `serde_path_to_error::Deserializer` で包み、Seed で読む。失敗は `classify` で分類し、成功の後に `end()` で末尾を検査する | 本文は借用（`&[u8]`）。DTO は自分の `String` を所有し、本文を借用しない。予算は共有借用 |
| `Field<T>`・`FieldSeed` | `Missing`（既定値）・`Null`・`Value(T)`。`deserialize_option` の `visit_none`・`visit_some` で `Null` と `Value` を区別する | 値を所有 |
| `Object<T>`・`ObjectVisitor` | `deserialize_map` を呼び、`visit_map` から `MapAccessDeserializer` で derive の DTO を読む。配列を構造体として受理させない | — |
| `BoundedVec<T, N>`・`BoundedSeed`・`push_within` | N 件まで読み、N + 1 件目は `IgnoredAny` で有無だけを確かめる。容量は 4 から倍にし、N で止める（`reserve_exact`）。`size_hint` は使わない | Seed は要素ごとに `Copy` |
| `TasksPageSeed`・`TaskSeed`・`LabelsSeed` | Tasks のページ・要素・`labels` を手書きの `visit_map`・`visit_seq` で読む。キーは `KeySeed` で照合し、重複は `read`・`read_seed` が値を読む前に `duplicate_field` にする | `&'b LabelBudget` を保持し、下へ貸す |
| `LabelBudget`・`LabelLimit` | `remaining: Cell<u32>`・`exceeded: Cell<Option<LabelLimit>>`。`is_exhausted`、`accept()`（内部で `checked_sub(1)`。0 では状態を変えずに `Err(LabelLimit::Total)`）、`exceed`、`take_exceeded`（`Cell::take`）、`accepted`（`TOTAL − remaining`）、試験専用の `with_remaining`。R1-N03 で変更した（旧 `after_one` と `accept(after)`。[R1 への対応](#4b-の独立レビュー-r1-への対応)） | 呼び出し元が所有し、ページごとに共有借用で貸す。`Cell` を持つため `Sync` でない |
| `classify`・`kind_of` | `take_exceeded` を先に見て、`Category` と `SafePath` で 6.4 節の表を引く | serde_json のエラーは分類の後に破棄する |
| `SafePath::from_path`・`Step` | `Segment` を 1 つずつ変換する。添字はそのまま、キーは許可リストと完全一致するときだけその `&'static str`、それ以外は `Unknown`（`?`） | 入力の文字列を保持しない |
| `PageError`・`PageErrorKind` | 種類（6 コード）、位置、`#[source]` の `DomainError`。`Display` は種類ごとの固定の英文 | `Clone`・`Debug` が示すのは固定値、添字、フィールド名だけ |
| `convert::tasks`・`convert::projects` → `parts` → `convert_*` | `enumerate` で位置（`At`）を作り、`collect::<Result<Vec<_>, _>>()` で集める | DTO を move で分解し、`String`・`Vec` を Domain に移す |
| `time::parse_date`・`time::parse_local_datetime` | バイト単位で形式を確かめてから chrono で解析し、`check_date`・`check_local` を通す | — |

### 4B の設計判断と根拠

承認済みの仕様の範囲内で、仕様が明示していない次の点を決めた。仕様の変更ではないが、レビューで確認を受ける。

| 判断 | 根拠 |
| --- | --- |
| `LabelBudget` を `decode.rs` に置き、`dto.rs` の Seed が `decode` の `LabelBudget`・`LabelLimit` を使う（2 つのモジュールが互いの型を使う） | 2.2 節の配置（`LabelBudget` は `decode.rs`、Seed は `dto.rs`）に従った。同じ親の非公開の子モジュールどうしで、公開範囲は広げていない |
| `Field<T>` の `Deserialize` を `FieldSeed<PhantomData<T>>` で実装し、`labels` は `FieldSeed<LabelsSeed>` で読む | 3 状態の区別を、derive の経路と Seed の経路（`results`・`labels`）で 1 つの実装にするため |
| `PageDto<T>` は derive とし、Projects のページは `Object<PageDto<Object<ProjectDto>>>` で読む | 6.4 節の「Projects は derive のままとする」。最上位も `Object` で包み、配列を受理しない |
| Tasks のページと要素は、`deserialize_map` を呼ぶ手書きの Seed で読む（`Object` を経由しない） | 6.4 節の「Tasks のページと要素は、手動の `DeserializeSeed` が `deserialize_map` を呼ぶ」 |
| `results`（`labels`）の容量は 4 から倍にし、200（1,024）で頭打ちにする。`reserve_exact` で上限を超える容量を要求しない | 6.4 節の「容量は最大 N 件分」と「`size_hint` で事前に確保しない」。最初から N 件分を確保すると、小さなページでも N 件分を使う |
| 予算の確認は要素を読む前、消費は `String` を読めた後（R1-N03 の後は `is_exhausted` と引数のない `accept()`。初回は `after_one` と `accept(after)`） | 6.4 節の手順。読み取りに失敗した要素は数えない |
| 1,024 件に達し、かつ残りが 0 のときは `PerTask` を記録する | 6.4 節の「(1) を優先」 |
| `exceeded` は `classify` が `take` で取り出す | 同じ予算で次のページをデコードしたとき、前の上限が残って分類を誤らないため |
| `PageError` は 4B の内部の型とし、4C の `TodoistError` の付帯情報（`page`・`items_before`・`labels_before` など）を持たない | 4C を先に実装しない。4C は種類・コード・位置・source と `LabelBudget::accepted` から組み立てられる |
| Provider が検出した失敗（欠損、許されない `null`、各形式に禁止の属性、Due の種別の組み合わせ、Fixed の `Z` 以外）は `invalid_field`、Domain の生成関数・解析関数の失敗は `invalid_value`（source に `DomainError`） | 6.4 節（欠損・`null` は `invalid_field`）と 6.5 節（Domain の検証失敗は `invalid_value`）。6.5 節の Due の判定表は「`invalid_field` または `invalid_value`」 |
| 位置は、1 属性だけを受け取る生成関数・解析関数の失敗ならその属性、複数の属性を見る生成関数（`TodoistTask::new`・`TodoistProject::new`・`Due::new`・`Duration::new`）の失敗ならそのオブジェクト | `DomainError` からは、組み合わせの失敗を属性に写せないため。属性名は固定の `&'static str` |
| Due の種別は、`timezone` の 3 状態と、`date` に `T` があるかで選ぶ。形式の検査は解析関数に任せる | 6.5 節の判定表。`T` は種別を選ぶためだけに使い、形式の検査を重複させない |
| Fixed は、末尾が大文字の `Z` であることを Provider で確かめてから `parse_rfc3339_utc` を呼ぶ（B4-1 の承認で、区切りが大文字の `T` であることも確かめるよう変更した。[B4 の反映](#4b-の追加判断-b4-1b4-6-の反映)） | 6.5 節・Q-13。共通の解析関数は変えない |
| `parse_date`・`parse_local_datetime` は、chrono の前にバイト単位で形式を確かめる。小数が 10 桁以上なら chrono の前に `FractionDigits` | chrono の `%Y` は符号や 5 桁以上の年も読み、`%.f` は 10 桁目以降を捨てるため。小数の扱いは `parse_rfc3339_utc` と同じ |
| 容量の観測に、`#[cfg(test)]` の `thread_local!` の `PEAK_CAPACITY`（`push_within` が更新）を置く | 10.2 節の「`cfg(test)` の観測用の関数で容量を確認する」。試験以外のビルドには含まれない |
| `src/lib.rs` で、試験以外のビルドに限り `providers` の `dead_code` を `expect` する | 4A の `transport` と同じ。4C で利用者ができると「満たされない期待」の警告になり、CI（`-D warnings`）で削除を強制する |

### 4B の仕様との照合で見つかった事項（報告）

仕様は変更していない。B4-1〜B4-3 は確認を求める事項、B4-4 は訂正の提案、B4-5・B4-6 は記録である。下表は報告の時点の記録で、2026-12-15 にユーザーが B4-1〜B4-4 の判断を承認した。判断と反映は [B4 の反映](#4b-の追加判断-b4-1b4-6-の反映) にある。

| ID | 箇所 | 事項 | 現在の実装と選択肢 |
| --- | --- | --- | --- |
| B4-1 | 6.5 節の日時の表（Fixed の「受理する形式」） | 表の形式は `YYYY-MM-DDTHH:MM:SS` と任意の小数、末尾が大文字の `Z` である。一方、解析に指定された既存の `parse_rfc3339_utc`（chrono 0.4.45 の `parse_from_rfc3339`）は、日付と時刻の区切りに小文字の `t` と空白も受理する。このため `2026-12-15t01:30:00Z`・`2026-12-15 01:30:00Z` は Fixed として受理される（試験 `a_fixed_due_date_uses_the_common_rfc_3339_parser` で現状を固定した） | 現在は (a)。(a) このままとする（6.5 節の「末尾が大文字の `Z` であることを Provider で確かめてから `parse_rfc3339_utc` を呼ぶ」のとおり。値は同じ瞬間になる）。(b) Provider で 11 文字目が大文字の `T` であることも確かめ、他は `invalid_field` にする（形式の列に合わせる。共通の解析関数は変えない） |
| B4-2 | Phase 2 の Projects の表（`folder_id`） | 個人用の `folder_id` は「個人用の定義に属性なし」「個人用は NULL」とあり、属性がある場合の扱いは明記されていない（`inbox_project` は、ワークスペース用で属性があれば変換エラーと明記） | 現在は (a)。(a) 個人用で `folder_id` が欠損以外（`null` を含む）なら `invalid_field` とする（`inbox_project` の規則と対称）。(b) 値を無視して NULL とする。なお、ワークスペース用の `parent_id` は表に「`null` のみ」とあるため、文字列を `invalid_field` にしている |
| B4-3 | 2.2 節・6.5 節（`domain::time` の解析関数の追加） | `parse_date`・`parse_local_datetime` の失敗を表すため、公開の `enum DomainError` に `Date`・`LocalDateTime` を追加した。どちらもフィールド名の `&'static str` だけを持ち、値を含まない。既存の列挙子と `Display` は変えていない。IE の中で `DomainError` を網羅的に `match` する箇所はない | 既存の `Rfc3339` は形式の名前が違うため流用しなかった。公開インターフェースへの追加として承認を求める |
| B4-4 | 6.4 節の「可変長の値の確認」の未知のフィールドの行（「入れ子の深さは serde_json の既定の 128 で制限される」）と［事実］「serde_json は既定で、入れ子の深さを 128 に制限する」 | serde_json 1.0.154 は、`deserialize_ignored_any` の値を再帰せずに読み飛ばし（`ignore_value`）、深さの上限を適用しない。未知の属性の下の 10,000 段の配列は受理される（試験で確認）。読み飛ばしはコールスタックを使わず、入れ子の記録は 1 段あたり 1 バイトで本文の大きさに抑えられる。読み飛ばす数値の範囲も検査しない（`1e400` も受理）。IE が値を読む属性では、入れ子は 1 段目で型不一致になる。このため、現在の DTO の形では `invalid_json` の「入れ子が深すぎる」は起きない | 安全性への影響はない（再帰しない）。6.4 節の 2 箇所の記述の訂正を提案する |
| B4-5 | 6.4 節の分類表（`Syntax`・`Eof` の位置は「問わない」） | 構文エラーの位置は、serde_path_to_error がその時点で入っていた位置になる（`{` だけなら `?`、`[,]` なら `results[0]`）。分類は表のとおり `invalid_json` | 記録だけ。位置は許可リストの規則で作るため、入力を含まない |
| B4-6 | 6.2 節の手順 6・7 | `next_cursor` の空文字・1,024 バイト超・循環と、ID の重複は、ページングの手順（4C）で検査する。4B は `next_cursor` の欠損を `invalid_cursor`、`null` を `None` とし、文字列をそのまま返す | 4C で実装する |

### 4B の検証結果

初回の検証の時点（コードの指紋 `cae03591…`）の記録。追加判断の反映後の再検証は [B4 の反映](#再検証の結果b4-の反映) にある。

#### 環境とコマンド

- 2026-12-15、macOS 26.6.2（arm64）、rustc・cargo 1.100.1、clippy 0.1.100、PostgreSQL 18.7（Homebrew）。エージェント（Claude Code）の Bash ツールで実行した。
- 対象は `phase-4/4b-todoist-dto` の作業ツリー（HEAD `5e2ec47f06ac3c317803b926be84d24edf28603c`、4B の差分は未コミット）。コードの指紋は [4B のコードの指紋](#4b-のコードの指紋) のとおり。

| コマンド | 結果 |
| --- | --- |
| `cargo fmt --all --check` | PASS |
| `cargo clippy --locked --all-targets -- -D warnings` | PASS |
| `cargo clippy --locked --all-targets --features postgres-tests -- -D warnings` | PASS |
| `cargo test --locked` | PASS（ライブラリ 243 件、`main` 0 件、CLI 11 件、doctest 0 件。ライブラリの親の実行の件数で、子プロセスでの再実行 4 回は含めない） |
| `IE_TEST_POSTGRES_BIN=/opt/homebrew/opt/postgresql@18/bin IE_TEST_SOCKET_DIR=<scratchpad>/pg cargo test --locked --features postgres-tests --test postgres` | PASS（140 件。子プロセスでの再実行 3 回は含めない。Phase 4A からの回帰なし。終了後、ソケットディレクトリは空で、`ipcs -m` に共有メモリは残っていない） |
| `cargo doc --no-deps --document-private-items` | 4B の新規ファイルに警告なし。既存のファイル（`storage` など）の Rustdoc の警告は 4B の前からあり、対象外 |
| 製品コードの `unwrap`・`expect`・`panic!`・`unsafe`・`clone` の検索（`src/providers/todoist/{mod,dto,decode,convert}.rs`、`src/domain/time.rs` の追加分） | 該当なし |
| DTO の `derive` の確認（`src/providers/todoist/dto.rs`） | `Debug` の derive なし（`Default`・`Deserialize` と、Seed の `Clone`・`Copy` だけ） |

ライブラリの試験は 4A の完了時の 194 件から 243 件になった（Domain 2、DTO 14、デコード 8、変換 25）。Provider の 47 件は約 0.3 秒で終わる。

#### 文書の検証

| 検証 | 対象・方法 | 結果 |
| --- | --- | --- |
| `git diff --check` | 追跡ファイルの差分 | PASS |
| 未追跡ファイルの行末空白・末尾の空行 | `git diff --no-index --check /dev/null <file>` を未追跡の全ファイル（`src/providers/` の 9 ファイル、`docs/code-guide/todoist-provider.md`）に実行 | PASS |
| 相対リンクと見出しアンカー | ルート README と `docs/` の Markdown 計 21 文書（作成・更新した 6 文書と、それらを参照し得る他の文書）。Python 3 の自作スクリプトで、フェンスの外の相対リンクのパスの存在と、Markdown の見出しから GitHub の規則で作ったアンカーを照合した。壊れたリンク・アンカーを検出することを別のファイルで確認した | PASS（相対リンク 802 件、失敗 0） |
| Mermaid の構文解析 | 新規の [Todoist Provider のガイド](code-guide/todoist-provider.md) の 10 図と、更新した [全体構造](code-guide/overview.md) のモジュール依存図 | NOT RUN。この環境に Mermaid のパーサーがなく、npm からの取得にはユーザーの許可が要るため。予約語、`;`・`#`、引用の要るラベルを目視で確かめたが、パーサーによる検証の代わりにはしない。4A では Mermaid 11.12.2 で構文解析した（B4 の反映で実施して PASS。[再検証の結果](#再検証の結果b4-の反映)） |

### 4B の試験項目との対応

[詳細仕様 10.2 節](phase-4.md#102-試験項目) の 4B の行（DTO、変換）、`labels` の上限（N-1）とラベルの累積件数（N-3）の行の 4B の項目、[11 章](phase-4.md#11-実装区分) の 4B の終了条件（Phase 2 の変換表・状態表の全行、6.4 節の分類表の全行）と試験の対応。試験名の前の `dto::`・`decode::`・`convert::` は `src/providers/todoist/` の各モジュールの `tests.rs`、`domain::` は `src/domain/tests.rs` を表す。2026-12-15 の追加判断 B4-1〜B4-4 の反映後の試験に合わせて更新した。すべて `cargo test --locked` で PASS。

#### 6.4 節の分類表

| 行 | 試験 | 結果 |
| --- | --- | --- |
| `Syntax`・`Eof`・`Io`（位置は問わない）→ `invalid_json` | `decode::the_classification_table_row_by_row`（3 分類 × 6 つの位置）、`decode::bodies_are_classified_by_the_table`（区切りの誤り、`nul`、コロンの欠落、途中で切れた本文、空の本文、`{`、UTF-8 でないバイト、対のないサロゲート、`f64` を超える数）。`Io` は `from_slice` では起きないため、表の関数の試験だけで確かめた | PASS |
| `Data`・空 → `invalid_page` | 同 2 件（最上位が `[]`・数値・文字列・`null`・真偽値）、`dto::only_objects_are_read_as_pages_items_and_nested_objects` | PASS |
| `Data`・`results`（配列でない、201 件以上）→ `invalid_page` | 同 2 件（`{}`・数値・文字列・真偽値）、`dto::the_201st_item_fails_the_page_without_being_built` | PASS |
| `Data`・`next_cursor`（文字列・`null` でない）→ `invalid_cursor` | 同 2 件（数値・真偽値・配列・オブジェクト、200 段の配列） | PASS |
| `Data`・`results[i]`（オブジェクトでない、属性の重複）→ `invalid_field` | 同 2 件（要素が数値）、`dto::only_objects_are_read_as_pages_items_and_nested_objects`、`dto::a_repeated_attribute_is_rejected`（Projects の 19 属性、Tasks の 21 属性、Due・Deadline・Duration の属性） | PASS |
| `Data`・`results[i].<属性>` 以下（1,025 件目のラベルを含む）→ `invalid_field` | 同 2 件（`results[1].name`、`results[2].due.date`）、`dto::the_1025th_label_fails_the_page_without_being_built`、`dto::labels_must_be_an_array_of_strings`（要素は `results[i].labels[j]`）、`convert::*_of_another_type_are_rejected` | PASS |
| `Data`・上記以外 → `invalid_page` | `decode::the_classification_table_row_by_row`（`?`、`id`、`results.?`、`results.id`、`next_cursor[0]`、`[0]`）。本文からは到達しない（未知のキーの値は `IgnoredAny` で読み飛ばし、`Data` のエラーにならない） | PASS（表の関数） |
| ラベルの上限を表より先に分類（`Total` → `too_many_labels`、`PerTask` → `invalid_field`、位置 `results[i].labels`） | `decode::a_label_limit_comes_before_the_table`、`dto::one_budget_accepts_a_million_labels_over_the_pages_of_a_fetch`、`dto::the_task_limit_is_reported_when_both_limits_meet` | PASS |
| 末尾の余分なデータ → `invalid_json`（空白は許す） | `decode::nothing_but_white_space_may_follow_the_page`（空白 3 通りは受理、`x`・`{}`・` []`・`null`・`1`・`,`・`}` は拒否、位置なし） | PASS |
| 変換での検出（`results` の欠損・`null` → `invalid_page`、`next_cursor` の欠損 → `invalid_cursor`、属性の欠損・`null` → `invalid_field`） | `convert::results_and_next_cursor_are_checked_at_the_page`、`convert::required_*`・`convert::nullable_*` | PASS |
| 未知の属性の深い入れ子（B4-4。128 段を超えても受理、前後の既知の属性を正しく読む、中の不正な JSON は `invalid_json`） | `decode::unknown_attributes_are_skipped_at_any_depth`、`decode::bodies_are_classified_by_the_table`（10,000 段） | PASS |
| 安全な位置（R-4。許可リストの属性名と添字だけ、それ以外は `?`） | `decode::positions_keep_only_known_names_and_indexes`（未知のキーとその下は `results[1].?`、大文字や空白を含む名前は `?`（完全一致）、許可リストの名前はその形式が読まない属性でも名前のまま、入力のキーは `Debug` にも残らない） | PASS |

#### Phase 2 の属性表・変換表・状態表

| 表・行 | 試験 | 結果 |
| --- | --- | --- |
| Projects の全属性（個人用・ワークスペース用） | `convert::a_personal_project_keeps_every_attribute`、`convert::a_workspace_project_keeps_every_attribute`（オフセット付きの日時を UTC の同じ瞬間に） | PASS |
| Projects の必須・NULL 可 | `convert::required_project_attributes_are_present_and_not_null`、`convert::nullable_project_attributes_are_present` | PASS |
| Projects の型（文字列、`i32`、真偽値。`0`・`1`・`"true"`・`1.0`・`1.5`・`1e3`・範囲外を拒否） | `convert::project_attributes_of_another_type_are_rejected`、`convert::project_values_are_kept_as_given`（`i32` の境界、空文字の保持） | PASS |
| Projects の 2 形式（`workspace_id` の有無、`parent_id`・`folder_id`・`inbox_project` の各形式の扱い） | `convert::each_project_form_has_its_own_attributes`、`convert::a_personal_project_has_no_folder_id`（B4-2: 個人用の `folder_id` の欠損・`null`・値と、ワークスペース用の契約） | PASS |
| Inbox の変換表（6 行） | `convert::the_inbox_table_row_by_row` | PASS |
| Projects の Domain の検証（空の ID、日時の形式・精度・閏秒） | `convert::project_values_are_checked_by_the_domain` | PASS |
| Tasks の全属性（`labels` の `"NULL"`・空文字・非 ASCII を含む） | `convert::a_task_keeps_every_attribute` | PASS |
| Tasks の必須・NULL 可・型（`i16`・`i32` の範囲外、`due`・`deadline`・`duration` がオブジェクトでない） | `convert::required_task_attributes_are_present_and_not_null`、`convert::nullable_task_attributes_are_present`、`convert::task_attributes_of_another_type_are_rejected`、`convert::task_values_are_kept_as_given` | PASS |
| Tasks の Domain の検証（空の ID、優先度 1〜4、日時） | `convert::task_values_are_checked_by_the_domain` | PASS |
| Due の判定表（Date・Floating・Fixed） | `convert::due_kinds_follow_the_decision_table`（`timezone` の `null`・欠損、`lang` の欠損・`null`・値） | PASS |
| Due の判定表の「上記以外の組み合わせ」 | `convert::due_combinations_outside_the_table_are_rejected`（Floating・Fixed の `timezone` の欠損、`Z` 以外のオフセット、`+00:00`・`-00:00`、小文字の `z`、日付だけに `timezone`、空のゾーン名、解析できない形式）、`convert::a_fixed_due_date_is_written_with_upper_case_t_and_z`（B4-1: 大文字の `T`・`Z` の受理、小文字の `t`・空白・小文字の `z`・数値のオフセットの拒否、精度・閏秒・範囲の契約） | PASS |
| Due ありのメタデータ（`is_recurring`・`string` は必須、`lang` は任意） | `convert::a_due_date_has_its_required_attributes` | PASS |
| Deadline の状態 | `convert::deadline_states` | PASS |
| Duration の状態 | `convert::duration_states`（`amount` の欠損・`null`・文字列・小数・`i32` の範囲外は `invalid_field`、0・負は `invalid_value`。`unit` の欠損・`null`・数値は `invalid_field`、未知の値は `invalid_value`） | PASS |
| 日時の精度（小数 0〜9 桁、10 桁、マイクロ秒未満、閏秒、4 桁の年の両端） | `convert::due_dates_are_exact_to_the_microsecond`、`domain::dates_are_read_only_in_the_form_yyyy_mm_dd`、`domain::local_date_times_are_exact_and_have_no_offset` | PASS。範囲外は、4 桁の年の形式では PostgreSQL の下限（紀元前 4714 年）に届かず、本文からは起きない。`check_date`・`check_local` を通ることは解析関数のコードで確認した |

#### 10.2 節の DTO・N-1・N-3 の 4B の項目とユーザーの指示の項目

| 項目 | 試験 | 結果 |
| --- | --- | --- |
| 欠損・`null`・型不一致・範囲外の整数・重複・未知の属性の無視・`labels` の `null` 要素 | `convert::required_*`・`nullable_*`・`*_of_another_type_are_rejected`、`dto::a_repeated_attribute_is_rejected`、`dto::unknown_attributes_are_skipped`（各階層、値を問わず、繰り返しも可）、`dto::labels_must_be_an_array_of_strings` | PASS |
| オブジェクト以外の入力の拒否（最上位・要素・入れ子に `[]`・`[1, 2]`・数値・文字列） | `dto::only_objects_are_read_as_pages_items_and_nested_objects`、`dto::arrays_in_the_order_of_the_fields_are_not_objects`（素の derive は `[]` と `[30, "minute"]` を受理し、`Object` と Seed は拒否することを対比） | PASS |
| `results` の 0・1・199・200 件の受理と 201 件の拒否（201 件目の DTO を作らない） | `dto::a_page_holds_up_to_200_items`（容量は 200 以下、満杯で 200）、`dto::the_201st_item_fails_the_page_without_being_built`（要素の生成は 200 回、201 件目が `[]` でも `invalid_page`、その後の不正な本文は解析しない） | PASS |
| `size_hint` で確保しない | `dto::no_capacity_is_taken_from_a_size_hint`（100 万件を示す `size_hint` でも容量 4 以下） | PASS |
| `labels` の 0・1・1,024 件の受理と 1,025 件の拒否（`invalid_field`、`results[i].labels`） | `dto::a_task_holds_up_to_1024_labels`（0・1・1,023・1,024、容量 1,024 以下）、`dto::the_1025th_label_fails_the_page_without_being_built`（1,025 件目がオブジェクトでも `labels` で失敗＝`String` として読まない。その後の不正な本文は解析しない。受理は 1,024 件で、同じ予算で次のページを読める） | PASS |
| 巨大な配列の早期拒否（1 タスクに 100 万件の空文字列） | `dto::a_million_labels_in_one_task_stop_at_the_1025th`（本文は 32 MiB 未満、受理は 1,024 件、容量の最大は 1,024） | PASS |
| 200 タスク × 1,024 件のページの受理 | `dto::a_page_of_200_tasks_with_1024_labels_each_is_accepted`（204,800 件） | PASS |
| 複数ページで 1 つの予算を共有し、累積 999,999・1,000,000 件を受理、1,000,001 件目を `too_many_labels`（`String` を作らない） | `dto::one_budget_accepts_a_million_labels_over_the_pages_of_a_fetch`（4 ページ × 204,800 件、5 ページ目 180,799 件で 999,999 件、次で 1,000,000 件。1,000,001 件目は `{}`・`"a"`・3 件の配列でも `results[0].labels` で失敗し、受理件数は 1,000,000 のまま、容量の最大は 0） | PASS |
| 残り 0 での空の `labels` と `labels` のないタスクの受理 | 同上 | PASS |
| N-1 と N-3 の独立と優先順位 | `dto::the_1025th_label_fails_the_page_without_being_built`（累積は上限未満で `invalid_field`）、`dto::one_budget_accepts_a_million_labels_over_the_pages_of_a_fetch`（1,024 件未満のタスクで累積だけが超えて `too_many_labels`）、`dto::the_task_limit_is_reported_when_both_limits_meet`（998,976 件の後のタスクの 1,025 件目は両方に当たり `invalid_field`、位置 `results[176].labels`） | PASS |
| 変換の途中の失敗で部分的なページを返さない | `convert::one_invalid_item_fails_the_whole_page`（最初の不正な要素のエラーだけを返す） | PASS |
| 所有権の移動（複製しない） | `convert::strings_and_labels_move_without_a_copy`（DTO と Domain の `String`・`Vec` のバッファのアドレスが一致） | PASS |
| 秘密情報（目印のラベル名・値・未知のキーと値・カーソル・末尾のデータが、エラーの `Display`・`Debug`・`{:#?}`・source chain と、全ターゲット TRACE の `tracing` の記録に現れない） | `decode::no_error_or_record_shows_input`（15 種の本文と `too_many_labels`・Projects の Domain エラー。記録の件数も照合）、`decode::only_domain_errors_have_a_source`、`decode::codes_and_messages_are_fixed` | PASS |

### 4B の未検証事項

| 項目 | 結果 | 理由・予定 |
| --- | --- | --- |
| 3 OS（macOS・Windows・Ubuntu）の CI | NOT RUN | コミットと push をしていない（ユーザーの指示による）。11 章の各区分の終了時の確認 |
| Windows・Ubuntu での通常試験 | NOT RUN | 上の CI で確認する。4B の処理に OS 固有の部分はない |
| 独立レビュー | NOT RUN | 次の工程（別のエージェント） |
| ユーザーによる主要コードの理解確認・最終承認 | 未実施 | 独立レビューの後 |
| 4C の項目（ページをまたいだ超過で `labels_before` が 1,000,000・`page` が 5、再試行による二重計数がないこと、失敗の記録とログ、`next_cursor` の空文字・長さ・循環、ID の重複、期限の確認） | N/A | 4C の範囲（10.2 節・6.2 節） |
| 負荷試験 S4 などのメモリの実測 | NOT RUN | 4D |
| 実 Todoist の応答のデコード | N/A | 対象外（Phase 8）。試験の本文は仕様と Phase 2 の表から作った |

### 4B の残存リスク

- ヒープの使用量は、件数と本文の上限からは厳密に決まらない（6.6 節）。4B が保証するのは、件数の上限と、上限を超える要素・容量を作らないことだけである。
- `due.date` の Fixed は、共通の解析関数の仕様で小文字の `t`・空白の区切りも受理する（B4-1）。2026-12-15 追記: B4-1 の承認で、Provider が大文字の `T`・`Z` 以外を拒否するようにした（[B4 の反映](#4b-の追加判断-b4-1b4-6-の反映)）。
- 未知の属性の値は深さを問わず読み飛ばす（B4-4）。再帰しないためスタックは溢れないが、読み飛ばしの時間は本文の大きさに比例する（本文は 32 MiB で抑えられる）。
- 試験以外のビルドの `dead_code` の `expect` は、4C で Provider を使った時点で外す必要がある（CI が警告で知らせる）。
- 4B のコードの呼び出し元は試験だけで、Transport・ページングとの組み合わせは 4C まで確かめられない。

### 4B のコードの指紋

初回の検証時点（B4 の反映の前）の指紋。反映後の指紋は [差分とコードの指紋（B4 の反映）](#差分とコードの指紋b4-の反映) にある。

[4A のコードの指紋](#コードの指紋) と同じ方法で、製品コード・試験コード・依存関係・ツールチェーンの 86 ファイル（`src` 61、`tests` 16、`migrations` 5、`build.rs`、`Cargo.toml`、`Cargo.lock`、`rust-toolchain.toml`。追跡・未追跡を含む）を対象にした。

```sh
git ls-files -z --cached --others --exclude-standard -- src tests migrations build.rs Cargo.toml Cargo.lock rust-toolchain.toml \
  | xargs -0 shasum -a 256 | LC_ALL=C sort -k2 | shasum -a 256
```

| 対象 | ファイル数 | 指紋（SHA-256） |
| --- | --- | --- |
| 基点 `5e2ec47f06ac3c317803b926be84d24edf28603c`（Git の blob から計算） | 77 | `7bd3a154bcbafcf614b66bad916749b71663b568e4e763449161d04c6b4277fb`（[4A の完了記録](#完了記録に伴う最終差分) の「コメント訂正後の指紋」と一致） |
| 4B の作業ツリー（macOS、改行の変換なし） | 86 | `cae0359121d5ae9ae4f44a04ae5c89f6d65b6cca7b82c3648aacddcb5ca217ca` |

基点と作業ツリーの一覧を比べると、71 ファイルは同一で、変更 6・新規 9 ファイルは次のとおり。

| ファイル | 区分 | SHA-256 |
| --- | --- | --- |
| `Cargo.lock` | 変更 | `bc42348f69ce3294daf7d32f25fee909dbd153ec41cdccbb82651abe781c136a` |
| `Cargo.toml` | 変更 | `ec4125d9a745ee576ae1699c2d563df8dd098b447c4e7d6cc63cbf08836f6c80` |
| `src/domain/error.rs` | 変更 | `35a7fa8469cf5495a06aa52434f4004d596b70b3f40a9dddc8e8ecc459a894ea` |
| `src/domain/tests.rs` | 変更 | `477e3eccfa4c98e535b708d922d987f630fcc770a8311bf5b6b6c1f5d8912fdd` |
| `src/domain/time.rs` | 変更 | `70197589b9ec6bcb8730edbffe37a5f65cf120ccb0b3e2cb9fd31708c417c1ac` |
| `src/lib.rs` | 変更 | `88a6e7e536c4f1b952afd9b5e520ccb60b30a447a6ecb3a9b2d19d20464b96c0` |
| `src/providers/mod.rs` | 新規 | `c36625d569603a5b97fb2180c439ec6204e5a2a29fd120d07fa97be7b602bc4e` |
| `src/providers/todoist/convert.rs` | 新規 | `f6b82fda03741a269a2b1b132de34d92db969eefc252ff1cf754b9cfbd977157` |
| `src/providers/todoist/convert/tests.rs` | 新規 | `1b5eee643c81f25917e4f1e9700c1909af4acdbc9320ab456aaaa1fd56af97b5` |
| `src/providers/todoist/decode.rs` | 新規 | `74381b3bbb6d9cadb45c9cd101c0b9c94965d10a39b787c5574d8a5dd766fb49` |
| `src/providers/todoist/decode/tests.rs` | 新規 | `6c7e2d1c97f089c6ee07db78d72d87bc3d90d66c75f857a4dd33278333620ec8` |
| `src/providers/todoist/dto.rs` | 新規 | `438055f425d57aee0b946cd6eef2648a05b6d43dd0df274cd85b544fdb37b427` |
| `src/providers/todoist/dto/tests.rs` | 新規 | `d52c75c8d61f3fda831349b7372471b97bebe5e96e86e29756ae74990e45c116` |
| `src/providers/todoist/mod.rs` | 新規 | `18c920564a5467cf11ac064bd4be38009e357d98619e921ec5842adf4722dd97` |
| `src/providers/todoist/test_support.rs` | 新規 | `b098177db5a48ca5ee95d7573db8f23cc63b24438fa2686c9da416487dedb924` |

`src/domain/time.rs`・`error.rs`・`tests.rs`・`src/lib.rs` の差分は追加だけで、削除・変更された行はない（`git diff --numstat` の削除数 0）。文書は指紋の対象外である。

### Git の状態（4B の検証時点）

- ブランチ `phase-4/4b-todoist-dto`、HEAD `5e2ec47f06ac3c317803b926be84d24edf28603c`（`main`・`origin/main` と同じ。コミットなし）。
- 変更（未ステージ）: `Cargo.lock`、`Cargo.toml`、`docs/README.md`、`docs/code-guide/README.md`、`docs/code-guide/overview.md`、`docs/phase-4-record.md`、`docs/roadmap.md`、`src/domain/error.rs`、`src/domain/tests.rs`、`src/domain/time.rs`、`src/lib.rs`。
- 未追跡: `docs/code-guide/todoist-provider.md`、`src/providers/`。

### 4B の独立レビューへの引き継ぎ

B4 の反映の後の追加事項は [独立レビューへの引き継ぎ（B4 の反映の後）](#独立レビューへの引き継ぎb4-の反映の後) にある。

#### 重点

- 資源の上限: `BoundedSeed::visit_seq`・`LabelsSeed::visit_seq`・`push_within` で、N + 1 件目の値・`String` を作らないこと、容量が上限を超えないこと、`size_hint` を使わないこと。
- `LabelBudget`: 確認と消費の順序、`PerTask` の優先、`take_exceeded` による持ち越しの防止、`accepted` の溢れのなさ、共有借用の範囲（`Mutex`・`Arc`・グローバル変数がないこと）。
- 分類: `classify`・`kind_of` と 6.4 節の表の一致、`SafePath::from_path` の許可リストの照合（文字列化したパスを使わない）、serde_json のエラーを保持しないこと。
- 変換: Phase 2 の表との一致、`invalid_field` と `invalid_value` の区別、位置の規則、所有権の移動、部分的なページを返さないこと。
- 日時: `parse_date`・`parse_local_datetime` の形式と精度、既存の `parse_rfc3339_utc` の契約を変えていないこと、Fixed の `Z` の確認。
- [設計判断](#4b-の設計判断と根拠) と [報告事項](#4b-の仕様との照合で見つかった事項報告) B4-1〜B4-6。

#### 読む順

[コード読解ガイドの「最初に読むコード」](code-guide/todoist-provider.md#最初に読むコード) の順に読む。

1. `src/providers/todoist/decode.rs`（入口、分類、`LabelBudget`、`SafePath`、`PageError`）
2. `src/providers/todoist/dto.rs`（`Field`、`Object`、`BoundedVec`、Tasks の Seed）
3. `src/providers/todoist/convert.rs`（ページ、プロジェクト、タスク、Due・Deadline・Duration）
4. `src/domain/time.rs` の追加分と `src/domain/error.rs` の追加分
5. 試験: `src/providers/todoist/dto/tests.rs`、`decode/tests.rs`、`convert/tests.rs`、`test_support.rs`、`src/domain/tests.rs` の末尾 2 件

## 4B の追加判断 B4-1〜B4-6 の反映

2026-12-15 に、ユーザーが [4B の報告事項](#4b-の仕様との照合で見つかった事項報告) B4-1〜B4-4 の判断を承認した。B4-1 は選択肢 (b)、B4-2 は現在の実装の (a)、B4-3 は列挙子の追加、B4-4 は (a) である。B4-5・B4-6 は仕様を変えずに記録する。実装者は Claude Code（Claude Opus 5.5）。承認された範囲だけを変え、ほかの承認済み事項・Domain の既存の契約・DB スキーマ・依存関係は変えていない。仕様書の変更は [詳細仕様 16.F 節](phase-4.md#16f-4b-の追加判断-b4-1b4-6-の反映2026-12-15)、判断の経緯は [同 14 章](phase-4.md#14-追加承認が必要な事項) にある。4B は独立レビュー・3 OS の CI・最終承認の前で、**Completed ではない**。コミット・push・PR 作成はしていない。Phase 4C には着手していない。

### 判断と対応

| ID | 承認された判断 | 理由 | 変更 | 試験 |
| --- | --- | --- | --- | --- |
| B4-1 | (b) Fixed の `due.date` は、日付と時刻の区切りが大文字の `T`、末尾が大文字の `Z` の場合だけ受理する。検証は Provider で行い、`parse_rfc3339_utc` は変えない | 6.5 節の形式の列と Q-13 に合わせ、Fixed の形式を 1 つに定める。共通の解析関数は他の属性のためにオフセットと `t`・空白を受理するので、Provider 固有の制約は Provider に置く | [`convert.rs`](../src/providers/todoist/convert.rs) に `is_fixed_form`（11 バイト目が `T`、かつ末尾が `Z`）を追加し、`convert_due` の Fixed の分岐で `parse_rfc3339_utc` の前に呼ぶ。RFC 3339 の日付は 10 文字なので、解析関数が受理する文字列の区切りは必ず 11 バイト目にある | `convert::a_fixed_due_date_is_written_with_upper_case_t_and_z`（旧 `a_fixed_due_date_uses_the_common_rfc_3339_parser` を置き換え）、`convert::due_combinations_outside_the_table_are_rejected` |
| B4-2 | (a) 個人用 Project の `folder_id` は欠損だけを受理し、`null` を含めて属性があれば `todoist.invalid_field`。ワークスペース用は変えない | Phase 2 の「個人用の定義に属性なし」と、`inbox_project` の規則（定義にない属性があれば変換エラー）との対称性。実応答との整合は Phase 8 で確認する | 製品コードの変更なし（`convert_project` の `absent(&folder_id, ..)` のまま）。[Phase 2](phase-2.md#todoist-projects) と [詳細仕様 6.4 節](phase-4.md#64-dto-とデコード案) に受理条件を明記し、Phase 8 の確認事項に加えた | `convert::a_personal_project_has_no_folder_id`（新規）。`each_project_form_has_its_own_attributes` の個人用の `folder_id` の部分はこの試験に移した |
| B4-3 | `DomainError::Date(&'static str)`・`DomainError::LocalDateTime(&'static str)` の追加 | `parse_date`・`parse_local_datetime` の形式の失敗を、既存の `Rfc3339` と区別して示すため | 製品コードの変更なし（初回の実装のとおり）。[詳細仕様 6.5 節](phase-4.md#65-domain-への変換案) に明記した | 下の「B4-3 の確認」 |
| B4-4 | (a) 未知の属性の読み飛ばしは引き続き `IgnoredAny` とし、IE 独自の深さの上限を設けない | 読み飛ばしは再帰しないためスタックを溢れさせず、資源は本文の上限（32 MiB）で抑えられる。資源の消費は 4D の S12 で実測する | 6.4 節の記述を serde_json 1.0.154 のソースと試験に基づいて訂正し、4 つの事実を区別した。`PageErrorKind::InvalidJson` のコメントから「入れ子が深すぎる」を除き、IE が読む値は最大 4 段で 128 段の制限に届かないと記した。10.5 節に S12 を追加した | `decode::unknown_attributes_are_skipped_at_any_depth`（新規） |
| B4-5 | 記録だけ | 構文エラーの位置は、serde_json と serde_path_to_error が解析の失敗の時点で報告した位置による。分類は `todoist.invalid_json` のまま | 14 章に記録 | 既存の `decode::bodies_are_classified_by_the_table` |
| B4-6 | 記録だけ | カーソルの空文字・長さ・循環の検査は、6.2 節の手順 7 として Phase 4C で行う | 14 章に記録 | 4C |

### B4-1 の試験

`convert::a_fixed_due_date_is_written_with_upper_case_t_and_z`:

- 受理: `2026-12-15T01:30:00Z`、小数 1 桁・6 桁・9 桁（`…000` はマイクロ秒に一致）、4 桁の年の両端 `0000-01-01T00:00:00Z`・`9999-12-31T23:59:59.999999Z`。いずれも UTC の同じ瞬間とゾーン名を保つ。
- `todoist.invalid_field`（位置 `results[0].due.date`）: 区切りの小文字の `t`・空白・`_`、末尾の小文字の `z`、`+00:00`・`-00:00`・`+09:00`・`-05:00`、`Z` なし、`t` と `z` の両方、空白と `+00:00` の両方（計 13 通り）。
- 大文字の `T`・`Z` でも既存の契約で `todoist.invalid_value`: マイクロ秒未満（`SubMicrosecond`）、小数 10 桁（`FractionDigits`）、閏秒（`LeapSecond`）、2 月 30 日・24 時・区切りの後の不正な時刻（`Rfc3339`）。小数 0〜9 桁の境界は既存の `due_dates_are_exact_to_the_microsecond` が大文字の `T`・`Z` で確かめている。

`convert::due_combinations_outside_the_table_are_rejected` では、`Z` だけの `date` が `invalid_value` から `invalid_field` になった（11 バイト目がない）。代わりに、大文字の `T`・`Z` を持ち時刻が 1 桁の `2026-12-15T1:30:00Z` で `Rfc3339` を確かめる。

検査を元の「末尾が `Z` か」だけに一時的に戻すと、この試験は失敗した（`is_fixed_form` の 1 行を変えて実行し、元に戻した。戻した後のファイルの SHA-256 は変更の前と同じ）。

### B4-2 の試験

`convert::a_personal_project_has_no_folder_id`:

| 形式 | `folder_id` | 結果 |
| --- | --- | --- |
| 個人用 | 欠損（試験データに属性がないことも確かめる） | 受理、`folder_id` は `None` |
| 個人用 | `null`、`"77"`、`""`、`77`、`{}` | `todoist.invalid_field`（位置 `results[0].folder_id`） |
| ワークスペース用 | 欠損 | `todoist.invalid_field`（既存の契約） |
| ワークスペース用 | `null` | 受理、`None` |
| ワークスペース用 | `"77"` | 受理、`Some("77")` |

### B4-3 の確認

- 網羅的な `match`: `src`・`tests` の Rust コードに、`DomainError::…` を `=>`・`|` のパターンとする箇所はない（検索で 0 件）。利用は生成、`assert_eq!`・`matches!` の比較（`tests/postgres/repository.rs` の `Some(DomainError::Unknown(_))` など）、`downcast_ref`（`cli/mod.rs`）、`#[source]` だけで、列挙子の追加の影響を受けない。`DomainError` は `#[non_exhaustive]` のない公開の列挙型なので、外部のクレートが網羅的に `match` していれば影響を受けるが、IE のライブラリに外部の利用者はない。
- 渡す属性名: `Date`・`LocalDateTime` を作るのは `parse_date`・`parse_local_datetime` だけで、呼び出しは [`convert.rs`](../src/providers/todoist/convert.rs) の固定の `"due.date"`（2 箇所）と `"deadline.date"`（1 箇所）だけ。型は `&'static str` で、入力の文字列を入れられない。`Display` は「`<属性名> is not a date in the form YYYY-MM-DD`」などの固定文で、入力値を含まない。
- 既存の列挙子・`Display`・`Clone`・`Copy`・`PartialEq` は変えていない（`src/domain/error.rs` の差分は 4 行の追加だけ）。
- 秘密情報の試験 `decode::no_error_or_record_shows_input` は、目印を含む `due.date` が `LocalDateTime` の `invalid_value` になる本文を含み、`Display`・`Debug`・source chain・`tracing` に目印が現れないことを確かめている。

### B4-4 の根拠と試験

serde_json 1.0.154 の `src/de.rs` で確かめた事実（IE は `unbounded_depth` の feature を有効にしていない。`cargo tree -e features -i serde_json` で `default`・`std`・`raw_value` だけ）:

| 区別 | ソース | 4B での扱い |
| --- | --- | --- |
| 通常のデシリアライズの深さの制限 | `Deserializer::new` の `remaining_depth: 128` と、`deserialize_seq`・`deserialize_map` などが使う `check_recursion!` | IE が読む値の入れ子は最大 4 段で、届かない |
| `IgnoredAny` の反復的な読み飛ばし | `deserialize_ignored_any` → `ignore_value`（再帰しない 1 つのループ。`check_recursion!` を通らない） | 未知の属性は深さを問わず読み飛ばす。構文は検査し、数値の範囲は検査しない |
| 内部バッファのヒープ | `ignore_value` は開いた括弧の種類を `scratch: Vec<u8>` に 1 段 1 バイトで積む | 段数に比例し、本文の上限で抑えられる。容量はデコードの終わりまで残る |
| 入力の大きさに応じた CPU 時間 | 本文を 1 回たどる | 読み飛ばすバイト数に比例。1 ページのデコードの時間に含まれる |

`decode::unknown_attributes_are_skipped_at_any_depth`:

- 事実の固定: 配列 127 段は `serde_json::Value` に読め、配列 128 段・オブジェクト 128 段・配列とオブジェクトの混在 128 段は `Syntax` で失敗する。`IgnoredAny` は配列 100,000 段を読み飛ばす。
- 受理: 配列・オブジェクト・混在の 129 段（混在は 130 段）と 100,000 段、`1e400` を含む 200 段を、Tasks のページ・要素・`due` と Projects のページ・要素の未知の属性に、既知の属性の前（キー `0deep`）と後（キー `~deep`）の両方に置く。置き換えの前の本文で、各階層の最初と最後のキーであることを確かめる。変換の結果は深い属性のない同じページと等しく、`next_cursor` は `"c"`、ラベルの予算は 2 件だけ減る。
- `todoist.invalid_json`: 1,000 段の入れ子の中の、閉じない括弧、括弧の不一致、`nul`、末尾のカンマ、区切りのない値、先頭が 0 の数、文字列でないキー、コロンの欠落、値の欠落（9 通り）を、Tasks のページ（位置 `?`）と要素（位置 `results[0].?`）、Projects のページに置く。未知の属性の途中で終わる本文も同じ。
- 既存の `decode::bodies_are_classified_by_the_table` は、ページの未知の属性の 10,000 段の受理と、`next_cursor` の 200 段の入れ子の `invalid_cursor` を確かめている。

### 変更したファイル（B4 の反映）

| ファイル | 変更 |
| --- | --- |
| `src/providers/todoist/convert.rs` | `is_fixed_form` の追加、`convert_due` の Fixed の分岐とコメント（B4-1） |
| `src/providers/todoist/decode.rs` | `PageErrorKind::InvalidJson` のコメントの訂正（B4-4）。コードの変更なし |
| `src/providers/todoist/convert/tests.rs` | B4-1 の試験の置き換えと組み合わせの更新、B4-2 の試験の追加 |
| `src/providers/todoist/decode/tests.rs` | B4-4 の試験の追加（`serde::de::IgnoredAny` を使う） |
| `docs/phase-2.md` | 2026-12-15 の追記（`folder_id`、`due_datetime`、未確認事項） |
| `docs/phase-4.md` | 冒頭、6.4・6.5・10.2・10.5・11〜14・17 章、16.F 節 |
| `docs/phase-4-record.md` | 本節と、4B の既存の節の注記・試験の対応の更新 |
| `docs/code-guide/todoist-provider.md` | B4-1〜B4-4 の反映。LabelBudget の図のノード名 `call` を `lend` に変更（Mermaid の予約語で構文エラーだった。下の検証で検出） |

製品コードの変更は `convert.rs`・`decode.rs` の 2 ファイルだけである。今回の置換を逆にかけると、どちらも修正前の SHA-256（`f6b82fda…`・`74381b3b…`）に戻ることを確かめた。

### 再検証の結果（B4 の反映）

2026-12-15、macOS 26.6.2（arm64）、rustc・cargo 1.100.1、clippy 0.1.100、PostgreSQL 18.7（Homebrew）、Mermaid の解析は Claude Code の内蔵ブラウザ。エージェント（Claude Code）の Bash ツールで実行した。対象は `phase-4/4b-todoist-dto` の作業ツリー（HEAD `5e2ec47f06ac3c317803b926be84d24edf28603c`、未コミット）。

| 検証 | 結果 |
| --- | --- |
| `cargo fmt --all --check` | PASS |
| `cargo clippy --locked --all-targets -- -D warnings` | PASS |
| `cargo clippy --locked --all-targets --features postgres-tests -- -D warnings` | PASS |
| `cargo test --locked` | PASS（ライブラリ 245 件、`main` 0 件、CLI 11 件、doctest 0 件。子プロセスでの再実行 4 回は含めない）。ライブラリは初回の 243 件から B4-2・B4-4 の 2 件が増えた（B4-1 は置き換え）。Provider は DTO 14 件・デコード 9 件・変換 26 件 |
| PostgreSQL 結合試験（`IE_TEST_POSTGRES_BIN=/opt/homebrew/opt/postgresql@18/bin IE_TEST_SOCKET_DIR=<scratchpad>/pg2 cargo test --locked --features postgres-tests --test postgres`） | PASS（140 件。子プロセスでの再実行 3 回は含めない。終了後、ソケットディレクトリは空で、`ipcs -m` に共有メモリは残っていない） |
| 追加判断の試験 | PASS（`convert::a_fixed_due_date_is_written_with_upper_case_t_and_z`、`convert::due_combinations_outside_the_table_are_rejected`、`convert::a_personal_project_has_no_folder_id`、`decode::unknown_attributes_are_skipped_at_any_depth`）。B4-1 の検査を戻すと失敗することも確かめた |
| `git diff --check` と、未追跡ファイルの行末空白・末尾の空行（`git diff --no-index --check /dev/null <file>`） | PASS（未追跡は `src/providers/` の 9 ファイルと `docs/code-guide/todoist-provider.md`） |
| Mermaid の構文解析 | PASS。mermaid 11.12.2 の npm の tarball（MIT、793 ファイル、展開後 66,174,471 バイト、tarball 14,387,599 バイト、sha512 はレジストリの `dist.integrity` と一致）を `npm pack --ignore-scripts` で scratchpad の空のディレクトリに取得し、依存パッケージは取得していない。単体のバンドル `dist/mermaid.min.js`（SHA-256 `d0830a6c05546e9edb8fe20a8f545f3e0dc7c4c3134d584bad9c13a99d7a71e0`）を、scratchpad の確認用ページから内蔵ブラウザで読み込み、ルート README と `docs/` の Markdown 計 21 文書の Mermaid の全 41 図（新規 10 図を含む。flowchart 21・sequence 20。図があるのはコードガイドの 6 文書）を `mermaid.parse` で解析した。初回の解析で、新規のガイドの LabelBudget の図 1 件が構文エラー（ノード名 `call` が予約語）になり、`lend` に直して再解析し、全 41 図が通った。わざと壊した対照の 2 図がエラーになることも確かめた。確認用ページは `127.0.0.1` だけで一時的に配信し、検証の後に止めた |
| 相対リンクと見出しアンカー | PASS。ルート README と `docs/` の Markdown 計 21 文書の相対リンク 832 件のパスと見出しアンカーを、初回と同じ自作スクリプト（GitHub のアンカーの規則）で照合し、失敗 0 |
| 基点・修正前からの差分 | PASS（下の「差分とコードの指紋」） |
| コードの指紋の再計算 | PASS（同上） |

### 差分とコードの指紋（B4 の反映）

[4B のコードの指紋](#4b-のコードの指紋) と同じ方法で計算した。

| 対象 | ファイル数 | 指紋（SHA-256） |
| --- | --- | --- |
| 基点 `5e2ec47f06ac3c317803b926be84d24edf28603c` | 77 | `7bd3a154bcbafcf614b66bad916749b71663b568e4e763449161d04c6b4277fb` |
| 修正前（B4 の反映の前、初回の検証時点） | 86 | `cae0359121d5ae9ae4f44a04ae5c89f6d65b6cca7b82c3648aacddcb5ca217ca`（保存した一覧から再計算して一致） |
| 修正後（作業ツリー、macOS、改行の変換なし） | 86 | `a93ebb70ed31a015adfb9051619a7568ea2a730aa51e14ad5108b648e9c4a1d3` |

- 修正前から修正後: 82 ファイルは同一で、次の 4 ファイルだけが変わった。

| ファイル | SHA-256（修正後） |
| --- | --- |
| `src/providers/todoist/convert.rs` | `9fc8d8f67d1826fba04b7a939da8f0545a0054b9f6544ae4237ccec51222347b` |
| `src/providers/todoist/convert/tests.rs` | `3b337f84298bc81cb9d2d342473233c525cdfc627e07a987be3bf75ed0657576` |
| `src/providers/todoist/decode.rs` | `dd164ee40469c03dacbcce9e1812d0915423b6e1d59bbf8f4a2f1a2198380713` |
| `src/providers/todoist/decode/tests.rs` | `6e709ffafdc42b25d9dde82e18c6656e33413e596135b2d5285025761581e65d` |

- 基点から修正後: 71 ファイルは同一で、変更 6・新規 9 ファイルは初回の検証と同じ顔ぶれ。`src/domain/time.rs`・`error.rs`・`tests.rs`・`src/lib.rs` の差分は追加だけ（削除 0 行）、`Cargo.toml` は 4 行の追加と 1 行の削除（開発依存の `serde_json` の移動）、`Cargo.lock` は 1 行の追加で、今回は変わっていない。

### 未検証事項・残存リスク（B4 の反映の後）

| 項目 | 結果 | 理由・予定 |
| --- | --- | --- |
| 3 OS の CI、Windows・Ubuntu での通常試験 | NOT RUN | コミット・push をしていない（ユーザーの指示による） |
| 独立レビュー | NOT RUN | 次の工程 |
| ユーザーによる主要コードの理解確認・最終承認 | 未実施 | 独立レビューの後 |
| 負荷試験 S12（深い入れ子の未知の属性の解析時間とピーク RSS） | NOT RUN | 4D（10.5 節）。今回は追加だけ |
| 個人用 Project の `folder_id`、Fixed の `due.date` の区切りと末尾の実応答との照合 | NOT RUN | Phase 8（詳細仕様 12 章） |
| GitHub 上での Mermaid の描画 | NOT RUN | 構文解析は Mermaid 11.12.2 で PASS。描画は GitHub に push していないため未確認 |

- 未知の属性は深さを数えずに読み飛ばす。スタックは溢れないが、ヒープ（内部バッファ、1 段 1 バイト）と CPU 時間（読み飛ばすバイト数に比例）を使う。上限は本文の 32 MiB だけで、S12 の実測まで値は確定しない。
- 個人用 Project の応答に `folder_id` が現れると、その取得全体が `todoist.invalid_field` で失敗する（B4-2）。Fixed の `due.date` が小文字の `t` などで返ると、同じく失敗する（B4-1）。どちらも公開資料に基づく判断で、Phase 8 で確認する。
- [4B の残存リスク](#4b-の残存リスク) の、ヒープの使用量が件数の上限から厳密に決まらないこと、`dead_code` の `expect` を 4C で外すこと、4C まで Transport・ページングとの組み合わせを確かめられないことは変わらない。

### Git の状態（B4 の反映の時点）

- ブランチ `phase-4/4b-todoist-dto`、HEAD `5e2ec47f06ac3c317803b926be84d24edf28603c`（コミットなし）。
- 変更（未ステージ）: `Cargo.lock`、`Cargo.toml`、`docs/README.md`、`docs/code-guide/README.md`、`docs/code-guide/overview.md`、`docs/phase-2.md`、`docs/phase-4-record.md`、`docs/phase-4.md`、`docs/roadmap.md`、`src/domain/error.rs`、`src/domain/tests.rs`、`src/domain/time.rs`、`src/lib.rs`。
- 未追跡: `docs/code-guide/todoist-provider.md`、`src/providers/`。
- Mermaid の検証に使ったファイル（mermaid 11.12.2 の tarball と展開物、確認用ページ）は scratchpad にだけ置き、リポジトリ・グローバル環境には何も加えていない。

### 独立レビューへの引き継ぎ（B4 の反映の後）

[初回の引き継ぎ](#4b-の独立レビューへの引き継ぎ) の重点と読む順に、次を加える。

- B4-1: `is_fixed_form` の判定（11 バイト目と末尾）が、`parse_rfc3339_utc` の受理範囲のうち大文字の `T`・`Z` の形式だけを通すこと。精度・閏秒・範囲が解析関数の契約で検査されること。
- B4-2: 個人用の `folder_id` の欠損・`null`・値の扱いと、ワークスペース用の契約が変わっていないこと。
- B4-3: `DomainError` の追加が、入力値を保持・出力しない契約を保つこと。
- B4-4: 詳細仕様 6.4 節の「未知の属性の入れ子」の記述と serde_json 1.0.154 のソースの一致。資源の消費を「ない」と書いていないこと。S12 の条件が測定に足りるか。
- [詳細仕様 16.F 節](phase-4.md#16f-4b-の追加判断-b4-1b4-6-の反映2026-12-15) の変更の一覧と、Phase 2 の追記が保存の契約を変えていないこと。

## 4B の独立レビュー R1 への対応

独立レビュー R1 の総合判定は READY で、Critical・High・Medium は 0 件、Low は 3 件（4B-R1-N01〜N03）だった。2026-12-15 にユーザーが Low 3 件すべてへの対応を承認した（N03 は案 (b)）。実装者は Claude Code（Claude Opus 5.5）。

作業の開始時に、ブランチ `phase-4/4b-todoist-dto`、HEAD `5e2ec47f06ac3c317803b926be84d24edf28603c`、未コミットの作業ツリーの 86 ファイルの指紋を再計算し、R1 のレビュー対象 `a93ebb70ed31a015adfb9051619a7568ea2a730aa51e14ad5108b648e9c4a1d3` と一致することを確かめた。ファイルごとの一覧も [B4 の反映](#差分とコードの指紋b4-の反映) の時点と同じだった。

承認された範囲だけを変えた。N01・N02 は文書だけで、製品コード・エラー分類・試験の期待値は変えていない。N03 は `LabelBudget` の消費のインターフェースだけを変え、`labels` の読み取りの順序と上限・分類の契約は変えていない。依存関係（`Cargo.toml`・`Cargo.lock`）は変えていない。仕様書の変更は [詳細仕様 16.G 節](phase-4.md#16g-4b-の独立レビュー-r1-への対応2026-12-15)、判断の経緯は [同 14 章](phase-4.md#14-追加承認が必要な事項) にある。4B は独立再レビュー R2・3 OS の CI・最終承認の前で、**Completed ではない**。コミット・push・PR 作成はしていない。Phase 4C には着手していない。

### 指摘と対応

| ID | 指摘 | 対応 | 変更 |
| --- | --- | --- | --- |
| 4B-R1-N01 | 6.4 節の「段数は本文のバイト数の半分以下なので、本文の上限（32 MiB）で抑えられる」は、閉じ括弧を欠いた入力と、確保容量・伸長・アロケーターを考えると成り立たない | 詳細仕様 6.4 節の「未知の属性の入れ子」の 3 と表の行、13 章を訂正した。閉じた入れ子（段数は本文の半分以下）と閉じ括弧を欠いた入力（本文近く）、論理的な使用量と確保容量、`Vec` の伸長とアロケーターの管理領域を区別し、本文の上限がプロセス全体のヒープの厳密な上限でないことを明記した。10.5 節の S12 に、32 MiB に近い閉じ括弧のない不正な JSON を加え、解析時間・メモリ使用量・エラー分類を測るとした | 文書だけ（`docs/phase-4.md`、本記録、コードガイド） |
| 4B-R1-N02 | ページの最上位の既知の属性の重複の分類が、6.4 節の表と 7.4 節に書かれていない | 6.4 節の分類表と「最上位の属性の重複」、7.4 節の `todoist.invalid_page` に、`results`・`next_cursor` の重複はエラー位置なしの `todoist.invalid_page` と明記した。`next_cursor` の型不一致は `todoist.invalid_cursor`、要素の属性の重複は `todoist.invalid_field` のまま | 文書だけ。既存の `dto::a_repeated_attribute_is_rejected` が、Projects・Tasks の両方で最上位の重複を位置なしの `invalid_page`、要素の属性の重複を `results[0]` の `invalid_field` として確かめている。`decode::bodies_are_classified_by_the_table` が `next_cursor` の型不一致を `invalid_cursor` として確かめている |
| 4B-R1-N03 | `LabelBudget::accept(after)` は渡された値をそのまま残りに設定するので、誤った値で残りが増え得る。不変条件が型で守られていない | 案 (b)。`accept(after)` と `after_one` を廃止し、引数のない `accept()` が内部の `checked_sub(1)` で 1 件だけ減らすようにした。試験の `accept(0)`・`accept(1)` は、試験専用の `with_remaining` に置き換えた | `src/providers/todoist/decode.rs`、`dto.rs` と試験 |

### R1-N01 の根拠

R1 の報告の実測値は、この作業環境に渡されていない（リポジトリと一時領域に R1 の報告は残っていない）。数値を作らないため、R1 の値はこの記録に転記していない。代わりに、同じ現象を scratchpad の別のプロジェクトで再現して測った。R1 の実測値は、報告を受けて追記する。

2026-12-15 追記: ユーザーから R1 の報告値の提示と追記の承認を受け、[R2 前の文書の最終修正](#4b-の-r2-前の文書の最終修正) に転記した。下の再現の計測とは測定条件・指標が異なり得るため、混同しない。

- 方法: IE のコードではなく、同じ組み合わせ（serde_path_to_error 0.1.20 で包んだ serde_json 1.0.154 の `Deserializer::from_slice`、未知のキーを `IgnoredAny` で読み飛ばす derive の構造体、serde 1.0.229。リポジトリの `Cargo.lock` を写して同じ版で組んだ）。本文はページの最上位の未知の属性に配列の入れ子を置いた 32 MiB 弱（33,553,407〜33,553,408 バイト）。確保の要求の合計を数えるアロケーター（`realloc` は既定の「確保・複製・解放」で、移動する伸長は旧・新の領域を合わせて数える最悪の見積もり）と、`getrusage` の最大 RSS で測った。リリースビルド、macOS 26.6.2（arm64）、2 回ずつ実行し、同じ値だった。
- 結果:

| 本文 | 開いた段数の最大 | デコード中の確保の要求の最大 | 最大 RSS（本文の作成後 → デコード後） | 結果 | 時間 |
| --- | --- | --- | --- | --- | --- |
| 閉じた入れ子 | 約 1,678 万段（本文の半分） | 25,165,826 バイト（24.0 MiB） | 35,094,528 → 68,763,648 バイト（約 32 MiB 増） | 成功 | 約 57〜78 ms |
| 閉じ括弧のない入れ子（`[` だけが続く） | 約 3,355 万段（本文の大きさ近く） | 50,331,650 バイト（48.0 MiB） | 35,094,528 → 102,350,848 バイト（約 64 MiB 増） | `Eof`（IE の分類では `todoist.invalid_json`） | 約 86 ms |

- 読み取り: 閉じ括弧のない本文では、論理的な使用量（段数）が本文の大きさ近くになり、容量 32 MiB の `Vec` への伸長で旧 16 MiB と並存して確保の要求が 48 MiB に達し、RSS は本文の約 2 倍増えた。32 MiB の本文の上限はこのバッファの厳密な上限ではない。IE の経路（S12）での測定は 4D で行う。

### R1-N03: LabelBudget のインターフェース

| | 修正前 | 修正後 |
| --- | --- | --- |
| 残りの確認 | `after_one(&self) -> Option<u32>`（1 件消費した後の残り） | `is_exhausted(&self) -> bool`（残りが 0 か） |
| 消費 | `accept(&self, after: u32)`（`after` をそのまま `remaining` に設定） | `accept(&self) -> Result<(), LabelLimit>`（内部で `checked_sub(1)`。0 なら状態を変えずに `Err(LabelLimit::Total)`） |
| 途中の残りから始める | 試験が `accept(0)`・`accept(1)` で設定 | `#[cfg(test)] with_remaining(remaining: u32) -> Option<Self>`（`TOTAL` を超えれば `None`）。製品のビルドにはない |
| 変わらないもの | `new()`、`TOTAL`、`accepted()`、`exceed()`、`take_exceeded()`（非公開）、`LabelLimit` | 同じ |

公開範囲はどれも `pub(super)`（`providers::todoist` の中だけ）で、`dto.rs` の `LabelsSeed` が使うため、これより狭くできない。`take_exceeded` は非公開のまま。新しいエラー型は加えず、既存の `LabelLimit` を失敗の理由に使った。

`LabelsSeed::visit_seq` の順序は変えていない。

1. タスクの件数が 1,024 件か（`PerTask`）。
2. 取得全体の残りが 0 か（`is_exhausted()`。`Total`）。
3. どちらかなら `IgnoredAny` で次の要素の有無だけを確かめ、あれば `exceed` で上限を記録して失敗する（`PerTask` を優先）。`String` は作らない。
4. どちらでもなければ `String` を 1 件読む。読めなければ（型不一致など）エラーを返し、予算は減らない。
5. 読めた場合だけ `accept()` で 1 件消費してから、`push_within` で格納する。

5 の `accept()` は、2 で残りがあることを確かめ、読み取りの間に予算を使う処理がないので失敗しない。失敗した場合は、2 と同じく取得全体の上限として記録して失敗する（`LabelsSeed::stop`）。失敗を握り潰さず、`unwrap`・`expect` も使わない。

### R1-N03 の不変条件の根拠

- **残りを任意の値にできない**: `remaining` は非公開のフィールドで、書き込むのは `new()`（`TOTAL`）、試験専用の `with_remaining`（`TOTAL` 以下だけ。`#[cfg(test)]` で製品のビルドにない）、`accept()`（`checked_sub(1)` の結果）の 3 箇所だけ。
- **残りは増えない**: `accept()` は現在値から 1 を引いた値だけを書く。ほかに書く経路はない。
- **0 での消費は失敗し、状態を変えない**: `checked_sub(1)` が `None` なら `?` で `Err(LabelLimit::Total)` を返し、`set` に届かない。`exceeded` も変えない（記録は呼び出し側の `exceed`）。
- **panic・折り返しがない**: `checked_sub` を使い、算術の溢れの検査や `unwrap` に頼らない。
- **`accepted()` が溢れない**: `remaining <= TOTAL` が常に成り立つので、`TOTAL - remaining` は 0 以上 `TOTAL` 以下。加算はしない。
- **読み取りの失敗で消費しない**: `accept()` を呼ぶのは `next_element::<String>()` が `Some` を返した後だけ。
- **返却しない**: 予算を増やす操作はない（取得の失敗時も返さない）。

### R1-N03 の試験

| 試験 | 確かめること |
| --- | --- |
| `decode::a_budget_only_goes_down_one_label_at_a_time`（新規） | 初期状態（残り `TOTAL`、受理 0、`is_exhausted` は偽）。消費ごとに残りがちょうど 1 減り、受理がちょうど 1 増える（3 回）。残り 1 から 0 への遷移。残り 0 での消費が `Err(LabelLimit::Total)` で、3 回試しても残り・受理・`exceeded` が変わらない |
| `decode::a_test_budget_never_starts_above_the_total`（新規） | `with_remaining` が 0・1・`TOTAL − 1`・`TOTAL` を受け付け、`TOTAL + 1`・`u32::MAX` を拒否する |
| `dto::only_labels_that_were_read_are_counted`（新規） | 残り 3 で、数値・`null`・配列・オブジェクト・真偽値のラベルが `results[0].labels[0]` の `invalid_field` になり、予算が減らない。3 ページにわたって 2 件・1 件を数え、次の 1 件が `too_many_labels` になって数えられず、`Vec` の容量も確保しない |
| `decode::a_label_limit_comes_before_the_table`、`decode::no_error_or_record_shows_input` | `accept(1)`・`accept(0)` の代わりに `with_remaining(1)`・`with_remaining(0)` を使う（期待値は同じ） |
| 既存の境界値・優先順位・容量の試験 | 1,024・1,025 件、累積 999,999・1,000,000・1,000,001 件、両上限が同じ要素で成り立つときの `PerTask`、容量の観測など。変更なしで PASS |

変異試験: 次の 6 つの欠陥を 1 つずつ入れて Provider の試験を実行し、すべて検出された。毎回ファイルを元に戻し、SHA-256 が変更の前と同じことを確かめた。

| 変異 | 検出した試験（失敗した数） |
| --- | --- |
| M1 `accept()` が数えない | 11 件（`a_budget_only_goes_down_one_label_at_a_time`、`only_labels_that_were_read_are_counted`、境界値の試験など） |
| M2 0 で折り返す（`wrapping_sub`） | 1 件（`a_budget_only_goes_down_one_label_at_a_time`） |
| M3 1 回で 2 件減らす | 10 件（同上と境界値の試験） |
| M4 失敗した `accept()` が上限を記録する | 1 件（`a_budget_only_goes_down_one_label_at_a_time`） |
| M5 `with_remaining` が `TOTAL` 超を受け付ける | 1 件（`a_test_budget_never_starts_above_the_total`） |
| M6 読む前に数える | 7 件（`only_labels_that_were_read_are_counted`、`labels_must_be_an_array_of_strings` など） |

### 依存関係の観察（報告だけ）

R1 が報告した serde 1.0.229 の yanked を、ローカルの crates.io の索引のキャッシュ（`~/.cargo/registry/index/…/.cache/se/rd/serde`、最終更新 2026-12-09）で読み取りだけで確かめた。1.0.229 は yanked、1.0.226〜1.0.228 と 1.0.230 は yanked ではない。オンラインの索引の現在の状態は確かめていない。Cargo は `Cargo.lock` にある yanked の版をそのまま使うので、`--locked` のビルド・試験・CI は影響を受けない（今回の検証もすべて 1.0.229 で行った）。新たに依存を解決すると 1.0.229 は選ばれない。依存関係の更新は承認されていないため、`Cargo.toml`・`Cargo.lock` は変えていない。更新するかどうかは、別途ユーザーの判断を受ける。

### 変更したファイル（R1 への対応）

| ファイル | 変更 | 理由 |
| --- | --- | --- |
| `src/providers/todoist/decode.rs` | `after_one`・`accept(after)` を廃止し、`is_exhausted`・`accept()`・試験専用の `with_remaining` を追加。不変条件の説明 | N03 |
| `src/providers/todoist/dto.rs` | `LabelsSeed::visit_seq` を新しいインターフェースに合わせ（順序は同じ）、上限の記録と失敗を `LabelsSeed::stop` にまとめた | N03 |
| `src/providers/todoist/decode/tests.rs` | 試験 2 件の追加、`accept(1)`・`accept(0)` の置き換え | N03 |
| `src/providers/todoist/dto/tests.rs` | 試験 1 件の追加 | N03 |
| `docs/phase-4.md` | 冒頭、6.4・7.4・10.5・13・14・17 章、16.G 節 | N01〜N03 |
| `docs/phase-4-record.md` | 本節、進捗の表、4B の主要な型と設計判断の表の `LabelBudget` の記述 | N01〜N03 |
| `docs/code-guide/todoist-provider.md` | `LabelBudget` の説明・呼び出し図・所有の図・2 つのシーケンス図、エラー分類の図と説明、未知の属性のヒープ、読む順 | N01〜N03 |
| `docs/code-guide/README.md`、`docs/README.md`、`docs/roadmap.md` | 照合した作業ツリー（R1 の後）、4B の状態の表示 | 記録 |

承認の範囲外の変更はない。

### 再検証の結果（R1 への対応）

2026-12-15、macOS 26.6.2（arm64）、rustc・cargo 1.100.1、clippy 0.1.100、PostgreSQL 18.7（Homebrew）、Mermaid の解析は Claude Code の内蔵ブラウザ。エージェント（Claude Code）の Bash ツールで実行した。対象は `phase-4/4b-todoist-dto` の作業ツリー（HEAD `5e2ec47f06ac3c317803b926be84d24edf28603c`、未コミット）。

| 検証 | 結果 | 件数の変化 |
| --- | --- | --- |
| `cargo fmt --all --check` | PASS | — |
| `cargo clippy --locked --all-targets -- -D warnings` | PASS | — |
| `cargo clippy --locked --all-targets --features postgres-tests -- -D warnings` | PASS | — |
| `cargo test --locked` | PASS（ライブラリ 248 件、`main` 0 件、CLI 11 件、doctest 0 件。子プロセスでの再実行 4 回は含めない） | ライブラリ 245 → 248 件（N03 の 3 件）。Provider は DTO 15 件・デコード 11 件・変換 26 件。CLI は変わらない |
| PostgreSQL 結合試験（`IE_TEST_POSTGRES_BIN=/opt/homebrew/opt/postgresql@18/bin IE_TEST_SOCKET_DIR=<scratchpad>/pg3 cargo test --locked --features postgres-tests --test postgres`） | PASS（子プロセスでの再実行 3 回は含めない。終了後、ソケットディレクトリは空で、`ipcs -m` に共有メモリは残っていない） | 140 件のまま |
| 追加した試験 | PASS（`decode::a_budget_only_goes_down_one_label_at_a_time`、`decode::a_test_budget_never_starts_above_the_total`、`dto::only_labels_that_were_read_are_counted`）と、変異 6 件の検出 | 3 件増 |
| `git diff --check` と、未追跡ファイルの行末空白・末尾の空行 | PASS（未追跡は `src/providers/` の 9 ファイルと `docs/code-guide/todoist-provider.md`） | — |
| Mermaid の構文解析 | PASS。B4 の反映と同じ mermaid 11.12.2 のバンドル（SHA-256 `d0830a6c…`）を内蔵ブラウザで読み込み、ルート README と `docs/` の 21 文書の全 41 図（flowchart 21・sequence 20）を `mermaid.parse` で解析した。更新した図に新しいインターフェース（`is_exhausted`・`accept()`）が入り、`after_one` が残っていないことも確かめた。わざと壊した対照の 2 図はエラーになった。確認用ページは `127.0.0.1` だけで一時的に配信し、検証の後に止めた | 41 図のまま（更新したのは既存の 4 図） |
| 相対リンクと見出しアンカー | PASS。ルート README と `docs/` の Markdown 計 21 文書の相対リンク 844 件を、これまでと同じ自作スクリプト（GitHub のアンカーの規則）で照合し、失敗 0 | 832 → 844 件（仕様書・記録・ガイド・ガイドの README・文書一覧の R1 の節への参照など 12 件） |
| 修正前とのファイル単位の差分 | PASS（下の「差分とコードの指紋」） | — |
| コードの指紋の再計算 | PASS（同上） | — |

### 差分とコードの指紋（R1 への対応）

| 対象 | ファイル数 | 指紋（SHA-256） |
| --- | --- | --- |
| 修正前（R1 のレビュー対象） | 86 | `a93ebb70ed31a015adfb9051619a7568ea2a730aa51e14ad5108b648e9c4a1d3`（作業の開始時に再計算して一致） |
| 修正後（作業ツリー、macOS、改行の変換なし） | 86 | `1b5316eed07f44c110d8875c5c609080f964a6aaf73861cc23abe6e9ee2232fd` |

修正前から 82 ファイルは同一で、次の 4 ファイルだけが変わった。行数は修正前の写しとの `diff -u` の追加・削除の行数。

2026-12-15 訂正（4B-R2-N02）: 当初の行数は空行の追加を数えていなかった（`^[-+][^-+]` で数えたため）。下の表は `diff -u` の実際の値に訂正した。当初の値は decode.rs +30・−8、decode/tests.rs +55・−5、dto.rs +36・−24、dto/tests.rs +35・−0。これは R1 の対応（R1 のレビュー対象から R2 のレビュー対象まで）の差分で、[R2 への対応](#4b-の独立再レビュー-r2-への対応) の試験の追加による差分とは別である。

| ファイル | 追加・削除 | SHA-256（修正後） |
| --- | --- | --- |
| `src/providers/todoist/decode.rs` | +31・−8 | `db671649a67b1acd23ebe6b5d64635b7074a151794793f38124d1193efce9f9f` |
| `src/providers/todoist/decode/tests.rs` | +58・−5 | `6a1d15827b63c3de55919d087242356a1220fb86cc4d8ff5a3f08d67995492c3` |
| `src/providers/todoist/dto.rs` | +37・−24 | `98816b81502a18497d05094256b7a9302c1a7f8597382f9d1f83587aa4ca9d7a` |
| `src/providers/todoist/dto/tests.rs` | +36・−0 | `a5027d972323fa054dc7eabac1e37c45a4fb7bdafe2ab475f01c3d6df3ec48bf` |

`Cargo.toml`・`Cargo.lock`・`src/domain/`・`src/lib.rs`・`tests/`・`migrations/` は修正前と同じ。

### 未検証事項・残存リスク（R1 への対応の後）

| 項目 | 結果 | 理由・予定 |
| --- | --- | --- |
| R1 の実測値の転記 | 未実施（2026-12-15 に転記した） | R1 の報告がこの作業環境にない。再現の計測で代え、報告を受けて追記する。追記: [R2 前の文書の最終修正](#4b-の-r2-前の文書の最終修正) に転記した |
| 独立再レビュー R2 | NOT RUN | 次の工程 |
| 3 OS の CI、Windows・Ubuntu での通常試験 | NOT RUN | コミット・push をしていない（ユーザーの指示による） |
| 負荷試験 S12（閉じ括弧のない 32 MiB の不正な JSON を含む） | NOT RUN | 4D |
| ユーザーによる主要コードの理解確認・最終承認 | 未実施 | R2 の後 |

- 未知の属性の読み飛ばしの確保量は、閉じ括弧のない本文で本文の大きさを超え得る（再現の計測で 32 MiB 弱の本文に対し確保の要求の最大 48 MiB、RSS の増加 約 64 MiB）。上限を設けない判断（B4-4 (a)）のままで、値は S12 で確かめる。複数の取得処理の合計は Phase 6 のメモリ予算で扱う。
- `LabelsSeed` の 5 の `accept()` の失敗の分岐は、2 の確認があるため試験で到達できない。到達した場合も `too_many_labels` として失敗し、値を作り続けない。
- serde 1.0.229 は、ローカルの索引で yanked と表示される。`--locked` での検証には影響しないが、依存の更新の要否は未判断。2026-12-15 追記: 4B の完了後・4C の開始前の独立した依存関係の保守作業として扱うことが承認された（[R2 前の文書の最終修正](#4b-の-r2-前の文書の最終修正)）。
- [B4 の反映の後](#未検証事項残存リスクb4-の反映の後) の残存リスクは変わらない。

### Git の状態（R1 への対応の時点）

- ブランチ `phase-4/4b-todoist-dto`、HEAD `5e2ec47f06ac3c317803b926be84d24edf28603c`（コミットなし）。
- 変更（未ステージ）: `Cargo.lock`、`Cargo.toml`、`docs/README.md`、`docs/code-guide/README.md`、`docs/code-guide/overview.md`、`docs/phase-2.md`、`docs/phase-4-record.md`、`docs/phase-4.md`、`docs/roadmap.md`、`src/domain/error.rs`、`src/domain/tests.rs`、`src/domain/time.rs`、`src/lib.rs`。
- 未追跡: `docs/code-guide/todoist-provider.md`、`src/providers/`。
- 計測の別プロジェクト、変異試験のスクリプト、Mermaid の確認用ファイルは scratchpad にだけ置き、リポジトリ・グローバル環境には何も加えていない。

### 独立再レビュー R2 への引き継ぎ

- N03: `LabelBudget` の書き込みの経路が `new`・`with_remaining`（試験だけ）・`accept()` の 3 つだけであること、`accept()` の 0 での振る舞い、`LabelsSeed::visit_seq` の順序が修正前と同じであること（`is_exhausted` が旧 `after_one` の `None` と同じ判定であること）、`LabelsSeed::stop` の 2 つの呼び出し、公開範囲。
- N03 の試験と変異試験の対応（上の表）。到達できない失敗の分岐の扱いが妥当か。
- N01: 詳細仕様 6.4 節の「未知の属性の入れ子」の 3 と 13 章の記述が、再現の計測と矛盾しないか。R1 の実測値と照合し、記録に転記する値。S12 の条件が測定に足りるか。（2026-12-15 追記: R1 の報告値は転記済み。[R2 前の文書の最終修正](#4b-の-r2-前の文書の最終修正) の引き継ぎを参照）
- N02: 6.4 節の表と 7.4 節の記述が、`kind_of` と `a_repeated_attribute_is_rejected` の期待値に一致するか。
- 7.4 節の `todoist.invalid_json` の説明に「入れ子が深すぎる」が残っている。分類としては正しい（serde_json の深さの超過は `Syntax`）が、6.4 節のとおり IE の経路では起きない。今回の承認の範囲外のため変えていない。訂正するかは R2 とユーザーの判断による。（2026-12-15 追記: ユーザーの承認を受けて訂正した。[R2 前の文書の最終修正](#4b-の-r2-前の文書の最終修正)）
- serde 1.0.229 の yanked への対応の要否。（2026-12-15 追記: 4B の完了後・4C の開始前の依存関係の保守として扱う。[R2 前の文書の最終修正](#4b-の-r2-前の文書の最終修正)）

## 4B の R2 前の文書の最終修正

2026-12-15、独立再レビュー R2 の前に、ユーザーが文書の最終修正 3 件を承認した。文書だけの修正で、エラー分類・製品コード・試験・依存関係（`Cargo.toml`・`Cargo.lock`）は変えていない。仕様書の変更は [詳細仕様 16.H 節](phase-4.md#16h-4b-の-r2-前の文書の最終修正2026-12-15)、判断の経緯は [同 14 章](phase-4.md#14-追加承認が必要な事項) にある。4B は **Completed ではない**。コミット・push・PR 作成はしていない。Phase 4C には着手していない。

作業の開始時に、86 ファイルのコードの指紋が R1 への対応の後の値 `1b5316eed07f44c110d8875c5c609080f964a6aaf73861cc23abe6e9ee2232fd` と同じで、ファイルごとの一覧も同じことを確かめた。

### 独立レビュー R1 の計測値

独立レビュー R1 の報告にある値を、報告のまま転記する。R1 の報告によれば、serde_json 1.0.154 を使う別のクレートでの計測で、指標は「確保量のピーク」である。そのほかの測定条件（OS、ビルドの種類、確保量の数え方など）は、この記録では確かめていないため書かない。

| 入力 | 本文サイズ | 確保量のピーク |
| --- | ---: | ---: |
| 閉じた入れ子 | 8,388,608 B | 4,194,304 B |
| 閉じない入れ子 | 8,388,608 B | 8,388,656 B |
| 閉じない入れ子 | 33,554,431 B | 33,554,480 B |

- 最後の入力は `Eof` で失敗した。
- IE を通して、未知の属性の下に閉じない開き括弧を 1,000,000 個置いた本文は、位置 `?` の `todoist.invalid_json` になった。

R1 の報告値と、実装担当の再現の計測（[R1-N01 の根拠](#r1-n01-の根拠)）は、測定条件・指標が異なり得る。再現の計測の指標は「確保の要求の最大」（移動する伸長では旧・新の領域を合わせて数える）と最大 RSS で、R1 の「確保量のピーク」と同じ指標かどうかは確かめていない。このため、2 つの値を比べたり、差の理由を推測したりしない。条件をそろえた計測は、4D の負荷試験 S12 で行う（詳細仕様 10.5 節）。

### 7.4 節の訂正

`todoist.invalid_json` の説明の「入れ子が深すぎる」を、次の 3 点を区別する記述に改めた。エラー分類と製品コードは変えていない。

1. 通常のデシリアライズ（値を読む属性）で serde_json の再帰の深さの制限（128）に達した場合は、`todoist.invalid_json` に分類する（`classify()` は `Syntax`）。
2. 未知の属性の `IgnoredAny` による読み飛ばしは反復で行われ、この深さの制限は適用されない。
3. 現在の DTO の構造で深さの制限に達する経路があるかどうかは、分類の規則とは別の問題である（詳細仕様 6.4 節の「未知の属性の入れ子」の 1・2）。

既存の `decode::unknown_attributes_are_skipped_at_any_depth` が、1 の前提（値として読む 128 段の入れ子が `Syntax` になること）と 2（読み飛ばしは 128 段を超える入れ子も受理し、その下の不正な JSON は位置 `?` の `invalid_json` になること）を確かめている。試験は変えていない。

### serde 1.0.229 の yanked

4B の完了後・4C の開始前の、独立した依存関係の保守作業として扱う（詳細仕様 11 章・14 章）。今回は `Cargo.toml`・`Cargo.lock` を変えていない。更新先の版は別途調査し、承認を受ける。

### 変更した文書（R2 前の修正）

| ファイル | 変更 |
| --- | --- |
| `docs/phase-4.md` | 冒頭、6.4 節（未知の属性の入れ子の 3）、7.4 節（`todoist.invalid_json`）、10.5 節（S12）、11 章（serde の保守の時期）、13 章、14 章、16.H 節、17 章 |
| `docs/phase-4-record.md` | 本節、進捗の表、[R1 への対応](#4b-の独立レビュー-r1-への対応) の節への追記（R1 の値の転記先、7.4 節と serde の扱いへの参照） |
| `docs/README.md`、`docs/roadmap.md` | 4B の状態の表示、serde の保守の時期 |

コードガイドは変えていない（計測値と 7.4 節の記述を含まない）。Mermaid の図も変えていない。

### 検証の結果（R2 前の修正）

2026-12-15、macOS 26.6.2（arm64）。エージェント（Claude Code）の Bash ツールで実行した。対象は `phase-4/4b-todoist-dto` の作業ツリー（HEAD `5e2ec47f06ac3c317803b926be84d24edf28603c`、未コミット）。

| 検証 | 結果 |
| --- | --- |
| コードの指紋（86 ファイル） | PASS。`1b5316eed07f44c110d8875c5c609080f964a6aaf73861cc23abe6e9ee2232fd` のまま |
| 製品コード・試験・依存関係が変わっていないこと | PASS。`src/`・`tests/`・`migrations/`・`build.rs`・`Cargo.toml`・`Cargo.lock`・`rust-toolchain.toml` の 86 ファイルの SHA-256 の一覧が、作業の開始時と同一 |
| 文書の変更範囲 | PASS。作業の開始時の README と `docs/` の写し（21 文書）と比べ、変わったのは `docs/phase-4.md`（+33・−7 行）、`docs/phase-4-record.md`（+86・−6 行）、`docs/README.md`（+1・−1 行）、`docs/roadmap.md`（+1・−1 行）だけ。コードガイドと `docs/phase-2.md` は変わっていない |
| `git diff --check` と、未追跡ファイルの行末空白・末尾の空行 | PASS |
| 相対リンクと見出しアンカー | PASS。ルート README と `docs/` の 21 文書の相対リンク 863 件を、これまでと同じ自作スクリプト（GitHub のアンカーの規則）で照合し、失敗 0（R1 への対応の後の 844 件から、16.H 節・本節への参照などで 19 件増） |
| Mermaid の構文 | N/A。図を変えていない。README と `docs/` から抽出した全 41 図（と対照の 2 図）の一覧が、[R1 への対応](#再検証の結果r1-への対応) で mermaid 11.12.2 により解析して PASS とした一覧と、SHA-256 で一致した |
| `cargo fmt`・Clippy・`cargo test`・PostgreSQL 結合試験 | NOT RUN。コードを変えておらず（指紋が同じ）、今回の検証の対象に含まれない。直近の結果は [R1 への対応の再検証](#再検証の結果r1-への対応)（いずれも PASS） |

### 未検証事項・残存リスク（R2 前の修正の後）

- 独立再レビュー R2、3 OS の CI、ユーザーによる主要コードの理解確認と最終承認、負荷試験 S12 は NOT RUN または未実施のまま（[R1 への対応の後](#未検証事項残存リスクr1-への対応の後) のとおり）。
- 未知の属性の読み飛ばしの確保量は、閉じない入れ子で本文の大きさを上回り得る（R1 の報告値でも再現の計測でも、それぞれの指標で上回った）。条件をそろえた値は S12 まで確定しない。
- serde 1.0.229 は yanked のまま使っている。`--locked` のビルドと試験は影響を受けない。更新は 4B の完了後・4C の開始前に行う。

### Git の状態（R2 前の修正の時点）

- ブランチ `phase-4/4b-todoist-dto`、HEAD `5e2ec47f06ac3c317803b926be84d24edf28603c`（コミットなし）。
- 変更（未ステージ）・未追跡のファイルの一覧は [R1 への対応の時点](#git-の状態r1-への対応の時点) と同じ。

### 独立再レビュー R2 への引き継ぎ（R2 前の修正の後）

R1 への対応の項目は [その引き継ぎ](#独立再レビュー-r2-への引き継ぎ) のとおりで、そのうち R1 の値の転記・7.4 節・serde の 3 点は本節で対応した。加えて次を確かめる。

- 6.4 節・13 章で、R1 の報告値と再現の計測が分けて書かれ、比べたり合わせたりしていないか。確かめていない R1 の測定条件を補っていないか。
- 7.4 節の 3 点の区別が、6.4 節の「未知の属性の入れ子」の 1・2、分類表（`Syntax` → `todoist.invalid_json`）、`decode::unknown_attributes_are_skipped_at_any_depth` と一致するか。
- serde の保守が 11 章・14 章で 4B の範囲外（4B の完了後・4C の開始前）とされ、`Cargo.toml`・`Cargo.lock` が変わっていないか。

## 4B の独立再レビュー R2 への対応

独立再レビュー R2 の総合判定は READY だった。R1 の指摘 3 件（4B-R1-N01〜N03）はすべて Resolved で、新しい指摘は Low 2 件（4B-R2-N01・N02）だった。2026-12-15 にユーザーが 2 件への対応を承認した。

試験と文書だけを変えた。製品コード、`Cargo.toml`・`Cargo.lock`、Migration、承認済みの契約は変えていない。4B は差分に限った独立の最終確認・3 OS の CI・最終承認の前で、**Completed ではない**。コミット・push・PR 作成はしていない。Phase 4C には着手していない。

作業の開始時に、86 ファイルのコードの指紋が R2 のレビュー対象 `1b5316eed07f44c110d8875c5c609080f964a6aaf73861cc23abe6e9ee2232fd` と同じで、ファイルごとの一覧も [R2 前の文書の最終修正](#4b-の-r2-前の文書の最終修正) の時点と同じことを確かめた。

### 指摘と対応（R2）

| ID | 指摘 | 対応 | 変更 |
| --- | --- | --- | --- |
| 4B-R2-N01 | 上限にちょうど達して正常に終わるデコードの後に `exceeded` が残らないことを確かめる回帰試験がない。R2 の変異 X18（`LabelsSeed` で上限に達した時点で `exceed` を呼ぶ）は既存の試験で検出されなかった | 回帰試験 `decode::tests::reaching_a_label_limit_leaves_nothing_for_the_next_error` を追加した。X18 を検出することを、複写した作業ツリーで確かめた | `src/providers/todoist/decode/tests.rs`（試験だけ） |
| 4B-R2-N02 | [R1 への対応](#4b-の独立レビュー-r1-への対応) の差分の行数が、実際の `diff -u` の値と違う | 実際の値に訂正し、訂正の理由と当初の値を残した（下の「R2-N02 の訂正」） | 本記録だけ |

### R2-N01 の試験

`reaching_a_label_limit_leaves_nothing_for_the_next_error` は、次の 3 つの場合のそれぞれで、1 つの `LabelBudget` を使い回して、正常なデコードの後に無関係な構文エラーをデコードする。

| 場合 | 予算 | 正常なデコード（ページごとの各タスクのラベル数） | 正常終了の後の受理件数 |
| --- | --- | --- | --- |
| 1 タスクのラベルが 1,024 件ちょうど | `LabelBudget::new()` | `[1,024]` | 1,024 |
| 累積が 1,000,000 件ちょうど | `with_remaining(3)` | `[1]`、`[0, 2]` の 2 ページ | 1,000,000 |
| 残り 0 で空の `labels` | `with_remaining(0)` | `[0]`、`[0, 0]` の 2 ページ | 1,000,000（変わらない） |

確かめること:

- 正常なデコードが成功し、変換後の各タスクのラベル数が入力どおりであること。
- 正常終了の後、`exceeded` が `None` で、受理件数が上の表のとおりであること（予算の消費は既存の契約どおり、読めたラベルの数だけ）。
- 続けて、ラベルを含まない構文エラーの本文 2 つ（`{"results": [], "next_cursor": nul}` は位置 `next_cursor`、`{"results": [` は位置 `results`）を同じ予算でデコードすると、どちらも `todoist.invalid_json` になり、`invalid_field`・`too_many_labels` にならないこと。受理件数は変わらず、`exceeded` は `None` のままであること。

分類の確認は `exceeded` の確認より先に行う。上限が残った場合に外から見える影響（誤分類）として失敗させるためである。`exceeded` は正常終了の直後に読み取り、その値が `None` であることも最後に確かめる。

### X18 の変異試験

- **方法**
  - 作業ツリーの追跡ファイルと未追跡ファイル（`.gitignore` の対象を除く 114 ファイル）を scratchpad に複写した。ビルドのキャッシュ（`target`）は、APFS の複製で別のディレクトリに写した。
  - 複写の `src/providers/todoist/dto.rs` の `LabelsSeed::visit_seq` で、`if let Some(limit) = limit {` の直後に `self.budget.exceed(limit);` を加えた。
  - `CARGO_TARGET_DIR` を複写のキャッシュに向けて、Provider の試験を実行した。リポジトリのファイルとビルドのキャッシュには、変異を入れていない。
- **結果**

| 実行（すべて複写で X18 を入れた状態） | 結果 |
| --- | --- |
| Provider の試験すべて | 53 件中 52 件 PASS。新しい試験 1 件だけが FAIL し、1 つ目の場合で分類が `(InvalidField, "next_cursor")`（期待は `(InvalidJson, "next_cursor")`）になった。既存の 52 件は X18 を検出しない（R2 の観察と同じ） |
| 1 つ目の場合を除く（複写の試験だけを一時的に変えた） | FAIL。累積 1,000,000 件の場合が単独で検出し、分類は `(TooManyLabels, "next_cursor")` |
| 1・2 つ目の場合を除く（同上） | FAIL。残り 0 の空の `labels` の場合が単独で検出し、分類は `(TooManyLabels, "next_cursor")` |

- **後始末**
  - 実行の後、リポジトリの 86 ファイルの SHA-256 の一覧が実行の前と同じであることを確かめた。
  - リポジトリの `dto.rs` は `98816b81502a18497d05094256b7a9302c1a7f8597382f9d1f83587aa4ca9d7a`（R2 のレビュー対象と同じ）。
  - 複写とそのビルドのキャッシュは削除した。

### R2-N02 の訂正

[R1 への対応の「差分とコードの指紋」](#差分とコードの指紋r1-への対応) の行数を、R1 のレビュー対象から R2 のレビュー対象までの `diff -u` の実際の値に訂正した。当初の値は、空行の追加を数えていなかった（追加・削除の行を `^[-+][^-+]` で数えたため）。B4 の反映の記録には行数を書いておらず、R2 前の文書の最終修正の行数は空行も数える方法（Python の `difflib`）で数えている。

| ファイル | 当初の記録 | 訂正後 | うち空行の追加 |
| --- | --- | --- | --- |
| `src/providers/todoist/decode.rs` | +30・−8 | +31・−8 | 1 |
| `src/providers/todoist/decode/tests.rs` | +55・−5 | +58・−5 | 3 |
| `src/providers/todoist/dto.rs` | +36・−24 | +37・−24 | 1 |
| `src/providers/todoist/dto/tests.rs` | +35・−0 | +36・−0 | 1 |

これは R1 の対応の差分の訂正で、今回の試験の追加による差分（下の「差分とコードの指紋（R2 への対応）」）とは別である。

### 変更したファイル（R2 への対応）

| ファイル | 変更 | 理由 |
| --- | --- | --- |
| `src/providers/todoist/decode/tests.rs` | 回帰試験 1 件の追加（+52・−0） | R2-N01 |
| `docs/phase-4-record.md` | 本節、R1 の行数の訂正、進捗の表 | R2-N01・N02 |
| `docs/code-guide/todoist-provider.md` | `LabelBudget` の説明に、上限にちょうど達して正常に終わるデコードは `exceeded` を設定しないことと、その試験 | R2-N01 |
| `docs/README.md`、`docs/roadmap.md` | 4B の状態の表示 | 記録 |

`docs/phase-4.md` は変えていない（契約も試験の項目も変わらない）。Mermaid の図も変えていない。

### 再検証の結果（R2 への対応）

2026-12-15、macOS 26.6.2（arm64）、rustc・cargo 1.100.1、clippy 0.1.100、PostgreSQL 18.7（Homebrew）。エージェント（Claude Code）の Bash ツールで実行した。対象は `phase-4/4b-todoist-dto` の作業ツリー（HEAD `5e2ec47f06ac3c317803b926be84d24edf28603c`、未コミット）。

| 検証 | 結果 | 件数の変化 |
| --- | --- | --- |
| `cargo fmt --all --check` | PASS | — |
| `cargo clippy --locked --all-targets -- -D warnings` | PASS | — |
| `cargo clippy --locked --all-targets --features postgres-tests -- -D warnings` | PASS | — |
| `cargo test --locked` | PASS（ライブラリ 249 件、`main` 0 件、CLI 11 件、doctest 0 件。子プロセスでの再実行 4 回は含めない） | ライブラリ 248 → 249 件（R2-N01 の 1 件）。Provider は 52 → 53 件（デコード 11 → 12 件）。CLI は変わらない |
| PostgreSQL 結合試験（`IE_TEST_POSTGRES_BIN=/opt/homebrew/opt/postgresql@18/bin IE_TEST_SOCKET_DIR=<scratchpad>/pg4 cargo test --locked --features postgres-tests --test postgres`） | PASS（子プロセスでの再実行 3 回は含めない。終了後、ソケットディレクトリは空で、`ipcs -m` に共有メモリは残っていない） | 140 件のまま |
| 追加した試験 | PASS（`decode::tests::reaching_a_label_limit_leaves_nothing_for_the_next_error`） | 1 件増 |
| X18 の変異試験 | PASS（新しい試験が検出し、3 つの場合がそれぞれ単独で検出した。上の「X18 の変異試験」） | — |
| `git diff --check` と、未追跡ファイルの行末空白・末尾の空行 | PASS（未追跡は `src/providers/` の 9 ファイルと `docs/code-guide/todoist-provider.md`） | — |
| 相対リンクと見出しアンカー | PASS。ルート README と `docs/` の 21 文書の相対リンク 871 件を、これまでと同じ自作スクリプト（GitHub のアンカーの規則）で照合し、失敗 0 | 863 → 871 件（R2 への対応の節への参照など 8 件増） |
| Mermaid の構文 | N/A。図を変えていない。README と `docs/` から抽出した全 41 図（と対照の 2 図）の一覧が、R1 への対応で mermaid 11.12.2 により解析して PASS とした一覧と、SHA-256 で一致した | 41 図のまま |
| コードの指紋の再計算と、修正前とのファイル単位の差分 | PASS（下の「差分とコードの指紋（R2 への対応）」） | — |

### 差分とコードの指紋（R2 への対応）

| 対象 | ファイル数 | 指紋（SHA-256） |
| --- | --- | --- |
| 修正前（R2 のレビュー対象） | 86 | `1b5316eed07f44c110d8875c5c609080f964a6aaf73861cc23abe6e9ee2232fd`（作業の開始時に再計算して一致） |
| 修正後（作業ツリー、macOS、改行の変換なし） | 86 | `a2848e6d2044180b6405d944582cc46e9f02b31eed171b1ca47820b4fb942cf1` |

- 86 ファイルのパスの一覧は同じで、85 ファイルの SHA-256 は修正前と同じだった。変わったのは `src/providers/todoist/decode/tests.rs` だけである（`6a1d15827b63c3de55919d087242356a1220fb86cc4d8ff5a3f08d67995492c3` → `2039a02c96e9cb3a84bb949fa436183404d9586d2463b53726d248e135a60de6`、`diff -u` で +52・−0）。
- このファイルは `decode.rs` の `#[cfg(test)] mod tests;` からだけ読み込まれる試験のモジュールで、製品のビルドに入らない。指紋の変化の原因は、この試験の追加だけである。
- `decode.rs`・`dto.rs`・`convert.rs`・`mod.rs`・`test_support.rs`、`src/domain/`、`src/lib.rs`、`tests/`、`migrations/`、`Cargo.toml`・`Cargo.lock` の SHA-256 は修正前と同じ。

### 未検証事項・残存リスク（R2 への対応の後）

| 項目 | 結果 | 理由・予定 |
| --- | --- | --- |
| 差分に限った独立の最終確認 | NOT RUN | 次の工程 |
| 3 OS の CI、Windows・Ubuntu での通常試験 | NOT RUN | コミット・push をしていない（ユーザーの指示による） |
| 負荷試験 S12 | NOT RUN | 4D |
| ユーザーによる主要コードの理解確認・最終承認 | 未実施 | 最終確認の後 |

- X18 の検出は、複写した作業ツリーでの変異試験で確かめた。リポジトリの製品コードに変異を入れた実行はしていない。
- [R2 前の文書の最終修正の後](#未検証事項残存リスクr2-前の修正の後) の残存リスク（未知の属性の読み飛ばしの確保量、serde 1.0.229 の yanked）は変わらない。

### Git の状態（R2 への対応の時点）

- ブランチ `phase-4/4b-todoist-dto`、HEAD `5e2ec47f06ac3c317803b926be84d24edf28603c`（コミットなし）。
- 変更（未ステージ）・未追跡のファイルの一覧は [R1 への対応の時点](#git-の状態r1-への対応の時点) と同じ。
- 変異試験の複写、ログ、確認用のファイルは scratchpad にだけ置き、リポジトリとグローバル環境には何も加えていない。

### 差分に限った独立の最終確認への引き継ぎ

- 対象は R2 のレビュー対象（コードの指紋 `1b5316ee…`）からの差分で、`src/providers/todoist/decode/tests.rs` の試験 1 件（+52・−0）と、文書 4 ファイル（`docs/phase-4-record.md`、`docs/code-guide/todoist-provider.md`、`docs/README.md`、`docs/roadmap.md`）だけ。
- R2-N01: 3 つの場合が依頼の条件（1 タスク 1,024 件、累積 1,000,000 件、残り 0 での空の `labels`）を満たし、それぞれが X18 を単独で検出すること。分類・受理件数・`exceeded` の期待値が既存の契約と一致すること。
- R2-N02: 訂正後の行数が R1 の対応の `diff -u` と一致し、今回の差分と混同していないこと。
- 製品コード・依存関係・Migration が変わっていないこと、4B が Completed になっていないこと。
