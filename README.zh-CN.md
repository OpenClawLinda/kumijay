<p align="center">
  <a href="https://github.com/OpenClawLinda/kumijay"><picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/kumijay/kumijay-dark.svg">
    <img src="docs/assets/kumijay/kumijay-light.svg" width="380" alt="KUMIJAY">
  </picture></a>
</p>

<h1 align="center">Ableton Live 的 AI 助手</h1>

<p align="center">在 Live 里的面板中，用平常的话提出要求，KUMIJAY 就会修改你的 Set。<br>基于 <a href="https://github.com/user1303836/kumi">user1303836 的 Kumi</a> 的独立版本。</p>

<p align="center">
  <a href="#安装"><img src="docs/assets/kumijay/buttons/zh-CN/install.svg" height="36" alt="安装"></a>
  <a href="#看它工作"><img src="docs/assets/kumijay/buttons/zh-CN/see.svg" height="36" alt="看它工作"></a>
  <a href="#命令与按键"><img src="docs/assets/kumijay/buttons/zh-CN/commands.svg" height="36" alt="命令"></a>
  <a href="#解决问题"><img src="docs/assets/kumijay/buttons/zh-CN/fix.svg" height="36" alt="解决问题"></a>
  <a href="#有何不同"><img src="docs/assets/kumijay/buttons/zh-CN/different.svg" height="36" alt="有何不同"></a>
</p>

<p align="center"><a href="README.md">English</a> · 简体中文 · <a href="README.ja.md">日本語</a></p>

<p align="center">
  <a href="docs/assets/kumijay/panel-hero.gif"><picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="docs/assets/kumijay/panel-hero.png">
    <img src="docs/assets/kumijay/panel-hero.gif" width="360" alt="Kumi 的面板等待 Kumi，自动连接，收到问题“What makes a house kick punchy?”并写出回答。">
  </picture></a>
  <br><sub>这是真实的面板：它先等待，Kumi 启动后，你提问。这些动图里的回答由一个替身 AI 写出。紫色圆点标出每次点击。</sub>
</p>

KUMIJAY 是给音乐人用的 Ableton Live AI 助手。它读取你的工程，几乎可以修改其中的任何东西，聆听结果，并学习你的声音、口味和习惯。你不需要会写代码。它规划并执行每项修改，记在历史记录里，大多数都可以撤销。Kumi 也支持 REAPER 和 Renoise；面板用于 Live。

