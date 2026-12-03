# Phase 1 の開発記録と macOS 実機検証

2026-12-03 時点で、Phase 1-R3 は独立レビューのコード面の承認条件を満たしています。引き継ぎブランチは `phase-1/foundation` です。完了承認には macOS・Linux の結合試験と、Docker Engine での公開範囲の確認が残っています。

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
| Ubuntu WSL | R2 で `SIGCHLD` が既定の場合の未回収子と、明示的に無視した場合の自動回収を確認。Linux 版 IE と PostgreSQL の結合試験は未実施。 |

## 未検証事項と残存リスク

- macOS と Linux で、Rust の全回帰試験、PostgreSQL 18 の停止・復旧、SIGINT・SIGTERM と終了期限の実機結果が必要です。CI 設定には Ubuntu・macOS・Windows の基本試験と Ubuntu の DB 結合試験があり、この作業ツリーに対する GitHub Actions の実行結果は未確認です。
- Compose は静的検証済みです。Docker Engine 28.0.0 以上でのコンテナ起動、実際のポート公開、外部端末からの到達可否は未検証です。 [Docker のポート公開仕様](https://docs.docker.com/engine/network/port-publishing/#publishing-ports)
- Windows で試験ランナーが子プロセス生成直後かつ Job Object 割り当て前に強制終了すると、一時プロセスが停止状態のまま残る余地があります。割り当て後は Job Object が回収を担います。 [試験開始と後片付け](../tests/postgres/cluster.rs) · [Windows Job Objects](https://learn.microsoft.com/en-us/windows/win32/procthread/job-objects)
- Compose の認証情報はローカル開発向けです。実資格情報の管理方式と TLS は、運用向け配備を扱う段階の課題です。

## macOS の検証手順

### 1. 準備とテスト

`phase-1/foundation` の共有後、macOS の一般ユーザーでリポジトリ直下から実行します。Xcode Command Line Tools、`rustup`、Homebrew で入手できる PostgreSQL 18 のバイナリを使用します。PostgreSQL のサービス起動は不要です。 [Homebrew の PostgreSQL 18 パッケージ](https://formulae.brew.sh/formula/postgresql@18)

```sh
git branch --show-current
git rev-parse --short HEAD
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

記録するのは OS とアーキテクチャ、コミット、Rust・PostgreSQL のバージョン、試験件数、Ready と終了の実測時間です。結合試験では次を確認します。

- 既定の CLI 試験で、DB が無応答のときは HTTP の bind に進む前に DB エラーになる。
- プール枯渇とクエリ応答停止で Ready が約 2 秒で `503` を返す。起動前から stderr が満杯でも Health と Ready が応答し、DB 停止中の Health は `200`、DB 復旧後の Ready は `200` になる。
- 専用試験プロセスの SIGINT と SIGTERM は通常時に `0`。stderr が満杯の試験では約 10 秒で `1`。子プロセスと試験用データ・ソケットの回収が完了し、専用のソケット親ディレクトリを削除できる。

### 2. ローカル Docker Engine での確認

Docker Desktop を起動して、macOS 上のローカル context とサーバー側の Engine 28.0.0 以上を確認します。下記は空いているホストポート `15432` と `18080` を使い、検証専用の Compose プロジェクト、ボリューム、資格情報で実施します。競合時は `IE_VERIFY_DB_PORT`、`IE_VERIFY_HTTP_PORT` を空きポートに変更してください。 [Docker context の確認](https://docs.docker.com/reference/cli/docker/context/inspect/) · [Compose の変数展開優先順位](https://docs.docker.com/compose/how-tos/environment-variables/variable-interpolation/)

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
  read -r -p 'LAN からの確認が終わったら Enter を押してください: ' _ </dev/tty
fi
jobs -pr | grep -qx "$ie_pid"
kill -TERM "$ie_pid"
exit_code=0
wait "$ie_pid" || exit_code=$?
printf 'IE の終了コード %s\n' "$exit_code"
test "$exit_code" -eq 0
IE_MAC_COMPOSE_CHECK
```

同じ LAN の別端末が使える場合は、実行前に `export IE_VERIFY_LAN=1` を設定します。一時停止中に、別端末から Mac の LAN 側 IP の検証用 DB ポートへ TCP 接続できないことを確かめます。別端末が使えなければ外部からの到達可否は未検証と記録します。ブロックの終了処理は検証用の Compose プロジェクトと専用ボリュームを片付けます。記録するのは Engine・Compose のバージョン、公開アドレス、HTTP 結果と終了コードです。
