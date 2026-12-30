# The Kumi panel

The face of Kumi inside Live, and the page `kumi serve --ui` serves. It is plain TypeScript
bundled with esbuild: no framework, no runtime dependency, and nothing fetched from outside
`127.0.0.1:<port>` — no CDN, no font, no icon, no analytics.

The device shows this page in a `jweb` object. It opens `$KUMI_HOME/panel.html`, which each run of
the server writes to send it on to that run's address.
At 360px wide it is a device strip; at 720px it is a page. Live shows a device only 169px tall: see
"Short faces" below.

## The four regions

1. **Header** — the title `Kumi`, the FOCUS (`track · Drum bus`, or `no focus`), the model (below), and the server dot
   with its word: `connecting`, `connected`, `server not running`, `token stale`, `open elsewhere`, `link lost`.
2. **Thread** — what you asked and what Kumi said, with the assistant's text accumulating as
   `text.delta` frames arrive.
3. **Action rows** — one row per action, from `action.started` to `action.done`. A row offers
   **Undo** only when its action said `"undoable": true`, and the button sends
   `{"type":"undo","change":…}` with the change id that action carried. An action that cannot be
   undone never gets an invented change id.
4. **Composer** — the text box, **Attach** (images and files, sent inline as base64), and
   a **Mic** that is disabled with the tooltip `voice arrives with the panel` until the voice stack is exposed.

## The model

The button in the header names the model in use, and opens the list under it. The list is the page's own HTML, never a
`<select>`, whose menu is the system's on macOS and would open inside Live's process (`src/inside.ts`).

- `{"type":"models"}` asks for the list, and `"refresh":true` reads the sign-ins again. The answer comes as each service
  gives its own, the last with `"done":true`: the services signed in to and the model servers that run, each `reading`,
  `listed`, `refused` or `unread`.
- Only the models in use or not marked `older` show at first. The rest are behind **Show older models**, and a box to
  find one comes with more than eight.
- `{"type":"model","model":"<id>"}` chooses one. It is in use once `model` says so, which also comes when the model was
  changed in Kumi's own screen. `model.failed` says why it wasn't, and the one before stays.
- The arrows, Home, End, Enter and Esc work in the list. `/model` sent as a message opens it.
- Signed in to nothing, the thread shows the command that signs this very Kumi in (`login` in `ready`), and
  **I’ve signed in** asks again.
- What Kumi says of its own names `/model` and `/login`, which the panel hasn't got: the server puts the list or that
  command in their place (`panel_words` in `src/serve/ui/models.rs`).

## What Kumi writes

Models answer in markdown. `src/markdown.ts` reads the small part they use — paragraphs, headings, rules,
lists, tables, code blocks, bold, italic and code — into a tree of a few tags, and `src/draw.ts` puts it on
the page with `createElement` and text nodes, never as HTML. A link is its words and its address, with nothing
to press. What it doesn't know stays as it was written, and so does what you typed.

- While an answer is written, what it ends in is shown as what it is becoming: a table from its first row,
  bold before its end arrives.
- Only what changed is drawn, once a frame: a selected word stays selected, and a table stays where it was
  scrolled to. A table wider than the panel scrolls in its own box.
- The thread stays at the newest text, unless you scrolled up to read.
- An answer comes from a model and may quote anything in a project: it is read in one pass, with a limit on
  what is inside what.

## Short faces

Under 320px tall, which every device in Live is, the panel has a layout of its own (the last block of
`style.css`; `src/face.ts` has the same limit). The page itself never scrolls:

- The header is slim, and who is speaking stands on the first line of what they say.
- The thread takes what is left, two lines at least, scrolls by itself and stays at the newest text,
  unless you scrolled up to read.
- The action rows show about one at a time, the newest first; the rest scroll.
- The composer is one row, always in view: the text box (up to two lines as you type, one with files attached), **Attach**,
  and **Send**, or **Stop** while an answer runs.
- The list of models takes everything under the header.
- Left out: the **Mic**, the heading above the action rows, and **Send**
  while **Stop** shows (Enter still sends).

## States that exist on screen

- `connecting` — before the link answers.
- `server not running` — the exact command to type, `kumi --panel`, in a copyable line. The panel
  probes `GET /health` first, so a server that isn't there is never confused with one that said no.
- `link lost` — the panel looks for Kumi at the same address for about four seconds, and goes on where it
  was if it finds it.
- After that a panel in a device reads its page again, which waits (below). It stays while
  the text box or the files hold something that wasn't sent, says so, and offers the way back. A prompt
  counts as that until something comes back for it: when the link closes first, its text and files are put
  back. Where the browser won't read it again, it says to press **Reload** on Kumi Panel, or to put Kumi Panel
  Strip, which has no such button, on the track again.
