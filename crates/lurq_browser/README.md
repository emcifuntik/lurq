# lurq_browser

Web pages in an app built on [lurq](https://github.com/ivanzaida/lurq): in its layout, in a window of their own, or with no
window at all, driven by a person and an agent at once.

- **No browser is shipped.** Pages are drawn by the Edge engine Windows has (WebView2).
- **No frame is copied.** lurq draws from the texture Windows drew the page into.
- **The app decides.** Profiles, permissions, downloads and what an agent may do are options, with safe defaults.

Windows only, and a prototype: see what it lacks in [design/browser.md](https://github.com/ivanzaida/lurq/blob/master/design/browser.md).

## A page

```rust,no_run
use std::sync::Arc;

use lurq::{components::Column, node::Element};
use lurq_browser::{Browser, EngineOptions, PageOptions, Permission, Profile, Request, WebView};

fn page(data: std::path::PathBuf) -> Result<Element, lurq_browser::Error> {
  let browser = Browser::start(EngineOptions { folder: data, ..Default::default() })?;
  let options = PageOptions {
    // Sign-ins kept between runs; `Profile::temporary` keeps none.
    profile: Profile::kept("work"),
    // Answered at once, or later from any thread. Not answered, it is refused.
    on_request: Arc::new(|request| match request {
      Request::Permission { what: Permission::Microphone, reply, .. } => reply.allow(),
      Request::Download { suggested, reply, .. } => reply.give(suggested),
      other => other.by_default(),
    }),
    ..Default::default()
  };
  let page = browser.open("https://example.com", options);
  Ok(Column::new().child(WebView::new(&page)).into())
}
```

`page.address()`, `title()`, `loading()` and the others are signals: a component that reads one renders when it changes.

What comes later is a `Pending`: a future, which may also be waited for (`wait`) or given what to do (`then`).

## Permissions

`Rules` remember what was decided for a site: for once, for this run, or always. What they do not know they ask, once:

```rust,no_run
use lurq_browser::{Lasts, Opens, PageOptions, Rules};

fn options(kept: &str) -> Result<PageOptions, lurq_browser::Error> {
  let rules = Rules::from_json(kept)?;
  rules.on_change(|rules| println!("to keep: {}", rules.to_json()));
  Ok(PageOptions {
    // Put the question to the person, in the app's own words, and answer when they do.
    on_request: rules.requests(|_| Opens::Here, |question| {
      println!("{} wants {}", question.address, question.right);
      question.allow(Lasts::Run);
    }),
    ..Default::default()
  })
}
```

## Windows, dialogs, files

A page opens nothing by itself: each wish is a `Request`. A window is answered with a page made for it, and the app shows
that page where it wants, in a tab or a window. The two pages know of each other, so a sign-in in a window works:

```rust,no_run
use std::sync::Arc;

use lurq_browser::{Browser, PageOptions, Request, WebPage};

fn options(browser: Browser, show: Arc<dyn Fn(WebPage) + Send + Sync>) -> PageOptions {
  PageOptions {
    on_request: Arc::new(move |request| match request {
      Request::Window { reply, .. } => {
        // Of the same profile. It is let go of when `page.close_wanted()` says so.
        let page = browser.blank(PageOptions::default());
        reply.give((&page).into());
        show(page);
      }
      // Until a dialog is answered the page stands still.
      Request::Dialog { text, reply, .. } => {
        println!("{text}");
        reply.give(String::new());
      }
      Request::Files { reply, .. } => reply.give(vec!["picture.png".into()]),
      other => other.by_default(),
    }),
    ..Default::default()
  }
}
```

A sign-in of HTTP, a certificate no one trusts and an address of another app (`mailto:`) are asked the same way, and
refused where nobody answers.

## The menu of the right button

`PageMenu` draws it with lurq's own menu, in the app's theme. The commands are the browser's, by names that are the same
in every language; an app takes some away before it shows them, or draws a menu of its own at `page.in_window(of.at)`:

```rust,no_run
use std::sync::Arc;

use lurq::node::Element;
use lurq_browser::{Browser, PageMenu, PageOptions, Request, WebView};

fn page(browser: &Browser) -> Element {
  let menu = PageMenu::default();
  let shown = menu.clone();
  let page = browser.open("https://example.com", PageOptions {
    on_request: Arc::new(move |request| match request {
      Request::Menu { of, mut items, reply } => {
        items.retain(|item| item.name != "inspectElement");
        shown.show(of, items, reply);
      }
      other => other.by_default(),
    }),
    ..Default::default()
  });
  WebView::new(&page).menu(&menu).into()
}
```

Not answered, a page has no menu.

## Cookies and storage

They are the profile's, and need no page open:

```rust,no_run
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

```rust,no_run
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

## An agent

With the feature `mcp`, the page's tools are served by the app's own MCP server, beside lurq's:

```rust,no_run
# #[cfg(feature = "mcp")]
fn serve(tree: &mut lurq::app::Tree, page: &lurq_browser::WebPage) {
  use std::sync::Arc;

  use lurq::mcp::{McpConfig, Scope};
  use lurq_browser::agent::{self, AgentOptions};

  let options = AgentOptions {
    on_use: Arc::new(|wanted| {
      if wanted.address.starts_with("http://localhost") {
        wanted.reply.allow();
      }
    }),
    ..Default::default()
  };
  let mut config = McpConfig::new().scopes([Scope::Observe, Scope::custom(agent::SCOPE)]);
  for tool in agent::tools(page, &options) {
    config = config.tool(tool);
  }
  tree.enable_mcp(config);
}
```

An agent has no scripts, cookies, storage or DevTools protocol unless it is given them (`Tool::Script`, `Tool::Cookies`,
`Tool::Storage`, `Tool::Cdp`, of the scope `agent::FULL`): each reads the profile's sign-ins. `AgentOptions::by(&rules, ask)`
has the same `Rules` decide for it.

## Try it

```powershell
cargo run -p lurq_browser --features mcp --example browser -- https://example.com
```
