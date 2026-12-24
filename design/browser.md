# The browser: `lurq_browser` and `lurq_browser_engine`

Pages of the browser engine the system has, in an app built on lurq: in its layout, in a window, or with no window,
driven by a person and an agent at once. Windows alone (WebView2); elsewhere the crates are empty. For who takes it there
is a guide, `docs/src/content/docs/browser.md`, and a page of the gallery, `/engine/web-view`. The decisions are in
[decisions.md](decisions.md), 2026-12-23.

## What it is made of

```text
  the app            asks, answers, decides
    │
  lurq_browser       Browser · WebPage (signals) · WebView and what is drawn over it · agent tools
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
4. **What a page wants is a `Request`.** The app answers from any thread, at once or later. Unanswered it is refused. What
   the app leaves (`on_request` gives it back) `lurq_browser` draws over the page, where a view shows it: menus, lists,
   pickers, dialogs, questions. The engine draws nothing, and does for the rest what is safe (`Request::by_default`).
5. **`Rules` remember, and the app asks.** A right (the camera, a download, an agent's tool) of a site is allowed or not
   for once, for this run, or always. They answer what is decided; what is not, they give back as one question,
   however many times the page asks meanwhile. The app keeps the lasting ones where it keeps its settings. The engine
   says nothing to a person; the words over a page are of lurq's locale (`Locale::web`).
6. **An agent has no way of its own.** Its tools are calls an app can make, each of a right the app gives, in the pages
   the app put on its `Desk`. The tools are the desk's; MCP only serves them.

### Answers and threads

- The browser has one thread, and every COM object of WebView2 is used there. A call from any other thread is sent to it
  and gives a `Pending`: a future of no runtime's, which may be waited for (`wait`) or given what to do (`then`).
- Waiting on the browser's own thread, in a handler, would never end: it is an error at once (`Error::OwnThread`).
- An answer always comes: a page that ends answers what it owes with `Error::Gone`, and one that crashes with
  `Error::Crashed`. WebView2 says nothing of what a dead process was asked, so each call is kept in `win/asked.rs` until
  it is answered.

### A page's life

- **`Plan` outlives the page.** It is what the page is made of and made again of (`win/plan.rs`): its options, where it
  is, the hidden window, the visual its frames are captured from. `Hosted` is the page in one browser, and falls with it.
- What is asked while a page is being made, or brought back, waits in its state (`Opening`). Of one that lies (`Down`) it
  is refused at once.
- A page that crashed is reloaded in its own view, with its history. Where the browser fell a new view is made, and the
  history is lost, as a temporary profile's data is.
- WebView2 says that a page hangs only where a person's input waits for it. So whatever takes a page away first has it
  answer, and ends its script where it does not in half a second (`Hosted::free`).
- Who shows a page says whether it is seen, with its size (`FrameSink::size`). A window minimized, hidden or on another
  desktop is told by Windows (`win/shown.rs`).

### What is safe by default

A temporary profile. No permission, no download. No scripts, cookies or storage for an agent. No journal, for it holds
what a page says. No DevTools port. A cookie's value and a snapshot are never in a `Debug`.

### What a page opens

- **Lists and pickers are taken by a script in a world of its own** (`win/fields.js`), which the page's scripts do not see.
  It lets the page have the event first, for a page may draw a list itself, and then keeps the browser from opening its
  own. `showPicker()` alone is replaced in the page's world (`win/pickers.js`).
- The script is heard through a binding made for each frame. One for all to come would need `Runtime.enable`, which keeps
  what a page writes to its console and which a page can tell.
- Where a field is, the DevTools protocol says and not the script: a frame of another site is a session of its own, and
  where it stands is asked of the one around it.
- The browser shows a `<datalist>` wherever a field has one, so a field has none while it is typed in.
- A press on the field closes what it opened. It is taken over the field, for the page would open it again.
- What is drawn (`crates/lurq_browser/src/over/`) is beside the page in the tree, on top of it in a `Stack`: in a row a
  press on it went to the page too. What closes unanswered is refused there
  and then, not when its component is let go of, or the page's scripts would stand still meanwhile.
- Nobody can answer for a page in no view, so there all is refused at once. Only the dialogs of its scripts wait, where
  an agent has the page on its desk and may answer them.

### An agent at its desk

- **An act is watched, done, and answered once the page settled** (`win/settling.rs`): no request that began since is under
  way, nothing loads, and the document stands still for a while. The document is asked in the world of `win/fields.js`, so
  the page sees nothing of it. A page that changes all the time (a clock) counts as settled after a second and a half.
- What holds the page ends the wait: a dialog, a script that never ends. No act waits for what cannot come, and none is
  owed an answer for ever.
- **A person's hand is known by the view**, which their presses, keys and fingers go through; the agent's go through the
  DevTools protocol. So the agent needs to be told nothing, and neither do they.
- `AtWork` is who works in the page. The agent never takes it from a person: it turns only what is nobody's
  (`Hands::turn`).
- **The desk keeps open only the pages the agent opened**, until it closes them or the app takes them. The app's own are
  held weakly.
- A page read is its accessibility tree, in the order of the page (`agent/outline.rs`), and that of its frames.

### What reads the screen

- **The browser tells its page itself**, and better than lurq could tell it again: the text, the caret, tables, the focus.
  `win/spoken.rs` only puts that where the page is seen.
- Two windows answer UI Automation: one of a pixel in the app's window (`InWindow`, made by the view on the window's
  thread), and the page's `Seat`, which the browser hangs from. Each names the other: the place says that the seat is
  within it (`ProviderOptions_OverrideProvider`), the seat that its parent is the place. The browser's windows in the
  seat UI Automation finds by itself.
- The two must agree in both directions. Where only one said so, all the desktop was found in the app's window.
- They are never made parent and child: Windows joins the input of two threads whose windows are, so a browser that hangs
  would hang the app, and the app's window would take the page with it as it closes.
- The seat goes where the page goes, at each move of the window (`win/shown.rs`), for the browser counts from it.
- lurq's own elements over the page (its dialogs, its lists) are told by lurq's accessibility, not by this.

### The platform's border

Public types name nothing of WebView2. `Frame` is the exception: how a texture is shared is the system's. `win/` is the
only module that names WebView2; another system is a module beside it with the same functions, behind `cfg`.

### To be ready for production

| Stage | What | State |
| --- | --- | --- |
| 1 | Pages, frames without a copy, input, profiles, options, requests to navigate, for a permission, a download | built |
| 2 | `Pending`, `ProfileData` (cookies, storage, clearing, snapshot), `Journal`, `Rules`, the agent's tools of them | built |
| 3 | All a page asks: a window that knows its opener, `alert` and its kin, files, a sign-in of HTTP, a bad certificate, another app | built |
| 4 | The page's place on the screen, an input method; touch, a pen, dragged files; the menu | built |
| 5 | Its life: a page's process that crashed, the browser's that did, pages nobody sees asleep, limits | built |
| 5½ | All a page opens drawn by lurq: lists, suggestions, pickers, dialogs, sign-ins, rights, a crash | built |
| 6 | An agent on many pages, a person who takes over, waiting for the page to settle | built |
| 7 | Accessibility: a page is found by what reads the screen, in the window that shows it | built |
| 8 | Release: a workflow on Windows, a page of the docs, a page of the gallery; the crates published | built |

macOS comes after: it has no engine of the system's that gives its frames.

### Its releases

The crates have lurq's version and go out with each release of lurq, after it (`publish-crates.yml`), first with 0.87.0.
The commit that raises the version raises it in both manifests, in what `lurq_browser` needs (`lurq`,
`lurq_browser_engine`), in `docs/src/content/docs/browser.md` and in `crates/lurq_browser/README.md`.

`lurq-browser.yml` runs with that pull request. Its job `pages` runs a real browser on a machine with no graphics card and
does not fail the run. It was not green yet: in its third run one test of 119 failed,
`a_page_outlives_the_process_that_draws_it`, which is under the known gaps. Once it passes, take `continue-on-error` out.

## Layout

- `crates/lurq_browser_engine`: the browser with no lurq in it. What an app sees: `page.rs`, `data.rs`, `journal.rs`,
  `request.rs`, `rules.rs`, `pending.rs`, `site.rs`, `input.rs`. What does it on Windows: `win/mod.rs` (its thread),
  `win/hosted.rs` (a page there), `win/hand.rs` (the pointer, fingers, a pen, what is dragged), `win/seat.rs` (where the
  page is on the screen), `win/plan.rs` (what a page is made again of), `win/alive.rs` (it falls, comes back, hides,
  sleeps), `win/asked.rs` (what is owed an answer), `win/capture.rs` (its frames),
  `win/wants.rs` (dialogs, files, sign-ins, the menu), `win/fields.rs` (lists and pickers),
  `win/settling.rs` (when an act is over), `win/spoken.rs` (a page for what reads the screen),
  `win/requests.rs` (the other requests), `win/profile.rs`, `win/data.rs`, `win/journal.rs`.
- `crates/lurq_browser`: `Browser`, `WebPage`, the `WebView` component, `over/` (what is drawn over it), `hands.rs` (who works
  in a page), `agent/` (`desk.rs` its pages and calls, `tools.rs` what it is told of them, `acts.rs`, `reads.rs`, `signs.rs`,
  and `mcp.rs` with the feature `mcp`). `examples/browser.rs` is a small browser.

## Commands

They are outside the default members: only what names them builds them.

```powershell
cargo test -p lurq_browser_engine
cargo test -p lurq_browser_engine --test page -- --test-threads=1 --nocapture   # prints latency and frame rate
cargo test -p lurq_browser --features mcp
cargo clippy -p lurq_browser -p lurq_browser_engine --features lurq_browser/mcp --all-targets
cargo run -p lurq_browser --features mcp --example browser -- https://example.com --mcp --away
```

The tests need WebView2 and a graphics card, and no window of theirs is seen: those that need one have it past every
monitor. The one of the system's own list is ignored, for it shows it. No workflow runs them. `--away` puts the example's
window past every monitor and gives it no focus, so that the person's own mouse and keys do not reach it: use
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
  menu unanswered ends the whole process**, and so does one closed while the refusal is still under way: a turn of the
  loop was not enough on a busy machine, one time of ten. What a page still asks is refused, the page is asked something
  that the browser answers in order, and it is closed after (`once_told`).
- **What is unanswered is refused, never only let go of** (`kept::let_go`). WebView2 left to itself saves the file among
  the person's downloads, or opens a dialog of its own.
- **Nothing of WebView2's is let go of as the thread ends** (`turns::end`): a page held by a timer then took the whole
  process with it.
- **A browser is not started in a folder before the last one there is over** (`wait_for_the_last`): it would be the same
  one, with the temporary profiles in it. Two programs of one folder share them still.
- **Places are in physical pixels of the page**, as the frame is: `Input`, `MenuFor::at`, `Page::caret`. WebView2 and the
  DevTools protocol speak in pixels of the scale of 1, so each is converted where it is met. A test of a place is made at
  150%, where the two differ.
- **A drag is told one event at a time.** The browser looks for what is under each apart, so a drop sent at once may come
  before what it drops has entered, and nothing is dropped.
- **`WebView` takes a key only with the focus in it** (`KeyboardEvent::focus_within`): lurq tells every element of every
  key. What is shown over the page is beside it in the tree and not in it, or its keys and presses would
  go on to the page.
- **What is not `Send` stays on the browser's thread** and is held from others by its number (`Kept`).
- **A person's press is a press.** WebView2 takes no script's word for one (`userGesture` of the DevTools protocol): a
  window by a person, the full screen. A test presses with `Page::input`, again until something comes of it: a page just
  begun takes a moment to be led the pointer.
- **The person's cursor is never moved.** `SendPointerInput` of WebView2 takes the system's cursor to where the finger is:
  the tests of touch pulled Ivan's mouse to (100, 100) while he worked (2026-12-24). Fingers and a pen go through the
  DevTools protocol, which does not, and the test of them fails where the cursor follows.
- **A page that is told it has the focus is never hidden.** `Emulation.setFocusEmulationEnabled` keeps it drawing, so it
  is taken off before `SetIsVisible(false)`.
- **The browser is never given a folder it cannot write to.** It tells of that in a window of its own and not to the app,
  so the folder is tried first (`is_writable`).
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

- The browser still draws the tip of a `title` in a window of its own.
- What is chosen in a list is told to the page by a script, so its `input` and `change` are not trusted events
  (`isTrusted`). A color is given once its picker is closed, not as it is dragged.
- A line between the options of a `<select>` (`<hr>`) is told to the app and not drawn. A `<select>` in a closed shadow
  tree opens the browser's own list.
- A pen that hovers is told as a mouse, and its tilt is not told at all.
- An input method is tried through lurq's own events and not with one of the system's by hand.
- What is dragged out of a page to another program goes nowhere: a drag stays in the page.
- `showOpenFilePicker`, `print()` and a client's certificate still open windows of the system's: WebView2 and the DevTools
  protocol have no way to take them, or none is used yet.
- That an address of another app is opened once allowed (`ShellExecuteW`) is held by no test, for it would open one.
- lurq's own accessibility is not merged (`feat/accessibility`), so what lurq draws over a page, an `alert` among it, is
  not told yet. Neither is that the focus came to a page from the app's own controls, until it moves in the page: a page
  believes that it has the focus always.
- What is under the pointer or a finger is lurq's window for what reads the screen, not the page's element there
  (`ElementFromPoint`).
- A page was read by a client of UI Automation, and not yet heard with Narrator or NVDA. The browser's window is of
  another program, and NVDA leaves out what is not in the window in front: it is to be tried.
- A page asleep gives its memory back only where Windows needs it. None is closed to be loaded anew when it is wanted.
- A frame of another site that hangs is not told of: WebView2 speaks of the page's own process.
- An agent does not read a frame of another site: it has a session of its own. It presses there by the picture (`x`, `y`)
  and types where the caret is.
- An agent drags nothing, and gives a page no file.
- Where every process of the browser but its own ends at once, a page loaded again was seen to load for ever, on GitHub's
  machine in two runs of three; never here. It is not traced. `reload` is a person's way out.
- Windows 10 was never tried. The capture of a visual is there since its version 1903.
- macOS is not begun: it has no WebView2.
