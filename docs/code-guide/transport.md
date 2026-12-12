# HTTP Transport

[参照コミットとガイド一覧](README.md) · [認証・セキュリティ](security.md)

`transport` は 1 ページの外向き GET を実行する。送信許可、HTTP 試行と再試行、期限、本文の読み込みを担当し、HTTP のステータス・本文・試行記録、または分類済みのエラーを返す。`HttpClient::new` と `get` が crate 内の入口。参照コミットでは `serve` に生成箇所がなく、呼び出し元は試験にある。ページングとキャッシュへの保存はこのモジュールの外。

## 型と寿命

### クライアント、要求、結果

```mermaid
flowchart TD
    client["HttpClient · new ごと、clone が生存する間共有<br/>inner: Arc of Inner"]
    inner["Inner<br/>client: reqwest::Client / permits: Arc of Semaphore<br/>limiter: RateLimiter / limits: Limits"]
    sem["Semaphore · 同じ Inner を使う全 Connection の同時通信を制御"]
    lim["RateLimiter · Inner と同じ寿命"]
    req["HttpRequest · 1 ページ<br/>url / token / connection: ConnectionId / deadline: Instant"]
    tok["ExternalAccessToken · 呼び出し元が所有"]
    b["BodyBudget · 呼び出し元がリソース取得単位で生成<br/>remaining: u64"]
    page["HttpClient::get の Future · ページの待機、試行、再試行の間"]
    response["HttpResponse · status / body / report"]
    body["ResponseBody<br/>Complete は Vec を所有<br/>TooLarge / Unavailable / NotRead"]
    error["TransportError · kind / report: Box of AttemptReport"]
    report["AttemptReport · 1 ページ<br/>attempts / last_status / retry_after / stopped / waited / elapsed<br/>body_bytes_read / body_bytes_stored"]
    client -->|Arc::clone で同じ値を共有| inner
    inner -->|Arc を所有| sem
    inner -->|所有| lim
    page -->|self を共有借用| client
    page -->|共有借用| req
    req -->|共有借用| tok
    page -->|排他的に可変借用| b
    page -->|成功経路で結果を move| response
    page -->|失敗経路で結果を move| error
    response -->|所有| body
    response -->|値として所有| report
    error -->|Box で所有| report
```

同時通信枠の共有範囲は `HttpClient::new` で作った一つの `Inner` とその clone。プロセスで一つ作って共有する想定であり、`new` を複数回呼べばそれぞれ別の枠を持つ。`Limits` は製品ビルドでは `PRODUCTION` が使われる。`get` は `BodyBudget` を借りるため、複数ページに同じ予算を使うのは呼び出し元の責務。

### レート状態、二つの Mutex、Permit

```mermaid
flowchart TD
    lim["RateLimiter · Inner が所有<br/>table: std::sync::Mutex of Table / max_states"]
    table["Table · クライアントごと<br/>states: HashMap keyed by ConnectionId<br/>sweep_threshold / next_full_sweep"]
    con["ConnState · ConnectionId ごと、回収か最後の Arc の drop まで<br/>turn: tokio::sync::Mutex of unit / bucket: std::sync::Mutex of Bucket"]
    bucket["Bucket · ConnState と同じ寿命<br/>tat: Instant / cooldown: Cooldown"]
    cool["Cooldown · None / Until(Instant) / UntilRestart"]
    page["HttpClient::attempts · ページごと、再試行を含む"]
    acq["RateLimiter::acquire · 試行ごと"]
    turn["turn の Guard · 同一 Connection の許可待ちを直列化"]
    slot["SendSlot · 許可時に生成、送信と本文取得の間<br/>_permit: OwnedSemaphorePermit"]
    sem["Semaphore · Inner の全 Connection で共有"]
    lim -->|Mutex が保護、await をまたがない| table
    table -->|キーごとに Arc を所有| con
    page -->|再試行中も Arc を所有| con
    con -->|bucket Mutex が保護、await をまたがない| bucket
    bucket -->|値として保持| cool
    page -->|ConnState と Arc of Semaphore を貸す| acq
    acq -->|turn をロックし許可または中止まで保持| turn
    turn -->|ConnState の turn を借用| con
    acq -->|取得済み Permit を move して返す| slot
    slot -->|Permit が枠を保持し drop で返す| sem
```

