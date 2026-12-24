# Decisions

What was decided about lurq, by whom and why, newest first. A decision is written here the day it is taken, before
the work on it starts, so that the work, its review and a later session read the same thing. The design system's
first decisions (D1–D13: where components live, palette roles, recipes, breakpoints) are in
[design-system-plan.md](design-system-plan.md#3-decisions) and are not repeated; a decision here that changes one of
them says so. Decisions about phones and tablets are in [mobile-decisions.md](mobile-decisions.md).

Each entry: **the question**, **the decision**, **why**, and its **state** (decided, in work on a branch, built,
dropped). When a decision is replaced, the old entry stays and says what replaced it.

## 2026-12-24

### `lurq_browser` is released with the next lurq, and a merge alone publishes nothing

- **Question.** The eighth stage of [browser.md](browser.md). `publish-crates.yml` publishes each crate it names whose
  version crates.io has not, at every push to `master`. `lurq_browser` is built on what lurq has gained on the same
  branch, so against the lurq that is out (0.86.0) it does not compile, and a merge would fail there.
- **Decision (Ivan, 2026-12-24: "Етап 8: реліз"; Claude chose the forms).**
  - `lurq_browser_engine` and `lurq_browser` have lurq's version, as `lurq_js` has, and are published after lurq in the
    same run.
  - The workflow names them now, and skips a crate whose manifest says `publish = false`. Both say it until the release:
    its commit takes the two lines out with the version raised. So merging the branch publishes nothing, and nothing has
    to be remembered but that.
  - They are for Windows and are published from Linux, which would check two empty crates: the workflow checks them for
    `x86_64-pc-windows-msvc` first. docs.rs builds them for the same target.
  - `lurq-browser.yml` checks them on Windows, when the other crates' checks run: with a release, on `master`, and by
    hand. The tests over a real browser are a job of their own that does not fail the run until it was seen to pass on
    GitHub's machines, which have no graphics card.
  - The gallery has the page on Windows; elsewhere the page says that there is no browser there yet.
- **The release (Ivan, 2026-12-25: "давай вмержимо і підготуємо новий реліз", "нам треба браузер на крейтс іо релізити
  теж").** It is 0.87.0, for lurq gained features since 0.86.0, and both crates go out with it.
- **State.** Merged (#438). They are published as the release's pull request is merged.

### What reads the screen finds a page where it is shown, in the browser's own words

- **Question.** The seventh stage of [browser.md](browser.md). A page is drawn by lurq as a picture, so what reads the
  screen to a person (Narrator, NVDA) finds nothing in the app's window.
- **Measured first (WebView2 159).** The browser tells UI Automation all of the page by itself, with its text, its
  headings and its fields, but in a window of its own at the corner of the desktop: apart from the app's window, and
  where nothing is drawn. The provider WebView2 gives an app for its own tree
  (`ICoreWebView2CompositionController2::AutomationProvider`) names that window and nothing else, and knows no way up.
- **Decision (Ivan: "Так, далі"; Claude chose the forms).** The page stands in the tree of the window that shows it, as
  the browser tells it. It is not told again through lurq: a second telling of a document, its text and its caret would
  be worse than the browser's and late.
  - A view puts a window of one pixel into the app's, whose only work is to answer for the page. No input and no drawing
    touches it.
  - The window the browser hangs from (`Seat`) stays the browser thread's own, and says that its parent is the view's.
    Made a child of the app's window it would do the same with less code, but Windows ties the input of the two threads
    together then, so a browser that hangs would hang the app, and a window closed would end its pages.
  - Where the page is on the screen is told at each move, not only before input.
- **Apart from lurq's own accessibility**, which is on `feat/accessibility` and not merged: this needs nothing of it, and
  stands beside it once it is.
- **State.** Built on `feat/browser`, held by `crates/lurq_browser/tests/spoken.rs`, a client of UI Automation. Not yet heard
  with a screen reader.

### An agent has a desk of pages, waits until a page settles, and gives way to a person

- **Question.** The sixth stage of [browser.md](browser.md). An agent's tools were of one page, answered before anything
  came of what it did, and pressed on while a person's hand was in the same page.
- **Decision (Ivan: "Так, далі"; Claude chose the forms).**
  - **`Desk`** has the pages an agent works in: those the app puts on it, and those the agent opens where the app lets it
    (`AgentOptions::opens`). A tool names its page, and need not where there is one. The desk keeps open only what the
    agent opened; a page of the app's ends as before.
  - **An act is answered once the page settled**: nothing loads, no request the act began is under way, and nothing in
    the document changes for a while. What was under way before does not count, or a page that polls would never settle.
    That the limit came first, or that a dialog waits, is said in the answer.
  - **A person comes first, with no button.** While they press and type in a page the agent's acts there wait, and it is
    told that they were there. A person may also take a page over for as long as they like, and give it back. An agent
    may ask something of them (to sign in), and waits for "Done".
  - Who is at work is shown over the page (`AtWork`), in the locale's words; an app may show it itself.
  - The tools are the desk's and not MCP's: `Desk::call` runs one for an agent loop of the app's own. The feature `mcp`
    serves the same ones.
- **In lurq.** A custom MCP tool may answer with a picture (`McpTool::async_output`).
- **State.** Built on `feat/browser`, with the tests in `crates/lurq_browser/tests/agent.rs`.

### What a page opens is drawn by lurq

- **Question.** A page opens much that is not in it: the list of a `<select>`, a calendar, a choice of color, an `alert`, a
  question to sign in, one for a right. The system drew the first three in windows of its own, and the app was to draw the
  rest by itself, all but the menu of the right button.
- **Decision (Ivan, 2026-12-24: "нам доречі треба реалізувати всі ці селекти, алерти і тд в рамках нашої ліби").** The
  library draws all of it with lurq's components, in the app's theme and language. Claude chose the forms:
  - It is there with nothing asked of the app: `WebView` shows what its page wants. An app that wants another takes the
    request first, and gives back what it leaves (`on_request` answers `Option<Request>`).
  - The engine still draws nothing. A `<select>`'s list and an input's picker are requests as an `alert` is, taken from the
    page by a script in a world of its own, which the page does not see.
  - What nobody can see is refused as before: a page in no view must not wait for an answer that will not come.
  - A crash and a page that hangs are said over the page, with what to do. This changes what was said of the crates that
    morning, that they say nothing to a person: the engine does not, `lurq_browser` does, in the words of lurq's locale
    (`Locale::web`).
- **In lurq.** `Listbox::on_choose`, `Calendar::autofocus`, a popup entered at the chosen option, and a tree an app drives by
  itself knows its window.
- **State.** Built on `feat/browser`, each held by a test over a real page. The tip of a `title` is the browser's still.

### A page outlives its process, and one that nobody sees rests

- **Question.** The fifth stage of [browser.md](browser.md): what becomes of a page whose process crashed, of all pages
  where the browser did, of one that hangs, and of those that nobody sees?
- **Measured first (WebView2 159).** With the page's process every call in flight, and each after it, is left with no
  answer. A page in an endless script does not reload, and WebView2 says that it hangs only where a person touched it.
  Where the whole browser is killed its environment starts another one. A page told that it has the focus goes on drawing
  while it is hidden. One put to sleep keeps a promise of a timer waiting for ever.
- **Decision (Ivan: "Так, далі"; Claude chose the forms).**
  - The app holds one `Page` through it all. A crash answers what was asked with `Error::Crashed`; the page is loaded
    again by itself, twice in a minute at most (`PageOptions::revive`), and then waits for `reload` or `go`. As Safari
    does: a page that always crashes must not do so for ever.
  - How a page is, is one thing (`Life`): awake, asleep, stuck, crashed, failed. The app draws it: the crates still say
    nothing to a person.
  - What nobody sees is not captured and is told that it is hidden, as a tab in the back is. It sleeps only where the
    app says after how long (`Unseen::Asleep`): asleep it gets no message of a chat, so that is no default.
  - A page that was never shown is as if it were seen: an agent works in it.
  - What is asked of a sleeping page wakes it.
- **Limits.** How many unseen pages are awake at once (`EngineOptions::awake`), and what a page takes of the memory
  (`Page::memory`), for the app to judge by.
- **State.** Built on `feat/browser`, each held by a test that ends the very processes.

### The page's place, its input and its menu

- **Question.** The fourth stage of [browser.md](browser.md): what the system draws for a page is where the page is; an input
  method, fingers, a pen and dragged files reach it; who draws its menu?
- **Decision (Ivan: "Так, далі", "Так, продовжуй"; Claude chose the forms).**
  - A window never shown keeps the place of the page on the screen, for WebView2 places its lists by it.
  - The menu is a `Request` as all else a page wants, with the browser's own commands. `PageMenu` draws it with lurq's
    `ui::Menu`; an app may draw its own, or change the items.
  - Fingers and a pen go through the DevTools protocol. WebView2's own way moves the person's cursor, which Ivan saw on his
    own screen ("це ти блядь мою мишку двигаєш?"): it is not used, and a test fails where the cursor follows.
- **In lurq.** An element that is no text input takes composed text (`events::TextComposer`, `.composes_into`): one object
  that says where the caret is and is told what is composed, not a handler beside a place. `TouchEvent` says a pen apart
  from a finger.
- **State.** Built on `feat/browser`, each held by a test on WebView2, the view's in a tree with no window.

### What a page asks for: everything is the app's, and a window is a page

- **Question.** The third stage of [browser.md](browser.md): where does a window a page opens go, and what of dialogs, files,
  a sign-in of HTTP, a bad certificate, an address of another app?
- **Decision (Ivan: "Так, далі", to the stages; Claude chose the forms).**
  - Each is a `Request`. Nothing opens by itself, but that with no handler a page's window opens in the page, and an
    `alert` is passed over.
  - A window is answered with a page (`Opens::In`), made empty for it, of the same profile. The two know of each other,
    as a sign-in in a window needs; where the page is shown is the app's. That its script closed it is a signal
    (`close_wanted`), for a window is let go of by whoever shows it.
  - A bad certificate is asked of the app and never of `Rules`: it is not to be allowed "always" by a press.
- **In lurq.** `WindowOpener` wakes the loop where another thread asks for a window: a page asks on the browser's.
- **State.** Built on `feat/browser`, each held by a test on WebView2.

## 2026-12-23

### The browser is to be a library ready for production, with an architecture before more parts

- **Question.** What comes next for the browser: a part at a time (windows for a sign-in, a journal for an agent), or the
  whole?
- **Decision (Ivan, 2026-12-23: "нам треба зробити продакшн реді лібу з пермішнами, доступом до кукі, локалстораджа, з
  доступом до логів консолі і тд, потрібна правилньа архітектура").** The whole, with its architecture first.
- **Design (Claude, 2026-12-23).** [browser.md](browser.md): what it is made of, answers and threads, what is safe by
  default, the platform's border, and eight stages to a release. In short: data is the profile's and is read with no page
  open; what happens in a page is kept by number, not only told; a right of a site is one rule, whether a page or an
  agent wants it, and lasts for once, for the run or always; every later answer is one type.
- **State.** The first two stages are built on `feat/browser`.

### The browser is two crates of this repository, as `lurq_js` is

- **Question.** Pages of the browser the system has, shown in an app built on lurq: a library of its own, or lurq's? It
  was begun apart while it was to bring a Chromium of its own.
- **Decision (Ivan, 2026-12-23: first "Окремо", then "давай в лурку тоді як джс рантайм").** In this repository:
  `crates/lurq_browser_engine`, the browser with no lurq in it, and `crates/lurq_browser`, its pages in lurq. As
  `lurq_js`, they are outside the workspace's default members and have lurq's version.
- **Why.** It brings no browser now, so nothing holds it to a pace of its own; and what it wants of lurq (an input
  method's text for an element that is no text input) is made in one change with it.
- **State.** Built on `feat/browser`. The crates go out with a release of lurq: the decision of 2026-12-24.
  Rules, layout and what is missing: [browser.md](browser.md).

### How `lurq_browser` is built up

- **Question.** What are its parts, and in what order are they made?
- **Decision (proposed by Claude on 2026-12-23; Ivan's remarks on profiles and options are taken in, and he chose where it
  lives).**
  1. **A page lives by itself; a window only shows it.** It may be shown in a layout, be moved to a window of its own,
     or have no window at all, for an agent or a test.
  2. **Three layers**: the platform (WebView2 on Windows, behind `cfg`), the engine with no lurq in it, and a thin layer
     for lurq: signals, the component, the MCP tools.
  3. **An agent acts by the same means as a person**, on the page the person sees.
- **Order.** The window's place for what the system draws itself (a `<select>`'s list) and windows a page opens; what a
  page asks that is not asked yet (dialogs, files); a page's journal (console, network, what the agent did) and tools
  for many pages; an input method and accessibility; macOS.
- **State.** The layers, the options, the requests and the agent's tools are built for one page; the rest is not begun.

### The browser is a library: the app decides, in its options

- **Question.** The three kinds of profile below were a choice of the library's. Whose are such choices: which
  profiles there are, what a site may do, what an agent may use?
- **Decision (Ivan, 2026-12-23: "ми робимо лібу яку можна буде підключити до додатків, так шо це все має бути
  налаштовуєме").** The app's. The library gives the means and a default for each.
- **Design (Claude, 2026-12-23).**
  - **A profile is a name, kept or temporary** (`Profile::kept("work")`, `Profile::temporary("guest")`), as many as the
    app wants. The three of the entry below are what an app makes of these.
  - **`PageOptions`**: the profile, scripts run at the start, whether the page runs its own, the user agent, the zoom,
    the sound, the background, the frame rate.
  - **What a page wants is a `Request`**, which the app answers from any thread, at once or later: to navigate, a
    window, a permission, a download (answered with the file). Unanswered it is refused. With no handler a page
    navigates freely, its windows open in itself, and permissions and downloads are refused.
  - **`AgentOptions`**: which tools the agent has, their prefix, and a call before each use that allows it or not:
    "once", "for the session" and "always" of Claude Code are the app's to remember.
- **State.** Built in the prototype (2026-12-23), each held by a test.

### The browser's profiles are as those of Claude Code's built-in browser

- **Question.** Where do a page's cookies and storage live, for how long, and who shares them?
- **Decision (Ivan, 2026-12-23: "профілі треба як в вбудовануму браузері клод кода").** As its documentation has it: the
  browser has data of its own, apart from the person's Edge or Chrome, and what is kept of it is one of three:
  1. **Temporary**, the default: shared by the app's pages while it runs, and gone when it ends.
  2. **Shared**: kept between runs, one for the whole app.
  3. **Of a session**: kept between runs, each session's apart from the others'.
  And its data can be cleared.
- **Design (Claude, 2026-12-23).** They are profiles of one WebView2 folder, so one browser process serves all of
  them; a temporary one is WebView2's private mode, whose data is not written. Which of them a page is in is told when
  it is opened. An agent that may act on a page is not thereby given its cookies: the whole DevTools protocol reads
  those hidden from scripts too, so it is a right of its own.
  - Not begun: importing cookies from the person's browser, and the approvals of sites (once, for the session, always,
    never), which Claude Code has too.
- **State.** Generalized the same day by the entry above: they are an app's choice of profiles, not three of the
  library's. Built in the prototype: the keeping and the clearing, held by tests on
  WebView2 159: a sign-in of the shared and of a session's profile outlives the browser and is seen in no other, a
  temporary one leaves its storage in no file of the folder. An agent's scripts and DevTools protocol are of a scope
  of their own (`agent::FULL`).

### A browser in an app built on lurq, on the Chromium the machine has

- **Question.** An app built on lurq should be able to show web pages, embedded in its layout or in a window of their
  own, with full control of them for agents that develop with it. What draws the pages, and where does the code live?
- **Decision (Ivan, 2026-12-23).**
  1. It is begun as a prototype apart from lurq. (Replaced the same day: the crates are in this repository, see the first
     entry of the day about the browser.)
  2. No Chromium is shipped or downloaded ("я не хочу тягнути цеф, ми ж можемо використовувати едж або інший хроміум
     бейзд браузер"): the pages are drawn by a Chromium the machine already has.
  3. It is designed anew.
- **Design (Claude, 2026-12-23; the prototype is to prove it).** On Windows the engine is WebView2, Edge's, which
  Windows 11 has and Edge's updater keeps new. It draws into a visual of the system's compositor, the visual is
  captured as Direct3D 11 textures (`Windows.Graphics.Capture`), and lurq draws from those textures themselves
  (`images::CardFrames`), each held by its frame's lease until it is drawn: no copy, not even on the card. A first form
  copied each into a texture of `SharedFrames`; Ivan had the copy taken out the same day ("Так, прибирай"). Agents drive the page by the DevTools protocol through
  WebView2's own calls, with no port open. Its processes are its own already, so a page that crashes does not take the
  app with it, and no helper process is needed.
  - Not taken: CEF (130 to 180 MB of archive for each app to ship and keep new, and its sandbox on Windows asks the
    app to be a DLL under its `bootstrap.exe`); a browser driven only over the DevTools protocol from outside, whose
    screencast sends compressed pictures through memory, against the rule for video frames.
  - Open: macOS, which has no WebView2: an installed Chrome or Edge gives its frames there only by the screencast, or
    by a capture of its window.
- **State.** Built on Windows, with lurq 0.85.2 from crates.io and no change to lurq. Measured on an RTX 5080, a debug build, with no window and a
  game taking most of the card (2026-12-23): a page whose every pixel changes is shown at every frame the system's
  compositor draws, at 640 by 480, 1080p and 4K alike. The machine has displays of 120 and of 160 Hz, and the
  compositor went at the pace of one or of the other: 113 to 120 frames a second in some runs, 155 to 158 in others,
  with the copy and without it, with two buffers and with four. So taking the copy out was not seen to make it faster.
  A press is seen in the page's pixels in 11 to 17 ms (median of 40). 326 frames
  of 4K were each of one color and did not change while held; the same test fails where the lease is let go of. In a
  window of lurq's beside the game the page gave 132 to 138 frames a second, drawn where they were
  (`CardFramesWay::Card`). In a window of lurq's a page takes the
  mouse, the keys, a drag and the wheel, follows the window's size, and an agent reads, clicks and types in it through
  lurq's MCP server. Open: a `<select>`'s list opens at the wrong place of the screen, an input method does not reach a
  page (`Tree::ime` is for lurq's text inputs), and macOS.

### A Mac checks that lurq builds on macOS and iOS

- **Question.** 0.84.0 to 0.85.1 were published and did not compile on macOS or iOS: the wgpu engine had to become
  `Send` for the render thread of Windows, and what it keeps of a video's frame on Apple's systems alone (a
  `CVMetalTexture`) was not. The workflows run on Linux and Windows, where that code is not compiled.
- **Decision (Ivan, 2026-12-23: "підтверджую рішення").** A workflow of its own, `apple.yml`, on a macOS runner:
  `cargo check -p lurq` for macOS and for iOS (`aarch64-apple-ios`), and the tests of the render thread, which open
  no window. It runs when `web.yml` does: on a pull request only where it changes the version of a crate lurq
  publishes (the decision of 2026-12-18 below), on a push to `master`, and by hand.
- **Why.** A release is checked on a Mac before it is merged. `publish-crates.yml` does not wait for this check, as
  it does not for the others: what fails on `master` alone is still published.
- **State.** Built on `ivz/upbeat-einstein-84a130`, after the fix of `feat/render-thread-macos` came to `master`:
  without `unsafe impl Send for CvMetalTexture` the check fails with E0277, as it should have for 0.84.0.

### On macOS a frame of a new size is shown with the window's new size

- **Question.** While a window is resized by the mouse on a Mac its frame is seen stretched, on both threads: the
  window's new size and the frame drawn for it reach the display apart, and the layer stretches what it has to the
  size it is given. How are they shown together?
- **Decision (Ivan, 2026-12-23: "Do this task here: macOS: розтягнутий кадр під час зміни розміру").** It is fixed on
  the branch of the render thread, for both threads.
- **Design (Claude, 2026-12-23).** The first frame of a size is presented in the Core Animation transaction that
  gives the window that size (`CAMetalLayer.presentsWithTransaction`), and every other frame as before. The
  transaction is the main thread's, so on the render thread the frame is drawn and submitted there and its present
  is left to the UI thread, which waits for that frame anyway (`RenderEngine::leave_present`, `take_present`). A UI
  thread that waited too long has it presented by the render thread, late rather than never. While a window is
  resized its layer has three drawables, not two: one is on the screen and one in the transaction.
  - One frame a transaction: of six presented in one, the display kept the fifth, of a size the window no longer had.
    A size given while the transaction has a frame is drawn once it ended. That it has not ended is told by the
    layer, whose size on the display (`presentationLayer`) is not yet the one it has; a value kept in the
    transaction does not tell, for AppKit resizes a window in transactions nested in it.
  - Not taken: `contentsGravity` at a corner, which leaves the frame unstretched and the window's edge bare; and
    `presentsWithTransaction` for every frame, for which the layer runs out of drawables: the UI thread then waited
    in `nextDrawable` for up to a second.
- **Measured (2026-12-23, an M4, 120 Hz, a window dragged by its corner for 4 s by events in its own queue, every
  frame of the display captured with ScreenCaptureKit).** The runs varied with the machine's other work.

  | Of the frames of a new size, stretched | Before | After |
  | --- | --- | --- |
  | A small window, UI thread | 12–41% | 0% |
  | A small window, render thread | 12–31% | 0% |
  | The gallery, UI thread | 7% | 0% |
  | The gallery, render thread | 16% | 0% |

  | Sizes the window took in those 4 s | Before | After |
  | --- | --- | --- |
  | A small window, both threads | 409–473 | 445–456 |
  | The same with an animation in it, render thread | 433–454 | 362–391 |
  | The gallery, UI thread, two runs | 431, 441 | 396, 331 |
  | The gallery, render thread, two runs | 409, 402 | 430, 399 |

  So the resize keeps its pace on the render thread, but for a window that is animated meanwhile, and is somewhat
  slower on the UI thread in an app of the gallery's size. Six sizes given in one turn of the loop still show about
  one stretched frame, and end with the right one.
- **State.** Built on `feat/render-thread-macos`. A zoom (a double click on the title bar) is animated by the system
  from pictures of the window, and is as it was.

### On macOS the windows draw on the render thread too

- **Question.** The render thread of 2026-12-16 is on Windows only: on macOS a surface is made of a window's view,
  which AppKit lets be asked for its layer on the main thread alone. And lurq has not built on a Mac since 0.84.0:
  `take_send` asks the wgpu engine to be `Send`, and the video path's `CVMetalTexture`, compiled for macOS and iOS
  alone, was not; no check runs on a Mac.
- **Decision (Ivan, 2026-12-23: "давай попрацюємо над додачею підтримки рендер треда для макоса").** macOS gets the
  render thread. iOS stays on the UI thread.
- **Design (Claude, 2026-12-23, on `feat/render-thread-macos`).**
  - **The layer is made on the main thread, the surface on the render thread.** As a window's first frame is handed
    over, the `CAMetalLayer` of its view is made (`app::window_layer::WindowLayer`), and goes with the frame:
    `RenderEngine::set_window_layer` gives it to the engine, which makes its surface of the layer and not of the
    view. It is taken out of the view when the surface is released.
  - **A frame starts at a refresh of the window's display.** macOS has no frame latency object to wait on. A
    drawable's presented handler comes about three refreshes after the present, too late to start the next frame
    by, and a wait in `nextDrawable` cannot be cut short for another window. So a `CADisplayLink` of the view
    (macOS 14) says when: the first refresh after a present makes the window ready. It fires on the main thread and
    stops after 30 refreshes with no frame. No refresh in 50 ms (a window that cannot be seen), and the window is
    ready without one; before macOS 14 it is ready as soon as its frame is presented.
  - **What a thread without a run loop does for itself.** An autorelease pool around each job, a flush of Core
    Animation's changes once the surface is configured, and the main thread's class with the scheduler
    (user interactive), for the UI thread and the display wait for it.
  - **On by default, as on Windows**, with the same ways back: `WinitWindow::with_render_thread(false)` and
    `LURQ_RENDER_THREAD=0`. So an app's `WgpuFrameExtension` runs on the render thread on macOS from here on.
- **Found on the way, fixed on the branch.**
  - A window whose own `build` gives it a render engine factory was left on the UI thread, on Windows as well, and
    held up the others: with two such windows the first drew about 23 frames a second.
  - A minimized window whose state keeps changing turned its loop as fast as it could (about 20 000 passes a second,
    a whole core), on the UI thread as well: with nothing to draw to, each failed frame asked for the next at once.
    On the render thread on macOS the next try waits for a refresh, or 50 ms: about 20 passes a second. The UI
    thread's loop is as it was.
- **Measured (2026-12-23, an M4 with a 120 Hz display, `examples/input_to_display_probe.rs`, release, one build,
  `LURQ_RENDER_THREAD=0` against the render thread, to `MTLDrawable.presentedTime`).** The machine was busy with
  other work in part of the runs; these are the quiet ones.

  | | UI thread | Render thread |
  | --- | --- | --- |
  | Scrolling, input to display, p50 / p95 | 36 / 39.7 ms | 28.5 / 32.3 ms |
  | Typing, input to display, p50 | 21–23 ms | 21–23 ms |
  | Waiting for a drawable, while scrolling | about 7 ms | 0.03 ms |
  | Two windows that draw all the time, the first one | 35–53 fps | about 120 fps |

- **Compared by eye (2026-12-23).** The gallery's 198 pages, captured from the screen at 1200×800 on both threads:
  194 are the same to the pixel, and the other four differ in a small area each (Animation, Spinner, Status Label,
  Timeline). A canvas, a title bar of the app's own and a transparent window are the same as well.
- **State.** Built on `feat/render-thread-macos`. A check on a Mac in CI, which would have found the build, is
  decided in an entry of its own above. Not decided: the UI thread's loop of a minimized window. The last frame was
  seen stretched to a new size while a window was resized by the mouse, on both threads: see the entry above.

## 2026-12-20

### A skill teaches agents to write lurq code that renders only what changed

- **Question.** Agents writing code with lurq's components (the gallery, DevTools, apps on lurq) kept state one
  component too high, read in `render` what they did not draw and wrote signals while rendering: a page built twice
  on every opening (193 of the gallery's 198 pages), a root rendered by every navigation, a board rendered by every
  move of a dragged card. Nothing fails; it only shows as time.
- **Decision (Ivan, 2026-12-20: "наша мета це зробити скіл який дозволить агентам писати чистий код без таких
  пройобів шо сігнал в перенті живе коли цього не треба", and "це скіл не тільки для мене").** A skill in the
  repository, `.claude/skills/lurq-app-code`, tracked by git (`.gitignore` keeps `.claude/skills/`), for every
  agent that works here and for apps on lurq to copy: the six things that render a component, where a piece of
  state lives, what a render reads, props, lists, memos, effects and context, each with the runtime's reason, a
  reference of what the runtime does with where in the source, the mistakes found in the gallery's history with
  what their fixes measured, and a checklist. `AGENTS.md` points to it.
- **Why.** The rules follow from a few facts of the runtime that no one page of the docs puts together (a
  `ctx.signal` renders its creator on every write, whoever reads it; a read in a render subscribes the reader; `set`
  compares nothing; a memo's dependencies are its first run's), and an agent that knows them can judge a case the
  rules do not name.
- **State.** Built on `feat/lurq-app-skill`.

## 2026-12-18

### A pull request is checked only where it changes a version

- **Question.** Every pull request ran the Web build, and one that touched lurq ran lurq_js's tests and typings too:
  minutes of runners for each change, where the checks matter for a release.
- **Decision (Ivan, 2026-12-18: "нам вони потрібні тільки коли ПР апдейтить версію").** `web.yml` and `lurq-js.yml`
  run on a pull request only where it changes the version of a crate lurq publishes (`lurq`, `lurq_macros`,
  `lurq_js`, `lurq_js_macros`): they start only for a pull request that changes one of those four manifests, and
  their job `version` tells whether the `version` line changed; the checks run after it only where it did. A push to
  `master` and a run by hand (`workflow_dispatch`) run them as before, and `publish-crates.yml` and
  `deploy-docs.yml` run on `master` alone, as they did.
- **Why.** A release is what is published: its pull request is the one to check before it is merged. The checks
  that skip are no required ones (none is, on `master`), so a pull request merges as before.
- **State.** Built on `ci/checks-on-version-bumps`.

### A sidebar's selection may be a signal

- **Question.** Which item of a `ui::Sidebar` is selected is a prop of each item (`SidebarItem::selected(bool)`),
  so the app renders what holds the sidebar each time its place changes, and the sidebar, whose props are never
  the same as before, builds every item again. The gallery's side bar of 198 pages took 4.4 ms of the 8.6 a small
  page takes to open (2.2 of 6.0 once its recipe was resolved once and the gallery's root no longer rendered for a
  navigation), for two items that change.
- **Decision (Ivan, 2026-12-18: "тепер зроби селекцію в Sidebar через сигнал").** `Sidebar::selected(Signal<String>)`:
  the item whose key is the signal's value is the selected one (its `key`, or its label where it has none), over
  what the items' own `selected(bool)` say, which stay as they were for a sidebar that is not given a signal. A
  value no item has selects nothing.
- **What it is inside (Claude, 2026-12-18).** The sidebar does not read the signal as it renders: it listens to it,
  and keeps for each item whether it is the selected one and whether it holds it. Each item of a group is a
  component of its own that reads its own two, so a change of the signal renders the item that was selected and the
  one that is, with what is nested in them, and not the sidebar. What followed a render follows the signal: the
  lists the item is in open, it is scrolled into view, and it is where Tab stops. A closed group that opens and
  closes reads whether it holds the selected item, and is the sidebar's to render.
- **The sidebar reads the signal and never sets it (Claude, 2026-12-18; Ivan's to change).** A press of an item
  runs its `on_select` and goes to its `href` as before, and the app's signal follows where the app is: an item
  that does something and is no place (a "New task" in a sidebar) must not become the selected one by being
  pressed. This is the playbook's "which is on is the app's" for `selected(bool)`, not its "bound" form.
- **Every request to scroll into view is resolved (Claude, 2026-12-18; Ivan's to change).** `Ctx::scroll_into_view`
  kept one request for a window and said "the last request wins". The gallery's strip of tabs asks for its tab in
  the pass a new tab is shown, and took the sidebar's request for the page of that tab, on `master` as with the
  signal. The requests of a pass are a list, resolved in order: two parts of a window each show their own, and in
  one container the last still has the last word.
- **Ids.** In a sidebar with an id, an item with none of its own is named after its key (`x-item-<key>`) where the
  selection is a signal, not counted (`x-item-2`): an item rendered by itself cannot count the ones before it.
- **State.** Built on `fix/gallery-page-built-once` (PR #414): `ui/sidebar.rs`, the gallery's side bar
  (`shell.rs`) and its Sidebar page. Opening a small page of the gallery takes 2.9 ms where it took 6.0.

## 2026-12-17

### 0.84.0 ships with the render thread

- **Question.** master's Unreleased holds enough for 0.84.0 (wgpu 31, `SharedFrames`, the Mac's Edit menu, fixes),
  while the render thread is still on `feat/render-thread`. Release now, or wait for it?
- **Decision (Ivan, 2026-12-17: "Разом із рендер-тредом").** 0.84.0 is released with the render thread in it.
- **Why.** Both break an app's own GPU code: wgpu 31 changes `lurq::wgpu`, and the render thread makes
  `WgpuFrameExtension` `Send`. An app ports its extensions once, in one release.
- **What the branch needs first.** Its wasm build (the wgpu engine's `take_send` does not compile where the engine
  is not `Send`), master merged into it, and a way for an app to keep its windows on the UI thread other than
  `LURQ_RENDER_THREAD=0`: `WinitWindow::with_render_thread(false)` (Claude, 2026-12-17), with the variable still
  turning it off for a build that did not.
- **State.** In work on `feat/render-thread`.

## 2026-12-16

### The render leaves the UI thread first

- **Question.** lurq does all of a frame on one thread, the UI thread: input, components, layout, text, quads, glyphs,
  and the GPU's acquire, encode, submit and present. Small apps fit; what does a large one do, and which of the
  models UI toolkits use (one UI thread with background work, a render or compositor thread, parallel phases of a
  frame, the app's logic off the UI thread, a thread for each window, an interruptible rebuild) comes first?
- **Measured (2026-12-16).** Orchester at its `origin/master` on lurq 0.83.0 (by path), release, `perf_profile`, wgpu,
  the seed `long-chats`, on a 160 Hz screen (6.25 ms a frame), each scenario twice, the machine busy with other
  builds (the proportions held between runs, the absolute times are high):
  - Steady frames (scrolling two long chats, typing) take 3–5 ms at the median and 6–7 ms at p95, at the budget:
    scrolling missed 2–15 vsyncs a run; input to present is 8.5–11 ms at p95. The UI thread is busy 13–28% of the
    time: the frame's length is the limit, not the thread's throughput.
  - Of a steady frame's time on the UI thread, the render on the CPU (acquire, encode, submit, present, uploads) is
    35–40% (1.5–2 ms), layout about 30%, quads and glyphs 15–20%, rebuild and commit 10–15%; text shaping is small
    while its caches hold. No phase dominates.
  - First visits spike: one pass of 500 ms, 403 ms of it in `render_encode`, on the first open of the Orchestrator
    screen and not on the second (likely wgpu creating pipelines; not confirmed); 301 ms in one `subtree_refresh` on
    the first open of Tasks (14 ms warm).
- **Decision (Ivan, 2026-12-16: "Так, записати", to taking the render thread first).** The first step is a render
  thread, the model of Chromium's compositor thread, Flutter's raster thread and Android's RenderThread: the UI
  thread builds the frame's render list and hands it over, and the render thread acquires, encodes, submits and
  presents. Components, effects, layout and text stay on the UI thread; windows and their events stay where the
  platform keeps them (the main thread on macOS and iOS); the web build stays on one thread, behind `cfg` in lurq's
  own module.
- **Not decided here** (each its own entry when taken): scrolling and transform and opacity animations driven on
  the render thread; shaping text in parallel; laying out independent subtrees in parallel; an interruptible
  rebuild, or warming, for the cold first visits; setting signals from any thread; QuickJS on a thread of its own.
  How a window's resize gets its synchronous frame is part of the render thread's design.
- **Why.** It takes the largest single share (1.5–2 ms) off every steady frame, which brings p95 under a 160 Hz
  budget, and a long encode (a pipeline built the first time) no longer holds input. It is the best-trodden of the
  models. Parallel phases gain little while a frame is 3–5 ms of many small phases.
- **Design (Claude, 2026-12-16, on `feat/render-thread`).**
  - **One render thread for the app, `lurq-render`, not one for each window.** wgpu's engines share their device
    with the engines made on the same thread (`WgpuDevice::shared`, a `thread_local!`), and the app's extensions,
    its viewports' views and a video's textures are of that device. Flutter's raster thread and Chromium's
    compositor thread are one for all as well.
  - **A proxy in the engine's place.** The tree keeps calling a `RenderEngine`: on the render thread it is a
    `ThreadedEngine`, which hands each frame over (a copy of the render list; the glyph atlas in it is an `Arc`
    snapshot) and returns. `RenderEngine::take_send` moves an engine there (lurq's wgpu and DX12 engines can; an
    app's own engine draws on the UI thread unless it says so), `finish_frames` waits for the frames handed over,
    `redraw_pending` asks for another frame when the render thread could not draw one or its engine wants one,
    `draws_later` tells the profiler that the present comes later.
  - **Where the threads wait for each other.** One frame of a window at a time: the next is handed over once the
    one before is drawn, which paces the UI thread to the display. The first frame of a size is drawn before the
    pass returns, for a live resize. A tree with canvases waits for its frame before it paints them again (the app
    paints them on the UI thread, the engine reads them as it draws). Taking the surface away and letting an engine
    go wait for the render thread. Every wait gives up after 250 ms (2 s for the surface), so a hung device or a
    DXGI call that waits for the window's own thread does not hang the window.
  - **`WgpuFrameExtension: Send`.** Extensions are initialized, prepared and told on the render thread. A break
    for an app with an extension that is not `Send`.
  - **On Windows first.** The winit shell turns it on there (`Tree::set_render_thread`); `LURQ_RENDER_THREAD=0`
    keeps the windows on the UI thread. macOS and iOS ask for a view on the main thread when a surface is made of
    it, which the render thread does not do yet; the web has one thread.
  - **The profiler.** The render thread's phases are published in a slot of the window's own
    (`ProfileContext::for_render_thread`); a pass whose frame the render thread draws keeps its sample until the
    frame is drawn, and then has the frame's spans (`render_spans`), its render profile and its own present, and
    the inputs the frame answers are presented by it.
- **Measured (2026-12-16).** Orchester as above, one build, `LURQ_RENDER_THREAD=0` against the render thread, eight
  runs of each, alternated: scrolling a long chat missed 6 vsyncs in 484 frames where it missed 41 in 486, and a
  pass of typing took 1.6 ms at the median where it took 2.6. But input to present grew: 11.1 ms at the median
  while scrolling (5.5 on the UI thread), 9.1 ms at p95 while typing (6.4). The UI thread now builds a frame before
  the swapchain can take it, and the render thread waits for an image (`render_acquire`, 4.9 ms at the median
  while scrolling, where it was well under a millisecond on the UI thread). Part of the UI thread's figure is not
  measured: an input that came while the UI thread waited for an image waited in the system's queue, before the
  shell received it.
- **A frame starts when the swapchain can take it (Ivan, 2026-12-16: "Так, у цій гілці").** The regression above
  is fixed on the same branch, before anything ships, the way Chromium's BeginFrame and Flutter's vsync-driven
  frames do it:
  - After a window's frame is presented, the render thread waits until its swapchain can take the next one: on
    the same DXGI frame latency object the engine waited on before its acquire, now ahead of it
    (`RenderEngine::wait_for_frame_slot`); the acquire of the next frame then waits no more. It waits only when it
    has no job in its queue, so another window's frame or a resize is not held behind it for longer than one
    refresh, and for at most 50 ms.
  - Until then the window is not ready (`RenderEngine::ready_for_frame`): the shell neither starts a pass nor asks
    for a redraw, and the inputs that come meanwhile are dispatched and go into the next frame. The render thread
    wakes the loop once the window is ready, if a frame was put off.
  - A pass after a resize is not put off: the first frame of a size goes at once, as before.
  - First measure (2026-12-16, four runs of each, on a machine a game held at 60% of the GPU, so only a sign): the
    render thread's acquire no longer waits (0.02 ms at the median while scrolling, where it was 5.2), and input to
    present at the median was 7.2 ms scrolling and 4.8 typing on the render thread, 6.8 and 5.9 on the UI thread.
  - Measured to the display (2026-12-17, on a quiet mini PC: integrated GPU, a 144 Hz display, Orchester at
    `99c4e58f`, two app sessions of four rounds each per thread, alternated, each frame matched to PresentMon's
    record of when it was shown). The render thread is not later than the UI thread anywhere:

    | Input to display | UI thread p50 / p95 | Render thread p50 / p95 |
    | --- | --- | --- |
    | Scrolling, window 800×500 | 31.5 / 34.3 ms | 27.1 / 31.9 ms |
    | Typing, window 800×500 | 22.2 / 34.0 ms | 21.5 / 30.9 ms |
    | Scrolling, default window (the GPU is the limit) | 52.9 / 58.9 ms | 43.2 / 54.1 ms |
    | Typing, default window | 51.5 / 57.5 ms | 39.9 / 51.3 ms |

    `render_acquire` was 0.01–0.02 ms at the median in every run (20, 30, 60 and 144 Hz). From present to display
    took 17–20 ms there (the window composed by DWM, beside a second display), on both threads alike. lurq's own
    input-to-present read the UI thread a millisecond lower while typing: it starts when the shell received the
    input, and on the UI thread an input waited in the system's queue while the thread waited for the display.
  - The same runs found two faults, fixed on the branch (PR 400): `lurq_act` failed with "UI changed since the last
    layout" when a call came between a rebuild and the pass the render thread had put off (it now waits for the
    layout, for at most 2 s); and the three-plane video shader, made of the NV12 one by replacing its text, panicked
    on a checkout with CRLF line ends (`*.wgsl` are now checked out with LF, and the text is normalized first).
- **State.** Built on `feat/render-thread`: the render thread, the profiler's part, frames started when the swapchain
  can take them, their tests and the guide (`docs/.../render-thread.md`). Before it goes to master: the wasm build
  (`take_send` of the wgpu engine is not `Send` there), merging master's wgpu 31, and a way for an app to keep its
  windows on the UI thread other than `LURQ_RENDER_THREAD=0`.

### wgpu 31, and frames another renderer draws (`images::SharedFrames`)

- **Question.** Ivan asked how an engine built on another version of wgpu (Bevy was the example: lurq was on wgpu
  29, Bevy 0.20 is on 30, the newest wgpu is 31) would draw into lurq, and whether moving lurq to the newest wgpu
  shuts such an engine out. Two versions of wgpu are two sets of types: a `wgpu::Device` or `wgpu::TextureView` of
  one is nothing to the other, so `GpuViewport`'s slot and `WgpuRenderEngine::with_device` take an engine of
  lurq's own version alone, and engines and wgpu each move a major version every few months.
- **Decision (Ivan, 2026-12-16: "оновлюй і треба апі для малювання - беві це лише приклад"; Claude chose the
  shape).**
  1. lurq moves to wgpu 31 and follows the newest wgpu, not any engine's.
  2. Another renderer draws into lurq through textures shared by the system's handles, which no version of
     anything is in: `images::SharedFrames`. lurq makes a few textures (three by default) of the size the box
     that shows them has in physical pixels, and shares each by a handle; the renderer takes one that nothing
     draws (`acquire`), opens it by its handle in its own API (wgpu of any version through its hal, Direct3D 11 or
     12, Vulkan, OpenGL through the interop of Direct3D), draws into it and shows it (`present`, or `present_at`
     with the value its queue signals on the frames' shared fence). A texture comes back to `acquire` once lurq's
     card has done the work that drew it. When the box changes size, the next `acquire` gives textures of the new
     size, and the frame before stays drawn until one of them is shown and written (its fence reached).
  3. On Windows the textures are Direct3D 11's (`B8G8R8A8_UNORM`, shared by NT handles, with a shared fence), made
     on the card lurq draws on, and shown as `CardFrames` are: by the `wgpu` renderer under Direct3D 12 and under
     Vulkan, and by lurq's own `dx12` renderer, where a `GpuViewport` of a wgpu slot draws nothing.
  4. They are shown by `GpuViewport::shared(frames)`, beside `GpuViewport::new(slot)`: one box whose pixels the app
     draws, in two ways. The gallery's page of `GpuViewport` shows it, drawn by wgpu 30 next to lurq's 31.
  5. On macOS and iOS (Ivan, the same day: "давай тепер мак через IOSurface") the same type makes a ring of
     `CVPixelBuffer`s of `BGRA`, each an `IOSurface`, which the renderer opens as a `MTLTexture` of its own device
     (`newTextureWithDescriptor:iosurface:plane:`, and wgpu of any version through its hal), and an
     `MTLSharedEvent` the renderer's queue signals. They are shown as `CvPixelBufferFrames` are, which keep the
     frame before until a frame shown with a value of the event is written. A buffer is given out again once no
     frame, window or texture of lurq's holds it. Not in a browser: two devices of WebGPU share no texture. Linux is
     not supported.
- **Why.** A seam of handles holds whatever version each side is at, and an update on either side breaks nothing;
  lurq already reads such textures for videos (`CardFrames`), so only the making, the sizing and the giving back
  are new. Following an engine's wgpu instead would tie lurq to its pace and still break between its releases.
  Copying each frame through memory works everywhere and costs a copy and a frame or two of delay at every frame:
  not a way to draw a game's viewport.
- **State.** Built on `feat/wgpu-31-external-drawing` (2026-12-16), in [PR #395](https://github.com/ivanzaida/lurq/pull/395), not merged. Windows: an engine of wgpu 30 draws
  into lurq on wgpu 31 in `examples/shared_frames.rs` and on the gallery's GPU Viewport page, looked at under the
  `wgpu` renderer on Direct3D 12 and Vulkan and under the `dx12` one, resized; `shared_frames_tests` hold it under
  Direct3D 12 and Vulkan. macOS and iOS (`IOSurface`) built the same day and checked to compile for both, with a
  test of the buffers' giving out, showing and resizing. Run on a Mac on 2026-12-17 (apple-checks.md, 9): the test
  passes on Metal; the example's triangle and the gallery's rings of wgpu 30 are drawn with the bytes written,
  resized hundreds of times without an empty box, a torn row, a ring run out or memory kept; the gallery's engine
  ends with its page; the decoders' frames and the sample clip are as before. Two things fixed there: a viewport of
  shared frames kept the shape of its 300 by 150 and did not fill its share of a column (on Windows too), and a
  `BGRA` frame larger than its picture would have been drawn whole. Not seen: sixty a second (the session's timers
  slept 40% long, so the engine drew 40), a Mac with two cards, iOS.

### An open modal is the layer it was; a moving layer's clips reuse their buffers (issues #386, #387)

- **Question.** Each pass that rebuilt a component copied every open modal whole twice and laid the copy out again,
  even when nothing in the modal changed (#386); a layer moving by fractions of a pixel made a uniform buffer and a
  bind group for each of its clips on every frame (#387). Both reported with measurements by an app built on lurq.
- **Decision (Ivan asked for the fixes, 2026-12-16; Claude chose the forms).**
  - **#386.** As the issue asks: the old layer is kept while the modal's declaration and place are the same. A
    declaration has a revision, given anew where what it holds changes (an inner component's render, a parent's
    held children, a declared component replaced); the layout's index shares one copy of a revision from pass to
    pass, and the host puts the old layer in place of a modal built from the same copy at the same place, unless the
    theme changed, and unless a keyframe animation plays in the old layer now (`AnimationEngine::plays_in`): a run
    writes its poses into nodes it takes to be built afresh, and a sheet kept as it came back from leaving stood still
    where its exit had left it. A layer whose animations are over holds their last poses, which each tick writes
    again, and is kept: a sheet of 500 rows costs 0.03 ms a pass once it has slid in. A first form kept no layer
    with a keyframe animation in it at all; Ivan: "виглядає як шось шо треба пофіксити".
  - **#387.** The issue's third form, with stable bind groups: a buffer is a slot, and one unused for two frames is
    written (`queue.write_buffer`) with another clip's globals; the bind groups are known by the slot, so they stay
    too. The first form (globals in the layer's own pixels and its origin apart) changes the shaders of both
    renderers for the same result; `dx12` writes its globals into the frame's upload ring and has no such cache.
- **Not taken (#386).** Comparing the declaration's nodes with the old layer's at each pass: a walk of the whole
  modal, which is what cost.
- **State.** In work on `fix/issues-379-386-387` (PR #389).

### A mounted tooltip's last pixel column (issue #379), looked at again

- Not reproduced at `a06a1c51` either: `examples/tooltip_edge_capture_check.rs` now captures the frame that stays,
  after the frames the first sets off and after the pointer came onto the text and left it, on `wgpu` and `dx12` at
  150%. The pixels are the same with the tooltip and without. It waits for the scene it was seen in.

## 2026-12-15

### The platform's fallback families at every weight (issue #382)

- **Question.** cosmic-text takes a face of a script's or the common fallback family only at the exact weight asked
  for, or from a variable face that covers it. Segoe UI has no 500, so Cyrillic in a Latin-only family at Medium
  passed it by and was drawn in the first face of all the others, a monospace font of the app's. The issue offers two
  fixes: resolve the fallback family's weight to its nearest face, or put a variable family ahead in the common list.
- **Decision (Ivan asked for the fix, 2026-12-15; Claude chose the form).** The first: every family the platform's
  fallback lists name (the common one and those of every script and of the locales Han is named by) that has no
  variable face is given each weight from 100 to 900 it lacks, as an entry of the font database at that weight over
  the face CSS font matching picks for it. Done once as the glyph engine loads the platform's fonts.
- **Why.** cosmic-text cannot be told the weight of a fallback run; an entry at the weight it asks for is what makes
  its own filter find the family, and draws the face lurq's own weight matching (`face_weight.rs`) would pick for
  the family asked for. A variable family first in the list helps only where one is installed (Segoe UI Variable is
  Windows 11's, not 10's) and only the common list.
- **Not taken.** Every static family of the system at every weight: many more faces for cosmic-text to match each new
  style against, for fonts that are no fallback. With the fallback families alone the database of the Windows
  machine it was built on went from 169 faces to 301, filled in about 4 ms of a debug build.
- **State.** Built (PR #384).

### Cut texts, their tooltips, a faded option and a listbox's bar (issues #371–#381)

- **Question.** Nine issues, all of 2026-12-13 and 12-14: a text cut only at its end (#371); a select's option whose
  tooltip-when-cut read only its label (#372); no way to draw an option faded and keep it choosable (#373); a cut
  label's tooltip that went for good when its holder rendered, its `ElementRef` made at each build (#374); a
  listbox's overlay bar over its options' ends (#376); a menu item's cut label with no tooltip and no ref (#377); a
  mounted tooltip said to lose its element's last pixel column (#379); an empty shrinking child that stopped the
  later shrink orders (#380); a cut end-aligned text a letter short of its room (#381).
- **Decision (Ivan asked for the fixes, 2026-12-15; Claude chose the forms).**
  - **#371.** Two more `TextOverflow` variants, `ElipsisStart` and `ElipsisMiddle`, spelled as the `Elipsis` they
    stand beside; a middle cut keeps about as many letters of the start as of the end, the odd one at the start. An
    option's label and second line take one each (`SelectOption::label_overflow`, `detail_overflow`), as the issue
    asks of the parts that draw one.
  - **#372.** `Tooltip::when_cut` given again names one more text, and the tooltip shows while any is cut; the
    option's `tooltip_when_cut` counts its second line, in a select's list and in a listbox. Not a setting of its
    own: a tooltip that waits for "the label being cut" means the option's words, whichever line cuts them.
  - **#373.** `SelectOption::faded(true)`, drawn as a disabled option is unless a recipe says otherwise
    (`SelectState::Faded`, `ListboxState::OptionFaded`, the engine's `SelectStyle::option_faded`). Nothing is told to
    tooling: it is an option as any other.
  - **#374.** Fixed in the tooltip, for every holder at once: until a new ref is laid out, the tooltip reads the
    one of the build before. `ListItem::title_ref`, which the issue's comment asks for, beside it.
  - **#376.** A listbox's own bar, `Listbox::scrollbar`, as the scrollbar of its `Content` part, which a recipe can
    say. The lane is `ScrollBarPlacement::Reserved`, which the engine has: no second way of keeping a lane.
  - **#377.** A tooltip while the label is cut, on by default, at the item's end so that it covers no other item;
    `MenuItem::tooltip_when_cut(false)` and `MenuItem::label_ref`. The focus shows it as it shows any tooltip.
  - **#380.** A child with nothing to share by (a size of 0) takes no part of an order's overflow and does not
    count as having taken it.
  - **#381.** As CSS: a text cut on its one line keeps the room it was cut to, whatever its alignment.
  - **#379.** Not reproduced at master `d485a59f`: a capture of both renderers at 150% on a hidden surface
    (`examples/tooltip_edge_capture_check.rs`), with the ink of the last glyph in the box's last pixel, draws the
    same pixels with the tooltip mounted and without.
- **State.** Built (PR #383); #379 left open.

### JavaScript: everything of lurq from JS

- **Question.** Is every component and building block exported to JS? It was not: about 30 components of
  `lurq::ui`, lurq's building blocks and most of `Ctx`.
- **Decision (Ivan: "Так, робимо").** All of it in `feat/js`, before the merge.
- **Defaults taken.**
  - One element per Rust constructor (`ListboxOptional`, `ListboxMultiple`).
  - A choice's key is `DynKey`.
  - Rows of a table are data.
  - `router`, `form` and `query` are on by default.
  - A JS host gives a `QueryClient` where the app gives none.
  - A few setters stay skipped, each with a reason and an alternative.
- **State.** [js-bindings.md](js-bindings.md) §19.

### JavaScript: stage 8 built

- **State.** Built on `feat/js` (PR 378), with nothing released between the stages ("ми не будемо шипити
  напівготову фічу"). Stage 8 adds:
  - hot reload, which mounts each JS component anew and drops its state;
  - JS names in DevTools;
  - bytecode built in `build.rs`, which only the lurq_js and QuickJS-ng that wrote it load;
  - the docs page.
  
  See [js-bindings.md](js-bindings.md) §18.
- **Defaults taken.** Hot reload is off unless the app turns it on. The examples turn it on in debug builds.

### JavaScript: Node.js and tsc in CI

- **Question.** Stage 7 checks the typings of `"lurq"` with `tsc --noEmit` on the examples: that makes Node.js and
  TypeScript tools of the repository's CI.
- **Decision (Ivan: "Так, додавай").** They are: `crates/lurq_js/package.json` pins TypeScript, and
  `.github/workflows/lurq-js.yml` runs `npm ci` and `npm run check-types`.
- **State.** Built on `feat/js`: [js-bindings.md](js-bindings.md) §17.

## 2026-12-14

### JavaScript: pictures, video and sound

- **Question.** JS had no picture, video or sound: `lurq::dynamic` built none of `ui::Picture`, `ui::VideoPlayer`,
  `ui::AudioPlayer`, and nothing said how JS names what they show.
- **Decision (Ivan: "У PR 378", on the proposal).** They come before stage 6, in the same PR. `<Picture src>`,
  `<VideoPlayer>`, `<Video>` (no controls) and `<AudioPlayer>`; a source is an address, `{ url, headers }`, a path
  in the module folder, bytes (`Uint8Array`, `ArrayBuffer`), or a file imported as a module (`import cat from
  "./cat.png"`). lurq's loader reads it, as for a Rust app. Features `image`, `svg`, `media` of `lurq_js`.
- **State.** Building on `feat/js`: [js-bindings.md](js-bindings.md) §15.

### JavaScript: the fifth stage keeps no deviation

- **Question.** The fifth stage of the JavaScript bindings left five things short of the plan: the timer globals ran
  only while a JS component placed from Rust was mounted; what a handler, an effect or a timer threw was only logged;
  a class instance did not pass between Rust and JS; a Rust future never ran on Tokio. Are they documented as they
  are?
- **Decision (Ivan: "давай тепер відхилиння пофіксимо", and of the timers "треба пофіксити замість
  документування").** Each is fixed, none documented as a limit. The timers run on a timeout and a frame callback of
  the UI thread's own (`lurq::dynamic::thread_timeout`, `thread_frame`), which every tree of the thread drives.
- **State.** Built on `feat/js`: [js-bindings.md](js-bindings.md) §14.1.

### JavaScript: registering at run time, and isolated plugins

- **Question.** Must what JS can use (components, functions, objects, classes) be registered at start, before
  `install`? And what of code loaded while the app runs?
- **Decision (Ivan: "Все разом, з ізоляцією").** Everything can be registered and removed at any time, from Rust
  (a `JsRuntimeHandle`, from any thread) and from JS (`register(name, component)`). One reactive registry holds
  every name, with one owner each and extension points the app opens to many; `<Dynamic name>` and
  `Js::named(name)` render what is registered and a fallback while it is not. Modules load and unload at run time,
  and unloading frees everything a module left. Code loaded as a plugin is isolated: its own QuickJS runtime, only
  the names it was granted, fetch only to its granted hosts, memory and time limits, and its failures drawn in its
  own place without stopping the app.
- **Why.** Plugins and panels that come and go need names that are not known when the app starts, and code from
  outside the app must not reach what the app did not give it nor hang the app. QuickJS limits memory and
  interrupts per runtime, so isolation with limits is a runtime per plugin.
- **State.** Built on `feat/js` (2026-12-15): [js-bindings.md](js-bindings.md) §16. One runtime for the app and a
  runtime of its own for every plugin, as the plan said (Ivan, 2026-12-14: "Так, починай" on those defaults).

### JavaScript components go into Rust apps

- **Question.** The plan started a JS app with `lurq_js::App::new("app/main.tsx").run()`. Is JavaScript for whole apps?
- **Decision (Ivan: "я б хотів щоб було можливо інтегрувати окремі компоненти в існуючу апку а не робити тільки для
  джс").** A JS component goes into an existing Rust app beside Rust components: the app installs a
  `lurq_js::Runtime` at start and places `lurq_js::Js::new(module, export)` in its tree with props, lurq signals
  shared with its Rust code, and callbacks. Rust components the app registers are usable from JS. An app in JS alone
  is a shortcut built on the same pieces.
- **Why.** Most use is a part of an app in JS (a panel, a plugin, a screen that changes often) and the rest in Rust;
  a JS-only design would make that a second path.
- **State.** Planned: [js-bindings.md](js-bindings.md) §4; the first stage's result is a Rust app with a JS component
  in it.

### JavaScript components use lurq's `Ctx`, not hooks

- **Question.** The first plan for the JavaScript bindings copied React: function components with `useState`,
  `useEffect` and the rest. Is that the model?
- **Decision (Ivan: "давай відійдемо від реакта… щось схоже на реакт за духом, з jsx, але з нашими методами замість
  useState і тд", then "давай обидва").** React in spirit and JSX, with lurq's model and names: a component is
  created once and rendered many times, and its state is made in `create` with `Ctx`'s methods in camelCase
  (`ctx.signal`, `ctx.memo`, `ctx.onEffect`, `ctx.createInterval`, …). Two forms, both supported: a closure
  (`(ctx, props) => render`) and an object (`component({ create, render, onMounted, … })`) as the Rust trait is
  written.
- **Why.** lurq's model already has what hooks emulate: state that lasts in `Ctx`, signals that track their reads (no
  dependency arrays), props compared before a render. Its own names keep one vocabulary across Rust and JS, and a JS
  signal is a real lurq signal that Rust code can share.
- **What it changes.** Replaces "function components, hooks" in the entry below; the rest of it stands.
- **State.** Planned: [js-bindings.md](js-bindings.md) §3.3.

### JavaScript bindings

- **Question.** How should an app write lurq UI in JavaScript?
- **Decision (Ivan).** It should be in the style of React ("шось схоже до реакту"): function components, hooks, JSX.
  The engine is QuickJS through `rquickjs`. The bindings go in a new crate, `crates/lurq_js`, in this repository and
  workspace, released with `lurq`; they are not a feature of `lurq`. JSX and TypeScript are compiled inside
  `lurq_js` with oxc ("вбудовуємо oxc"), so no Node is needed.
- **Why.** The bindings depend on lurq's internals (`Ctx`, mounting, the builder macro) and on `ui`, whose API is not
  public yet and changes, so they have to change in the same pull request. lurq is released often, and a separate
  repository would always be a version behind. QuickJS interprets without a JIT, which iOS allows, and it is small.
  oxc is pure Rust and needs no toolchain beside cargo.
- **State.** Planned: [js-bindings.md](js-bindings.md), branch `feat/js`. Stage 0, the spike, done the same day
  (js-bindings.md §9), but for iOS. The hooks were replaced the same day by `Ctx`'s methods (the entry above).

## 2026-12-08

### Who hears the focus come and go (issue #367)

- **Question.** `on_focus` and `on_blur` were heard by one element, and which one depended on how the focus
  arrived. Tab told the nearest element at or above the control that had focus or blur handlers. A press on a
  text input, and `ElementHandle::focus`, told the input alone. `ctx.focus(&element_ref)` told the element of the
  ref and not the control in it. So a box with handlers around an input with none heard Tab and neither a press
  nor a focus given in code, and an input's own `on_blur` was not called where the focus had come through its box.
  The issue asks for one rule: the input's own handlers always, an ancestor's always or never, or a note in the
  docs if the capture is meant.
- **Decision (Ivan asked for the fix, 2026-12-08; Claude chose the rule).** The element that takes the focus and
  every element it is in hear it. `on_focus` is called as the focus comes into an element from outside it, and
  `on_blur` as it leaves the element for something outside it or for nothing; the outer hears it come first and
  leave last. It is the same for Tab, a press, the app's request, a focus group's arrows, and what had the focus
  leaving the tree. While the focus moves between two things in one element, that element hears nothing.
- **Why.** The other rule that is one rule, "the nearest element with handlers", makes what a wrapper hears
  depend on whether the control it wraps has handlers of its own, which a wrapper of another component's input
  cannot know: it is the case the issue is about. "Always" is the one a wrapper can rely on. Coming in and
  leaving, and not every move inside, is what such a wrapper wants to hear, and what the web's `:focus-within`
  says; a blur and a focus on each move inside was a side effect of telling one element.
- **What it changes.** An element with handlers around a control with handlers of its own now hears too (before,
  the control alone did). An element no longer hears a blur and then a focus as Tab moves between two controls
  in it. Which element shows the focus (its `focused` styles, its ref's `focused()`) is as it was.
- **Not taken.** What an open overlay holds is in its own layer, outside the element that declared it, so the
  focus going into a field's popover still leaves the field, as it did before. Counting a layer as inside the
  element it hangs from would be a second change of what components hear, with no issue asking for it.
- **State.** Built (PR #369).

### A cut window tab's title in a tooltip, a listbox option's tooltip that waits, a text of no size (issues #365, #366, #368)

- **Question.** A window tab whose title is cut showed no tooltip (#368). A `Listbox` did not read an option's
  `tooltip_when_cut`, which a select's list does (#365). A glyph a recipe styled to size 0 panicked in text
  layout (#366).
- **Decision (Ivan asked for the fixes, 2026-12-08; Claude chose the forms).**
  - **#368.** On by default, as the issue's first form: a tab strip is where titles are cut as a rule, and every
    browser and editor says them. `WindowTabs::title_tooltip_when_cut(false)` turns it off. The words in place
    of the title are `WindowTab::tooltip(&str)`, shown while the label is cut and not while it is whole, as the
    issue says. A tab of its icon alone draws no label: it shows the words it was given whenever the pointer
    rests on it, and nothing without them (an icon-only button says nothing by itself either). The tooltip is
    under the tab, since a title bar has no room over it. No tooltip while a tab is dragged.
  - **#365.** The option's own `SelectOption::tooltip_when_cut`, the setting the issue names second: it is
    there already, a select's list reads it, and an app that lists the same options in both writes it once. No
    setting of the listbox's own until one is asked for.
  - **#366.** A size of 0 lays out as nothing, the issue's first form, and not a refusal where the recipe is
    written: a style reaches the text engine from an app's own `Text` too, and from a scale of 0. A text whose
    font size is 0, negative or no number measures nothing and draws nothing; a line height of 0 keeps its
    glyphs; nothing in a style reaches cosmic-text as a 0 it panics on, the canvas's font too.
- **State.** Built (PR #369).

## 2026-12-07

### A search row in a select's open list (issue #360)

- **Question.** A select's open list could not be typed in: a letter jumped to the option that starts with it, and
  a long list (branches, languages, models) was walked by scrolling. The issue asks for an optional search row at
  the top of the panel that keeps the focus, filters by the label and the description, keeps a group's heading
  only over a group with an option left, says when nothing matches, and leaves the arrows, Enter and Esc working.
- **Decision (Ivan asked for it, 2026-12-07; Claude chose the forms).**
  - `Select::searchable(true)`, and `Select::search_placeholder(..)`, which turns it on too; `empty_text(..)` for
    what says that nothing matches. Parts `Search`, `SearchIcon`, `SearchInput`, `SearchPlaceholder` and `Status`.
    No `filter(..)` of the app's own: the label and the second line, by `contains` without regard to case, until
    one is asked for.
  - The options are filtered in the engine's list, not before it: every option is given to the engine, and those
    what is typed leaves out are `SelectOption::hidden`. The trigger then still says the chosen option while the
    list leaves it out, and the options keep their indexes, so the highlight and the choice stay on what they
    were on. A combobox filters before the engine, since its trigger is its input.
  - The row's input is a real text input in the list's layer with the real focus (the caret, a selection, paste,
    an input method), not keys passed on from the select: the runtime moves the focus into it as the list opens
    and back as it closes. The row is the engine's (`components::Select::search(row)`), over the scrolled options.
  - Tab closes the list and goes on from the select, as it does from a list with no row. Escape closes; it does
    not first clear what was typed. What was typed goes as the list closes.
  - A select told `focusable(false)` and searchable takes the focus for the row while its list is open, and gives
    it back to what had it (the editor its toolbar is over) as the list closes: a row that is typed in cannot be
    without the focus, and the other choice was a select whose search does nothing there.
  - `Combobox` and `MultiSelect` are typed in already and get no search row. The trigger shows no ring while the
    focus is in the row, whose caret says where the keys go.
- **State.** Built (PR #364).

### What a select's option holds besides its label, and how the options stand (issues #353–#358)

- **Question.** Six gaps of `ui::Select` a design with two-line options ran into: no room between the options
  of the open list (#353); no second part that follows the label and stays whole (#354); the elements of a
  two-line option always on the label's line, and no room between its lines (#355); the field's
  tooltip-when-cut saying the label only (#356); no recipe part for an option's icon (#357); no family of its
  own for an option's second line (#358).
- **Decision (Ivan asked for the fixes, 2026-12-07; Claude chose the forms).**
  - #353: a part `SelectPart::List` whose `gap` is the room between two options; `Group`'s `gap` is the room
    under a group's label, the list's unless told. Not an `option_gap` on `Panel`, whose `gap` is already the room
    under the trigger. The rooms are rows of their own in the list, so nothing changes where the gap is 0.
  - #354: `SelectOption::suffix(text)` and `SelectPart::Suffix` (its `gap`, 4, is the room after the label).
  - #355: `PartStyle` has no cross-axis alignment, and one is not added for one component: `SelectPart::Icon`
    with `justify(Justify::Center)` says the elements beside a two-line option stand in the row's middle. It
    holds for the leading and the trailing element alike. `SelectPart::Detail`'s `gap` is the room between the
    lines.
  - #356: the option's own tooltip words where it has them, else the label; no `Select::value_tooltip(..)`.
  - #357: `SelectOption::icon(name)`, which the select draws, since an element given with `leading` is built by
    the app and cannot take a recipe's size. `SelectPart::Icon` for the list, `SelectPart::ValueIcon` over it for
    the field; a width of 0 there shows none.
  - #358: `SelectOption::detail_font_family` (the issue's `description` is `detail` in the API).
  - The parts are `SelectPart`'s. `Combobox` and `MultiSelect`, which draw their lists with the same engine, take
    the options' new parts (an icon, a suffix, a detail's family) at the engine's defaults; their recipes gain no
    part until one is asked for. `Listbox` draws its options itself and draws none of the three.
- **State.** Built (PR #359).

## 2026-12-06

### Right to left: what mirrors, and what stays where it is written

- **Question.** lurq has no direction: its own layout engine puts x=0 at the left and a `Row`'s children left to
  right, and every name that says start or end (`Justify`, `Alignment`, `StackAlignment`, `Placement::*Start/*End`,
  `SheetSide`, `ColumnPin`, a part's `padding_start`) is resolved as left or right. Ivan asked to plan right to left
  for it. The first thing to settle is what a right-to-left subtree mirrors. Claude asked: as CSS and Flutter do
  (what is written physically stays physical, what is named start or end follows the direction), or as WPF and
  Win32 do (everything in the subtree is mirrored, `padding_left` and `.offset(x)` with it).
- **Decision (Ivan, 2026-12-06).** *As CSS and Flutter do.* `padding_left`, `border_left`, a corner by its name,
  `.offset(x, y)`, `.absolute(x, ..)`, `Sticky::left`, a transform, a shadow's offset and a gradient's angle are
  where they are written in either direction. What follows the direction: the order of a `Row`'s children (and of a
  wrapped line's, a grid's columns, a table's tracks), everything named start or end, and sides named so that are
  still to be added (`padding_start`/`padding_end` and their like on a node, sides of a `Placement`). Not the other
  asked: mirroring everything, which is less work for the components that write `padding_left` where they mean the
  start (85 places in 34 files of `ui/`), and breaks every component that places a thing from a measured rect or
  from where the pointer is (tabs, segmented, drags, sliders), and changes what an app's own code means without
  its saying so.
- **Why.** The names are logical already and only their resolution is physical, so most of `ui/` mirrors once the
  engine resolves them; code that measures and places stays right with no change; an app that never asks for right
  to left sees nothing.
- **Proposed by Claude with it, not yet answered by Ivan** (each is asked again where its work starts):
  - A `Locale` gives the app's direction where the app does not say one.
  - Text is aligned by its subtree's direction (`TextAlign::Start`, the default in place of `Left`), and a
    paragraph's own level stays what cosmic-text takes from its first strong character: an English line in a
    right-to-left subtree stands at the right with its last punctuation still after it. A base direction given to
    the paragraph is later work.
  - Out of the first version: lurq's own words in Arabic and Hebrew. Alt and an arrow for back and forward stay
    physical. Which side a window's buttons are on is checked for each platform when the window's bar is done.
  - What must not mirror (media transport, charts, code, the color picker's gradients) is held left to right by
    `.direction(Direction::Ltr)`.
  - Checked without reading Arabic: the direction with English text in the gallery, and a test that lays each
    gallery page out both ways and wants every box outside a held subtree at `W - x - w`.
- **The carrier (Ivan said to start it, 2026-12-06; its shape is Claude's).** The direction is a value of its
  own, `layout::Direction { Ltr, Rtl }`: the app's (`App::set_direction`), read while building as the theme and
  the locale are (`ui::current_direction()`, `Ctx::direction()`), and a subtree's own (`Ctx::in_direction`,
  `.direction(..)` on an element), carried through the layout as a theme scope is. Chosen on the way:
  - *The nearest element that says a direction is heard*, and a component's root is the node of two elements, the
    place it is mounted at and what its render returned: its own is heard before one said from outside, so a
    player that holds itself left to right stays so wherever it is mounted. A theme put from outside replaces the
    root's own; a direction does not.
  - *A layout is kept with the direction it was laid out in* and served in that one alone: an element given
    another direction lays what is in it out again with no walk to mark it.
  - *A layer is in the direction of where it is declared*, as it is in that theme.
- **Containers (Ivan said to start them, 2026-12-06; how is Claude's).** Every container lays its children out
  from its start and asks one function where that is from the left (`layout_engine/direction_scope.rs`,
  `from_left`): a row's cursor, a column's alignment, a stack's, a grid's columns, a table's tracks. A child's own
  offset and a place put outright are added after, so they stay physical. A tree that names nothing by a side is
  the mirror of itself, which `tests/layout/direction.rs` checks box by box.
- **Asked by Claude as the engine's next steps began, and decided by Ivan, 2026-12-06:**
  - *A padding by start and end is two more fields of `Padding`*, `start` and `end`, beside `left`, `top`, `right`
    and `bottom`. Not the other asked: `Padding` as it is, with the two kept apart on a node and in a state's
    style, which breaks nothing and runs a second way through everything a padding goes through. It breaks a
    `Padding` written as a literal of all four fields with no `..Default::default()`.
    *Asked again the same day, with what it costs, and kept.* `Padding` grows from 48 to 72 bytes, over its budget
    in `size_budget.rs`, and `Node` by the same 24; the smallest stack the debug regression test passes on
    (`scripts/stack-depth-probe.py`) went from 272 KiB to 336 KiB of 1 MiB, all of it the wider padding (the
    carrier and the containers left it at 272). Not the other asked then: two flags on the node, a padding of 48
    bytes that breaks nothing, where `padding_left` and `padding_start` share a slot. The budget is 72.
    *Chosen by Claude with it:* a side given by its name after one by start or end takes its place as left to
    right reads them (`padding_left` that of the start, `padding_right` that of the end). The components of
    `lurq::ui` give a part its padding by start and end and some then put a room over it with `padding_left`
    (an input's icon): left to right they are laid out as they were, and each is turned in its own step.
  - *A vertical scrollbar is at the left right to left*, at the end of a line as it is at the right left to
    right, and its gutter is cut from the left. Not the other asked: at the right in any direction.
  - *A scroll's `scroll_x` is from the start*: 0 is the content's right edge right to left, and it grows toward
    the end. `scroll_to_left` and `scroll_to_right` stay by the side, and `scroll_to_start` and `scroll_to_end`
    are added. What `on_scroll` tells is what the device sent, as before (Orchester reads its deltas). Not the
    other asked: 0 the left edge in any direction, with a right-to-left container scrolled to its end when shown.
- **A line and a corner (Claude's, 2026-12-06; not asked).** The engine has no line and no corner by start and
  end. A border and a corner radius reach the paint, a state's style and a transition by more ways than a padding
  does, and a corner radius is in every node, where 24 bytes more cost the stack what the padding did. A part of
  `lurq::ui` puts its `start_line` and `end_line` on the side of the direction it is built in
  (`current_direction`), and is built again when that changes; a component that rounds the corners of its start
  does the same when it is turned. An element that says `.direction(..)` with no `Ctx::in_direction` around what
  builds it is not seen by them: that is what `in_direction` is for. To be asked again if an app wants
  `border_start` on an element of its own.
- **Scroll, as decided above (how is Claude's).** The state keeps its offset by the content's left edge, as it
  did: what a device moves (a wheel, a finger with its rubber band and its pages, a bar's thumb, a drag near an
  edge) and what places the content and the thumb go by it untouched. What an app reads and sets is turned at
  the state's own methods (`scroll_x`, `set_scroll`, `scroll_by`, a page), and a layout keeps the content as far
  from its start as it was, which is what puts a right-to-left one at its right edge at first and holds it there
  as it grows. `scroll_left`, `set_scroll_left` and `scroll_sideways_by` are the offset and the move by the sides,
  for what places by them. An arrow key scrolls to the side it points at; Page Down goes toward the end. Left
  for their own steps: a multiline input's bar, a pager's keys and wheel, the back swipe, and the components that
  compare `scroll_x` with a place in the window (a table, tabs, zoom, a marquee).
- **A layer beside its anchor (Claude's, 2026-12-06; not asked).** Above and below, `Placement::*Start` and
  `*End` are the anchor's start and end in the direction the layer is declared in, turned into sides as the layer
  is placed (`Placement::by_side`); `Left*` and `Right*` name sides and stay. No placement by start and end
  beside an anchor is added: what opens toward the end asks `Placement::toward_end(direction)` where it builds.
  What a layer tells of where it was put is by sides. A layer at a point opens toward the end.
- **Keys (Ivan said to start them, 2026-12-06; how is Claude's).** A key that steps along a row steps the way the
  row runs: `FocusGroup::step` is told the direction its group was laid out in and reads ArrowLeft as ArrowRight
  right to left, so the next stop, a tree's row opened and the page after are toward the end. A row of menus and
  a `Pager` across do the same, and a pager's wheel. An arrow that scrolls goes to the side it points at, as
  decided with scroll. Alt with an arrow for back and forward is left as it is, and so is a trackpad's swipe
  through the history: what a platform does with them right to left was not looked up. A finger's gestures (the
  back swipe of a `StackOutlet`, a `SwipeRow`'s actions) are turned with those components, whose bars and
  arrows turn with them; a slider's keys with its track.
- **Text, asked by Claude as its work began and decided by Ivan, 2026-12-07:**
  - *A text is aligned to its start unless told*: `TextAlign::Start` is added and is the default, in place of
    `Left`. Left to right nothing looks another way; right to left a text is at the right of its box. `Left` and
    `Right` are those sides. Not the other asked: `Left` still the default, and `Start` only where it is written.
  - *A paragraph's own level stays what cosmic-text takes from its first strong character*, for now. An English
    line in a right-to-left subtree stands at the right and reads as it does left to right ("Hello!", where a
    browser with `dir=rtl` shows "!Hello"). Not the others asked: invisible marks put into the text before it is
    shaped, which move every byte offset of a caret, a selection and a cache; a patch to cosmic-text, which has
    no parameter for it in 0.19.
  - *An arrow moves the caret by the paragraph's direction*: in a paragraph that runs right to left, ArrowLeft
    goes to the next character and ArrowRight to the one before, and so do the word moves. Not the other asked:
    a move by the place on the screen, across runs of both directions, as macOS has it.
  *How (Claude's).* The glyph engine, its caches and a renderer know sides only: a text's and an input's style
  is turned into sides (`TextAlign::by_side`) where the layout engine takes it from the node, by the direction
  the node is laid out in, on its way to a layout and into a quad. A `Start` that reaches the glyph engine as it
  was written is read left to right, which keeps the fast paths that ask for a left-aligned text. `TextAlign::End`
  is the end of the element's direction too: it was cosmic-text's own, by each paragraph. The caret of a row with
  no glyph is where its text would start. Left for later: a selection across runs of both directions on one
  line is still one box. (A rich text's spans were left for later here too, and were turned the same day: see
  "A text of several styles, and a document" below.)
- **The components of `lurq::ui`, and a finger's gestures (Ivan, 2026-12-07: here, one after another, without
  stopping to ask; what each does is Claude's, not asked).**
  - *An icon that points along a line points the way the line runs.* `Icon` draws the other of a pair where lurq
    has it (the chevrons and the arrows to a side) and the glyph mirrored where it has not (`forward`, `reply`,
    `send`, `sign-out`, `enter`, `external-link`, the lists, a panel at a side), so every component that names
    `chevron-right` for "to the end" is right with no change of its own. `Icon::sided(true)` and
    `MenuItem::icon_sided(true)` are for one that names a side of the screen. Undo, redo, play and what turns are
    as drawn.
  - *What does not turn with a language is held left to right* (`ui::theme::held_left_to_right`, or
    `Ctx::in_direction` where it mounts): the players' bars with their volume, time and waveform, a chart's frame,
    a gauge, a sparkline, a block of code, a color picker, an angle slider, a signature pad, `Kbd`, a one-time
    code, and the view of a `ZoomScroll`, whose content is put back in the direction around it.
  - *What is named by a side of the window stays there.* A `DockLayout`'s frame is held left to right: its sides
    (`DockSide`), its splits, its strips, where a panel is dropped and where a flyout and a floating group stand
    are the window's, and every place it computes from the left stays true. What a group shows (its bar, its
    tabs, its panel), a strip's buttons and the app's empty view are built back in the direction around the
    layout. The same reading keeps a toast's corner, a floating panel's place and edges, a tooltip's side and the
    safe area by their sides.
  - *What is named start or end, or counted from a start, follows.* A slider across has its least value at the
    right and the arrow that points left steps it up; a switch's thumb, a rating, a splitter's panes, a carousel,
    a table (its pinned columns, its resize, its drop place, its range), a strip of tabs, a sheet and a drawer at
    `Start`, a tree's closed chevron. A drag that orders things (a document tab, a window tab, a table's column)
    reads which way they run from where they were laid out, not from the direction it was built in.
  - *Keys.* A handler of a component reads `KeyboardEvent::line_key()`, the key as a row that runs left to right
    has it; `KeyboardEvent::direction` is set as the key is told, from the direction the element was laid out in.
    A token input steps over a token by the direction of its text, as its input's caret goes.
  - *No place put outright from the start is added to the engine.* One component needed it, a property grid's
    divider, and it stands in a room over the rows that is laid out as a row. To be asked again if more do.
  - *A finger.* A `StackOutlet` slides the other way, takes its back swipe from the right edge and has its way
    back at the right with the chevron mirrored; a `SwipeRow` counts its content toward the end of its line, so
    `open` keeps its meaning (1 leading, -1 trailing); a floating tab bar's lens is placed from the bar's left
    edge with its places counted from the right. A finger from an edge goes back through the history from the
    edge the app starts at: this replaces "left as it is" above for the phone's edge. Alt with an arrow and a
    trackpad's swipe are still by their sides.
- **A text of several styles, and a document (Claude's, 2026-12-07; not asked).**
  - *A rich text's runs are turned into sides where the layout engine takes them from the node*
    (`spans_by_side`), as a plain text's style is: the glyph engine reads a paragraph's alignment from its
    first run, and its measure, its carets, the boxes of its links and its paint must be of one layout. Left to
    right the runs reach the glyph engine as they are written, which it reads from the left, so nothing is copied
    and nothing is laid out twice.
  - *A document is laid out from the left and mirrored when it is whole.* `Markdown` and a `RichTextEditor`
    are one text set by the input's engine, and everything a paragraph draws round its words (an indent, a
    number, a dot, a bar, a box and its band, a table's cells and lines, a task's box, the rooms kept for child
    nodes) is placed from the left by code that knows no direction. Not chosen: teaching each of those places
    a direction, which is every place in some 3,700 lines, each a way to put one thing on the wrong side. The
    layout is told it is mirrored (`InputConfig::mirrored`), is made as ever, and is then turned over across
    its width (`input_tokens/mirror.rs`): what a paragraph draws goes to the mirror of its place, and the words
    of a row go with their row, in the order they were shaped in, with their carets and the boxes a point is
    found in. What asks for such a layout gives its alignments on the other side (`TextAlign::other_side`), the
    input's and a cell's, so a row that is to end at the right is laid out at the left beside what its paragraph
    draws. A cell whose column says a side keeps that side; one that says none is at its start. A layout that
    is not mirrored goes through none of it. Known and left: a table wider than its document runs out at the
    left; a number is shaped as it is written ("1.").
- **A locale and the direction, asked by Claude as the last step began and decided by Ivan, 2026-12-07:**
  - *A locale does not set the direction.* The direction is the app's own, `App::set_direction`, as built: an
    app that sets an Arabic or a Hebrew locale sets its direction too. Not the other asked: a `direction` in
    `Locale` that makes the app right to left until the app says its own.
  - *lurq has its own words in Arabic and in Hebrew*: `Locale::for_tag("ar")` and `Locale::for_tag("he")`, with
    their plurals. Not the other asked: plural rules alone, the words left to each app. Claude writes them;
    Claude said they are worth a native reader's eye, which they have not had.
  *How (Claude's, not asked).* Arabic says two of a thing in a word of its own, which the four forms of a
  `Plural` had no place for: it has a fifth, `two`, with `PluralForm::Two`, `PluralRule::Arabic` and
  `Plural::five`. That breaks a `Plural` written as a literal and a `match` on the two enums. None of a thing is
  said in Arabic as a few of it are, so no sixth form. A form after one or two may say its number in a word and
  have no `{count}` ("صف واحد", "שורה אחת"); the tests ask for `{count}` in the forms that follow a number in
  figures (`Plural::counted_forms`). Hebrew has English's rule, with one said in a word. A week starts on
  Saturday in Arabic (most of the countries that write it; an app of another says its own) and on Sunday in
  Hebrew; Arabic months are the names from the Latin ones, written in full where another language shortens
  them; figures are the Latin ones. A keyboard's labels stay Latin, as in Ukrainian. The gallery's settings
  offer the language beside the direction.
- **State.** Built on `feat/rtl`: the carrier, the containers, a padding by start and end, a part's lines, scroll,
  a layer's placement, the keys of rows, a text's and an input's alignment and caret, a text of several styles, a
  document, the components of `lurq::ui` and a finger's gestures. Not turned yet: a selection across runs of both
  directions. lurq's own words in Arabic and Hebrew are written, not read by a native reader.

### A strip that keeps its selected tab whole cuts it at the last, and folds no tab that fits (issue #351)

- **Question.** With `WindowTabs::min_selected_whole` (#345) the selected tab was never cut: once every other child
  of the line was at its floor the strip ran under what follows it. The strip's floor also left out the More button
  where the strip, measured in the whole line's width, had folded nothing. And in the strip the selected tab stood
  whole while a tab that would fit at its least beside it was folded, leaving that tab's room empty.
- **Decision (Ivan asked for the fix, 2026-12-06; Claude chose the form, from the two the issue offers).**
  `min_selected_whole` means "whole while what is beside the strip can still give way", in two steps:
  - The strip gives way down to its selected tab whole with the More and the add button, and, in the last order of
    its line (`shrink_then(i32::MAX, Content)`), on down to that tab at its least width.
  - In the strip the selected tab is a two-step child too (`ContentOr(most)`, then `MinSize` in order 1). Where the
    tabs shrink (`ShrinkThenList`), a tab stands at its least while the selected one can still give way, so it is
    cut before a tab that fits leaves: the same tabs stay as without the setting, and the room the others give is
    the selected tab's first. Where they keep their width (`List`), every other tab leaves before it is cut.
  - In the engine, `ShrinkLimit::Content` as the first limit of a child with a second step counts what is in the
    child at its first floors, and everywhere else at its last; and a line that can drop a child counts its
    `drop_marker` in its content, read from what the dropped marker holds. The strip that keeps its selected tab
    has no `max_width(100%)`: it is measured at its own size, so its floors are counted from tabs that are whole
    (the percent was for the scrolling strip's own width in a column).
  - Not done: the selected tab strictly whole inside the strip until every other tab is folded (#345's first
    reading). It folded a tab that fits and left its room empty, which the issue reports as the defect.
- **State.** In work on `fix/issue-351`.

### Two-step give-way, a strip that keeps its selected tab, overlays under the title bar, and what is cut (issues #343–#349)

- **Question.** After #329 shared an order's shortfall by size, a `Tabs`' note no longer gave way first (#343). A
  title bar's leading button and a tab strip need a child to give way twice, and a strip to keep its selected tab
  whole while a neighbour can still give way (#344, #345). A tooltip above an anchor just under a `WindowChrome`'s
  bar is drawn under the bar (#349). A cut text says nothing of how wide it drew (#346), a `Field`'s description cut
  on one line can be read nowhere (#347), and `lurq_interact`'s points are in screenshot pixels while
  `lurq_resize` now takes logical ones (#348).
- **Decision (Ivan asked for the fixes, 2026-12-06; Claude chose the forms).**
  - #343: the end of a `Tabs`' line (note, the app's element) is in shrink order -1, down to its content
    (`ShrinkLimit::Content`), ahead of the tabs in order 0.
  - #344: `.shrink_then(order, limit)` on any line child: a second (order, limit) pair, taken once every child of
    the orders up to `order` is at its floor. An `order` not after the child's own is one step to the lower floor;
    it does nothing on a child that drops.
  - #345: `WindowTabs::min_selected_whole(bool)`, off unless told: the strip of the list modes is no less than its
    content (`ShrinkLimit::Content` down its lines), with the selected tab at its most (`ContentOr(most)`). Not a
    `ShrinkLimit` by a named part, which would be a new kind of limit for one component.
  - #346: `ElementRef::text_drawn_width()`, the issue's first option; the box is not shrunk to the ellipsis'
    end, which would change every line with a cut text.
  - #347: `Field::description_tooltip_when_cut`, **on** by default (the issue asks for it as the default; a cut
    description can be read nowhere else), and `Field::description_ref`. A description of two parts whose second
    must stay whole gives the second as a `description_action`.
  - #348: `lurq_interact`'s points stay screenshot pixels by default, the unit of every bound `lurq_read_tree` and
    `lurq_inspect` report (the issue took those bounds for logical; they are not); `unit: "logical"` takes the
    unit `lurq_resize` takes. The descriptions say both.
  - #349: every overlay placed by its anchor keeps clear of `WindowHandle::title_bar_inset` at the top and flips
    by the window less what it keeps clear of; one in the chrome's own layer has the whole window, as before.
- **State.** Built (PR #350). The strip's floor of #345 was changed the same day: see the entry of #351.

### A select's chosen value, cut, said whole; an option's tooltip only while its label is cut (issue #338)

- **Question.** `ui::Select` cut its chosen value with an ellipsis and gave the app no way to say it whole: no ref
  to its text, no tooltip while cut, as #327 gave `Button`. And `SelectOption::tooltip` showed whether the option's
  label was cut or not, so a short option said itself again. The issue asks for either a tooltip while cut or a ref
  to the value's text.
- **Decision (Ivan asked for the fix, 2026-12-06; Claude chose to match #327's `Button`).** Both, as the button has
  both: `Select::value_tooltip_when_cut(bool)`, off unless told, which says the chosen option's label whole while the
  field cuts it; and `Select::value_ref(ElementRef)` (the engine's `components::Select::value_ref` under it) for a
  tooltip of the app's own. `SelectOption::tooltip_when_cut(bool)` shows an option's tooltip only while the open list
  cuts its label. Not done: making `SelectTriggerState::label_type` public for a trigger of the app's own, which
  needs neither.
- **State.** In work on `fix/issue-338`.

### How a line's children give way: by size, the next orders before a drop, and a floor of the content or N (issues #329, #330, #331)

- **Question.** Three issues of one app about a single-line `Row` that overflows. #329: children of one shrink
  order shared the overflow by their shrink factors alone, so a short child beside a very long one was squeezed
  to nothing (and, apart from that, a child that grows gave way as a child of an earlier order did, and took
  the whole overflow of its own order: faults, fixed whatever was decided). #330: a child with
  `shrink_drop_below(size)` dropped as soon as its own order could not take the overflow, before the next order
  shrank at all, as its docs said; the app expected it to stand at `size` while the next order gives way. #331:
  no child could say "down to N, or my own width where that is less". Claude asked each.
- **Decision (Ivan, 2026-12-06).**
  - *The children of one order share the overflow by factor times size, as CSS does*: a long child gives more
    than a short one. Not the others asked: by factor alone as before, or by size only where a line says so.
    It changes how lines already written give way where children of one order have different sizes.
  - *A child with `shrink_drop_below` stands at its size while the next orders give way*, and drops only when
    the whole line, every order at its floor, still does not fit. Not the other asked: as documented, dropped
    before the next order shrinks. `ShrinkLimit::Drop` is as it was.
  - *`ShrinkLimit::ContentOr(N)`*: the floor is the lesser of the child's own size and N. Not the others
    asked: a setter of its own, or nothing new beside `App::measure_text`. `ShrinkLimit` holds a number now,
    so it is `PartialEq` and no longer `Eq`.
- **State.** In work on `fix/issues-328-336`.

### What the MCP tools say of a long text and take as a window's size (issues #332, #333)

- **Question.** `lurq_read_tree` cut every string at 80 characters with no mark, so a whole label read as a cut
  one. `lurq_resize` took physical pixels and called them "screenshot pixels": at a scale of 1.5 a window asked
  to be 720 by 480 was 480 by 320 in the layout's units. Claude asked what each does.
- **Decision (Ivan, 2026-12-06).**
  - *`lurq_read_tree` still cuts at 80, and marks the cut*: a cut string ends in an ellipsis and says how many
    characters were left out. `lurq_inspect` gives the whole. Not the others asked: every string whole, or a
    limit the call sets.
  - *`lurq_resize` takes logical pixels*, the units of the layout and of an element's bounds. Not the others
    asked: physical pixels said plainly, or a `unit` argument. It breaks a call that passed physical pixels
    at a scale other than 1.
- **State.** In work on `fix/issues-328-336`.

### A field's description beside its action, and an alert's long action (issues #335, #336)

- **Question.** A `Field`'s description or error with a `description_action` wrapped in the room the action
  left: a long error in a narrow field stood in a column of a word or two a line. An `Alert`'s action kept its
  whole width, so a long one squeezed the alert's words the same way. Claude asked what each does.
- **Decision (Ivan, 2026-12-06).**
  - *A field: both.* By default the words wrap across the field's width and the action comes after their last
    line; a setter keeps the words on one line, cut with an ellipsis, the action after them. Not the others
    asked: the setter alone, or the wrapping alone.
  - *An alert: the action gives way.* It shrinks, its label cut with an ellipsis, and the words keep at least
    half of the alert's width. Not the others asked: the alert putting the action under its words by itself,
    or that and the cut too.
- **State.** In work on `fix/issues-328-336`.

## 2026-12-05

### An option says more in a tooltip of its own, and a button's cut label can be said whole (issue #327)

- **Question.** An option of a `Select` whose label is longer than the list is cut with an ellipsis, and nothing
  says it whole: two long labels that differ at their end look the same. The issue asked for either a tooltip
  per option (the caller's, or one shown by itself while the label is cut) or a way to know that a label is cut;
  and said the same of `Button`, whose label gives no ref. Claude asked which, for each.
- **Decision (Ivan, 2026-12-05).**
  - *An option: the caller gives the tooltip*, `SelectOption::tooltip(text)`, shown for that option whether its
    label is cut or not. Not the others asked: one shown by itself while the label is cut, turned on on the
    select or always; or both.
  - *A button: a ref and a switch*, as a badge has them (`word_ref`, `tooltip_when_cut`):
    `Button::label_ref(ElementRef)` for a tooltip of the app's own, and `Button::tooltip_when_cut(true)`, which
    says the whole label by itself while it is cut. Not the other asked: the ref alone.
- **Decision (Ivan, 2026-12-06), of the option's tooltip.**
  - *It stands beside the list*, level with the option's row: at the list's end side, or at its start side
    where there is no room. It covers no other option. Not the other asked: over the row, as a tooltip stands
    over what it describes by default.
  - *The pointer and the keys show it*: the pointer resting on the option, and the highlight the arrow keys put
    on it, each after a tooltip's usual wait (`TOOLTIP_DELAY`). An option that cannot be chosen shows it under
    the pointer alone, since the keys do not come to it. Not the other asked: the pointer alone.
- **How it is built.** The list of a `Select`, a `Combobox` and a `MultiSelect` is the engine's, built by the
  pass and held by no component, so the tooltip is the engine's too: the select's state knows the option the
  pointer is on or the keys last highlighted, the pass that first builds the list with it starts its wait, and
  the pass after the wait builds the tooltip as a layer of its own beside the list, in the look of `ui::Tooltip`
  (`Tooltip::boxed`). It takes no pointer. A `Listbox`, which draws its options itself, and a `Transfer` through
  it, put a `Tooltip` placed at the option's end on the option. The description of the MCP tool
  `lurq_find_by_class`, which the issue named beside, lost its run of spaces, and so did three more strings.
- **State.** Built on `fix/issues-325-327`.

### An option of a select can have a font family and a typography role of its own (issue #326)

- **Question.** The options of a `Select` all draw their label in the one text style of the select's recipe: a
  sentence in prose among code identifiers is drawn in the mono family too. The issue asked for a text style
  per option, for its label in the list and in the trigger while it is the chosen one. Claude asked how an
  option says it.
- **Decision (Ivan, 2026-12-05).** Two narrow setters, named as a part's style names them:
  `SelectOption::font_family(FontFamily)` and `SelectOption::typography(TypographyStyle)`. The color, the row's
  size and the states stay the recipe's. Not the others asked: a whole part's text style
  (`SelectOption::text(|s| ..)`), or the family alone.
- **How it is built.** The engine's list and its default trigger draw the label in the option's type over the
  part's, read from the theme the select's style was resolved in; a `Listbox` and a `Transfer` lay it over the
  label part's. A role sets what a role of a part's style sets, and a family is over the role's.
- **State.** Built on `fix/issues-325-327`.

## 2026-12-04

### A component measures text, and a setting's text takes its least width from the recipe (issue #322)

- **Question.** A component could not learn how wide a string is at a text style (`measure_text` was the glyph
  engine's own), so a row that puts a value beside its words or under them could only count characters. And a
  setting's text (`ListItemView::setting_text`) was given a least width of 80 after the recipe, so no recipe could
  keep the text on one line before what is at the row's end goes under it. The issue asked for either of the two.
  Claude asked which.
- **Decision (Ivan, 2026-12-04).** Both: `App::measure_text(text, &TextStyle) -> Size`, from the shaping the
  layout uses; and the least width of a setting's text is the recipe's, 80 by default, where a recipe can say "the
  text's width on one line" in its place. Not the others asked: only the one or only the other.
- **How it is said.** The least is the `min_width` of `ListItemPart::Content` in the `Setting` state: 80 in lurq's
  recipe and where a recipe says none, and `Length::Auto` for the text's width on one line. The text is then its
  own size when the row's lines are broken, which #323 gave a growing child with no basis; alone on its line and
  longer than the row, it is broken in the row's width. `App::measure_text` is given a text's own style (a role
  of the theme, or a part's type resolved) and measures at the weights the theme's bold text draws.
- **State.** Built on `fix/issues-290-321-323`.

### A link's tooltip is shown in an editor that takes changes too (what was left of issue #290)

- **Question.** Of #290 the room before *New tab*, More's tooltip and a link's cursor were built in #292, and a
  link's look by its target in #295, in both editors. What was left: a link's tooltip
  (`MarkdownLinkPresentation::tooltip`) is the link's node's, and an editor that takes changes has no such node.
  Claude asked whether to build it, to close the issue without it, or to file it apart.
- **Decision (Ivan, 2026-12-04).** Build it now: the pointer over a link of an editor that takes changes shows the
  presentation's tooltip after the usual wait. The cursor stays the text's, and a press places the caret as before.
- **How it is built.** A link with a tooltip is a node of such an input too, for the pointer alone
  (`InlineLink::pressed` is false): the input places it on the link's words as they are now, it has no look under
  the pointer and is no stop of Tab, and a press on it is the input's. A disabled editor shows no tooltip. A link
  without a tooltip has no node there, as before.
- **State.** Built on `fix/issues-290-321-323`.

## 2026-12-03

### A component of the design system is put in the tree, not mounted: `mount(ctx)` goes

- **Question.** 83 components of `lurq::ui` have a `mount(ctx)` beside their conversion into an element. Ten
  of them declare their component as they are converted (`Element::component`: `Carousel`, `Lightbox`,
  `CodeBlock`), so `mount` does what `into()` does; 63 are built with no state by `into()` and keep their state
  only where they are mounted (a calendar its month, a picker whether it is open, a table its rows). Two ways
  into the tree for one component is what every change has to be made twice for, `focusable` the latest. Ivan,
  2026-12-04: "let us take the mounts off the components: we have `Element::component`, or the like". Claude
  asked what becomes of the method, what `into()` gives, and when.
- **Decision (Ivan, 2026-12-04).**
  - *`mount(ctx)` stays for one release, deprecated*, a thin alias of what `into()` does, and is removed in the
    release after. Not the others asked: removed at once, or left as it is with no mark.
  - *`into()` is always the mounted component*; `build(&theme)` stays the build with no state, for a theme's
    renderer and for tests. Not the other asked: `build` taken off the public API too.
  - *After `focusable`*: that work is finished as it is, and this one is a branch over it. Not the others
    asked: this one first, or both in one branch.
- **For an app that moves to it.** `.child(Calendar::new(..))` keeps its state where it kept none; an app that
  wants the build with no state calls `build(&theme)`. `x.mount(ctx)` becomes `x`, and warns until then. In the
  repository about 1,390 calls are rewritten (the gallery 688, the tests 467, the guide 116, `ui` itself 103).
- **State.** Decided; not started. It follows `feat/focusable`.

### Every control of the design system can be told to take no focus: `focusable(false)`

- **Question.** The engine's elements have `.focusable(false)`: the element never takes the focus, by a press,
  by Tab or by a request, and a press of it leaves the focus where it was while its handlers still run. The
  components of `lurq::ui` did not pass it on (`ui::Button` has `tab_stop`, which a request still focuses).
  Ivan, after #315: "this flag has to be added to all the elements that have a focus". Claude asked what it
  means on a component of several parts, whether a layer has it, whether a text field has it, and where the
  work goes.
- **Decision (Ivan, 2026-12-03).**
  - *On a component of several parts, both*: each of its items has the flag (`MenuItem::focusable`,
    `Tab::focusable`, an accordion's item, a row), and the component has it as the short way to say it of all
    its own stops (`Menu::focusable`, `Tabs::focusable`). What the app put in it (a tab's panel, a cell's
    button, an accordion's body) is not touched: it has its own flag. Not the others asked: the item alone, or
    the whole alone. (Asked first whether a menu could say it of each item by itself: it could not, an item
    had `disabled` alone.)
  - *Controls only; a layer has no such flag.* `Dialog`, `Sheet`, `Popover`, `Popconfirm`, `Lightbox`,
    `ActionSheet`, `CommandPalette` and what holds the app's content (`Card`) keep the settings they have
    (`initial_focus`, `keeps_focus`, `takes_focus`). Not the other asked: a layer that takes no focus as it
    opens and whose own controls take none.
  - *Text fields have it too*, all of them: one told `focusable(false)` shows its text and takes no caret.
    Not the other asked: no flag on a field, as `read_only` and `disabled` are there.
  - *On a branch of its own over #315's* (`feat/focusable`), a pull request of its own.
- **How the rest is built** (no choice of what a person meets was in it).
  - What a component told `focusable(false)` builds is built as unfocusable: every node of it, so that a press
    anywhere on it leaves the focus where it was, the panel it opens too (a select's list, a date picker's
    calendar): the focus stays in the editor a toolbar's control stands over. What the app built and handed
    in was built before, and is as the app made it.
  - A component that holds nothing but what the app gave it as elements (`Field`, `Fieldset`, `InputGroup`)
    has no stops of its own and no flag. `Toolbar` and `ButtonGroup` take their buttons and toggles as what
    they are, so those are theirs and go with them; an element a toolbar is given as it is stays the app's.
  - A component mounted where the scope is (`Ctx::mount`, `Element::component`) remembers it and renders in it
    whenever it renders: no host says it for itself. What the app builds when a component calls it (a tab's
    panel, a table's cell and detail, a property's own editor, a preview over a seek bar) is called outside
    every scope. A node told `focusable(true)` in the scope takes none.
  - What a renderer is given of an item says whether it takes the focus (`TabEntry::focusable`,
    `TreeRow::focusable`, `SwatchItem::focusable` and the like), and a tree's row that takes none is not where
    Tab comes into the tree, nor one the keys of a mounted tree step to. `Step`, whose fields are public, has
    the flag as a field and a `Default` of its own in place of the derived one.
- **Found, not done.**
  - `TreeItem::focusable` is read by `TreeView` alone: `Cascader`, `TreeSelect` and `ColumnView` build their
    rows of the same items and do not read it. Their own `focusable(false)` covers every row.
  - An option of a `Select`, a `Combobox`, a `Listbox` or a `Transfer` (`SelectOption`, the engine's) has no
    flag of its own, nor has a column or a row of a `Table`, a `Property` of a grid, a `CalendarEvent` or a
    `ToolbarCommand`: the component's flag covers them.
  - Which of the `Steps` takes the focus is the steps' own rule (the ones a person goes back to); the flag
    of a step takes it away from one of those.
  - The gallery's pages have the prop in their tables but for `Table`, `DataGrid` and the components with no
    page of their own name; no page has a demo of it.
- **State.** Built on `feat/focusable`.

### A layer that takes the focus as it opens shows it, after a mouse too (issue #315)

- **Question.** A dialog opened by a press of the mouse puts the focus on one of its controls, and no ring is
  drawn on it: the ring follows the kind of the last input, and that was a pointer. A confirmation then shows two
  buttons with nothing that says which one Enter presses; opened from the keyboard it shows the ring. The issue
  asked for a way for a dialog, or any code that moves the focus for a person, to have the focus it sets shown,
  as the web's `element.focus({ focusVisible: true })`. Claude asked which layers do it, whether the close button
  is one of the controls it is shown on, whether an app has the request too, and what a finger does.
- **Decision (Ivan, 2026-12-03).** Of the four that were choices:
  - *Every layer that takes the focus as it opens shows it*: a modal and an overlay with `takes_focus`, so a
    dialog, a sheet, a popover, a menu, an action sheet and the rest, not confirmations alone. Its cost was said:
    a menu opened by a press has its first item lit, as its look of a focus that is shown is its highlight. Not
    the others asked: a setting of the layer that `Dialog` and `Popconfirm` alone turn on, or `Dialog` alone.
  - *On whichever control the focus goes to*, the close button too, where a dialog has one and no control marked
    `autofocus`: the ring is where Enter and Space go. Its tooltip shows then, as it does when the dialog is
    opened from the keyboard. Not the other asked: no ring on the close button.
  - *An app has the request*: `Ctx::focus_visible(&element)` and `ElementHandle::focus_visible()`, beside
    `focus`. Not the other asked: the layers alone.
  - *Not after a finger or a pen*: a layer opened by one shows no ring until a key is pressed, as a phone has no
    Enter and draws no rings with no keyboard. `Ctx::focus_visible` shows the ring whatever the last input was:
    the app asked for it. Not the other asked: one rule for every pointer.
- **How the rest is built** (no choice of what a person meets was in it).
  - The focus that is shown is that one focus, not the kind of the last input: it is shown until the focus goes
    elsewhere or a pointer is pressed, as the ring of the keyboard is. What takes the focus after it by
    `Ctx::focus` follows the last input as before, and so does the focus a layer gives back as it closes.
  - `FocusHandle` has the request too, as it has `focus`.
  - The engine tells a finger's and a pen's press from the mouse's now, where it knew a pointer's. Before any
    input the last one counts as the mouse's, and as a finger's on iOS and Android: a dialog open as the app
    starts shows its ring on a desktop and none on a phone.
  - The guide said of a menu that, opened by the pointer, its first item has the focus unlit. The first
    decision here replaces that: it is lit.
- **State.** Built on `fix/issue-315`.

### What lurq writes to the app's log: a fault once at its level, the rest at DEBUG

- **Question.** Ivan asked for the log to be looked through, so that lurq does not fill an app's console. Of
  lurq's 96 lines outside its tests, eight places wrote without end: two at INFO for every future, stream or
  query that ended (`Tree::tick_futures`; Orchester's filter is `info,lurq=warn` because of them), two at WARN
  for what is no fault (a virtualized list given other items; a scrollbar's drag that found its list again
  after the list built its rows anew), and the rest at WARN or ERROR for a fault that is the same in every
  frame or layout (a dx12 renderer that cannot make its device or draw, more layer textures than a frame
  holds, a wgpu call of the app's that fails, a `GpuViewport`'s slot given a view it refuses, a hole in a
  virtualized list's rows, a layout left stale, an element ref given a second live canvas, an id that several
  elements have). Ivan asked whether all of it could go to DEBUG.
- **Decision (Ivan, 2026-12-03).** Not all of it, as Claude split it ("Як ти розділив"):
  - *What is no fault is at DEBUG*: the two lines of `tick_futures`, "items changed in place", "scrollbar drag
    target rebound", and the second line of a hole ("recent builds").
  - *A fault is said once at its own level, and at DEBUG while it repeats.* The first line of a run is at WARN
    or ERROR as before; the lines after it are at DEBUG until the fault is gone and comes again (a frame drawn,
    a layout with no hole, a canvas bound), or, where a place never learns that it is gone (the app's wgpu
    errors, a refused view), until another fault comes. Not the other way asked, everything at DEBUG: under
    `lurq=warn` a window left empty by dx12 would leave no line at all, and Orchester makes its error reports
    of ERROR lines.
  - *Nothing is written past `tracing`*: `biometry`'s `eprintln!` is an ERROR line.
- **How the rest is built** (no choice of what an app meets was in it). `core::fault_log` has the two things a
  place needs: `say_fault!(first, level, ..)` and `FaultRun`, which keeps what a place said last. A place that
  already knows its run (the list's `last_hole`, the layout's pass) keeps it itself.
- **Left as it is.** The targets outside `lurq` (`video::watch::lurq`, `video::timeline`, `layout-profile`), which
  a filter of `lurq=..` does not reach, and the prefixes that repeat a target in the line (`[lurq:reactivity]`,
  `[lurq/router]`): nothing was decided of them.
- **For an app that moves to it.** One that watched for these lines at WARN or INFO (a test that counts them by
  level) reads them at DEBUG: `RUST_LOG=lurq::vlist=debug`, `lurq::reactivity=debug`, `lurq::scroll=debug`.
- **State.** Built on `fix/log-noise` (#316).

### A text input that takes the focus moves no scroll, unless it is set to (issue #313)

- **Question.** A text input taller than the viewport of the scroll round it, with a title above it, is focused
  by the app (`Ctx::focus`, `TextInputController::focus`) while the scroll is at the top: the page jumps by the
  height of the title, the input's top to the viewport's top, though the caret and the place pressed were in
  view. It is the rule of #272's neighbour ("one larger than the viewport that is partly out of it is brought
  in by its edge that is in view"). The issue asked for the caret to be revealed and not the box. Claude asked
  what an input that fits its viewport should then show.
- **Decision (Ivan, 2026-12-03).** "No need to move the scroll at all: that is for phones. It should be in the
  input's settings." Asked then of the two that were choices:
  - *The setting has three values, and by default the on-screen keyboard is what moves the scroll.*
    `RevealOnFocus::WithKeyboard` (the default): a focus moves nothing, and an input the on-screen keyboard
    comes up over, or takes the focus under, is scrolled into view over it, as it was. `Always`: every focus
    the app asks for scrolls the input into view, as every one did before. `Never`: neither does. Not the
    other way asked: one flag, off everywhere, which a phone's app would set on each of its inputs.
  - *Tab and Shift+Tab still show the input they come to*, whatever it is set to: a walk by the keys that
    left the focus out of view would have a person type blind. Only a focus the app asks for is what no
    longer scrolls. Not the other way asked: no focus of a text input scrolling, Tab's too.
- **How the rest is built** (no choice of what a person meets was in it).
  - It is a setting of the engine's `TextInput` (`reveal_on_focus`), and of `Input`, `Textarea` and
    `RichTextEditor` over it. What is no text input is scrolled into view by a focus as before.
  - Where the scroll does move, it shows the input's box by the rule it had (CSSOM View's "nearest", #272):
    the caret is not what is revealed.
- **For an app that moves to it.** One that relied on `Ctx::focus` or a controller's `focus` to bring a text
  input into view on a desktop sets `reveal_on_focus(RevealOnFocus::Always)`, or asks for the scroll itself
  (`Ctx::scroll_into_view`).
- **State.** Built on `fix/issues-311-312`, with the two under it.

### What a round trip still lost after #310: issues #311 and #312

- **Question.** Two more of the same day, of `RichText::from_markdown(..).to_markdown()`: a definition of a link
  that is not inlined (no link uses it, or it is the second of its label) was kept at the top level (#288, #309)
  and lost in a quote, an item of a list, a `<details>` block or a footnote, and after a list (#311); a
  `<details>` block was written back with `open` alone of its attributes, its `<summary>` with none, and one
  with no summary, with nothing in it, with a comment before its summary or that nothing closes was written
  back with a summary nobody wrote, `<summary>Details</summary>`, and a `</details>` added (#312). Ivan sent
  the two with "these too".
- **Decision (Ivan, 2026-12-03).** Asked of the three that were choices:
  - *A definition in a block is a thing of its own where it stands* (#311), as one at the top level is (#288):
    an object kept as it is written, in the quote, the item, the `<details>` block or the footnote it stands
    in, and the rest of the block is edited as ever. Where it cannot be put so (a definition of several lines
    in a quote, one before the first paragraph of an item), the whole block is kept as it is written. Not the
    other way asked: every block that holds such a definition one thing an editor does not take apart.
  - *A `<details>` block whose tags say more than `open` is kept whole* (#312): the editor holds it as it is
    written, one thing it draws as a document does and does not take apart, and writes it back byte for byte.
    No type changes. Not the other way asked: what the tags say in the types (`MarkdownBlock::Details`,
    `ParagraphKind::Summary`), as a fence's `info` is, the block still edited.
  - *A `<details>` block with no summary, with nothing in it, with a comment before its summary, or that
    nothing closes stays a details block in a document and is kept whole in the editor* (#312). `Markdown`
    shows it as it did: a block that folds, under "Details" where it has no summary, holding what follows it
    where nothing closes it. The editor keeps it as it is written. Not the other way asked: the parser reading
    such a block as HTML, its tags blocks of HTML and what stands between them blocks of the document, which
    an editor would edit and a document would not fold.
- **How the rest is built** (no choice of what a person meets was in it).
  - The parser says, to `RichText` alone, where each block is written, the blocks it holds too, which
    `<details>` blocks say more than is read of them, and where every definition of a link is, the second of a
    label too. Nothing of it is in the public types.
  - A list ends where its last item does: pulldown-cmark's range of a list ran over the definitions written
    after it, so they were taken for a part of the list and lost.
  - What is written back is read again, and each definition must stand in it where it stood in the source; a
    block where one does not is kept whole.
  - Whether a link uses a definition is asked by reading the source with another label in the definition, not
    without the definition: a definition between two lists keeps them two, and taken away it made them one, so
    it was held to be used, and was lost.
  - A `<details>` block's tags in capitals are still written back in small letters: only what they say is
    looked at.
- **Found, not done.**
  - A summary's own markup (`<summary><b>S</b></summary>`) is read as its words and written back with none:
    the words are kept, the tags are not. It is not in #312, and making such a block one the editor does not
    take apart is a choice of its own.
  - Text on the line after a block of math (`$$`, `x`, `$$`, then a line of words with no blank line between)
    is kept as it is written with the line end before it: the first save writes an empty line more than the
    second, so the two differ. It is so on `master` (`ba026ff2`), and Markdown reads no definition there.
- **State.** Built on `fix/issues-311-312`.

### What the first app found of the two alike: issues #304 to #309

- **Question.** Orchester moved its brief to the document and the editor that are alike (the entry under this
  one) and filed six issues the same hour: a `<details>` block written with no blank line after its summary read
  as an empty document (#304), a double press on a document opened by its press selected nothing (#305), a press
  on a block of HTML put the caret at the document's end (#306), a link at a row's end broke otherwise read than
  edited (#307), a mark of a sentence had no look of its own in one kind of document (#308), and a fence lost
  the words after its language as it was written back (#309). Ivan sent the list with no word more: they are to
  be fixed.
- **Decision (Ivan, 2026-12-03).** Claude built a way for each and wrote it here as its own; Ivan: "what
  decisions without me". Asked then, of the four that were choices:
  - *What stands beside the tags of a `<details>` block in their block of HTML is read as Markdown* (#304), as
    what stands between them after a blank line is: `<details>`, its summary, a list and `</details>` on lines
    one after the other are a details block that holds a list. CommonMark and GitHub read that text as HTML,
    with no mark in it; here it is the block a person meant, and an editor holds it and writes it back with the
    blank lines every reader takes. Not the other way asked: the text as HTML, the block one thing an editor
    does not take apart.
  - *A document and an editor both keep a link on one row* (#307). The document stays as it was (the word
    joiners in a link's words); the editor that is typed in learns it. Claude had built the other way, a link
    with no runs breaking as any words in both, because the text typed in has no byte it does not say and so no
    joiner: that is not taken. The layout is told instead (`TokenChip::whole`): the words of a link are one
    word to what breaks the rows, and a span of their own, so a link wider than a row is broken at the same
    glyphs typed in as read.
  - *Each mark of a sentence has a part of the recipe* (#308), all four and not the struck one alone: `Bold`,
    `Italic`, `Underline` and `Strikethrough` give its words a color and a type over the theme's mark, and
    `InlineCode` its type too (it had a fill, a radius, a room and a color). Parts are styled by state, so a
    mark's look in one kind of document is a rule of the recipe for that state, in the document and in the
    editor alike. A link has none: its looks are the link's presentation.
  - *A fence keeps what it says after its language, in the types* (#309): `MarkdownCodeBlockKind::Fenced` has
    it beside the language (`info`), and a line of code keeps the whole of what its fence says
    (`ParagraphKind::Code`'s `language`, whose first word `ParagraphKind::language` gives, and the rest
    `ParagraphKind::fence_info`), so that the block stays lines an editor edits and is written back as it was
    read. It breaks code that names the variant's fields. Not the other way asked: the types as they were, and
    such a block one thing an editor does not take apart.
- **How the rest is built** (no choice of what a person meets was in it).
  - #304: a `<details>` nothing closes holds what follows it to the end of what it stands in, and a `<summary>`
    or a `</details>` of no open block is HTML as it is written: no source reads as an empty document. A
    reference to a footnote or to a link's definition in text beside the tags is not found, as that text is
    read by itself.
  - #305: a run of presses goes on over the text that took the place of the one pressed: a press on another
    text at the same point, in time, counts on where the text pressed before is gone from the tree. Two texts
    that both stand keep their own runs, as before.
  - #306: a line of HTML shows the words it says, and a press is among them where they stand in the line; a
    block kept as it was written, or a line whose words are not in it as they are shown (an entity), takes the
    caret at its start.
  - #309: the second definition of a label, which Markdown reads past, is kept as it is written, as a
    definition no link uses is (#288).
- **For an app that moves to it.** `MarkdownCodeBlockKind::Fenced` has a field more (`info`;
  `MarkdownCodeBlockKind::fenced(language)` makes one with none), and `RichTextEditorPart` four variants more.
  `ParagraphKind::Code { language }` matched by hand holds the whole of what the fence says: the language is
  `ParagraphKind::language()`.
- **State.** Built on `fix/issues-304-309`.

## 2026-12-02

### `Markdown` and `RichTextEditor` look the same and behave the same

- **Question.** After step 3 the two are laid out by one engine, and still differ: `Markdown` takes its look from
  `ThemeMarkdown` and the editor from its recipe (step 3's "the looks stay two", decided by Claude), and a block
  of code is a `ui::CodeBlock` in `Markdown` and lines of text in the editor. An app that shows one document in
  both (Orchester's brief, `theme/recipes/documents/brief.rs`) keeps two tables of the same values by hand.
- **Decision (Ivan, 2026-12-02).** "We need the same behaviour and the same look of these two." Asked which of
  the two sources stays, and what a block of code is while a document is read:
  - *The look is the editor's recipe.* `Markdown` is drawn from the parts and the states of the
    `RichTextEditor` recipe the editor is drawn from. `ThemeMarkdown` and `MarkdownProps::theme` are deprecated.
    This replaces step 3's "the looks stay two".
  - *Read, a block of code is `Markdown`'s.* In `Markdown` and in an editor that is read only it is a
    `ui::CodeBlock`: it scrolls sideways, folds and has its button to copy. Edited, it is lines of the text.
- **Decided by Claude in the work, to be confirmed.**
  - *One builder.* What builds the looks of a document's paragraphs and marks from the recipe is one thing both
    call (`ui::rich_text_editor::DocumentLook`). The marks of a sentence are the theme's (`Theme::text_marks`),
    with the recipe's `InlineCode` part over its code; what those leave unsaid is the design system's: a key as
    `ui::Kbd` draws it, a tag as a secondary `ui::Badge`, a picture as `ui::Picture`. What neither has (a link's
    hovered and focused looks and its tooltip, the number of a footnote's reference, the rule over the
    footnotes, a caption, the gap beside a box, the scale of a table's type) both take from the theme's
    `ThemeMarkdown`: the same in both.
  - *The recipe has a part for each level of a heading* (`Heading4` to `Heading6`, 16, 14 and 12 in the muted
    foreground), and a heading's `underline` is a line under it. Before, an editor drew every level under the
    third as the third; a document has six.
  - *An editor that is read only draws its document as `Markdown` does*, by the same code
    (`components::markdown::ReadState`, which the `Markdown` component is made of too): its value written as
    Markdown and read to be shown, in the editor's own recipe as it resolved it. So it is a document while it
    is read: no caret and no focus of its own, a selection that goes through it with the texts round it, a
    footnote at the end under its number. Its highlights, told in the bytes of its value, are drawn where the
    document shows those bytes (`Shown`: a line of the value for a line of what is shown). The controller gives
    the document (`value`) and says where a byte of what is shown stands; it takes no change.
  - *What this costs, and what keeps it small.* The text that is typed in is not on the screen while the
    document is read, so the history of what was typed does not outlive a time it is read. A press on the
    document is where the caret starts once the editor takes changes again, so an app that opens a document for
    editing by a press on it (Orchester's brief) loses nothing of that.
  - *`MarkdownProps` takes the recipe's states and rules* (`state`, `part_style`, `rules`), as the editor does,
    so that an app that draws a document in a state of its own draws it so in both.
- **Asked and decided (Ivan, 2026-12-02, after the work above was shown).**
  - *The numbers of the recipe stay the editor's*: 14 on rows of 18, 10 between blocks, headings of 28, 22, 18
    and, new, 16, 14 and 12. The document's former numbers (15 at 1.65, 16 between blocks) are not brought back.
  - *Code in a sentence is `ui::InlineCode`'s, in both*: its fill, its room and its type, where the theme's marks
    say nothing of code. This replaces "the marks of a sentence are the theme's" for code that the theme left as
    lurq gives it; a theme that sets its mark of code is still obeyed, and the recipe's `InlineCode` part is over
    both.
  - *The history of what was typed outlives a time the editor is read.* The cost named above is not accepted.
    Built as: the steps of undo and of redo of the text, and its caret, are taken from its input as the document
    starts to be read (`TextInputState::history`), and given to the input that is mounted when the editor takes
    changes again, where the text is still the one they are steps from. No input stays mounted out of sight.
  - *An editor that is read only is a stop of Tab*: its box takes the focus, by Tab and by a press, and the keys
    pressed there are heard round the editor; what it shows in it is still a document. For it a press on a text
    input that is a document focuses what the document is in, as a press on any text that is read does.
- **For an app that moves to it.** What it set in `ThemeMarkdown` for blocks (headings, lists, tasks, quotes,
  tables, notes, the room between blocks) it sets on the parts of the `RichTextEditor` recipe, once, for both.
  A document it drew with `MarkdownProps::theme(..)` in a look of its own takes that look as a state of the
  recipe (`MarkdownProps::state`).
- **State.** Built on `feat/markdown-on-the-input`: `Markdown` is drawn from the recipe, an editor that takes no
  change shows its document by `Markdown`'s code, and a test holds the two to the same quads for a document of
  every kind of block (`tests/ui/markdown_editor_parity.rs`).

## 2026-12-01

### Step 3: blocks in blocks are edited, and `Markdown` is the editor that takes no change

- **Question.** After step 2 the editor still kept as it is written whatever holds a block in a block (a list in
  a quote, code in a note, an item of several blocks), a block of HTML and a block of math; and `Markdown` still
  had its own renderer. Asked whether to begin step 3, Ivan: "why do you stop when it is not all done".
- **Decision (Ivan).** Finish it: everything is edited, and `Markdown` is drawn by the editor's engine alone.
- **Decided by Claude in the work, to be confirmed.**
  - *In two parts, each merged by itself.* (3a) Blocks in blocks. (3b) `Markdown` on the input's engine, its own
    renderer removed.
  - *3a, the model.* A paragraph says the blocks it stands in beside what it is:
    `ParagraphKind::Within(Nest)`, a path of `Container`s (`Quote`, `Note(sort)`, `Details`, `Footnote(label)`,
    `Item { depth }`) outermost first and the kind inside them, kept once for the app's life so that the kind
    stays `Copy`. The kinds there were stay what they were: `Quote` is body text in a quote, `Note`, `Detail`
    likewise, and a path that ends so is written as them (`ParagraphKind::within` makes the one form). `Item` is
    what an item holds besides its first paragraph: a second paragraph, code, a quote; a list in an item is still
    items one list deeper. A footnote's first paragraph is `Footnote { label }`, what follows in it is
    `Within([Footnote(label)], ..)`. A line (`Line`) says no path: it goes on its paragraph.
  - *3a, drawn.* The engine draws the boxes a paragraph stands in as frames, outermost first
    (`ParagraphFormat::frames`): each keeps room before and after what it holds and above and under it, and
    draws a fill, an edge, a bar and the band over it. A quote's bar, a note's fill, bar and title, and a
    `<details>` block's edge are frames, whatever they hold; a table, a block of code, a list are laid out in the
    room the frames leave.
  - *3a, two more kinds.* `ParagraphKind::Math`, a line of a block of math (`$$`), drawn as a block of code
    named `math`, as the document drew it; `ParagraphKind::Html`, a line of a block of HTML, its source edited
    as it is written.
  - *3a, keys.* Enter goes on in the blocks the paragraph stands in; in an empty paragraph, and Backspace at the
    start of one, it leaves the innermost.
  - *3b, the input.* A `TextInput` may be a document (`TextInput::document`): it takes no change, no focus and
    no caret, and is a `document` to what reads the tree; where it is selectable it is one of the selectable
    texts of the page, selected through with the texts round it and copied with them, as `Markdown`'s leaves
    were.
  - *3b, `Markdown`.* `MarkdownProps` keeps its API. It reads its source into a `RichText` with nothing kept as
    it is written (it writes nothing back), and builds the input with `ParagraphStyles` made from its
    `ThemeMarkdown`. Its links are the nodes of the input, with their tooltips; a task's box tells
    `on_task_change`; a footnote's reference jumps to it; `fit_content` is the input as wide as its text;
    `list_view` draws a list as an element over its paragraphs. `rendered_text` is the input's text.
  - What an editor still keeps as it is written is what does not read back the same (the safety net of #280):
    drawn by `Markdown`, which is now the same engine.
  - *3a, as built.* A tool of the bar that is no block (a list, a heading, code) makes and takes away its kind in
    the blocks the paragraphs stand in (`RichTextController::set_paragraph_leaves`); `set_paragraphs` still says
    the whole kind. A mark typed in a block makes a block of it. A box's room after what it holds is
    `ParagraphStyle::indent_end`. A block of HTML is drawn as body text, so that it is as high written as the
    text it says is where the document is read. Not done: an item that starts with what is no paragraph (a
    heading, code) is read as an empty item that holds it; Enter in an empty paragraph an item holds leaves the
    list, and starts no item.
  - *3b, the looks stay two.* `Markdown` is drawn from its `ThemeMarkdown` (and the recipes it drew on: the
    quote's, the callout's, the code block's, the checkbox's), the editor from its recipe: an app keeps both
    knobs. The defaults of the two say the same, and a test holds a document as high read in `Markdown` as in a
    read-only editor. Not one source for both: either would take a knob from every app that set it.
  - *3b, in this order.* (1) `TextInput::document`, done. (2) `RichText` read to be shown (`Reader::shown`: no
    block kept, a block of HTML as the text it says, footnotes at the end by their numbers, a reference its
    number). (3) `ParagraphStyles` from a `ThemeMarkdown`; the marks of a sentence by their form (a key, a tag,
    math), which the input draws as code today. (4) `MarkdownProps` builds the input: links with the app's
    hooks, tooltips, tasks, code blocks, pictures, `list_view`, `fit_content`, highlights, `rendered_text`.
    (5) The old renderer goes, and the tests that read its nodes read the input.
  - *3b, found in the work (2026-12-02), and what was done of each.*
    - *A block of code scrolls sideways and paints the lines in its window.* The input wraps a line of code and
      paints every line. In a document a block of code stays a `ui::CodeBlock`, an element in a paragraph of its
      own (an object of the input, `InlineObjectKind::Code`), as a picture is: it keeps its scroll, its fold and
      its window. Its code is in `rendered_text`, a highlight in it is the block's, and a copy of the document
      over it takes its language and its code.
    - *A task's box is a checkbox and a summary a button, to the keyboard and to what reads the tree.* Asked
      whether to give them back as nodes, Ivan (2026-12-02): "give them back". A task's box is a `ui::Checkbox`
      in the room of its paragraph's marker (`TextInput::marker_elements`), read only and in the state
      `read_only` unless the app takes its change. A summary is a node on its words that turns its block, a
      link of the document's own (`#details:N`): a stop of Tab, Enter turns it, a button with `a11y_expanded`
      to a tool. A mounted document keeps which blocks were turned, and is rendered again as it was turned. Tab
      walks a document's stops in the order of its text, whichever kind each is.
    - *A list's number, a note's title, a footnote's mark are no texts of the tree.* The engine draws them. They
      are read from the layout (`DecoratedInputLayout::labels`, with `-` for a bullet's dot), which is what a
      copy takes before a paragraph it copies from its start.
    - *Ctrl and a drag adds a selection in another paragraph of the same document.* One document is one text.
      Asked whether to give it back, Ivan (2026-12-02): "give it back". A text keeps the selections a press with
      the key held was made beside (`TextState::keep_selection`): they are drawn and copied with the one that is
      made, each on its line. It holds in any selectable text, not in a document alone.
    - *Links.* What a document shows of a link beyond its words (the marks that keep its runs after its words in
      a paragraph of either direction, the joiners that keep it on a row, the runs the app puts after it) is put
      into the input's text as bytes the text does not say (`TextInput::generated`, `markdown/presented.rs`):
      laid out and drawn, in no copy, under no selection, in nothing that reads the text. A sentence with a
      link has no directional control of its own. The look of a link under the pointer or with the focus is
      painted over the layout and lays nothing out again; the line under a link has the color and the thickness
      its style gives it.
    - *The way back from a footnote* is an arrow after its first paragraph, a link of the document's own
      (`#fnref:label`), where the document is mounted; a short line stands over the footnotes
      (`ParagraphStyles::footnotes_rule`). A jump scrolls to a byte of the document's text
      (`Ctx::scroll_range_into_view`, which takes a text input now).
    - *`list_view`.* What the app returns is an object of the document where the list would be
      (`InlineObjectKind::View`); `MarkdownList::inlines` and `blocks` each build a document of their own in it,
      whose links, tasks, `<details>` blocks and blocks of code have their place among the document's
      (`styled_text::Counts`), and whose text is in `rendered_text` where the list is.
    - *`fit_content`.* The input is as wide as its text. A block of code is then as wide as its own lines while
      the width is found, and as wide as the document after (`TokenChip::stretches`).
    - *A long document.* It is one layout: it draws the glyphs and the fills in the band its clip shows
      (`DecoratedInputLayout::glyphs_between`), and its links are placed in one reading of the layout. Two
      searches that read a long text through for each of its paragraphs were made to start from its end.
    - *Different from the renderer that went, on purpose.* A picture's caption is plain text, whatever marks its
      alternative text has. A table's head is one fill, not one a cell. A task's box is not copied; a bullet is
      copied as `- ` and a footnote after its number. A document's paragraphs are no elements of the tree: a
      test reads them from the layout.
- **State.** 3a built on `feat/markdown-is-the-editor` (#302). 3b built on `feat/markdown-on-the-input`: the
  renderer of `components/markdown` is gone (`blocks.rs`, `paragraph.rs`, `link_block.rs`, `bidi_paragraphs.rs`,
  `document_text.rs`), every suite passes on the input's engine, and the gallery's Markdown page was looked at.
  Merged together, so that the thread is not settled before the work is done.

### A note, a `<details>` block and a footnote are edited in the editor

- **Question.** The rest of step 2 of "`Markdown` is drawn by the editor's engine": after tables, the editor still
  kept a note (`> [!WARNING]`), a `<details>` block and a footnote as they were written. Ivan, asked whether to go
  on to them after the tables: "finish it".
- **Decision (Ivan).** They are edited in `RichTextEditor`.
- **Decided by Claude in the work, to be confirmed.**
  - *Each is a kind of paragraph,* as a quote and a cell are. A note is a run of `ParagraphKind::Note(NoteKind)`
    under the band that says its title, in the color of its sort; a `<details>` block a `Summary { open }` and,
    under it, its `Detail` paragraphs; a footnote a `Footnote { label }`, its label before it. No block in a
    block: one that holds more than paragraphs (a list in a note, code in a `<details>`) is still kept as it is
    written, as a quote that holds a list is.
  - *Drawn as `Markdown` draws them:* a note as a callout with a bar (its fill, its icon and its title in the
    tone of its sort, the title from `Locale::editing`); a `<details>` block as a box, its summary on the bar's
    fill with a chevron before it; a footnote with `[^label]` in the room before its text.
  - *A `<details>` block folds where the editor is read, not where it is edited.* Read (`read_only`), what a
    block holds takes no room until a press on its chevron opens it, and the press changes nothing of the
    document: it is how this editor shows it. Edited, every block is shown open, so that its text is there to
    edit, and a press on the chevron turns what the document says (`<details open>`), one step of the undo.
  - *Keys.* Enter in a summary starts what the block holds; Enter in an empty paragraph of a note or of a block,
    and Backspace at the start of one, make it body text, as they do in a quote. Enter at the end of a footnote
    starts body text.
  - *Typed.* `[!NOTE]` and a space at the start of a quote's paragraph makes it a note (any of the five words);
    `[^1]:` and a space at the start of a paragraph makes it the footnote 1. An app's `/` menu runs
    `set_paragraphs`.
  - A summary is plain text: Markdown reads no mark in one, so a mark put on it is not written.
  - `[^1]` typed in a sentence refers to the footnote: it is kept as it is written, not as brackets of plain
    text.
  - The parts of the recipe: `Note`, `NoteTitle`, `NoteMark`; `Details`, `DetailsSummary`, `DetailsMark`,
    `DetailsContent`; `Footnote`, `FootnoteMark`. The colors of a note are its sort's, as a callout's are. A note
    and an open block are as high edited as read (a test holds them within a pixel and a half, on lines of one
    height).
  - With it, `TextInput::folds_details`, and the engine's band over a run takes a title and an icon.
- **State.** Built on `feat/editable-notes-details`. Looked at in the gallery (Rich Text Editor, "Notes, details
  and footnotes"). With it step 2 is done; step 3 (`Markdown` is the editor that takes no change) is not begun.

### A table is edited in the editor: its cells are paragraphs

- **Question.** Step 2 of the entry under this one. The editor kept a table as it was written, an object drawn by
  `Markdown`: one box the caret went past. Ivan: "everything must be editable, tables and so on", then "go on".
- **Decision (Ivan).** A table of a document is edited in `RichTextEditor`.
- **Decided by Claude in the work, to be confirmed.**
  - *A cell is a paragraph of the document, of its own kind* (`ParagraphKind::Cell { column, header, align }`). A
    table is a run of cells: its head, then its rows, each as many cells as the head has. So one text, one caret,
    one selection, one undo, and a find or a highlight runs through a table as through any text. Not a grid of
    inputs, and not an object with an editor in it: either is a second caret and a second history.
  - *The input keeps a table whole.* Whatever an edit leaves, the cells after a head are counted into its rows.
    A break between two cells is never removed or typed: Backspace at the start of a cell and Delete at its end
    remove nothing; a selection through cells clears what it covers of each and keeps the cells; a table that a
    selection covers whole goes with it; a line break pasted into a cell is a space.
  - *Keys.* Tab and Shift+Tab go to the next cell and the one before, and Tab in the last cell adds a row. Enter
    goes to the cell under, and from the last row to the paragraph after the table, which is made where there is
    none: the way out of a table that ends a document. Up and Down stay in the column.
  - *Commands* on `RichTextController` (and `TextInputController`): `insert_table(rows, columns)`,
    `change_table(TableChange)` (a row or a column beside the caret's cell, its row or its column removed, the
    column's alignment, the table removed), `caret_cell()`. A tool of the bar, `RichTextTool::Table`, is not
    among the default ones, as the divider's is not; its word is `Locale::editing.table`.
  - *A table pasted into a line* stands in paragraphs of its own: its first cell does not go on from the text
    before the caret. Pasted into a cell it is that cell's text.
  - *Drawn by the input's engine,* as `Markdown` draws its table: columns of one width that fill the input's, a
    line between two, the head on its fill, every other row striped, an edge with round corners, a cell's text in
    the middle of its row's height. A cell's text is laid out by the same paragraph layout as any paragraph, in
    the cell's width. The parts of the recipe are `Table`, `TableHeader`, `TableCell` and `TableStripe`; where a
    cell's part says no size, its type is the content's at the scale the theme's Markdown gives a table
    (`ThemeMarkdown::table_header`, `table_cell`), so a table is as high edited as read (a test holds the two
    within a pixel, on lines of one height).
  - *Written as it was read.* A table no one changed is written back as its source wrote it (its bars, its dashes,
    its spaces); a changed one in the editor's own form, `| a | b |` under `| --- | :-: |`. What a source wrote is
    remembered for the app's life by what the table says, the newest 512: two documents with the same table are
    written with the form of the one read last, which is the same table.
  - Not in this step: a cell holds one paragraph (no list, no block of code, no second line); columns are not
    resized; a table of more columns than the input has room for (40 a column) is cut at its edge;
    `Markdown`'s own table is still its own nodes, in the same look.
- **State.** Built on `feat/editable-tables`. Looked at in the gallery (Rich Text Editor, "Tables").

### `Markdown` is drawn by the editor's engine, a step at a time

- **Question.** After #294 to #297 a page still moved in Orchester as the caret came in: `Markdown` and
  `RichTextEditor` are two renderers of one Markdown. Ivan: "both work with Markdown, why do they look otherwise?",
  and then: do the rework inside lurq, on the editor's render, since everything is to be editable, tables too.
- **Decision (Ivan).** One renderer, the editor's. Rework `Markdown` inside lurq, not the app round it.
- **Decided by Claude in the work, to be confirmed.**
  - *In steps, each merged by itself.* (1) One engine for a paragraph's text. (2) What the editor only keeps as
    it is written becomes editable in it: tables first, then `<details>`, notes, footnotes. (3) `Markdown` is the
    editor that takes no change, and its own renderer goes. Not in one step: the editor draws a table through
    `Markdown` today, and a document that is a text input takes the focus, a caret and a selection of its own,
    and is a `textbox` to what reads the tree, which every app that shows a document would feel.
  - *Step 1, what it is.* A paragraph of a document (a paragraph, a heading, an item's text, a quote's, a cell's)
    stays a `RichText` leaf, and is laid out and painted by the engine a styled input lays its text out with
    (`node::typeset`): the same rows, the same room round code. Measured before: plain paragraphs already broke
    alike at every width; those with code in them did not. The leaf keeps what it was to everything else:
    selected across leaves, highlighted, copied and read as text, its links nodes on their words.
  - *A box at the start of a row stands inside the row, in both.* The editor hung the room before code that
    starts a row into the margin, "as a document draws it" (#280); a document does not, and the board's keys
    stand inside their line. The editor now does as the document: this is what moved the row in Orchester's
    screenshots. The engine's `hangs` is gone.
  - *A box's room.* A box (code, a key, a tag) is a style's padding in the engine; the room that the theme's
    `box_gap` adds beside a space is outside its fill (`TokenChip::margin`). No joiners or spaces of no width are
    put in the text for it any more.
  - *A link's state is painted, not laid out,* as before: the quad carries the colors of its words
    (`QuadContent::DecoratedInput::ink`). Its underline and the line through text are drawn from the boxes of
    its spans, with the font's own metrics, as they were.
  - *A highlight and a selection cover glyphs:* not the room of a box beside them, and not the space a wrapped
    row ends with.
  - Not done in this step: a paragraph cut with an ellipsis is still rich text; markers, indents and a quote's
    bar are still `Markdown`'s own nodes, in its theme's values, which an app keeps equal to its editor's.
- **State.** Step 1 built on `feat/markdown-text-on-the-input-engine`.

### A read-only rich text editor stands in for `Markdown` (issues #294 to #297)

- **Question.** Orchester reads a document in `Markdown` and edits it in `RichTextEditor`, and the two draw the same
  Markdown differently, so the page moves when the caret comes in. One component for both, the editor with
  `read_only(true)` while the document is read, lacks four things `Markdown` has: a link followed by a plain press
  (#294), a link's look by its target (#295), a block of code drawn as `ui::CodeBlock` draws it (#296), and fills
  behind ranges of the text (#297).
- **Decision (Ivan).** Fix the four ("ось ці треба пофіксити").
- **Decided by Claude in the work, to be confirmed.**
  - *The editor's hooks are `Markdown`'s, with the same signatures*, so that an app gives both one closure:
    `link_presentation(Fn(&MarkdownLink) -> MarkdownLinkPresentation)`, `on_link_open_aside(Fn(&MarkdownLink,
    &MouseEvent))`, `code_blocks(Fn(CodeBlock, &MarkdownCode) -> CodeBlock)` and `highlights(TextHighlight..)`.
    `on_link_click(Fn(&str))` stays what follows a link.
  - *Links (#294).* In an editor that takes no change each link is a node of the input, as a `Markdown` link is a
    node of its paragraph (`NodeKind::InlineLink`, placed on the link's rows): a stop of Tab that a plain press and
    Enter follow, with the pointer cursor, `link` to what reads the tree. A followed press is the link's alone: it
    moves neither the caret nor the selection, and goes no further up (an `on_click` around the editor is not
    told). A middle press, or a press or Enter with Ctrl/Cmd or Shift, is told to `on_link_open_aside` with its
    press where the app gave one, and follows nothing. An editor that takes changes keeps Ctrl+click, and the
    caret a plain press places.
  - *A link's look (#295).* The presentation's style is the link's in both editors, read only or not, over the
    paragraph's type in place of `ThemeTextMarks::link`; its hovered and focused states, its ring, its tooltip, its
    cursor and `pointer_only` are of the link's node, so of the editor that takes no change. What it leaves unsaid
    is the theme's Markdown's (`link_hovered`, `link_focused`, `link_focus_ring`, `link_radius`). `text()` draws the
    words as the text around them with nothing to press. Trailing runs are not drawn: an editor's text is its
    value, and a run after a link is no part of it. A state's `underline_color` is not drawn apart: an input's
    line is in its text's color.
  - *Code (#296).* This takes back "no copy button, no fold and no `bar_meta` in the editor" of the entry on a
    block of code's language (#245). With `code_blocks`, a run of code is drawn from the `CodeBlock` the hook
    answers with: its frame, its row height, its code's type and room, its tokens' colors (kept in step as the
    code is typed), and its own bar (title, meta, copy button, with the check after a copy) as an element of the
    input over the room the run keeps for it. The lines stay the input's text. The fold is the read-only
    editor's: past its lines the run's paragraphs take no room, and the block's own *Show all* row stands under
    them; an editor that takes changes shows every line. Line numbers, picked lines, `wrap(false)` and a greatest
    height are a `CodeBlock`'s own and are not drawn: the editor's lines wrap. Without the hook a run is drawn as
    before, from the editor's `CodeBlock` and `CodeBar` parts.
  - *Fills (#297).* `TextInput::highlights` and `RichTextEditor::highlights`, in bytes of the text: a fill per row
    a range covers, as high as the row's line, over a mark's own fill and a block's, under the selection and the
    glyphs. Not drawn while the text is masked or an input method composes over it.
  - *The order of Tab in an editor that is read*: the box, then its links in the order of the text, then the
    buttons of its blocks of code (copy, the fold), not each where it stands in the document. They are the
    input's children in the order they are built; left so until asked.
- **State.** Built on `feat/issues-294-297`.

### A round trip keeps unused link definitions and a line break's spelling (issue #288)

- **Question.** After #280 two things still changed on a save: a definition of a link no link uses
  (`[r]: https://x.y`) was dropped, and a line break written as two spaces was written back as `\`.
- **Decided by Claude in the work, to be confirmed.**
  - *Unused definitions.* A definition outside the blocks that the source reads the same without is kept as it
    is written, a block of its own where it stands; definitions on lines one after the other stay one block. A
    definition a link uses is not kept apart: the link carries its destination, and a block kept as written that
    refers to one carries it, as before.
  - *Line breaks.* `ParagraphKind::Line` becomes `Line { spaces: bool }` (`ParagraphKind::line()` is the `\`
    one, which Shift+Enter makes), so that the spelling lives with the line through edits, undo and the
    clipboard, as the kind does. `Line` was not released yet (0.81.0 does not have it), so nothing released breaks.
- **State.** Built on `fix/issue-288`.

## 2026-11-30

### A token input's placeholder after its tokens (issue #285)

- **Question.** A `TokenInput` showed its placeholder only while its text was empty; a list's text holds its items,
  so after the first chip the prompt for the next one (*Add a task…*) was gone.
- **Decided by Claude in the work, to be confirmed.** `TokenInput::placeholder_after_tokens(bool)`, off by default
  so that inputs drawn today stay as they are, over `TextInput::placeholder_after_tokens` for any input with
  tokens. Where on, the placeholder is drawn where the caret at the end of the text stands, in the placeholder's
  type, while the text holds a token and nothing but spaces after the last one, and not while an input method
  composes. It is a mark drawn over the input, no part of the value: not copied, the caret before it, a press on it
  puts the caret at the end; a test finds it as a text quad after the last chip.
- **State.** Built on `fix/issue-285`.

### What `RichText` cannot hold is kept as it is written (issue #280)

- **Question.** `RichText::from_markdown(source).to_markdown()` still changed a stored document: a hard line break,
  nested lists, an ordered list's start, an item of several blocks, a heading, a list, code or a table in a quote or
  an item, a footnote, an admonition, `<details>`, math, `<kbd>`, inline HTML, link and image titles (issue #280).
- **Decision (Ivan).** Fix it ("фікси"), after the plan: first nothing is lost, then nested lists made editable.
- **Decided by Claude in the work, to be confirmed.**
  - *Every block is checked.* A top-level block is read into the editor's flat paragraphs only where what that
    writes back parses as the same block; any other is kept as it is written, an `InlineObjectKind::Markdown`
    object of its own paragraph, as a table is since 0.80. The whole document is checked the same way after, so
    two blocks that would run into one (two lists) are kept too. "The same" is Ivan's measure from the issue: a
    soft break and a space, neighbouring text, an indented and a fenced block with no language, the line end after
    HTML, and an image tag's attributes in any order.
  - *What stays editable text.* A link's title (`SpanStyle::link_title`) and a picture's (`InlineObject::title`).
    Math (`$x$`) and `<kbd>` are inline code of their own form (`SpanStyle::code_form`, `CodeForm::Math`/`Kbd`),
    drawn as code and written back as they were. An inline HTML tag, a footnote reference and `<br>` are code of
    the form `CodeForm::Source`, shown as they are written and written back verbatim.
  - *What is kept whole.* An item of several blocks, a heading in an item, a quote that holds more than
    paragraphs, a list or code in a quote, a note, `<details>`, `$$`, a footnote definition.
  - *`RichText::keeps(source)`* says whether the round trip reads the same, for an app to open a document read
    only where it does not.
- **Second step: nested lists, list starts and hard breaks are edited (Ivan chose the form).** Where the depth, the
  start and the line live: in `ParagraphKind` (Ivan), so that edits, undo and the clipboard carry them as they carry
  kinds; `ParagraphKind::Bullet` becomes `Bullet { depth }`, `Ordered { depth, start }`, `Checklist { checked,
  depth }`, with `bullet()`, `ordered()`, `checklist(checked)` for the outermost, and a new `Line` kind.
- **Decided by Claude in the work, to be confirmed.**
  - *Depth.* An item is at most `ParagraphKind::MAX_DEPTH` (8) lists in, and at most one list deeper than the
    item before it. It is drawn where the text of the item it is in starts (that item's indent added to its own),
    and numbered in its own list. Only the first item's `start` counts.
  - *Keys.* Tab in an item moves the items the selection touches one list in, Shift+Tab out
    (`TextInputController::indent_items`); in an item Tab never moves the focus. Enter in an empty item in an
    item, and Backspace at its start, take it out one list. Making an item an item of another list keeps its depth.
    `5. ` typed starts a list at 5.
  - *Line breaks.* A hard break starts a paragraph of the kind `Line`, a line of the paragraph before: drawn as it
    is, with no marker and no room before it, written `\` and a line end (with the item's room or `> `). Shift+Enter
    makes one; Enter after one starts the next item or paragraph of its owner; Backspace at its start joins it.
    `<br>` stays code written as it is.
- **State.** Built on `fix/issue-280`.

### Opening beside on a tree's rows, a sidebar item with its press, and a document's links

- **Question.** `on_open_aside` (a middle press or Ctrl/Cmd+press opens a place beside what is open, as a browser's
  new tab) was missing where Orchester opens places: a `TreeView`'s rows had none, `SidebarItem`'s handed over no
  press so Shift (a tab switched to) could not be read, and a `Markdown` link had no such press of its own
  (issue #275).
- **Decision (Ivan).** Do it.
- **Decided by Claude in the work, to be confirmed.**
  - *`TreeView::on_open_aside(|row, press|)`*, the rule `ListItem`'s: the middle button, and the platform's key
    with a press or Enter. In a tree of any number of selected rows Ctrl with a press adds the row to the
    selection, as it did: there only the middle button asks for a row aside. Such a press neither selects nor
    activates the row.
  - *`SidebarItem::on_open_aside` takes the press* (`impl IntoMouseEventHandler`, as `ListItem`'s): a handler that
    took nothing is now written `|_| ..`. The design system's API is not public, so it changes in place.
  - *`MarkdownProps::on_link_open_aside(|link, press|)`*: a middle click, or the platform's key with a click or
    Enter; the link is not followed (`on_link_select` is not called, the router not navigated).
    `on_link_activate`, where it is set, is still told of every press first.
- **State.** Built on `feat/issue-275`.

### A focus that covers its page stays; a selection's release is heard; a table kept in an editor

- **Question.** Orchester's page editor (a `RichTextEditor` that takes a `Markdown` page's place) met three gaps.
  Focusing an editor taller than the scroll view around it jumps the page to the editor's top (issue #272). A press
  that drags a selection reaches no `on_mouse_up`, so an app's bar over the selection hears nothing of it (#273).
  `RichText::from_markdown` drops tables, so the first edit saves a page without them, and the editor wraps a
  sentence with inline code elsewhere than the document does (#274).
- **Decision (Ivan).** Fix the three.
- **Decided by Claude in the work, to be confirmed.**
  - *Scrolling into view follows CSSOM View's "nearest"*: an element larger than the viewport that covers it moves
    nothing; one partly out of it is brought in by its edge that is in view. The focus does not scroll to the caret
    instead of the box: an editor just put in a page's place has its caret at its start, and going to it would be
    the same jump.
  - *The release that ends a text-selection drag goes on to what is under the pointer*, as the web's `mouseup`;
    only the click stays held back after a drag that selected. `RichTextEditor::on_caret` is `TextInput::on_caret`
    for the editor: told each move of the caret or change of the selection, by the mouse, a key or the app.
    What the release's handlers render again is laid out before the click is told: an app that draws its bar
    again on the release rebuilt the editor's input, which then found no link or picture under the click.
  - *A table, and a block of HTML that is no image, is kept as it is written*: an object of its own paragraph,
    `InlineObjectKind::Markdown`, whose source is its Markdown. `to_markdown` writes it back as it was; the editor
    draws it as `Markdown` does, in the editor's type, as wide as its line, with no handle to resize it. It is not
    edited inside. A child of an input that takes no width by itself is laid out in the line's width.
  - *Inline code and the words after it are laid out by one rule in both*: the cause was cosmic-text shaping the
    rest of a word after a mark in the mark's face (a comma after code took the code's monospace width). The text no
    mark styles is now a span of its own. The two keep their own looks (`ThemeMarkdown` and the editor's recipe or
    `ThemeTextMarks`); with the same values they give the same lines.
  - Not done: telling an app what `from_markdown` changes (a `<details>`, an admonition, a nested list, footnotes are
    still made paragraphs of the editor's kinds). Left until asked.
- **State.** Built on `fix/issues-272-274`.

## 2026-11-29

### A read-only Markdown document's task boxes in the disabled look; a task list's own line height

- **Question.** A task's box (`- [ ]`, `- [x]`) in a Markdown document without `on_task_change` takes neither the
  pointer nor the focus, but is drawn as an enabled checkbox: a reader takes it for a control that does nothing,
  and the app cannot ask for another look (issue #269).
- **Decision (Ivan).** Do it as Claude proposed: without `on_task_change` the box is built `disabled(true)`, and is
  also in the checkbox's state `read_only`, which a theme's rules for `Checkbox` can draw apart from a disabled
  checkbox's. A document whose app takes the change keeps today's look.
- **Why.** The document is read only exactly where it has no handler, so no flag of its own is needed; the disabled
  look is the system's for what takes no input, and a reader of the screen is told the box is unavailable too.
- **Decided by Claude in the work, to be confirmed.** The issue's comment asks for a task list's own line height (a
  design draws items 18 high, 12 apart). `ThemeMarkdown::task`, a `MarkdownInlineStyle` applied to every task's
  words before `task_done`, empty by default: its `line_height` sets a task's lines, the box centered on the first,
  with `task_item_spacing` the room between two tasks. A style, not a lone height, so that a task's type can change
  as a heading's or a quote's does.
- **State.** Built on `feat/issue-269`. It changes the look of every read-only document with tasks: its boxes are
  dimmed.

## 2026-11-28

### Back and forward with the focus outside the content; a list item's leading by its title, and a slot on the title's line

- **Question.** Orchester met three gaps. A `NavigationCommand` with the focus on the window chrome's caption buttons,
  or anywhere nothing on the way out from the focus has a handler, is taken by nothing, though the content has
  `on_history_back` (issue #264). A `ListItem`'s leading element is always in the middle of the row, away from the
  title of a row whose description wraps (#265). Nothing goes before the title inside the text's column, so what is
  under the title cannot start under a status dot (#266).
- **Decision (Ivan).** Do them in one PR.
- **Decided by Claude in the work, to be confirmed.**
  - *Where nothing on the way out from the focus takes the command, it goes on from the last element with a handler
    for it*, as with nothing focused, before the routers elsewhere. It does so wherever the focus is, not only on the
    chrome's buttons: those buttons are a layer of the window, outside the content, as a title bar's own buttons
    are, and no rule tells them apart from any focus whose way out hears nothing. A handler on the way out from the
    focus still comes first, and the origin the event names is still the focus.
  - *`ListItem::leading_align(LeadingAlign)`*: `Center` (the default), `Top` (the leading's top is the text's) and
    `FirstLine` (the leading is in the middle of the title's line, against an empty line in the title's type beside
    it; what is taller than that line stands at the text's top). It is an enum, not a style: the engine's flex rows
    have no `align_self`. Where the leading stands apart from the row's other children, the default renderer lays it
    with the text in a row of their own, which the row aligns where it aligns the text: what is at the end stays in
    the row's middle, or at its top under `trailing_at_top`. Under `trailing_at_top` the leading is `Top` unless told,
    as before.
  - *`ListItem::title_leading(element)`*, part `title_leading`, on the title's line before the title in the text's
    column, 8 from the title (its end padding). What is under the title (a subtitle, the description, a detail)
    starts under it. `leading` stays as it is.
- **State.** Built on `feat/issues-264-266`.

## 2026-11-27

### A select's list plays its panel's enter and exit

- **Question.** A select's open list is built by the runtime from `SelectStyle`, which keeps `SelectPart::Panel`'s
  fill, edge, padding, shadow and size but not its `enter` and `exit` (issue #261): a theme that makes menus and
  popovers fade and move in from their trigger gets a select that opens and closes at once beside them.
- **Decision (Ivan).** Do it (the issue): the list plays the panel's `enter` as it opens and its `exit` as it closes,
  kept until the exit ends, by the side it opened on, as a `Menu` picks its side state.
- **Decided by Claude in the work, to be confirmed.**
  - *The side is a state of the panel, by `TooltipSide`'s names*, as a menu's and a popover's: `bottom` where the
    list opened under its trigger, `top` where it flipped over it. The select resolves the panel with each on, and
    the runtime, which places the list, plays the one of the side it placed it on. Under reduced motion it plays its
    `reduced_enter` and `reduced_exit` where it says them, as any part does (`PartStyle::motion`, shared with the
    nodes of a recipe).
  - *A list closed and opened again while it leaves is the one open*, as any layer is: there is one of it.
  - *The design's list stays still*: the board gives the select's list, as a menu's, no motion, so the default recipe
    gives the panel none. A combobox's and a multi-select's lists are drawn by the same code, and play their
    panel's the same way.
- **State.** Built on `feat/issue-261`.

## 2026-11-26

### Pages' gaps: link triggers and wiki links, a tree's menu, drag and element label, an editable's end, a tag after a range, a list item's end at the top

- **Question.** Orchester v2's Pages (F2-05) and Settings › Environment (F2-08) met gaps (issue #258): typing `[[` or
  a key's prefix in a rich text editor cannot open a list of links; `[[/slug]]` and `[[/slug|words]]` are read as
  text; a tree's row has no context menu, cannot be dragged to move it, and takes only text as its label; an
  editable has no end slot for an *Enter* key cap; Markdown has no tag after a marked range; a list item's end
  centres on a row that grows under its title.
- **Decision (Ivan).** Do them (the issue and its comment).
- **Decided by Claude in the work, to be confirmed.**
  - *`Editable::end(element)`* stands over the end of the field while it is edited, as a password's eye does; the
    field's text keeps clear of the width of the part `end`, 40 unless a recipe says.
  - *`ListItem::trailing_at_top(true)`* stands what is after the text at the top of the row, by the title, in place
    of its middle, and what is before the text with it: a row's alignment across is the row's, not each child's (the
    engine's flex rows have no `align_self`). A flag, not an alignment: the middle and the top are the two the board
    draws.
  - *`TreeItem::label_content(element)`* stands in the label's place and width; the label's text stays the row's
    name to what reads the tree and to typeahead. What it holds is in no focus group of the tree's: the arrows and
    letters typed in a field there are the field's, and Enter the field takes does not activate the row.
  - *`TreeView::context_menu(|value| items)`*, as `DocumentTabs::context_menu`: the row's own `ContextMenu`, opened
    by the secondary button, a long press, the Menu key and Shift+F10. The app gives the items, which may be the
    ones its ⋯ button opens; the tree does not reach into that button. The secondary button does not select the
    row. The items are asked for only while the row's menu is open.
  - *`TreeView::on_move(|dragged, target, position|)` with `TreeView::can_move(..) -> bool`* and `DropPosition`
    (`Before`, `Inside`, `After`): a row dragged past 4 px over another shows a line before or after it, or the row
    marked as the one it goes into; letting go tells `on_move`. The tree refuses a row into itself or what it holds;
    `can_move` refuses the rest (into an archived folder), and a refused *inside* falls to before or after by the
    half of the row the pointer is in. The callback answers while the pointer moves, not only at the drop, so a
    refused place is never drawn.
  - *A tree keeps its menus and its drag by its id* (or its key) where it is built anew by what holds it, as a
    context menu keeps its point: two trees with these in one window are given ids. What it keeps is of the thread
    that builds the window (two apps in two tests never share it) and only of the rows it showed last.
  - *A dragged row's line is laid over the row's content in a stack*, from its chevron to its end, at its top or its
    bottom (part `drop_line`, 2 high in the ring's color); the row it goes into is ringed (state `drop_target`) and
    the row dragged faded (state `dragged`). Nothing follows the pointer: the row stays where it is until the app
    moves it.
  - *Wiki links are read where asked for*: `MarkdownOptions::wiki_links` and `parse_markdown_with` beside
    `parse_markdown`, which reads `[[x]]` as text as before; a new inline `MarkdownInline::WikiLink { target, words }`.
    `MarkdownProps::wiki_links(|target| title)` reads them and turns each into a link to its target as it renders, its
    words those after `|`, else the app's title, else the target: a page renamed shows its new title without a new
    parse. A press is a link's (`on_link_select`, `on_link_activate`, else the router for `/slug`); no kind of its own
    is told, the target is the link's destination.
  - *A tag is `<tag>changed later</tag>`*, read as `<kbd>` is, a new inline `MarkdownInline::Tag`, drawn in a
    secondary badge's box (`ThemeMarkdown::tag` for its type). The range before it is marked with `highlights`, as
    a diff view marks it now. Its words are the document's, as a key's are: a highlight's fill is not drawn over
    presentation spans, so a tag that is not words would draw no box.
  - *`RichTextEditor::link_trigger(LinkTrigger::new("[[", offers))`*, any number of triggers of any length, each with
    its `LinkOffer`s (a list narrowed by what is typed, contains and case-insensitive, or a function of it; 8 at most).
    A trigger that starts with a letter or digit (`KON-`) starts a word; one that starts with a mark (`[[`) works
    anywhere. What is typed after it has no space unless the trigger says `.spaces(true)`, is 64 characters at most
    and is in the caret's paragraph. Where two overlap, the one that starts first wins. None opens in code, in a
    link, in an editor read only or disabled, or without the focus. The list hangs from the trigger's start, as
    `Mentions`' does, in parts of the editor's own (`offer_panel`, `offer`, …) copied from `Mentions`' recipe, 280
    wide for a line of description. Its keys (arrows, Enter, Tab, Escape) go before the editor's only while it has
    an offer to choose; Escape keeps that trigger closed. A choice puts the link with no space after it.
  - *The editor remembers a wiki link in the span's style*, `SpanStyle::wiki: Option<WikiLink>` beside `link`:
    `Titled(title)` where its words are the app's title, `Worded` where the source gave them. It goes with the style
    through undo, splits and copies; changing or taking off the link clears it. `to_markdown` writes `[[target]]`
    while the words are still the title and nothing else marks them, else `[[target|words]]`, and `[words](target)`
    for a target the wiki form cannot hold. A new pub field: code that builds `SpanStyle { .. }` without
    `..Default::default()` breaks (none in the repository does).
  - *Wiki links in the editor are asked for*: `RichText::from_markdown_with_wiki_links(source, title)` loads them,
    `RichTextEditor::wiki_links(title)` reads them in what is pasted; `RichText::from_markdown` reads `[[x]]` as text.
    The editor does not title a loaded document again: the app loads it with the same resolver.
  - *Not done*: `[[/slug]]` typed by hand stays text until a trigger or a paste makes it a link; the system clipboard
    has the Markdown of a wiki link only where the selection has other marks too; the app is not told which offer
    was chosen beside `on_change`.
- **State.** Built on `feat/issue-258`.

## 2026-11-24

### Motion a recipe could not make

- **Question.** Tabs' line and a segmented control's fill could not slide, a fill or an edge that comes or goes
  appeared and vanished at once, reduced motion still ran fades, a select's states changed at once, a chevron could
  not turn, nothing public opened rows in place, a short text could not change by a fade, and a theme could not
  choose its skeletons' shimmer (issue #248, and its comment).
- **Decision (Ivan).** Do them, without breaking the current API.
- **Decided by Claude in the work, to be confirmed.**
  - *No fill and no border are values a transition runs from and to*, as no shadow and no outline were: a fill fades
    in from its own color with nothing of it and out to it, a border keeps its shape (`AnimatableValue::Edge`) while
    it fades out. This changes how every hover fill on a part with none at rest looks: it fades over the part's
    `background_color` transition where it appeared at once. Apps' "cleared" rest fills are no longer needed.
  - *What a node comes in with, in the passes of the frame it comes in, is there at once*, whatever the property: a
    form that turns within the first frame (tabs that overflow, a fill its settled layout gives) is not seen moving.
    A node built under the pointer is hovered at once in its first frame.
  - *The indicator and the thumb are one node placed by the measured box of the chosen item*, at the corner of what
    holds the items moved by its offset, which the recipe's transitions slide (`TabsPart::Indicator`,
    `SegmentedControlPart::Thumb`). Only mounted controls measure: built with nothing kept they draw as before. A
    segmented control is mounted with `mount(ctx)`, new; its chosen segment draws its ink alone over the thumb
    (state `Thumb`). They stand in a `Stack` with what they mark, as only a stack places a node absolutely.
  - *`Theme::set_reduce_fades(true)`*, a theme setting, not a reduced form for each transition: the app decides it
    once for every part, as reduced motion is.
  - *`PartStyle::enter_with_parent(false)`*: a part that comes in with what holds it, in one frame, is there at once,
    told by the pass each node was first reached in; not an option on keys or a flag of the app's.
  - *`PartStyle::rotate(degrees)`* about the part's middle, which `Transition::transform()` runs. An accordion's
    chevron turns where it swapped its icon; a collapsible's turns where a recipe turns it.
  - *`Reveal` sequences its height and its fade*, as the issue asks: opening the height first and the fade after,
    closing the fade first and the height after, each in the base time. The sequence is its renderer's, with the
    theme's durations, not its recipe's: a part's transition and animation have no delay, and giving them one would
    break the apps that write them out field by field. A collapsible keeps its height and fade together.
    `Collapsible::header(element)` keeps the label as its name.
  - *`FadingText`* is built from a stack with presence, its words keyed by what they say, an enter that does not play
    with its parent and an exit, all a recipe can restyle.
  - *A select's trigger and options take their parts' transitions*: the engine reads the trigger's colors as a node's
    and draws the running ones; an option is a node already. A token input's tokens are drawn in the input with no
    node of their own: the input keeps which token its look leaves and when, the layout mixes the two looks' colors
    by how far the change is (`InputTokenStyle::fade`), and the window draws frames while one is on its way.
  - *The theme's skeleton animation* (`set_skeleton_animation`) beside its motion; the sweep's period is the motion's
    (`SkeletonMotion::period`), one for the pulse and the sweep.
- **State.** Built on `feat/motion`.

### A tree's cut label said whole, and any element in a sidebar's body

- **Question.** A tree's row cut a long label with no ellipsis and no tooltip, where a list item's and a table's cut
  text had both (issue #222); and a sidebar's body took only groups of items, so a tree of pages could only stand in
  the header, which does not scroll (issue #250, Orchester v2's Pages).
- **Decision (Ivan).** Do it.
- **Decided by Claude in the work, to be confirmed.**
  - *A cut label always ends in an ellipsis; its tooltip is asked for*, `TreeView::label_tooltip_when_cut(bool)`, as
    `ListItem::title_tooltip_when_cut` is: off unless told. The ellipsis is not asked for, as a list item's title's
    is not: a hard cut in the middle of a letter was a fault, not a look. One flag for the whole tree, not one per
    item, and `TreeRow::label_tooltip_when_cut` for a renderer of its own.
  - *`SidebarGroup::content(element)`, and `Sidebar::content(element)` for one in a group of no label*, not a slot
    of the sidebar's beside its groups: in a group the element has a label over it, opens and closes with a group
    that does, and keeps its place among the groups and the items before and after it, all scrolling as one body.
    `Sidebar::item` after it starts a group of its own rather than putting the item over it.
  - *The items' arrow keys pass it by, and a tree in it is a stop of Tab of its own after the items.* Taken into the
    items' keys, Down went on from the last item into a tree's rows, but Up at its first row stayed in it: a tree
    keeps its keys at its ends. Out of them, the items and the tree each have their own arrows, and Tab goes from one
    to the other.
  - *The rail does not show it*: the rail is the items' icons, and an element of the app's has none.
- **State.** Built on `feat/issues-250-251`.

### A placeholder in an empty block

- **Question.** A rich text editor's placeholder showed only while the whole document was empty; a block editor
  draws *Type / for blocks* in the empty block the caret is in, a new paragraph after Enter or an empty line between
  two others (issue #251, Orchester v2's page editor).
- **Decision (Ivan).** Do it.
- **Decided by Claude in the work, to be confirmed.**
  - *A mark drawn over the text, as the document's placeholder of a styled input and a suggestion (`InputGhost`)
    are*, not text in the value: the block keeps its height, the caret its place, and nothing of it is selected,
    copied or told to the app. It stands where the caret of the empty paragraph stands, on that paragraph's row, in
    its type (a heading's in the heading's) and in the placeholder's role.
  - *In the input, not the editor*: `TextInput::block_placeholder(InputBlockPlaceholder)`, for any styled input of
    several lines; `RichTextEditor::block_placeholder(&str)` and `block_placeholder_in_every_empty_block(bool)` give
    it to the editor's box. `RichTextEditorView::block_placeholder` for a renderer of its own.
  - *In the block the caret is in by default, while the input has the focus and nothing is selected*;
    `every_empty_block(true)` draws it in every empty block, with the focus or without it.
  - *The document's own placeholder wins while the document is empty*, where there is one: it is what an empty
    document says. With none, the empty document is an empty block the caret is in.
- **State.** Built on `feat/issues-250-251`.

### A block of code's language, kept and named while it is edited

- **Question.** A rich text editor showed a block of code as plain mono lines, where `Markdown` reading the same
  document gave it a `CodeBlock`'s bar, and `RichText` dropped the language a fence names: editing a document lost
  it (issue #245).
- **Decision (Ivan).** The language is the paragraph's: `ParagraphKind::Code { language }`, a break that a `match`
  over the kinds needs to follow.
- **Decided by Claude in the work, to be confirmed.**
  - *`language: Option<&'static str>`, not `Option<Arc<str>>`*: `ParagraphKind` is `Copy`, and is copied all
    through the input and the apps that use it; an `Arc` would break that too. `ParagraphKind::code(Some(name))`
    keeps each name once for the app's life (the names of the languages of the documents an app reads: few), the
    first word of a fence's info string, and none longer than 64 bytes.
  - *Two blocks of other languages one after another are two runs*, each with its fence; two of one language
    stay one, as before.
  - *The bar is the engine's `ParagraphHeader`, a band over a run that names it*, drawn in the room it keeps above
    the run's first text and inside its fill, not a `CodeBlock` laid over the input: the lines stay the input's
    text, selected and typed in as any. The editor's `CodeBar` part says its look, as a `CodeBlock`'s bar: 28 high,
    the name 12 in, the mono face at 11 in `MutedForeground`, a line of `Border` under it. A block with no language
    has none.
  - *No copy button, no fold and no `bar_meta` in the editor*: a button in the text it edits would take the
    pointer from the text, a fold would hide lines being edited, and the app's text of a block is its own to give
    where it reads it. Reading (`Markdown`) and editing now share the language and the bar's look.
  - *Three backticks and a name, and Enter*, start a block in that language, as `` ``` `` and a space did and does.
- **State.** Built on `feat/open-issues`.

### The links of an app's own scheme on macOS

- **Question.** On macOS a link of an app's own scheme never reached it: LaunchServices sends it as an Apple Event,
  not as an argument, and lurq forwarded opened links on iOS alone (issue #242).
- **Decision (Ivan).** Deliver it as iOS does, for the link that starts the app and for those that come while it runs.
- **Decided by Claude in the work, to be confirmed.**
  - *A handler of the shared `NSAppleEventManager`* for `kInternetEventClass`/`kAEGetURL`, not an
    `NSApplicationDelegate`'s `application:openURLs:`: winit's delegate is its own, and replacing it (or adding the
    method to it) breaks winit, as `macos_menu` found; AppKit gives `application:openURLs:` only where the delegate
    has it, by this same event. It is installed before the event loop runs, so the event of the link that started
    the app, sent while it finishes launching, is heard.
  - *It is `AppEvent::OpenUrl(url)`, told to the main window*, once it has a handler of app events, as iOS keeps what
    the app was started with until there is one. The handler only keeps the link; the shell tells it at its next
    turn, as AppKit's callbacks can come while winit has borrowed the shell.
  - *Built and checked for macOS (`cargo check --target aarch64-apple-darwin`), not run*: the work was done on
    Windows. To be tried with an app whose `Info.plist` names a scheme.
- **State.** Built on `feat/open-issues`.

### A dialog's mark on its title's row, a path field's button variant, and an action in a field's description

- **Question.** A dialog's mark stood beside its title and its description together; a path field's button was
  always `Outline`, a recipe restyling its rest and not its hover or press; a field's description line held text
  alone (issue #244).
- **Decision (Ivan).** Do it, without breaking the current API.
- **Decided by Claude in the work, to be confirmed.**
  - *`Dialog::mark_with_title(bool)`*, with a state `MarkWithTitle` for a recipe: the mark, the title and the close
    button are one row in the middle of the mark's height, the header's gap between them, and the description is
    under that row, as wide as the header, the text's gap apart. Not a part of its own: the parts it lays out are
    the ones a dialog has.
  - *`PathField::button_variant(ButtonVariant)`*, not a part with the button's whole recipe: a variant is what gives
    a button its looks in every state, and the `Button` part is still laid over it.
  - *`Field::description_action(element)`*, an element on the description's line, after its words, the
    `Description` part's gap apart (6, the gap of its error icon), not `hint_action(label, on_press)`: the app gives
    the `Link` (or a button) it wants, with its own handler. The words keep their length, so the action stands right
    after them; they shrink, and wrap, where the line has no room. It stands after an error too, which takes the
    description's place: the hint of a key that is taken is its error.
- **State.** Built on `feat/open-issues`.

### An add button of window tabs that cannot be pressed, and a menu moved along its anchor

- **Question.** The add button of `WindowTabs` was there and working or not there: one shown while adding a tab is not
  possible yet could not be drawn. A menu could be put on a side of its anchor but not moved along that side
  (issue #243).
- **Decision (Ivan).** Do it, without breaking the current API.
- **Decided by Claude in the work, to be confirmed.**
  - *`WindowTabs::add_unavailable(reason)`*, as `MenuItem::unavailable(reason)` is said: the button is shown with or
    without `on_add`, drawn in the `Disabled` state of its parts (the recipe's faded `Add`), a press of it does
    nothing, and its reason is its tooltip, under it, and what describes it to tooling. It stays a stop of Tab, as
    the strip's other controls are, so that the keyboard reaches its reason. `WindowTabsView::add()` keeps its type
    (`Option<Button>`); the tooltip is put on it by a new `add_control()`, which the strip lays out.
  - *`Menu::cross_offset(..)`*, the name `Popover` already has for it, not a new `Placement::offset(main, cross)`:
    `Placement` is an enum of the engine's that every overlay matches, and a menu's `offset` is already its own. A
    context menu and a menu at a point do not use it: their corner is at the point.
- **State.** Built on `feat/open-issues`.

### A part justified, a code block's bar text and fold chevron placed

- **Question.** A menu item's keys could not end at the menu's edge in a column of a width of their own (a part had no
  justify), a code block's bar text stood only by the copy button, and the fold's chevron only after its words
  (issue #246).
- **Decision (Ivan).** Do it, without breaking the current API.
- **Decided by Claude in the work, to be confirmed.**
  - *Justify is a field of `PartStyle`*, for every part that is a row or a column, not one of the menu's shortcut
    alone: a column of keys, a badge's text, a footer's buttons are said the same way. It is laid at rest; a state
    does not change it, as a state paints and does not lay out. A text align of a text node of its own is not added:
    the shortcut's text is one line, and its row's justify places it.
  - *The bar's text and the chevron are placed by an enum each*, `CodeBlockMeta { ByCopy, ByTitle }` and
    `CodeBlockFoldIcon { Trailing, Leading }`, their defaults where they were. Not by a part's style: a recipe cannot
    reorder children, and the order is the block's to build.
  - *After the title, the bar's text is the bar's gap from it*, as it is from the copy button: an app writes its own
    separator (`· 22 lines`).
- **State.** Built on `feat/placement-gaps`.

### A rich text editor spaced as Markdown is

- **Question.** One gap for every paragraph of a rich text editor, a number in the body's type, inline code with no
  room round it and a quote with none above and under it: a document read with `Markdown` jumped when it was edited
  (issue #230).
- **Decision (Ivan).** Do it, without breaking the current API.
- **Decided by Claude in the work, to be confirmed.**
  - *Nothing changes unless a recipe says so.* The parts of the default recipe give none of it, so an editor is as it
    was; an app whose recipe gives the room `Markdown`'s theme gives has both alike. Whether the default recipe
    should take `Markdown`'s values is Ivan's to say.
  - *The room is said by the parts of the kinds, not by new ones*: a kind's gap is the room between two of it (a
    list's items), its vertical padding the room above and under its run, added to the content's gap, as a
    `Markdown` block's padding is to the document's spacing, and inside a quote's bar and a code block's fill. No room
    between two kinds of their own (a heading and the text under it closer than 10): what the padding does not give.
  - *A number's type is `OrderedMark`'s text*, family, size and weight where it says them, stood on the item's
    baseline. A bullet is a dot: it has no type.
  - *Inline code is a new part, `InlineCode`, laid over the theme's mark of code* for the one editor
    (`TextInput::text_marks`), not `ui::InlineCode`'s recipe, which `Markdown` reads: the editor's code would change
    look in every app that did not ask. Its padding moves the words beside it (`TextMarkStyle::padding`), as a
    document's code box does.
- **State.** Built on `feat/rich-text-blocks`.

### Checklists and dividers

- **Question.** `RichTextEditor` and `RichText` had no checklist and no divider: `- [x]` was read as a bullet that
  starts with `[x]`, and `---` was dropped (issue #231).
- **Decision (Ivan).** Do it, without breaking the current API.
- **Decided by Claude in the work, to be confirmed.**
  - *`ParagraphKind::Checklist { checked }` and `ParagraphKind::Divider`*, new variants of the enum, which the issue
    asks for; a `match` over every kind needs arms for them, the only break, and called so in the changelog.
  - *The box is checked by a press on it and by Ctrl+Enter* in the item, each one step of the undo that leaves the
    caret where it was; a press does it only where the input says so (`checks_on_press`, which the editor sets while
    it takes changes). Enter after a checked item starts one that is not.
  - *A divider is a paragraph that holds no text*: text typed in it makes it body text, Backspace makes it a
    paragraph, and `insert_divider` puts one in with a paragraph after it, the caret in it, as one step.
  - *The tools are not on the bar by default*: an editor's bar is as it was. An app's `/` menu runs
    `set_paragraphs`, `toggle_checks` and `insert_divider`.
  - *Markdown*: a task list's item is read as a checklist's (not an ordered list's), and written `- [ ]`, `- [x]`;
    a thematic break is a divider, written `---`.
- **State.** Built on `feat/rich-text-blocks`.

### A selection painted without the focus, and its rectangles

- **Question.** A selection vanished when the focus went to a toolbar over it, and nothing gave the bounds of the
  selected text across its rows (issue #232).
- **Decision (Ivan).** Do it, without breaking the current API.
- **Decided by Claude in the work, to be confirmed.**
  - *`keep_selection(bool)`, off unless told*, so an input that does not ask looks as before; painted in the
    selection's color at half its opacity, or in `inactive_selection_color(..)`, in place of a palette role or a
    recipe state: `TextInput` is the engine's and has no recipe, and the palette has no role of it.
  - *`TextInputController::selection_rects()` and `selection_bounds()`*, in `caret_point`'s coordinates, read on
    demand from the last layout. Not on `CaretInfo`: it is `Copy` and its fields are public, and a rectangle is not
    known when the caret moves, only once it is laid out.
  - *No floating toolbar mode on `RichTextEditor`*, the issue's optional third: `keep_selection` there and the
    bounds through its controller are what an app builds one with.
- **State.** Built on `feat/input-selection-unfocused`.

### The side an overlay opened on is a state of its recipe

- **Question.** An enter that moves a panel away from its trigger moves the wrong way after the panel flips: a
  recipe could not see the side a menu, a popover or a select opened on (issue #236).
- **Decision (Ivan).** Do it, without breaking the current API.
- **Decided by Claude in the work, to be confirmed.**
  - *The side is a state by the names of `TooltipSide`* (`top`, `bottom`, `left`, `right`), not a new
    `OverlaySide::{Above, Below, Start, End}`: a hover card's, a teaching tip's and a toggletip's side are already
    states of those names, and a tooltip's is its variant. Physical sides, as `Placement`'s are.
  - *The layout tells the anchor where it put the overlay*, after it flipped (`Overlay::tells_placement`, crate's
    own; `ElementRef::placed`, read in a render), so `Popover`, `Menu` and `ContextMenu`, which are builders with no
    component of their own, read it where they build. A popover and a menu on the same anchor, open at once, would
    see one side: not a case lurq has.
  - *Known before the frame is painted*: a placement that changed renders what read it and lays the frame out
    again, as an element watched before paint does, so a panel that flipped plays its own enter from its first
    frame. The animation engine lets a node's old run go when it plays other keyframes, where it kept it, unfinished,
    and with it a layout at every frame.
  - *A select's list is left out*: the engine draws it, and its recipe gives it no enter.
- **State.** Built on `feat/overlay-side`.

### A code block's fold the app holds, its chevron, and a document's code blocks given by the app

- **Question.** 0.71's fold could not start shown, keep its state across a block mounted again, or draw a chevron
  (issue #234); a document's fenced blocks could not have a fold, a bar's count or a scroll part (issue #233); and a
  scrollbar's thumb at rest could not follow the palette (issue #235).
- **Decision (Ivan).** Do the three, and do not break the current API.
- **Decided by Claude in the work, to be confirmed.**
  - *`fold_open(bool)` and `folded(Signal<bool>)` with `on_fold(Fn(bool))`*, both the issue names: a block that starts
    open keeps what the person made it after that where it is mounted; the signal is the app's, `true` folded, in
    place of the block's own state. `CodeBlockView::fold_press()` gives a renderer the press, the state being private.
  - *`fold_icon(bool)`, off unless told*, a chevron in a `FoldIcon` part, so that a block that does not ask looks as
    it did. Its text stays `show_all_text`, which an app gives its count (*Show all 22 lines*).
  - *`MarkdownProps::code_blocks(Fn(CodeBlock, &MarkdownCode) -> CodeBlock)`*, the issue's first way: the closure
    gets the block lurq built (its key, its language, not selectable by itself) and returns it changed, so a recipe
    state, a fold and a scroll part are all a `CodeBlock`'s own. A block that folds is mounted on its own, as a
    block of more than 400 lines is, since only a mounted block unfolds.
  - *`ScrollBarStyle::thumb_role: Option<PaletteColor>`*, a field more, in place of making `thumb_color` a
    `BackgroundColor`, which would break every style that sets it.
- **State.** Built on `feat/code-card-polish`.

## 2026-11-23

### A cut text says itself whole in a tooltip where the app asks for it

- **Question.** A list item's title and a table's text cell are cut with an ellipsis, and nothing let a person read
  them whole (issue #222): should the tooltip be on by default, or asked for?
- **Decision (Ivan).** Asked for: `ListItem::title_tooltip_when_cut(bool)` and `TableColumn::tooltip_when_cut(bool)`,
  off unless told, "do not break the current API". A row and a table are as they were.
- **Decided by Claude in the work, to be confirmed.** Both are `Tooltip::when_cut` over the text, as
  `Badge::tooltip_when_cut` is: shown after the theme's delay, only while the last layout cut the text. Of a table,
  a text column that does not wrap; an element cell keeps its own. `TableColumn::title_hidden(bool)` (issue #223)
  is the field `actions` set, made public.
- **State.** Built on `feat/cut-text-tooltips`.

### A code block's fold, its bar's other text and its scroll part

- **Question.** A chat's code card (Orchester v2) needs a second text in a code block's bar (*22 lines*), its first
  lines with *Show all* that unfolds it in place, and a scrollbar of one block's own (a lane of 12, a thumb of 4),
  none of which `CodeBlock` had, so the app replaced its renderer (issue #225).
- **Decision (Ivan, by the issue).** A bar part for the text, a fold, and a scroll area part on `CodeBlockPart`.
- **Decided by Claude in the work, to be confirmed.**
  - *`bar_meta(&str)` and a `Meta` part*, the issue's first name, styled as the title is, standing by the copy
    button; the title gives way first.
  - *`fold(lines)` with `show_all_text` and `show_less_text`*, not `fold(lines, show_all_label, show_less_label)`:
    a component's words are the locale's (`EditingWords::show_all_code`, `show_less_code`), and a word told by
    itself is a builder of its own, as `copy_label` is. The fold is the block's own state (`Folded`), kept where it
    is mounted; a block with a fold is mounted when converted into an element, and the still form stays folded.
    Folded, the first lines keep the colors they have in the whole code, which is tokenized whole.
  - *`PartStyle::scrollbar(ScrollBarStyle)`*, so that a recipe can say a bar at all: a part's style had no bar, and
    a scroll area always took the theme's. A `ScrollArea` root that has one draws it whole, its visibility and its
    placement with it, in place of the area's `scrollbars` and `gutter`. `CodeBlockPart::Scroll` is laid over the
    area's root in the block's states, and the area has the id `{id}-scroll`.
- **State.** Built on `fix/theme-reentry-and-code`.

### A recipe's patch runs with the theme let go; tokenizers are asked with lurq's caches let go

- **Question.** `Theme::patch_recipe` ran its closure under the theme's write lock, so reading the theme in it hung
  (issue #224); a code block's kept lines and a code field's buffer held their locks across the tokenizer, so a
  tokenizer that came back to them hung (issue #226).
- **Decision (Ivan, by the issues: either way he named).** Run the closure, and the tokenizer, without the lock.
- **Decided by Claude in the work, to be confirmed.** The patch is given the rules laid so far, read under the lock,
  and what it returns is put back under it: a patch of the same component made while it runs, by it or another
  thread, is replaced. The caches are taken out while the tokenizer runs and put back after: a tokenizer that
  reaches them meanwhile finds them empty and tokenizes again, and does not wait. `on_caret` (the rest of #226) is
  told in the frame after a move, for the focused input, and not by each of the input's many paths that move the
  caret: once per frame however many moves came, and nothing while the input does not have the focus.
- **State.** Built on `fix/theme-reentry-and-code`.

### An app's keyframes are the theme's, and a part says what it plays while motion is reduced

- **Question.** A recipe names a part's enter and exit animation (`PartStyle::enter`, `exit`) by its keyframes, but
  an app could register keyframes only on a running `Tree` (`Tree::register_keyframes`), not where the rest of its
  look is set: a design's motion (a menu that rises 4 as it fades in, a dialog that grows from 98 %) could not be
  given to lurq's overlays by `theme::install(&mut app)` (issue #214). And under reduced motion an enter or exit
  animation played as ever: only transitions were cut, and a recipe could not say otherwise, so an app could not
  make its overlays appear at once (issue #215).
- **Decision (Ivan, by the issues).** Keyframes owned by the theme, put into each tree the app creates, and named
  by recipes. Under reduced motion, a variant the theme names (the issue's second way, "it keeps a fade possible
  where a design wants one, so it fits more apps").
- **Decided by Claude in the work, to be confirmed.**
  - *`Theme::set_keyframes(Keyframes)` and `Theme::set_keyframes_in_phase(Keyframes)`*, as the tree's two are.
    Every tree drawn with the theme takes them before it plays its animations, in every frame they changed, so
    keyframes set after a window opened are played too. They are the app's, as reduced motion and smooth scroll
    are: not a part of `ThemeDefinition`, and kept when one is applied. Keyframes of an id that lurq uses
    (`ui::FADE_IN`, ...) replace lurq's: an app may change lurq's fade.
  - *An id is a `KeyframesId` (a `u16`), not a name.* The issue writes `set_keyframes("menu-enter", ..)`, but a
    recipe already names keyframes by `KeyframesId`, and lurq's own are `0xFF00` and over; an app's are under.
  - *`KeyframeBuilder::opacity`, `translate` and `scale`*, so that a motion is written as the issue writes it,
    without `AnimatableProperty` and `Decomposed`. `translate` and `scale` set the transform: a frame with both
    sets one transform of both.
  - *`PartStyle::reduced_enter(Option<PartAnimation>)` and `reduced_exit(..)`*, in place of a `ReducedMotion` state
    on each overlay's recipe: what the part plays in place of its enter or exit while motion is reduced, `None`
    for nothing, so the part is there, or gone, at once. One field of the part, in every component that has an
    enter or an exit, where a state would be one per component, and a recipe that sets it in its base has it in
    every state. Where a part does not say, it plays its animation as before: lurq's overlays fade, and a fade
    is what reduced motion keeps, as transitions and `Sheet` keep it. They are fields of `PartStyle`, not of
    `PartAnimation`, whose fields an app writes out (a new field there would break it).
  - Keyframe animations an app plays itself (`.animation(..)`) are left as they are: the app reads
    `Theme::reduced_motion`. The toasts' and the action bar's slides, which are not recipes, are not changed.
- **Why.** A design's motion is a design value, set with the others; and a person who asked for less motion is to
  get it from lurq's overlays without each app rebuilding them.
- **State.** Built, on `feat/theme-keyframes`.

### Mutations and cache writes for `lurq::query`

- **Question.** `lurq::query` caches reads and has nothing for writes: every screen keeps its own pending flag and
  error, invalidates by hand and rolls its own optimistic update (issue #207, Ivan: "work on this now"). The issue
  gives the API (`#[lurq::mutation]`, `ctx.mutation`, `on_success`, `optimistic`, `on_error`, `set_data`,
  `update_data`, `get_data`) and leaves three things open.
- **Decision (Ivan, by the issue).** The API as the issue writes it.
- **Decided by Claude in the work, to be confirmed.**
  - *A run asked for while one of the same handle is pending waits its turn* (`MutationConcurrency::Queue`, the
    default), with `Parallel` and `Reject` to choose. The issue says "queued or rejected (an option)". Queued by
    default because it is the one that loses no write and lets none overtake an earlier one: a handle shared by
    the rows of a list must not drop the second row's write, as a rejecting default would.
  - *A fetch on its way when a value is written is dropped*, and the written value is fresh. The issue allows
    this or marking the query stale and fetching again. Dropped, because an optimistic write followed at once by
    a fetch would show the server's old value under a pending write; what wants the server's value invalidates
    (a mutation's `invalidates`, or `on_success`).
  - *A run belongs to the client*, not to the component: it is polled by the client's tick, so it finishes and
    has its effects with its component gone, as the issue asks. It is never cancelled or sent twice; one whose
    Tokio runtime shut down under it ends with neither a result nor an error.
  - *The handle is `MutationHandle<Args, Data, Error, Snapshot = ()>`*, named by plain types, not by the macro's
    hidden definition: it can be a prop. Effects live in the handle value, so `optimistic` must come before
    `on_error` in the chain (the other order panics in render), and a clone runs with the effects it was cloned
    with.
  - *Cache writes are synchronous*, under the client's driver lock, which became reentrant so that an effect
    called by the tick can write. `get_data` after `set_data` reads what was written.
  - *`QueryClient::mutate(rename_task(id, title))`* runs a mutation with no component, which is what the
    descriptor the macro's function returns is for.
  - `lurq_macros` is 0.1.4, with the new attribute.
- **Why.** A write needs the same three things on every screen; kept by hand they drift between screens.
- **State.** Built, on `feat/query-mutations`. Out of scope, as the issue says: persisting the cache, prefetch.

### How a renderer asks for its device is the app's to say

- **Question.** Three issues of one user of the `wgpu` renderer on Windows
  ([#131](https://github.com/ivanzaida/lurq/issues/131), [#132](https://github.com/ivanzaida/lurq/issues/132) and
  what is left of [#134](https://github.com/ivanzaida/lurq/issues/134)): the device is asked for with wgpu's default
  memory hints, which on Direct3D 12 reserve about 180 MB a window that a UI never uses; the instance takes the
  flags of the build, so a debug build always runs with validation and the debug layer and a release build never
  can; and the renderers pick the graphics card themselves, so a decoder can only follow.
- **Decision (Ivan, 2026-11-23).**
  - Memory: `WgpuRenderEngine::with_memory_hints`, and lurq's default is `MemoryHints::MemoryUsage`, not wgpu's
    `Performance`. An app that wants the large blocks back says so.
  - Flags: `WgpuRenderEngine::with_instance_flags`, the build's by default as before, and wgpu's environment
    variables (`WGPU_DEBUG`, `WGPU_VALIDATION`, ...) are applied over either, for one run.
  - The card: by power preference and by its LUID, on both renderers (`wgpu` and lurq's own Direct3D 12).
- **Why.** A UI allocates a few MiB on the card: the measured cost of the large blocks is most of the footprint of
  an app that sits in the background, and nobody measured a gain from them. The time of a frame under
  `MemoryUsage` was not measured (the issue's author expects none with under 10 MiB allocated). A LUID is what
  `images::card_frames_adapter()` already speaks, and what a decoder knows its card by.
- **Decided by Claude in the work, to be confirmed.**
  - One type says the card for both renderers, `app::GraphicsCard` (`Any`, `LowPower`, `HighPerformance`,
    `Luid(low, high)`), given with `with_graphics_card`. A LUID is a thing of Windows: elsewhere, and where no card
    of that LUID draws to the window, the system's choice is taken, and a line is logged.
  - A device made ahead is asked for the same way: `WgpuDeviceRequest`, with `WgpuDevice::request_as`.
  - Engines share a device, and the program an instance, only where all of this is the same too.
- **State.** In work on `feat/wgpu-device-choices`.

## 2026-11-22

### What 0.63 deprecated is removed

- **Question.** 0.63 left the old API beside the new one, deprecated, so an app could move at its own pace: 24
  `#[deprecated]` items on master. Ivan: "давай тепер приберемо все що ми депрекейтнули з кода на мастері".
- **Decision (Ivan, 2026-11-22).** Every item that carries `#[deprecated]` goes, with what only it used:
  - `WinitWindow::on_frame` (`on_paint`);
  - `FormTheme` and its parts, `Theme::form`, `Theme::set_form`, `ThemeDefinition::form` (the recipes of the
    `ui` controls);
  - the fifteen palette roles of 0.61 (`Accent`, `SurfaceBase`, `TextMuted`, ...) and their fields of
    `ThemePalette` (the roles that replaced them);
  - `dark()` and `for_appearance(..)` of `TabBar`, `SheetStyle` and `NavigationBar`, and
    `PullToRefreshStyle::dark()` (the theme's appearance);
  - `components::ActivityIndicator` (`ui::Spinner`), `components::Checkbox` (`ui::Checkbox`) and
    `components::Image` (`ui::Picture`), as far as the engine does not need them (see below).
- **Decided by Claude in the work, to be confirmed.**
  - What is not marked `#[deprecated]` stays, the legacy theme with it (`ThemeDefinition::legacy`,
    `ThemePalette::legacy`). Its palette keeps 0.61's colors in the roles that replaced the old ones; where two
    became one it has one color (`TextSecondary`'s and `TextPrimary`'s own colors are in no role). Nothing the
    engine draws read those two, so nothing it draws in the legacy theme changes.
  - `PaletteColor::replacement` went with the roles: it answered only for them.
  - `components::ActivityIndicator` is no longer exported and loses its mark: the pull to refresh draws it.
    `ActivityIndicatorProps` and its builders are untouched (Ivan: builders that are not deprecated stay).
  - **`components::Image` and `components::Checkbox` are not removed**, and stay deprecated and exported. The
    engine draws with both (`ui::Picture`, Markdown, the bars' symbols, the form's checkbox), `Checkbox` is the
    key of the recipe of the engine's checkbox node (`EngineLook::in_theme::<Checkbox>`), and about seventeen
    test files check the engine's own nodes through them: decoding from bytes with a placeholder and an error
    view, fit, the checkbox's own styles. `ui::Picture` and `ui::Checkbox` are other components (`ui::Checkbox`
    is built on a button), so moving those tests to them would test something else, and `Node::image` /
    `Node::checkbox` do not reach all of it. Open: either they are engine primitives and lose the mark, or the
    node API first gains what the wrappers have.
- **State.** Built on `chore/remove-deprecated`, but for `components::Image` and `components::Checkbox`: open.

## 2026-11-21

### A video draws the window for each of its frames, and the system's player reads ahead only so far

- **Question.** An app with a video on screen (Erome's feed, on an iPhone 17) had the window drawn at every refresh
  of the display, 120 times a second, whether the video played or stood: a frame of a video was an image that
  "changes by itself", and the shell presented directly from every turn of the loop, polling, while one was drawn.
  Every such frame drew all that lay under and over the video again, blurs too, and kept the graphics card busy
  70–87% of the time; the phone got hot. The system's player (`AVPlayer`) on macOS and iOS also read ahead with no
  bound: a playing video to its end as fast as the host gave it, and paused players opened ahead read on too.
- **Decision (Ivan, 2026-11-21: "давай щас попрацюємо над оптимізацією під іос", "давай роби все на маку").** A
  picture whose frames come by themselves (a video's frames on the card, `CvPixelBufferFrames` and `CardFrames`, and
  a streaming image) wakes the loops of the windows that draw it with each new frame (`FrameWakers`), and a window
  draws it again only when its frame is another than the one it drew: the shell waits between frames instead of
  polling, and presents directly only a frame or a redraw still to be presented. An animated picture (a GIF) keeps
  its pacing. On macOS and iOS the system's player fetches 1 s ahead until it is first told to play and 10 s once it
  plays (`preferredForwardBufferDuration`), as the loader reads ahead on Windows.
- **Why.** Measured on a Mac (M4) with Erome: drawn 100 times a second for a video of 30 frames before, 33 after;
  106 times a second for a paused video before, none after. The same scenario of swipes through the feed read 23 MB
  before the bound and 14 MB after, and a video opened ahead was open in 0.2–0.6 s where it took up to 4 s beside
  a playing video that took the host's bytes.
- **State.** In work on `perf/video-redraw-on-frame` (2026-11-21), from `f76a69cc`: checked on macOS and on an
  iPhone 17 (the graphics card's power impact over 26 s of Erome's feed with a playing video: 37.6 before, 4.6 after);
  Windows (`CardFrames`) not run.

### A blurred layer that holds still is not painted again

- **Question.** An element with `.blur(...)` was painted into its layer and blurred in every frame the window drew,
  however still it held. Under a playing video (Erome's feed: the video's poster, blurred, fills the page around it)
  that is a full-window layer and its blur passes 30 times a second, for pixels that never change.
- **Decision (Ivan, 2026-11-21: "давай кешуй блюр").** The wgpu renderer keeps a blurred layer's finished blur as it
  keeps a backdrop blur's (`LayerBlurInputs`, a second `BackdropCache` by the layers' targets): while what is painted
  into the layer, its place and its blur are byte for byte what they were, the kept texture is composited and the
  layer, with the layers inside it, is not painted. A layer with an image of its owner's pixels or a backdrop blur
  inside it has no known input and is blurred every frame. The DX12 renderer is left as it is.
- **Why.** Measured on a Mac (M4) with Erome's feed: the graphics card's time a frame went from 4.07 ms to 3.29 ms,
  the layer's own pass gone; what is left of blur passes is the glass of the buttons over the video, which a moving
  video under it blurs again in every frame.
- **State.** In work on `perf/video-redraw-on-frame` (2026-11-21); checked on macOS, and on an iPhone 17 over 26 s
  of one video in Erome, the same build with and without the cache: the graphics card busy 51% → 42%, its power
  impact 11.2 → 7.3.

### A breadcrumb that ends with a link, and a step that is no link

- **Question.** Orchester's breadcrumbs do not all end with the page one is on: the Files header and Edit task end
  their trail with a link (the task's key, back to the task), and the Sharing upload and join crumbs start with a
  step that is plain text (the local project's name, which goes nowhere). lurq's breadcrumb makes every step but the
  last a link, and the last the current page. Can a step say what it is?
- **Decision (Ivan, 2026-11-21: "давай додай можливості в лурк ці").** `BreadcrumbStep::link(bool)`: whether the step
  is a link, over what its place makes it. `link(true)` on the last step makes it a link, and the trail has no
  current page; `link(false)` on a step before it makes it plain text, in a part of its own (`BreadcrumbPart::Text`,
  the muted foreground as a link has it), no stop of Tab, not followed, and disabled in the menu of the hidden steps.
  `Breadcrumb::current(false)` says the same of the whole: the last step is a link like the others, unless it is told
  `link(false)`. A breadcrumb that overflows never drops its last step, link or page.
- **Why.** What Orchester's kit (`ui/breadcrumb.rs`, `Crumb::to` and `Crumb::here` in any place) needs to move onto
  `ui::Breadcrumb`; a trail that ends at a parent of the page (an editor's form under its record) and one that starts
  at a place that cannot be opened are common to apps.
- **State.** Built on `claude/k7-a-navigation` (2026-11-21): `BreadcrumbStep::link`, `Breadcrumb::current`,
  `BreadcrumbView::is_link`, the part `BreadcrumbPart::Text`; the gallery's "Links and plain steps".

### A tab's own state, its tooltip, and a press of the selected tab

- **Question.** Orchester's page tabs paint a count in `warning` when it counts what waits for the person, give an
  openable tab a tooltip (an explanation beside its lock), and open the current tab's page again when it is pressed
  (a page whose current tab is a place of its own re-opens it). `ui::Tabs` has no state on one tab a recipe sees,
  shows a tooltip only for a disabled tab's reason, and a press of the selected tab does nothing.
- **Decision (Ivan, 2026-11-21: "давай додай можливості в лурк ці").** `Tab::state(name, on)`: the tab alone in a
  state the theme's recipe names, seen by every part of it (its label, count, badge, dot), as a breadcrumb step's
  state is. `Tab::tooltip(Tooltip)` and `Tab::hint(&str)`: a tooltip on the tab, open or disabled, in place of the
  reason's tooltip (the reason stays its description to tooling). `Tabs::reselect(true)`: a press of the selected tab,
  and choosing it in the menu of the overflowing form, tells `on_change` its value again (the signal is not set, being
  the same); off unless told.
- **Why.** What Orchester's kit (`ui/tabs.rs`, `PageTab::count(_, waits)`, `explanation`, `PageTab::to(.., current,
  ..)`) needs to move onto `ui::Tabs`.
- **State.** Built on `claude/k7-a-navigation` (2026-11-21): `Tab::state`, `Tab::tooltip`, `Tab::hint`,
  `Tabs::reselect`, `TabEntry::states`; the gallery's "A tab's state, its tooltip, a press of the selected tab".

### The list of every open tab opens with no tab hidden

- **Question.** The docs of `WindowTabs::list_shortcut` and `menu_open` say the list of every open tab
  (`WindowTabsMenu::All`) opens at any time, but it hangs from the More button, which is laid out only while a tab
  has left the strip: with every tab in the strip the shortcut and the app's signal opened nothing on screen.
- **Decision (Ivan, 2026-11-21: "давай додай можливості в лурк ці").** The list opens with no tab hidden, as the docs
  say. The More button stays hidden then, and the list hangs from the tabs: 4 under them (or under what
  `list_clear_of` names), its end at the end of the tabs, inside the window's edges as before. A press on a tab while
  it so hangs is not outside it.
- **Why.** Orchester's title bar opens the list by Ctrl/Cmd+Shift+A and from its own button whatever the strip shows.
- **State.** Built on `claude/k7-a-navigation` (2026-11-21): the list hangs from the list of tabs (`BottomEnd`) while
  none is hidden; the gallery's "Every open tab in a list" opens it by `menu_open` from a button.
### A menu's section that scrolls, an item that leaves the menu open, submenus opened by a press, and popovers placed as Orchester's are

- **Question.** Orchester's kit cannot move its last menus and popovers onto `ui::Menu` and `ui::Popover`: the slash
  menu's skills, the @mention files, a choice field's options, the base branch and the browser's overflow menu are
  rows in a section that scrolls, which lurq's menu does not reach (the kit draws them as standalone items with keys
  of its own); a filter that chooses several is a menu whose rows must not close it; a card's *Move to*, *Priority*
  and *Tags* open their lists on a press, not under the pointer; a menu at the pointer over a row and a popover the
  app opens (the kanban question) must not take a press of their anchor for a press of a trigger; and the status
  bar's popover stands 12 from the bar's end and a chip's popover inside its column, which `ui::Popover` cannot say
  (one offset, no inset of `within`). Should lurq's menu and popover do these?
- **Decision (Ivan, 2026-11-21: "давай додай можливості в лурк ці").**
  1. `MenuEntry::Scroll { entries, max_height }` and `Menu::scrolling(entries, max_height)`: a section of the menu
     that scrolls past `max_height` (the part `scroll`, `x-scroll`), whose items stay the menu's: they close it, are
     named after it, are reached by the arrows and by typing their label, and the focused one is scrolled into
     view; under `keeps_focus` they are counted among the items the keys move, and the active one is scrolled into
     view. `Menu::entry(MenuEntry)` adds any entry.
  2. `MenuItem::keeps_open(true)`: choosing the item calls its handlers and leaves the menu open, the focus where it
     was (or, under `keeps_focus`, the active item where it was): a multi-select filter's option, checked or not.
  3. `Menu::submenus(SubmenuOpen::Press)`: the submenus of the menu's items open on a press of their item (and Enter,
     Space and Right), and a press of an open one's item closes it; the pointer opens and closes none.
     `SubmenuOpen::Hover`, the default, is today's.
  4. `Menu::switch_on_anchor_press(false)` and `Popover::switch_on_anchor_press(false)`: the anchor is no trigger of
     a dropdown, as the engine's `Popup` already says.
  5. `Popover::cross_offset(value)`: how far the popover is moved along the edge it stands on, toward the end (or
     down, beside its anchor), besides `offset` away from it. `Popover::within_inset(element, Padding)` and the
     engine's `Overlay::within_inset` / `Popup::within_inset`: kept inside the box of `element` less the inset on each
     side.
  6. The suspected bug, a popover over its control with an offset of -6 standing 6 into the control: checked with a
     test first, fixed if the engine is wrong.
- **Why.** What Orchester's kit needs to drop its `standalone` items and `held_panel`, its `popup_by_app`, and the
  arithmetic of `bar_popover` and `popover_inside`. None of it is Orchester's alone: long menus scroll, filters choose
  several, many apps open submenus on a click.
- **State.** Built on `claude/k7-b-menus` (2026-11-21): `MenuEntry::Scroll`, `Menu::scrolling`, `Menu::entry`, the part
  `MenuPart::Scroll`; `MenuItem::keeps_open`; `Menu::submenus(SubmenuOpen)`; `Menu::switch_on_anchor_press`,
  `Popover::switch_on_anchor_press`; `Popover::cross_offset`, `Popover::within_inset`, `Overlay::within_inset`,
  `Popup::within_inset`. The suspected bug is no fault: a popover's or a menu's offset is away from its anchor on every
  side, over it too, so -6 over a control stands 6 into it as documented (`popover_place` pins it); Orchester's kit
  passes `-gap` for `PopoverSide::Above` and should pass `gap`. The gallery's Menu page has "A section that scrolls, a
  filter, submenus on a press"; the Popover page's bar popover uses the cross offset.
### A list item's detail between its title and its description

- **Question.** A list item's `detail(element)` stands under the description. Orchester's setting rows (Settings ›
  Browser › Program path) say the label, then the value on a line of its own (the program's path), then the hint,
  and a link under the hint as well: one row with an element over its description and another under it. Can a list
  item put an element between its title and its description?
- **Decision (Ivan, 2026-11-21: "давай додай можливості в лурк ці").** `ListItem::subtitle(element)`: an element of
  the app's on a line of its own under the title's line and over the description, after those given before, in a
  part of its own, `subtitle` (`x-subtitle`, `x-subtitle-2`), whose presses are its own as a detail's are. The
  details stay under the description, so a row has both.
- **Why.** What Orchester's kit needs to build its `SettingRow` on `ui::ListItem` (its `detail` and its `link`). A
  place of its own, not a switch of where every detail goes, since the row has one of each.
- **State.** Built on `claude/k7-c-rows` (2026-11-21): `ListItem::subtitle`, the part `ListItemPart::Subtitle`,
  `ListItemView::subtitles`; the gallery's List page says a program's path in "Saying more".

### A checkbox's, a radio's and a switch's label over several lines

- **Question.** `ui::Checkbox`, `ui::Radio` and `ui::Switch` keep their label on one line. Orchester's kit has a
  checkbox whose label may be long (one that names a folder) and wraps within the parent's width, the box beside
  its first line, and draws it itself with lurq's box alone. Can lurq's controls wrap their label?
- **Decision (Ivan, 2026-11-21: "давай додай можливості в лурк ці").** `Checkbox::label_wraps(true)`, and the same
  on `Radio` and `Switch`, which draw their label alike: the label goes on to more lines within the width the
  control is given, and the box (the mark, the track) stands beside its first line, centered on it. Not unless
  told: a label on one line stays the default, as a control that grows to its parent's width would move layouts
  that have one now.
- **Why.** What Orchester's kit needs to drop its own wrapping checkbox (`Toggle::wrap_label`). The three controls
  draw their label the same way, so they gain it together.
- **State.** Built on `claude/k7-c-rows` (2026-11-21): `Checkbox::label_wraps`, `Radio::label_wraps`,
  `Switch::label_wraps`, and the field `label_wraps` of their views; a mark taller than the first line (the switch's
  track) has the line in its middle. The gallery's Checkbox, Radio and Switch pages show "A label over several lines".

## 2026-11-20

### The list of every open tab: the app's to know, its keys first, its rows, its place and its words

- **Question.** Orchester's title bar moved onto `ui::WindowTabs` in its list mode with the list of every open tab
  (`WindowTabsMenu::All`), and had to work round what the list could not do: the app could not know whether the list
  was open; its keys (Ctrl/Cmd+W on a row, Enter) reached the page first, so the window's Ctrl+W closed the active
  tab as well and a question's Enter under the list confirmed it; a row said one text, where Orchester's says the page
  and, quieter, the project, with its mark that something waits; the panel stood under the More button, 4 below it,
  where Orchester's stands 4 under the title bar, 8 inside the window's edge and never lower than 48 above its
  bottom; a search moved no row into view, and the rows under the search field stood 2 apart where the design has
  them abut; the More button's tooltip said lurq's words. Should lurq's list do these?
- **Decision (Ivan, 2026-11-20: "роби", on the K6 list).**
  1. `WindowTabs::menu_open(Signal<bool>)`: whether the More button's menu is open is the app's signal, which the
     strip sets as it opens and closes and the app may set; `on_menu_open_change(bool)` hears each change a person
     makes. An element built with `keys_first(true)` (the engine's, `NodeUpdate::keys_first`) hears a key before the
     rest of the tree while the focus is in it, and what it stops (`stop_propagation`) the rest of the tree does not
     hear; what the window does by default with the key still happens unless it is prevented. The list is one: the
     keys it acts on while the focus is in it (Ctrl/Cmd+W, Enter, Escape, the arrows, and every key without Ctrl,
     Alt or Cmd) are its own.
  2. `WindowTab::list_label(&str)` and `list_detail(&str)`: what the tab's row says in place of its label, and a
     quiet text after it (the part `item_detail`), both searched; `WindowTab::list_trailing(element)`: the app's
     elements in the row, after the mark of a tab not in the strip (the part `item_marks`). They are elements of
     their own, apart from the tab's `trailing`, so their ids do not collide with the tab's.
  3. `WindowTabs::list_clear_of(element)`: the list stands clear of that element's box (the title bar) on the side
     it opens on, not of the More button's, lined up with the button along it; `list_inset(f32)`: how far it stays
     inside the window's edges (8 unless told), which it is never lower than either, its rows scrolling.
  4. While the list is open, the row of the selected tab, or the first that matches the search, is scrolled into
     view, after each change of the search too. A state of the strip, `searchable`, is on while the list leads with
     its search field; the default recipe makes the rows abut then.
  5. `WindowTabs::more_tooltip(Fn(usize) -> String)`: what the More button's tooltip says for the count of hidden
     tabs, and what it says of itself to what reads the tree; the locale's words unless told.
  6. A `within` rule of a part in no interaction group answers to the innermost button around it, as to a group:
     `within_hovered(ButtonPart::Label, ..)` paints the label of a hovered `ui::Button`, and so does a rule of the
     More button's label. Where a group is around the part, it answers to the group as before.
- **Why.** What Orchester's kit needs to drop its workarounds (`navigation/input.rs`'s check of a layer over the page,
  the question's check of where the focus is) and its own sizing of the list, and to keep the design's rows. None of
  it is Orchester's alone: a browser's tab search says a page and its site, stands under its bar, and takes its keys.
- **State.** Built on `claude/k6-a-tabs-list` (2026-11-20): `WindowTabs::menu_open`, `on_menu_open_change`,
  `list_clear_of`, `list_inset`, `more_tooltip`; `WindowTab::list_label`, `list_detail`, `list_trailing`; the parts
  `ItemDetail` and `ItemMarks` and the state `Searchable`; the engine's `keys_first`; a `within` rule in no group
  answering to its button. The gallery's "Every open tab in a list" says each file's folder.
### A checkbox's and a switch's element ref, and a mark alone for a row pressed as a whole

- **Question.** Orchester's toggles take an element ref, so a screen can move the focus to one; `ui::Radio` has one,
  `ui::Checkbox` and `ui::Switch` do not. And its rows pressed as a whole (a filter's option, a choice of an export)
  draw a checkbox's or a radio's mark alone (`check_mark`, `radio_mark` of its kit): no press, no label and no focus
  of its own, the row saying that it is checked. Can lurq's give both?
- **Decision (Ivan, 2026-11-20: "роби", after the K6 list was put to him).** `Checkbox::element_ref` and
  `Switch::element_ref`, as `Radio::element_ref`: the ref is on what is pressed and focused (the box, the track, or
  the whole where it is `whole`). The mark alone is a form of the components that already draw it, not a new
  component: `Checkbox::mark_only(true)` and `Radio::mark_only(true)` draw the box with its check or dash, the round
  mark with its dot, in their recipes' parts and states, with no press, no focus, no stop of Tab and no label; the
  mark is hidden from what reads the tree, for the row around it is the control and says it is checked. Its id is
  on the box or the mark, its check `x-indicator`, its dot `x-dot`; its element ref, where it has one, on the box.
- **Why.** What Orchester's kit needs to drop its own toggle; a mark of the same recipe keeps one look for the
  checkbox and the row that only shows one, which a new component would have had to copy.
- **State.** Built on `claude/k6-c-controls` (2026-11-20): `Checkbox::element_ref`, `Switch::element_ref`, `Checkbox::mark_only`, `Radio::mark_only`, `CheckboxView::mark_alone()`, `RadioView::mark_alone()`; the gallery's "Its mark alone" on the Checkbox and Radio pages.

### The page a breadcrumb is on says its whole name while it is cut, and the ids of its separators

- **Question.** K5 gave a breadcrumb's links a tooltip with their whole name while they are cut
  (`Breadcrumb::link_max_width`). The page one is on, its last step, is cut too where the row is short, and says
  nothing. And Orchester's kit numbers its separators from `-separator-1`, where lurq's part-ids rule names them
  `x-separator`, `x-separator-2`. Should the page say its name, and which ids do the separators keep?
- **Decision (Ivan, 2026-11-20: "роби", after the K6 list was put to him).** The page's name has a tooltip that
  shows only while it is cut, in every breadcrumb, as a link's has with `link_max_width`: the page is cut in any of
  them. The separators keep lurq's ids, the part-ids rule's (`x-separator`, `x-separator-2`, ...): a repeated part
  with no key of its own is numbered from its second node, in every component, and the app reads those. This is
  written in the breadcrumb's page.
- **Why.** What Orchester's kit needs; one rule for the ids of repeated parts is what lets a test or an agent guess
  them, and a breadcrumb that numbered from 1 would be the only one.
- **State.** Built on `claude/k6-c-controls` (2026-11-20): the page's tooltip in `BreadcrumbView::step`, the refs kept by a mounted breadcrumb for every step; the ids written in `Breadcrumb::id` and the breadcrumb's page, held by a test.

### A list item whose title and description are still read, and the ids of a row that says something under it

- **Question.** Orchester's settings rows show a skeleton's bone in place of their label or their hint while it is
  read (`label_reading`, `hint_reading`). And they have two ids: `<id>-row`, the frame of the row and of what it
  says under itself, and `<id>-open`, the part that is pressed. `ui::ListItem` has neither the bones nor a second
  id. What does lurq give, and how does the app map its ids?
- **Decision (Ivan, 2026-11-20: "роби", after the K6 list was put to him).** `ListItem::title_pending(true)` and
  `ListItem::description_pending(true)` put a bone in place of the title's words or the description's, as long as
  the recipe's parts `title_skeleton` and `description_skeleton` say (a line of the title's height, a share of the
  room), the row saying to tooling that it is busy and still called by its title. Ids keep the part-ids rule: the
  row that is pressed is the list item's root and has its id `x`, as every pressed component of lurq has its id on
  what is pressed; a row that says something under itself is held with it in a part `item`, `x-item`. The app maps
  its `<id>-open` to `<id>`, and its `<id>-row` to `<id>-item` where the row has something below, and to `<id>`
  where it has not (the row is the whole item then). A second id for one node (a `-press` beside the root's) would
  be two names for it.
- **Why.** What Orchester's kit needs to move its settings rows onto `ui::ListItem`; a row of a list that loads its
  words is common.
- **State.** Built on `claude/k6-c-controls` (2026-11-20): `ListItem::title_pending`, `description_pending`, `ListItemView::bone`; parts `title_skeleton`, `description_skeleton` and `item`. A description still read draws the row as one of two lines.

### A badge's and a status label's word say themselves whole while they are cut

- **Question.** Orchester's cut badges and status chips put their whole word in a tooltip while it is cut. A
  `ui::Badge` that gives way (`truncate`) and a `ui::StatusLabel` cut their word and say nothing. Should they?
- **Decision (Ivan, 2026-11-20: "роби", after the K6 list was put to him).** Both: `tooltip_when_cut(true)` puts
  the whole word in a tooltip that shows only while the word is cut, as `Tooltip::when_cut` does; and
  `word_ref(ElementRef)` refers to the word's text, so that an app can put a tooltip of its own on it
  (`Tooltip::when_cut(&word)`, with a hint), or read whether it is cut. Off unless told.
- **Why.** What Orchester's kit needs; the built-in one is what most apps want, and the ref what the rest need.
- **State.** Built on `claude/k6-c-controls` (2026-11-20): `Badge::tooltip_when_cut`, `Badge::word_ref`, `StatusLabel::tooltip_when_cut`, `StatusLabel::word_ref`. A badge on an element (`on`) has no such tooltip.

### How far a skeleton's pulse dims

- **Question.** A skeleton pulses from whole to half its opacity and back. Orchester's design dims to 0.55. Can an
  app or a theme say how far?
- **Decision (Ivan, 2026-11-20: "роби", after the K6 list was put to him).** A part of `SkeletonMotion`:
  `SkeletonMotion::dim_to(0.55)` is the opacity the pulse dims to at its middle, 0.5 unless told, in hundredths
  between 0 and 1; a theme gives it with the rest of the motion (`Theme::set_skeleton_motion`), a skeleton its own
  with `Skeleton::motion`. Skeletons that dim alike still pulse in one phase.
- **Why.** What Orchester's kit needs; how far a placeholder dims is part of its motion, which a theme already says.
- **State.** Built on `claude/k6-c-controls` (2026-11-20): `SkeletonMotion::dim_to`, `dimmed`; a pulse's keyframes for each hundredth, lurq's ids `0xFF9B` to `0xFFFF` (`SKELETON_PULSE` stays the one of half).
### A menu that leaves the focus in the app's field

- **Question.** Orchester's slash commands, @mentions and filter fields open a menu under a text field while the
  person goes on typing in it: the arrow keys move a highlighted row, Enter chooses it, Escape closes the menu, and the
  focus never leaves the field (a combobox's `aria-activedescendant`). `ui::Menu` takes the focus as it opens, and its
  rows are reached by moving the focus. Can a menu leave the focus where it is?
- **Decision (Ivan, 2026-11-20: "роби", after the K6 list was put to him).** `Menu::keeps_focus(&MenuKeys)`: the panel
  opens without taking the focus, its items take none (a press of one leaves it in the field), and one item is the
  active one (state `active`, `a11y_selected`), the first that can be chosen, again whenever what the menu holds
  changes. `MenuKeys::new(field)` is made once by the app, as a `DateMemory` is, with the element the focus stays in:
  while that element has the focus the panel reads the keys, Up and Down move the active item round the list, Enter
  chooses it, Ctrl+Enter (Cmd+Enter on macOS) asks for it aside, Escape closes the menu, and the rest go on to the
  field. A field whose own keys come first (Enter sends) forwards the key with `MenuKeys::key_down(&event)`, which says
  whether it took it; the panel then leaves that key alone. The pointer on an item makes it the active one.
- **Why.** What Orchester's kit needs to put its slash and mention menus on `ui::Menu`; every app with a search field
  over a list of choices needs the same.
- **State.** Built on `claude/k6-b-menus-calendar` (2026-11-20): `Menu::keeps_focus`, `MenuKeys` (`new`, `field`,
  `active`, `key_down`), `MenuItemState::Active`; and `Popover::keeps_focus(bool)`, a popover that leaves the focus
  where it is. A menu that keeps the focus does not tell the field an `a11y_activedescendant`: the field is the app's,
  and the active item says `a11y_selected`.

### A menu item asked for aside

- **Question.** `Button`, `ListItem`, `Tab` and the sidebar's items have `on_open_aside`, the middle button and a press
  with Ctrl (Cmd) that opens what they stand for beside what is open. Orchester's menu items open places by the same
  rules. `ui::MenuItem` has only `on_select`.
- **Decision (Ivan, 2026-11-20: "роби", after the K6 list was put to him).** `MenuItem::on_open_aside(handler)`, as
  `Button`'s: the middle button, a press with Ctrl (Cmd on macOS), and Ctrl+Enter (Cmd+Enter) on the focused item, or
  on the active item of a menu that keeps the focus elsewhere. Such a press is the handler's alone (`on_select` is not
  called) and the menu closes, as after a choice. An item that opens a submenu or a page has none.
- **Why.** What Orchester's kit needs (its `MenuItem::opens`); the same press means the same thing on every control.
- **State.** Built on `claude/k6-b-menus-calendar` (2026-11-20): `MenuItem::on_open_aside`.

### A calendar's heading with its buttons at the end, and its keys read without the focus

- **Question.** Orchester's date picker puts the month first and both buttons after it at the heading's end, and reads
  the calendar's keys at its panel while the focus stays where the app keeps it (the panel, a field): a ring marks the
  day the keys are on, Enter picks it and the picker closes. `ui::Calendar` has the month between its buttons, and its
  keys move the focus from day to day.
- **Decision (Ivan, 2026-11-20: "роби", after the K6 list was put to him).** `Calendar::heading(CalendarHeading::MonthThenNav)`
  lays a heading out as the month, then the button before and the button after at its end; `CalendarHeading::Centered`,
  the month between them, stays the default. `Calendar::keys(CalendarKeys::Panel)`: the days take no focus, a day is
  the one the keys are on (state `cursor`, the chosen one or today to begin with), and the panel reads the keys
  wherever the focus is while the calendar is shown: the arrows, PageUp and PageDown (a year with Shift) move that day,
  showing its month, and Enter chooses it, which tells `Calendar::on_choose` (now the app's too, told of every choice,
  of what is chosen already as well) so that a picker closes. A key a handler before it took (`prevent_default`) is
  left alone, and so is Enter where the focus is on what takes Enter itself (a button of the footer). `CalendarKeys::Days`
  stays the default. The day the keys are on is kept in a `DateMemory` or by a mounted calendar.
- **Why.** What Orchester's kit needs to put its picker's grid on `ui::Calendar`.
- **State.** Built on `claude/k6-b-menus-calendar` (2026-11-20): `CalendarHeading`, `CalendarKeys`,
  `Calendar::heading`, `Calendar::keys`, `Calendar::on_choose`, states `cursor` and `nav_at_end`,
  `CalendarView::cursor_day`. Of several months, both buttons stand at the end of the last month's heading.

### Page tabs that keep their places, an icon after a label, and tabs at the line's end

- **Question.** Orchester's page tabs keep the room of the selected label's heavier weight in every tab, so that
  switching moves no tab (as a browser's tab bar does); a tab not built yet ends in a lock after its words; and a
  page's Settings tab stands at the far end of the line after its lists. `ui::Tabs` widens a tab as it is selected, has
  an icon only before the label, and puts only the app's element (`Tabs::end`) at the end.
- **Decision (Ivan, 2026-11-20: "роби", after the K6 list was put to him).** `Tabs::reserve_selected_width(true)`: each
  label holds the room it takes in the selected tab's style, so a switch moves nothing; off unless told, so what an app
  sees does not change. `Tab::trailing_icon(name)`: an icon after the label and its count, badge and dot (part
  `trailing_icon`). `Tab::at_end(true)`: the tab stands at the end of the line, after the note and the app's element,
  with the tabs so placed; it is still a tab of the list, reached by its arrow keys and in the More menu in its order.
- **Why.** What Orchester's kit needs to put its page tabs on `ui::Tabs`.
- **State.** Built on `claude/k6-b-menus-calendar` (2026-11-20): `Tabs::reserve_selected_width`, `Tab::trailing_icon`
  (part `trailing_icon`), `Tab::at_end`; mounted tabs count the tabs at the end in what the list needs to stand whole.

### A dialog's first focus, key caps in the app's words, and a note's elements that wrap

- **Question.** Orchester's dialogs that Enter confirms (delete, save) give the focus to their main action, or to no
  control, so that Enter does what the note says; `ui::Dialog` gives it to its first stop of Tab (Cancel), and Enter
  presses Cancel. Their note writes the keys in the app's own words ("Enter", "Esc", translated) and the caps have ids;
  `note_key` writes the platform's names and glyphs, and its caps have none. A long reason in the note
  (`note_child`) ran out of the note in place of wrapping.
- **Decision (Ivan, 2026-11-20: "роби", after the K6 list was put to him).** `Button::autofocus(true)`: the focus goes to
  the button as the dialog, popover or menu it is in opens (the engine's `autofocus`, which `ui::Button` did not pass
  on). `Dialog::initial_focus(DialogFocus::Panel)`: the panel itself takes the focus, a stop of Tab before its first
  control, so Enter confirms and presses no button; `DialogFocus::FirstControl` stays the default.
  `Dialog::note_key_worded(cap, words)`: a cap that says the app's word as it is. Every cap of the note is named by
  the new part `note_key_cap` (`x-note_key_cap`, `x-note_key_cap-2`). An element `note_child` puts in the note gives
  way where the note is short and is never wider than it, so a text in it wraps.
- **Why.** What Orchester's kit needs to put its dialogs on `ui::Dialog`.
- **State.** Built on `claude/k6-b-menus-calendar` (2026-11-20).

### Window tabs that keep a gap between them, and fit by it

- **Question.** Orchester's design puts 2 between its title-bar tabs and before the add button and the More button.
  `ui::WindowTabs` counted the strip's width from its tabs, its separators and its add button, never a gap, and in
  the list mode it counted the separator of a tab only while the tab was in the strip: a tab that left for the More
  button's menu needed less room to come back than it took once back, and with a gap it never came back at all.
  Should the strip keep a gap, and how does it fit?
- **Decision (Ivan, 2026-11-20: "так давай роби в луркі").** The gap of the `list` part is the room between two tabs
  and before the More button, the gap of the `root` part the room before the add button; both are counted wherever
  the strip reckons its width, and a tab leaves the strip with its gap and its separator, so it comes back as soon as
  the room it took is there again. A separator stands by the tabs on either side of it whether they are in the strip
  or not, and the separator before the add button keeps its room in the list mode whether it shows or not. A separator
  the recipe makes 0 wide is not laid out. The default recipe has no gap: what an app sees does not change.
- **Why.** What Orchester's kit needs: its strip is lurq's, with the design's gap, and a tab that left comes back when
  the window grows.
- **State.** Built on `claude/k5-a-tabs-small` (2026-11-20): the gaps of `list` and `root` counted, the list mode's strip as wide as its tabs are laid out (the list in a column, so the strip's line takes room from it and does not drop it whole), separators by the tabs on either side whatever is hidden, the one before the add button keeping its room in the list mode.

### The More button's menu may list every open tab

- **Question.** Orchester's tab list (its old `chrome/tab_list`) is the list of all open tabs, not only the hidden
  ones: a search field once there are more than eight, a close button on each row (and Ctrl/Cmd+W on the row the keys
  are on), marks for the current tab and for the tabs not in the strip, Ctrl+Shift+A (Cmd+Shift+A) to open it, a
  tooltip on its button with the count of hidden tabs, and its button pressed with an up-chevron while it is open.
  `WindowTabs`' list mode lists only the hidden tabs in a plain menu. Should lurq's list do Orchester's?
- **Decision (Ivan, 2026-11-20: "так давай роби в луркі").** Yes, as an option of the list mode:
  `WindowTabs::menu(WindowTabsMenu::All)` makes the More button's menu a panel of every tab in the strip's order,
  with all of the above; `WindowTabsMenu::Hidden`, the menu of the hidden tabs, stays the default.
  `WindowTabs::list_shortcut(bool)` is the optional Ctrl+Shift+A (Cmd+Shift+A on macOS) that opens and closes it,
  apart from the window's other shortcuts. Every word is in the locale; the More button says while it is open with
  a state of the strip (`menu_open`) a recipe styles, and its chevron points up then.
- **Why.** What Orchester's kit needs to drop its own list and keep its behaviour; a browser's tab search is the same
  thing, none of it Orchester's alone.
- **State.** Built on `claude/k5-a-tabs-small` (2026-11-20): `WindowTabsMenu`, `WindowTabs::menu` and `list_shortcut`, the state `MenuOpen`, the parts of the list, four words of the locale; the gallery's "Every open tab in a list".

### A window tab as wide as what it shows, up to a cap

- **Question.** Orchester measures each tab's label after a layout (`tab_measure`, `tab_fit`) to give a tab the
  width of what it shows, capped. Can lurq size a tab to its content?
- **Decision (Ivan, 2026-11-20: "так давай роби в луркі").** `WindowTab::fit_content(max)`: the tab is as wide as
  its icon, label, marks and close slot, up to `max`, where its label ends in an ellipsis; in the scroll mode it
  still gives way down to the recipe's least width, and in the list mode it keeps that width and leaves the strip
  whole. The strip is as wide as such tabs are laid out, with no measuring of the app's.
- **Why.** What Orchester's kit needs to drop `tab_measure` and `tab_fit`.
- **State.** Built on `claude/k5-a-tabs-small` (2026-11-20). In the scroll mode the strip is reckoned with such a tab at its cap, a label's width being unknown before the layout.

### A tag's remove handler is given the event

- **Question.** Orchester's chips sit in rows a press opens; the press on a chip's remove button must not reach the
  row. `Tag::on_remove` is given nothing. Should it be given the event?
- **Decision (Ivan, 2026-11-20: "так давай роби в луркі").** Additively: `Tag::on_remove_event(|event| ..)` is given a
  `TagRemoveEvent`, the press or the key that took the tag away, which the handler stops (`stop_propagation`) so
  nothing around the tag hears it. `on_remove(|| ..)` stays as it was.
- **Why.** What Orchester's kit needs; breaking `on_remove` for it would break every app that has one.
- **State.** Built on `claude/k5-a-tabs-small` (2026-11-20).

### A badge that cuts its word where it has less room

- **Question.** Orchester's badges stand in rows that narrow, and cut their word with an ellipsis there. A
  `ui::Badge` keeps its width. Should it give way?
- **Decision (Ivan, 2026-11-20: "так давай роби в луркі").** `Badge::truncate(true)`: the badge gives way where it
  has less room than its word, down to its dot and icon and its padding, and its word ends in an ellipsis; what
  reads the tree is still told the whole word. Off unless told.
- **Why.** What Orchester's kit needs.
- **State.** Built on `claude/k5-a-tabs-small` (2026-11-20).

### A part's foreground wins over the color of its typography role

- **Question.** lurq colored a part's text by the part's `foreground` only when the text's style had the default
  color, so an app whose typography roles carry colors (Orchester's) saw a recipe's `foreground` ignored: a primary
  button's label in the role's color and not on the accent. Orchester works around it with a twin of each role in no
  color. Which wins?
- **Decision (Ivan, 2026-11-20: "так давай роби в луркі").** A part style that sets a `foreground`, at rest or in any
  of its states, colors its own text even where its typography role names a color: the role's color is dropped from
  the text of that part, which takes the part's foreground. Where the part sets a foreground only in a state, the
  role's color is the text's at rest. A role's color still applies where the part sets no foreground at all.
- **Why.** A recipe says what a part looks like; its `foreground` is the more particular of the two, and the role's
  color is a default for text that names nothing else.
- **State.** Built on `claude/k5-a-tabs-small` (2026-11-20), in `ResolvedPart::text`, the text every renderer draws a part's words with. A text a renderer resolves from `TextPatch::resolve` itself (a highlight's runs, a watermark) is as it was.
### Tabs with a note at the end, a dot, a count still read, and a tab a press leaves alone

- **Question.** Orchester's page tabs (`ui/tabs.rs` of its kit) have quiet words at the strip's end (why a tab cannot
  be opened), a rule between groups of tabs, a dot after a tab's count in the tone of what it counts (a service that
  crashed), a quiet count apart from the badge of what waits for the person, a count's bone while the count is read,
  and the tab of the page shown that a press leaves alone (it keeps the panel it shows). `ui::Tabs` has the rule
  (`Tab::separated`) and the quiet count (`Tab::count`, apart from `Tab::badge`), and none of the rest. Can it host
  them (K5, package C)?
- **Decision (Ivan, 2026-11-20: "так давай роби в луркі").** `Tabs::note(&str)` puts quiet words at the end of the
  list's line (part `note`), and `Tabs::end(element)` an element of the app's there (part `end`); both give way first
  where the line is short. `Tab::dot(PaletteColor)` draws a dot after the count and the badge in a role of the
  palette (part `dot`, its size the recipe's). `Tab::count_pending(true)` shows a skeleton in the count's place,
  as wide as one digit (part `count`, its bone `count_skeleton`), and says the tab is busy to tooling.
  `Tab::inert(true)` is a tab a press leaves alone: it is drawn as it is, selected or not and not dimmed, but a
  press, its item in the menu of the overflowing form and the arrow keys neither select nor focus it (state `inert`,
  no pointer cursor). The rule and the quiet count are already lurq's.
- **Why.** Each is what a page's tabs show in many apps; with them the kit's page tabs are `ui::Tabs` dressed by the
  app's recipe.
- **State.** Built on `claude/k5-c-rows-forms` (2026-11-20): `Tabs::note`, `Tabs::end`, `Tab::dot`,
  `Tab::count_pending`, `Tab::inert`; parts `dot`, `count_skeleton`, `note`, `end`, state `inert`;
  `TabsView::count_bone`, `end_of_line`. The note and the element are not counted in what the list needs to stand
  whole, so a list that just fits keeps its form and the note gives way.

### A list item with tags and an (i) after its title, elements under its words, and parts under the row

- **Question.** Orchester's grouped rows and settings rows (`ui/row_group.rs`, `ui/setting_rows.rs`) have tags after
  the label (*Default*, *Changed*), an (i) after it with the rest of what the setting does in its tooltip, a link
  under the hint, and what the row says under itself (a problem, a code to copy) inside the row's box under it.
  `ui::ListItem` has a title and a description of text. Can it hold them, and which ids does the app read?
- **Decision (Ivan, 2026-11-20: "так давай роби в луркі").** `ListItem::tag(element)` puts the app's elements after the
  title, on its line (part `tags`); `ListItem::info(&str)` the mark of an `InfoLabel` after the title and the tags,
  its words in a tooltip (part `info`) that shows wherever the row is rendered; `ListItem::detail(element)` an element
  of the app's under the description in the text's column (part `detail`): a link, a path; `ListItem::below(element)`
  what the row says under itself, across the row under its line, in a part `below` that a press of the row does not
  reach. The ids stay lurq's part names: `x-title` and `x-description`, not the kit's `x-label` and `x-hint`. The app
  reads lurq's (its tests and its MCP readers move to `-title` and `-description`); a lurq part is named after what it
  is in every component, and a second name for one part would be two ids for one node.
- **Why.** A settings row and a grouped row are list items with a few more things around the title; with them the
  kit's rows are `ui::ListItem` in a `ui::List`.
- **State.** Built on `claude/k5-c-rows-forms` (2026-11-20): `ListItem::tag`, `info`, `detail`, `below`; parts `tags`,
  `info`, `detail`, `below`; the title's node now has its id `x-title`. A row with something below it is a column
  of the row (its id) and the part `below`, the key on the column.

### A field without a label, and rows under its description

- **Question.** Orchester's form fields (`ui/field/` of its kit) are often a control alone with its hint, named by the
  control (a search box, a field of a table's row), and its controls add error rows of their own under the field.
  A `ui::Field` with an empty label draws none, but gives some controls an empty name over their own, and has
  nothing under its description. Can it?
- **Decision (Ivan, 2026-11-20: "так давай роби в луркі").** `Field::unlabeled(control)` is a field with no label: the
  control keeps the name it has of its own (its hidden label, its own `label`), and no control takes an empty name
  from a field (each control's `in_field` leaves its name alone where the field's label is empty). A field beside
  its label (`Horizontal`) keeps the label's column, so its control stands in line with the others of the form.
  `Field::below(element)` adds the app's elements under the description, one under another (part `below`): error
  rows, a count, a link.
- **Why.** The kit's fields are lurq's only if a field can be a control alone, and if what the app says under it has a
  place that is the field's.
- **State.** Built on `claude/k5-c-rows-forms` (2026-11-20): `Field::unlabeled`, `Field::below` (part `below`); the
  controls that took an empty name from a field (a radio and a switch with their labels hidden, a select, a
  listbox, the groups, a rating and others) keep theirs, and a drop zone keeps a label of its own.

### Key caps in a dialog's note, and a veil that leaves a band of the app's at the top

- **Question.** Orchester's confirmations say at their footer's start what Enter does and that Esc cancels, each with
  its key cap (`Keys` in `08e · History · Delete confirmation`), and its scrim stops under its title bar. A
  `ui::Dialog`'s note is words alone; its veil starts under the title bar a `WindowChrome` says
  (`WindowHandle::title_bar_inset`), and nothing else. Can a note hold key caps, and can the veil leave more of the
  top?
- **Decision (Ivan, 2026-11-20: "так давай роби в луркі").** `Dialog::note_key(keys, words)` adds a key cap (a
  `ui::Kbd` of `keys`, as `Kbd::shortcut` writes them for the platform; part `note_key`) and its words in the note's
  type to the note, after its text, in the order given; `Dialog::note_child(element)` adds any element of the app's
  there. A note of keys alone is a note. `Dialog::inset_top(f32)` leaves that much of the top of what the veil covers
  to what is under it, which takes the pointer there (a bar the app draws itself, not a `WindowChrome`); the panel is
  centred in the rest. The title bar of a `WindowChrome` is left without it, as before.
- **Why.** What a key does is said with its key cap in many apps' footers; and a bar that is not the chrome's is still
  the app's to keep in reach while a dialog asks.
- **State.** Built on `claude/k5-c-rows-forms` (2026-11-20): `Dialog::note_key`, `note_child`, `inset_top`; part
  `note_key` (its id `x-note_key`, `x-note_key-2`). A note with key caps wraps them onto more lines where it is
  short, and cuts a pair's words where one pair is wider than the note.

### A button whose label takes its room, whose description wraps, and that tells its focus

- **Question.** Orchester's select-like buttons put their chevron at the button's end with the label taking the room
  before it; its stacked answers say what a press leads to under the label in several lines; and an answer tells the
  app when the keyboard focuses it (its supporting copy changes). A `ui::Button` centres its content, cuts its
  description to one line, and has no focus handler. Can it?
- **Decision (Ivan, 2026-11-20: "так давай роби в луркі").** `Button::fill_label(true)` (state `fill_label`): the
  label (with its description) takes the room the button has, its content starts at the button's start, and what is
  after the label (a trailing icon, an element) stands at the end. `Button::description_wraps(true)` (state
  `description_wraps`): the description goes on to the next lines in the room the button has, in place of one line
  cut with an ellipsis. `Button::on_focus(handler)` is called when the button takes the focus, from the keyboard or
  from the app; a second handler is called after the first.
- **Why.** A select's trigger, a stacked answer and a focus that changes what is said beside it are buttons in the
  kit; with these they are `ui::Button`, and the kit's own frame goes.
- **State.** Built on `claude/k5-c-rows-forms` (2026-11-20): `Button::fill_label`, `description_wraps`, `on_focus`;
  states `fill_label` and `description_wraps`. The description's id stays `x-description` (the kit's stacked answer
  has `-consequence`: the app reads lurq's).
### A menu whose rows are the app's, and panels placed by another frame

- **Question.** Orchester's menus (`ui/menu.rs` of its kit, and the menus of its pickers, its slash and mention
  lists, its context meter) are a panel the app builds itself: its own rows (a label cut to its room with its words in
  a tooltip, a detail after the label on one line or under it, a hint at the end, a row 40 high for an agent and its
  model, a row of an unavailable choice only faded whose reason a foot under the rows says once), separators, a foot
  of words, sections. `ui::Menu` owns its item list and draws each item itself: the kit could take its look,
  keyboard, focus and dismissal only by giving up its rows. Its popovers and menus also open by a frame that is not
  their trigger (the status bar's popover above the bar and at its end while the bar's item stays the trigger) or at
  a point. Should a lurq menu take the app's rows, and a popup be placed by another element?
- **Decision (Ivan, 2026-11-20: "так давай роби в луркі").** Yes:
  1. A `MenuItem` takes the app's element as all it shows (`MenuItem::content(element)`), in place of its icon, label,
     detail and end; the item keeps everything else: its root is the item that is pressed, reached by the arrows,
     found by typing its label, called by its label to tooling, checked, disabled or unavailable for a reason
     (`a11y_description`), destructive, and choosing it closes the menu and calls its handlers. The app's recipe of
     `menu_item` gives the root its height, its padding and its fill under the pointer. So a row of the app's is a
     menu's row and the keyboard works, with no role of the menu's for the app to put on an element of its own.
  2. A menu holds the app's elements among its entries (`Menu::child`, `Menu::children`, `MenuEntry::Element`): a
     foot, a section of its own, a field. Drawn as given; one that takes the focus is reached by the arrows as an item
     is, and choosing it does what the app wires.
  3. A popup may be placed by another element than its anchor (`Overlay::placed_by`, `Popup::placed_by`,
     `Menu::placed_by`, `Popover::placed_by`): it stands at its placement of that element's box, flips and is clamped
     as it would by its anchor, and the anchor stays what it hangs from (its trigger, where the focus goes back, what
     hides it out of view). A menu and a popover may stand at a point of the window too (`Menu::at`, `Popover::at`),
     as a context menu does.
- **Why.** The kit's menus keep their rows, which are its design, and get lurq's menu: the roving focus, the typing,
  Escape, a press outside, Tab, the focus given back, flipping and clamping, `within`. A popover by the status bar no
  longer reckons its offset from where two elements were last laid out.
- **State.** Built on `claude/k5-d-overlays` (2026-11-20).

### A hover card the pointer passes through

- **Question.** The cards of Orchester's status bar show what an item of the bar is (the cloud, the MCP server, the
  runner) while the pointer rests on it: they say words, hold nothing to press, let the pointer through to what is
  under them, and go as soon as the pointer leaves the item. `ui::HoverCard` takes the pointer, stays while it is on
  the card and goes after a delay to cross to it. Can a hover card do both?
- **Decision (Ivan, 2026-11-20: "так давай роби в луркі").** `HoverCard::pass_through(true)`: the card takes no
  pointer (what is under it is hovered and pressed through it), and it goes as the pointer leaves the element it is
  about, with no delay. The focus and Escape do what they did. Staying open while the card is hovered stays the
  default.
- **Why.** A card of words over a bar the pointer moves along must not hide the next item from the pointer, nor
  linger over it.
- **State.** Built on `claude/k5-d-overlays` (2026-11-20).

### Tooltips placed by a frame, held by the app, and worded for a cut text

- **Question.** Orchester's tooltips do three things `ui::Tooltip` does not: a skill chip's tooltip opens over the
  composer box the chip sits in, clear of the box's top, and not over the chip; a message's actions show their
  tooltips themselves, the app saying which one shows ("hung" tooltips, with no hover of the tooltip's own); and a
  browser tab's label says one thing in its tooltip while it fits (the page's title) and another while it is cut.
  Can lurq's tooltip do them?
- **Decision (Ivan, 2026-11-20: "так давай роби в луркі").**
  1. `Tooltip::over(&frame)`: the tooltip keeps clear of `frame`, an element around the one it describes, on the side
     it opens on: its distance is measured from the frame's edge and it lines up with its element along it
     (`Overlay::clear_of`). It flips as it would.
  2. `Tooltip::hang(anchor, open)`: a tooltip the app shows and hides itself beside an element of its own, open while
     `open` is (a `bool` or a `Signal<bool>`): the pointer, the focus, a press and Escape do nothing to it, it takes no
     pointer, and it is an element the app puts among the children of any container.
  3. `Tooltip::hint(text)` with `when_cut`: what the tooltip says while the text is whole, in place of showing
     nothing; while the text is cut it says its own text, as before.
- **Why.** Each is how the kit's tooltips behave today, and none is Orchester's alone: a tooltip over a field's box, a
  toolbar that shows its tooltips itself, a tab's title.
- **State.** Built on `claude/k5-d-overlays` (2026-11-20).
### Copies that go where the app says, not to the system's clipboard

- **Question.** Orchester's copy buttons (its code box, the commands and links it offers to copy) write through a
  copier the app provides once: a QA copy of the app and its gallery copy to a clipboard of their own and never
  touch the person's. A copy of lurq's (a `ui::CodeBlock`'s button, a Markdown code block's, a table's, Ctrl+C in a
  field, `WindowHandle::copy_to_clipboard`) goes to the system's clipboard in a window, and only a test's `Tree`
  can put another writer in its place. Can an app say once where lurq's copies go?
- **Decision (Ivan, 2026-11-20: "так давай роби в луркі").** Yes, once for the app: `App::set_clipboard_writer` (and
  `App::set_clipboard_reader` for what a paste reads), which every copy and paste of every window of the app goes
  through, the button of a code block and the keys alike, in place of the system's clipboard; a test's writer on its
  `Tree` stays over the app's. A code block's button says it copied, or could not, by what the writer answers, as
  it says by what the system's clipboard answers.
- **Why.** What a kit's copier is for is the whole app's, not one button's: a QA copy that writes the person's
  clipboard from one place is as wrong as from another, so the hook is the app's and lurq's own copies keep their
  behaviour.
- **State.** Built on `claude/k5-e-misc` (2026-11-20).

### A calendar that marks the other end of a range, in the app's own words

- **Question.** Orchester picks the start and the end of a range in two pickers of one date each, and the calendar
  of one marks the date the other holds (the other end) in a tint of its own while the person picks. And it names
  its months and weekdays in its own words. A `ui::Calendar` of one date marks no other day, and does it take the
  app's words?
- **Decision (Ivan, 2026-11-20: "так давай роби в луркі").** `Calendar::other_end(Option<Date>)` marks the day of the
  other end of a range the calendar's date is one end of: a state `other_end` of the day, which the design's recipe
  tints as the days inside a range are, and which tooling reads (`range_other_end`). The words were already the
  app's: a calendar takes its month names, its weekdays' heads and their names from `Locale::dates` (or
  `App::set_date_locale`), whose fields an app may change one by one; this is documented and tested.
- **Why.** The kit's date picker moves onto `ui::Calendar` only with the mark it draws, and its words must be
  Orchester's own.
- **State.** Built on `claude/k5-e-misc` (2026-11-20).

### Skeletons that pulse in steps, and bones laid out as the app chains them

- **Question.** Orchester's skeletons pulse together, in 16 steps a half pulse rather than smoothly, so the window
  draws a few frames a second while one is shown, and stand still where motion is reduced. Its bones (~114 call
  sites) are columns that it sizes, rounds and flexes with a column's builder. `ui::Skeleton` pulses smoothly, and
  takes a width and a height only. Can lurq's do both?
- **Decision (Ivan, 2026-11-20: "так давай роби в луркі").** A `SkeletonMotion` says how skeletons move:
  `SkeletonMotion::SMOOTH`, as before, or `SkeletonMotion::stepped(per_second)`, each pose held until the next and
  no frame asked for between, with its `period`; a theme gives the one of every skeleton not told its own
  (`Theme::set_skeleton_motion`), and `Skeleton::motion` one skeleton's. Every skeleton still pulses in one phase,
  and stands still where motion is reduced, as before. A skeleton takes the layout an app chains on a bone:
  `radius`, `min_width`, `max_width`, `min_height`, `max_height`, `flex` and `flex_shrink`, beside its `width` and
  `height`. lurq has no margins, so there are none to take.
- **Why.** The kit's bones and its pulse move onto `ui::Skeleton` only where the bones keep their shapes and the
  pulse its cadence.
- **State.** Built on `claude/k5-e-misc` (2026-11-20).

### A radio pressed as a whole, its id on the whole, and a press kept from a row around it

- **Question.** As for a switch and a checkbox (the entry of K5-B below): Orchester's radio is one control of its
  mark and its label, found by its id as a whole and pressed inside rows. A `ui::Radio` has its id on the mark, and
  a press of it reaches a row around it.
- **Decision (Ivan, 2026-11-20: "так давай роби в луркі").** `Radio::whole(true)` and `RadioGroup::whole(true)`
  make the mark and its label one control: what is pressed, focused and ringed is the whole of them, one stop of
  Tab (one stop for the group, as before), its id on the whole and the mark, the dot, the label and the count named
  after it (`x-mark`, `x-dot`, `x-label`, `x-count`). A press of a radio, whole or not, its label too, stops there:
  a row around it is not pressed.
- **Why.** The same as for the switch and the checkbox, for the third of the kit's toggles.
- **State.** Built on `claude/k5-e-misc` (2026-11-20).

### Window tabs that hold Orchester's title-bar tabs

- **Question.** Orchester draws the tabs of its title bar itself: a Home tab of an icon alone, tabs capped at a width
  of the app's, an attention mark after a label (an amber hand with a count, or a red alert, with a tooltip), a
  middle press that closes any tab a person may close, tabs that do not fit put in a list rather than scrolled, a
  strip Tab passes by, the dot of unsaved changes beside a close button that stays, and a bar 36 high. `ui::WindowTabs`
  and `ui::WindowChrome` could do none of it. Should lurq's window tabs host them, and how?
- **Decision (Ivan, 2026-11-20: "так, давай обидва показувати одночасно - фікси ці всі пройоби в луркі").** Yes,
  all of it, in lurq:
  1. A tab takes the app's elements after its label (`WindowTab::trailing`), in a part of their own.
  2. A tab takes `describe(name, value)`, said on the tab's node before what the strip says of it, as `Styled::describe`
     is on a component.
  3. The middle button closes any tab a person may close (Ivan: "закриваємо будь яку"), whether its close button is
     shown or not; whether a person may close a tab is `WindowTab::closable(bool)`, apart from whether its close
     button shows (`close_button(bool)`). A tab that is not closable is closed by nothing a person does.
  4. A second overflow mode (Ivan: "треба окремим режимом табок"): the tabs that do not fit leave the strip, last
     first and never the selected one, into the menu of a button at the strip's end that shows how many left;
     choosing one there selects it. Shrinking and then scrolling stays the default.
  5. `tab_stop(false)` on the strip, by the mechanism of 0.63.2's pressables: Tab passes its tabs, its add button
     and its list button by, and a press leaves the focus where it was.
  6. A mode of the dot of unsaved changes where it stands right after the label and the close button keeps its slot
     and shows, with no swap under the pointer. The swap stays the default.
  7. A tab's own width and most width, and a tab of its icon alone (a Home tab, 28 wide).
  8. The height of a bar of `ui::WindowChrome` with tabs is its recipe's, as a bar without tabs is: the default stays
     40, and an app's recipe makes it 36.
- **Why.** Orchester's title bar is to be lurq's component, not a copy of it in the app; each of these is what a
  browser's or an editor's tabs do, and none is Orchester's alone.
- **State.** Built on `claude/window-tabs` (2026-11-20).

### Every new component is shown in the gallery

- **Question.** `ui::StatusLabel` came with plan K4's item 7 with no gallery page. Is a component done without its page?
- **Decision (Ivan, 2026-11-20: "нові компоненти які додаєш мають бути додані в галерею лурка", "і додай це в
  агент мд і десіжни").** No. Every component lurq adds gets its page in the gallery before its branch is merged.
  Written in `AGENTS.md`.
- **Why.** The gallery is where a person and an agent see what lurq has and try it; a component missing from it is
  one nobody finds.
- **State.** In force. `StatusLabel`'s page is added on `claude/k4-f-misc`.

### Pressables that Tab passes by, and a press that opens beside what is open

- **Question.** Orchester's desktop app reaches its buttons, rows, tabs, segments and breadcrumb links with the
  pointer and with their own shortcuts, never with Tab: a press of one leaves the focus where it was, and Tab goes
  from field to field of a form. A `ui::Button`, `ListItem`, `Tab`, `Segment` and a breadcrumb's link are all stops
  of Tab, and a press focuses them, so the app could not move its kit onto them (plan K4, item 1: `button` with 403
  call sites, `icon_button`, `breadcrumb`, `tabs`, `row_group`, `setting_rows`). Its links also open as a browser's
  do: the middle button, or a press with Ctrl held (Cmd on a Mac), opens the place in a new tab and does not do what
  a plain press does. Should lurq's pressables do both, and how?
- **Decision (Ivan, 2026-11-20: "давай роби тоді ці всі пункти").** Every pressable component of the item takes
  `.tab_stop(false)`: Tab passes it by and a press of it with the pointer leaves the focus where it was; it still
  takes the focus when the app gives it (`Ctx::focus`), Enter and Space still press it then, the arrows of a focus
  group it is in still move to it, and its role and name are as they were. On a component of several (`Tabs`,
  `SegmentedControl`, `Breadcrumb`) it is said once for all of them. The engine gets the two halves as two props of
  an element, `tab_stop(bool)` and `focus_on_press(bool)`. A `Button`, a `ListItem`, a `Tab` and a `BreadcrumbStep`
  take `.on_open_aside(handler)`, the name `SidebarItem` has: the middle button, or a primary press with Ctrl held
  (Cmd on a Mac), calls it in place of the press, and nothing else happens: no focus, no `on_click`, no selection,
  no submit, and the press does not reach what is around it. It is given the press, so the app tells a press with
  Shift held (a tab it switches to) from one without. `SidebarItem::on_open_aside` stays as it was, with no event.
- **Why.** What Orchester's kit does (`ui/pressable.rs`, `navigation/link.rs`: `Focus::Pointer`, `navigates`) is a
  rule of many desktop apps, and can be said once in lurq rather than worked around with `focusable(false)`, which
  also kept the focus a shortcut or a test gives. The event and not a bare call because the app's rule for where a
  page opens reads Shift.
- **State.** Built on `claude/k4-a-pointer-only` (2026-11-20).

### A tag's remove button that Tab passes by

- **Question.** Orchester's chips have a remove button that Tab does not stop at (plan K4, item 11); a `ui::Tag`'s
  is a stop of Tab. Should it be able not to be?
- **Decision (Ivan, 2026-11-20: "давай роби тоді ці всі пункти").** `Tag::tab_stop(false)`, by the mechanism of the
  entry above: its remove button is passed by Tab and a press leaves the focus where it was; focused by the app, a
  click, Enter, Space, Backspace and Delete still take the tag away.
- **Why.** The same rule as Orchester's other pressables, on the one pressable a tag has.
- **State.** Built on `claude/k4-a-pointer-only` (2026-11-20).
### Any component of `lurq::ui` says what the app gives it to tooling, on its root

- **Question.** Orchester's UI kit says the state of its elements to tooling that reads the tree (DevTools, an
  agent through MCP, its tests) with `describe`: a callout its `tone`, a meter its `share`, a tag its `tag`. A
  component of `lurq::ui` has no `describe`: what the kit moves onto `Callout`, `Badge` or `Progress` would lose what
  the MCP tree reads of it. Should every component take a `describe`, and where?
- **Decision (Ivan, 2026-11-20: "давай роби тоді ці всі пункти", plan K4 item 9 of Orchester).** Every builder of
  `lurq::ui` takes `describe(name, value)` through `Styled`, the trait every builder already implements, as it takes
  `style`: what is described is carried by the instance's `Recipe` (`Recipe::describe`) and said on the node of the
  component's root part when its renderer gives that node the part's style, so no component writes it by itself and
  a renderer of a theme's says it too. What the app says comes before what the component says of itself, and
  tooling that reads one value of a name reads the app's.
- **Why.** The kit's elements keep the state their tests and an agent read when they become `lurq::ui` components,
  without a method on each of nearly two hundred builders.
- **State.** Built on `claude/k4-b-describe-avatar-spinner`.

### An avatar takes the letters it shows from the app

- **Question.** `Avatar::new(name)` shows the initials it takes from the name (the first letter of its first word
  and of its last). Orchester shows the first letters of the first two words (`Ada Lovelace` → `AL`, and a name of
  three words differs), and a project's single letter. Giving lurq the letters as the name made what tooling calls
  the avatar "A L". Can the app give the letters, and keep the name?
- **Decision (Ivan, 2026-11-20: "давай роби тоді ці всі пункти", plan K4 item 10 of Orchester).**
  `Avatar::initials(letters)` puts the app's letters on the face in place of those taken from the name; the name
  stays what tooling calls the avatar. Empty letters show the icon of a person, as a name with no letters does.
- **Why.** How a name becomes letters is the app's (its languages, its design); who the avatar is, is the name.
- **State.** Built on `claude/k4-b-describe-avatar-spinner`.

### A spinner may turn in steps, and stand still where motion is reduced

- **Question.** A spinning icon and `Spinner` (its ring, its dots, its bars) move smoothly: the window draws every
  frame while one is shown, and they move under reduced motion too (lurq's choice: a spinner that stood still would
  say nothing). Orchester's loader turns in 24 poses a second, so the window draws 24 frames a second and none
  between, and its typing dots stand still where the system asks for reduced motion. Can lurq's do both?
- **Decision (Ivan, 2026-11-20: "давай роби тоді ці всі пункти", plan K4 item 12 of Orchester).** A `SpinMotion`
  says how they move: `SpinMotion::SMOOTH` (the default, as before), or `SpinMotion::stepped(per_second)`, a pose held
  until the next and none drawn between, the dots' and the bars' offsets put on the same steps so that every one of
  them changes at the same moment; and `.still_when_reduced(true)`, which leaves them in their pose at rest where
  motion is reduced. An `Icon` takes it with `spin_motion`, a `Spinner` with `motion`, and a theme gives the one every
  spinner without its own takes (`Theme::set_spin_motion`), the ring of a loading button too. A spinner still moves
  under reduced motion unless it is told otherwise.
- **Why.** A window with a loader shown draws as few frames as its poses need, and an app whose design holds its
  loaders still for reduced motion can say so once, for lurq's spinners and its own.
- **State.** Built on `claude/k4-b-describe-avatar-spinner`.
### An alert has several actions, at its end or under its words

- **Question.** `ui::Alert::action` took one element, and a second call took the place of the first. Orchester's
  notices (`notice`, 101 call sites, and `setting_notice` in Settings) are a toned box with an icon, a title, what
  happened, and two or three buttons: at the notice's end, or under its words where the words are long (a stacked,
  flat or raised notice, every notice of Settings). Can an alert hold several actions, and where do they stand?
- **Decision (Ivan, 2026-11-20: "давай роби тоді ці всі пункти", plan K4 item 2 of Orchester).** An alert has
  several actions, as a notification, an outcome and an empty state do: `action(..)` adds one after those there,
  `actions(..)` adds each of several, the least first and the main one last. They stand together in the part
  `action` (its name kept, so that a theme's rule on it still holds), at the alert's end as before, or, given
  `stacked(true)` (state `stacked`), under the description and the body at the start of the words, wrapping where
  one line does not hold them. A renderer is given them as `AlertView::actions`.
- **Why.** Orchester's kit builds its notices on `ui::Alert` only if the alert holds what a notice holds; a notice
  of one button is the exception there, not the rule. The two places are the two the kit draws.
- **State.** Built on `claude/k4-c-alert-card` (2026-11-20): `Alert::action` adds, `Alert::actions`,
  `Alert::stacked` and `AlertState::Stacked`, `AlertView::actions` (field and method, in place of `action`). A
  breaking change of the renderer's view and of a second `action` call, in the changelog. What the kit's Settings
  notice has after its actions (a quieter note) is not part of it.

### A card takes the layout of what is in it from its own builder

- **Question.** Orchester's `card` is a `Column` dressed as a card, and its 170 call sites chain the column's
  builder on it: `padding`, `spacing`, `align_items`, `width`, `height`, `flex`, `min_width`, `describe`, children.
  `ui::Card` builds into an element whose children are two levels down (its root, its padded content, its body),
  so none of those calls reaches them. Should a card take them, and to which of its parts do they go?
- **Decision (Ivan, 2026-11-20: "давай роби тоді ці всі пункти", plan K4 item 13 of Orchester).** The card itself
  takes them, as it took `width` already: what lays out what is in it goes to its content and its body
  (`padding` is the content's, `gap` the room between the header and the body and between the children,
  `align_items` the children's across the body), and what places the card in what holds it goes to its root
  (`width`, `height` and their least and most, `flex`, `flex_shrink`, `absolute`, and `describe` for tooling). What a
  part's style has (padding, gap, sizes) is laid as a rule of the card over the theme's recipe, so a theme's renderer
  sees it in the part; the rest is laid on the node after the part's style. `Card::new().padding(..).gap(..)
  .child(..)` is then a card as the kit's call sites write it. The other surfaces (popover, sheet, hover card) are
  not changed: no call site of the kit asks it of them, and they take it the same way when one does.
- **Why.** A card the app cannot lay out as it lays out a column is not used: the kit kept its own column because of
  it.
- **State.** Built on `claude/k4-c-alert-card` (2026-11-20): `Card::padding`, `gap`, `align_items`, `height`,
  `min_width`, `max_width`, `min_height`, `max_height`, `flex`, `flex_shrink`, `absolute` and `describe`, on a read
  card and a pressed one. A length in percent is not a `Length`, so a call site's `Dimension::Pct(100.0)` is
  `Length::Fill`.

### A choice of a segmented control or a radio group has an id, a count, states and an element ref; a tab a reason and a badge

- **Question.** Orchester's segmented controls give each segment an id of its own (its tests and the MCP tree read
  `<id>-label` and `<id>-count`), a number after the label (*All 24*), a state the design draws (a choice that
  warns), and an `ElementRef` that a popup the segment opens anchors to; its tabs have a tab that is not built yet,
  dimmed with a lock and the reason in its tooltip, and a count of what waits for the person in a badge after the
  label. A `ui::Choice` has a value, a label, an icon and `disabled`; a `ui::Tab` has a count but no badge, and a
  disabled tab says nothing of why. Can lurq's choices and tabs hold what the kit's do (plan K4, item 5)?
- **Decision (Ivan, 2026-11-20: "давай роби тоді ці всі пункти").** A `Choice` takes `id(..)` (the segment's or the
  radio's id, after which its parts are named: `<id>-label`, `<id>-count`), `count(..)` (a number after the label,
  in a part `count`), `state(name, on)` (a state of the theme's recipe on that choice alone) and
  `element_ref(ElementRef)` (on what is pressed: the segment, the radio's mark), beside `disabled` it had.
  `SegmentedControl` and `RadioGroup` draw all of them; a `Radio` takes `count` and `element_ref` too. A `Tab` takes
  `disabled_reason(&str)`: it is disabled, its reason is its description to tooling, and the tabs put in the tree
  with `mount` show it as the tab's tooltip; and `badge(..)`: a count in a pill after the label (part `badge`), for
  what waits for the person, where `count` stays the quiet number of what is there.
- **Why.** The kit's segments and tabs are found by the ids of their parts, and their counts, warnings, reasons and
  anchors are what they say and do; without them the kit keeps its own widgets.
- **State.** Built on `claude/k4-e-choices-dialog` (2026-11-20): `Choice::id`, `count`, `state` and `element_ref`,
  drawn by `SegmentedControl` and `RadioGroup` (parts `count` of each, `Radio::count` and `Radio::element_ref`), a
  choice's id and state taken by `ToggleGroup` and `ChipGroup`; `Tab::disabled_reason` (tooltip and
  `a11y_description`, `TabsView::tab_element`) and `Tab::badge` (part `badge`). The menu of the overflowing tabs shows
  a tab disabled for a reason as disabled, without the reason.

### A dialog has a mark, a note in its footer, and a confirm on Enter; a field an error icon and its control at the end

- **Question.** Orchester's confirmations (`dialog`, plan K4 item 6) have a tile with an icon before the title, a
  quiet note at the footer's start (why the action cannot be taken, what Esc does), and Enter runs the main action.
  Its forms show an error with a `circle-alert` before the words, and its settings put the label and the
  description on the left and the control at the row's end. `ui::Dialog` has a title, a description, a body and a
  footer of buttons; `ui::Field` has its error as words alone, and beside its label only the form with the label in
  a column of 110. Can they?
- **Decision (Ivan, 2026-11-20: "давай роби тоді ці всі пункти").** `Dialog::icon(name)` draws an icon in a well
  (part `mark`, its glyph `icon`) before the title, and `Dialog::media(element)` puts the app's element in its place,
  state `mark`; `Dialog::note(&str)` with `note_icon(name)` puts quiet words at the footer's start, the buttons at
  its end (parts `note`, `note_icon`, state `note`); `Dialog::on_confirm(handler)` runs on Enter while the dialog is
  open, unless the focus is on something Enter does a thing of its own with (a button, a link, a select, a text
  input of several lines) or an input method composes. The engine tells it: `KeyboardEvent::focus_takes_enter`.
  `Field::error_icon(name)` draws an icon before the description while the field is invalid (part `icon`), and
  `Field::control_end(true)` (state `control_end`) lays the label and the description in a column that takes the
  row's room (part `text`) and the control at the row's end.
- **Why.** The kit builds its confirmations and its settings rows on lurq's dialog and field only where they hold what
  the design draws. A focused button keeps Enter as a press of itself, so a dialog that opens with the focus on
  Cancel (a question whose answer destroys) is not confirmed by Enter, as the playbook's rule of the focus wants.
- **State.** Built on `claude/k4-e-choices-dialog` (2026-11-20): `Dialog::icon`, `media`, `note`, `note_icon` and
  `on_confirm` (parts `mark`, `icon`, `note`, `note_icon`, states `mark` and `note`; `DialogView::mark`, `note`,
  `confirmer`), the engine's `KeyboardEvent::focus_takes_enter`; `Field::error_icon` (part `icon`) and
  `Field::control_end` (part `text`, state `control_end`). The mark's well has one look; a tone (warning, info,
  danger) is the app's rule on the part `mark`.
### A tooltip that wraps where the app says, has a note, is in mono, and shows only while a text is cut

- **Question.** Orchester's tooltip (`ui/tooltip.rs` of its kit) wraps its words at a width of the app's (400, and
  220 with a note), says a second line under them (a note, in regular weight), is set in the mono family where it
  says a path or a command, and, on a label cut to its room with an ellipsis, shows only while the label is cut,
  saying it whole (`Truncated`). Its icon buttons have no words, and their label is their tooltip wherever they
  stand. `ui::Tooltip` wraps at the recipe's 200, says one text, has no mono form and shows whenever it is asked;
  an icon-only `ui::Button` has its label as a tooltip only inside a `Toolbar`. Can lurq's do what the kit's does
  (plan K4, item 3 of Orchester)?
- **Decision (Ivan, 2026-11-20: "давай роби тоді ці всі пункти", plan K4 item 3 of Orchester).**
  `Tooltip::max_width(length)` is the widest its box is before its text wraps, over the recipe's.
  `Tooltip::note(text)` puts a second line under the text, in the part `note` (state `note`): the text is then its
  title, in a medium weight. `Tooltip::mono(true)` (state `mono`) sets its text in the theme's mono family.
  `Tooltip::when_cut(&text_ref)` shows it only while the text whose ref it is is cut: drawn in fewer letters than it
  has, by an ellipsis or by a limit of lines; what the pointer and the focus do is as before, and a text that fits
  shows nothing. For it the engine tells an element's ref whether its text is cut: `ElementRef::text_cut()`, read
  from what the layout drew. `Button::mount(ctx)` builds a button with a tooltip: an icon-only one with a label has
  its label as its tooltip, and `Button::tooltip(Tooltip)` gives it one of the app's (a shortcut, a placement, or a
  tooltip for a button with words).
- **Why.** The kit moves its tooltip and its icon button onto lurq's only if they do what its call sites ask of
  them; the cut text is read from the layout that cut it, not from a second, unseen copy laid out to be measured, as
  the kit does now.
- **State.** Built on `claude/k4-d-tooltip-menu` (2026-11-20): `Tooltip::max_width`, `note`, `mono`, `when_cut`,
  `TooltipPart::Note`, `TooltipState::Note` and `Mono`; `ElementRef::text_cut`; `Button::mount` and
  `Button::tooltip`. A tooltip mounted on a bare text now holds it in a row that gives way, so the text is cut in it.
  What the kit's `Truncated` also does is not part of it: a tooltip worded for whether the text is cut (`hint`), and
  a label laid out as a whole control (`framed`); the app reads `text_cut` for the first and lays out its own row for
  the second.

### A menu item with a detail, a reason it cannot be chosen and an element before its label; a popover and a menu kept inside an element

- **Question.** Orchester's menu rows (`ui/menu.rs` of its kit) have a line under the label that says more (an
  agent's model, a branch's remote), a row that cannot be chosen says why, faded, with a lock at its end, and some
  have an avatar or a mark before the label in place of an icon. Some of its popovers and menus must stay inside the
  column they belong to, not only inside the window (`popover_inside`). `ui::MenuItem` has a label and an icon of the
  theme's set, a disabled item says nothing of why, and an overlay is kept only inside the window. Can lurq's do
  these (plan K4, item 4 of Orchester)?
- **Decision (Ivan, 2026-11-20: "давай роби тоді ці всі пункти", plan K4 item 4 of Orchester).**
  `MenuItem::detail(text)`: a second line under the label (part `detail`, state `detail`), the item as high as its
  two lines. `MenuItem::unavailable(reason)`: the item cannot be chosen (as `disabled`), it is in the state
  `unavailable`, ends in a lock (part `lock`) and says the reason as its detail where it has none of its own; tooling
  reads the reason as the item's description. `MenuItem::leading(element)`: an element before the label in place of
  the icon (part `leading`). The engine's overlay takes `within(element_ref)`: where its collision strategy flips
  and clamps it, it does so inside that element's box as it was last laid out, and inside the window as before;
  `Popup`, `Popover` and `Menu` take it too (`within`).
- **Why.** The kit's menus and popovers move onto `ui::Menu` and `ui::Popover` only if a row can say what the kit's
  rows say, and a panel can stay where the design keeps it.
- **State.** Built on `claude/k4-d-tooltip-menu` (2026-11-20): `MenuItem::detail`, `unavailable`, `leading`,
  `MenuItemPart::Leading`, `Detail`, `Lock`, `MenuItemState::Detail`, `Unavailable`; `Overlay::within`,
  `Popup::within`, `Popover::within`, `Menu::within`. Not part of it: the kit's detail on the label's line
  (`inline_detail`), a detail in the warning color, a reason said once in a menu's foot (`reason_below`), a reason
  without the lock (`without_lock`), the kit's hint at a row's end and its 40-high row: they are styles of the parts
  a theme gives (`detail`, `lock`, `root`), or the app's.
### A status label: an icon and toned words, with no box

- **Question.** Orchester says what a run or a step is doing with a status (`ui/status.rs`, every table row and page
  header): an icon and a word in one tone, 5 apart, with no fill and no edge, the icon turning while the run works
  (`Running`, `Working`), cut to its row's room. A `ui::Badge` is a filled pill in every variant, so the kit could not
  move its status onto lurq (plan K4, item 7). Should lurq have one, and as what?
- **Decision (Ivan, 2026-11-20: "давай роби тоді ці всі пункти").** A component of its own, `ui::StatusLabel`: an
  icon of the theme's set and a label in the tone of its variant (neutral, muted, info, success, warning,
  destructive), no box; `spin(true)` turns the icon as a spinner does, by the theme's `SpinMotion` or its own; two
  sizes; the label is one line, cut with an ellipsis where its room is short. To tooling it is a `status` called by
  its label.
- **Why.** A badge's recipe is a filled box in every variant; a label with no box is another component, not a
  variant that takes the box away again.
- **State.** Built on `claude/k4-f-misc` (2026-11-20).

### A radio card holds the app's content, its mark, why it is disabled, and that it waits

- **Question.** Orchester's option card (`ui/option_card.rs`) is a radio card that holds more under its words (a
  picker, starter steps), shows an app's mark in place of an icon (the maker of an agent's models), says why it cannot
  be chosen (a lock in place of its dot and the reason under its words), and is held while the work it chose runs
  (dimmed, its dot kept). `ui::RadioCard` has none of the four (plan K4, item 7).
- **Decision (Ivan, 2026-11-20: "давай роби тоді ці всі пункти").** A radio card and a checkbox card (they share
  their props) take `content(element)`, any element under the description, in the part `content`; `mark(element)`,
  an element of the app's in place of the icon; `disabled_reason(&str)`, which disables the card, says the reason
  under its words (part `reason`) and to tooling, and shows a lock (part `lock`) in place of its mark or box; and
  `loading(bool)` (state `loading`), a card that takes no press while what it chose is under way, dimmed, its mark or
  box kept, and busy to tooling.
- **Why.** What the kit's card holds is what a settings page's choices hold in many apps; each is a small prop of
  the card the recipe styles.
- **State.** Built on `claude/k4-f-misc` (2026-11-20).

### A code block copies another text than it shows, and says when the copy failed

- **Question.** Orchester's code box (`ui/code_box.rs`) copies a value and says Copied, or that it could not copy
  when the clipboard refused it; some of its boxes show a value and copy another (a command shown short, copied
  whole). `ui::CodeBlock` asks the window to copy, never hears whether it did, and copies what it shows (plan K4,
  item 7).
- **Decision (Ivan, 2026-11-20: "давай роби тоді ці всі пункти").** `CodeBlock::copy_text(&str)` is what its button
  puts on the clipboard in place of the code it shows (`on_copy` is told it). A mounted block hears whether the
  clipboard took it: if not, the button shows an alert glyph in the destructive color, named by
  `copy_failed_text` (the locale's `EditingWords::copy_failed`, "Couldn't copy"), state `copy_failed`, for as long as
  Copied is shown. The window gets a way to ask for a copy and be told whether it was written.
- **Why.** A press that says Copied when nothing was copied is a lie the kit does not tell; and the text a person
  needs on the clipboard is not always the text that fits the box.
- **State.** Built on `claude/k4-f-misc` (2026-11-20).

### A calendar has a footer

- **Question.** Orchester's date picker draws Today and Clear under its month (`ui/date_picker`). A `ui::Calendar`
  has nothing under its grid (plan K4, item 7).
- **Decision (Ivan, 2026-11-20: "давай роби тоді ці всі пункти").** `Calendar::footer(element)`: an element of the
  app's under the months, across the panel, in the part `footer` (a line over it and room above it, as the kit
  draws it). What is in it is the app's.
- **Why.** What goes under a calendar differs from app to app; a slot is all lurq needs to give.
- **State.** Built on `claude/k4-f-misc` (2026-11-20).

### A tag with a term before its label

- **Question.** Orchester shows pairs as one chip, a term and its value (`branch: main`). A `ui::Tag` has one label
  (plan K4, item 7).
- **Decision (Ivan, 2026-11-20: "давай роби тоді ці всі пункти").** `Tag::term(&str)`: a term before the label, in the
  part `term`, quieter than the label (regular weight, the muted foreground on a neutral tag). The term is shown as
  the app writes it, its punctuation too (`branch:`), so no word of lurq's stands between them.
- **Why.** What separates a term from its value differs by language and by app; the app writes it.
- **State.** Built on `claude/k4-f-misc` (2026-11-20).

### A breadcrumb's step in a state of the app's

- **Question.** Orchester's crumbs are drawn in ways of their own: a key in mono, the page's title in a title's
  type, a last crumb drawn as an ancestor (a folder whose file the page's title names). A `ui::BreadcrumbStep` is
  drawn as a link or as the page and nothing else (plan K4, item 7).
- **Decision (Ivan, 2026-11-20: "давай роби тоді ці всі пункти").** `BreadcrumbStep::state(name, on)` puts one step
  in a state the theme's recipe names; the parts of that step (its link or page, its icon) are resolved in it, and
  the other steps are not. A theme says what the state looks like (`.when(Selector::new().state("ancestor"), Page,
  ..)`), as for any state of a component.
- **Why.** The ways a step is drawn are the app's design; lurq gives the step a state, as it gives a whole
  component one.
- **State.** Built on `claude/k4-f-misc` (2026-11-20).

### SVG icons in the theme's icon set

- **Question.** The theme's icon set draws a glyph of a font for a name. Orchester has marks that are SVG (GitHub's,
  the makers of agents' models: `ui/github_mark.rs`, `ui/agent_mark.rs`), so they could not be icons of its set
  (plan K4, item 7).
- **Decision (Ivan, 2026-11-20: "давай роби тоді ці всі пункти").** `ThemeIcons::set_svg(name, IconSvg)` (and
  `Theme::set_icon_svg`) gives a name an SVG in place of a glyph: `IconSvg::stroked(svg)` draws its lines in the
  icon's color (lucide's icons), `IconSvg::filled(svg)` its shapes, and `IconSvg::colored(svg)` keeps its own colors
  (a brand's mark). An `Icon` of that name draws it at its size, in its color or in the foreground of what it is in,
  and turns it where it spins. The engine paints an SVG in the foreground its node inherits where its data asks
  (`SvgData::fill_current_color`, `stroke_current_color`). SVG is drawn with the feature `canvas`; without it such
  an icon takes its room and draws nothing.
- **Why.** An app's marks are drawn by name wherever lurq's components draw icons, as its glyphs are.
- **State.** Built on `claude/k4-f-misc` (2026-11-20).

### A card that clips to its corners and gives its height to its body

- **Question.** Orchester's cards (`ui/card.rs` of its kit) clip what is in them to their rounded corners (a table, a
  picture, a header's fill reach the edge), and a card of a fixed height or a share of a row (`flex(1.0)`, the usage
  figure cards 118 high) gives that height to its body, so that what is in it with `flex` fills it. A `ui::Card` lets
  what is in it paint over its corners, and its content and body are as high as what is in them, whatever the card is.
  Can lurq's card do both?
- **Decision (Ivan, 2026-11-20: "так давай роби в луркі").** What is in a card is clipped to its rounded corners by
  default: every element of lurq clips what is in it to its own box and corners unless told `overflow_visible`, a
  card's surface too, so no option is added; a test holds it. A card given a height of its own (`height`, or
  its recipe's) gives what its header leaves to its body and what its footer leaves to its content, so children with
  `flex` fill it and the footer stays at the bottom. A card as high as what is in it, or given only a least height, is
  as before: a column that grows takes all the room it may in lurq's layout, so the body grows only where the card's
  height is its own (`CardView::has_height`). A card that is a share of a column takes `height(Length::Fill)`.
- **Why.** The kit's card is a column that clips; a card that could do neither kept the kit on its own.
- **State.** Built on `claude/k5-b-surfaces` (2026-11-20).

### A data list's term at the top of a value that wraps, and its id kept by a theme's renderer

- **Question.** Orchester's detail rows (`ui/detail_row.rs`) put the term at the top of its value, where the value
  wraps onto several lines or is an element of several lines. A `ui::DataList` centers the term on the value's height.
  And a theme's renderer of a data list could not put the list's id on its root: the view kept it to itself.
- **Decision (Ivan, 2026-11-20: "так давай роби в луркі").** `DataList::align(Alignment)` says how a term and its
  value stand to each other across: `Center` as before, or `Start`, the term at the top of the value. The view gives a
  renderer the id and the key (`DataListView::id`, `key`), and a root a renderer builds with no id of its own is given
  the list's.
- **Why.** The kit's detail rows move onto `DataList` only with their term where the design draws it, and a list whose
  id a theme drops cannot be found by the tests that read it.
- **State.** Built on `claude/k5-b-surfaces` (2026-11-20).

### An alert at the top of its first line, with a note, without a title, and in the inspector's layout

- **Question.** Orchester's notices (`ui/notice.rs`, `ui/setting_notice.rs`) put the icon and the actions at the top
  of the first line where the actions stand at the end, say a quieter note after the actions (Settings), may have no
  title (Settings), and in an inspector of 340 have the icon beside the title alone, with the words, the parts and the
  actions under them across the whole width. A `ui::Alert` centers what is in it on its actions, has a title always,
  and no note and no such layout. Its kit's ids are `<id>-icon`, `-text`, `-title`, `-body`, `-actions`, `-note`.
- **Decision (Ivan, 2026-11-20: "так давай роби в луркі").** `Alert::align_top(true)` (state `align_top`): the icon,
  the words, the actions and the close control stand at the top, the actions on the first line. `Alert::note(&str)`:
  a quieter line after the actions (part `note`, state `note`). An empty title draws no title part
  (`Alert::untitled()`), and the alert is then called by its description. `Alert::compact(true)` (state `compact`): the
  icon beside the title alone, the description, the body and the actions under them across the alert, the actions
  under the words. `Alert::actions_end(true)` (state `actions_end`): actions under the words stand at the far end.
  Ids keep the part-ids rule: the kit's `-body` is lurq's `-description` (the kit's words under the title), its
  `-actions` lurq's `-action` (the part's name, kept so a theme's rule on it holds), `-icon`, `-text`, `-title` and
  `-note` are the same; the app renames the two it reads.
- **Why.** The kit's notices are built on `ui::Alert` only where it draws them as the design does.
- **State.** Built on `claude/k5-b-surfaces` (2026-11-20).

### A breadcrumb's links cut at a width, with their whole name in a tooltip while cut

- **Question.** Orchester's breadcrumb (`ui/breadcrumb.rs`) cuts an ancestor's name at 160 with an ellipsis and shows
  it whole in a tooltip while it is cut; ancestors keep their room and the page gives way. A `ui::Breadcrumb`'s links
  are as wide as their names.
- **Decision (Ivan, 2026-11-20: "так давай роби в луркі").** `Breadcrumb::link_max_width(length)`: each link is at
  most that wide and keeps its room, its name cut with an ellipsis, and a tooltip says the name whole while it is cut
  (`Tooltip::when_cut`).
- **Why.** A trail of long names (folders, projects) fits its bar only if each of them gives up room, and a name cut
  must still be readable.
- **State.** Built on `claude/k5-b-surfaces` (2026-11-20).

### A switch and a checkbox pressed as a whole, their id on the whole, and a press kept from a row around them

- **Question.** Orchester's toggles (`ui/toggle.rs`) are one control: the mark and the label pressed together, one
  ring around both, the id on the whole and its parts `<id>-mark`, `<id>-knob`, `<id>-label`; a press of one does
  not reach the row it stands in. A `ui::Switch` and a `ui::Checkbox` put the id on the track or the box alone, and a
  press of them goes on to a pressable row around them.
- **Decision (Ivan, 2026-11-20: "так давай роби в луркі").** `Switch::whole(true)` and `Checkbox::whole(true)`
  (state `whole`): the root is what is pressed, focused and ringed, with the track or the box and the label in it; the
  id is on the root and the parts are named after it. lurq keeps its part names: the kit's `-mark` is a switch's
  `-track` and a checkbox's `-box`, its `-knob` a switch's `-thumb`, and `-label` is the same. A press of a switch or
  a checkbox, whole or not, its label too, stops there: a row around it is not pressed.
- **Why.** The kit's toggle is found by its id as a whole and pressed inside rows; with the id on the box alone and a
  press that also pressed the row, it could not move onto lurq.
- **State.** Built on `claude/k5-b-surfaces` (2026-11-20).

## 2026-11-19

### A component's id is the prefix of the ids of its parts

- **Question.** A component of `lurq::ui` given `.id(x)` put `x` on its root and nothing on the nodes of its other
  parts: a test, DevTools or an agent driving the app through MCP could find the badge, and not its label, a
  callout's title, a progress's fill or the term of one item of a data list, except by walking the tree. Should
  the parts be found by id too, and by which ids?
- **Decision (Ivan, 2026-11-19: "треба додати можливість ставити ід компоненту, а діти юзають його як префікс").**
  A component given `.id(x)` keeps `x` on its root and gives the node of every other part `x-<part>`, the part's
  name as its `names!` table writes it (`x-dot`, `x-label`, `x-title`, `x-fill`). A part on several nodes of one
  build is `x-<part>`, `x-<part>-2`, `x-<part>-3`, in build order. A node that has an id keeps it, and an item the
  app gave an id `y` prefixes its own parts with `y` (`y-term`, `y-value`). A component of `lurq::ui` built inside
  another and given no id by the app takes the id of the part it stands for (`x-close`), and so prefixes its own
  parts. A component with no id gives its parts none. The ids are the same on every render of the same content.
- **Refined (Ivan, 2026-11-20: "так давай").** A repeated part that has a key of its own is named by the key, not by
  its place: a day of a calendar `x-day-2026-11-20` (its ISO date), a weekday `x-weekday-mon` (the English short name
  in lower case, an identifier and not a word of the locale), the buttons of a calendar's sides `x-nav-previous` and
  `x-nav-next`, a preset, an option, an item, a tab or a segment by its own key or value where the component has
  one. The numbering by build order (`-2`, `-3`) is only where a repeated part has no key. A component built inside
  another takes `x-<its own short name>` where that is the only one of its kind there: a date picker `due` whose
  panel holds a calendar has the calendar `due-calendar` (not `due-panel-calendar`), its parts `due-calendar-title`
  and `due-calendar-day-2026-11-20`; the part's name is used where two would otherwise be named alike. A part's name
  goes into the id exactly as its `names!` table writes it, its underscores too (`x-trigger_icon`, `x-week_number`):
  a first refinement that made them hyphens was dropped ("це тупо і не очевидно").
- **Why.** What finds a node by id (`Tree::get_element_by_id`, a test, DevTools, an agent) reaches every part of a
  component the app named, with no id written by hand for each and no walk of the tree, and the names are the ones
  a recipe already styles the parts by.
- **State.** In work on `claude/part-ids`.

### The browser's work, in this order, with text through an input method and a store in localStorage

- **Question.** The sweep of the gallery in a browser (192 pages, WebGPU and WebGL2: no console error, every page
  drawn; the notes of the session that made the browser supported) left a list of work. In what order, and does it
  take two things the decision below did not name: text that comes through an input method, and the persistent
  store?
- **Decision (Ivan, 2026-11-19).** The order the session proposed ("Так, у цьому порядку"): the canvas's size and
  scale; the size of the page and its first frame; fonts; the network; sound; files; then text through an input
  method (a hidden field, as on iOS: "Так, у фазі 2"); decoding pictures off the frame; the clipboard's pictures;
  pointer, touch and pen; the persistent store over `localStorage` ("Зробити через localStorage"); the gallery's
  own gaps. The fonts are Inter and JetBrains Mono, from their projects' releases, under the SIL Open Font
  License, kept in the repository so that the web gallery can be put on a server. `wasm-opt` (binaryen) is not
  downloaded: the size is what cargo's profile and wasm-bindgen make.
- **State.** In work on `claude/browser-support-926cf3`.

### The browser becomes a supported platform

- **Question.** The gallery builds for the browser (WebGPU, WebGL2 with `webgl`) and runs, but the browser was "a
  build that exists, not supported": no video or sound, no network for what loads an address, one thread (pictures
  decode between frames), a clipboard of text only, file dialogs and `open_url` unchecked, fonts copied from
  Windows that may not be published, gestures and the pointer unchecked there, nothing measured.
- **Decision (Ivan, 2026-11-19: "Робимо підтримку").** The browser joins Windows, macOS and iOS as supported: every
  page of the gallery works there, what a desktop has works there or has the browser's own equivalent, and what
  cannot is said in the docs as the platform's limit, not a defect. The README and Getting Started say so once it
  holds. The decision of 2026-11-17 on video (no copy of each frame) stands unless Ivan changes it.
- **State.** Built on `claude/browser-support-926cf3` (2026-11-19), to be merged into `feat/design-system`: every
  page of the gallery runs in Chromium through WebGPU and WebGL2 with no error; sound, loads over `fetch`, files,
  composed text, browser-decoded pictures, the clipboard's pictures, touch and pen, a store in `localStorage`, fonts
  the gallery may publish, a page built for its size. README and Getting Started list the browser as supported;
  `web.md` says what a page cannot do. Firefox, Safari and phones are checked by hand with
  `design/browser-checks.md`; a video waits as decided on 2026-11-17.

## 2026-11-18

### A link preview's picture: plated when transparent, whole when wide in the compact form

- **Question.** A page's picture that is dark on nothing (Wikipedia's Rust article gives the black Rust logo, a
  transparent PNG) read dark on dark in the dark theme, inside the picture's muted box; the site's icon had been
  given a white plate for the same reason (`e0839086`). And in the compact form's 72 square, GitHub's 2:1 repo card
  showed only "…ida/lurq", cut from its middle.
- **Decision (Ivan, 2026-11-18).** A preview's picture that has transparency (a logo, as Wikipedia's) stands on a
  light plate, in both themes, as the site's icon does. In the compact form's 72 square a picture much wider or taller
  than square (beyond 1.5:1, as GitHub's 2:1 repo card) is drawn whole (contain); one near square keeps the cover
  crop. The card form keeps its ratio and crop.
- **How (the session's choices).** The plate is white, through the recipe (state `transparent` of `LinkPreview`, on
  its `media` part), so a theme restyles it. Transparent is one pixel in a hundred or more not opaque
  (`ImageData::has_transparency`): a photo's rounded corners do not make it so. A transparent picture is contained in
  every form, 16 from the plate's edges in a card and 8 in a row: a logo's edges are its shape, and cover cut the top
  and the bottom off a square logo in the card's 1.91 : 1 box. A wide opaque picture in the compact square is
  contained in the picture's own muted box, not on the white plate: the bands beside a photo read as its box in both
  themes, where white ones would glare beside a dark photo in the dark theme.
- **State.** Built, on `feat/design-system`.

### On Windows a run of typing is one step of undo, as on a Mac

- **Question.** "Undo takes back what was typed as the platform's own fields do" (2026-11-17, below) took Windows'
  fields to make each word typed a step, from what is known of WinUI's `TextBox`, Notepad and Word; nobody had seen
  it. The Mac's handoff (`design/handoff/apple-to-pc-2026-11-18.md`) asked the PC to compare and change
  `UndoGrouping::PLATFORM` if Windows does otherwise.
- **What Windows does.** Asked of Windows' own engines on Windows 11 (build 26100), in hidden controls of a
  script's own, with no input sent to another program ([evidence](../docs/evidence/windows-undo-grouping/README.md)):
  Windows' RichEdit (`Msftedit.dll`: WordPad's, and what XAML's `TextBox` and `RichEditBox` are built on) and
  Office's RichEdit that Windows 11's Notepad ships and types into both take back `hello big world` in one step,
  spaces, punctuation and a pause of 1.5 s notwithstanding; moving the caret ends a step, and in Notepad's so does
  turning from typing to deleting. No field makes a word a step; Word does, and Word is not a field. The classic
  edit control has one level of undo, a toggle, and is no model.
- **Decision (the session on the PC, as the handoff asked, 2026-11-18).** Windows groups as a Mac does:
  `UndoGrouping::PLATFORM` is `Runs` on every system. `Words` stays for a test and for an app that would group as
  Word, which no platform's field does. The pause that ends a step (`App::set_typing_undo_pause`, a second unless
  the app says other) is lurq's own and stays on every system.
- **Why.** "On Windows as on Windows" (Ivan, 2026-11-18): what Windows' fields do, now seen, is a run.
- **State.** Built on `claude/apple-to-pc-5b0fa9`; to be merged into `feat/design-system`. What Notepad's window
  itself adds on top of its engine (a host may end a group, `EM_STOPGROUPTYPING`) was not seen: driving another
  program is not done here. Ivan may type `hello big world` in Notepad and press Ctrl+Z to see it.

### The frames of a card say their colors

- **Question.** A frame of gray and color is made red, green and blue by a matrix (BT.709, BT.601, BT.2020) and in a
  range (the video one, or the full). Apple's frames say both, and the `wgpu` shader is told them
  (`shaders/yuv.wgsl`, the instance's `opacity.zw`); Windows' `CardFrames` said nothing, and both renderers drew
  them as BT.709 of the video range, which the `dx12` HLSL had written in. A video of standard definition (BT.601),
  of HDR (BT.2020) or of the full range came out in the wrong colors.
- **Decision (Ivan, in the handoff from the Mac, 2026-11-18: "give `CardFrames` (or each `CardFrame`) a way to say
  them").** `images::YuvColors` (`matrix: YuvMatrix`, `full_range: bool`; `YuvColors::BT709` where nothing is
  said) is told of each frame: `CardFrame::colors(YuvColors)`, as its crop and its fence are, for a decoder may
  change them between frames. Windows' media reads them from the decoder's type (`MF_MT_YUV_MATRIX`,
  `MF_MT_VIDEO_NOMINAL_RANGE`; BT.709 of the video range where it says nothing, as before, SMPTE 240M as BT.709),
  and its video processor, where it converts to red, green and blue for Vulkan, reads by them too (BT.601 or
  BT.709; BT.2020 as BT.709, which is all that processor's color space says). Both renderers pass a card frame's
  colors in `opacity.zw`; the `dx12` HLSL has the `yuv_to_rgb` of `yuv.wgsl`, the same numbers.
- **Why.** The decoder knows; the renderer only has to be told. Each frame and not the frames, for a stream may
  change format without its surfaces being made again.
- **State.** Built on `claude/apple-to-pc-5b0fa9`, with readback tests on both renderers against the standards'
  K_R and K_B (`app/yuv_readback_tests.rs`). A picture of memory (`ImageData::streaming_nv12`, `streaming_i420`)
  says no colors yet: it is drawn as BT.709 of the video range.

### A picture's and a media's events, as the web has them

- **Question.** `ui::Picture` has `on_load` and `on_error(&str)`; `ui::VideoPlayer` and `ui::AudioPlayer` have no
  load, error, end or waiting event — the engine's `MediaState` holds them (`duration`, `size`, `playing`,
  `waiting`, `ended`, `error`) and `Media::on_change` wakes from the media's thread without saying what changed.
- **Decision (Ivan, 2026-11-18).** On `VideoPlayer`, `AudioPlayer` and `Media`: `on_load(|info|)` (opened and
  ready: its duration, the frame's size, whether it has sound), `on_error(|e: &MediaError|)` (a kind; its words from
  the locale, as the player shows them), `on_ended()`, `on_playing_change(bool)` (the video's too), and
  `on_waiting_change(bool)` (buffering began or ended); each told on the UI thread, once per occurrence.
  `ui::Picture::on_error` is told a kind (`PictureError`), not a sentence.
- **What the session that built it chose, where the decision left it open.**
  1. A media's events are told on the thread that first listened to it: the media's thread wakes the loops of that
     thread's windows, and each window's next turn (its pass, the tick of its timers) compares the state with what
     it last told and calls the handlers before anything is rendered. No queue of events: a change is told by its
     transition, so two quick changes in one turn are told as where they ended.
  2. Order in one turn: it opened, it waits or not, it plays or not, it ended, it failed. Nothing but a failure is
     told before it opened; opening is not waiting. A media that failed stays failed (no retry on `Media`): a
     player's "Try again" opens a new media, whose failure is told again.
  3. A player without a source tells none of the five (what it shows is the app's, and a handler is not told what
     the app set). With a source, `on_playing_change` (which heard a press) hears the media stop and start by itself
     too; what a press told or the app set is not told again, and a signal bound to `playing` that follows the media
     at its end is not taken for the app pausing it.
  4. `AudioQueue` plays nothing: the player that plays its current item tells each end (`on_ended`), where the app
     goes on to the next.
  5. `PictureError` lives in `core` beside `MediaError`, its words in `MediaWords` (the media's where they fit, and
     three of its own). `Picture` was not in 0.62.0: no break.
  6. Tests drive a media with no thread (`media::drive_media`, `Media::driven`, hidden from the docs).
- **State.** Built on `claude/media-events-ab3678`; to be merged into `feat/design-system`.

### A lighter light theme: light fills, crisp lines

- **Question.** The light palette's greys were made darker on 2026-11-13 (`e820b1df`) because an all-white window
  told nothing apart; now there is too much grey. What reads as grey is the large fills (Canvas behind the page,
  Muted on the window's bar, tables' headers, a code block's bar, a tab list, Secondary buttons), not the lines.
- **Decision (Ivan, 2026-11-18, all three).** (1) Light fills: Canvas `#F7F7F8`, Muted / Secondary / Highlight
  `#F1F1F4`, SecondaryHover `#E6E6EB` (final values tuned by eye in the gallery, kept near these). (2) Crisp lines:
  Border `#D4D4DA`; Input stays `#9A9AA5` (a field's edge keeps 3:1). (3) The components that fill a large area with
  Muted move to `Background`/`Card` with a line (the window's bar, tables' headers, the code block's bar, tab lists,
  the sidebar, and what an audit finds); Muted stays for small things (chips, badges, inline code, slider tracks).
  The dark theme is not touched; the legacy theme keeps 0.62's look. First on the board (Ivan): the light
  variables and the light components frame (`Ovt1D`, "Components / light") changed and looked at before the code.
- **What the session that built it chose, where the decision left it open (2026-11-18).**
  1. **The values, tuned by eye in the gallery, are the decision's**: Canvas `#F7F7F8`, Muted / Secondary / Highlight
     `#F1F1F4`, SecondaryHover `#E6E6EB`, Border `#D4D4DA`. **Input is `#8E8E99`, not `#9A9AA5`**: `#9A9AA5` has 2.79:1
     on white (2.60 on the new Canvas), short of the 3:1 the decision meant it to keep; `#8E8E99` has 3.24 on white and
     3.03 on Canvas. MutedForeground `#52525B` has 6.86:1 on Muted, 7.22 on Canvas, 6.21 on SecondaryHover; Ring
     `#71717A` 4.83 on white and 4.51 on Canvas. Border (1.48:1 on white) is the only edge of no control that takes
     input: a field, a checkbox, a radio and an outline button are edged in Input; a read-only field keeps its Border
     edge on Muted, as before (1.86:1 then), its text being what shows it.
  2. **A role of its own, `Bar`, in place of `Background`.** The dark theme is not to be touched, and a bar moved to
     `Background` would turn from `#27272A` to `#09090B` in it. `PaletteColor::Bar` is the fill of a bar along an edge of
     a window or a panel: `#FFFFFF` in light, `#27272A` (Muted's) in dark, `#f1f5f9` (Muted's) in the legacy palette, so
     neither of those changes. The board has the variable `bar` with the same values.
  3. **What moved to `Bar`**: the window chrome's bar, the window's tab strip, document tabs' bar, the command bar's
     tabs, the dock layout's bar of tabs and its strip, the panel header and the floating panel's title bar, the
     sidebar, the status bar, the table's (and data grid's) header, the code block's bar, the contained list's header,
     the transfer's list headers, the rich text editor's toolbar, the property grid's header, Markdown's table header
     and details summary, and the gallery's props table header. **What keeps `Muted`**, being small or being told
     apart by its fill alone: the tabs' default rail and the segmented control's track (controls of 36, as shadcn's), a
     table's group row, summary row and row detail, the property grid's categories, Markdown's striped rows, chips,
     badges, tags, inline code, kbd, slider, progress, meter and gauge tracks, skeletons, a picture's and a teaching
     tip's placeholder, avatars, an empty state's mark, a read-only or disabled field, the banner and the callout (a
     notice is its fill), the drop zone (its dashed edge on a light fill), a card's `Filled` variant and the breadcrumb's
     path control.
  4. **A selected tab on a white bar is edged.** The window's selected tab was told apart by its white on the grey bar;
     it is now edged at its top and sides by a line of Border and stands over the bar's line, open to the content. The
     line under a bar with tabs is a part of its own (`WindowChromePart::Line`), drawn under the tabs, since a border of
     the bar is drawn over its children. A rich text tool that is on is the background's fill edged by a line of
     Border. In dark both lines are the bar's own color.
  5. **The engine's `components::WindowChrome`** keeps its default `Muted` bar: it is 0.62's, and the legacy look keeps
     it.
- **State.** Built on `claude/light-theme-9c28cb`, the board and the code together (the session was started before
  "the board first" was written here): the board's light variables and components are changed, for Ivan to look at
  before the code is merged into `feat/design-system`.

### A frame callback for an app: `ctx.on_frame`

- **Question.** lurq's own animations (transitions, keyframes, presence, part animations) get their frames from the
  runtime, which asks the shell for the next frame when something will change. An app's own code has no way to be
  called once per displayed frame in step with the display: an `Interval` timer is not on the vsync (it jitters or
  draws too much), and `GpuViewport`'s `wants_redraw` serves GPU drawing only. Springs, physics, a drag's inertia, a
  game or a simulation on a canvas, smooth following of a value need it.
- **Decision (Ivan).** A `requestAnimationFrame` of lurq's: `ctx.on_frame(|frame| ..)`, told the frame's time and the
  time since the one before, called once per presented frame in step with the display, returning whether it wants
  another; while any wants frames the runtime asks for them; paused while the window is minimized or occluded, as
  animations are; on the tree's clock in tests (`set_animation_clock`), never the wall clock.
- **What the session that built it chose, where the decision left it open.**
  1. The callback returns whether it wants another frame, and `ctx.on_frame` returns a handle too
     (`FrameCallback`: `cancel()`, `start()`, `is_active()`): a spring at rest returns `false`, and the handler that
     moves its end starts it again. Called in `create` it is the component's until it unmounts; called in a render it
     is the callback of that place, as a `ctx.future` is.
  2. It runs before the frame is rendered and laid out, as `requestAnimationFrame` does: what it sets is in the frame
     it ran for. What was dirty before it is rendered first, so a component the frame no longer has runs none.
  3. Outside a component it is `WindowHandle::on_frame`. `App` has none: frames are a window's, each with its
     display's rate.
  4. The first frame after a hidden window shows again has a delta of zero, as a first frame, not the hidden time
     and not a clamp of it; a frame late while the window is shown has its real delta, which the app clamps where
     its integration needs it.
  5. Reduced motion does not stop it: what it moves is the app's.
- **Keyframes stay the engine's (Ivan asked, 2026-11-18, whether they should be put on this system for
  consistency).** They are on one system already, from the other side: a running callback is a timeline to the
  runtime (`Tree::has_active_timeline`, `next_timeline_change`), so the shell's pacing, the pause of a hidden window
  and the rule that a frame is laid out and not drawn from the kept list are one path for both. Keyframes are not
  moved onto `on_frame`: the engine steps them in the layout and knows when they next change, so a `Steps` spinner
  draws its steps and a delay draws nothing, where a callback asks for every refresh.
- **State.** Built on `claude/on-frame-c75375` (`crates/lurq/src/app/ctx/frames.rs`), with tests on the tree's clock
  and a section of the gallery's Animation page; to be merged into `feat/design-system`.

## 2026-11-17

### A file upload does not take the same file twice

- **Question.** A `ui::FileUpload` took a file it already held as another: chosen twice, or dropped twice, it stood
  twice in the list and would be sent twice. Seen on the iPhone, where each choice is a copy of its own.
- **Decision (Ivan, 2026-11-18, at the phone: "два однакових файла можна загрузить").** A file of the same name
  and size as one the list holds, or as one before it among those given at once, is not taken: it is refused with
  `RejectReason::Duplicate`, as one too large is with its reason, and the app hears it through `on_reject`.
- **Why.** A person who gives the same file again means the one they gave; the app should not send it twice.
- **State.** In work on `feat/design-system`.

### A frame of three planes (I420) is drawn as it is

- **Question.** A decoder of software (dav1d, libhevc, as Parties has) gives its frames in memory as three planes,
  gray then the two of color apart (I420). lurq drew two planes, gray and the two of color side by side (NV12), and
  red, green and blue: an app put the colors side by side on the processor itself before each frame.
- **Decision (Ivan, 2026-11-18: "так давай l420 зробимо?").** An image of memory may be I420
  (`ImageData::streaming_i420`, `set_streaming_i420`, `take_streaming_i420_buffer`): the `wgpu` renderer uploads the
  three planes as they are and makes the colors of them in the shader, with no work on the processor, on every
  system. The `dx12` renderer draws none yet and says so once in the log; it is to be done on Windows.
- **Why.** A frame decoded in memory is uploaded once anyway; putting its planes together first is a pass more
  over every frame for nothing.
- **State.** Built on `feat/design-system` for `wgpu`: a test sends a picture to the card on Metal and reads its
  three planes back as they were; the gallery's Video Player page draws the same bars as a pixel buffer and as I420,
  pixel for pixel. Built for `dx12` on Windows on `claude/apple-to-pc-5b0fa9` (2026-11-18): three `R8` textures
  uploaded as they are, three SRVs under a root signature of three, and `image_nv12.hlsl` compiled with
  `THREE_PLANES`, which reads the two of color from two textures; a picture of three planes drawn whole is read
  back from both renderers on Windows and matches BT.709 of the video range (`app/yuv_readback_tests.rs`).

### On Apple's systems an app's own frames are drawn where it wrote them: red, green and blue too, and once its card is done

- **Question.** To write an app like Parties (`github.com/emcifuntik/parties`: voice, screen sharing, its own
  decoders) in Rust on lurq, its frames have to reach the screen without a copy on Apple's systems as they do on
  Windows (`CardFrames`, with its fence). `CvPixelBufferFrames` drew a decoder's buffers of gray and color alone, and
  showed a buffer at once, whatever the app's card was still writing in it.
- **Decision (Ivan, 2026-11-18: "а зірокопі можливість є малювати в текстуру як на віндовсі? щоб це було
  переписано на раст", then "будемо працювати над цим").** `CvPixelBufferFrames` draws a buffer of red, green and
  blue (`BGRA`, as ScreenCaptureKit and an app's own Metal give) where it is, as a picture of sRGB. And an app that
  writes a frame with its own Metal commands shows it with the `MTLSharedEvent` it signals
  (`CvPixelBufferFrames::show_after(buffer, &event, value)`): the frame is drawn from the first frame of the window
  after the event reached the value, the one before it until then; nothing waits. Frames of three planes (I420) and a
  picture elsewhere than the buffer's corner are left for later.
- **Why.** A screen shared is red, green and blue; an app's decoder or renderer works on its own queue, and a
  frame drawn before its card finished shows half of it. Waiting on the card in lurq's queue is not open to it
  (wgpu gives no Metal queue), and asking the event costs nothing.
- **State.** Built on `feat/design-system`, with its tests on Metal; no app of the kind is written on it yet.

### Undo takes back what was typed as the platform's own fields do

- **Question.** Undo in a text input took back one character at a time, on every system: each key typed was a step
  of its own. Seen on a Mac through MCP on 2026-11-18.
- **Decision (Ivan, 2026-11-18: "давай групування як на маці", then "нам треба шоб на маку як на маку працювало, а
  на віндовс як на віндовс").** What is typed is one step, as the platform's own text fields group it:
  - **macOS and iOS** (`NSTextView`, `UITextView`): a run of typing is one step until the caret is moved or the
    selection changed, or the run turns from typing to deleting or back. Backspace held down is one step, as is
    Delete.
  - **Windows** (WinUI's `TextBox`, Notepad, Word): a word typed, with the spaces after it, is a step; the next word
    begins the next one. Moving the caret and turning from typing to deleting end a step as on a Mac.
  - Elsewhere (Linux, a browser) as on a Mac.
  A paste, a cut, a deletion of a selection and what the app puts in are each a step of their own.
- **A pause ends a step (Ivan, the same day, at the Mac: "я пишу частину, потім ще через 2 сек і воно все
  зтирається", then "да - давай, і настройкою в App").** On every system, typing that comes more than a second after
  the typing before is a step of its own, as in a browser. The app sets how long
  (`App::set_typing_undo_pause(Some(duration))`), or none (`None`), when only the caret and the kind of edit end a
  step.
- **Why.** A person undoes what they typed as they would in any other app of the system.
- **State.** Built on `feat/design-system`. Windows' grouping by word was written from what is known of its
  fields; tried on a PC on 2026-11-18, Windows' fields group a run as a Mac's do, and Windows' part of this decision
  is replaced by "On Windows a run of typing is one step of undo, as on a Mac" (2026-11-18). The pause and the
  rest stand.

### On macOS every app has an Edit menu, which it can turn off or put in its own place

- **Question.** On a Mac the menu bar of an app of lurq's was winit's, or the app's own (`App::set_menu_bar`), and
  neither had an Edit menu: no Undo, Cut, Copy, Paste or Select All to be seen or clicked, no Emoji & Symbols, and
  its keys reached the window as keys alone. The gallery declares no menu.
- **Decision (Ivan, 2026-11-18, at the Mac: "давай додамо", then "і можна вимкнути або заоверрайдити").** lurq puts
  an Edit menu in every app's bar on a Mac: Undo, Redo, Cut, Copy, Paste, Select All with their keys, and the
  system's Emoji & Symbols, in the words of the app's locale. Each item runs what its key runs on the focused
  element (`WindowHandle::edit`, `EditCommand`). An app with no bar of its own gets the system's menu of the app
  and the Edit menu after it. An app turns it off (`App::set_edit_menu(false)`), or puts its own: a menu of its
  bar that has an item of editing (`MenuAction::edit(EditCommand::..)`, or the whole of `Menu::edit()` with items
  of its own added) is the Edit menu, where the app put it, and lurq adds none.
- **Why.** Every app on a Mac has one: it is where a person looks for Undo and Paste, and where the system puts
  emoji and dictation. As the menu takes Cmd+Z before the window, an app that wants the key for itself turns the
  menu off.
- **State.** Built on `feat/design-system`; Ivan tried it on a Mac.

### On macOS the system's lights are the window's controls, and the bar stays in full screen

- **Question.** On a Mac the gallery's bar drew three lights of its own: no menu of tilings under the pointer on the
  green one, no full screen at its press. In full screen the bar went away with its tabs, and after leaving full
  screen by the system's own keys the bar stayed hidden, since the shell never heard that the window came back.
- **Decision (Ivan, 2026-11-18, at the Mac: "на маку немає доку як на віндовсі … і фоулскрін не робить фулскрін",
  then "а чому вкладок в повноекранному нема").** Where an app's bar marks its controls (`.window_control(..)`), the
  window on macOS has a title bar that is not seen, its content under it, and the system's own lights are moved to
  the middles of the app's controls, which keep their room and are not drawn (`WindowInfo::native_controls`). In full
  screen the system shows its lights with its own bar at the top of the screen, and the app's bar stays, its tabs
  with it, as Safari and the Finder keep theirs; what is laid over the whole window (a video that fills the screen, a
  sheet) has all of it there. Whether the window is in full screen is read again every turn. Windows is as before.
- **In full screen the bar has no lights (Ivan, the same day, at the Mac: "дивно що маковськи три кнопки лишаються
  на фулл скріні, там же згори в фулскріні появляється смуг сама").** The system's bar that comes down at the top
  of the screen has the lights; the app's bar does not draw its own under it, and its tabs start where the lights
  were.
- **State.** Built on `feat/design-system`; looked at on a Mac out of full screen, in full screen to be looked at.

### A video plays on macOS and iOS, with the system's player

- **Question.** `lurq::media` played a sound on Apple's systems (`AVAudioPlayer`) and said of a video that this build shows none there. The checks of Apple's systems (`apple-checks.md`) had "a video does not play" as what to expect.
- **Decision (Ivan, 2026-11-17, at the Mac: "так давай додамо").** A video plays there. `Media::open` gives it to the system's `AVPlayer`, which decodes it, plays its sound, keeps the two together and reads an address by itself; the frames are taken from it (`AVPlayerItemVideoOutput`) as two planes of gray and color and copied into the image a `Video` draws, through memory once, as everywhere but Direct3D. Bytes are written to a file of the system's temporary folder for as long as the media lives, since the player opens files and addresses. `Media::sound` stays on `AVAudioPlayer`.
- **Why the system's player and not its reader of samples** (`AVAssetReader`, which is what Media Foundation's reader is on Windows): the reader opens no address, cannot be sent to a time without being made again, and leaves the sound, its output and its clock to be written; the player has all of these. What it costs: the player says what changed on the main queue, so the media's thread asks it where it is instead of being told.
- **Frames stay on the card (Ivan, the same day, at the phone: "нам треба зіро копі як на віндовсі").** Where the `wgpu` renderer draws on Metal, the buffer the decoder gives (`CVPixelBuffer`, of a kind Metal makes textures of) is shown as it is, through `images::CvPixelBufferFrames`: the renderer makes its two textures of the buffer shown now and draws them, and nothing is copied. The renderer says it draws such frames (`images::cv_pixel_buffer_frames_drawn`); where nothing does, a frame is copied through memory once, as before. The same type is an app's own decoder's way to the screen, as `CardFrames` is on Windows (`MacosCvPixelBuffer::nv12`, `write_nv12` for one that decodes in memory); the gallery's "Frames of a decoder of your own" shows it there.
- **State.** In work on `feat/design-system`: built, its checks pass on a Mac, looked at in the gallery on a Mac; on a phone to be looked at.

### `GpuViewport` has no limits that are defects

- **Question.** The guide to `GpuViewport` (`docs/src/content/docs/gpu-viewport.md`) listed eight limits an app had to
  work around: lurq did not re-export wgpu; the frame had no scale factor and only the unclipped rectangle; a
  viewport with no size was one pixel square; nothing checked a texture's format; a validation error of the app's own
  wgpu calls ended the program; the `dx12` renderer failed a frame with a viewport; each window had a device of its
  own, so a slot could not be shown in two, and DevTools' window ran the app's extensions; and only an extension heard
  of a lost device. Ivan: known defects are fixed, not documented.
- **Decision (the session given the task, as the task left each shape to it).**
  1. `lurq::wgpu` is wgpu itself, re-exported with the `wgpu` feature: an app writes `use lurq::wgpu;` and pins
     nothing.
  2. `WgpuFrameInfo::scale_factor` is the window's, and `WgpuFrameInfo::visible_viewport(id)` is the part of the
     viewport that is shown (cut by its parents' clips and the window's edges, `None` when none of it is), beside
     `viewport(id)`, the whole box. Both in physical pixels; the engine is told the scale with the frame
     (`RenderEngine::set_scale_factor`, called by the tree before each frame).
  3. A `GpuViewport` with no size is 300 by 150 logical pixels, as lurq's `Canvas` is and as a browser's `<canvas>`
     is: a surface the app draws on has one default size in lurq, and it is seen. Given one side, the other stays
     the canvas's, as a `Canvas`'s does: there is no picture whose shape it keeps, and a viewport that took a
     picture's would not grow with flex. Filling the container was not taken: a fill is nothing in a column as
     high as its content, and the viewport would vanish as it did at one pixel. A size required in `new` was not
     taken: most viewports are sized by flex and percentages, not numbers.
  4. `set_texture_view` returns `Result<u64, WgpuTextureError>` and logs what it refuses: a texture without
     `TEXTURE_BINDING`, not 2D, multisampled, or of a format lurq's image shader cannot read as filtered color
     (integer, depth and stencil, 32-bit float). Everything else is shown right: an sRGB format is decoded by the
     card, and a linear one (`Rgba8Unorm`, `Rgba16Float`) holds linear color, which is what a shader writes into it;
     both are encoded once for the window. A slot that refuses a view keeps the one it had.
  5. A wgpu error of the app's own calls ends nothing: what an extension's `initialize`, `prepare`, `device_lost` and
     `shutdown` cause is caught in error scopes lurq pushes around them, and what the app causes elsewhere (a thread
     of its own) reaches the device's handler outside lurq's own work. Each is logged and given to the extensions of
     the device's engines, `WgpuFrameExtension::error(&WgpuAppError)`. An error of lurq's own work ends the program as
     before. In a browser only the extension's calls can be told apart, the browser telling the rest later.
  6. The `dx12` renderer leaves a viewport's box empty, what is under it showing through, and says once in the log
     that it draws no `GpuViewport`. Sampling a wgpu texture there would need the texture shared between two APIs'
     devices; an app that draws its own GPU code takes the `wgpu` renderer.
  7. The `wgpu` engines of an app's windows share one device by default: an engine made without `with_device` takes
     the device of another engine on its thread with the same backends, features and limits, while one draws, and
     makes one otherwise. `WgpuRenderEngine::with_own_device()` keeps one apart. So one slot can be shown in two
     windows: both draw the slot's one view, each stretched to its box. lurq's DevTools window runs none of the app's
     extensions (`RenderEngine::draws_tooling`).
  8. A lost device is an app event: `AppEvent::GraphicsDeviceLost`, told to each window's `on_app_event` handler
     once its engine was replaced, after the extensions were told and before the window is drawn with the new device.
- **State.** Built on `claude/gpu-viewport-8dee02` (2026-11-17), to be merged.

### lurq's own Direct3D 12 renderer draws the frames of a card

- **Question.** `images::CardFrames` (a video's frames kept on the graphics card) were drawn by the `wgpu` renderer alone; under `Dx12RenderEngine` a video went through memory and an app's decoder was not drawn.
- **Decision (Ivan: "вливай гілку і давай за вулкан візьмемось", then "працюй далі" when this renderer was named as next after Vulkan).** The order of Windows' backends is Vulkan, then lurq's own `dx12` renderer, and OpenGL only if someone uses it. The `dx12` renderer draws `CardFrames` as `wgpu` does: on the card where its device opens them, through memory where the decoder is on another card.
- **State.** Built on `claude/ds-vulkan`, not merged; see `design/handoff/media-playback.md`.

### The `dx12` renderer's older shared NV12 textures go

- **Question.** `Dx12RenderEngine` had a way of its own to draw a video's frame from the card, older than `images::CardFrames`: `Dx12VideoSurfaceAllocator`, `Dx12Nv12Surface`, `Dx12Nv12Image`, `Dx12Nv12ImageSlot` and `NativeImageData::from_dx12_nv12`. With `CardFrames` drawn by that renderer there are two ways to do one thing.
- **Decision (Ivan, 2026-11-17: "треба прибрати і додати це в брейкінг ченжі").** The older way is removed, and the removal is listed under Breaking in the changelog. An app gives its frames as `CardFrames`.
- **State.** Built on `claude/ds-vulkan`, not merged.

### One NV12 texture under Vulkan on a card of NVIDIA's goes through memory, and that is written down

- **Question.** Under Vulkan on the RTX 5080 one NV12 texture of a decoder is not drawn where it is: given to Vulkan, its color is read from the wrong place and the device is lost (what was tried is in `design/handoff/media-playback.md`). A way round is a copy on the card: each frame drawn into a texture of red, green and blue that Vulkan does take.
- **Decision (Ivan, 2026-11-17: "давай просто тоді позначимо про цю ваду в доках і не будемо нічого переводити").** Nothing is converted. The fault is written in the docs: the handoff, the changelog, and what `images::card_frames_nv12()` and `CardSurface::Nv12` say. Such frames go through memory there, as before; a decoder gives another kind of surface, or the app draws through Direct3D 12.
- **State.** Done on `claude/ds-vulkan`: the docs written, the way round thrown away.

### A video in a browser is not built on a copy

- **Question.** In a browser build lurq decodes no video. What wgpu 29 has there is `Queue::copy_external_image_to_texture` from a `<video>` element or a `VideoFrame`: one copy on the card for each frame. WebGPU's way with no copy, an external texture (`importExternalTexture`), is `unimplemented!` in wgpu's backend for the web.
- **Decision (Ivan, 2026-11-17: "нє це повна параша").** Not built. A video in a browser waits for external textures in wgpu's web backend.
- **State.** Decided; nothing written.

### OpenGL is not worked on

- **Decision (Ivan, 2026-11-17: nobody uses it).** Frames on the card and a lost device are not done for wgpu's OpenGL backend on Windows. A video there goes through memory, as before.
- **State.** Decided.

### Back and forward in one place

- **Question.** Going back and forward is spread like undo was: `router.back()`/`forward()`, `on_history_swipe`
  (a trackpad's swipe, a finger from the edge), the stack's back button calling the navigator; the mouse's side
  buttons arrive as `MouseButton::Other(4/5)` and lead nowhere; Alt+←/→ (Cmd+[ / ] on a Mac), Android's back and a
  browser's back are not handled.
- **Decision (Ivan).** One command, as `EditCommand` is: `NavigationCommand::Back` / `Forward`, given by every
  source — the mouse's side buttons, Alt+← / Alt+→ (Cmd+[ / Cmd+] on Apple), a trackpad's history swipe, a finger
  from the edge, Android's back, a browser's back and forward. Element events **`on_history_back` /
  `on_history_forward`** (named after `on_history_swipe`, for consistency), dispatched from the focused element
  outward, a handler that does nothing passing it on (a dialog may close on back instead of leaving the page). With
  none taking it, the mounted router goes back or forward. `Ctx` runs the same from a menu or a button; MCP and the
  emulator too. `on_history_swipe` and `StackOutlet` move onto it.
- **State.** Built on `claude/history-nav-9fccc7` (2026-11-17), to be merged: `NavigationCommand` and
  `NavigationSource`, `KeyboardEvent::navigation_command` (Alt+←/→, Cmd+[/] on Apple by the bracket or its place,
  `BrowserBack`/`BrowserForward` for a keyboard's keys and Android's back), `MouseButton::Back`/`Forward` on their
  release, `on_history_back`/`on_history_forward` with `HistoryEvent::pass_on`, the router as the default (on the
  way, then elsewhere in the window, innermost first), `on_history_swipe`'s default, a browser's `popstate` to the
  entry beside through the command (put back where something else took it), `Ctx::history_back`/`history_forward`/
  `history_runner`, `WindowHandle::history_back`/`history_forward`, MCP's `history_back`/`history_forward` and
  buttons `back`/`forward`, the emulator's side buttons as the phone's back, and `StackOutlet`'s way back and edge
  from its top screen. Decided in the session where the decision left it open: a key and a request start at the
  focus, with nothing focused at the last element that hears the command; a pointer's source starts under the
  pointer, then the focus; Alt+arrows go back in a text input too (its word moves are Ctrl's; Apple's keys are
  Cmd's); in a browser the side buttons are the browser's. Not built: Android's back with nothing taking it does not
  leave the app (winit takes the key), and `ui`'s overlays do not close on going back by themselves (an app's
  handler does it).

### The gallery shows how to style

- **Question.** lurq styles at four levels — the theme's tokens, a component's recipe in the theme (parts by
  variant, size, state, density, breakpoint), one instance (`.style(part, ..)`, `.rules`, `.state`, `.force`), a
  renderer — and the gallery shows none of it: the props tables leave styling out, the playground has no view of a
  component's parts, Getting Started has no page on it.
- **Decision (Ivan).** A page of its own, **Styling**, in Getting Started: the four levels with live examples (a
  palette role changes everything, a recipe patched changes every button, `.style` one button, a renderer of one's
  own). And in every playground **a section of its own for styling**: the component's parts and states, a part
  picked and restyled live (color, radius, padding, shadow…), the code beside it for one instance
  (`.style(Part, ..)`) and for all of them (`theme.patch_recipe::<X>(..)`). Built once in
  `crates/gallery/src/playground.rs` from the parts and states each component already declares.
- **State.** Built (`claude/gallery-styling-578adc`, 2026-11-17): the Styling page (`/styling`), the playground's
  Styling tab beside its props on every component's page, and in `lurq::ui` `Themed::parts`/`states` (`Declared`)
  and the `Styled` trait that every builder implements.

### The gallery's Engine group replaces the demo

- **Question.** The gallery was to replace `crates/demo`, but it had no page for the engine's primitives (layout,
  scroll, paint, text, motion, the reactive model), which only the demo showed, as hand-made pages in a theme of
  their own.
- **Decision (Ivan).** The gallery gets a group of pages for the engine, built as its component pages are (a
  playground first, then sections with their code), with every demo page's content and the primitives the demo
  never showed (`Canvas`, `Svg`, `VirtualizedList`, `GpuViewport`, `ZoomScroll`, drag and drop, rich text, the
  router and outlets, the engine's own controls and overlays). Then `crates/demo` is removed; `crates/mobile_demo`
  stays. The group is named **Engine** (the session that built it chose, as the task left the name to it): its pages are not all primitives (signals, context, persistent storage and
  events are the app's model, not boxes), the demo called itself the engine's, and a group's name in the side bar is
  one short word, as Actions, Data and Desktop are. Its pages live under `/engine/…`, so a primitive and the design
  system's component of the same name (`/slider`, `/engine/controls`) never share a route. What the demo's binary did
  besides its pages moved: `--renderer dx12` and `--profile-log` to the gallery, the lifecycle window and the
  continuous video probe to `lurq`'s examples.
- **State.** Built (`claude/gallery-engine`, merged 2026-11-17); `crates/demo` is gone.

### Code highlighting is pluggable, its token names open, its colors the theme's

- **Question.** `ui::CodeBlock` and Markdown color code with lurq's own scanner, which knows Rust alone, into seven
  fixed kinds painted in the palette's roles; an app can neither bring its own tokenizer nor color code apart from
  the rest of its interface.
- **Decision (Ivan).**
  1. Token kinds are **open names with a dotted hierarchy** (`keyword`, `keyword.control`, `string.escape`,
     `function.macro`, …), as TextMate and tree-sitter name them; a color is looked up dropping the tail
     (`keyword.control.rust` → `keyword.control` → `keyword` → plain). `CodeTokenKind` as a closed enum goes.
  2. **A code palette in the theme**: a name → color map of its own, for the light and the dark scheme, defaulting to
     the roles used now (so a theme left alone looks as today); `set_code_color`, a whole scheme, and a block's own
     `.token_style(name, ..)` (color, weight, italic) override it.
  3. **A tokenizer is pluggable, one per language**: a `Tokenizer` trait (or any `Fn(&str) -> Vec<CodeToken>`) is
     registered for a language and its aliases (`App::register_tokenizer("sql", ..)`); registering one for a
     language that has one replaces it (lurq's own included). A language with none registered is plain text. A block
     may still take its own (`.tokenizer(..)`) over the registry. It is named a tokenizer, not a highlighter (Ivan):
     it splits code into named tokens and colors nothing. A tokenizer may keep state between renders and may
     be incremental (Ivan, the same day): by line, with an opaque state at each line's start so an edit re-tokenizes
     only from the changed line until the state agrees again; a handle to tell lurq its tokens are stale; and edit
     hints (tree-sitter's shape) for incremental parsers. All optional: a function stays one line. lurq's own becomes a
     table-driven scanner with a public language table (Rust, TOML, JSON, JS/TS, shell, Python, CSS, HTML/XML, YAML,
     SQL, Markdown), no dependency, wasm-safe. **No `syntect` or tree-sitter adapter in lurq**: the gallery crate
     shows one as an example of plugging a tokenizer in.
- **With it.** A cache of tokens by code, language and tokenizer; a long block draws the lines in view; `InlineCode`
  takes a language; the editable text's tokens use the same tokenizer and colors.
- **State.** Built on `claude/code-highlight-ef7166` (2026-11-17), to be merged: `lurq::code` (`CodeToken` with a
  dotted name, `Tokenizer`, `CodeTokenizer`, the registry and its cache, `CodeLanguage` and the scanner, thirteen
  languages), `CodeScheme` and `CodeStyle` in the theme, `CodeBlock::tokenizer`, `token_style` and `code_scheme`, a
  long block windowed past 400 lines (in its own room, or in the window where it has no greatest height),
  `InlineCode::language`, `TextInput::tokens_with` and `code_language`, and the gallery's `syntect` adapter
  (`crates/gallery/src/syntect_code.rs`). A tokenizer with state, the same day: `Tokenizer::tokens_from` with a
  `LineState` (any `Clone + PartialEq` value, kept by lurq at each line's start of a code field's text and of a
  mounted block's code, an edit re-tokenized from its line until the states agree; lurq's scanner and the gallery's
  syntect go by line), `TokenizerHandle::invalidate` (from `register_tokenizer` or `CodeTokenizer::handle`), and
  `tokens_in`, `edited` (a `CodeEdit` in tree-sitter's shape) and `dropped` for a code field's `BufferId`.

### Link Preview works from the link alone; every field overrides

- **Question.** Where does a link preview's site, title, description and picture come from?
- **Decision (Ivan).** `ui::LinkPreview::new(url)` fetches what the page says about itself and shows it;
  `.title`, `.description`, `.site`, `.image`, `.icon`, `.video` each override the fetched field; when every field it
  shows is given, nothing is fetched. The fetcher is lurq's own, behind `http` (the start of the page; `<title>`,
  OpenGraph, Twitter Card, the icon; a small scanner of the `<head>`, no HTML-parser crate; a cache by URL that an app
  can replace). Without `http` it shows what it was given and the address.
- **With it.** Read-only styled text holds inline elements in its line (the inline form "in a sentence"), built on
  the inline objects of the text input; `open_url` in the engine, by each platform's own call, which the preview uses
  unless `on_open` is given.
- **State.** Built (`claude/link-preview`, merged 2026-11-17), with `Ctx::focus_handle`, `.copy_text`, inline objects without `markdown` and the `/favicon.ico` fallback.

### Cargo features

- **Question.** 28 features: five pull no dependency, pictures spread over six, two localization systems, the `ui`
  charts behind `canvas`, `default = []`.
- **Decision (Ivan).** `form`, `router`, `query` stay features and go into `default`. `i18n` goes: `I18n` (an app's
  keyed translations) is always built, beside `core::Locale` (lurq's own words). `default` is the desktop set:
  `winit`, `wgpu`, `clipboard`, `file_dialog`, `image`, `canvas`, `form`, `router`, `query`. Two features for
  pictures and drawing: `image` (codecs) and `canvas` (drawing, with `svg` folded in); `raster` and `render`
  internal; `screenshot` uses `image`; one `png`. `resources` goes. `devtools` and `perf_profile` stay, their
  call-site cfgs behind macros. The browser keeps an explicit list. Tests: seven runs (A–G) in place of five feature
  combinations. SVG is always rasterized at the size it is drawn: the tessellation an `svg`-only build had is removed
  (Ivan, the same day), as no build has it once `canvas` brings `raster`.
- **State.** Built (the session "Clean up lurq's Cargo features", merged 2026-11-17 with the 0.62.0 release from
  `master`): 25 features, the desktop `default`, the runs A–G in `target/suites2.sh`.

### Editing commands in one place

- **Question.** Ctrl+Z on the signature pad did nothing after a stroke, Ctrl+Shift+Z did nothing, and nothing worked
  in a Ukrainian layout; every component matched keys of its own.
- **Decision (Ivan: "undo & redo in one place", then "undo, redo, copy, paste").** `app::events::EditCommand`
  (`Undo`, `Redo`, `Cut`, `Copy`, `Paste`, `SelectAll`) and `KeyboardEvent::edit_command()` are the only code that
  knows those keys: Ctrl (Cmd on Apple), by the Latin letter or by the key's place in any layout. A focused text
  input does it first, then `on_undo` / `on_redo` / `on_select_all` / `on_copy` / `on_paste` from the focused element
  outward, a handler with nothing to do passing it on. `Ctx::edit`, `Ctx::edit_runner`, `WindowHandle::edit` run the
  same from a menu or a toolbar. A press that begins a drag focuses what the element `focuses`.
- **State.** Built, on `feat/design-system` (`77ffe27c`).

### The old `lurq::components` meet the design system

- **Question.** Plan decision D7 (form controls on the new components, `FormTheme` deprecated) was never done, and
  the old styled components live on beside their `ui` twins.
- **Decision (Ivan: "давай роби").** The form controls are rebuilt on `ui` and `FormTheme` deprecated. Every old
  type is an engine primitive (stays, its doc names the `ui` component an app wants), a styled duplicate (deprecated
  in favour of `ui::X`, as `components::Image` is for `ui::Picture`), or styled with hard-coded colors (`new()` /
  `dark()` become recipes). Each break in `migration-v0-63.md`.
- **State.** The old styled components: built (`claude/legacy-styled`, merged 2026-11-17: `Checkbox` and `ActivityIndicator` deprecated for `ui::Checkbox` and `ui::Spinner`; the phone pieces, `SelectStyle`, the stack's shades and the unstyled checkbox and slider nodes on recipes, the legacy theme keeping 0.62's look). The phone pieces as real `ui` components (Tab Bar, App Bar, Large Title, Bottom Sheet, Swipe Row, Pull To Refresh, as the board draws them) are not built. The form controls: built (`claude/legacy-form`, merged 2026-11-17: thin bindings over `ui::Field`, `Input`, `Textarea`, `Checkbox`, `Slider`, `Button`; `FormTheme` deprecated; the gallery's `/form` page), with an engine fix on the way: a mounted component as the root of an `in_theme` scope keeps the theme.

### Words lurq writes are in the locale

- **Decision (Ivan, `AGENTS.md`).** Every word a person sees or a tool reads is a field of `core::Locale`, in six
  languages; a component takes it from `ui::current_locale()`; a single-word method on the component wins.
- **State.** Built: `claude/ds-locale-words` and the thirteenth batch's words, merged.

## 2026-11-16

### Every family on the board is built

- **Decision (Ivan: "давай ці 6 доробимо").** The six families held for a request (Signature Pad, Angle Slider, QR
  Code, Watermark, Transfer, Cascader) were built. With them every family the board draws has a type in `lurq::ui`.
- **State.** Built; see the plan's 14.27.
