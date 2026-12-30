<p align="center">
  <a href="https://github.com/OpenClawLinda/kumijay"><picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/kumijay/kumijay-dark.svg">
    <img src="docs/assets/kumijay/kumijay-light.svg" width="380" alt="KUMIJAY">
  </picture></a>
</p>

<h1 align="center">Ableton Live のための AI アシスタント</h1>

<p align="center">Live の中のパネルで、普段の言葉で頼みます。KUMIJAY があなたの Set を変更します。<br><a href="https://github.com/user1303836/kumi">user1303836 さんの Kumi</a> をもとにした、独立した版です。</p>

<p align="center">
  <a href="#インストール"><img src="docs/assets/kumijay/buttons/ja/install.svg" height="36" alt="インストール"></a>
  <a href="#動くところを見る"><img src="docs/assets/kumijay/buttons/ja/see.svg" height="36" alt="動くところを見る"></a>
  <a href="#コマンドとキー"><img src="docs/assets/kumijay/buttons/ja/commands.svg" height="36" alt="コマンド"></a>
  <a href="#困ったとき"><img src="docs/assets/kumijay/buttons/ja/fix.svg" height="36" alt="困ったとき"></a>
  <a href="#本家との違い"><img src="docs/assets/kumijay/buttons/ja/different.svg" height="36" alt="本家との違い"></a>
</p>

<p align="center"><a href="README.md">English</a> · <a href="README.zh-CN.md">简体中文</a> · 日本語</p>

<p align="center">
  <a href="docs/assets/kumijay/panel-hero.gif"><picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="docs/assets/kumijay/panel-hero.png">
    <img src="docs/assets/kumijay/panel-hero.gif" width="360" alt="Kumi のパネルが Kumi を待ち、自動でつながり、「What makes a house kick punchy?」という質問を受けて答えを書く様子。">
  </picture></a>
  <br><sub>本物のパネルです。待っていて、Kumi が起動し、質問します。ここの動画の答えは代役の AI が書いています。紫の点はクリックした場所です。</sub>
</p>

KUMIJAY は、音楽を作る人のための、Ableton Live の AI アシスタントです。プロジェクトを読み、その中のほぼすべてを変更し、結果を聴き、あなたの音、好み、癖を学びます。コードの知識はいりません。変更は一つずつ計画して実行し、履歴に残します。ほとんどは取り消せます。Kumi は REAPER と Renoise でも使えます。パネルは Live 用です。

