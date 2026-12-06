# 開発ロードマップ

## Phase 計画

| Phase | 内容 | 状態 |
| --- | --- | --- |
| 0 | 基本設計 | [基本方針](architecture.md) を文書化 |
| 1 | バックエンド基盤 | Completed。ユーザー完了承認済み |
| 2 | データ永続化 | Completed。ユーザー完了承認済み。Git への最終反映は未完了 |
| 3 | API 認証 | 計画 |
| 4 | HTTP 通信基盤・Todoist Provider | 計画 |
| 5 | OAuth・接続管理 | 計画 |
| 6 | Refresh 処理 | 計画 |
| 7 | データ参照 API・CLI | 計画 |
| 8 | 総合検証 | 計画 |

## 初期 MVP

Todoist の Projects とアクティブな Tasks を対象とし、接続した Todoist から取得・保存したデータを API と CLI で参照できるようにする。

初期 MVP の対象外は次のとおり。

- Notion・GitHub などの追加サービス
- Webhook・定期 Polling
- 外部サービスへの書き込みと双方向同期
- 高度なフィルタリング
- マルチユーザー管理
- Dashboard の実装
- 分散処理・複数インスタンス構成

## Phase 1 の完了

Phase 1 の完了承認はユーザーの指示で確認済み。GitHub 上では PR #1 が `main` にマージ済み。結合試験や実機確認の範囲、未検証事項、残存リスクは [Phase 1 の開発記録](phase-1-record.md) を参照する。

## Phase 2 の完了と引き継ぎ

2026-12-06 にユーザーが Phase 2 を最終承認した。Ubuntu ネイティブ実機検証は環境構築未完了のため NOT RUN で、Phase 2 の完了条件からの除外は承認済み。提示した残存リスクは受容され、後続 Phase への課題の引き継ぎも承認済み。Git への最終反映は別途承認待ち。[完了承認](phase-2-record.md#レビューと完了承認) · [後続 Phase への引き継ぎ](phase-2-record.md#後続-phase-への引き継ぎ) · [Git への最終反映](phase-2-record.md#git-への最終反映)