`Table` の Mutex はマップ参照・挿入・掃除を保護する。`Bucket` の Mutex は GCRA の理論到着時刻 `tat` とクールダウンを保護する。両方を取る掃除の順序は Table → Bucket。どちらの同期 Mutex も `.await` の外で解放する。`turn` だけは許可待ちの `.await` をまたぎ、許可成立時は `SendSlot` を返す前に解放する。429 の記録は `bucket` だけを取る。

GCRA の `tat` は許可ごとに `max(tat, now) + 1 秒` に進む。`Bucket::ready_at` は 4 秒の許容幅とクールダウン終了時刻から、次の許可が可能になる時刻を計算する。新規状態は最大 5 件のバーストを許容する。レート制限上の余裕は `tat` と現在時刻の関係で表す。

## 最初に読むコード

1. [`transport/mod.rs`](../../src/transport/mod.rs) の `HttpClient::get` → `attempts`。`slot`、`state`、`previous` の生成と drop／上書き箇所を確認する。
2. [`rate_limit.rs`](../../src/transport/rate_limit.rs) の `RateLimiter::acquire` → `Bucket::ready_at` → `Bucket::try_consume`。Permit の前後でどの値を読み、どこで送信枠を消費するかを比べる。
3. [`rate_limit.rs`](../../src/transport/rate_limit.rs) の `on_429` → `Bucket::record_429`、`state` → `Table::sweep`。同じ `ConnState` に対する書き込みと回収条件を確認する。
4. [`deadline.rs`](../../src/transport/deadline.rs) の `attempt_deadline` と `before`、[`retry.rs`](../../src/transport/retry.rs) の `RetryBasis::of_response` と `next`。期限をまたぐ場合の結果と、再試行する根拠を別々に読む。
5. [`client.rs`](../../src/transport/client.rs) の `read_body` → `over_limit` と [`classify.rs`](../../src/transport/classify.rs) の `classify` → `scan`。最後に [`error.rs`](../../src/transport/error.rs) の `is_retryable` と `TransportError` でエラーの境界を確認する。

## 入口・試行・本文の呼び出し図

図のファイル名は `src/transport/` からの相対位置。矢印は関数呼び出しで、自己ループは `attempts` 内の `continue`。本文の `chunk` ごとの繰り返しは `read_body` の内部ループ。

```mermaid
flowchart TD
    new["HttpClient::new · mod.rs"] --> builder["builder · client.rs"]
    new --> build["HttpClient::build · mod.rs"]
    build --> lim["RateLimiter::new · rate_limit.rs"]
    get["HttpClient::get · mod.rs"] --> a["HttpClient::attempts · mod.rs"]
    get -->|Err の包装| error["TransportError::new · error.rs"]
    a --> auth["authorization · client.rs"]
    a --> state["RateLimiter::state · rate_limit.rs"]
    a -->|各試行| acq["RateLimiter::acquire · rate_limit.rs"]
    a -->|許可取得直後| ad["attempt_deadline · deadline.rs"]
    a -->|send の Future| before["before · deadline.rs"]
    a -->|reqwest の送信エラー| classify["classify · classify.rs"]
    classify -->|DNS 以外| scan["scan · classify.rs"]
    a -->|HTTP 応答取得時| ra["RetryAfter::parse · retry.rs"]
    a -->|429 のとき| cooldown["RateLimiter::on_429 · rate_limit.rs"]
    a -->|期限内で再試行対象外のステータス| read["read_body · client.rs"]
    read -->|chunk ごと| before
    read -->|長さ判明時・期限内の chunk ごと| over["over_limit · client.rs"]
    read -->|格納できる chunk ごと| charge["BodyBudget::charge · mod.rs"]
    read -->|reqwest の本文エラー| classify
    a -->|送信失敗・対象ステータス・Late・2xx 本文失敗| decision["decide_retry · mod.rs"]
    decision -->|再試行対象の失敗・ステータス| next["next · retry.rs"]
    a -.->|再試行決定時に continue| a
    a -->|許可拒否または送信前の期限切れ| giveup["give_up · mod.rs"]
    giveup -->|前回結果あり| prev["Previous::outcome · mod.rs"]
```

## 許可・クールダウン・回収の呼び出し図

