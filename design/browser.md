# The browser: `lurq_browser` and `lurq_browser_engine`

Pages of the browser engine the system has, in an app built on lurq: in its layout, in a window, or with no window,
driven by a person and an agent at once. Windows alone (WebView2); elsewhere the crates are empty. The decisions are in
[decisions.md](decisions.md), 2026-12-23.

## What it is made of

```text
  the app            asks, answers, decides
    │
  lurq_browser       Browser · WebPage (signals) · WebView · agent tools
    │
  lurq_browser_engine
    │   Page          a page: goes, is driven, tells
    │   ProfileData   cookies, storage, clearing, a snapshot
    │   Journal       what happened in a page: console, errors, network
    │   Request       what a page wants of the app
    │   Rules         what was decided for a site, and for how long
    │   Pending       every answer that comes later
    │
  win/               WebView2, and nothing of it outside
```

1. **A page lives by itself, and a window only shows it.** It may be shown in a layout, moved to another window with no
   reload, or have no window at all. It ends with its last clone.
2. **Data is the profile's, not a page's.** Cookies and storage are read and changed with no page open
   (`Browser::data(&profile)`). A site's storage is read in an empty document of that site that asks nothing of the
   network, so neither the site's scripts nor a page of it that is open can answer in its place.
3. **What happens is written down, not only told.** A `Journal` keeps the last entries by number. "What happened since"
   is one call, which no one has to have listened for; a listener may be added beside it. What was dropped for room is
   counted.