**感谢 [user1303836](https://github.com/user1303836/kumi) 创造了 Kumi。** 读取 Set、聆听、撤销，这里几乎所有的东西都出自原作者之手。KUMIJAY 加上了 Live 里的面板和周边的一些功能。它是单独制作的，所以 KUMIJAY 的问题请[在这里报告](#报告问题)，不要报告给原版。

> [!IMPORTANT]
> 这是早期版本，主要在一台装有 Live 12 的 M3 Mac 上测试过。重要的 Set 请用副本来做。与 Ableton、Anthropic、OpenAI 无关。目前还没有可下载的应用：请按[下面的步骤](#安装)在你的 Mac 上构建。

## 看它工作

点击一行即可打开动图。这些录的是真实的面板，大小与它在 Live 中的窗口相同，录制时在 Live 之外的浏览器中打开。AI 是替身，模型名称只是列表的示例：你的列表会显示你登录的服务。

<details open>
<summary><b>提问，得到清楚易读的回答</b></summary>

<a href="docs/assets/kumijay/panel-ask.gif"><picture>
  <source media="(prefers-reduced-motion: reduce)" srcset="docs/assets/kumijay/panel-ask.png">
  <img src="docs/assets/kumijay/panel-ask.gif" width="360" alt="输入并发送问题“Sidechain settings for my bass at 124 BPM?”，回答逐字写出，其中有一个关于感觉、释放时间和压低量的小表格。">
</picture></a>

表格、列表和粗体在回答还没写完时就能正常显示。

</details>

<details>
<summary><b>在右上角更换模型</b></summary>

<a href="docs/assets/kumijay/panel-model.gif"><picture>
  <source media="(prefers-reduced-motion: reduce)" srcset="docs/assets/kumijay/panel-model.png">
  <img src="docs/assets/kumijay/panel-model.gif" width="360" alt="点击右上角的模型按钮，打开有三个模型的列表；“Show 3 older models”再显示三个。选择 Claude Sonnet 5.5 后列表关闭，面板提示对话会继续。">
</picture></a>

从你的下一条消息起，对话由新模型继续；下次启动时，Kumi 也用这个模型。

</details>

<details>
<summary><b>Kumi 停止后，面板会自己回来</b></summary>

<a href="docs/assets/kumijay/panel-restart.gif"><picture>
  <source media="(prefers-reduced-motion: reduce)" srcset="docs/assets/kumijay/panel-restart.png">
  <img src="docs/assets/kumijay/panel-restart.gif" width="360" alt="Kumi 停止后，面板先提示连接断开，然后显示“Waiting for Kumi”和启动命令。Kumi 再次启动后，面板重新连接。">
</picture></a>

等待页面会显示启动你这个 Kumi 的准确命令。重新启动后，面板从空白页面开始。

</details>

<details>
<summary><b>在 Live 里按 Attach</b></summary>

<a href="docs/assets/kumijay/panel-attach.gif"><picture>
  <source media="(prefers-reduced-motion: reduce)" srcset="docs/assets/kumijay/panel-attach.png">
  <img src="docs/assets/kumijay/panel-attach.gif" width="360" alt="按下 Attach 后出现提示：在 Live 里 Attach 已关闭，因为选择文件的窗口可能让 Live 崩溃。">
</picture></a>

选择文件的窗口可能让 Live 崩溃，所以在 Live 里，这个按钮只告诉你该怎么做。

</details>

## 安装

**你需要：** 一台装有 Ableton Live 12 和 Max for Live 的 Mac、Apple 的命令行工具（`xcode-select --install`）、[Rust](https://rustup.rs)、[Python 3.11 或更新版本](https://www.python.org/downloads)（Apple 自带的版本较旧）、约 8 GB 可用空间，以及一个 AI 服务的账户：ChatGPT 套餐，或 API 密钥（Claude 用 Anthropic 的，也可以用 OpenAI 和[其他提供方](docs/zh-CN/KUMI_GUIDE.md#登录并选择模型)的）。

### 1. 构建

打开终端，粘贴这一行：

```sh
git clone https://github.com/OpenClawLinda/kumijay.git ~/KUMIJAY && sh ~/KUMIJAY/scripts/kumijay-mac.sh
```

它会构建 Kumi，把 Kumi 的两个设备放进 Live 的用户库，并设置 `kumijay` 命令。第一次构建需要一些时间：M3 Mac 上约 6 分钟，内存不足的 M1 MacBook Air 上 36 到 53 分钟。

### 2. 第一次在这台 Mac 上使用：把 Kumi 连接到 Live

脚本不会做这一步；如果 Live 里还没有 Kumi 的桥接，它会告诉你。不做的话，面板会回答，但 Kumi 看不到也改不了你的 Set。打开一个新的终端窗口，粘贴：

```sh
KUMI_NO_UPDATE_CHECK=1 ~/KUMIJAY/target/release/kumi
```

Kumi 自己的界面会打开，并一步步引导你：

1. 登录你的 AI 服务：ChatGPT 在浏览器中登录，API 密钥直接粘贴。
2. 把 Kumi 的桥接放进 Live。Kumi 通过桥接查看和修改你的 Set。重新启动 Live 之前，它会先问你。
3. 等你在 Live 的 **Settings → Link, Tempo & MIDI** 中把 **AbletonMcpBridge** 选为控制界面（Control Surface）。

Kumi 连接到 Live 后，输入 `/quit`。

### 3. 在 Live 中打开

打开一个新的终端窗口，启动 Kumi：

```sh
kumijay
```

在 Live 的浏览器中打开 **User Library › Kumi › Audio Effects**，把 **Kumi Panel** 拖到一条轨道上，然后点击 **Open Kumi**。

### 每天使用

1. 在终端输入 `kumijay`，并让那个窗口一直开着。
2. 打开 Live 和你的 Set，在 Kumi 之前或之后都可以。
3. 在 Kumi Panel 设备上点击 **Open Kumi**，然后提问。

在那个终端窗口按 Ctrl+C 可停止 Kumi。

**要更新，** 先停止 Kumi，再粘贴这一行。最后它会告诉你是否需要重新拖入设备。

```sh
git -C ~/KUMIJAY pull --ff-only && sh ~/KUMIJAY/scripts/kumijay-mac.sh
```

请用这条命令，不要依靠 Kumi 自带的更新检查：它可能漏掉 KUMIJAY 的更新。

## 它们如何配合

```mermaid
flowchart TB
  subgraph here["你的电脑"]
    device["Live 轨道上的 Kumi Panel"] -->|Open Kumi| panel["面板，你在这里输入"]
    panel <--> kumi["Kumi，在终端中运行"]
    kumi <-->|读取和修改| set["你的 Live Set"]
  end
  kumi <-->|消息和回答| ai["你的 AI 服务"]
  style here fill:transparent,stroke:#8f7bff
```

- **Kumi 在终端中运行，** 不在 Live 里。停止它，面板就等待；启动它，面板就连接。
- **面板只与这台电脑上的 Kumi 通信**（`127.0.0.1`），Kumi 每次启动都换一把新密钥。
- **你的 AI 服务**会收到你的消息，以及 Kumi 为了回答而读取的内容。使用你电脑上的模型时，这些都留在本机。[哪些内容会离开你的电脑](docs/zh-CN/KUMI_GUIDE.md#隐私哪些内容会离开你的电脑)

## 你可以让 Kumi 做什么

<details>
<summary><b>混音与母带</b></summary>

- **修正混音。** 问一句“贝斯是不是太浑？”，Kumi 会聆听、找出打架的部分并修正，每次修改后都重新聆听。
- **匹配参考曲。** 给它一首你喜欢的曲子：Kumi 会尝试几个版本，逐一与它对比打分，再精修最好的那个。
- **创建插件预设并进行母带处理。** Kumi 使用内置 VST3 格式，包括 FabFilter 的现售和旧版产品，并在原生设备之前检查合适的已安装插件。Kumi 可以在后台创建预设，让你继续手头的工作。[支持的格式与限制](plugin-formats/README.md)。

</details>

<details>
<summary><b>制作声音和设备</b></summary>

- **照着教程做出声音。** 粘贴一个 YouTube 链接：Kumi 会观看视频，并在新轨道上搭建出其中展示的内容。
- **生成声音并把音频转成 MIDI。** 在 `/audio` 确认接入 [Mirelo](docs/zh-CN/KUMI_GUIDE.md#mirelo-与自托管音频模型)，使用文字/视频音效、延长、区域替换和扒谱。各任务独立授权，**Off** 也拒绝明确指定 Mirelo 的请求。支持自托管替代服务；MuScriptor 支持 MIDI。
- **制作设备。** 描述一个 Max for Live 效果器或乐器，Kumi 就会把它做出来并放到你的轨道上。

</details>

<details>
<summary><b>找到你的声音</b></summary>

- **找到你的声音。** “像这个一样带点颗粒感的军鼓”“我常用的人声效果链”：Kumi 了解你的采样、预设和工程。
- **把声音画成地图。** `/map` 把你的采样和歌曲排列出来，相似的彼此相邻；指向一个点就能试听。把喜欢的声音收进调色板，当你说“从我的调色板里找一个更暗的底鼓”时，Kumi 就从中挑选，也可以把整个调色板作为一套鼓组载入。

</details>

<details>
<summary><b>打理工程</b></summary>

- **处理杂活。** 重命名、上色、路由、侧链、编组、冻结、并轨和导出。
- **记录制作决定。** 试试 `/memory project 速度 | 凭听感调整速度`。用 `/memory why` 查看上次调用模型时 Kumi 选择了哪些记录。
- **分析工程。** 试试 `/study 梳理路由和自动化`，Kumi 会按工程保存报告。只想查看而不保存报告时，用 `/readonly`。

</details>

以 `/` 开头的命令用于 Kumi 自己的界面，不用于面板（只有 `/model` 两处都能用）。它在三个 DAW 中的工作方式相同，各用该 DAW 自己的说法：[在每个 DAW 中能做什么](docs/zh-CN/DAWS.md)。

## 有何不同

KUMIJAY 是原版 Kumi 加上这些：

| 新增 | 作用 |
| --- | --- |
| **Live 里的面板** | 在 Live 的独立窗口中，或直接在设备上与 Kumi 对话 |
| **`kumi --panel` 和 `/panel`** | 不开 Kumi 自己的界面，或从该界面提供面板 |
| **在面板里选模型** | 在右上角查看并更换 |
| **自己回来** | 面板等待 Kumi 并重新连接，不会出现浏览器错误页 |
| **一次一个** | 第二个面板或第二个 Kumi 会说明已经打开了什么 |
| **易读的回答** | 显示表格、列表和粗体，而不是原始符号 |
| **在 Live 中更安全** | 选择文件的窗口可能让 Live 崩溃，所以在 Live 里 Attach 是关闭的，并说明原因 |

其余的改动是小修复、测试和文档。新旧构建的版本号可能相同，所以请看提交：`git -C ~/KUMIJAY log -1 --oneline`。

## 命令与按键

在终端中使用，表中的 `kumi` 代表 `~/KUMIJAY/target/release/kumi`：

| 输入 | 作用 |
| --- | --- |
| `kumijay` | 为面板启动 Kumi。按 Ctrl+C 停止 |
| `kumi` | 打开 Kumi 自己的界面，功能最全 |
| `kumi login` | 用 ChatGPT 套餐或 API 密钥登录 |
| `kumi bridge` | 在 Live 关闭时，把 Kumi 的桥接放进 Live |
| `kumi panel device --install` | 重新把两个设备放进 Live 的用户库 |
| `kumi doctor` | 检查一切，并告诉你该怎么修 |
| `kumi report` | 写出一个描述问题的文件，密钥和令牌会被去掉 |

> [!TIP]
> Kumi 自己的提示里可能写着 `cargo run -p kumi --`，而你输入的是 `~/KUMIJAY/target/release/kumi`。它们是同一个 Kumi。

<details>
<summary><b>面板中的按键</b></summary>

| 按键 | 作用 |
| --- | --- |
| Enter | 发送消息 |
| Shift+Enter | 换行 |
| **Stop** | 停止回答 |
| ↑ ↓ Home End、Enter、Esc | 在模型列表中移动、选择、关闭 |

</details>

<details>
<summary><b>Kumi 自己界面中的按键</b></summary>

| 按键 | 作用 |
| --- | --- |
| / | 浏览命令 |
| @ | 选择音轨或设备 |
| Tab | Kumi 工作时，把后续消息和附件一起排队 |
| Esc | 停止任务 |
| Ctrl+O | 查看长任务的实时详情 |
| Ctrl+R，然后 ↑↓ | 搜索历史消息 |
| F1，然后 Ctrl+F | 打开帮助并搜索 |
| F2 | 打开设置，可以搜索 |
| F3 | 查看附件 |

这些都不必记住。可以单击示例，编辑后再发送。拖过文字即可复制，双击可复制一个词。单击等待中的消息可以编辑它。在 `/model` 等列表中，输入文字可筛选，单击可高亮一行，按 Enter 确认。你的草稿会一直保留。`/panel` 把你已打开的 Kumi 提供给面板，`/panel stop` 结束它。[所有命令、按键与界面](docs/zh-CN/KUMI_TUI.md)

</details>

### Kumi Panel 还是 Kumi Panel Strip？

| | Kumi Panel | Kumi Panel Strip |
| --- | --- | --- |
| 在哪里与 Kumi 对话 | 在单独的窗口中 | 在 Live 设备视图中的设备上 |
| 大小 | 打开时为 400 × 760，可以调整 | 360 × 169 |
| 如何打开 | 点击 **Open Kumi** | 一直显示着 |
| 没有自己回来时 | 点击 **Reload** | 删除它，再拖进来 |
| 适合 | 日常使用 | 不想再多一个窗口时 |

同一时间只能连接一个面板，所以请只用其中一个。两者都需要 Max for Live。

## 解决问题

找到你看到的提示，点击它。

<details>
<summary><b>Session is busy; cancel first</b></summary>

Kumi 还在回答。按 **Stop** 或等它结束，然后重新输入你的消息：被拒绝的消息不会回到输入框。

</details>

<details>
<summary><b>Waiting for Kumi</b></summary>

Kumi 没有运行。在终端输入 `kumijay`，或面板上显示的命令。面板会自动连接。

</details>

<details>
<summary><b>Kumi has stopped or restarted</b></summary>

Kumi 停止时输入框里还有文字，所以面板没有重新连接，否则文字会被清掉。先复制文字，确认 Kumi 正在运行，再按 **Open the panel again**。清空输入框也可以。

</details>

<details>
<summary><b>Kumi needs an AI service，或 “not signed in”</b></summary>

在终端输入下面的命令，然后在面板中按 **I’ve signed in**：

```sh
~/KUMIJAY/target/release/kumi login
```

它会让你选择 ChatGPT 或 API 密钥。要使用 Claude，请选择 Anthropic，并粘贴 [platform.claude.com](https://platform.claude.com) 的 API 密钥。密钥只粘贴在这里，绝不要写进消息。

</details>

<details>
<summary><b>Kumi's panel is already open</b></summary>

另一个面板正在使用 Kumi：第二个设备，或 Live 后面的窗口。关闭那一个，这一个会自动连接。

</details>

<details>
<summary><b>Kumi's panel is already on, so there is nothing more to start</b></summary>

你启动了第二个 Kumi。第一个仍在工作，回到 Live 使用它即可。要关闭它，请在运行它的终端窗口按 Ctrl+C，或在 Kumi 自己的界面输入 `/panel stop`。

</details>

<details>
<summary><b>Attach is off inside Live</b></summary>

选择文件的窗口可能让 Live 崩溃。要发送文件，请停止 `kumijay`，用 `~/KUMIJAY/target/release/kumi` 打开 Kumi 自己的界面，把文件拖进去。

</details>

<details>
<summary><b>Kumi is running. Stop it…</b></summary>

安装和更新脚本不会替换正在运行的 Kumi。在它的终端窗口按 Ctrl+C，然后重新运行脚本。

</details>

<details>
<summary><b>Rust is missing，或 Apple's command line tools are missing</b></summary>

脚本会在做任何改动之前停下。从 [rustup.rs](https://rustup.rs) 安装 Rust，或运行 `xcode-select --install`，然后重新运行脚本。

</details>

<details>
<summary><b>新模型不在列表里</b></summary>

第一次打开时，列表最多可能是一周前的。关闭它，再打开一次。

</details>

<details>
<summary><b>Kumi 会回答，但看不到或改不了我的 Set</b></summary>

Kumi 的桥接还没有放进 Live，或 Live 没有使用它。请做[第 2 步](#2-第一次在这台-mac-上使用把-kumi-连接到-live)：Kumi 的设置只做还缺少的部分。如果都已就绪但仍然连不上，`~/KUMIJAY/target/release/kumi doctor` 会说明情况。更多内容见[连接 Live](docs/zh-CN/KUMI_GUIDE.md#连接-live)。

</details>

<details>
<summary><b>Packing the bridge failed: … No module named 'tomllib'</b></summary>

你的 Python 太旧，Apple 自带的就是这样。从 [python.org](https://www.python.org/downloads) 安装 Python 3.11 或更新版本，打开一个新的终端窗口，再做一次这一步。

</details>

<details>
<summary><b>其他问题</b></summary>

运行 `~/KUMIJAY/target/release/kumi doctor`：它会检查安装、登录、桥接以及与 DAW 的连接，并告诉你该怎么修。还是不行？请[报告](#报告问题)。

</details>

## 报告问题

1. 运行 `~/KUMIJAY/target/release/kumi report`。它会在你的主文件夹中写出文件 `kumi-report-…txt`，并去掉密钥、令牌和你的账户名。
2. 读一遍这个文件。里面可能有上次对话和 Set 中的名称。
3. 在这里[新建 issue](https://github.com/OpenClawLinda/kumijay/issues)，写明你做了什么、看到了什么，并附上文件。

> [!WARNING]
> 绝不要把 API 密钥或 `~/.kumi` 文件夹中的任何内容贴进 issue：所有人都能看到。安全问题不要开 issue，请按 [SECURITY.md](SECURITY.md)（英文）私下报告。

## 常见问题

<details>
<summary><b>需要会写代码吗？</b></summary>

不需要。你用平常的话与 Kumi 交流，打字或说话都可以（说话要在 Kumi 自己的界面里，面板中不行）。需要代码的工作（Live 中的 Python，REAPER 和 Renoise 中的 Lua），Kumi 会自己编写并运行。

</details>

<details>
<summary><b>它会弄坏我的工程吗？</b></summary>

每项修改都会列在 Kumi 的历史记录中（“Tempo 120 → 124 BPM”），大多数都有各自的撤销。在 Live 中，每个请求也只算 Live 自身撤销中的一步；在大规模或带有删除的修改之前，Kumi 会复制一份你最后保存的 Set。[Kumi 如何修改你的工程](docs/zh-CN/KUMI_CHANGES.md)

</details>

<details>
<summary><b>它用什么 AI？要花多少钱？</b></summary>

Kumi 是免费的开源软件（MIT）。模型由你选择：

- **ChatGPT 套餐：** 用你的账户登录；Kumi 在你套餐的用量限制内工作。
- **API 密钥：** Anthropic（Claude）、OpenAI、Google Gemini、OpenRouter 以及[另外 20 家提供方](docs/zh-CN/KUMI_GUIDE.md#登录并选择模型)，由提供方计费。
- **本地：** Ollama、LM Studio，或 llama.cpp、vLLM 等兼容 OpenAI 的服务器；所用硬件要能以较长的上下文（Kumi 会请求约 57k token）运行支持工具调用的模型。
- **音频模型：** 每次创建 Mirelo 任务都会消耗你自己的积分，与聊天费用分开，并逐项显示积分通知。仅有 API 密钥不会启用付费使用。自托管模型有各自的硬件成本和许可。

在 Kumi 自己的界面中，`/effort` 显示所选模型支持的思考级别，并可更改。

</details>

<details>
<summary><b>我的音频会离开我的电脑吗？</b></summary>

Kumi 在本地分析音频，并为素材库和音乐收藏建立索引。对话模型会收到测量结果。如果 `judge` 目标请求描述音频，Kumi 会在目标开始时向聆听模型发送一段最长 15 秒的单声道音频，只发送一次。接收方可以是 Gemini、OpenAI 或你指定的服务器。可用 `/slots listening off` 关闭。请求的生成、编辑和 MIDI 转换使用 `/audio` 的提供方。Mirelo 须先确认接入，并获得对应任务的许可；要让媒体留在本地，请把 Mirelo 设为 **Off** 并选择本机服务器。其余见[隐私](docs/zh-CN/KUMI_GUIDE.md#隐私哪些内容会离开你的电脑)。

</details>

<details>
<summary><b>支持哪些 DAW 和电脑？</b></summary>

Kumi 本身支持：

- Ableton Live 12，运行在 macOS 13 或更高版本，或 Windows 10、11 上
- REAPER 7 及更高版本，运行在 macOS、Windows 或 Linux 上
- Renoise 3.5 及更高版本，运行在 macOS、Windows 或 Linux 上

装了不止一个时，设置会问你用哪一个；之后可以用 `/daw` 切换。KUMIJAY 在 Live 里的面板只在 Mac 上试过：见[当前状态](#当前状态)。

</details>

<details>
<summary><b>能在 Hermes Agent 中使用吗？</b></summary>

可以，用的是原版 Kumi。Kumi 也是 [Hermes Agent](https://hermes-agent.nousresearch.com) 的插件，而该插件安装的是原版，不是 KUMIJAY。运行 `hermes plugins install kumi`（在 Hermes v0.22.7 和 v0.23.0 上请看指南）和 `hermes plugins enable kumi`，然后让 Hermes 为你的 DAW 设置 Kumi。智能体仍然是 Hermes，每次修改前都会征求你的同意（除非你关闭了确认），Kumi 会记录 HISTORY，在 Kumi 运行期间可以撤销。详见 [Kumi for Hermes Agent](docs/zh-CN/HERMES.md)。

</details>

[指南](docs/zh-CN/KUMI_GUIDE.md) · [命令、按键与界面](docs/zh-CN/KUMI_TUI.md) · [Kumi 如何修改你的工程](docs/zh-CN/KUMI_CHANGES.md) · [更新日志（英文）](CHANGELOG.md)

## 卸载

1. 从轨道上删除 Kumi 的设备，保存，然后退出 Live。用 Ctrl+C 停止 Kumi。
2. 把下面这些移到废纸篓。在访达中，用**前往 → 前往文件夹**可以打开每一个。

| 内容 | 位置 |
| --- | --- |
| Kumi 本身 | `~/KUMIJAY` |
| 你的对话、设置和登录信息。原版 Kumi 也用这个文件夹，所以两个都装了，或以后可能还会用，就留着 | `~/.kumi` |
| Live 里的桥接 | `~/Music/Ableton/User Library/Remote Scripts/AbletonMcpBridge` |
| 设备。先看看里面：Kumi 为你制作的设备也在这里 | `~/Music/Ableton/User Library/Kumi` |
| Kumi 的 Live 扩展（如果有） | `~/Library/Application Support/Ableton/Extensions/kumi.kumi` 和 `~/Library/Application Support/Ableton/Extensions Data/kumi.kumi` |

3. 从 `~/.zshrc` 中删除以 `alias kumijay=` 开头的那一行。`open -e ~/.zshrc` 会打开这个文件。

如果你移动过 Live 的用户库，Live 的 **Settings → Library** 会显示它的位置。Kumi 自带的 `kumi uninstall` 不处理自己构建的 Kumi。

## 当前状态

**KUMIJAY**

| 环境 | 状态 |
| --- | --- |
| M3 Mac 上的 Live 12，2026-12-29 | 用 1.0 之前的最后一个构建检查过，1.0 本身尚未检查。以下可用：Open Kumi、选择模型、发送消息并得到回答、Attach 的提示、按 Ctrl+C 后等待、自己回来 |
| 在从未装过 Kumi 的 Mac 上做第 2 步 | 尚未测试 |
| Windows 上的面板 | 未测试 |
| REAPER、Renoise 和 Linux | 加上 KUMIJAY 的改动后未测试 |

**所基于的原版 Kumi**

- Kumi 1.24.92 已在 macOS 上与 Live 一起测试，目前支持 macOS 和 Windows 上的 Ableton Live 12.4.15b4（测试版）及更高版本。更低的版本可能会出问题。
- 在 Windows 上，安装和升级已经过测试，但与 Live 一起使用还是新的。
- REAPER 7.82 和 Renoise 3.5.4 已在 macOS 上测试。在 Windows 和 Linux 上，CI 测试了装入 Kumi 的扩展和工具以及加载该扩展，但在那里配合 REAPER 和 Renoise 使用还是新的。

## 开发

要修改 Kumi 的代码，请参阅 [DEVELOPMENT.md](DEVELOPMENT.md)（英文）和[开发者指南](docs/zh-CN/DEVELOPER_GUIDE.md)。面板的页面在 [crates/kumi/ui](crates/kumi/ui/README.md)（英文）。

## 原版 Kumi

KUMIJAY 建立在 [user1303836 的 Kumi](https://github.com/user1303836/kumi) 之上，它的全部历史也在本仓库中。如果你喜欢这里的东西，请去给原版点个星。

<details>
<summary><b>改用原版</b></summary>

这会从原版的发布页安装原版 Kumi。它在 Live 里没有面板，也不是 KUMIJAY。

Mac 或 Linux：

```sh
curl -fsSL https://github.com/user1303836/kumi/releases/latest/download/install.sh | sh
```

Windows（PowerShell）：

```powershell
irm https://github.com/user1303836/kumi/releases/latest/download/install.ps1 | iex
```

按照 Kumi 的引导完成设置。之后，打开终端，输入 `kumi`，再打开你的 DAW。原版还有 [Discord](https://discord.gg/F3js89Rcxf) 和一段 [Kumi 工作的视频](https://github.com/user-attachments/assets/f53fe0be-c9a9-476e-a1d5-efe3dc429526)。

</details>

## 许可证

与原版相同，采用 [MIT](LICENSE.md)。来自他人成果的部分，以及 Kumi 下载的模型，见 [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)。Ableton Live 是 Ableton AG 的商标；Kumi 和 KUMIJAY 与 Ableton、Anthropic、OpenAI、Cockos（REAPER）、Renoise 及兼容插件的制造商均无隶属、关联、赞助或背书关系；产品名称仅用于标识兼容软件。