```mermaid
flowchart TD
    acquire["RateLimiter::acquire · rate_limit.rs"] -->|状態の確認と Permit 取得後| lock["ConnState::lock_bucket · rate_limit.rs"]
    acquire -->|初回確認と再判定ループ| ready["Bucket::ready_at · rate_limit.rs"]
    acquire -->|Permit 取得後| consume["Bucket::try_consume · rate_limit.rs"]
    consume -->|期限内| ready
    acquire -.->|NotYet で Permit を返してループ| acquire
    on["RateLimiter::on_429 · rate_limit.rs"] --> record["Bucket::record_429 · rate_limit.rs"]
    record -->|期限を表現できるとき| later["later · rate_limit.rs"]
    state["RateLimiter::state · rate_limit.rs"] -->|新規キーで閾値以上、掃除可能な時刻| sweep["Table::sweep · rate_limit.rs"]
    state -->|新規キーを挿入できる| new["ConnState::new · rate_limit.rs"]
    new --> bucket["Bucket::new · rate_limit.rs"]
    sweep -->|テーブル以外に Arc がない状態ごと| reclaim["ConnState::reclaimable · rate_limit.rs"]
    reclaim -->|bucket のロックに成功| bcreclaim["Bucket::reclaimable · rate_limit.rs"]
```

## シーケンス図