4. **What a page wants is a `Request`.** The app answers from any thread, at once or later. Unanswered it is refused.
5. **`Rules` remember, and the app asks.** A right (the camera, a download, an agent's tool) of a site is allowed or not
   for once, for this run, or always. They answer what is decided; what is not, they hand to the app as one question,
   however many times the page asks meanwhile. The app keeps the lasting ones where it keeps its settings. The words of
   the question are the app's: the crates say nothing to a person.
6. **An agent has no way of its own.** Its tools are calls an app can make, each of a right the app gives.

### Answers and threads

- The browser has one thread, and every COM object of WebView2 is used there. A call from any other thread is sent to it
  and gives a `Pending`: a future of no runtime's, which may be waited for (`wait`) or given what to do (`then`).
- Waiting on the browser's own thread, in a handler, would never end: it is an error at once (`Error::OwnThread`).
- An answer always comes: a page that ends answers what it owes with `Error::Gone`.

### What is safe by default

A temporary profile. No permission, no download. No scripts, cookies or storage for an agent. No journal, for it holds
what a page says. No DevTools port. A cookie's value and a snapshot are never in a `Debug`.

### The platform's border

Public types name nothing of WebView2. `Frame` is the exception: how a texture is shared is the system's. `win/` is the
only module that names WebView2; another system is a module beside it with the same functions, behind `cfg`.

### To be ready for production

| Stage | What | State |
| --- | --- | --- |
| 1 | Pages, frames without a copy, input, profiles, options, requests to navigate, for a permission, a download | built |
| 2 | `Pending`, `ProfileData` (cookies, storage, clearing, snapshot), `Journal`, `Rules`, the agent's tools of them | built |
| 3 | All a page asks: a window that knows its opener, `alert` and its kin, files, a sign-in of HTTP, a bad certificate, another app | built |
| 4 | The page's place on the screen: a `<select>`'s list, a date picker, an input method; touch, a pen, dragged files; the menu | built |
| 5 | Its life: a page's process that crashed, the browser's that did, pages nobody sees asleep, limits | |
| 6 | An agent on many pages, a person who takes over, waiting for the page to settle | |
| 7 | Accessibility | |
| 8 | Release: a workflow on Windows, a page of the docs, a page of the gallery, the crates published | |

macOS comes after: it has no engine of the system's that gives its frames.

## Layout

- `crates/lurq_browser_engine`: the browser with no lurq in it. What an app sees: `page.rs`, `data.rs`, `journal.rs`,
  `request.rs`, `rules.rs`, `pending.rs`, `site.rs`, `input.rs`. What does it on Windows: `win/mod.rs` (its thread),
  `win/hosted.rs` (a page there), `win/hand.rs` (the pointer, fingers, a pen, what is dragged), `win/seat.rs` (where the
  page is on the screen), `win/capture.rs` (its frames), `win/wants.rs` (dialogs, files, sign-ins, the menu),
  `win/requests.rs` (the other requests), `win/profile.rs`, `win/data.rs`, `win/journal.rs`.
- `crates/lurq_browser`: `Browser`, `WebPage`, the `WebView` component and its `PageMenu`; `agent.rs` (feature `mcp`) has
  the tools for an agent. `examples/browser.rs` is a small browser.

## Commands

They are outside the default members: only what names them builds them.

```powershell
cargo test -p lurq_browser_engine
cargo test -p lurq_browser_engine --test page -- --test-threads=1 --nocapture   # prints latency and frame rate
cargo test -p lurq_browser --features mcp
cargo clippy -p lurq_browser -p lurq_browser_engine --features lurq_browser/mcp --all-targets
cargo run -p lurq_browser --features mcp --example browser -- https://example.com --mcp --away
```

The tests need WebView2 and a graphics card, and open no window of their own; that of a `<select>` has the system's list
on the screen for a moment. No workflow runs them. `--away` puts the
example's window past every monitor and gives it no focus, so that the person's own mouse and keys do not reach it: use
it in every run that is not theirs.

## Rules

- **No browser is shipped or downloaded.** No CEF. The engine is what the machine has.
- **A frame is never copied**, not through the CPU and not on the card. lurq draws from the texture Windows captured the
  page into (`WebPage::frames_way` says `Card`), and holds it by its `Lease` until it is drawn. Only tests read pixels
  back.
- **COM objects of WebView2 stay on the browser's thread.** From elsewhere, go through `Page::with`. Handlers run on
  that thread and must not block it.
- **A controller is never closed in a call of its own handlers**: the program goes down with an access violation. It is
  closed on the next turn of the loop (`close_later`).
- **A profile in use has a page open**, an empty one once the app's own are closed (`anchor`): with its last page WebView2
  forgets a temporary profile, and the session's cookies of a kept one. The browser ends after every page being made is
  made and closed, or its process would live on with the data. Each test fails where the browser keeps its folder after it.
- **A deferral is always completed** (`Later`): the page's scripts stand still until a window or a dialog is answered. What
  waits for it is let go of with the answer, with a page that was not made, and with the browser. **A page closed with its
  menu unanswered ends the whole process**, so what a page still asks is refused a turn of the loop before it is closed
  (`kept::let_go`).
- **Places are in physical pixels of the page**, as the frame is: `Input`, `MenuFor::at`, `Page::caret`. WebView2 and the
  DevTools protocol speak in pixels of the scale of 1, so each is converted where it is met. A test of a place is made at
  150%, where the two differ.
- **A drag is told one event at a time.** The browser looks for what is under each apart, so a drop sent at once may come
  before what it drops has entered, and nothing is dropped.
- **`WebView` takes a key only with the focus in it** (`KeyboardEvent::focus_within`): lurq tells every element of every
  key. What the app shows over the page (`PageMenu`) is beside it in the tree and not in it, or its keys and presses would
  go on to the page.
- **What is not `Send` stays on the browser's thread** and is held from others by its number (`Kept`).
- **A person's press is a press.** WebView2 takes no script's word for one (`userGesture` of the DevTools protocol): a
  window by a person, the full screen. A test presses with `Page::input`, again until something comes of it: a page just
  begun takes a moment to be led the pointer.
- **The person's cursor is never moved.** `SendPointerInput` of WebView2 takes the system's cursor to where the finger is:
  the tests of touch pulled Ivan's mouse to (100, 100) while he worked (2026-12-24). Fingers and a pen go through the
  DevTools protocol, which does not, and the test of them fails where the cursor follows.
- **No DevTools port by default.** Agents go through `WebPage::cdp`. A port opens the browser to every program on the
  machine, so only the app's own switches may ask for one.
- **This is a library: it gives the means, and the app decides.** Nothing an app may want otherwise is fixed in the code:
  it is a field of `EngineOptions`, `PageOptions` or `AgentOptions` with a default, or a `Request` the app answers. A
  default is the safe one: a temporary profile, no permission, no download, no scripts for an agent.
- **How many profiles there are and what each is for is the app's** (`Profile::kept`, `Profile::temporary`). None is the
  person's Edge or Chrome. Tests and hand runs use a temporary one.
- **What reads sign-ins is a right of its own.** The tools of cookies, storage, scripts and CDP are of `agent::FULL`,
  apart from the others (`agent::SCOPE`). A cookie's value is in no `Debug`, and the log tool gives no query.
- **`engine` does not depend on lurq.** The two meet at `FrameSink`.
- **State of a page is in `Signal::new`**, owned by no component, so only what reads it renders. Compare before `set`.
- **A file is 600 lines at most.** One that outgrows it is split by what its parts do.
- **Few comments.** Only what the code cannot say: why, a quirk of WebView2 or Windows, a limit the caller must know.
  One short line. Never a comment that repeats a name.
- `crates/lurq_browser/README.md` is for who takes the library: `cargo test -p lurq_browser --features mcp --doc`
  compiles its code.

## Known gaps

- The hidden window that keeps the page's place is moved at the next input, so a list that is open while the app's window
  is dragged stays behind until then. Where the focus leaves the page it is closed.
- A pen that hovers is told as a mouse, and its tilt is not told at all.
- An input method is tried through lurq's own events and not with one of the system's by hand.
- What is dragged out of a page to another program goes nowhere: a drag stays in the page.
- `showOpenFilePicker`, `print()` and a client's certificate still open windows of the system's: WebView2 and the DevTools
  protocol have no way to take them, or none is used yet.
- That an address of another app is opened once allowed (`ShellExecuteW`) is held by no test, for it would open one.
- The page is not in lurq's accessibility tree.
- macOS is not begun: it has no WebView2.
