<p align="center">
  <a href="https://github.com/OpenClawLinda/kumijay"><picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/kumijay/kumijay-dark.svg">
    <img src="docs/assets/kumijay/kumijay-light.svg" width="380" alt="KUMIJAY">
  </picture></a>
</p>

<h1 align="center">An AI assistant for Ableton Live</h1>

<p align="center">Ask in plain words, in a panel inside Live. KUMIJAY makes the change in your Set.<br>An independent version of <a href="https://github.com/user1303836/kumi">Kumi by user1303836</a>.</p>

<p align="center">
  <a href="#install"><img src="docs/assets/kumijay/buttons/en/install.svg" height="36" alt="Install"></a>
  <a href="#see-it-work"><img src="docs/assets/kumijay/buttons/en/see.svg" height="36" alt="See it work"></a>
  <a href="#commands-and-keys"><img src="docs/assets/kumijay/buttons/en/commands.svg" height="36" alt="Commands"></a>
  <a href="#fix-a-problem"><img src="docs/assets/kumijay/buttons/en/fix.svg" height="36" alt="Fix a problem"></a>
  <a href="#whats-different"><img src="docs/assets/kumijay/buttons/en/different.svg" height="36" alt="What's different"></a>
</p>

<p align="center">English · <a href="README.zh-CN.md">简体中文</a> · <a href="README.ja.md">日本語</a></p>

<p align="center">
  <a href="docs/assets/kumijay/panel-hero.gif"><picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="docs/assets/kumijay/panel-hero.png">
    <img src="docs/assets/kumijay/panel-hero.gif" width="360" alt="Kumi's panel waits for Kumi, connects by itself, takes the question “What makes a house kick punchy?” and writes the answer.">
  </picture></a>
  <br><sub>The real panel: it waits, Kumi starts, you ask. A stand-in AI writes the answers in these clips. The violet spot marks each click.</sub>
</p>

KUMIJAY is an AI assistant for Ableton Live, for people who make music. It reads your project, changes almost anything in it, listens to the result and learns your sounds, your taste and your habits. You don't need to know any code. It plans each change, makes it and lists it in its history, most with an undo. Kumi also works in REAPER and Renoise; the panel is for Live.

