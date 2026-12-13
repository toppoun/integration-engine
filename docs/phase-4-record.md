# Phase 4 の開発・検証記録

## 承認と進捗

| 項目 | 状態 |
| --- | --- |
| 設計承認 | 2026-12-11 にユーザーが P-15（[詳細仕様](phase-4.md) の［案］全体）を承認した。同時に、最終レビュー指摘 F-1〜F-4 の反映を指示した。F-1〜F-4 を反映し、詳細仕様を **Approved** として確定した（[変更履歴 16.0](phase-4.md#160-改訂-4-から確定版への変更f-1f-42026-12-11)）。既存の承認事項（P-1〜P-14、Q-1〜Q-13、N-1〜N-3）は変更していない |
| 実装開始 | 2026-12-11 にユーザーの「Phase 4A 実装開始」の指示で開始。実装者は Claude Code（Claude Opus）。`main` の `ccebd980d00fcdca6e02f917a42025be245b5faa`（Phase 3 の PR #5 のマージコミット）から `phase-4/4a-transport` を作成し、未コミットの文書の変更を引き継いだ |
| 実装・検証（4A） | 2026-12-11 に実装し、macOS で検証した（エージェント環境）。結果は [4A の検証結果](#4a-の検証結果) を参照。3 OS の CI、Windows 実機は NOT RUN<br>2026-12-11 追記: 独立再レビュー R3 の後、ユーザーが CI 実行候補化を承認した。最終検証は [R3 と CI 実行候補](#4a-の独立再レビュー-r3-と-ci-実行候補) を参照。3 OS の CI は、この記録を含むコミットで実行する（結果は作業報告と次の記録で示す）<br>2026-12-11 追記: `b3ab1cc8531fdc5052a6e95b2fe8bf5dd95f700c` の CI で全 4 ジョブが成功し、4A の実装・独立レビュー・CI の終了条件を満たした（[CI の結果](#4a-の-ci-の結果と終了条件)） |
| 最終候補の CI（4A） | 承認対象 `b4d9b26085b5489c75c16ed3815995d5934b0081` で、CI #48955523282 の macOS・Windows・Ubuntu・PostgreSQL の全 4 ジョブが PASS（[最終検証と完了承認](#4a-の最終検証と完了承認)） |
| 4B〜4D | 未着手。4D の統合負荷試験は NOT RUN |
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
