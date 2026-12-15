# Integration Engine コード読解ガイド

Phase 1〜4B のソースを、実際の入口、値の持ち主、エラー時の戻り先からたどる。Phase 1〜4A のガイドが参照したコミットは `81cb6677fe3a80533a7ddd990bc9b7368839bc29`（`phase-4/4a-transport`）。Phase 4A の製品コードは [CI の対象コミットを記載した実装記録](../phase-4-record.md#4a-の-ci-の結果と終了条件) の `b3ab1cc8531fdc5052a6e95b2fe8bf5dd95f700c` と同じ。[Todoist Provider](todoist-provider.md) と全体構造の `providers` は、`phase-4/4b-todoist-dto` の基点 `5e2ec47f06ac3c317803b926be84d24edf28603c`（PR #6 のマージコミット）に未コミットの Phase 4B の差分（`src/providers/`、`src/domain/time.rs`・`error.rs`・`tests.rs`、`src/lib.rs`、`Cargo.toml`・`Cargo.lock`）を加えた作業ツリーと照合した（[4B の記録](../phase-4-record.md#4b-の実装と検証)）。独立レビュー R1 への対応の後の作業ツリー（コードの指紋 `1b5316eed07f44c110d8875c5c609080f964a6aaf73861cc23abe6e9ee2232fd`）とも再照合した（[R1 への対応](../phase-4-record.md#4b-の独立レビュー-r1-への対応)）。

まず [全体構造](overview.md) の `main` と `lib.rs` を読み、追いたい入口を選ぶ。通常の読解順は表の上から下へ進む。Transport の並行処理を先に読む場合は、[Transport の所有図](transport.md#型と寿命) を見てから、調べたいシーケンスへ進む。

| ガイド | 最初に開くコード | 読み取れること |
| --- | --- | --- |
| [全体構造](overview.md) | [`main.rs`](../../src/main.rs) の `main` と [`lib.rs`](../../src/lib.rs) | バイナリとライブラリの境界、現行の配線 |
| [アプリケーション基盤](foundation.md) | [`main.rs`](../../src/main.rs) の `run` | Config、起動、ヘルスチェック、停止期限 |
| [永続化](persistence.md) | [`todoist_tasks.rs`](../../src/storage/store/todoist_tasks.rs) の `replace_todoist_tasks` | キャッシュの原子性、COMMIT 確認、Migration |
| [認証・セキュリティ](security.md) | [`auth.rs`](../../src/api/auth.rs) の `authenticate` | 受信キー、操作時の認可、管理 CLI、外部トークン |
| [HTTP Transport](transport.md) | [`transport/mod.rs`](../../src/transport/mod.rs) の `HttpClient::get` と `HttpClient::attempts` | 送信許可、再試行、429、期限、本文、状態回収 |
| [Todoist Provider の DTO・デコード・変換](todoist-provider.md) | [`decode.rs`](../../src/providers/todoist/decode.rs) の `tasks` と [`convert.rs`](../../src/providers/todoist/convert.rs) の `tasks` | 3 状態の DTO、件数とラベルの上限、`LabelBudget` の借用、エラーの分類と位置、Domain への変換、日時の判定 |

構造図の矢印には所有、借用、共有、モジュール依存のいずれかを記す。呼び出し図の実線は呼び出しを表し、図中の分岐ラベルは呼び出し条件を示す。時系列やロック解放の位置はシーケンス図で確認する。シーケンス図の参加者には関数の実行主体や外部システムも含める。

現行の `serve` が公開するのは `/health` と `/ready`。API キー管理 CLI は稼働経路にあり、業務ルート用の認証ミドルウェアと認可メソッドはライブラリに実装されている。Phase 4A の Transport と外部トークン型も実装済みで、Transport の呼び出し元は参照コミット上で試験コードに限られる。Phase 4B の Todoist のデコードと変換も、呼び出し元は試験だけである（取得とページングは Phase 4C）。実装・試験・完了承認の状態は [Phase 4 の記録](../phase-4-record.md#承認と進捗) を参照する。

## 更新方法

入口の配線、型の所有者、ロック／Permit のスコープ、失敗時の戻り値を変更したときは、該当ガイドの読み順・呼び出し図・シーケンス図をその差分と一緒に更新する。更新時は読み取ったソースのコミット SHA を確認し、Mermaid と相対リンクを検証する。設計判断や合格条件は対応する [設計書・検証記録](../README.md) に残す。