- `open elsewhere` — Kumi serves one panel at a time, and another device or window has it. The panel says
  so and asks again every two seconds, so it connects by itself once that one closes. A browser hides why
  an upgrade was refused (409), so `GET /health` says it: `{"ok":true,"busy":true}`. While another panel
  asks, the server checks at once that the one holding the session is still there, and lets go of one that
  says nothing for five seconds.
- `cancelled` — after **Stop**; the half answer is kept in the thread and running actions read
  `cancelled`.
- `error` — with the kind the server sent (`auth`, `network`, `internal`) beside it.
- An empty thread, which says what to do instead of showing a blank strip.

## The device's page

The device opens a file, `$KUMI_HOME/panel.html` (`src/serve/ui/waiting.html`), so it has a page whether or
not Kumi runs. `kumi panel device` leaves it there (also in place of a killed Kumi's), and so does a Kumi that
stops: it says **Waiting for Kumi**, reads itself again every two seconds, and carries no address or token.
While Kumi serves the panel, the page has the panel in it (`dist/device.html`) and names this run's address
and token. It looks for that run first, by a picture only that run serves, at a name and of a size made for
it, so it never takes another program on a dead Kumi's port for Kumi, and then shows the panel on itself.

The device's browser never goes to Kumi's own address. Once Kumi is gone a browser shows an error page of its
own there, and nothing of ours runs on that to come back: it did so when Kumi stopped while the panel was
opening, when the page was reloaded, and when Live made its window again. A file is there whatever runs.

A file has no cookie and can't read a server's answers, so there the picture also says, by its height,
whether another panel is open, and the socket is asked for with the token. A browser gives such a page the
origin `null`, as it gives any page in a sandboxed frame: the server lets that in to `/ws` alone, only with
the token in the address, and takes no notice of a cookie. The page's policy runs its own two scripts by
their hashes and reaches this run's port and nothing else, so it can't read another file either. Any file on
the computer can show this one in a frame, though, and lay its own words over the buttons: inside another page
it looks for no Kumi and only waits. The devices open it as their browser's whole page.

One Kumi serves the panel of a home at a time: it holds the system's lock on `$KUMI_HOME/panel.lock` for as
long as it does, so two started together can't both, and one that was killed leaves nothing in the way.

## Build, test

```sh
npm install      # esbuild and typescript, build-time only; node_modules is not committed
npm run build    # dist/ — the page the server serves
npm test         # node --test, through a FakeTransport: no socket, no browser
npm run typecheck
```

`dist/` is committed beside its SHA-256, so a review can tell the built page apart from a rebuild
that changed it. `dist/device.html` is the same panel inside the device's page. `dist/index.html` is served at `/`, and everything under `dist/assets/` at
`/assets/*`.

## `?mock=1`

Open the page with `?mock=1` to run it with no server at all: a scripted `FakeTransport` plays
`ready`, two `text.delta`s, `action.started`, `action.done` (undoable) and `turn.done`. Anything you
send is recorded and answered by a second short script, so **Send**, **Stop** and **Undo** all show
their faces. This is how the panel is inspected, and how it can be looked at on a machine with no
Kumi running.

## Layout

```text
index.html, style.css      the page and its stylesheet (sources)
src/main.ts                wiring: refs, gestures, mock, attachments
src/transport.ts           the WebSocket (with the /health probe) and FakeTransport
src/state.ts               the state machine: reduce() and the transport binding
src/return.ts              the way back to the device's page once Kumi is gone
src/models.ts              the models: what the list shows, and what is said of a switch
src/menu.ts                the model in the header and the list under it, by mouse and by keyboard
src/inside.ts              in Live: nothing that opens a window, a menu or a question of the system's
src/press.ts               a double-click on Send isn't a press of Stop, nor the other way round
src/render.ts              state to pixels, textContent only
src/markdown.ts            what Kumi writes, as a tree of a few tags
src/draw.ts                that tree on the page, changing only what changed
src/face.ts                what a short face (a device in Live) does differently
test/panel.test.mjs        the state machine through FakeTransport
test/models.test.mjs       the model in the header and its list, on test/page.mjs's page of plain objects
test/short-face.test.mjs   the short face: what it does, on test/page.mjs's page of plain objects, and what
                           its stylesheet asks for; where things land needs a browser, so nothing here tests it
dist/                      built: index.html, assets/app.js (+ .sha256), assets/style.css
```

## Not here yet

- **Voice.** The mic is deliberately disabled, with the tooltip the contract asks for.
- **Choosing the effort.** The wire has no frame for it: it is set with `/effort` in Kumi's own screen.
