# Phase 1 の開発記録と macOS 実機検証

## 現在の完了承認と Git の状態

**Completed**。ユーザーは Phase 1 の完了を承認済み。2026-12-04 に PR #1 が GitHub の `main` にマージされた。対象のマージコミットは `6fe792a`、macOS・Docker の検証記録を追加したコミットは `3ec8fce`、CI と macOS 手動検証の対象コミットは `0ee5dae`。 [PR #1](https://github.com/toppoun/integration-engine/pull/1) · [検証記録の追加](https://github.com/toppoun/integration-engine/commit/3ec8fcefb4b381fde2e2788c78d0abc46220a20a)

2026-12-04、ユーザーは次の2項目を今回の Phase 1 の完了判定から除外することを含めて、Phase 1 の完了を承認した。[Notion の設計判断記録「Phase 1 実装・検証状況」](https://app.notion.com/p/42b859347e84812fadafd9d80a36a475)

| 除外承認の対象 | 検証結果 |
| --- | --- |
| macOS ネイティブ PostgreSQL の全結合・プロセス回帰試験 | NOT RUN |
| 同一 LAN の別端末からの到達確認 | NOT RUN |

除外承認は今回の Phase 1 の完了判定に限る。後続 Phase で同種の試験が必要な場合は、その Phase の検証条件と承認に従う。

## 記録の経緯

2026-12-03 の初版では、独立レビューのコード面の承認条件を満たし、macOS・Linux の結合試験と Docker の公開範囲の確認が残っていた。

2026-12-04 の引き継ぎ時、Phase 1-R3 は独立レビューのコード面の承認条件を満たし、GitHub Actions の全ジョブ、主要コードの理解確認、macOS・Docker の手動実機検証が完了していた。引き継ぎブランチは `phase-1/foundation` で、この時点では最終承認とマージを待っていた。

## 実装とレビュー対応

| 段階 | 内容 |
| --- | --- |
| Phase 1 | Rust の単一プロセス `ie` に `serve` と `doctor` を追加。PostgreSQL 18.7 の開発用 Compose、設定検証、Health・Ready、終了処理、3 OS の基本 CI と Ubuntu の DB 結合ジョブを整備。 |
| R1 | DB の実効接続先をループバック IP に固定し、SQLx が参照する 13 個の `PG*` 変数と競合する URL 設定を拒否。プール上限を `1〜100` に制限し、Router と終了処理で同じプールを共有。DB 結合試験の TCP プロキシと専用ローカルソケット、10 秒の終了監視、Docker Engine 28.0.0 の最低要件を追加。 |
| R2 | 試験が起動した PostgreSQL を `Child` で保持し、PID ファイルを停止先の指定に使う経路を除去。Ready の応答経路から同期ログを外し、Windows の Ctrl+C 補助を専用コンソールと複製ハンドルに限定。ソケットパスの入力検証を追加。 |
| R3 | Windows で一時クラスタごとに非継承の Job Object を持ち、`initdb` と `postgres` を停止状態で割り当ててから再開。派生プロセスまで回収して一時領域を削除。HTTP の処理開始前に stderr へ同期出力する起動ログを除去。 |

設定の優先順位は OS 環境、カレントディレクトリの `.env`、既定値の順です。`serve` は DB プールの確立と `SELECT 1` の成功後に HTTP を bind します。接続取得は最大 5 秒、Ready の取得・クエリ全体は 2 秒です。正常終了は `0`、停止要求から 10 秒で終了できなければ `1` です。詳細は [README](../README.md) と [Phase 1 実装ガイド](phase-1.md) にあります。

## 検証結果

| 環境 | 実施結果 |
| --- | --- |
| Windows、Rust 1.100.1、PostgreSQL 18.7 | R3 の全 feature で単体 12 件、CLI 8 件、DB 結合グループ 15 件が通過。Windows シグナル補助 1 件は既定で除外され、専用コンソールの試験から呼び出された。 |
| Windows の HTTP・終了処理 | 起動前から stderr が満杯でも、TCP 接続後の Health は約 1.66 ms、Ready は約 1.80 ms で `200`。DB 応答停止時の Ready は約 2.012 秒で `503`、DB 再起動後は `200`。Ctrl+C は通常時約 42 ms で `0`、stderr 満杯時約 10.028 秒で `1`。 |
| Windows の試験クラスタ回収 | 正常停止、起動失敗、postmaster の強制終了、古い PID ファイルを使った停止・Drop を確認。割り当て拒否を注入した一時プローブでは、停止中の子が実行される前に回収された。レビューで起動したプロセス、データディレクトリ、ソケットの残留なし。 |
| 静的検証 | `cargo fmt --all --check`、既定および全 feature の Clippy、`actionlint`、`docker compose --env-file .env.example config --quiet` が通過。 |
| Ubuntu WSL | R2 で `SIGCHLD` が既定の場合の未回収子と、明示的に無視した場合の自動回収を確認。R3 実装者報告では全 feature の試験 34 件成功。独立重点レビューでは WSL の全回帰を再実行していない。 |
| GitHub Actions | 2026-12-04 に [CI run 47104316853](https://github.com/toppoun/integration-engine/actions/runs/47104316853) の全 4 ジョブ成功を確認。Ubuntu・macOS・Windows の fmt、Clippy、通常試験と、Ubuntu の PostgreSQL 結合・プロセス試験、Compose 静的検証が成功。対象コミットは `0ee5dae3fc4c0d4c8eeeea12b71f7f87ada936be`。 |

## 2026-12-04 macOS・Docker 実機検証結果

利用者が MacBook Air で実施した手動検証のターミナル出力に基づく記録です。検証開始時の作業ツリーは clean で、HEAD は CI 成功コミットと一致していました。下記の実機検証は専用 Compose プロジェクト・名前付き Volume・一時ディレクトリ・検証専用資格情報を使用し、開発用 `.env` と既存 DB から分離しました。既存の検証手順を手動で段階実行する形に調整し、Volume の永続化試験を追加しています。

| 環境 | 値 |
| --- | --- |
| ブランチ | `phase-1/foundation` |
| 検証コミット | `0ee5dae3fc4c0d4c8eeeea12b71f7f87ada936be` |
| macOS | 26.6.2 (25G83)、arm64 |
| Rust | 1.100.1、aarch64-apple-darwin |
| Docker | Desktop 4.101.0、Engine 29.10.1、context `desktop-linux`、linux/arm64 |
| Docker Compose | v5.8.1 |
| PostgreSQL イメージ | `postgres:18.7` |
| 検証ポート | DB `127.0.0.1:15432`、HTTP `127.0.0.1:18080` |

| 項目 | 実測結果 | 判定 |
| --- | --- | --- |
| macOS 開発環境 | Xcode Command Line Tools、指定 Rust toolchain を確認 | 合格 |
| CI 成功コミットとの一致 | HEAD 一致、作業ツリー clean | 合格 |
| Docker Engine | 28.0.0 以上、CLI・Compose が利用可能 | 合格 |
| PostgreSQL 起動 | コンテナ `healthy` | 合格 |
| `doctor` | `Configuration valid. PostgreSQL is reachable.`、終了コード 0 | 合格 |
| HTTP 正常応答 | `/health` 200 `{"status":"ok"}`、`/ready` 200 `{"status":"ready"}` | 合格 |
| DB 停止 | `/health` 200、`/ready` 503 `{"status":"not_ready"}`、IE の稼働継続 | 合格 |
| DB 復旧 | IE を再起動せず `/health`・`/ready` とも 200 | 合格 |
| 正常終了 | Ctrl+C と SIGTERM の双方で終了コード 0、終了後 HTTP 接続不可。SIGTERM では `shutdown complete` の出力も確認 | 合格 |
| Volume 永続化 | `persistence_probe` に保存した値 12345 が `compose down`・`up` 後も保持され、再作成後の `doctor` も 0 | 合格 |
| ポート公開範囲（Mac 内） | Compose の公開先と `lsof` の待受先が `127.0.0.1:15432`。Mac 自身からループバックへの TCP 接続成功、LAN 側 IP への接続拒否 | 合格 |
| 後片付け | 専用コンテナ・Volume・ネットワークを削除。ラベルで残留なし、両検証ポートの待受なし、一時ディレクトリ削除、Git 作業ツリー変更なし | 合格 |

今回の手動検証は 12 項目すべて合格し、この範囲で新規不具合は検出されませんでした。主要な Rust 本体、Compose、代表的なテストと CI のコード理解も完了しています（テスト補助コードの全行精読は対象外）。この結果は macOS の全結合試験や終了期限超過の実測を代替したものではありません。

## 未検証事項と残存リスク

- macOS ネイティブの PostgreSQL を使用する全結合・プロセス回帰試験は未実施です。macOS 上の通常 CI と今回の Docker を使用した起動・DB 停止復旧・正常終了試験は成功していますが、macOS 固有のプール枯渇、クエリ応答停止、stderr 詰まり、10 秒の終了期限超過、試験クラスタ回収等の全回帰は確認していません。
- Docker Engine 29.10.1 で Compose の起動・停止・再作成、Volume 永続化、Mac 内からのループバック限定待受を確認しました。同一 LAN の別端末からの到達可否は未検証です。 [Docker のポート公開仕様](https://docs.docker.com/engine/network/port-publishing/#publishing-ports)
- 引き継ぎ時点では、既存の Windows・Ubuntu の検証と macOS の実機結果を踏まえ、上記 2 項目の省略が提案された。その後の除外承認は [現在の完了承認と Git の状態](#現在の完了承認と-git-の状態) に記録している。
- Windows で試験ランナーが子プロセス生成直後かつ Job Object 割り当て前に強制終了すると、一時プロセスが停止状態のまま残る余地があります。割り当て後は Job Object が回収を担います。 [試験開始と後片付け](../tests/postgres/cluster.rs) · [Windows Job Objects](https://learn.microsoft.com/en-us/windows/win32/procthread/job-objects)
- Compose の認証情報はローカル開発向けです。実資格情報の管理方式と TLS は、運用向け配備を扱う段階の課題です。

## macOS の検証手順

### 1. 準備とテスト

macOS の一般ユーザーでリポジトリ直下から実行します。検証対象のブランチ・コミットと作業ツリーの状態を最初に確認します。Xcode Command Line Tools、`rustup`、Homebrew で入手できる PostgreSQL 18 のバイナリを使用します。PostgreSQL のサービス起動は不要です。 [Homebrew の PostgreSQL 18 パッケージ](https://formulae.brew.sh/formula/postgresql@18)

```sh
git branch --show-current
git rev-parse HEAD
git status --short
sw_vers
uname -m
xcode-select -p
rustup show
rustc --version
brew list --versions postgresql@18
```

Command Line Tools が未導入なら `xcode-select --install`、PostgreSQL 18 が未導入なら `brew install postgresql@18` を実行します。次のブロックで、短い専用ディレクトリに試験用ソケットを作成します。

```sh
(
  set -eu
  export IE_TEST_POSTGRES_BIN="$(brew --prefix postgresql@18)/bin"
  export IE_TEST_SOCKET_DIR="$(mktemp -d /tmp/ie-pg.XXXXXX)"
  trap 'rmdir "$IE_TEST_SOCKET_DIR"' EXIT
  "$IE_TEST_POSTGRES_BIN/postgres" --version
  cargo fmt --all --check
  cargo clippy --locked --all-targets --all-features -- -D warnings
  cargo test --locked
  cargo test --locked --features postgres-tests --test postgres -- --nocapture
)
```

記録するのは実際の対象ブランチ・コミット、未コミット差分の有無、OS とアーキテクチャ、Rust・PostgreSQL のバージョン、試験件数、Ready と終了の実測時間です。結合試験では次を確認します。

- 既定の CLI 試験で、DB が無応答のときは HTTP の bind に進む前に DB エラーになる。
- プール枯渇とクエリ応答停止で Ready が約 2 秒で `503` を返す。起動前から stderr が満杯でも Health と Ready が応答し、DB 停止中の Health は `200`、DB 復旧後の Ready は `200` になる。
- 専用試験プロセスの SIGINT と SIGTERM は通常時に `0`。stderr が満杯の試験では約 10 秒で `1`。子プロセスと試験用データ・ソケットの回収が完了し、専用のソケット親ディレクトリを削除できる。

### 2. ローカル Docker Engine での確認

Docker Desktop を起動して、macOS 上のローカル context とサーバー側の Engine 28.0.0 以上を確認します。下記は空いているホストポート `15432` と `18080` を使い、検証専用の Compose プロジェクト、ボリューム、資格情報で実施します。競合時は `IE_VERIFY_DB_PORT`、`IE_VERIFY_HTTP_PORT` を空きポートに変更してください。同一 LAN の別端末も使う場合は、実行前に [別端末からの LAN 到達確認](#3-別端末からの-lan-到達確認) を参照してください。 [Docker context の確認](https://docs.docker.com/reference/cli/docker/context/inspect/) · [Compose の変数展開優先順位](https://docs.docker.com/compose/how-tos/environment-variables/variable-interpolation/)

```bash
bash <<'IE_MAC_COMPOSE_CHECK'
set -eu
root="$(pwd -P)"
context="$(docker context show)"
case "$(docker context inspect --format '{{.Endpoints.docker.Host}}' "$context")" in
  unix://*) ;;
  *) echo 'ローカル Docker Desktop の context を選択してください' >&2; exit 1 ;;
esac
engine_version="$(docker --context "$context" version --format '{{.Server.Version}}')"
printf 'Docker Engine %s\n' "$engine_version"
test "${engine_version%%.*}" -ge 28
docker --context "$context" compose version

export POSTGRES_PORT="${IE_VERIFY_DB_PORT:-15432}"
http_port="${IE_VERIFY_HTTP_PORT:-18080}"
for port in "$POSTGRES_PORT" "$http_port"; do
  if lsof -nP -iTCP:"$port" -sTCP:LISTEN; then
    echo "ポート $port は使用中です" >&2
    exit 1
  fi
done
cargo build --locked --bin ie --target-dir "$root/target"
export POSTGRES_USER=ie_phase1_check POSTGRES_DB=ie_phase1_check
export POSTGRES_PASSWORD="$(uuidgen | tr -d '-')"
work="$(mktemp -d /tmp/ie-phase1-mac.XXXXXX)"
project="$(basename "$work" | tr '[:upper:].' '[:lower:]-')"
ie_pid=''

compose() {
  docker --context "$context" compose -p "$project" \
    --env-file "$root/.env.example" -f "$root/compose.yaml" "$@"
}
cleanup() {
  if [ -n "$ie_pid" ] && jobs -pr | grep -qx "$ie_pid"; then
    kill -TERM "$ie_pid"
    wait "$ie_pid" || true
  fi
  compose down --volumes
  rmdir "$work"
}
trap cleanup EXIT

db_url="postgres://$POSTGRES_USER:$POSTGRES_PASSWORD@127.0.0.1:$POSTGRES_PORT/$POSTGRES_DB?sslmode=disable"
base_url="http://127.0.0.1:$http_port"
run_ie() {
  cd "$work"
  exec env -i PATH="$PATH" IE_DATABASE_URL="$db_url" IE_SERVER_PORT="$http_port" \
    "$root/target/debug/ie" "$@"
}
expect_http() {
  local response
  response="$(curl -sS --max-time 4 --write-out '\n%{http_code}' "$base_url$1")"
  printf '%s\n%s\n' "$1" "$response"
  test "$response" = "$(printf '%s\n%s' "$3" "$2")"
}
wait_ready() {
  local attempt
  for attempt in {1..30}; do
    if curl -fs --max-time 3 "$base_url/ready" >/dev/null; then return 0; fi
    sleep 0.2
  done
  return 1
}

compose config --quiet
compose up -d --wait db
published="$(compose port db 5432)"
printf 'DB の公開先 %s\n' "$published"
test "$published" = "127.0.0.1:$POSTGRES_PORT"
(run_ie doctor)
(run_ie serve) &
ie_pid=$!
wait_ready
expect_http /health 200 '{"status":"ok"}'
expect_http /ready 200 '{"status":"ready"}'
compose stop db
expect_http /health 200 '{"status":"ok"}'
expect_http /ready 503 '{"status":"not_ready"}'
compose up -d --wait db
wait_ready
expect_http /ready 200 '{"status":"ready"}'
if [ "${IE_VERIFY_LAN:-0}" = 1 ]; then
  read -r -p '別端末の TCP 試行と結果の記録を終えたら Enter で再開してください: ' _ </dev/tty
fi
jobs -pr | grep -qx "$ie_pid"
kill -TERM "$ie_pid"
exit_code=0
wait "$ie_pid" || exit_code=$?
printf 'IE の終了コード %s\n' "$exit_code"
test "$exit_code" -eq 0
IE_MAC_COMPOSE_CHECK
```

ブロックの終了処理は検証用の Compose プロジェクトと専用ボリュームを片付けます。対象ブランチ・コミットと作業ツリーの状態に加え、Engine・Compose のバージョン、公開アドレス、HTTP 結果と IE の終了コードを記録します。

### 3. 別端末からの LAN 到達確認

同じ LAN の別端末が使える場合は、手順 2 の実行前に `export IE_VERIFY_LAN=1` を設定します。スクリプトの一時停止中に、Mac の別のターミナルで `nc -G 3 -vz 127.0.0.1 "$db_port"` を実行し、専用 DB のループバック接続が成功することを確認します。続けて指定した別端末から Mac の LAN 側アドレスと同じ DB ポートに、短いタイムアウトを指定して TCP 接続を試します。macOS の別端末では `nc -G 3 -vz "$mac_lan_ip" "$db_port"` を使えます。変数には実際の対象アドレス・ポートを指定します。

試験前提として、Mac の対象 LAN アドレスとポートを照合し、試験元が同じ L2 セグメントにあり対象ホストへの経路が有効であることを確認します。既存の許可された疎通経路やネットワーク設定を使って、端末間隔離や途中のフィルターで到達確認自体が妨げられていないことを確認します。検証のために権限やポートの公開範囲を広げないでください。

| 観測 | 判定 |
| --- | --- |
| 試験前提を確認し、指定した別端末から対象ポートに接続できなかった | PASS |
| 指定した別端末から対象ポートへの TCP 接続が成功した | FAIL |
| 別端末で試行できなかった | NOT RUN |
| 試行したが経路や待受の前提を確認できず、非到達を判定できなかった | BLOCKED |

LAN 到達確認は Docker・HTTP の結果と独立して記録します。試験元の端末と LAN 側アドレス、Mac の対象アドレス・ポート、前提の確認結果、接続試行の出力と判定を残します。Enter 入力は手順の再開に使います。Enter 入力やスクリプト全体の終了コードから LAN の非到達は判定できません。
