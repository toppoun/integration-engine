# 開発ロードマップ

## Phase 計画

| Phase | 内容 | 状態 |
| --- | --- | --- |
| 0 | 基本設計 | [基本方針](architecture.md) を文書化 |
| 1 | バックエンド基盤 | Completed。ユーザー完了承認済み |
| 2 | データ永続化 | Completed。ユーザー完了承認済み。PR #4 で `main` にマージ済み |
| 3 | API 認証・認可基盤 | Completed。2026-12-10 にユーザー完了承認済み。PR #5 で `main` にマージ済み（マージコミット `ccebd980d00fcdca6e02f917a42025be245b5faa`、2026-12-10） |
| 4 | HTTP 通信基盤・Todoist Provider | [詳細仕様](phase-4.md) は Approved（2026-12-11、P-15）。Phase 4A は Completed（2026-12-13 にユーザーが最終承認）。Phase 4B は 2026-12-15 に実装開始を承認され、実装とローカル検証を終えた。同日承認された追加判断 B4-1〜B4-4 を反映して再検証し、独立レビュー R1（READY、Low 3 件）の指摘に対応して再検証し、R2 の前に文書を最終修正した。独立再レビュー R2（READY、Low 2 件）の指摘に対応して再検証した（未コミット。差分に限った独立の最終確認・3 OS の CI・最終承認は未実施で、Completed ではない）。serde 1.0.229 の yanked への対応は、4B の完了後・4C の開始前に独立した依存関係の保守として行う。4C・4D は未着手。[記録](phase-4-record.md) · [事前調査](phase-4-research.md) |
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

2026-12-06 にユーザーが Phase 2 を最終承認した。Ubuntu ネイティブ実機検証は環境構築未完了のため NOT RUN で、Phase 2 の完了条件からの除外は承認済み。提示した残存リスクは受容され、後続 Phase への課題の引き継ぎも承認済み。Git への最終反映は PR #4 で完了し、マージコミットは `daf03af4231f8ea701caf7c1580a25b207e1c55c`（2026-12-06）。[完了承認](phase-2-record.md#レビューと完了承認) · [後続 Phase への引き継ぎ](phase-2-record.md#後続-phase-への引き継ぎ) · [Git への最終反映](phase-2-record.md#git-への最終反映)

## Phase 3 の完了と引き継ぎ

2026-12-10 にユーザーが Phase 3 を最終承認した。独立レビュー R1〜R5、主要コードの理解と総合復習を終え、macOS・Windows の実機、Docker Compose の実機、GitHub Actions（Ubuntu の実 PostgreSQL を含む全 4 ジョブ）の検証はすべて PASS。検証対象は `phase-3/auth` の `23fdef3713883222136cfe161b1ad55f4fedeb8d`。Ubuntu ネイティブ実機検証は NOT RUN で、完了条件からの除外は承認済み。L3・L4・W-1 は残存リスク・改善候補として対応の延期を承認済み。コミット・push・PR 作成・マージはユーザーが行う。Phase 3 の完了承認時点では Phase 4 は未着手だった。後続 Phase へ引き継ぐ認可の事項は下記の表と [詳細設計の 11 節](phase-3.md#11-後続-phase-への引き継ぎ) のとおり。[最終検証と完了承認](phase-3-record.md#最終検証と完了承認)

## Phase 3 の進捗

完了承認までの経緯は次のとおり。

2026-12-07 にユーザーが統合仕様と決定事項 D1〜D12 を承認し、実装開始を指示した。同日、`main` の `daf03af` から作成した `phase-3/auth` で、API キーの発行・失効、Connection と操作単位の権限、管理 CLI、Axum の認証 Middleware、HTTP エラー契約、認可の基盤を実装・検証した。同日、独立レビュー R1 の指摘 6 件（High 1、Medium 3、Low 2）を修正・再検証し、R1 の再レビューの指摘（R1-N01〜R1-N04、未解決の P3-03・P3-06）を R2 として修正・再検証した。R2 の再レビューの残存指摘（R2-N01〜R2-N04、Medium 4）を R3 として修正・再検証した。R3 の再レビューでは製品コードに追加の修正が必要な指摘はなく、試験基盤の残存指摘（R3-N01・R3-N02、Medium 2）を R4 として修正・再検証した。R4 の限定独立レビューで報告された試験基盤の指摘（R4-N01・R4-N02、Medium 2）を、2026-12-10 に R5 として修正・再検証した。同日、R5 の限定独立レビューを実施し、ユーザーが R3-N01・R3-N02・R4-N01・R4-N02 を Resolved として、macOS での独立レビューを終えた。Windows の実機検証（Job Object による強制終了後の回収を含む）への引き継ぎを準備した。Windows の実機検証、Ubuntu ネイティブ・通常の Docker Compose・CI での検証、主要コードの理解確認、最終承認、Git への反映は未実施（引き継ぎの時点。その後の結果は上記）。[詳細設計](phase-3.md) · [開発・検証記録](phase-3-record.md)

Phase 3 は業務 API を公開しない。初期 MVP の業務 API は、後続 Phase で Phase 3 の認証・認可を通して公開する。

| Phase | 認可について引き継ぐこと |
| --- | --- |
| 5 | 接続の登録・削除と権限付与の関係、接続削除時の CASCADE と実行中処理の扱い |
| 6 | `authorize_refresh` による Refresh の認可、受付済みジョブと失効・権限剥奪・接続削除の競合 |
| 7 | `authorize_read` とキャッシュ参照の同一トランザクション化、認可された接続一覧、不正な UUID パスの 400・404、リクエスト単位の期限。Phase 2 の未公開の Read Repository（`begin_snapshot` を含む）は、最初の本番利用の前に必ず返却の期限を持つ `PooledConnection` へ移す。それまでは現在の本番の経路から呼ばれない状態を保つ（R2 で延期を承認）。COMMIT の成否不明の xid による事後確認は改善候補 |
| 8 | 複数キー・接続の分離と失効の総合検証、公開運用でのレート制限・DoS 対策の検討 |

## Phase 4A の完了と引き継ぎ

最終候補 `b4d9b26085b5489c75c16ed3815995d5934b0081` の CI #48955523282 で macOS・Windows・Ubuntu・PostgreSQL の全 4 ジョブが PASS。主要製品コードの読解、`HttpClient::attempts()` の全体通読、理解度確認 6 問を終え、2026-12-13 にユーザーが Phase 4A を正式に完了承認した。[最終検証と完了承認](phase-4-record.md#4a-の最終検証と完了承認)

Phase 4D の統合負荷試験は NOT RUN。Phase 6 の本番配線は未実施。Phase 8 の実 Todoist アカウント試験は NOT RUN。