**Thank you to [user1303836](https://github.com/user1303836/kumi), who made Kumi.** Nearly everything here is that work: how it reads a Set, how it listens, how it undoes. KUMIJAY adds the panel inside Live and a few things around it. It is made separately, so please bring its problems [here](#report-a-problem), not to the original.

> [!IMPORTANT]
> This is an early version, tested mainly on one M3 Mac with Live 12. Work on a copy of a Set you care about. Not affiliated with Ableton, Anthropic or OpenAI. There is no app to download yet: you build it on your Mac with [the steps below](#install).

## See it work

Click a line to open its clip. These are recordings of the real panel, at the size of its window in Live, in a browser outside Live. The AI is a stand-in, and the model names are only an example of a list: yours shows the services you sign in to.

<details open>
<summary><b>Ask, and get an answer you can read</b></summary>

<a href="docs/assets/kumijay/panel-ask.gif"><picture>
  <source media="(prefers-reduced-motion: reduce)" srcset="docs/assets/kumijay/panel-ask.png">
  <img src="docs/assets/kumijay/panel-ask.gif" width="360" alt="The question “Sidechain settings for my bass at 124 BPM?” is typed and sent. The answer is written word by word, with a small table of feel, release and ducking.">
</picture></a>

Tables, lists and bold text show as they should, while the answer is still being written.

</details>

<details>
<summary><b>Change the model, top right</b></summary>

<a href="docs/assets/kumijay/panel-model.gif"><picture>
  <source media="(prefers-reduced-motion: reduce)" srcset="docs/assets/kumijay/panel-model.png">
  <img src="docs/assets/kumijay/panel-model.gif" width="360" alt="The model button at the top right opens a list of three models. “Show 3 older models” adds three more. Choosing Claude Sonnet 5.5 closes the list, and the panel says the conversation goes on.">
</picture></a>

The conversation goes on with the new model from your next message, and Kumi starts with it next time.

</details>

<details>
<summary><b>Kumi stops, and the panel comes back by itself</b></summary>

<a href="docs/assets/kumijay/panel-restart.gif"><picture>
  <source media="(prefers-reduced-motion: reduce)" srcset="docs/assets/kumijay/panel-restart.png">
  <img src="docs/assets/kumijay/panel-restart.gif" width="360" alt="Kumi stops: the panel says the connection dropped, then “Waiting for Kumi” with the command to start it. Kumi starts again and the panel connects.">
</picture></a>

The waiting page shows the exact command that starts your Kumi. After a restart the panel begins with an empty page.

</details>

<details>
<summary><b>Press Attach inside Live</b></summary>

<a href="docs/assets/kumijay/panel-attach.gif"><picture>
  <source media="(prefers-reduced-motion: reduce)" srcset="docs/assets/kumijay/panel-attach.png">
  <img src="docs/assets/kumijay/panel-attach.gif" width="360" alt="Pressing Attach shows a message: Attach is off inside Live, because the window for choosing a file can crash Live.">
</picture></a>

The file window can take Live down, so in Live the button only says what to do instead.

</details>

## Install

**You need** a Mac with Ableton Live 12 and Max for Live, Apple's command line tools (`xcode-select --install`), [Rust](https://rustup.rs), [Python 3.11 or newer](https://www.python.org/downloads) (Apple's own is older), about 8 GB of free space, and an account with an AI service: a ChatGPT plan, or an API key (Anthropic for Claude, OpenAI and [others](docs/en/KUMI_GUIDE.md#sign-in-and-choose-a-model)).

### 1. Build it

Open Terminal and paste this:

```sh
git clone https://github.com/OpenClawLinda/kumijay.git ~/KUMIJAY && sh ~/KUMIJAY/scripts/kumijay-mac.sh
```

It builds Kumi, puts Kumi's two devices in Live's User Library and sets up the `kumijay` command. The first build takes a while: about 6 minutes on an M3 Mac, and 36 to 53 minutes on an M1 MacBook Air short on memory.

### 2. First time on this Mac: connect Kumi to Live

The script doesn't do this part, and says so if Kumi's bridge isn't in Live yet. Without it the panel answers, but Kumi can't see or change your Set. Open a new Terminal window and paste:

```sh
KUMI_NO_UPDATE_CHECK=1 ~/KUMIJAY/target/release/kumi
```

Kumi's own screen opens and takes you through it:

1. It signs you in to your AI service: ChatGPT in your browser, or an API key you paste.
2. It puts Kumi's bridge in Live. The bridge is how Kumi sees and changes your Set. Kumi asks before it restarts Live.
3. It waits while you choose **AbletonMcpBridge** as a Control Surface in Live, in **Settings → Link, Tempo & MIDI**.

Once Kumi is connected to Live, type `/quit`.

### 3. Open it in Live

Open a new Terminal window and start Kumi:

```sh
kumijay
```

In Live's Browser, open **User Library › Kumi › Audio Effects**, drag **Kumi Panel** onto a track and click **Open Kumi**.

### Every day

1. Type `kumijay` in Terminal and keep that window open.
2. Open Live and your Set, before or after Kumi.
3. Click **Open Kumi** on the Kumi Panel device, and ask.

Ctrl+C in the Terminal window stops Kumi.

**To update,** stop Kumi and paste this. At the end it says whether to drag the devices in again.

```sh
git -C ~/KUMIJAY pull --ff-only && sh ~/KUMIJAY/scripts/kumijay-mac.sh
```

Use this command, not Kumi's own update check: that check can miss KUMIJAY's updates.

## How it fits together

```mermaid
flowchart TB
  subgraph here["Your computer"]
    device["Kumi Panel, on a track in Live"] -->|Open Kumi| panel["The panel, where you type"]
    panel <--> kumi["Kumi, running in Terminal"]
    kumi <-->|reads and changes| set["Your Live Set"]
  end
  kumi <-->|messages and answers| ai["Your AI service"]
  style here fill:transparent,stroke:#8f7bff
```

- **Kumi runs in Terminal,** not in Live. Stop it and the panel waits; start it and the panel connects.
- **The panel talks only to Kumi on this computer** (`127.0.0.1`), with a new key each time Kumi starts.
- **Your AI service** gets your messages and what Kumi reads to answer them. With a model on your own computer, they stay there. [What leaves your computer](docs/en/KUMI_GUIDE.md#privacy-what-leaves-your-computer)

## What you can ask it

<details>
<summary><b>Mix and master</b></summary>

- **Fix the mix.** Ask “is the bass muddy?” and Kumi listens, finds what's clashing and fixes it, listening again after each change.
- **Match a reference.** Give it a track you love: Kumi tries a few takes, scores each against it and refines the best.
- **Create plug-in presets and master a track.** Kumi uses its built-in VST3 formats, including FabFilter's current and legacy products, and checks suitable installed processors before native devices. Kumi can build presets in the background while you keep working. See [supported formats and limits](plugin-formats/README.md).

</details>

<details>
<summary><b>Make sounds and devices</b></summary>

- **Build a sound from a tutorial.** Paste a YouTube link: Kumi watches it and builds what it shows on a new track.
- **Generate sounds and turn audio into MIDI.** Set up [Mirelo](docs/en/KUMI_GUIDE.md#mirelo-and-self-hosted-audio-models) in `/audio` for text/video SFX, extension, inpainting and transcription. Each task has its own permission: **Off** blocks even explicit Mirelo requests. Self-hosted alternatives are supported; MuScriptor handles MIDI.
- **Make a device.** Describe a Max for Live effect or instrument and Kumi builds it and puts it on your track.

</details>

<details>
<summary><b>Find your sounds</b></summary>

- **Find your sounds.** “A dusty snare like this one”, “my usual vocal chain”: Kumi knows your samples, presets and projects.
- **Map your sounds.** `/map` lays out your samples and songs so similar ones sit together; point at one to hear it. Gather the ones you like into a palette, and Kumi picks from it when you ask for “a darker kick from my palette”, or loads the whole palette as a kit.

</details>

<details>
<summary><b>Look after the project</b></summary>

- **Do the chores.** Renaming, colouring, routing, sidechains, grouping, freezing, bouncing and exporting.
- **Remember a decision.** Try `/memory project tempo | Try tempo changes by ear`. Use `/memory why` to check which decisions Kumi selected for the last model call.
- **Study a project.** Try `/study trace the routing and automation`. Kumi keeps the report with the project. Use `/readonly` for an inspection without saving a study.

</details>

Commands that start with `/` are for Kumi's own screen, not the panel (only `/model` works in both). Kumi works the same way in all three DAWs, each in its own words: [what works where](docs/en/DAWS.md).

## What's different

KUMIJAY is the original Kumi plus these:

| New here | What it does |
| --- | --- |
| **A panel inside Live** | Talk to Kumi in a window of its own in Live, or on the device itself |
| **`kumi --panel` and `/panel`** | Serve the panel without Kumi's own screen, or from it |
| **The model, in the panel** | See it and change it at the top right |
| **It comes back by itself** | The panel waits for Kumi and connects again, with no browser error page |
| **One at a time** | A second panel or a second Kumi says what is already open |
| **Answers you can read** | Tables, lists and bold text instead of raw marks |
| **Safer in Live** | The window for choosing a file can crash Live, so Attach is off there and says why |

The rest are smaller fixes, tests and docs. Old and new builds can have the same version number, so go by the commit: `git -C ~/KUMIJAY log -1 --oneline`.

## Commands and keys

In Terminal, where `kumi` stands for `~/KUMIJAY/target/release/kumi`:

| Type | To |
| --- | --- |
| `kumijay` | Start Kumi for the panel. Ctrl+C stops it |
| `kumi` | Open Kumi's own screen, with everything it can do |
| `kumi login` | Sign in with a ChatGPT plan or an API key |
| `kumi bridge` | Put Kumi's bridge in Live, with Live closed |
| `kumi panel device --install` | Put the two devices in Live's User Library again |
| `kumi doctor` | Check everything, and say what to fix |
| `kumi report` | Write a file about a problem, with keys and tokens taken out |

> [!TIP]
> Kumi's own messages may say `cargo run -p kumi --` where you type `~/KUMIJAY/target/release/kumi`. It's the same Kumi.

<details>
<summary><b>Keys in the panel</b></summary>

| Key | Does |
| --- | --- |
| Enter | Sends your message |
| Shift+Enter | Starts a new line |
| **Stop** | Stops the answer |
| ↑ ↓ Home End, Enter, Esc | Move in the list of models, choose, close |

</details>

<details>
<summary><b>Keys in Kumi's own screen</b></summary>

| Key | Does |
| --- | --- |
| / | Browse commands |
| @ | Pick a track or device |
| Tab | Queue a follow-up, with its files, while Kumi works |
| Esc | Stop the task |
| Ctrl+O | Live details of a long task |
| Ctrl+R, then ↑↓ | Search past messages |
| F1, then Ctrl+F | Open help, and search it |
| F2 | Open settings, which you can search |
| F3 | Review attached files |

You don't need to know any of them. Click an example to edit it before sending. Drag across text to copy it, or double-click a word. Click a waiting message to edit it. In lists like `/model`, type to filter, click a row to highlight it and press Enter to choose. Your draft stays in place while you look around. `/panel` serves the Kumi you have open to the panel, and `/panel stop` ends it. [All commands, keys and screens](docs/en/KUMI_TUI.md)

</details>

### Kumi Panel or Kumi Panel Strip?

| | Kumi Panel | Kumi Panel Strip |
| --- | --- | --- |
| Where you talk to Kumi | In a window of its own | On the device, in Live's device view |
| Size | Opens at 400 × 760, and you can resize it | 360 × 169 |
| To open it | Click **Open Kumi** | It's already there |
| If it doesn't come back | Click **Reload** | Delete it and drag it in again |
| Best for | Everyday use | When you don't want another window |

Only one panel connects at a time, so use one of them. Both need Max for Live.

## Fix a problem

Find the message you see and click it.

<details>
<summary><b>Session is busy; cancel first</b></summary>

Kumi was still answering. Press **Stop** or wait for the end, then type your message again: a refused message doesn't go back in the box.

</details>

<details>
<summary><b>Waiting for Kumi</b></summary>

Kumi isn't running. Type `kumijay` in Terminal, or the command the panel shows. The panel connects by itself.

</details>

<details>
<summary><b>Kumi has stopped or restarted</b></summary>

You had words in the box when Kumi stopped, so the panel didn't reconnect: that would have cleared them. Copy them, make sure Kumi is running, and press **Open the panel again**. Emptying the box works too.

</details>

<details>
<summary><b>Kumi needs an AI service, or “not signed in”</b></summary>

Type this in Terminal, then press **I’ve signed in** in the panel:

```sh
~/KUMIJAY/target/release/kumi login
```

It asks for ChatGPT or an API key. For Claude, choose Anthropic and paste an API key from [platform.claude.com](https://platform.claude.com). Paste keys only there, never into a message.

</details>

<details>
<summary><b>Kumi's panel is already open</b></summary>

Another panel has Kumi: a second device, or a window behind Live. Close that one and this one connects by itself.

</details>

<details>
<summary><b>Kumi's panel is already on, so there is nothing more to start</b></summary>

You started a second Kumi. The first one still works, so go to Live and use it. To turn it off, press Ctrl+C in the Terminal window where it runs, or type `/panel stop` in Kumi's own screen.

</details>

<details>
<summary><b>Attach is off inside Live</b></summary>

The window for choosing a file can crash Live. To send a file, stop `kumijay`, open Kumi's own screen with `~/KUMIJAY/target/release/kumi` and drag the file in there.

</details>

<details>
<summary><b>Kumi is running. Stop it…</b></summary>

The install and update script won't replace a Kumi that is on. Press Ctrl+C in its Terminal window, then run the script again.

</details>

<details>
<summary><b>Rust is missing, or Apple's command line tools are missing</b></summary>

The script stops before it changes anything. Install Rust from [rustup.rs](https://rustup.rs), or run `xcode-select --install`, then run the script again.

</details>

<details>
<summary><b>A new model isn't in the list</b></summary>

The first time you open the list, it can be up to a week old. Close it and open it again.

</details>

<details>
<summary><b>Kumi answers, but can't see or change my Set</b></summary>

Kumi's bridge isn't in Live yet, or Live isn't using it. Do [step 2](#2-first-time-on-this-mac-connect-kumi-to-live): Kumi's setup does only what is still missing. If everything is there and it still doesn't connect, `~/KUMIJAY/target/release/kumi doctor` says how it stands. More in [Connect to Live](docs/en/KUMI_GUIDE.md#connect-to-live).

</details>

<details>
<summary><b>Packing the bridge failed: … No module named 'tomllib'</b></summary>

Your Python is too old, as Apple's own is. Install Python 3.11 or newer from [python.org](https://www.python.org/downloads), open a new Terminal window and do the step again.

</details>

<details>
<summary><b>Something else</b></summary>

Run `~/KUMIJAY/target/release/kumi doctor`: it checks the install, sign-in, bridge and DAW connection, and says what to fix. Still stuck? [Report it](#report-a-problem).

</details>

## Report a problem

1. Run `~/KUMIJAY/target/release/kumi report`. It writes a file, `kumi-report-…txt`, in your home folder. It takes out keys and tokens, and your account name.
2. Read the file. It can hold names from your last conversation and your Set.
3. [Open an issue](https://github.com/OpenClawLinda/kumijay/issues) here, say what you did and what you saw, and attach the file.

> [!WARNING]
> Never paste an API key, or anything from the `~/.kumi` folder, into an issue: everyone can read it. For a security problem, don't open an issue: [SECURITY.md](SECURITY.md) says how to report it privately.

## Questions

<details>
<summary><b>Do I need to know how to code?</b></summary>

No. You work with Kumi in plain words, typed or spoken (speaking works in Kumi's own screen, not in the panel). When a job needs code (Python in Live, Lua in REAPER and Renoise), Kumi writes and runs it itself.

</details>

<details>
<summary><b>Will it mess up my project?</b></summary>

Every change is listed in Kumi's history (“Tempo 120 → 124 BPM”), most with their own undo. In Live, each request is also one step in Live's own undo, and Kumi copies the last saved version of your Set before a large or destructive change. [How Kumi changes your project](docs/en/KUMI_CHANGES.md)

</details>

<details>
<summary><b>Which AI does it use, and what does it cost?</b></summary>

Kumi is free and open source (MIT). You choose the model:

- **ChatGPT plan:** sign in with your account; Kumi works within your plan's usage limits.
- **API key:** Anthropic (for Claude), OpenAI, Google Gemini, OpenRouter and [20 more](docs/en/KUMI_GUIDE.md#sign-in-and-choose-a-model), billed by the provider.
- **Local:** Ollama, LM Studio or any OpenAI-compatible server such as llama.cpp or vLLM, on hardware that can run a tool-calling model with a long context (Kumi asks for about 57k tokens).
- **Audio models:** each Mirelo create spends your Mirelo credits, separately from chat, with a per-job credit notice. An API key alone never enables paid use. Self-hosted models have their own hardware costs and licenses.

In Kumi's own screen, `/effort` shows how hard the model you chose can think, and sets it.

</details>

<details>
<summary><b>Does my audio leave my computer?</b></summary>

Kumi analyzes audio and indexes your library and music collection locally. Your chat model gets the measurements. When a `judge` goal requests a description, Kumi sends one mono excerpt of up to 15 seconds to the listening model at the start. This can be Gemini, OpenAI or a server you choose. Use `/slots listening off` to disable this. Requested generation, editing and MIDI conversion use the provider in `/audio`. Mirelo requires onboarding and permission for that task. Switch it **Off** and choose a server on your computer to keep media local. [Privacy](docs/en/KUMI_GUIDE.md#privacy-what-leaves-your-computer) covers the rest.

</details>

<details>
<summary><b>Which DAWs and computers?</b></summary>

Kumi itself supports:

- Ableton Live 12 on macOS 13+ or Windows 10/11
- REAPER 7+ on macOS, Windows or Linux
- Renoise 3.5+ on macOS, Windows or Linux

With more than one installed, setup asks which you work in; `/daw` switches later. KUMIJAY's panel in Live has only been tried on a Mac: see [Status](#status).

</details>

<details>
<summary><b>Can I use Kumi from Hermes Agent?</b></summary>

Yes, the original Kumi: it's also a [Hermes Agent](https://hermes-agent.nousresearch.com) plugin, and the plugin installs the original, not KUMIJAY. `hermes plugins install kumi` (on Hermes v0.22.7 and v0.23.0, see the guide) and `hermes plugins enable kumi`, then ask Hermes to set up Kumi for your DAW. Hermes stays your agent and asks before each change (unless its approvals are off), and Kumi keeps its HISTORY, with an undo while Kumi runs. See [Kumi for Hermes Agent](docs/en/HERMES.md).

</details>

[Guide](docs/en/KUMI_GUIDE.md) · [Commands, keys and screens](docs/en/KUMI_TUI.md) · [How Kumi changes your project](docs/en/KUMI_CHANGES.md) · [Changelog](CHANGELOG.md)

## Uninstall

1. Delete Kumi's devices from your tracks, save, and quit Live. Stop Kumi with Ctrl+C.
2. Move these to the Trash. In Finder, **Go → Go to Folder** opens each of them.

| What | Where |
| --- | --- |
| Kumi itself | `~/KUMIJAY` |
| Your conversations, settings and sign-ins. The original Kumi uses the same folder, so keep it if you have both, or if you may come back | `~/.kumi` |
| The bridge in Live | `~/Music/Ableton/User Library/Remote Scripts/AbletonMcpBridge` |
| The devices. Look inside first: devices Kumi built for you are here too | `~/Music/Ableton/User Library/Kumi` |
| Kumi's Live extension, if it's there | `~/Library/Application Support/Ableton/Extensions/kumi.kumi` and `~/Library/Application Support/Ableton/Extensions Data/kumi.kumi` |

3. Delete the line that starts with `alias kumijay=` from `~/.zshrc`. `open -e ~/.zshrc` opens that file.

If you moved Live's User Library, Live's **Settings → Library** shows where it is. Kumi's own `kumi uninstall` doesn't do this for a Kumi you built yourself.

## Status

**KUMIJAY**

| Where | State |
| --- | --- |
| Live 12 on an M3 Mac, 2026-12-29 | Checked with the build just before 1.0; 1.0 itself not yet. These worked: Open Kumi, choosing a model, sending a message and getting an answer, Attach's message, waiting after Ctrl+C, coming back by itself |
| Step 2 on a Mac that never had Kumi | Not tested yet |
| Panel on Windows | Not tested |
| REAPER, Renoise and Linux | Not tested with KUMIJAY's changes |

**The original Kumi it's built on**

- Kumi 1.24.92 is currently supported for Ableton Live 12.4.15b4 (beta) and above on macOS and Windows. You may run into issues on lower versions.
- 1.24.92 is tested with Live on macOS. On Windows, installing and updating are tested; using it with Live there is still new.
- REAPER 7.82 and Renoise 3.5.4 are tested on macOS. On Windows and Linux, CI tests putting Kumi's extension and tool in place and loading the extension; using them with REAPER and Renoise there is new.

## Development

To work on Kumi's code, see [DEVELOPMENT.md](DEVELOPMENT.md) and the [developer guide](docs/en/DEVELOPER_GUIDE.md). The panel's page is in [crates/kumi/ui](crates/kumi/ui/README.md).

## The original Kumi

KUMIJAY stands on [Kumi by user1303836](https://github.com/user1303836/kumi), and its whole history is in this repository. If you like what you see here, go and star the original.

<details>
<summary><b>Get the original instead</b></summary>

This installs the original Kumi from its own releases. It has no panel in Live and isn't KUMIJAY.

On a Mac or Linux:

```sh
curl -fsSL https://github.com/user1303836/kumi/releases/latest/download/install.sh | sh
```

On Windows, in PowerShell:

```powershell
irm https://github.com/user1303836/kumi/releases/latest/download/install.ps1 | iex
```

Follow Kumi's guided setup. Next time, open a terminal, type `kumi` and open your DAW. The original also has a [Discord](https://discord.gg/F3js89Rcxf) and a [video of Kumi at work](https://github.com/user-attachments/assets/f53fe0be-c9a9-476e-a1d5-efe3dc429526).

</details>

## License

[MIT](LICENSE.md), as the original; the parts from other people's work, and the models Kumi fetches, are in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md). Ableton Live is a trademark of Ableton AG; Kumi and KUMIJAY are not affiliated with, associated with, sponsored by or endorsed by Ableton, Anthropic, OpenAI, Cockos (REAPER), Renoise or the makers of the plug-ins it works with; product names only identify compatible software.