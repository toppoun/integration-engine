# アーキテクチャ

## プロジェクトの境界（承認済みの基本方針）

Integration Engine（IE）は、外部サービス連携を一元管理する独立したバックエンドである。接続と認証情報を管理し、外部データの取得・保存・提供を担う。接続は IE が扱う外部サービスとの連携単位である。

Dashboard は別プロジェクトとし、UI、ユーザー管理、ユーザーと IE の接続の対応関係を担う。接続管理やデータ提供は後続 Phase で実装する。[開発ロードマップ](roadmap.md)

## 現行実装（Phase 1〜3）

IE はホスト上で単一プロセスの `ie` として実行する。Rust、Tokio、Axum、SQLx、PostgreSQL が基盤である。開発用 PostgreSQL は Docker Compose で起動し、IE はホストのループバックから接続する。

| 実装 | 責務 |
| --- | --- |
| [main.rs](../src/main.rs)・[lib.rs](../src/lib.rs) | バイナリの起動、設定・ログ・プール・HTTP の組み立て、終了監視。ライブラリのモジュール公開 |
| [API](../src/api/mod.rs) | Axum の `GET /health` と `GET /ready`、OS シグナルの受付、HTTP のグレースフルシャットダウン |
| [API 認証](../src/api/auth.rs) | Phase 3。Bearer ヘッダーの検証と認証の Middleware、業務 API 用の HTTP エラー（JSON）。本番の Router には未登録 |
| [CLI](../src/cli/mod.rs) | clap の `serve`、`doctor`、`migrate` とログ初期化 |
| [API キー管理 CLI](../src/cli/api_key.rs) | Phase 3。`ie api-key` の 6 コマンド（発行・一覧・失効・権限の付与・剥奪・一覧） |
| [Config](../src/config/mod.rs) | OS 環境変数と `.env` の読み込み、設定の検証、既定値の適用 |
| [Storage](../src/storage/mod.rs)・[DB 接続設定](../src/storage/connection.rs) | DB 接続 URL の検証、SQLx 接続オプション、`PgPool` の生成と `SELECT 1` による疎通確認 |
| [Domain](../src/domain/mod.rs) | Phase 2。接続、取得状態、Todoist の Projects・Tasks の型と不変条件。Phase 3 で API キーの公開情報・権限・認可の判定表（[api_key.rs](../src/domain/api_key.rs)）を追加 |
| [Security](../src/security/mod.rs) | Phase 3。API キーの生成・形式検証・SHA-256・定数時間比較・秘密の消去、認証済み主体の型 |
| [Migration](../src/storage/migration.rs)・[Repository](../src/storage/store/mod.rs) | Phase 2。埋め込み Migration の適用と履歴確認、接続・取得状態・キャッシュの保存と参照。Phase 3 で API キーと権限の管理・認証・認可（[api_keys.rs](../src/storage/store/api_keys.rs)）を追加 |

公開している API は認証不要のヘルスチェックに限る。Phase 2 の永続化層は実装済みで、ユーザーの完了承認を得ている。Phase 3 の認証・認可基盤は実装済みで、ユーザーの完了承認を得ている。認証の Middleware と認可の関数は、後続 Phase の業務 API が使う。外部サービス通信と、HTTP や通常の CLI からの業務データ操作は後続 Phase の範囲である。Phase 1 の接続制約とコードの読み順は [実装ガイド](phase-1.md)、永続化の契約は [Phase 2 の詳細設計](phase-2.md)、認証・認可の契約は [Phase 3 の詳細設計](phase-3.md) を参照する。

## 認証・認可（承認済みの設計方針）

認証と認可の境界はそれぞれの主体に対応する。IE の呼び出し元の認証・認可は Phase 3 で基盤を実装した。業務 API への適用と外部サービスの OAuth は後続 Phase で実装する。

| 境界 | 方針 |
| --- | --- |
| Dashboard の利用者認証 | Dashboard が利用者を認証し、利用者と IE の接続の対応を管理する。Dashboard のブラウザには IE の API キーを渡さない。 |
| IE の呼び出し元認証・接続アクセス | 業務 API は API キーを `Authorization: Bearer` で受け取る。IE は暗号学的に安全な 256 bit 乱数でキーを生成し、SHA-256 ハッシュを保存して、定数時間比較で検証する。アクセス主体は API キー、データ管理単位は接続で、権限は API キー × 接続 × 操作（`read`・`refresh`）の組で明示的に付与する。新規キーは無権限で、全接続を操作できるキーは設けない。キーの発行・失効・権限管理はローカルの管理 CLI に限る。接続 ID は接続の識別専用で、認証情報として扱わない。Phase 0 の全キー管理者方式は [Phase 3 の詳細設計](phase-3.md) で置き換えた。 |
| 外部サービスの OAuth 認可 | IE が外部サービスに対する OAuth 認可を扱う。Todoist は読み取り専用の認可を基本とする。OAuth トークンは AES-256-GCM で暗号化して保存し、暗号鍵は DB 外で管理する。 |

初期の待受はループバックに限定し、別ホスト間の通信は HTTPS 等で保護する。API キーの失効手順と接続単位の権限管理は Phase 3 で定めた。具体的な暗号鍵の保管・交換、OAuth トークンの更新と障害復旧は後続 Phase で詳細化する。[Notion の設計判断記録](https://app.notion.com/p/42b859347e84812fadafd9d80a36a475)

## 責務分離（承認済みの設計方針）

以下は設計上の責務であり、後続の機能に応じてコードへ反映する。

| 責務 | 担当範囲 |
| --- | --- |
| API | HTTP 入出力、入力検証、エラーの HTTP 応答への変換 |
| CLI | 引数の解釈、ユースケースの呼び出し、診断と終了コード |
| Application | 接続管理、Refresh、保存済みデータの参照などのユースケース |
| Domain | 業務データ型と不変条件。外部フレームワークや SQLx から独立し、サービス固有のデータ型を保つ |
| Providers | サービス固有の API 契約、ページング、取得データの変換と検証 |
| Transport | 外部 HTTP 通信、タイムアウト、有限回のリトライ、レート制限。HTTP クライアントは reqwest を使用予定 |
| Storage | PostgreSQL への保存と参照、Migration、SQLx、トランザクションの管理 |
| Security | API 認証（Phase 3 で実装）、外部サービスの認証情報の保護と取り扱い |
| Config | 実行環境の設定の読み込みと検証 |

## データ取得と参照（承認済みの設計方針）

- Refresh と保存済みデータの参照は別の操作とする。参照時は原則として Storage で完結し、外部サービスへ通信しない。
- Refresh は対象リソースの全ページを取得して検証を終えてから、データと取得成功状態をリソース単位で原子的に保存する。外部通信中に不要な DB トランザクションを保持しない。
- 取得に失敗した場合は、最後に正常取得したデータを保持する。

永続化の承認済み契約は [Phase 2 の詳細設計](phase-2.md) を参照する。

## 将来構想

本番配備は Docker Compose を想定する。運用時の資格情報管理、TLS、ネットワークの具体的な構成は未確定である。Webhook、定期 Polling、レート制限の運用拡張、双方向同期は後続の拡張候補とする。初期 MVP の範囲は [開発ロードマップ](roadmap.md) を参照する。
