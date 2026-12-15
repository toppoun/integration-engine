# Todoist Provider の DTO・デコード・変換（Phase 4B）

[参照コミットとガイド一覧](README.md) · [HTTP Transport](transport.md) · [永続化](persistence.md) · [詳細仕様 6.4〜6.7 節](../phase-4.md#64-dto-とデコード案)

`providers::todoist` は、Todoist の一覧 API の 1 ページの本文（`&[u8]`）を Domain 値の列に変える。処理は 2 段で、[`decode`](../../src/providers/todoist/decode.rs) が本文を非公開の DTO に読み、[`convert`](../../src/providers/todoist/convert.rs) が DTO を Domain の生成関数に渡す。

- デコードは構造、JSON の型、属性の有無を検査する。`results` の 200 件、1 タスクの `labels` の 1,024 件、取得全体のラベルの 1,000,000 件は、読み取りの途中で適用する。失敗は既知の属性名と配列の添字だけでできた位置とともに分類する。
- 変換は、属性の欠損と `null` を Phase 2 の表に照らして検査し、プロジェクトの 2 形式と Due の種別を判定する。値の意味は Domain の生成関数と解析関数が検査する。
- 参照時点で、これらを呼ぶのは試験だけである。ページを取得する `TodoistClient`、ページング、Provider 全体のエラー型（`TodoistError`・`FetchReport`）と観測は Phase 4C で実装する。[`lib.rs`](../../src/lib.rs) は `providers` を `pub(crate)` にし、試験以外のビルドでは `dead_code` を `expect` する（4A の `transport` と同じ扱い）。

## モジュール構成

矢印はモジュールの依存（`use`）。`dto` と `decode` は互いの型を使う（`decode` は DTO と Tasks の Seed を、`dto` は `LabelBudget` を使う）。

```mermaid
flowchart TD
    lib["lib.rs · pub(crate) mod providers"]
    providers["providers/mod.rs · pub(crate) mod todoist"]
    todoist["providers/todoist/mod.rs · mod convert / decode / dto"]
    dto["dto.rs<br/>Field / Object / BoundedVec / PageDto<br/>ProjectDto / TaskDto / DueDto / DeadlineDto / DurationDto<br/>TasksPageSeed / TaskSeed / LabelsSeed / BoundedSeed / FieldSeed / KeySeed"]
    decode["decode.rs<br/>projects / tasks / classify / kind_of<br/>LabelBudget / LabelLimit / SafePath / Step / PageError / PageErrorKind"]
    convert["convert.rs<br/>projects / tasks / Page / At"]
    todoistdomain["domain/todoist<br/>TodoistProject / TodoistTask / Due / Deadline / Duration<br/>TodoistProjectId / TodoistTaskId / Priority / DurationUnit"]
    time["domain/time.rs · parse_date / parse_local_datetime / parse_rfc3339_utc"]
    error["domain/error.rs · DomainError"]
    json["serde_json · Deserializer / Error::classify"]
    path["serde_path_to_error · Deserializer / Track / Path / Segment"]
    lib --> providers
    providers --> todoist
    todoist --> dto
    todoist --> decode
    todoist --> convert
    decode -->|DTO の型と TasksPageSeed| dto
    dto -->|LabelBudget と LabelLimit| decode
    convert -->|DTO の型を分解| dto
    convert -->|PageError / SafePath / Step| decode
    convert -->|生成関数| todoistdomain
    convert -->|日時の解析| time
    decode -->|source として保持| error
    decode --> json
    decode --> path
```

## DTO と Domain の関係

DTO の属性はすべて [`Field<T>`](../../src/providers/todoist/dto.rs)（`Missing`・`Null`・`Value(T)`）で、型は保存型（`i32`、優先度は `i16`）、`String`、`bool`、入れ子の DTO、ラベルの `Vec<String>` のいずれか。変換は DTO を分解し、`String` と `Vec` を Domain 値へ move する（複製しない）。

```mermaid
flowchart LR
    page["PageDto of T<br/>results: Field of BoundedVec of T, 200<br/>next_cursor: Field of String"]
    proj["Object of ProjectDto<br/>19 属性の Field"]
    task["TaskDto<br/>21 属性の Field"]
    due["Object of DueDto · date / timezone / is_recurring / string / lang"]
    deadline["Object of DeadlineDto · date / lang"]
    duration["Object of DurationDto · amount / unit"]
    out["Page of T<br/>items: Vec / next_cursor: Option of String"]
    dproj["TodoistProject<br/>TodoistProjectFields"]
    dtask["TodoistTask<br/>TodoistTaskFields"]
    ddue["Due / DueDate"]
    ddeadline["Deadline"]
    dduration["Duration / DurationUnit"]
    page -->|parts: into_vec で move| out
    proj -->|convert_project| dproj
    task -->|convert_task| dtask
    task -->|due の Field| due
    task -->|deadline の Field| deadline
    task -->|duration の Field| duration
    due -->|convert_due| ddue
    deadline -->|convert_deadline| ddeadline
    duration -->|convert_duration| dduration
    dproj -->|items に move| out
    dtask -->|items に move| out
```

| DTO | Domain | 変換関数 | 変換で検査すること | Domain が検査すること |
| --- | --- | --- | --- | --- |
| `PageDto<T>` | `Page<T>` | `parts` | `results` の欠損・`null`（`invalid_page`）、`next_cursor` の欠損（`invalid_cursor`） | — |
| `ProjectDto` | `TodoistProject` | `convert_project` | 必須・`null`、2 形式の判別と各形式の属性（個人用の `folder_id` は欠損だけ。B4-2）、Inbox 変換表 | ID の空文字、任意 ID の空文字、日時の精度 |
| `TaskDto` | `TodoistTask` | `convert_task` | 全属性の必須・`null` | ID・ユーザー ID の空文字、優先度 1〜4、日時の精度 |
| `DueDto` | `Due` | `convert_due` | 必須・`null`、種別の判定（[日時の判定フロー](#日時の判定フロー)） | 日付・日時の形式と精度、ゾーン名の空文字 |
| `DeadlineDto` | `Deadline` | `convert_deadline` | `date` の必須・`null` | 日付の形式と範囲 |
| `DurationDto` | `Duration` | `convert_duration` | `amount`・`unit` の必須・`null` | 正の量、`minute`・`day` |

位置の規則（[`At`](../../src/providers/todoist/convert.rs)）: 1 つの属性だけを受け取る生成関数・解析関数の失敗はその属性（`results[i].priority`、`results[i].due.date`）、複数の属性を検査する生成関数（`TodoistTask::new`、`Due::new` など）の失敗はそのオブジェクト（`results[i]`、`results[i].due`）を位置とする。

## Deserialize・Deserializer・Visitor の関係

serde では、読み取る側（`Deserialize` を実装する型、または状態を持つ `DeserializeSeed`）が `Deserializer` に「何を期待するか」を `deserialize_map`・`deserialize_seq`・`deserialize_option`・`deserialize_str` のどれかで伝える。`Deserializer`（ここでは serde_json の `Deserializer` を serde_path_to_error の `Deserializer` が包んだもの）は JSON を解析し、実際の値に応じて `Visitor` の `visit_map`・`visit_seq`・`visit_none`・`visit_some`・`visit_str` を呼び返す。期待と違う値なら `invalid_type` のエラー（serde_json の分類は `Data`）になる。

この Provider の読み取り側は次のとおり。

| 読み取り側 | 呼ぶ `deserialize_*` | 呼び返される `Visitor` のメソッド | 役割 |
| --- | --- | --- | --- |
| `Field<T>`（`FieldSeed`） | `deserialize_option` | `visit_none` → `Null`、`visit_some` → 内側の Seed で `Value` | 欠損（既定値の `Missing`）・`null`・値の区別 |
| `Object<T>`（`ObjectVisitor`） | `deserialize_map` | `visit_map` → `MapAccessDeserializer` で derive の DTO を読む | オブジェクトだけを受理（配列を構造体として受理させない） |
| `BoundedVec<T, N>`（`BoundedSeed`） | `deserialize_seq` | `visit_seq` → 最大 N 件、N + 1 件目は `IgnoredAny` で有無だけ | `results` の 200 件 |
| `TasksPageSeed`・`TaskSeed` | `deserialize_map` | `visit_map` → キーを照合し、属性ごとに `read`・`read_seed` | Tasks のページとタスク。`LabelBudget` を下へ貸す |
| `LabelsSeed` | `deserialize_seq` | `visit_seq` → 上限の確認の後に `String` を 1 件ずつ | 1 タスク 1,024 件と取得全体 1,000,000 件 |
| `KeySeed<K>` | `deserialize_str` | `visit_str` → 既知の属性なら `Some(K)` | 属性名の照合（文字列は保持しない） |

`Object<T>` の読み取り（Projects の要素、`due`・`deadline`・`duration`、Projects のページ）は次の順に進む。

```mermaid
sequenceDiagram
    participant Parent as 親の Visitor（BoundedSeed::visit_seq など）
    participant Obj as Object::deserialize
    participant Path as serde_path_to_error::Deserializer
    participant Json as serde_json::Deserializer
    participant OV as ObjectVisitor
    participant Dto as derive した DTO
    Parent->>Obj: next_element_seed / next_value_seed
    Obj->>Path: deserialize_map(ObjectVisitor)
    Path->>Json: deserialize_map(包んだ Visitor)
    alt 値がオブジェクト
        Json->>OV: visit_map(MapAccess)
        OV->>Dto: deserialize(MapAccessDeserializer)
        Dto->>Dto: 既知のキーごとに next_value で Field を読む / 未知のキーは IgnoredAny / 2 回目のキーは duplicate_field
        Dto-->>OV: DTO（欠けた属性は Missing）
        OV-->>Parent: Ok(Object(DTO))
    else 配列・数値・文字列・真偽値・null
        Json-->>Path: Err(invalid_type、分類は Data)
        Path->>Path: Track に現在の位置を記録（最初の 1 回だけ）
        Path-->>Parent: Err
    end
```

## DeserializeSeed の呼び出し関係

serde の derive はフィールドに状態を渡せないため、Tasks はページ・要素・`labels` を手書きの Seed で読み、`&LabelBudget` を下へ貸す（仕様 6.4 節）。Projects は derive の DTO を `Object` と `BoundedVec` で包むだけで、予算を持たない。実線は呼び出し、ラベルは条件。

```mermaid
flowchart TD
    dt["decode::tasks · decode.rs"] -->|TasksPageSeed を渡す| dec["decode · decode.rs"]
    dp["decode::projects · decode.rs"] -->|PhantomData を渡す| dec
    dec -->|Tasks| tps["TasksPageSeed::visit_map · dto.rs"]
    dec -->|Projects| obj["Object::deserialize → PageDto の derive · dto.rs"]
    tps -->|キーごと| key["KeySeed::visit_str · dto.rs"]
    tps -->|results| rs1["read_seed(BoundedSeed of TaskSeed) · dto.rs"]
    tps -->|next_cursor| rd1["read · dto.rs"]
    tps -->|未知のキー| ign["next_value of IgnoredAny"]
    rs1 --> fs["FieldSeed::visit_some · dto.rs"]
    fs --> bs["BoundedSeed::visit_seq · dto.rs"]
    bs -->|最大 200 件、要素ごとに Seed を Copy| ts["TaskSeed::visit_map · dto.rs"]
    bs -->|201 件目| ign
    bs -->|格納| pw["push_within · dto.rs"]
    ts -->|キーごと| key
    ts -->|labels| rs2["read_seed(LabelsSeed) · dto.rs"]
    ts -->|他の 20 属性| rd2["read → FieldSeed of PhantomData · dto.rs"]
    rd2 -->|due / deadline / duration| obj2["Object::deserialize · dto.rs"]
    rs2 --> ls["LabelsSeed::visit_seq · dto.rs"]
    ls -->|上限の手前| str["next_element of String"]
    ls -->|上限で次の要素の有無| ign
    ls -->|格納| pw
    ls -->|予算| lb["LabelBudget::is_exhausted / accept / exceed · decode.rs"]
    obj -->|results| bv["BoundedVec::deserialize → BoundedSeed of PhantomData · dto.rs"]
    bv --> bs
```

`read`・`read_seed` は、属性の格納先がまだ `Missing` でなければ値を読む前に `duplicate_field` を返す（derive と同じ）。`TaskKey` は `match` が網羅的なので、名前を照合したのに読み飛ばす属性は作れない。

## LabelBudget の所有権と借用

```mermaid
flowchart TD
    owner["呼び出し元 · 1 回の Tasks の取得ごとに 1 つ所有<br/>参照時点は試験、4C は fetch_tasks"]
    budget["LabelBudget<br/>remaining: Cell of u32（1,000,000 から減るだけ。変えるのは accept だけ）<br/>exceeded: Cell of Option of LabelLimit"]
    lend["decode::tasks の呼び出し · ページごと"]
    page["TasksPageSeed · budget: 共有参照"]
    task["TaskSeed · Copy、要素ごとに複製"]
    labels["LabelsSeed · Copy"]
    classify["classify · 失敗したデコードの分類"]
    owner -->|所有| budget
    lend -->|同じ値を共有借用で貸す| budget
    page -->|共有参照を保持| budget
    task -->|共有参照を保持| budget
    labels -->|is_exhausted で確かめ、読めたら accept で 1 件減らし、上限で exceed| budget
    classify -->|take で exceeded を取り出す| budget
    owner -->|ページごとに貸す| lend
    lend -->|Seed を生成| page
    page -->|results の要素ごとに Copy| task
    task -->|labels で Copy| labels
```

- 共有参照から数えるために `Cell` を使う。デコードは 1 つのスレッドで同期的に進むため、`Mutex`・`Arc`・グローバル変数は使わない。`LabelBudget` は `Sync` でなく、別スレッドと共有できない。
- 読めたラベルだけを数える。要素の読み取りが失敗した場合は数えない。失敗したデコードの分を戻す処理はない（取得全体が失敗するため）。
- `remaining` を変えるのは引数のない `accept()` だけで、内部の `checked_sub(1)` で 1 件だけ減らす。0 のときは状態を変えずに `Err(LabelLimit::Total)` を返す（`LabelsSeed` は先に `is_exhausted()` で確かめるので起きないが、起きれば取得全体の上限として失敗させる）。呼び出し側は残りを設定できず、残りは増えない。試験は `#[cfg(test)]` の `with_remaining`（`TOTAL` 以下だけを受け付ける）で途中の残りから始める（R1-N03）。
- `exceeded` は `classify` が `take` で取り出す。同じ予算で次のページをデコードしても、前の失敗の分類は残らない。上限にちょうど達して正常に終わるデコード（1 タスク 1,024 件、累積 1,000,000 件、残り 0 での空の `labels`）は `exceeded` を設定しない。`exceed` を呼ぶのは `LabelsSeed::stop` だけで、上限を超える要素があるときに限るためで、同じ予算での次の失敗の分類は変わらない（試験 `decode::tests::reaching_a_label_limit_leaves_nothing_for_the_next_error`、R2-N01）。
- 受理した件数は `accepted()`（`1,000,000 − remaining`）。`remaining` は 1,000,000 以下で、加算もしないので溢れない。4C は取得ごとに `LabelBudget::new()` で作って各ページに貸し、失敗時の `labels_before` と `FetchReport` に `accepted()` を使う（仕様 7.2・7.5 節）。

## デコード・変換のシーケンス

### 正常な Tasks のページ

```mermaid
sequenceDiagram
    participant C as 呼び出し元（4C のページング、参照時点は試験）
    participant D as decode::tasks / decode
    participant S as TasksPageSeed ほかの Seed
    participant B as LabelBudget
    participant V as convert::tasks
    participant Dom as Domain の生成関数・解析関数
    C->>D: tasks(body, 予算の共有参照)
    D->>D: from_slice(body) と Track::new
    D->>S: deserialize(serde_path_to_error で包んだ Deserializer)
    loop results の要素（最大 200）
        S->>S: TaskSeed::visit_map（属性ごとに Field）
        loop labels の要素
            S->>B: is_exhausted（残りの確認）
            S->>S: next_element of String
            S->>B: accept()（読めた 1 件を数える）
        end
    end
    S-->>D: Ok(PageDto of TaskDto)
    D->>D: end()（空白以外の残りがないこと）
    D-->>C: Ok(PageDto)
    C->>V: tasks(PageDto)（move）
    V->>V: parts（results・next_cursor）
    loop 要素 i（enumerate）
        V->>Dom: TodoistTaskId::new / Priority::new / time::parse_* / Due::new ほか
        Dom-->>V: Ok
        V->>Dom: TodoistTask::new(fields)
    end
    V-->>C: Ok(Page · items と next_cursor)
```

### ラベルの上限とデコードの失敗

1,025 件目（1 タスク）または取得全体の 1,000,001 件目は、`IgnoredAny` で存在だけを確かめた時点で失敗し、`String` を作らない。serde_json はエラーを受けると配列とオブジェクトの残りを解析しない。

```mermaid
sequenceDiagram
    participant D as decode
    participant L as LabelsSeed::visit_seq
    participant B as LabelBudget
    participant P as serde_path_to_error
    participant K as classify / kind_of
    L->>L: labels.len() == 1,024 か（PerTask）
    L->>B: is_exhausted()（Total）
    alt 1,024 件に達した、または残りが 0
        L->>L: next_element of IgnoredAny
        alt 次の要素がある
            L->>B: exceed(PerTask を優先、なければ Total)
            L-->>P: Err(invalid_length)
            P->>P: 位置 results[i].labels を記録
            P-->>D: Err
            D->>K: classify(分類, 位置, 予算)
            K->>B: take_exceeded()
            K-->>D: PerTask は invalid_field / Total は too_many_labels
        else 配列の終わり
            L-->>D: Ok(それまでのラベル)
        end
    else どちらの上限にも達していない
        L->>L: next_element of String
        alt 文字列を読めた
            L->>B: accept()（1 件だけ減らす）
        else 文字列でない
            L-->>P: Err(invalid_type、予算は減らさない)
        end
    end
```

### 変換の途中の失敗

要素は `enumerate` の順に変換し、`collect::<Result<Vec<_>, _>>()` で集める。最初に失敗した要素のエラーを返した時点で、変換済みの要素を持つ `Vec` と残りの DTO は破棄され、呼び出し元には `Page` が渡らない。

```mermaid
sequenceDiagram
    participant C as 呼び出し元
    participant V as convert::tasks
    participant T as convert_task
    participant Dom as Domain
    C->>V: tasks(PageDto)
    V->>T: 要素 0
    T-->>V: Ok(TodoistTask)
    V->>T: 要素 1
    T->>Dom: TodoistTaskId::new("")
    Dom-->>T: Err(DomainError::Empty)
    T-->>V: Err(invalid_value、位置 results[1].id、source は DomainError)
    V->>V: collect が止まり、要素 0 と残りの DTO を破棄
    V-->>C: Err(PageError)（部分的なページは返さない）
```

## エラー分類のフロー

```mermaid
flowchart TD
    start["デコードまたは変換の失敗"] --> where{どこで}
    where -->|serde のエラー| ex{"LabelBudget の exceeded（take）"}
    ex -->|Total| tml["todoist.too_many_labels"]
    ex -->|PerTask| ifl1["todoist.invalid_field"]
    ex -->|なし| cat{"serde_json の classify()"}
    cat -->|Syntax / Eof / Io| ij["todoist.invalid_json"]
    cat -->|Data| pos{"位置（SafePath の Step）"}
    pos -->|空（最上位の重複を含む）、または results| ip["todoist.invalid_page"]
    pos -->|next_cursor| ic["todoist.invalid_cursor"]
    pos -->|"results[i] とその下"| ifl2["todoist.invalid_field"]
    pos -->|それ以外| ip
    where -->|"end()（末尾の余分なデータ）"| ij
    where -->|"parts"| parts{"PageDto"}
    parts -->|results が Missing / Null| ip
    parts -->|next_cursor が Missing| ic
    where -->|"convert_*"| conv{"原因"}
    conv -->|欠損・許されない null・禁止属性・種別の組み合わせ・Fixed の T と Z 以外| ifl3["todoist.invalid_field"]
    conv -->|DomainError| iv["todoist.invalid_value（source に DomainError）"]
```

- 位置は [`SafePath::from_path`](../../src/providers/todoist/decode.rs) が serde_path_to_error の `Segment` を 1 つずつ変換して作る。`Seq` は添字、`Map` はキーが `ATTRIBUTES`（[`dto.rs`](../../src/providers/todoist/dto.rs)）と完全一致する場合だけその `&'static str`、それ以外のキー・`Enum`・`Unknown` は `?`。文字列化したパスは使わない。
- ページの最上位の `results`・`next_cursor` の重複は、値を読む前の `duplicate_field` なので位置が空になり、位置なしの `todoist.invalid_page` になる。`next_cursor` の型不一致は `invalid_cursor`、要素の属性の重複は `invalid_field` のまま（R1-N02）。
- serde_json のエラー・メッセージ・パスのキーは、分類の後に破棄する。`PageError` が持つのは種類、位置、Domain の失敗の `DomainError`（フィールド名だけ）である。
- serde_json は未知の属性の値を `IgnoredAny`（`ignore_value`）で再帰せずに読み飛ばすため、その下の位置は記録されず、未知のキーの `?` で止まる。読み飛ばしは深さを数えないので、128 段を超える入れ子も受理する。構文の誤りは `invalid_json` になる。IE は独自の深さの上限を設けない（B4-4）。スタックは使わないが、開いている入れ子の段数に比例するヒープ（serde_json の内部バッファ、1 段 1 バイト）と、読み飛ばすバイト数に比例する CPU 時間を使う。段数は、閉じた入れ子では本文の半分以下だが、閉じ括弧を欠いた不正な本文では本文の大きさ近くに達し、`Vec` の伸長とアロケーターの分だけ確保量・RSS はさらに増える。本文の上限はこのヒープの厳密な上限ではない（R1-N01）。事実の詳細は [詳細仕様 6.4 節の「未知の属性の入れ子」](../phase-4.md#64-dto-とデコード案)、試験は `decode::tests::unknown_attributes_are_skipped_at_any_depth`。

## 日時の判定フロー

```mermaid
flowchart TD
    attr{"属性"} -->|created_at / updated_at / added_at| r1["time::parse_rfc3339_utc（オフセットを許容し UTC に変換）"]
    attr -->|deadline.date| d1["time::parse_date"]
    attr -->|due.date| tz{"due.timezone"}
    tz -->|文字列| z{"is_fixed_form: 11 文字目が大文字の T、末尾が大文字の Z"}
    z -->|いいえ| f1["invalid_field（due.date）"]
    z -->|はい| fixed["time::parse_rfc3339_utc → Fixed（ゾーン名はそのまま）"]
    tz -->|null| t1{"date に T がある"}
    t1 -->|ある| floating["time::parse_local_datetime → Floating"]
    t1 -->|ない| date["time::parse_date → Date"]
    tz -->|欠損| t2{"date に T がある"}
    t2 -->|ある| f2["invalid_field（due.timezone）"]
    t2 -->|ない| date
    fixed --> newdue["Due::new（ゾーン名の空文字を拒否）"]
    floating --> newdue
    date --> newdue
```

| 解析関数 | 受理する形式 | 拒否（`DomainError`） |
| --- | --- | --- |
| [`parse_date`](../../src/domain/time.rs) | `YYYY-MM-DD`（10 バイト、数字と `-`） | 形式・暦にない日付は `Date`。範囲は 4 桁の年なので `check_date` の下限に届かない |
| [`parse_local_datetime`](../../src/domain/time.rs) | `YYYY-MM-DDThh:mm:ss`（大文字の `T`）と任意の `.` + 1〜9 桁 | 10 桁以上は chrono の前に `FractionDigits`、マイクロ秒未満は `SubMicrosecond`、閏秒は `LeapSecond`、その他は `LocalDateTime` |
| [`parse_rfc3339_utc`](../../src/domain/time.rs)（既存、変更なし） | RFC 3339（オフセット可。chrono の仕様で区切りに小文字の `t`・空白も受理）。Fixed の `due.date` では、その前に Provider が大文字の `T`・`Z` 以外を拒否する | `Rfc3339`、`FractionDigits`、`SubMicrosecond`、`LeapSecond` |

Fixed の `due.date` で、区切りが大文字の `T`、末尾が大文字の `Z` 以外の形式を拒否するのは Provider の制約（Q-13・B4-1）で、[`convert.rs`](../../src/providers/todoist/convert.rs) の `is_fixed_form` が `parse_rfc3339_utc` の前に確かめる。RFC 3339 の日付は 10 文字なので、区切りは必ず 11 文字目にある。共通の `parse_rfc3339_utc` は変えず、精度・閏秒・範囲はその契約で検査する。`T` の有無による判定は種別を選ぶためだけで、形式の検査は各解析関数が文字単位で行う。`parse_date`・`parse_local_datetime` の形式の失敗は `DomainError::Date`・`LocalDateTime`（フィールド名だけを持つ。B4-3）。

## 最初に読むコード

1. [`decode.rs`](../../src/providers/todoist/decode.rs) の `tasks` → `decode` → `classify` → `kind_of`。入口、末尾の検査、分類の順序を読む。
2. [`dto.rs`](../../src/providers/todoist/dto.rs) の `Field` と `FieldSeed`、`Object` と `ObjectVisitor`、`BoundedSeed::visit_seq` と `push_within`。3 状態、オブジェクトだけの読み取り、件数と容量の上限を確かめる。
3. [`dto.rs`](../../src/providers/todoist/dto.rs) の `TasksPageSeed::visit_map` → `TaskSeed::visit_map` → `read_seed` → `LabelsSeed::visit_seq`。`&LabelBudget` がどこを通って `labels` に届くかを追う。
4. [`decode.rs`](../../src/providers/todoist/decode.rs) の `LabelBudget`（`is_exhausted`・`accept`・`exceed`・`take_exceeded`・`accepted`、試験専用の `with_remaining`）と、[`dto.rs`](../../src/providers/todoist/dto.rs) の `LabelsSeed::stop`、`SafePath::from_path`、`PageError`。
5. [`convert.rs`](../../src/providers/todoist/convert.rs) の `tasks` → `parts` → `convert_task` → `convert_due` → `is_fixed_form`、補助の `required`・`nullable`・`optional`・`absent`・`At`。
6. [`convert.rs`](../../src/providers/todoist/convert.rs) の `convert_project`。2 形式の判別、個人用の `folder_id` の `absent`（B4-2）、Inbox 変換表を読む。
7. [`domain/time.rs`](../../src/domain/time.rs) の `parse_date`・`parse_local_datetime`・`is_date`・`is_time`。

試験は [`dto/tests.rs`](../../src/providers/todoist/dto/tests.rs)（オブジェクト限定、件数の上限、予算の共有）、[`decode/tests.rs`](../../src/providers/todoist/decode/tests.rs)（分類表、位置、末尾、深い未知の属性、秘密情報）、[`convert/tests.rs`](../../src/providers/todoist/convert/tests.rs)（Phase 2 の表の全行）、[`domain/tests.rs`](../../src/domain/tests.rs) の末尾の 2 件（日時の解析）。共通の試験データは [`test_support.rs`](../../src/providers/todoist/test_support.rs)。仕様と試験の対応は [Phase 4 の記録](../phase-4-record.md#4b-の試験項目との対応) にある。
