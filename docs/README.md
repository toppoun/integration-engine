# Integration Engine の文書

ローカルでのセットアップ、起動、診断は [ルート README](../README.md) を参照する。

| 文書 | 役割 |
| --- | --- |
| [AGENTS.md](../AGENTS.md)・[CLAUDE.md](../CLAUDE.md) | 共通の作業権限、設計承認と実装開始の指示、テスト・レビュー、Git の規約。Claude Code は `AGENTS.md` を読み込む |
| [architecture.md](architecture.md) | IE と Dashboard の責務。現行のモジュール、承認済みの基本方針、後続の構想 |
| [roadmap.md](roadmap.md) | Phase 0〜8 の計画、初期 MVP の範囲、現在の進捗 |
| [development.md](development.md) | OS ごとの環境、Docker、ビルド・試験、CI、独立レビュー、実機検証、引き継ぎ |
| [phase-1.md](phase-1.md) | Phase 1 の実装ガイド。コードの読み順、接続先の制約、終了処理、結合試験の実装 |
| [phase-1-record.md](phase-1-record.md) | Phase 1 の R1〜R3 の経緯、過去の検証結果、未検証事項と残存リスク、macOS の検証手順 |
| [phase-2.md](phase-2.md) | データ永続化の承認済み契約と検証条件、Todoist API との最終照合事項 |
| [phase-2-record.md](phase-2-record.md) | Phase 2 の実装・検証・レビュー・完了承認と引き継ぎの記録。Phase 2 は Completed。Ubuntu ネイティブは NOT RUN で、完了条件からの除外を承認済み。PR #4 で `main` にマージ済み |
| [phase-3.md](phase-3.md) | API 認証・認可基盤の承認済み仕様（決定事項 D1〜D12 を反映）。Phase 3 は Completed。キーの形式、スキーマ、認可、管理 CLI、HTTP エラー契約、検証条件 |
| [phase-3-record.md](phase-3-record.md) | Phase 3 の実装・検証の記録。設計判断、検証結果、未検証事項と残存リスク。独立レビュー R1、R1 の再レビュー（R2）、R2 の再レビュー（R3）、R3 の再レビュー（R4）、R4 の限定独立レビュー（R5）の指摘と修正・再検証。R5 の限定独立レビューの結果と、Windows の実機検証への引き継ぎ。Windows・Docker Compose の実機検証、CI の結果と完了承認。Phase 3 は Completed。Ubuntu ネイティブは NOT RUN で、完了条件からの除外を承認済み |

## 参照順

1. 作業を引き継ぐときは、共通規約とロードマップで作業範囲・承認状態を確認する。
2. 全体像をつかむときはアーキテクチャ、現在動く機能を試すときはルート README を読む。
3. 対象 Phase の設計・実装ガイドと対応する記録を照合し、参照されているコードと実装・検証時のコミットを確認する。
4. 検証するときは開発・検証手順と対象 Phase の合格条件を照合する。結果は対応する記録に追記する。
