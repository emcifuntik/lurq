---
title: Web Pages
description: Pages of the web in an app's layout, in windows, or with no window, on the browser engine Windows has; profiles, permissions, cookies, a page's log, and an agent that works in them.
---

# Web Pages

The `lurq_browser` crate puts web pages into a lurq app: in its layout, in a window of their own, or with no window at
all. A person and an agent may work in the same page.

- **No browser is shipped.** Pages are drawn by the Edge engine Windows has (WebView2). It is no window over the app's:
  lurq draws the page as any element, under what is over it.
- **No frame is copied.** lurq draws from the texture Windows drew the page into.
- **The app decides.** Profiles, permissions, downloads and what an agent may do are options. Their defaults are the safe
  ones: a profile that is gone with the app, no permission, no download.

It is for Windows. It was made and tried on Windows 11, and has not been tried on Windows 10 yet. There is no other
system yet.

## Setup

Elsewhere the crate is empty, so an app for more systems takes it for Windows alone:

```toml
[target.'cfg(windows)'.dependencies]
lurq_browser = "0.87.0"
```

It has lurq's version, and goes with the lurq of that version. The feature `mcp` serves an agent's tools by the app's MCP
server. WebView2 is a part of Windows 11, and of nearly every Windows 10. Where it is missing nothing panics: the page
says that the browser did not start.

## A page

```rust
use lurq::{components::Column, node::Element};
use lurq_browser::{Browser, EngineOptions, PageOptions, Profile, WebView};

fn page(data: std::path::PathBuf) -> Result<Element, lurq_browser::Error> {
  let browser = Browser::start(EngineOptions { folder: data, ..Default::default() })?;
  let options = PageOptions {
    // Sign-ins kept between runs; `Profile::temporary` keeps none.
    profile: Profile::kept("work"),
    ..Default::default()
  };
  let page = browser.open("https://example.com", options);
  Ok(Column::new().child(WebView::new(&page)).into())
}
```

`page.address()`, `title()`, `loading()` and the others are signals: a component that reads one renders when it changes.

One `Browser` serves the whole app, and each `WebPage` is a handle: a page lives until its last clone is let go of, and
a view only shows it. The same page may be shown elsewhere, in another window too, with nothing loaded again.

What comes later is a `Pending`: a future, which may also be waited for (`wait`) or given what to do (`then`).

`EngineOptions::folder` is where the browser keeps its files. It must be the app's own, and
writable.

### In a view

`WebView` takes the room it is given. A page that has the focus takes every key of the window, the app's shortcuts too,
unless told otherwise:

```rust
WebView::new(&page).captures_keys(false)
```

### With no window

A page that no view ever showed goes on as if it were seen: it loads, runs its scripts and can be asked:

```rust
let page = browser.open("https://example.com", PageOptions::default());
let title = page.eval("document.title").await?;
```

`page.cdp(method, params)` calls any method of the Chrome DevTools Protocol, and `page.on_cdp(event, ..)` hears its events.

## What a page opens

`WebView` draws it with lurq's own components, in the app's theme and language (`lurq::core::Locale`): the menu of the
right button, the list of a `<select>`, the pickers of dates, times and colors, `alert` and its kin, a site's sign-in, a bad
certificate, a question for the camera or a download. Nothing has to be asked for. A page that no view shows is refused at
once, for nobody could answer it.

An app takes what it wants to answer itself, and gives the rest back, changed or as it came:

```rust
use std::sync::Arc;

use lurq_browser::{Browser, PageOptions, Permission, Request, WebPage};

fn options(browser: Browser, show: Arc<dyn Fn(WebPage) + Send + Sync>) -> PageOptions {
  PageOptions {
    on_request: Arc::new(move |request| match request {
      Request::Permission { what: Permission::Microphone, reply, .. } => {
        reply.allow();
        None
      }
      // A window is a page the app shows where it wants. The two know of each other, so a sign-in in a window works. It
      // is of the same profile, and is let go of when `page.close_wanted()` says so.
      Request::Window { reply, .. } => {
        let page = browser.blank(PageOptions::default());
        reply.give((&page).into());
        show(page);
        None
      }
      // The browser's own commands, by names that are the same in every language.
      Request::Menu { of, mut items, reply } => {
        items.retain(|item| item.name != "inspectElement");
        Some(Request::Menu { of, items, reply })
      }
      other => Some(other),
    }),
    ..Default::default()
  }
}
```

