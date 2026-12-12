# 開発・検証手順

## 開発環境とセットアップ

IE はホストで動かし、通常開発用の PostgreSQL は Docker Compose で起動する。初回の `.env` 設定と IE の起動・診断は [ルート README](../README.md) を参照する。

[rust-toolchain.toml](../rust-toolchain.toml) で Rust 1.100.1、rustfmt、Clippy を指定している。各 OS に `rustup` とネイティブリンカーを用意する。

| OS | ホストの前提 | Docker |
| --- | --- | --- |
| Windows | Visual Studio Build Tools の「C++ によるデスクトップ開発」と Windows SDK | Docker Desktop |
| macOS | `xcode-select --install` で導入する Xcode Command Line Tools | Docker Desktop |
| Ubuntu | `build-essential` | Docker Engine と Compose プラグイン |

Docker Engine はサーバー側が **28.0.0 以上**であることを確認する。これより前のバージョンでは、localhost に公開したポートへ同じ L2 セグメント上の別ホストから到達できる場合がある。[Docker のポート公開仕様](https://docs.docker.com/engine/network/port-publishing/)

```sh
rustup show
docker info
docker version
docker compose version
```

開発用 [Compose](../compose.yaml) は PostgreSQL 18.7 を `127.0.0.1` に公開し、ホスト側の既定ポートは `5432`。データは名前付き Volume `postgres_data` に保存する。`docker compose stop db` で停止し、`docker compose up -d --wait db` で再開する。`docker compose down` でコンテナとネットワークを削除した場合も Volume は保持される。認証情報の初期化は空の Volume の初回起動時に行われる。

## ビルド・静的検証・通常試験

リポジトリ直下で実行する。Rust のビルドと既定の試験に稼働中の PostgreSQL は不要。

```sh
cargo build --locked --bin ie
cargo fmt --all --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

Migration の SQL は埋め込まれ、[build.rs](../build.rs) により `migrations/` の変更で再ビルドされる。[.gitattributes](../.gitattributes) で SQL ファイルの改行を LF に固定し、OS によらずチェックサムを一致させる。

ワークフローの静的確認には `actionlint`、Compose の設定確認には `docker compose --env-file .env.example config --quiet` を使う。通常試験は設定検証、HTTP の動作と終了処理、[CLI の試験](../tests/cli.rs) を含む。

## PostgreSQL 結合試験

一般ユーザーで、ローカルソケット対応の PostgreSQL 18 の `initdb` と `postgres` を実行できることが前提。Windows は AF_UNIX 対応環境を使う。バイナリを `PATH` に置くか、`IE_TEST_POSTGRES_BIN` にバイナリのディレクトリを指定する。

| OS | 指定例 |
| --- | --- |
| Windows PowerShell | `$env:IE_TEST_POSTGRES_BIN = 'C:\Program Files\PostgreSQL\18\bin'` |
| macOS（Homebrew の例） | `export IE_TEST_POSTGRES_BIN="$(brew --prefix postgresql@18)/bin"` |
| Ubuntu（PostgreSQL Apt の例） | `export IE_TEST_POSTGRES_BIN=/usr/lib/postgresql/18/bin` |

```sh
cargo clippy --locked --all-targets --features postgres-tests -- -D warnings
cargo test --locked --features postgres-tests --test postgres -- --nocapture
```

Phase 2 の Migration・Repository・競合試験も同じ基盤で実行する。同期レプリケーションの設定を使う試験は、試験が生成したクラスタだけに `ALTER SYSTEM` で存在しない同期スタンバイを設定する。COMMIT の応答や状態照会の障害は、試験用プロキシがメッセージ単位で置き換え・破棄・保留して注入する。競合試験は試験用の advisory lock と `pg_stat_activity`・`pg_blocking_pids` で待機を確認してから進める。Windows で Job Object への割り当てが断続的に失敗した問題は、起動ごとに新しい Job を使うよう修正した。[Phase 2 の記録](phase-2-record.md#m-03-の原因と修正)

バイナリが見つからない場合や初期化に失敗した場合、試験はエラーを報告する。OS のソケットパス長制限に達した場合は、`IE_TEST_SOCKET_DIR` に書き込み可能で短いローカルパスを指定する。他のユーザーが書き換えられず、引用符やカンマを含まない場所を使う。Windows の例はビルド後の `$env:IE_TEST_SOCKET_DIR = (Resolve-Path target).Path`。macOS・Ubuntu では `export IE_TEST_SOCKET_DIR="$(mktemp -d /tmp/ie-pg.XXXXXX)"` で専用ディレクトリを用意できる。

試験基盤は、ソケットディレクトリとデータディレクトリの基点（`IE_TEST_SOCKET_DIR`、OS の一時ディレクトリ）を、ディレクトリを作る前に OS が解決するパスに正規化する。Unix では正規のパス（`..` とシンボリックリンクを解決）、Windows では完全なパス（Win32 は `..` を名前だけで解決する）を使う。PostgreSQL は PID ファイルとソケットのロックファイルにデータディレクトリを `.`・`..` を除いた形で記録し、起動時の所有権の確認はその記録と試験基盤のパスを比べるためである。解決できない基点は、ディレクトリを作る前、PostgreSQL を起動する前に失敗する（R4 R3-N02）。macOS では `TMPDIR` の `/var/folders/…` が `/private/var/folders/…` になり、ソケットのパスが 8 文字長くなる。

PostgreSQL は Unix で、起動ごとに 56 バイトの System V 共有メモリを 1 つ作る。postmaster が正常に終了すれば自分で削除するが、SIGKILL などで強制終了すると残る。macOS の既定の上限は `kern.sysv.shmmni` = 32 個と少なく、残ったものがたまると PostgreSQL の起動が `could not create shared memory segment: No space left on device` で失敗する。

- 試験は、Unix で所有する PostgreSQL を強制終了しない。クラッシュ後の状態が必要な試験は、PostgreSQL を正常に停止させてから、試験専用のデータディレクトリの中でその状態（古い PID ファイルなど）を再構成する。共有メモリを残さない Windows では、強制終了の経路を専用の試験で確かめる（下記の Job Object）。
- 起動の確認（準備完了の待機、PID ファイルとソケットのロックファイルの照合、共有メモリの記録）に失敗した場合も、試験基盤は所有する子プロセスの postmaster を、まず期限付きの正常停止（Unix は SIGINT による fast shutdown、20 秒）で止める。PostgreSQL は正常に終了すれば共有メモリを自分で削除するため、ID を記録する前の失敗でも共有メモリは残らない。正常に止まらない場合だけ、既存の強制終了（保持している子プロセスの kill と回収、Windows は Job の終了）に進む。このとき共有メモリが残り得るので、一時ディレクトリを証跡として残し、エラーに場所を示す。返すエラーは元の起動エラーを先頭に置き、停止や回収の失敗を後に続ける。すでに自分で終了していた postmaster は回収だけを行う。信号を送る相手は、試験基盤だけが待機する未回収の子プロセスに限り、PID ファイルの PID には送らない（R4 R3-N02）。
- 試験基盤は、所有する postmaster が `postmaster.pid` の 7 行目に記録した共有メモリのキーと ID を、準備完了の時点で控える。この PID ファイルの持ち主は、子プロセスの PID、データディレクトリ、ポート、ソケットのロックファイルとの照合で確かめる。postmaster を回収した後、控えた ID のセグメントが解放されたかを読み取りだけで確かめる。判定は次のとおりで、観測できなかったことを解放とみなさない（R3 R2-N01、R4 R3-N01）。

  | 観測 | 判定 |
  | --- | --- |
  | 控えた ID のセグメントがない | 解放済み |
  | 控えた ID のセグメントが控えた key で残る | 残存。試験を失敗させ、キーと ID を報告する |
  | 控えた ID のセグメントが key IPC_PRIVATE（0）で残る | 未解放（削除済みだが、他のプロセスの接続が残る）。試験を失敗させる |
  | 控えた ID のセグメントが別の key で残る | 判定不能。試験を失敗させる |
  | 観測の失敗 | 判定不能。試験を失敗させる |

  観測の方法は OS ごとに異なる。

  | OS | 方法 | 「ない」とする答え | 観測の失敗 |
  | --- | --- | --- | --- |
  | macOS | `/usr/bin/ipcs -m` の一覧全体を確かめてから、控えた ID の行を探す。環境変数を空にして `LC_ALL=C` を指定し、10 秒の期限で実行する。標準出力と標準エラーは `poll(2)` で並行して読み、期限は読み取りと終了待ちの両方にかかる | 見出し 3 行、すべての行の形式（種別 `m`、10 進の ID、`0x` と小文字の 16 進 8 桁の key、MODE、OWNER、GROUP）、全 ID の一意性、終端の空行を確かめた一覧に、控えた ID の行がない | 起動の失敗、0 以外の終了コード、終了コード 0 でも標準エラーへの出力、期限切れ（子プロセスがまだ動いていれば kill して回収）、UTF-8 でない出力、見出し・行・MODE の形式の違い、ID の重複（照会の対象に限らない）、終端の空行の欠落 |
  | Linux | 控えた ID に `shmctl(IPC_STAT)`（記述をコピーするだけ） | EINVAL、EIDRM | EACCES を含むその他のエラー |

  macOS の `ipcs -m` は、見出し 3 行の後に、セグメントごとに `m %6d 0x%08x %s %8s %8s` の行を出し、すべて列挙し終えると空行を出す。MODE は `--` に続けて、所有者・グループ・その他の順に `r` か `-`、`w` か `-`、`-` の 11 文字である。空の一覧は見出し 3 行と空行になり、途中で切れた一覧は空行で終わらないので、終端の空行で区別する。列挙の失敗では、標準エラーに診断を出して終了コード 1 で終わる（macOS 26.6.2 の `/usr/bin/ipcs` の文字列・逆アセンブルと実際の出力で確認。R5 R4-N01）。R5 の限定独立レビューで、Apple の公開ソース（`ipcs` は file_cmds に含まれる。`file_cmds-479/ipcs/ipcs.c`）とも一致することを確かめた。`-m` の経路には、標準エラーに出力して終了コード 0 で終わる箇所はない。期限切れでは、子プロセスが起動したプロセスがパイプを持ち続けていても読み取りを打ち切ってパイプを閉じる。そのプロセスは試験プロセスの子ではないため、信号を送らない（R5 R4-N02）。期限は厳密な上限ではない。終了待ちは 20 ms ごとに子の終了を確かめるため、期限を最大で約 20 ms 超え得る。期限切れで kill した後の回収の待機には期限がない（R5 の限定独立レビューの L3。残存リスクとして記録し、対応を延期。[Phase 3 の記録](phase-3-record.md#r5-の限定独立レビューと-macos-の検証の確定)）。

  macOS の `IPC_STAT` は、接続が残ったまま削除されたセグメントにも、解放済みと同じ EINVAL を返す。そのため macOS では解放の判定に使わない。`ipcs` の一覧には、このセグメントも key `0x00000000` で現れ、最後の接続が外れると消える（macOS 26.6.2 で実測）。Linux の `IPC_STAT` は、このセグメントにも成功し、key IPC_PRIVATE と SHM_DEST を返す。EINVAL は最後の接続が外れた後に限られる（Linux の専用 IPC 名前空間で実測）。セグメントはメモリを解放するまで ID を変えないため、ID のセグメントがないことは、控えたセグメントが解放されたことを意味する。key は同じデータディレクトリの再起動で再利用され、ID は作り直すたびに変わる。自動では削除しない。
- サイズ・作成時刻・作成プロセス・接続数だけから共有メモリの持ち主を断定しない。持ち主を証明できない共有メモリは削除しない。システム全体の共有メモリの削除や、OS の上限の変更で問題を回避しない。

R1 では、残った共有メモリをサイズなどの条件から試験のものと推定して削除する手順を記載していた。R2 の再レビューで、この手順では持ち主を十分に証明できないと指摘され、撤回した。[Phase 3 の記録](phase-3-record.md#r2-r1-n01-共有メモリの残留)

### テスト用 DB とプロセスの分離

- [結合試験](../tests/postgres.rs) はループバック TCP ポートを保持するプロキシと、一時ディレクトリ内のプライベートなローカルソケットを持つ PostgreSQL クラスタを作る。クラスタの TCP 待受は無効。試験子プロセスは親の DB 接続設定を継承せず、開発用 `.env` や Compose の DB 接続先も使わない。
- DB 停止前にプロキシの転送を止める。起動時は PID ファイルとソケットのロックファイルを保持中の子プロセスと照合してから転送する。停止先の特定や後片付けは、保持している子プロセスの所有権に基づく。
- Windows では `initdb` と `postgres` を停止状態で生成して専用 Job Object に割り当て、派生プロセスの終了まで確認する。回収を確認できない場合は試験を失敗させ、対象の一時領域を保持する。postmaster を強制終了した後の残りのプロセスの回収と、古い PID ファイルが別のクラスタを止めないことは、Windows 専用の試験（`cluster::a_killed_postmaster_has_its_remaining_processes_reclaimed_by_its_job`）で確かめる。
- 停止試験は専用の子プロセスを対象とする。Windows は専用コンソールへの Ctrl+C、macOS・Ubuntu は SIGINT と SIGTERM を使い、`--nocapture` で実測時間を確認できる。Windows の実行元の条件は [Windows の停止試験の実行環境](#windows-の停止試験の実行環境) を参照する。

所有権の確認方法と OS ごとの実装は [Phase 1 の実装ガイド](phase-1.md#結合試験のプロセス所有権) を参照する。

### Windows の停止試験の実行環境

Windows の停止試験（`shutdown::`）は、専用コンソールで起動した IE に Ctrl+C を送り、通常時は終了コード `0`、stderr が満杯の場合は 10 秒の期限で `1` になることを確認する。試験は、IE に Ctrl+C の通知が届く環境から実行する。Ctrl+C を無視する属性は親プロセスから子プロセスに継承される。この属性を持つ環境から試験を起動すると、IE は停止要求を受け取らず、正常停止処理も 10 秒の期限も始まらない。試験は「ie did not shut down at its deadline」で失敗する。IE の運用上の条件は [README](../README.md#ie-の起動と診断) と同じである。

| 実行元 | 扱い | Phase 2 の現在の状態 |
| --- | --- | --- |
| エージェント（Claude Code）の PowerShell ツール | エージェントによる検証。ユーザーの通常の PowerShell での検証とは区別して記録する | PASS |
| ユーザーの通常の PowerShell | Windows 実機の標準の検証。[通常の PowerShell での確認手順](phase-2-record.md#通常の-powershell-での確認手順) で実行する | PASS（2026-12-06） |
| Git Bash（Claude Code の Bash ツールを含む） | Ctrl+C を無視する属性を継承する場合がある。継承していれば停止試験は失敗する。失敗は FAIL として記録し、合格条件を変えず、検証の対象から除外しない | FAIL（Claude Code の Bash ツール） |
| Ctrl+C を無視する属性を意図的に設定・解除した試験 | 原因を切り分ける診断。検証の回数に含めない | 設定すると FAIL、解除すると PASS |

結果の詳細は [Phase 2 の記録](phase-2-record.md#windows-の-ctrlc-に関する既知の制約) を参照する。Phase 3 では、ユーザーの通常の PowerShell で停止試験 3 件と全 feature の試験 229 件が PASS した（[Phase 3 の記録](phase-3-record.md#windows-の実機検証)）。

## GitHub Actions

[CI](../.github/workflows/ci.yml) は `push` と `pull_request` がトリガーで、次を実行する。

| ジョブ | 環境と検証 |
| --- | --- |
| Rust checks | `ubuntu-24.04`、`macos-latest`、`windows-latest` で rustfmt、既定の Clippy、通常試験 |
| PostgreSQL integration and process tests | `ubuntu-24.04` で PostgreSQL 18 を導入。Compose の静的検証、`postgres-tests` feature 付きの Clippy、結合・プロセス試験 |

対象コミットと実行 URL を記録する。macOS・Windows の通常 CI と、各 OS での実 PostgreSQL を使う結合試験は個別に確認する。Phase 3 の CI の結果は [Phase 3 の記録](phase-3-record.md#github-actions-の検証) を参照する。

## コードガイドの作成と更新

[コード読解ガイド](code-guide/README.md) は、実装の入口から処理を追うための文書として整備する。新しい実装の読み方を追加するときは、対象の責務、最初に読む型・関数と読み順、構造図、呼び出し図、正常系と重要な異常系のシーケンス図、ソースと設計書へのリンクを記載する。

1. 構造、所有関係、呼び出し関係、処理順序、ロック範囲、エラー契約のいずれかを変更する場合は、同じ変更で対応するコードガイドを更新する。新規のガイドは入口に追加し、照合したソースのコミット SHA を記録する。未コミット差分を参照した場合はその範囲も明記する。
2. 独立レビューに渡す前に、図を実装と照合する。特に、共有状態の生存期間、ロックや Permit の取得・解放、早期 return やキャンセル時の後片付けを確認する。試験専用の配線や後続 Phase の設計には、その範囲が分かる説明を添える。
3. Mermaid の各コードブロックをパーサーで検証し、Markdown の相対リンク先と見出しアンカーを確認する。作成・更新した文書と、移動や見出し変更の影響を受ける参照元を対象にする。対象と方法、ツールのバージョン、検証結果を記録する。

## 独立レビューと実機検証

再検証の前に `git branch --show-current`、`git rev-parse HEAD`、`git status --short` で、実際に検証するブランチ・完全なコミット ID・作業ツリーの差分を確認する。過去の検証に使ったブランチ名はその実測の記録に残す。

1. 承認済み設計、対象コミットまたは作業ツリー、合格条件、実行済みの試験をレビュー担当に渡す。
2. 実装者から独立したレビューで、仕様との一致、公開境界、データ分離と原子性、エラー処理と復旧、試験の実効性を変更内容に応じて確認する。
3. 指摘は [共通規約](../AGENTS.md#テストレビュー) の重要度に従って扱い、対応内容と根拠を記録する。修正した箇所を再検証する。
4. OS 固有処理と運用境界は対象の実環境で検証する。Compose の実機確認ではローカル Docker context、専用プロジェクト・Volume・資格情報・ポートを使い、検証用に生成・所有したリソースだけを片付ける。準備や確認手順の実例は [Phase 1 の macOS 検証手順](phase-1-record.md#macos-の検証手順) を参照する。Phase 2 の環境別の結果と手順は [Phase 2 の記録](phase-2-record.md#残存する環境別検証の手順) にある。Phase 3 の Docker Compose の実機検証の結果は [Phase 3 の記録](phase-3-record.md#docker-compose-の実機検証) にある。
5. 別の OS の作業ツリーとファイルの指紋で同一性を確かめる場合は、改行を変換しない複製（`core.autocrlf=false`）を使う。改行を変換するチェックアウトでは CRLF になり、コードが同じでも指紋が一致しない（Phase 3 の E-1）。手順は [Phase 3 の Windows の実機検証への引き継ぎ](phase-3-record.md#windows-での手順) を参照する。
6. レビュー後に Rustdoc などのコメントを訂正すると、ソースを含む指紋が変わる。旧指紋をレビュー時の記録に残し、差分が対象のコメントに限られることを比較してから、訂正後の指紋と照合結果を追記する。

| 判定 | 記録する状態 |
| --- | --- |
| PASS | 実施し、該当する合格条件を満たした |
| FAIL | 実施し、該当する合格条件を満たさなかった |
| NOT RUN | 未実施 |
| BLOCKED | 前提不足などで実施または判定できなかった。理由を記録する |
| N/A | 対象外。対象外とする根拠を記録する |

実行日、実際の対象ブランチ・コミットと未コミット差分の有無、OS・ツールのバージョン、手順またはコマンド、判定、証跡を記録する。モック、CI、実機は環境ごとの結果を残す。

試験件数は、各テストバイナリの親の実行の `test result` 行（`0 filtered out`）だけを数える。試験が試験バイナリを子プロセスとして起動する場合（`reexec_alone`、`PG*` の環境変数の分離の試験など）、子の `test result` 行（`1 passed; N filtered out`）も出力に現れるが、件数には含めず、子プロセスでの実行の回数として別に記録する。共有メモリの観測プロセス（`cluster::an_attached_segment_is_not_taken_for_released`、`cluster::a_stuck_observer_is_killed_and_its_segment_detached` が起動する）も試験バイナリの子プロセスだが、その出力は親の試験がパイプで読むため、`cargo test` の出力には現れない。

## Phase の完了と引き継ぎ

- 実装・テスト、独立レビュー、指摘対応・再検証が終わったら、承認済みの合格条件と各検証結果を照合する。必要な検証の除外や残存リスクの受容にはユーザーの承認を得る。
- ユーザーが主要な型・関数と処理経路を理解したことを確認し、ユーザーの最終承認後に Phase を Completed とする。設計承認、ユーザーの実装開始指示、実装・検証の完了、Phase の最終承認、Git 上の反映は個別に記録する。
- 引き継ぎ時は [文書一覧](README.md) から対象 Phase の設計と記録を確認する。ブランチ・コミット・差分、承認の範囲、設計判断、主要コードへの参照、検証結果と証跡、未検証事項と残存リスクを記録に残す。