**Kumi を作った [user1303836 さん](https://github.com/user1303836/kumi)に感謝します。** Set を読むことも、聴くことも、取り消すことも、ここにあるもののほとんどは user1303836 さんの仕事です。KUMIJAY は、Live の中のパネルと、そのまわりの機能をいくつか加えたものです。本家とは別に作っているので、KUMIJAY の問題は本家ではなく[こちら](#問題を報告する)に知らせてください。

> [!IMPORTANT]
> まだ初期の版で、おもに 1 台の M3 の Mac と Live 12 で試したものです。大切な Set は、コピーで作業してください。Ableton、Anthropic、OpenAI とは関係ありません。ダウンロードできるアプリはまだありません。[下の手順](#インストール)で、自分の Mac でビルドします。

## 動くところを見る

行をクリックすると動画が開きます。Live で開くウィンドウと同じ大きさの本物のパネルを、Live の外のブラウザーで録画したものです。AI は代役で、モデル名は一覧の例にすぎません。実際には、あなたがサインインしたサービスのモデルが並びます。

<details open>
<summary><b>質問して、読みやすい答えをもらう</b></summary>

<a href="docs/assets/kumijay/panel-ask.gif"><picture>
  <source media="(prefers-reduced-motion: reduce)" srcset="docs/assets/kumijay/panel-ask.png">
  <img src="docs/assets/kumijay/panel-ask.gif" width="360" alt="「Sidechain settings for my bass at 124 BPM?」と入力して送信すると、答えが少しずつ書かれ、感じ、リリース、ダッキングの小さな表が付く様子。">
</picture></a>

表、リスト、太字は、答えを書いている途中からきちんと表示されます。

</details>

<details>
<summary><b>右上でモデルを変える</b></summary>

<a href="docs/assets/kumijay/panel-model.gif"><picture>
  <source media="(prefers-reduced-motion: reduce)" srcset="docs/assets/kumijay/panel-model.png">
  <img src="docs/assets/kumijay/panel-model.gif" width="360" alt="右上のモデルのボタンで 3 つのモデルの一覧が開き、「Show 3 older models」でさらに 3 つ増える。Claude Sonnet 5.5 を選ぶと一覧が閉じ、会話が続くと表示される様子。">
</picture></a>

次のメッセージから新しいモデルで会話が続き、次回の Kumi もそのモデルで始まります。

</details>

<details>
<summary><b>Kumi が止まっても、パネルは自動で戻る</b></summary>

<a href="docs/assets/kumijay/panel-restart.gif"><picture>
  <source media="(prefers-reduced-motion: reduce)" srcset="docs/assets/kumijay/panel-restart.png">
  <img src="docs/assets/kumijay/panel-restart.gif" width="360" alt="Kumi が止まると、パネルは接続が切れたと伝え、次に「Waiting for Kumi」と起動コマンドを表示する。Kumi がまた起動するとパネルがつながる様子。">
</picture></a>

待機ページには、あなたの Kumi を起動するコマンドがそのまま表示されます。再起動のあと、パネルは空のページから始まります。

</details>

<details>
<summary><b>Live の中で Attach を押す</b></summary>

<a href="docs/assets/kumijay/panel-attach.gif"><picture>
  <source media="(prefers-reduced-motion: reduce)" srcset="docs/assets/kumijay/panel-attach.png">
  <img src="docs/assets/kumijay/panel-attach.gif" width="360" alt="Attach を押すと、ファイルを選ぶウィンドウが Live をクラッシュさせることがあるため、Live の中ではオフになっているというメッセージが出る様子。">
</picture></a>

ファイルを選ぶウィンドウは Live を落とすことがあります。そのため Live の中では、このボタンは代わりの方法を伝えるだけです。

</details>

## インストール

**必要なもの：** Ableton Live 12 と Max for Live が入った Mac、Apple のコマンドラインツール（`xcode-select --install`）、[Rust](https://rustup.rs)、[Python 3.11 以降](https://www.python.org/downloads)（Apple 付属のものは古いです）、約 8 GB の空き容量、AI サービスのアカウント。アカウントは、ChatGPT のプランか、API キー（Claude なら Anthropic、ほかに OpenAI や[その他](docs/ja/KUMI_GUIDE.md#サインインとモデルの選択)）です。

### 1. ビルドする

ターミナルを開いて、これを貼り付けます。

```sh
git clone https://github.com/OpenClawLinda/kumijay.git ~/KUMIJAY && sh ~/KUMIJAY/scripts/kumijay-mac.sh
```

Kumi をビルドし、2 つのデバイスを Live のユーザーライブラリに入れ、`kumijay` コマンドを用意します。最初のビルドには時間がかかります。M3 の Mac で約 6 分、メモリの少ない M1 MacBook Air で 36〜53 分でした。

### 2. この Mac で初めてのとき：Kumi を Live につなぐ

この部分はスクリプトではできません。Kumi のブリッジがまだ Live にないときは、スクリプトがそう伝えます。つながないと、パネルは答えますが、Kumi は Set を見ることも変えることもできません。新しいターミナルのウィンドウを開いて、これを貼り付けます。

```sh
KUMI_NO_UPDATE_CHECK=1 ~/KUMIJAY/target/release/kumi
```

Kumi 自身の画面が開き、順に案内します。

1. AI サービスにサインインします。ChatGPT はブラウザーで、API キーは貼り付けて行います。
2. Kumi のブリッジを Live に入れます。Kumi はブリッジを通して Set を見て、変更します。Live を再起動する前には確認があります。
3. あなたが Live の **Settings → Link, Tempo & MIDI** で **AbletonMcpBridge** をコントロールサーフェスに選ぶのを待ちます。

Kumi が Live につながったら、`/quit` と入力します。

### 3. Live で開く

新しいターミナルのウィンドウを開いて、Kumi を起動します。

```sh
kumijay
```

Live のブラウザーで **User Library › Kumi › Audio Effects** を開き、**Kumi Panel** をトラックにドラッグして、**Open Kumi** をクリックします。

### 毎日の使い方

1. ターミナルで `kumijay` と入力し、そのウィンドウを開いたままにします。
2. Live と Set を開きます。Kumi の前でも後でもかまいません。
3. Kumi Panel デバイスの **Open Kumi** をクリックして、頼みます。

ターミナルのウィンドウで Ctrl+C を押すと Kumi が止まります。

**更新するには、** Kumi を止めて、これを貼り付けます。デバイスをもう一度ドラッグする必要があるかは、最後に表示されます。

```sh
git -C ~/KUMIJAY pull --ff-only && sh ~/KUMIJAY/scripts/kumijay-mac.sh
```

Kumi 自身の更新の確認ではなく、このコマンドを使ってください。Kumi の確認は、KUMIJAY の更新を見落とすことがあります。

## しくみ

```mermaid
flowchart TB
  subgraph here["あなたのコンピューター"]
    device["Live のトラックにある Kumi Panel"] -->|Open Kumi| panel["パネル（ここに入力）"]
    panel <--> kumi["Kumi（ターミナルで動く）"]
    kumi <-->|読む・変更する| set["あなたの Live Set"]
  end
  kumi <-->|メッセージと答え| ai["あなたの AI サービス"]
  style here fill:transparent,stroke:#8f7bff
```

- **Kumi はターミナルで動きます。** Live の中ではありません。止めるとパネルは待ち、起動するとつながります。
- **パネルが話す相手は、このコンピューターの Kumi だけです**（`127.0.0.1`）。鍵は Kumi が起動するたびに新しくなります。
- **AI サービス**には、あなたのメッセージと、答えるために Kumi が読んだものが届きます。自分のコンピューター上のモデルなら、外には出ません。[コンピューターの外に出るもの](docs/ja/KUMI_GUIDE.md#プライバシーコンピューターの外に出るもの)

## Kumi に頼めること

<details>
<summary><b>ミックスとマスタリング</b></summary>

- **ミックスを直す。** 「ベースはこもっている？」と聞くと、Kumi が聴いて、ぶつかっているものを見つけて直し、変更のたびに聴き直します。
- **リファレンスに合わせる。** 好きな曲を渡すと、Kumi がいくつかのバージョンを試し、それぞれをその曲と比べて採点し、いちばん良いものを磨き上げます。
- **プラグインのプリセット作成とマスタリング。** FabFilter の現行製品と旧製品を含む組み込みの VST3 形式を使い、DAW 標準デバイスの前に適切なインストール済みプラグインを確認します。作業を続けながら、Kumi にバックグラウンドでプリセットを作ってもらえます。[対応形式と制限](plugin-formats/README.md)。

</details>

<details>
<summary><b>音とデバイスを作る</b></summary>

- **チュートリアルから音を作る。** YouTube のリンクを貼ると、Kumi がビデオを見て、その内容を新しいトラックに組み立てます。
- **音を生成し、オーディオを MIDI にする。** `/audio` で [Mirelo](docs/ja/KUMI_GUIDE.md#mirelo-と自分で動かすオーディオモデル) の利用に同意すると、テキスト・ビデオからの効果音、延長、区間置換、採譜が使えます。タスクごとに許可を設定し、**Off** は明示的な Mirelo の指定も拒否します。自分のサーバーも使え、MuScriptor は MIDI に対応します。
- **デバイスを作る。** Max for Live のエフェクトやインストゥルメントを言葉で説明すると、Kumi が作ってトラックに載せます。

</details>

<details>
<summary><b>自分の音を見つける</b></summary>

- **自分の音を探す。** 「これみたいな埃っぽいスネア」「いつものボーカルチェーン」：Kumi はあなたのサンプル、プリセット、プロジェクトを知っています。
- **音を地図にする。** `/map` はあなたのサンプルと曲を、似たものどうしが近くに来るように並べます。点を指せばその音を聴けます。気に入った音をパレットに集めておくと、「パレットからもっと暗いキックを」と頼んだときに Kumi がそこから選び、パレットをまるごとキットとして読み込むこともできます。

</details>

<details>
<summary><b>プロジェクトの世話をする</b></summary>

- **雑用を片づける。** 名前の変更、色付け、ルーティング、サイドチェイン、グループ化、フリーズ、バウンス、書き出し。
- **制作上の判断を記録する。** たとえば `/memory project テンポ | テンポの変化は耳で決める`。直近のモデル呼び出しで選ばれた記録は `/memory why` で確認できます。
- **プロジェクトを調べる。** `/study ルーティングとオートメーションをたどって` と頼むと、Kumi がプロジェクトごとにレポートを保存します。調査結果を保存しない場合は `/readonly` を使います。

</details>

`/` で始まるコマンドは、パネルではなく Kumi 自身の画面で使います（両方で使えるのは `/model` だけです）。3 つの DAW のどれでも同じように、それぞれの DAW の言葉で動きます：[DAW ごとにできること](docs/ja/DAWS.md)。

## 本家との違い

KUMIJAY は、本家の Kumi に次のものを加えています。

| 新しいもの | できること |
| --- | --- |
| **Live の中のパネル** | Live の専用ウィンドウ、またはデバイスの上で Kumi と話せます |
| **`kumi --panel` と `/panel`** | Kumi 自身の画面なしで、または画面からパネルを使えるようにします |
| **パネルでモデルを選ぶ** | 右上に表示され、そこで変えられます |
| **自動で戻る** | パネルは Kumi を待ち、またつながります。ブラウザーのエラーページは出ません |
| **一度に 1 つ** | 2 つ目のパネルや 2 つ目の Kumi は、何がすでに開いているかを伝えます |
| **読みやすい答え** | 記号のままではなく、表、リスト、太字で表示します |
| **Live でより安全** | ファイルを選ぶウィンドウは Live をクラッシュさせることがあるため、Live の中では Attach をオフにし、理由を伝えます |

ほかの変更は、小さな修正、テスト、ドキュメントです。古いビルドと新しいビルドのバージョン番号が同じことがあるので、コミットで見分けてください：`git -C ~/KUMIJAY log -1 --oneline`。

## コマンドとキー

ターミナルで使います。表の `kumi` は `~/KUMIJAY/target/release/kumi` のことです。

| 入力 | すること |
| --- | --- |
| `kumijay` | パネル用に Kumi を起動します。Ctrl+C で止まります |
| `kumi` | すべての機能がある Kumi 自身の画面を開きます |
| `kumi login` | ChatGPT のプラン、または API キーでサインインします |
| `kumi bridge` | Live を閉じた状態で、Kumi のブリッジを Live に入れます |
| `kumi panel device --install` | 2 つのデバイスを Live のユーザーライブラリに入れ直します |
| `kumi doctor` | すべてを調べ、直し方を伝えます |
| `kumi report` | 問題についてのファイルを書き出します。キーとトークンは取り除かれます |

> [!TIP]
> Kumi のメッセージには、`~/KUMIJAY/target/release/kumi` の代わりに `cargo run -p kumi --` と出ることがあります。同じ Kumi です。

<details>
<summary><b>パネルのキー</b></summary>

| キー | 動作 |
| --- | --- |
| Enter | メッセージを送信 |
| Shift+Enter | 改行 |
| **Stop** | 答えを止める |
| ↑ ↓ Home End、Enter、Esc | モデルの一覧で移動、決定、閉じる |

</details>

<details>
<summary><b>Kumi 自身の画面のキー</b></summary>

| キー | 動作 |
| --- | --- |
| / | コマンドを探す |
| @ | トラックやデバイスを選ぶ |
| Tab | Kumi の作業中に、次のメッセージを添付ファイルごと予約 |
| Esc | 作業を止める |
| Ctrl+O | 時間のかかる作業の詳細 |
| Ctrl+R、続けて ↑↓ | 送信履歴を検索 |
| F1、続けて Ctrl+F | ヘルプを開いて検索 |
| F2 | 設定を開いて検索 |
| F3 | 添付ファイルを確認 |

どれも覚える必要はありません。例文をクリックすると、編集してから送信できます。テキストはドラッグするだけでコピーでき、ダブルクリックで単語をコピーできます。待機中のメッセージはクリックで編集できます。`/model` などの一覧では、文字を入力して絞り込み、行をクリックして Enter で決定します。その間も下書きはそのまま残ります。`/panel` は開いている Kumi をパネルで使えるようにし、`/panel stop` で終了します。[すべてのコマンド、キー、画面](docs/ja/KUMI_TUI.md)

</details>

### Kumi Panel と Kumi Panel Strip、どちら？

| | Kumi Panel | Kumi Panel Strip |
| --- | --- | --- |
| Kumi と話す場所 | 専用のウィンドウ | Live のデバイスビューの、デバイスの上 |
| 大きさ | 400 × 760 で開き、変えられます | 360 × 169 |
| 開き方 | **Open Kumi** をクリック | 最初から表示されています |
| 戻ってこないとき | **Reload** をクリック | 削除して、もう一度ドラッグ |
| 向いている使い方 | 毎日の作業 | ウィンドウを増やしたくないとき |

同時につながるパネルは 1 つだけなので、どちらか一方を使ってください。どちらも Max for Live が必要です。

## 困ったとき

表示されたメッセージを探してクリックしてください。

<details>
<summary><b>Session is busy; cancel first</b></summary>

Kumi がまだ答えている途中でした。**Stop** を押すか終わるまで待って、もう一度入力してください。断られたメッセージは入力欄に戻りません。

</details>

<details>
<summary><b>Waiting for Kumi</b></summary>

Kumi が動いていません。ターミナルで `kumijay` か、パネルに表示されたコマンドを入力してください。パネルは自動でつながります。

</details>

<details>
<summary><b>Kumi has stopped or restarted</b></summary>

Kumi が止まったときに入力欄に文字があったので、消さないようにパネルはつなぎ直しませんでした。文字をコピーし、Kumi が動いていることを確かめて、**Open the panel again** を押してください。入力欄を空にしてもつながります。

</details>

<details>
<summary><b>Kumi needs an AI service、または “not signed in”</b></summary>

ターミナルでこれを入力し、パネルの **I’ve signed in** を押します。

```sh
~/KUMIJAY/target/release/kumi login
```

ChatGPT か API キーを選べます。Claude を使うには Anthropic を選び、[platform.claude.com](https://platform.claude.com) の API キーを貼り付けます。キーを貼り付けるのはここだけにして、メッセージには書かないでください。

</details>

<details>
<summary><b>Kumi's panel is already open</b></summary>

別のパネルが Kumi を使っています。2 つ目のデバイスか、Live の後ろにあるウィンドウです。それを閉じると、こちらが自動でつながります。

</details>

<details>
<summary><b>Kumi's panel is already on, so there is nothing more to start</b></summary>

2 つ目の Kumi を起動しました。最初の Kumi は動いているので、Live に戻って使ってください。止めるには、それが動いているターミナルのウィンドウで Ctrl+C を押すか、Kumi 自身の画面で `/panel stop` と入力します。

</details>

<details>
<summary><b>Attach is off inside Live</b></summary>

ファイルを選ぶウィンドウは Live をクラッシュさせることがあります。ファイルを送るには、`kumijay` を止め、`~/KUMIJAY/target/release/kumi` で Kumi 自身の画面を開いて、そこにファイルをドラッグします。

</details>

<details>
<summary><b>Kumi is running. Stop it…</b></summary>

インストールと更新のスクリプトは、動いている Kumi を置き換えません。そのターミナルのウィンドウで Ctrl+C を押してから、もう一度スクリプトを実行してください。

</details>

<details>
<summary><b>Rust is missing、または Apple's command line tools are missing</b></summary>

スクリプトは何も変えずに止まります。[rustup.rs](https://rustup.rs) から Rust を入れるか、`xcode-select --install` を実行してから、もう一度スクリプトを実行してください。

</details>

<details>
<summary><b>新しいモデルが一覧にない</b></summary>

最初に開いたときの一覧は、最大で 1 週間前のものです。一度閉じて、もう一度開いてください。

</details>

<details>
<summary><b>Kumi は答えるが、Set を見たり変えたりできない</b></summary>

Kumi のブリッジがまだ Live に入っていないか、Live が使っていません。[手順 2](#2-この-mac-で初めてのときkumi-を-live-につなぐ) を行ってください。セットアップは、足りないところだけを進めます。すべてそろっていてもつながらないときは、`~/KUMIJAY/target/release/kumi doctor` が状態を伝えます。詳しくは [Live につなぐ](docs/ja/KUMI_GUIDE.md#live-につなぐ)にあります。

</details>

<details>
<summary><b>Packing the bridge failed: … No module named 'tomllib'</b></summary>

Apple 付属のもののように、Python が古すぎます。[python.org](https://www.python.org/downloads) から Python 3.11 以降を入れ、新しいターミナルのウィンドウを開いて、同じ手順をもう一度行ってください。

</details>

<details>
<summary><b>それ以外</b></summary>

`~/KUMIJAY/target/release/kumi doctor` がインストール、サインイン、ブリッジ、DAW への接続を調べ、直し方を伝えます。それでも直らないときは、[報告してください](#問題を報告する)。

</details>

## 問題を報告する

1. `~/KUMIJAY/target/release/kumi report` を実行します。ホームフォルダーに `kumi-report-…txt` というファイルができます。キーとトークン、アカウント名は取り除かれます。
2. ファイルを読んでください。直前の会話や Set の中の名前が入っていることがあります。
3. ここで [issue を開き](https://github.com/OpenClawLinda/kumijay/issues)、何をして、何が起きたかを書いて、ファイルを添付します。

> [!WARNING]
> API キーや `~/.kumi` フォルダーの中身を issue に貼り付けないでください。誰でも読めます。セキュリティの問題は issue にせず、[SECURITY.md](SECURITY.md)（英語）の方法で非公開で知らせてください。

## よくある質問

<details>
<summary><b>コードを書ける必要はありますか？</b></summary>

いいえ。Kumi とは普段の言葉で、文字でも声でもやり取りできます（声は Kumi 自身の画面で使えます。パネルでは使えません）。コードが必要な作業（Live では Python、REAPER と Renoise では Lua）は、Kumi が自分で書いて実行します。

</details>

<details>
<summary><b>プロジェクトを壊されませんか？</b></summary>

変更はすべて Kumi の履歴に並び（「Tempo 120 → 124 BPM」）、ほとんどには個別の取り消しが付きます。Live では、一つの依頼が Live 自身の取り消しの 1 ステップにもなり、大きな変更や削除を伴う変更の前には、最後に保存した Set を Kumi がコピーしておきます。[Kumi がプロジェクトを変更するしくみ](docs/ja/KUMI_CHANGES.md)

</details>

<details>
<summary><b>どの AI を使いますか？費用は？</b></summary>

Kumi は無料のオープンソース（MIT）です。モデルはあなたが選びます：

- **ChatGPT のプラン：** アカウントでサインインします。Kumi はプランの利用上限の範囲で動きます。
- **API キー：** Anthropic（Claude）、OpenAI、Google Gemini、OpenRouter と[ほか 20 のプロバイダー](docs/ja/KUMI_GUIDE.md#サインインとモデルの選択)。料金はプロバイダーに支払います。
- **ローカル：** Ollama、LM Studio、または llama.cpp や vLLM のような OpenAI 互換のサーバー。ツールを呼び出せるモデルを長いコンテキスト（Kumi は約 57k トークンを求めます）で動かせるハードウェアが必要です。
- **オーディオモデル：** Mirelo でジョブを作るたび、会話とは別にあなたのクレジットを使い、ジョブごとに通知します。API キーがあるだけでは有料利用を有効にしません。自分で動かすモデルには、それぞれのハードウェア費用とライセンスがあります。

Kumi 自身の画面の `/effort` で、選んだモデルで使える思考の段階を確認し、変えられます。

</details>

<details>
<summary><b>オーディオはコンピューターの外に出ますか？</b></summary>

音声の解析とライブラリーや音楽コレクションの索引作成はローカルで行い、会話モデルには測定値を送ります。`judge` で音の説明を求めた場合は、ゴールの開始時に最長 15 秒のモノラル音声を一度だけリスニングモデルに送ります。送信先は Gemini、OpenAI、または自分で指定したサーバーです。`/slots listening off` で止められます。依頼した生成・編集・MIDI 変換は `/audio` のプロバイダーを使います。Mirelo はオンボーディングとタスクごとの許可が必要です。ローカルに留めるには Mirelo を **Off** にして自分のコンピューター上のサーバーを選びます。ほかは[プライバシー](docs/ja/KUMI_GUIDE.md#プライバシーコンピューターの外に出るもの)にあります。

</details>

<details>
<summary><b>対応する DAW とコンピューターは？</b></summary>

Kumi そのものが対応しているのは次のとおりです。

- macOS 13 以降、または Windows 10・11 上の Ableton Live 12
- macOS・Windows・Linux 上の REAPER 7 以降
- macOS・Windows・Linux 上の Renoise 3.5 以降

複数入っているときは、どれで作業するかをセットアップが尋ねます。あとから `/daw` で切り替えられます。Live の中の KUMIJAY のパネルは、Mac でしか試していません：[現状](#現状)。

</details>

<details>
<summary><b>Hermes Agent から使えますか？</b></summary>

はい、本家の Kumi が使えます。Kumi は [Hermes Agent](https://hermes-agent.nousresearch.com) のプラグインでもありますが、プラグインが入れるのは KUMIJAY ではなく本家です。`hermes plugins install kumi`（Hermes v0.22.7 と v0.23.0 ではガイドを見てください）と `hermes plugins enable kumi` のあと、DAW 用に Kumi をセットアップするよう Hermes に頼んでください。エージェントは Hermes のままで、変更の前には毎回確認があり（承認をオフにしていない限り）、Kumi は HISTORY を記録します。Kumi が動いているあいだは取り消せます。詳しくは [Kumi for Hermes Agent](docs/ja/HERMES.md) を見てください。

</details>

[ガイド](docs/ja/KUMI_GUIDE.md) · [コマンド、キー、画面](docs/ja/KUMI_TUI.md) · [Kumi がプロジェクトを変更するしくみ](docs/ja/KUMI_CHANGES.md) · [変更履歴（英語）](CHANGELOG.md)

## アンインストール

1. トラックから Kumi のデバイスを削除し、保存して Live を終了します。Kumi は Ctrl+C で止めます。
2. 次のものをゴミ箱に入れます。Finder の**移動 → フォルダへ移動**で、それぞれ開けます。

| もの | 場所 |
| --- | --- |
| Kumi 本体 | `~/KUMIJAY` |
| 会話、設定、サインイン。本家の Kumi も同じフォルダーを使うので、両方入れている場合や、また使うかもしれない場合は残します | `~/.kumi` |
| Live の中のブリッジ | `~/Music/Ableton/User Library/Remote Scripts/AbletonMcpBridge` |
| デバイス。Kumi があなたのために作ったデバイスもここにあるので、先に中を見てください | `~/Music/Ableton/User Library/Kumi` |
| Kumi の Live 拡張機能（あれば） | `~/Library/Application Support/Ableton/Extensions/kumi.kumi` と `~/Library/Application Support/Ableton/Extensions Data/kumi.kumi` |

3. `~/.zshrc` から、`alias kumijay=` で始まる行を削除します。`open -e ~/.zshrc` でこのファイルが開きます。

Live のユーザーライブラリを移動した場合は、Live の **Settings → Library** に場所が出ます。Kumi の `kumi uninstall` は、自分でビルドした Kumi には働きません。

## 現状

**KUMIJAY**

| 場所 | 状態 |
| --- | --- |
| M3 の Mac の Live 12、2026-12-29 | 1.0 の直前のビルドで確認しました。1.0 そのものはまだです。動いたもの：Open Kumi、モデルの選択、メッセージを送って答えをもらうこと、Attach のメッセージ、Ctrl+C のあとの待機、自動で戻ること |
| Kumi を入れたことのない Mac での手順 2 | まだ確認していません |
| Windows でのパネル | 未確認 |
| REAPER、Renoise、Linux | KUMIJAY の変更を加えた状態では未確認 |

**もとになった本家の Kumi**

- Kumi 1.24.92 は macOS と Windows の Ableton Live 12.4.15b4（ベータ）以降に対応しています。それより前の版では問題が起きることがあります。
- Live との動作は macOS で確認されています。Windows ではインストールと更新が確認済みですが、Live と一緒に使うのはまだ新しいです。
- REAPER 7.82 と Renoise 3.5.4 は macOS で確認されています。Windows と Linux では、Kumi の拡張機能とツールの配置と拡張機能の読み込みが CI で確認されていますが、そこで REAPER や Renoise と一緒に使うのはまだ新しいです。

## 開発

Kumi のコードに手を入れるには、[DEVELOPMENT.md](DEVELOPMENT.md)（英語）と[開発者ガイド](docs/ja/DEVELOPER_GUIDE.md)を参照してください。パネルのページは [crates/kumi/ui](crates/kumi/ui/README.md)（英語）にあります。

## 本家の Kumi

KUMIJAY は [user1303836 さんの Kumi](https://github.com/user1303836/kumi) の上に成り立っていて、その履歴もすべてこのリポジトリにあります。気に入ったら、ぜひ本家にスターを付けてください。

<details>
<summary><b>本家を使いたいとき</b></summary>

本家のリリースから、本家の Kumi を入れます。Live の中のパネルはなく、KUMIJAY ではありません。

Mac または Linux：

```sh
curl -fsSL https://github.com/user1303836/kumi/releases/latest/download/install.sh | sh
```

Windows（PowerShell）：

```powershell
irm https://github.com/user1303836/kumi/releases/latest/download/install.ps1 | iex
```

Kumi のガイド付きセットアップに従ってください。次回からは、ターミナルを開いて `kumi` と入力し、DAW を開きます。本家には [Discord](https://discord.gg/F3js89Rcxf) と、[Kumi が作業するビデオ](https://github.com/user-attachments/assets/f53fe0be-c9a9-476e-a1d5-efe3dc429526)もあります。

</details>

## ライセンス

本家と同じ [MIT](LICENSE.md) です。他の人の成果から来た部分と、Kumi が取得するモデルについては [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) にあります。Ableton Live は Ableton AG の商標です。Kumi と KUMIJAY は Ableton、Anthropic、OpenAI、Cockos（REAPER）、Renoise、および対応するプラグインのメーカーと提携・関係・スポンサー契約・推奨関係を持ちません。製品名は互換性のあるソフトウェアを示すために使用しています。