A request may be answered at once, or later from any thread. One that is let go of is refused.

## Permissions

`Rules` remember what was decided for a site: for once, for this run, or always. What they do not know is asked over the
page, once, with a box to remember the answer:

```rust
use lurq_browser::{Opens, PageOptions, Rules};

fn options(kept: &str) -> Result<PageOptions, lurq_browser::Error> {
  let rules = Rules::from_json(kept)?;
  rules.on_change(|rules| println!("to keep: {}", rules.to_json()));
  Ok(PageOptions { on_request: rules.requests(|_| Opens::Here), ..Default::default() })
}
```

An app that asks in a way of its own takes the `Request::Question` that comes of it.

## Cookies and storage

They are the profile's, and need no page open:

```rust
use lurq_browser::{Browser, Cookie, Data, Error, Profile, Site};

async fn sign_in(browser: &Browser, token: &str) -> Result<(), Error> {
  let data = browser.data(&Profile::kept("work"));
  let site = Site::of("https://example.com")?;
  data.set_cookie(Cookie::new("sid", token, "example.com")).await?;
  data.change_storage(&site, [("theme".into(), Some("dark".into()))]).await?;
  // Sign-ins taken to another profile. A snapshot is a secret, as a password is.
  let saved = data.save(&[site]).await?;
  browser.data(&Profile::temporary("agent")).restore(saved).await?;
  data.clear(&[Data::Cache], None).await
}
```

## What happened in a page

```rust
use lurq_browser::{JournalOptions, PageOptions, WebPage, What};

fn options() -> PageOptions {
  PageOptions { journal: JournalOptions::all(), ..Default::default() }
}

fn errors_since(page: &WebPage, mark: u64) -> Vec<String> {
  let entries = page.journal().since(mark).entries;
  entries.into_iter().filter_map(|entry| match entry.what {
    What::Error { text, .. } => Some(text),
    _ => None,
  }).collect()
}
```

The console, errors no script caught, and requests are kept from the page's first word, those of other sites' frames
and of workers too. `mark()` before an act and `since(mark)` after it give what came of it.

## A page that crashed, hangs, or is not seen

The app holds one `WebPage` through it all, and `page.life()` says how it is:

```rust
use std::time::Duration;

use lurq_browser::{EngineOptions, Life, PageOptions, Revive, Unseen, WebPage};

fn options() -> PageOptions {
  PageOptions {
    // Loaded again by itself, but no more than so often: then it waits for `reload`.
    revive: Revive { times: 2, within: Duration::from_secs(60) },
    // Asleep it takes no processor, and hears of no message. Seen or asked something, it wakes.
    unseen: Unseen::Asleep { after: Duration::from_secs(15 * 60) },
    ..Default::default()
  }
}

fn engine(folder: std::path::PathBuf) -> EngineOptions {
  // No more than eight that nobody sees are awake at once.
  EngineOptions { folder, awake: Some(8), ..Default::default() }
}

fn try_again(page: &WebPage) {
  match page.life().get_untracked() {
    // A script that never ends.
    Life::Stuck => page.stop(),
    Life::Crashed(_) | Life::Failed(_) => page.reload(),
    _ => {}
  }
}
```

Where the whole browser falls, it is started again and each page is loaded where it was. What was asked of a page that
crashed is answered with `Error::Crashed`, and what is asked after waits until the page is back. Unless told, a page
that nobody sees is hidden, as a tab in the back is, and does not sleep. One that no view ever showed goes on as if it
were seen, for an agent to work in. `page.memory()` is what its processes take.

## What reads the screen

What reads the screen through UI Automation, as Narrator does, finds a page in the window that shows it, with its
headings, links, fields and text, as it finds one in Edge: it reads the page, presses and writes in it, and is told where
the focus goes. There is nothing to turn on, and the browser makes this tree only once a tool asks. A page that no window
shows is not found.

## An agent

A `Desk` has the pages an agent works in, and the tools it has there. The app puts its pages on it, and may let the agent
open more:

