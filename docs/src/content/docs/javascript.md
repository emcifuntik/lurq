---
title: JavaScript And TypeScript
description: Components written in TypeScript with JSX, on QuickJS, beside an app's Rust components; plugins, hot reload and release builds.
---

# JavaScript And TypeScript

The `lurq_js` crate runs components written in JavaScript or TypeScript with JSX inside a lurq app. They run on
QuickJS, and TSX is compiled in the process by oxc. A JS component is a lurq component like any other: it has a
`Ctx`, lurq's signals, its elements and the design system's components. It sits in the same tree as the Rust
components around it.

There is no React here, and no hooks. A component's `create` runs once and makes its state with `ctx`, and its render
runs again when a signal it read changes, as in Rust.

## Setup

```toml
[dependencies]
lurq_js = { version = "0.85.1", features = ["fetch"] }
```

Install the runtime once, then place a JS component wherever an element goes:

```rust
use lurq::components::{Column, Text};

lurq_js::Runtime::new()
  .modules(concat!(env!("CARGO_MANIFEST_DIR"), "/ui"))
  .install(&mut app);

// in a Rust component's render
Column::new()
  .child(Text::new("Written in Rust"))
  .child(lurq_js::Js::new("hello.tsx", "Hello").prop("name", "Ivan"))
```

```tsx
// ui/hello.tsx
import { Text } from "lurq"

export function Hello(ctx, props: { name: string }) {
  return <Text>Hello, {props.name}</Text>
}
```

QuickJS starts when the first JS component is mounted, so an app that never shows one does not pay for it.

An app written in JS alone needs no Rust component. It uses `lurq_js::App` (feature `app`):

```rust
fn main() {
  lurq_js::App::new("ui/main.tsx").title("Todos").size(480, 560).run();
}
```

### Features