1. [正常な HTTP リクエスト](#正常な-http-リクエスト)
2. [通信エラーと再試行](#通信エラーと再試行)
3. [429 の受信と共有クールダウン](#429-の受信と共有クールダウン)
4. [同一 Connection の複数要求](#同一-connection-の複数要求)
5. [異なる Connection による Semaphore の共有](#異なる-connection-による-semaphore-の共有)
6. [Permit 待機中のクールダウン発生と再判定](#permit-待機中のクールダウン発生と再判定)
7. [期限超過と打ち切り](#期限超過と打ち切り)
8. [レスポンス本文の取得と BodyBudget の消費](#レスポンス本文の取得と-bodybudget-の消費)
9. [ConnState の生成・共有・回収](#connstate-の生成共有回収)

### 正常な HTTP リクエスト

```mermaid
sequenceDiagram
    participant U as crate 内の呼び出し元
    participant H as HttpClient::get / attempts
    participant L as RateLimiter::acquire
    participant R as reqwest / 外部 HTTP サーバー
    participant B as client::read_body
    U->>H: get(&request, &mut budget)
    H->>H: authorization を組み立て、state の Arc を取得
    H->>L: acquire、ConnState と Semaphore を借用で渡す
    L->>L: turn を取り、bucket で確認、Permit 取得後に bucket で消費
    L-->>H: turn を解放し、Permit を所有する SendSlot を move
    H->>H: 試行の絶対期限を固定、要求を組み立てて期限を再確認
    H->>R: before(試行期限, send の Future)
    R-->>H: 期限内に 2xx と Response を取得
    H->>B: Response を move、budget と report を可変借用で渡す
    B->>R: 同じ期限で本文の chunk を取得
    B-->>H: BodyRead::Complete、本文 Vec を move
    H->>H: 本文終了時刻を採り、SendSlot を drop してから成功条件を判定
    H-->>U: HttpResponse、本文 Vec と AttemptReport を返す
```

### 通信エラーと再試行

```mermaid
sequenceDiagram
    participant H as HttpClient::attempts
    participant L as RateLimiter::acquire
    participant R as reqwest / 外部 HTTP サーバー
    participant D as classify / decide_retry / retry::next
    H->>L: SendSlot を取得
    H->>R: send の Future をポーリング
    R-->>H: 通信エラー
    H->>D: classify(&error)
    H->>H: SendSlot を drop、Permit を返す
    H->>D: RetryBasis::of_failure と decide_retry
    alt 再試行対象で残り回数・待機上限・期限を満たす
        D-->>H: 次に試行できる not_before
        H->>H: Previous::Failed を保持、ConnState の Arc は継続
        H->>L: acquire、Permit と turn を持たずに backoff
        alt 再度許可
            L-->>H: 新しい SendSlot、次の試行へ
        else 期限などで拒否
            L-->>H: Refusal、通常は give_up で直前の結果を選ぶ
        end
    else 再試行しない
        D-->>H: None
        H->>H: Previous::outcome で元の失敗を返す
    end
```

### 429 の受信と共有クールダウン

```mermaid
sequenceDiagram
    participant R as 外部 HTTP サーバー
    participant A as 同じ Connection の要求 A
    participant C as 共有 ConnState の Bucket
    participant B as 同じ Connection の要求 B
    R-->>A: HTTP 429、期限をまたいで得た応答も含む
    A->>A: RetryAfter::parse、last_status を記録
    A->>C: on_429、bucket の Mutex を取る
    C->>C: record_429、cooldown と tat を更新
    C-->>A: 更新後に Mutex を解放
    A->>A: ログ、本文未読の Response と SendSlot を drop
    A->>A: decide_retry、再試行または打ち切り
    B->>C: acquire 時の ready_at / try_consume
    alt クールダウンが有限で待機可能
        C-->>B: 残り時間を確認して待機、許可時に再判定
    else 再起動まで継続、または上限・期限内に待てない
        C-->>B: acquire が Refusal を返す
    end
```

`Retry-After` の欠落・形式不正は共有クールダウンに既定値を使い、形式不正の場合は当該要求の再試行を打ち切る。時刻を表現できない場合は `UntilRestart` にする。短い 429 が後から来ても既存の待ち時間を短縮しない。更新は以後の許可判定に効き、更新前に許可済みの通信はそのまま進む。

### 同一 Connection の複数要求

```mermaid
sequenceDiagram
    participant A as 要求 A
    participant B as 要求 B
    participant C as 同一 ConnState の turn / bucket
    participant S as 共有 Semaphore
    A->>C: acquire、turn をロック
    B->>C: acquire、同じ turn の待ち行列へ
    A->>C: bucket の ready_at を確認、ロックを解放
    A->>S: Permit を取得
    A->>C: bucket をロックして try_consume、bucket のロックを解放
    A->>C: turn を解放
    A->>A: SendSlot を持って送信と本文取得へ
    C-->>B: turn を取得、同じ tat と cooldown で次の判定へ
    B->>S: B が送信可能なら Permit を取得
    Note over A,B: 枠と送信時刻の条件を満たせば、通信は並行可能
```

FIFO の対象は `turn` を待つ順番で、再試行は backoff 後に改めて列に入る。許可後の組み立てや実際の送信は `turn` の外。線上の送信順や応答順は実行スケジューリングと通信に依存する。

### 異なる Connection による Semaphore の共有

```mermaid
sequenceDiagram
    participant A as Connection A の要求と専用 ConnState
    participant S as 同一 Inner の Semaphore（例では最大 1）
    participant B as Connection B の要求と専用 ConnState
    A->>A: A の turn を取得、A の bucket を確認
    A->>S: acquire_owned
    S-->>A: Permit 1 個
    A->>A: A の bucket を最終確認して消費、turn を解放
    B->>B: B の turn を取得、B の bucket を確認しロックを解放
    B->>S: 同じ Semaphore の空きを待つ
    A->>A: 通信・最終本文の処理を終える
    A->>S: drop(SendSlot) で Permit を返す
    S-->>B: B が Permit を取得
    B->>B: B の bucket を再確認して消費、turn を解放して送信へ
```

### Permit 待機中のクールダウン発生と再判定

例では同じ Connection の A が通信中、B が `turn` を取得済みで Permit を待っている。

```mermaid
sequenceDiagram
    participant A as 通信中の A
    participant B as 許可待ちの B
    participant C as 同一 ConnState の Bucket
    participant S as Semaphore（例では最大 1）
    Note over A,S: A の SendSlot が唯一の Permit を保持、A の turn は解放済み
    B->>C: turn を持ったまま、短いロックで ready_at を確認
    C-->>B: 現時点では送信可、bucket のロックを解放
    B->>S: Permit を待つ
    A->>C: 429 受信、bucket のロック内で cooldown と tat を更新
    C-->>A: bucket のロックを解放
    A->>S: Response と SendSlot を drop、Permit が空く
    S-->>B: Permit を取得
    B->>C: try_consume、bucket のロック内で最新時刻と cooldown を再確認
    C-->>B: NotYet、bucket のロックを解放、トークン未消費
    B->>S: Permit を直ちに drop
    B->>B: turn を保持して acquire のループへ、待機時間と期限を再評価
    opt 待機後に許可できる
        B->>S: Permit を取り直す
        B->>C: try_consume が Granted、ここで初めて消費
        B->>B: turn を解放し SendSlot を返す
    end
```

### 期限超過と打ち切り

```mermaid
sequenceDiagram
    participant U as 呼び出し元
    participant H as HttpClient::attempts
    participant L as RateLimiter::acquire
    participant D as deadline::before
    U->>H: get、全体の絶対期限を含む要求を渡す
    H->>L: 全体期限を使って許可を待つ
    alt 待機段階で期限に達する
        L-->>H: Refusal::Deadline(Stage)、保持中の Guard や Permit を解放
        H-->>U: 初回の分類済みエラー、または前回の結果と停止段階
    else 送信許可済み
        L-->>H: トークン消費済みの SendSlot
        H->>H: min(許可直後の時刻 + 試行上限, 全体期限) を固定
        alt 要求の組み立て前後の確認で期限切れ
            H->>H: SendSlot を drop、消費済みトークンは戻さない
            H-->>U: BeforeSend、send 回数は増えない
        else send を呼び出す
            H->>D: send の Future、本文取得時は chunk の Future
            D->>D: 各 poll の前と、完了を得た直後に時刻を確認
            alt Timed::Expired
                D-->>H: 出力なし、送信または読み取りのタイムアウト
            else Timed::Late で応答を取得済み
                D-->>H: 応答を渡す、ステータスと 429 の状態更新に使う
                H->>H: 本文を読まず、Timeout としてステータスに沿って再試行判定
            else Timed::Late で本文のチャンクを取得済み
                D-->>H: read_body が読み取り分のみ計上し、Timeout を返す
            end
            H->>H: SendSlot を drop、結果に応じて再試行または終了
        end
    end
```

`attempt_deadline` は送信許可直後に採った時刻から固定する。`before` は期限を観測したら次の poll を始めず、タイマーで起床する。時刻の確認と poll は不可分ではなく、既に走っている同期処理や OS 上の通信を途中で止める保証はない。遅れて得た 2xx は通信タイムアウトと同じ再試行判定、遅れた 429・500・502・503・504 はステータスと `Retry-After` で判定する。遅れた 404 などは `NonRetryableStatus` で打ち切る。遅れて得た reqwest エラーはエラー種別の分類を維持する。

### レスポンス本文の取得と BodyBudget の消費

`attempts` がステータスを記録してから本文に進む経路。再試行対象のステータスの応答は、本文を読まずに破棄する。

```mermaid
sequenceDiagram
    participant H as HttpClient::attempts
    participant B as client::read_body
    participant R as reqwest::Response
    participant M as BodyBudget / AttemptReport
    H->>B: Response を move、試行期限と本文上限、可変借用を渡す
    B->>R: content_length を調べる
    alt 長さが既知で上限超過
        B-->>H: 本文を読まずに超過を返す、使用バイト数の追加なし
    else チャンク読み取りへ
        loop EOF、失敗または超過まで
            B->>R: deadline::before で chunk を取得
            alt チャンクを取得
                B->>M: body_bytes_read に加算
                alt 期限後に取得
                    B->>B: チャンク破棄、Timeout
                else 応答上限または予算超過
                    B->>B: チャンク破棄、上限エラー
                else 格納可
                    B->>B: Vec に追加
                    B->>M: body_bytes_stored を加算、BodyBudget::charge
                end
            else 期限内に EOF
                B->>B: Complete に Vec を move
            else 取得失敗、期限切れまたは遅れた EOF
                B->>B: Failed、部分的な Vec を破棄
            end
        end
        B-->>H: BodyRead、Response は drop
    end
    H->>H: SendSlot を drop、HTTP 応答またはエラーへ変換
```

| `read_body` の結果 | `attempts` の扱い |
| --- | --- |
| `Complete` | `ResponseBody::Complete`。2xx は取得後に記録した時刻も試行期限内であることが必要 |
| `OverResponseLimit` | 2xx は `BodyTooLarge`、それ以外はステータスを保持して `ResponseBody::TooLarge` |
| `OverResourceLimit` | `ResourceBytesExceeded`。`AttemptReport` に取得済みのステータスを残す |
| `Failed` | 2xx は分類に従って再試行を検討。それ以外は `ResponseBody::Unavailable` |

`over_limit` は単一応答の上限（製品では 2xx が 32 MiB、それ以外が 64 KiB）を先に判定し、次に 128 MiB から始まる `BodyBudget::remaining` を見る。すでに格納したバイトは、再試行やキャンセル後も消費済みのまま。`body_bytes_read` は `chunk()` が返した分、`body_bytes_stored` は実際に格納した分で、両方ともページ内の全試行の累計。

### ConnState の生成・共有・回収

```mermaid
sequenceDiagram
    participant A as Connection X の要求 A
    participant B as Connection X の要求 B
    participant T as RateLimiter / Table
    participant X as ConnState X / Bucket
    participant N as 未登録の Connection の要求
    A->>T: state(X)、table をロック
    T->>X: 未登録なので ConnState::new、空きのある Bucket を生成
    T-->>A: 表が Arc を保持し、もう一つの Arc を返してアンロック
    B->>T: state(X)、table をロック
    T-->>B: 既存 Arc を clone して返しアンロック
    Note over A,B: 待機・再試行を含め、各ページが自分の Arc を保持
    A->>A: 完了または中断で Arc を drop
    B->>B: 完了または中断で Arc を drop
    N->>T: 新規キーで state、閾値に達したので掃除
    T->>T: table ロック内で Arc::strong_count を確認
    opt テーブルだけが X の Arc を所有
        T->>X: bucket をロックして reclaimable を確認
        X-->>T: 判定後に bucket をアンロック
        alt tat が現在以下で cooldown が無いか終了済み
            T->>T: retain から外して最後の Arc を drop
        else 回収条件を満たさない
            T->>T: X を保持
        end
    end
    alt 掃除後に空きあり
        T-->>N: 新しい状態を挿入し Arc を返す、table をアンロック
    else 上限のまま
        T-->>N: 上限での再掃除を抑制し RateStateExhausted、table をアンロック
    end
```

`state` は既存キーの参照を先に処理する。掃除は新規キーが来たときに同期的に行い、初期閾値は 64、状態上限は 65,536。空きができなかった上限時の掃除は、次の掃除まで原則 1 秒空ける。ほかの要求が Arc を持つ状態、`UntilRestart`、ロックが poison された Bucket は回収対象外。`tat` が未来ならクールダウン終了後も状態を保持する。

テーブルのロックで `state` による新たな Arc の取得と掃除が排他になる。すでに要求が持っている Arc はテーブルをロックせずに drop できる。`sweep` が `strong_count > 1` を観測して残した状態は、その直後に最後の要求が終わると次回以降の回収候補になる。`strong_count == 1` の場合はテーブルが唯一の所有者なので、そのロックの内側で安全に回収可否を確かめられる。

## 読むときの境界

- `try_consume` が `Granted` を返した時点で GCRA のトークンを消費する。許可後に組み立てで期限が切れたり Future がキャンセルされたりしても、トークンは戻さない。`report.attempts` は `reqwest` の `send` 呼び出し数、`last_status` は最後に取得した HTTP ステータス。Permit は Future の drop でも返る。ソケット数や、外部サーバーで継続する処理の数はこの枠で管理しない。
- `client::builder` が HTTPS・HTTP/1.1 を指定し、プロキシ・リダイレクト・reqwest の再試行を無効にする。IE の再試行ループは `attempts` にある。`client::authorization` は外部トークンを借り、作業バッファを消去し、`HeaderValue` に sensitive を設定する。エラー型とログは分類や `ConnectionId` などを扱い、URL や資格情報、本文を載せない。
- 試験から読む場合は [`transport/tests.rs`](../../src/transport/tests.rs) の `a_429_cools_the_connection_down_for_every_fetch`、`requests_in_flight_never_exceed_the_limit`、`a_late_chunk_is_counted_as_read_only`、[`rate_limit/tests.rs`](../../src/transport/rate_limit/tests.rs) の `waiting_requests_get_no_grant_before_the_cooldown_ends`、`only_states_like_new_ones_are_reclaimed` を開く。試験用の `after_build`、`deadline::late`、`test_support` は `cfg(test)` で追加される。
- 仕様・保証範囲・後続作業は [Phase 4 の Transport 詳細](../phase-4.md#3-transport)、期限をまたいだ結果の扱いと CI の対象は [Phase 4 の記録](../phase-4-record.md) を参照する。

再試行する通信エラーは `Timeout`、`ConnectFailed`、`ConnectionLost`。例では送信時のエラーを示したが、2xx の本文取得に失敗したときも `RetryBasis::of_failure` へ進む。`retry::next` は最大 3 試行の範囲で、最初と次の backoff を 1 秒・2 秒とする。HTTP ステータスからの再試行では `Retry-After` が有効なら backoff との最大値を使う。`Refusal::Internal` は前回結果より優先する。

期限内に受信した再試行対象ステータスで打ち切った場合は、`Previous::Status` から `HttpResponse` と `ResponseBody::NotRead` を返す。通信エラーや期限後の応答は `Previous::Failed` を経て `TransportError` になる。どちらにも `AttemptReport` が付く。