```rust
use std::sync::Arc;

use lurq_browser::{PageOptions, agent::{AgentOptions, Desk}};

let opens = browser.clone();
let desk = Desk::new(AgentOptions {
  // Asked before each use of a tool.
  on_use: Arc::new(|wanted| {
    if wanted.address.starts_with("http://localhost") {
      wanted.reply.allow();
    }
  }),
  // A page with no window. The app may as well show it.
  opens: Some(Arc::new(move |wanted| {
    wanted.reply.give(opens.open(&wanted.address, PageOptions::default()));
  })),
  ..Default::default()
});
desk.put(page);
```

An agent loop of the app's own gives `desk.tools()` to its model (a name, what it does, the JSON Schema of what it takes),
and runs what the model calls with `desk.call(name, args).await`: JSON, a picture, or what went wrong in words. It needs
no runtime of any kind. With the feature `mcp` the same tools are served by the app's own MCP server, beside lurq's:

```rust
fn serve(tree: &mut lurq::app::Tree, desk: &lurq_browser::agent::Desk) {
  use lurq::mcp::{McpConfig, Scope};
  use lurq_browser::agent;

  let mut config = McpConfig::new().scopes([Scope::Observe, Scope::custom(agent::SCOPE)]);
  for tool in desk.mcp_tools() {
    config = config.tool(tool);
  }
  tree.enable_mcp(config);
}
```

- **An act is answered once the page settled**: nothing loads, what the act asked of the network came, and the page
  stands still (`AgentOptions::settle`). The answer says where the page is now, which pages it opened, what it waits for,
  and that it is still busy where the limit came first. An app may do the same: `page.watch()`, then the act, then
  `settled(Settle::default())`.
- **A person comes first.** While they press and type in a page, the agent's acts there wait (`rest`, `patience`), and it
  is told that they were there. The page's view says that an agent works in it, with a button to take it over;
  `page.take_over()`, `page.give_back()` and the signal `page.at_work()` are the same for a button of the app's.
  `WebView::shows_agent(false)` leaves it all to the app.
- **What is the person's to do, the agent asks of them**: to sign in, to decide. Its words are shown over the page with
  "Done". The dialogs of a page's scripts it answers itself; what a site wants to be allowed it does not.
- **It works in pages nobody sees**: they are kept awake while it does.

An agent has no scripts, cookies, storage or DevTools protocol unless it is given them (`Tool::Script`, `Tool::Cookies`,
`Tool::Storage`, `Tool::Cdp`, of the scope `agent::FULL`): each reads the profile's sign-ins. `AgentOptions::by(&rules, ask)`
has the same `Rules` decide for it, and `page.ask(question)` puts to the person what they do not know.

### The tools

Each is named with a prefix, `page_` unless `AgentOptions::prefix` says another, and takes the page's number where the
desk has more than one.

| Tool | What it does |
| --- | --- |
| `list`, `open`, `close` | The pages of the desk; another one, where the app lets it; an end to one it opened. |
| `go` | Loads an address, or goes `back`, `forward` or `reload`. |
| `read` | The page as text, in its order: each thing as `[number] role "name" = "value" (states)`. The number is what the other tools take. |
| `look` | A picture of what is in view, or of the whole page. |
| `click` | Presses a thing, or a point of that picture: how a frame of another site is reached. |
| `type`, `key`, `scroll`, `choose` | Writes in a field, presses a key, scrolls, chooses in a `<select>`. |
| `wait` | Until the page says something, no longer says it, or is at an address. |
| `answer` | Answers an `alert`, a `confirm` or a `prompt`. |
| `ask_person` | Shows its words over the page and waits for "Done". |
| `log`, `frames` | The page's console, errors and requests; how its frames come to the screen. |
| `eval`, `cookies`, `storage`, `cdp` | Not given unless asked for: each reads the person's sign-ins. |

## What it lacks

- Windows alone has it.
- `print()`, `showOpenFilePicker` and a client's certificate open windows of the system's.
- What is dragged out of a page to another program goes nowhere.
- An agent does not read a frame of another site. It presses there by the picture, and types.

[design/browser.md](https://github.com/ivanzaida/lurq/blob/master/design/browser.md) has the rest.

## Try it

`examples/browser.rs` is a small browser. In a checkout of lurq:

```powershell
cargo run -p lurq_browser --features mcp --example browser -- https://example.com
```

The gallery has it too, on its page Web View.
