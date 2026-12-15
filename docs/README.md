# Integration Engine の文書

ローカルでのセットアップ、起動、診断は [ルート README](../README.md) を参照する。

| 文書 | 役割 |
| --- | --- |
| [AGENTS.md](../AGENTS.md)・[CLAUDE.md](../CLAUDE.md) | 共通の作業権限、設計承認と実装開始の指示、テスト・レビュー、Git の規約。Claude Code は `AGENTS.md` を読み込む |
| [architecture.md](architecture.md) | IE と Dashboard の責務。現行のモジュール、承認済みの基本方針、後続の構想 |
| [コード読解ガイド](code-guide/README.md) | Phase 1〜4B の実装を読む順序。型の所有・共有、関数の呼び出し、正常時と異常時の処理を図でたどる |
| [roadmap.md](roadmap.md) | Phase 0〜8 の計画、初期 MVP の範囲、現在の進捗 |
| [development.md](development.md) | OS ごとの環境、Docker、ビルド・試験、CI、独立レビュー、実機検証、引き継ぎ |
| [phase-1.md](phase-1.md) | Phase 1 の実装ガイド。コードの読み順、接続先の制約、終了処理、結合試験の実装 |
| [phase-1-record.md](phase-1-record.md) | Phase 1 の R1〜R3 の経緯、過去の検証結果、未検証事項と残存リスク、macOS の検証手順 |
| [phase-2.md](phase-2.md) | データ永続化の承認済み契約と検証条件、Todoist API との最終照合事項。2026-12-15 に Phase 4B の B4-1・B4-2 の受理条件を追記（保存の契約は変えない） |
| [phase-2-record.md](phase-2-record.md) | Phase 2 の実装・検証・レビュー・完了承認と引き継ぎの記録。Phase 2 は Completed。Ubuntu ネイティブは NOT RUN で、完了条件からの除外を承認済み。PR #4 で `main` にマージ済み |
| [phase-3.md](phase-3.md) | API 認証・認可基盤の承認済み仕様（決定事項 D1〜D12 を反映）。Phase 3 は Completed。キーの形式、スキーマ、認可、管理 CLI、HTTP エラー契約、検証条件 |
| [phase-3-record.md](phase-3-record.md) | Phase 3 の実装・検証の記録。設計判断、検証結果、未検証事項と残存リスク。独立レビュー R1、R1 の再レビュー（R2）、R2 の再レビュー（R3）、R3 の再レビュー（R4）、R4 の限定独立レビュー（R5）の指摘と修正・再検証。R5 の限定独立レビューの結果と、Windows の実機検証への引き継ぎ。Windows・Docker Compose の実機検証、CI の結果と完了承認。Phase 3 は Completed。Ubuntu ネイティブは NOT RUN で、完了条件からの除外を承認済み。PR #5 で `main` にマージ済み |
| [phase-4-research.md](phase-4-research.md) | Phase 4 の事前調査の記録（2026-12-11）。reqwest・Todoist API v1・公式 SDK の公式資料から確認した事実、未確認事項、設計候補の比較。推奨案は [Phase 4 の詳細仕様](phase-4.md) の承認済み事項が優先する |
| [phase-4.md](phase-4.md) | HTTP 通信基盤・Todoist Provider の詳細仕様（Approved、2026-12-11 に P-15 承認。最終レビュー指摘 F-1〜F-4 と、4A の独立レビュー・再レビュー R2 への対応（契約は変えない）、B-1、再レビュー R3 の Low（文書の訂正）、4B の追加判断 B4-1〜B4-6 と独立レビュー R1 の Low 3 件への対応（2026-12-15）を反映）。承認済み事項と追加判断 P-1〜P-14・Q-1〜Q-13・N-1〜N-3、Transport（送信直前のレート制限、429 のクールダウン、状態の回収、エラーの分類）・外部トークン・Config・Provider の詳細案、エラーコード、試験と負荷試験、実装区分 4A〜4D、承認済み 30 項目の反映先 |
| [phase-4-record.md](phase-4-record.md) | Phase 4 の承認・実装・検証の記録。Phase 4A（Transport・外部トークン・Config）の独立レビューと再検証、コードの指紋、最終候補の CI #48955523282（全 4 ジョブ PASS）、主要コードの読解と理解度確認、2026-12-13 のユーザー最終承認、後続 Phase の未実施事項。Phase 4A は [Completed](phase-4-record.md#4a-の最終検証と完了承認)。Phase 4B（Todoist の DTO・デコード・Domain への変換）の [実装とローカル検証](phase-4-record.md#4b-の実装と検証) 、[追加判断 B4-1〜B4-6 の反映・再検証](phase-4-record.md#4b-の追加判断-b4-1b4-6-の反映)、[独立レビュー R1 への対応](phase-4-record.md#4b-の独立レビュー-r1-への対応)、[R2 前の文書の最終修正](phase-4-record.md#4b-の-r2-前の文書の最終修正)、[独立再レビュー R2 への対応](phase-4-record.md#4b-の独立再レビュー-r2-への対応)（2026-12-15、未コミット、差分に限った独立の最終確認の前。Completed ではない） |

## 参照順

1. 作業を引き継ぐときは、共通規約とロードマップで作業範囲・承認状態を確認する。
2. 全体像はアーキテクチャ、ソースの入口と読み順はコード読解ガイド、起動と操作はルート README を読む。
3. 対象 Phase の設計・実装ガイドと対応する記録を照合し、参照されているコードと実装・検証時のコミットを確認する。
4. 検証するときは開発・検証手順と対象 Phase の合格条件を照合する。結果は対応する記録に追記する。