| Feature | What it adds |
| --- | --- |
| `compiler` (default) | TypeScript, TSX and JSX compiled by oxc as they load. Without it, only JavaScript and [bundles](#release-builds) load. Needs Rust 1.98. |
| `app` (default) | `lurq_js::App`, a window whose content is a JS component. |
| `image` (default) | Pictures decoded for `<Picture>`. |
| `router` (default) | lurq's router: `ctx.router`, `<Router>`, `<Outlet>`, `ctx.navigator()`. |
| `form` (default) | lurq's forms: `ctx.form`, `<Form>` and the inputs of its fields. |
| `query` (default) | lurq's queries: `ctx.query`, cached and shared. |
| `svg` | SVG pictures, `<Svg>`, and `<Canvas>`. |
| `markdown` | `<Markdown>` and `<RichTextEditor>`. |
| `storage` | `ctx.persistent`: values kept on the disk. |
| `media` | `<VideoPlayer>`, `<Video>`, `<AudioPlayer>`. |
| `fetch` | `fetch` in JS. Each request runs on a thread of its own, and its promise is settled on the UI thread. |
| `tokio` | The app's async functions run on the Tokio runtime it gives (`Runtime::tokio`). |

## Components

A component is a function of `ctx` and props. A function that returns an element renders it once and again on every
render. A function that returns a function makes its state first, and the function it returns is its render:

```tsx
import { Button, Row, Text } from "lurq"

export function Counter(ctx) {
  const count = ctx.signal(0)            // create: runs once
  return () => (                          // render: again when `count` changes
    <Row spacing={8}>
      <Text>{count.get()}</Text>
      <Button onClick={() => count.update((n) => n + 1)}>Add</Button>
    </Row>
  )
}
```

The object form is written like lurq's `Component` trait:

```tsx
import { component, Text, type Signal } from "lurq"

export const Clock = component<{}, { now: Signal<string> }>({
  name: "Clock",
  create(ctx) {
    const now = ctx.signal(new Date().toLocaleTimeString())
    ctx.createInterval(1000, () => now.set(new Date().toLocaleTimeString())).start()
    return { now }
  },
  render(state) {
    return <Text>{state.now.get()}</Text>
  },
})
```

`ctx` gives what Rust's `Ctx` gives, in camelCase:

- `signal`, `memo`, `onEffect`, `watch`;
- `createRef` and `elementRef`;
- `provide` and `useContext` with `createContext`;
- `createTimeout`, `createInterval`, `onFrame`;
- `future`, `futureAction`, `stream`;
- `onMounted`, `onUnmounted`, `afterLayout`, `catchErrors`.

A signal holds its value as lurq's signals do: an array or an object set again is a change. `{ kind: "value" }`
compares it by value.

The global `setTimeout`, `setInterval`, `requestAnimationFrame`, `queueMicrotask` and promises run on the UI thread's
own timer, whether or not a JS component is mounted.

### Props from Rust, and back

`Js::new(module, export)` takes props:

- `.prop(name, value)`: a value of any type that derives `lurq_js::IntoJs`;
- `.signal(name, signal)`: a Rust `Signal<T>`, which JS reads and sets as its own;
- `.on(name, f)`: a Rust closure, which JS calls with what it passes. A component placed by its JS name from Rust is `Js::named("clock.face")`, with a fallback for while
nothing is registered there.

## Elements

`"lurq"` exports every element lurq builds by name: lurq's own (`Column`, `Row`, `Text`, `Scroll`, `Input`…) and
every component of the [design system](../design-system/) (`Button`, `Card`, `Select`, `Table`, `DatePicker`,
`Tabs`, `Toast`…). Their props are read from the components' own constructors and setters. Each is typed in
`lurq.d.ts`, with its Rust docs.

Every element takes the modifiers of lurq's nodes as props: `padding`, `spacing`, `width`, `background`, `border`,
`cornerRadius`, `opacity`, `onClick`, `onKeyDown`, `hovered={{ background: "#eee" }}`, `transition`, and the rest. A
handler that returns `{ preventDefault: true }` or `{ stopPropagation: true }` does what the event's methods do.

```tsx
<Column padding={[12, 16]} spacing={8} background="#f8fafc" cornerRadius={8}
        hovered={{ background: "#eef2f7" }} onClick={(event) => console.log(event.x, event.y)}>
  <Select options={["Small", "Large"]} value={size} />
  <DatePicker value={day} />
</Column>
```

A value a control is bound to can be a signal, which the control sets, or a value with its `onChange`.

### Choices, lists and tables

A component that tells choices apart by a value takes keys: strings, numbers, booleans or `null`. A form with
several constructors in Rust is an element for each: `Listbox`, `ListboxOptional` and `ListboxMultiple`, the same for
`Accordion`, `ToggleGroup`, `ChipGroup`, `TreeSelect`, `TreeView`, `Cascader`, `DocumentTabs`, `WindowTabs` and the
pickers (`DateFieldOptional`, `TimePickerOptional`…). A signal of a list, of `null` or of an object binds such a
control as a signal of a number or a string does.

```tsx
const tab = ctx.signal("list")
const picked = ctx.signal(["pear"])
<Tabs value={tab} tabs={[{ value: "list", label: "List" }, { value: "table", label: "Table" }]} />
<ListboxMultiple values={picked} options={[{ value: "pear", label: "Pear" }, { value: 7, label: "Seven" }]} />
<Table
  columns={[
    { id: "name", title: "Name", text: (row) => row.name },
    { id: "count", title: "Count", cell: (row) => <Text>{`${row.count}`}</Text>, sortKey: (row) => row.count },
  ]}
  rows={fruit}
/>
```

A table's rows are JS's objects, and its columns' functions are given each row.

### Building blocks

lurq's own blocks are elements too:

- `Grid`, `Pager`, `Popup`, `Svg` (SVG source), `Draggable`, `DragContainer`, `PullToRefresh`, `SwipeRow`,
  `ZoomScroll`, `Markdown`, `ActivityIndicator`;
- `<VirtualizedList items item keyOf height>` mounts only the rows in view, each `item` a JS component given
  `{ item, index }`;
- `<Offstage component props active>` keeps a JS component mounted while it is hidden;
- `<Canvas paint={(c) => …}>` is drawn through `c`, a 2D context as a browser's: `c.fillStyle = "#f60"`,
  `c.fillRect(..)`, `c.arc(..)`, `c.fill()`, `c.fillText(..)`.

A value of Rust's that JS carries without reading it is made by `ctx`: `ctx.scrollState()` for `<ScrollArea
scrollState>` and `<BackToTop scroll>`, `ctx.textInputController()` for `<TokenInput controller>`, and
`ctx.linkFetcher(async (url) => ({ title, description, image }))` for `<LinkPreview sharedFetcher>`, and
`ctx.tokenizer((code) => [{ start, end, kind }])` for `<CodeBlock tokenizer>`, to color a language lurq does not know.

### Pictures, videos and sounds

```tsx
import { Picture, VideoPlayer } from "lurq"
import lake from "./lake.jpg"   // a file in the module folder

<Picture src={lake} width={320} label="The lake at dusk" />
<Picture src={{ url: "https://example.com/a.png", headers: { Authorization: "Bearer …" } }} />
<VideoPlayer src="clips/intro.mp4" playing={playing} onEnded={() => playing.set(false)} />
```

A source is a path from the module folder, an imported file, a URL with its headers, or bytes. `Runtime::asset`
gives a file built into the app under a name.

## What the app is now

`ctx` reads the app in create or in a render, and a render that reads it renders again when it changes:

- `ctx.t(key, args)` gives the app's words;
- `ctx.breakpoint()`, `ctx.reducedMotion()`, `ctx.safeArea()` and `ctx.appearance()` give the screen;
- `ctx.paletteColor("primary")` gives a color of the theme;
- `ctx.window()` gives the window: its title, closing and the clipboard;
- `ctx.openUrl(url)`, `ctx.share({ url })`, `ctx.scrollIntoView(ref)`, `ctx.scrollToTop()` and `ctx.historyBack()`
  ask things of it;
- `ctx.onClickOutside(ref, f)`, asked in each render, is told a press outside `ref`;
- `ctx.persistent(key, initial)` (feature `storage`) is a signal kept on the disk.

### Routes

```tsx
const router = ctx.router([
  { path: "/", component: Home },
  { path: "/notes/:id", component: Note, guard: () => signedIn() || "/login" },
  { path: "/settings", component: Settings, children: [{ path: "profile", component: Profile }] },
  { fallback: true, component: NotFound },
])
return () => <Router router={router} />
```

A layout draws its child route at `<Outlet />`. `ctx.navigator()` pushes, replaces and goes back.
`ctx.routeParams()`, `ctx.routePath()` and `ctx.routeQuery()` read where a component is.

### Forms

```tsx
const form = ctx.form({
  defaults: { name: "", agree: false },
  validate: { name: (value) => (value ? null : "A name is needed") },
  onSubmit: (values) => save(values),
})
<Form form={form}>
  <FormTextInput control={form.text("name")} label="Name" />
  <FormCheckboxInput control={form.flag("agree")} label="I agree" />
  <FormPrimaryButton label="Send" submit />
</Form>
```

`form.values()`, `errors()`, `isDirty()`, `submit()` and `reset()` are JS's too.

### Queries

```tsx
const user = ctx.query("user", [id], async (id) => (await fetch(`/users/${id}`)).json())
if (user.loading) return <Spinner />
```

A query is cached by its name and its arguments in the app's `QueryClient`. Every component that asks for it shares
one fetch. `ctx.queries().invalidate("user")` fetches it again. A JS host gives a `QueryClient` where the app gives
none.

## What the app gives JS

Rust gives JS functions, objects, classes and components. JS imports them from the module `"app"`:

```rust
#[derive(lurq_js::FromJs, lurq_js::IntoJs)]
struct Note { title: String, pinned: bool }

lurq_js::Runtime::new()
  .modules("ui")
  .function("saveNote", |note: Note| -> Result<u64, String> { Ok(1) })
  .object("db", db.clone())             // its methods from #[lurq_js::methods]
  .class::<Recorder>("Recorder")        // #[lurq_js::class], made with `new` in JS
  .component::<SalesChart>("SalesChart")
  .install(&mut app);
```

```tsx
import { saveNote, db, SalesChart } from "app"

const id = saveNote({ title: "Hi", pinned: false })
const found = await db.search("hi")   // an async method is a promise
```

- A function that returns `Result` throws its error in JS.
- An `async` function, or one with `#[lurq_js::on_tokio]`, returns a promise.
- `Runtime::write_types("ui/app.d.ts")` writes the module's typings for TypeScript.

## Plugins

`install` returns a `JsRuntimeHandle`, which can be sent to any thread. It loads modules while the app runs:

- `load(path)` loads a module that the app trusts, into the app's own engine;
- `load_with(path, Plugin)` loads one into an engine of its own.

A plugin sees only what it was granted:

```rust
let js = runtime.install(&mut app);
js.extension_point("toolbar.button");

let clock = js.load_with(
  "plugins/clock.tsx",
  lurq_js::Plugin::new("clock")
    .grant_object("notes")
    .grant_extension_point("toolbar.button")
    .fetch(["api.example.com"])
    .memory_limit(16 << 20)
    .time_limit(Duration::from_millis(50)),
)?;
js.on_plugin_error(|plugin, why| eprintln!("{plugin}: {why}"));
// later
js.unload(&clock);
```

```tsx
// plugins/clock.tsx
import { register, Button } from "lurq"
register("toolbar.button", () => <Button>Clock</Button>)
```

The app places what is registered with `<Dynamic name="toolbar.button" />` in JS, or with `Js::named` in Rust.
`registry.list(point)` gives every component at an extension point. Some things are removed when the plugin is
unloaded:

- what the plugin registered;
- its timers;
- its engine, once none of its components is mounted.

A plugin that runs past its time limit throws `interrupted`. One that goes over its memory limit throws
`out of memory`, and the app still runs.

## Errors

Some errors draw a box in place of the component that threw:

- an exception in a `create` or a render;
- in a development build, an exception in a handler, an effect or a timer.

The box shows the message and the stack, at the lines of the `.tsx`. The rest of the app goes on. An `ErrorBoundary`
catches what is thrown below it:

```tsx
<ErrorBoundary fallback={(error, reset) => <Button onClick={reset}>{error.message}: try again</Button>}>
  <Chart />
</ErrorBoundary>
```

## TypeScript

`lurq_js::write_typings("ui/types")` writes `lurq.d.ts` and `jsx-runtime.d.ts`:

- `lurq.d.ts` has every element with its props and docs, `ctx`, signals and the registry;
- `jsx-runtime.d.ts` is the JSX namespace, which checks a component's props against its second parameter.

```json
{
  "compilerOptions": {
    "target": "ES2022",
    "module": "ESNext",
    "moduleResolution": "Bundler",
    "jsx": "react-jsx",
    "jsxImportSource": "lurq",
    "noEmit": true,
    "allowImportingTsExtensions": true,
    "strict": true
  },
  "include": ["**/*.ts", "**/*.tsx", "types/*.d.ts", "app.d.ts"]
}
```

oxc only strips the types. `tsc --noEmit` checks them, in an editor or in CI.

## Hot reload

```rust
lurq_js::Runtime::new()
  .modules(concat!(env!("CARGO_MANIFEST_DIR"), "/ui"))
  .hot_reload(cfg!(debug_assertions))
  .install(&mut app);
```

When a file of the module folder changes, the app's modules load again:

- the app's engine starts anew from the files;
- what its JS registered goes;
- the modules the app loaded run again;
- every JS component placed from Rust is mounted anew, and its state is lost.

Plugins stay as they are. A module that does not compile draws its error in the component's place until it does.
`lurq_js::reload()` does the same on demand.

In DevTools and in the tree, a JS component is named by its JS name: its function's name, the `name` of
`component({ name })`, or its export.

## Release builds

A release build does not need oxc or the module folder. The modules are compiled to QuickJS bytecode when the app is
built:

```toml
[dependencies]
lurq_js = { version = "0.85.1", default-features = false, features = ["app", "image"] }

[build-dependencies]
lurq_js = "0.85.1"
```

```rust
// build.rs
fn main() {
  lurq_js::build::modules("ui").expect("the modules compile");
}
```

```rust
lurq_js::Runtime::new()
  .bundle(lurq_js::include_modules!())
  .install(&mut app);
```

`build::modules` does the following:

- compiles every module of the folder, so a module that does not compile fails the build, with where and why;
- keeps the line maps, so errors still show the `.tsx` lines;
- takes in the folder's pictures, videos and sounds.

QuickJS bytecode is tied to the QuickJS that wrote it. A bundle says which `lurq_js` and which QuickJS wrote it, and
any other refuses it. Plugins are always loaded from source.

## What it is not

- There is no `node_modules` resolution. An import is a path in the module folder, `"lurq"`, or `"app"`.
- There are no Node APIs (`fs`, `process`, `require`). What JS may reach is what the app gives it.
- There is no DOM. Elements are lurq's.
