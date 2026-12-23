# JavaScript bindings: JSX components on QuickJS

Status: plan, nothing built. Date: 2026-12-14. Repository baseline: lurq 0.82.0 (`origin/master` `ac1c04cd`).
Branch: `feat/js`. The decisions it starts from are in [decisions.md](decisions.md) (2026-12-14, "JavaScript
bindings" and "JavaScript components use lurq's `Ctx`, not hooks").

## 1. Direction from the discussion

Decided by Ivan on 2026-12-14:

- An app (or part of one) is written in JavaScript or TypeScript with JSX, in the spirit of React (a component
  returns a fresh tree, the runtime keeps what lasts), but with lurq's own model and names instead of React's hooks:
  a component is created once and rendered many times, and its state is made with the methods of `Ctx`
  (`ctx.signal`, `ctx.memo`, `ctx.onEffect`, …).
- A component can be written in two forms, both first-class: a closure (§3.3.1) and an object (§3.3.2).
- The engine is QuickJS, through the `rquickjs` crate.
- The bindings are a new crate, `crates/lurq_js`, in this repository and workspace, released with `lurq`. It is not a
  feature of `lurq`: an app that wants JavaScript depends on it.
- The first use is a JS component inside an existing Rust app, beside Rust components, sharing signals with them
  (§4). An app written in JS alone is the same pieces with a few lines of Rust around them.
- JSX and TypeScript are compiled inside `lurq_js` with oxc (pure Rust). No Node is needed to write or run an app.

What a component looks like, in its closure form:

```tsx
import { Column, Text, Button, type Ctx } from "lurq"

export function Counter(ctx: Ctx, props: { start: number }) {
  // create: runs once
  const count = ctx.signal(props.start)
  const double = ctx.memo(() => count.get() * 2)
  ctx.onEffect(() => console.log("count", count.get()))

  // render: runs when a signal it read or its props changed
  return (props) => (
    <Column spacing={8} padding={12}>
      <Text>Clicks: {count.get()} (×2 = {double.get()})</Text>
      <Button onClick={() => count.update((n) => n + 1)}>+1</Button>
    </Column>
  )
}
```

and how an existing Rust app puts it among its own components (§4):

```rust
fn render(&self, ctx: &mut Ctx) -> impl Into<Element> {
  Column::new()
    .child(Text::new("Written in Rust"))
    .child(lurq_js::Js::new("counter.tsx", "Counter").prop("start", 3))
}
```

## 2. The idea: lurq is the reconciler

React needs a virtual DOM and a diff because the DOM is expensive to rebuild. lurq already is what that machinery
gives React: a component returns a fresh tree each render, the runtime keeps a retained tree, matches children by slot
and type or by key, keeps state in each component's `Ctx`, and re-renders a child only when its props changed
(`Component::Props: PartialEq`). So the JavaScript side does no diffing:

1. JSX compiles to `jsx(type, props, key)` calls that return plain descriptor objects.
2. A component's render returns a descriptor tree.
3. The bridge walks that tree once and builds lurq `Element`s: an intrinsic (`Column`, `Text`, `ui` components) becomes
   its builder with the props applied as modifiers; a JS component becomes `Element::component_keyed` of one Rust
   component, `JsComponent`, whose props carry the component and its props.
4. lurq reconciles, lays out and draws as it does for Rust components.

Props are compared shallowly, functions by identity. A handler made in `create` is the same function every render,
so passing it down does not re-render the child; an arrow written inside the render is a new function each time and
does.

## 3. Architecture

### 3.1 The runtime and the `Send` boundary

lurq asks for `Send + Sync` in many places: `Component`, `Component::Props`, `ctx.signal`, every handler
(`impl Fn() + Send + Sync`), `ctx.provide`. QuickJS values are not `Send`.

The plan: one main QuickJS runtime per `lurq::app::App`, and one for each isolated plugin (§4.6), all living on the UI
thread, reachable through a thread-local. The Rust side never holds a JS value; it holds a `JsHandle(u64)`, an index
into a table the runtime owns. A handle is `Send + Sync`; using it means asking the thread-local runtime for the value,
which only works on the UI thread, where renders, events, effects and timers already run. A handle dropped on another
thread is queued and freed on the UI thread.

- `JsComponent: Component` holds the handle of what its `create` returned: the render function (closure form) or the
  state object (object form).
- `JsProps { component: JsHandle, props: JsHandle }`; its `PartialEq` asks the runtime to compare the two props
  objects shallowly.
- A handler is `move |event| runtime::call(handle, event)`: `Send + Sync` because it holds only the handle.

Settled by the spike (§9): `rquickjs`'s `parallel` feature makes `Runtime` and `Context` `Send + Sync` behind a
lock, but a `Persistent` value holds a raw pointer to its runtime and is `Send` in neither mode. So the thread-local
table it is, and `parallel` is not used. Each runtime has its own queue of freed handles: ids of two runtimes (the
app's and a plugin's) are not the same handles. `Context::with` is not reentrant; Rust code that JS calls is given
the `Ctx` it runs in, and never asks for the runtime again.

What leaks: a JS function held by a retained node or a signal is a root the QuickJS collector cannot see through.
Handles are freed when their owner drops (the node's handler, the component on `on_unmounted`, the signal with its
`Ctx`), and a debug build counts live handles so a test can assert none are left after unmounting a tree.

### 3.2 lurq's dynamic builder API

The bridge has to set any modifier by name: `spacing={8}` is `.spacing(8.0)`, `onClick={f}` is `.on_click(..)`.
There are some 240 modifiers shared by every builder (`impl_into_node!` in `components/mod.rs`, over `NodeUpdate`),
plus each component's own.

`lurq` gets a small `#[doc(hidden)]` dynamic API behind a new feature `dynamic`, with no JavaScript in it:

- `DynValue`: `Null`, `Bool`, `Number`, `String`, `Array`, `Map`, `Callback(Arc<dyn Fn(DynValue) -> DynValue + Send +
  Sync>)`, `Element`, `Signal` (a signal of one of the kinds in §3.3.3).
- `Element::set_dynamic(name, DynValue) -> Result<(), DynError>`: the shared modifiers.
- A registry of intrinsics: `name -> fn(DynProps, children) -> Element` for `Row`, `Column`, `Text`, `ui::Button`…
- Type descriptions for every entry, so `lurq_js` can write `lurq.d.ts` from the same table.

The table is generated from the same macro that writes the modifiers, so a modifier added to lurq reaches JavaScript
and the typings in the same change. Conversions live next to the types: a color from `"#334155"` or `[r, g, b, a]`,
edges from `8`, `[8, 12]` or `{ top, left }`, an enum from its name in camelCase.

Keeping `rquickjs` out of `lurq` means the same API can later serve the browser's own JavaScript on the web (§6), MCP,
or another language.

### 3.3 Components and `Ctx`

There are no hooks and no rule about the order of calls. A component has the two moments a Rust `Component` has:
`create`, once, where state is made, and `render`, each time, which returns the tree. The state methods of `ctx` work
in `create` and throw in a render (nothing would tell one render's signal from the next one's).

Both forms below become the same `JsComponent`, and a parent cannot tell which form a child is written in.

#### 3.3.1 Closure form

A function `(ctx, props) => render`: its body is `create`; the function it returns is `render`, called with the
current props (lurq changes a component's props without creating it again, so the props `create` saw can be old).
Lifecycle is asked for from `ctx`: `ctx.onMounted(f)`, `ctx.onUnmounted(f)`, `ctx.afterLayout(f)`.

A function that returns a descriptor rather than a function is a component with no state and no `create`:
`const Title = (_ctx, props) => <Text>{props.text}</Text>` is a render that runs each time.

#### 3.3.2 Object form

`component({ create, render, onMounted, onUnmounted, afterLayout })`, as the Rust trait is written:

```tsx
import { component, Text, Button, Row } from "lurq"

export const Stepper = component<{ start: number; step?: number }>({
  create: (ctx) => ({ value: ctx.signal(ctx.props.start) }),
  render: ({ value }, ctx) => (
    <Row spacing={4}>
      <Button onClick={() => value.update((n) => n - (ctx.props.step ?? 1))}>−</Button>
      <Text>{value.get()}</Text>
      <Button onClick={() => value.update((n) => n + (ctx.props.step ?? 1))}>+</Button>
    </Row>
  ),
  onUnmounted: ({ value }) => console.log("left at", value.getUntracked()),
})
```

`create` returns the component's state (any object); `render` and the lifecycle methods are given it and `ctx`.
`ctx.props` is the current props, as `ctx.props()` is in Rust.

#### 3.3.3 Signals

`ctx.signal(x)` makes a real lurq `Signal` owned by the component's `Ctx`: a change marks it dirty, reads are tracked
(`get` tracks, `getUntracked` does not), and DevTools lists it with the component's other state, as it does for Rust.
Its kind is chosen by the initial value:

| Initial value | Rust signal | Shared with Rust code as |
|---|---|---|
| `number` | `Signal<f64>` | `Signal<f64>` |
| `string` | `Signal<String>` | `Signal<String>` |
| `boolean` | `Signal<bool>` | `Signal<bool>` |
| anything else (object, array, `null`) | `Signal<JsValue>` (a handle) | opaque |

`ctx.signal<T>(x, { kind: "value" })` asks for the last kind whatever the initial value is. Setting a value of another
type into a typed signal throws. The methods: `get()`, `getUntracked()`, `set(v)`, and `update(f)`, where `f` returns
the new value; for an object `f` may change it in place and return nothing, and the signal counts it as changed (a
JS object is not copied as a Rust value is).

#### 3.3.4 What `ctx` has

The methods of Rust's `Ctx`, in camelCase, with JS values where Rust has closures and futures:

- State: `signal`, `memo(f)` (tracked, as Rust's), `store`, `createRef(x)` (a box that does not re-render),
  `elementRef()` and `focus(ref)`.
- Effects: `onEffect(f)` (runs again when a signal it read changes; a function it returns is its cleanup),
  `watch(signal, f)`.
- Time: `createTimeout(ms, f)`, `createInterval(ms, f)`; both stop with the component.
- Async: `future(deps, async (deps) => ..)`, `futureAction(async (arg) => ..)`, `stream(..)`: a handle whose state is a
  signal, as in Rust, with promises in place of futures.
- Context: `createContext<T>()` makes a key (Rust keys a context by its type; JS has no types at run time);
  `ctx.provide(key, value)` and `ctx.useContext(key)` sit on Rust's `provide` and `use_context`, so a context crosses
  Rust components in between.
- Data, where the features are on: `query`, `mutation` (stage 8).

The names follow Rust's, including where they read oddly in JS (`useContext`); a name changes in both or in neither.

#### 3.3.5 Children and lists

`Fragment`, arrays of children, `key`, and `null` / `false` / `undefined` children (drawn as nothing) are what JSX
writers expect. `props.children` is the children a parent gave, as descriptors, for the component to place.

### 3.4 Inputs

lurq's controls take a signal, and so do the intrinsics: `<TextInput value={name} />` with `name` a
`Signal<string>` binds the input to it with nothing in between, and the same signal can be read by Rust code. The same
for `Checkbox` (`checked`), `Slider` (`value`), `Select`.

A plain value with `onChange` works too, for data that lives elsewhere: the intrinsic keeps a signal of its own,
writes `value` into it when the prop differs from what the signal holds (never on every render, or the caret jumps),
and calls `onChange` when the signal changes.

### 3.5 Events

An event is passed as a plain object with the fields of lurq's event (`MouseEvent { x, y, .. }`, key events with
`key`, `code`, modifiers, `editCommand`). `onClick` and the rest are the `on_*` modifiers in camelCase. lurq's
propagation and `prevent_default` work as in Rust.

### 3.6 Asynchronous code

- The QuickJS job queue (promise continuations) is drained after each event, each timer and each render.
- Besides `ctx`'s timers, the globals a JS writer expects: `setTimeout`, `setInterval`, `queueMicrotask`,
  `requestAnimationFrame`, on lurq's timers and frame clock, waking the event loop. They are not tied to a component;
  `ctx.createTimeout` is.
- `fetch` on lurq's `http` feature, run off the UI thread, resolved on it. `console.*` goes to `tracing`.
- No Node APIs (`fs`, `process`, `require`). Rust functions an app exposes on purpose: `Runtime::function("saveNote",
  ..)` (§4.1), async ones as promises.

### 3.7 Modules and compiling

- ES modules. The loader resolves relative paths, `"lurq"` and `"lurq/jsx-runtime"`, and the names an app exposes.
  No `node_modules` resolution in the first version.
- `.ts`, `.tsx`, `.jsx` are compiled by oxc (parser, transformer with the automatic JSX runtime and TypeScript strip,
  codegen with a source map) when they are loaded. `.js` is loaded as it is.
- In a release build the app's modules are compiled at build time (`lurq_js::build` in `build.rs`) to QuickJS
  bytecode and embedded; oxc is not in the binary (`lurq_js` feature `compiler`, on in development).
- Loading bytecode is `unsafe` in QuickJS (bytecode that is not what the compiler wrote is undefined behaviour), and
  bytecode is tied to the QuickJS-ng version it was written by. So only the app's own modules, written by the same
  build, are loaded as bytecode. A plugin (§4.6) is always loaded as source: JS, or TS/TSX when the app has the
  `compiler` feature.
- oxc needs Rust 1.98 (0.163, 2026-12); `rquickjs` needs 1.87. The `compiler` feature has oxc's minimum Rust.
- Errors are shown at the line of the `.tsx`, through the source map.

### 3.8 Errors

An exception in `create` or a render does not take the app down: the `JsComponent` draws an error box with the
message and the `.tsx` stack in place of its subtree, and the rest of the app works. An `ErrorBoundary` intrinsic
catches what is thrown below it and draws what it is given instead. An exception in a handler, an effect or a timer is
logged and, in a development build, shown in the same way.

### 3.9 Tooling

- DevTools shows a `JsComponent` under the component's name (the function's, or `component({ name })`), its props,
  and its signals as it shows a Rust component's.
- MCP sees the same nodes as for a Rust app; nothing to add.
- `lurq.d.ts` and `jsx-runtime.d.ts` are generated from the dynamic table and checked in; an app's `tsconfig.json`
  has `"jsxImportSource": "lurq"`. An npm package with the types only can come later from the same repository.
- Hot reload in development: a file watcher recompiles the changed module and re-renders. First version: the JS tree
  is mounted again (state lost). Later: a component keeps its signals when its `create` makes the same list of them.

## 4. JS components in a Rust app

The first use is not an app in JS but an app in Rust with some of its components in JS: a settings page, a panel a
plugin adds, a screen that changes often. Nothing in the design asks for the whole app to be JS.

### 4.1 Starting the runtime

The app makes one runtime at start and installs it on the UI thread. Nothing in `lurq::App` changes for it.

```rust
fn main() {
  let mut app = App::new();
  lurq_js::Runtime::new()
    .modules("ui")                              // where the .tsx are: files in development, embedded in release
    .component::<SalesChart>("SalesChart")      // a Rust component JS may use as <SalesChart .. />
    .function("saveNote", save_note)            // a Rust function JS may call; async ones are promises
    .install(&mut app);

  let mut tree = Tree::new();
  tree.mount_root::<Main>(&mut app, ());
  WinitWindow::new(app, tree).with_title("Notes").run();
}
```

QuickJS starts when the first JS component is mounted, not at `install`, so an app that never shows one pays nothing
at start. All the JS components of an app share the runtime and its modules: a JS module's state (a store made at
the top of a module) is one for the whole app.

### 4.2 A JS component in a Rust tree

`lurq_js::Js` is a builder that stands in a tree as a component, as `ui::AudioPlayer` does (`IntoComponent`), so it is
placed with `.child(..)` and needs no `Ctx`:

```rust
lurq_js::Js::new("settings.tsx", "Settings")   // a module and the name it exports
  .key("settings")
  .prop("userId", self.user_id)                 // anything that converts into DynValue
  .signal("theme", self.theme.clone())          // a lurq signal: JS reads and sets the same one
  .on("saved", |note: DynValue| { .. })         // JS calls props.saved(note)
```

- Props are compared as a Rust component's are: the component renders again when one changed.
- A signal is passed as itself, not copied: Rust and JS see the same `Signal<String>`, and a change on either side
  renders whoever read it.
- A callback from Rust is a JS function in the props.
- Contexts a Rust app provides reach JS where the app said how: `Runtime::context::<Theme>("theme")` lets
  `ctx.useContext("theme")` read it.
- An exception draws the error box of §3.8 in place of that component only; the Rust app around it goes on.
- DevTools shows it in the Rust tree as a component named after the JS component.
- Hot reload in development re-renders the JS components whose modules changed, and nothing else.

A typed wrapper, so that Rust code does not write props by name, is a macro for later:

```rust
lurq_js::component!(Settings from "settings.tsx" { user_id: u64, theme: Signal<String>, saved: Fn(Note) });
// .child(Settings::new(42, theme.clone()).saved(|note| ..))
```

### 4.3 Rust components in JS

A Rust component the app registers (`Runtime::component::<SalesChart>("SalesChart")`) is an intrinsic like
`Column`: `<SalesChart data={rows} />`, its props converted from `DynValue` by a derive (`#[derive(lurq_js::FromJs)]`).
So a JS screen can hold the Rust components that are heavy or already written.

### 4.4 An app in JS alone

The same pieces with the Rust written for it:

```rust
fn main() {
  lurq_js::App::new("app/main.tsx").title("Counter").run();
}
```

`lurq_js::App` makes the `App`, the runtime, a `Tree` whose root is `Js::new("app/main.tsx", "default")`, and the
window. A `lurq-js` runner binary that runs a `.tsx` with no Rust at all can come later.

### 4.5 Rust functions, objects and classes in JS

An app gives JS what it wants JS to reach, on the `Runtime`, and JS imports it from the module `"app"`. There are
four kinds, and what tells them apart is whether JS gets a copy of the data or a reference to a living Rust value.

| Kind | Rust | JS gets | Use |
|---|---|---|---|
| Data | `#[derive(FromJs, IntoJs)]` | a plain object, copied each way | what is passed and returned |
| Function | `.function(name, f)` | a function | an action with no state of its own |
| Object | `.object(name, value)` with `#[lurq_js::methods]` | one living value with methods | a service: a database, an API client |
| Class | `.class::<T>(name)` with `#[lurq_js::class]` | a class JS makes instances of with `new` | many values JS creates and drops |

#### Data

```rust
#[derive(lurq_js::FromJs, lurq_js::IntoJs)]
struct Note { title: String, body: String, pinned: bool }
```

The conversions are built in for numbers, `bool`, `String`, `Option`, `Vec`, `HashMap<String, _>`, tuples, `Result`
(an `Err` thrown), lurq signals (passed as themselves, not copied, §3.3.3) and `DynValue`. A value that does not fit
(a field missing, a wrong type) is a `TypeError` naming the function and the field. The derive also writes the
type's TypeScript, for `app.d.ts`.

#### Functions

```rust
fn save_note(note: Note) -> Result<u64, DbError> { .. }

lurq_js::Runtime::new()
  .function("saveNote", save_note)
  .function("loadNotes", move || { let api = api.clone(); async move { api.notes().await } })
```

```tsx
import { saveNote, loadNotes } from "app"
const id = saveNote({ title: "Hi", body: "", pinned: false })
const notes = await loadNotes()
```

- A function or a closure whose arguments are `FromJs` and whose result is `IntoJs`. What it needs of the app (a
  database, a client, a signal) it captures.
- A synchronous one runs at once on the UI thread, so it must be quick; disk and network are async.
- An async one returns a promise. Its future runs on lurq's executor, as `ctx.future`'s does, or on Tokio when the
  app has given lurq a Tokio handle (then it must be `Send`, as every Tokio task). The promise is settled on the UI
  thread and its continuations run in the next drain of the job queue (§3.6).
- `Err` is thrown as an `Error` with the error's `Display` text (a rejected promise for an async one). A panic is
  caught (`catch_unwind`) and thrown in the same way; the app does not stop.
- A signal it sets renders whoever read it, in Rust or in JS.

#### Objects

One living Rust value with methods, made by the app and shared with it:

```rust
#[derive(Clone)]
struct Db { pool: Arc<Pool>, count: Signal<f64> }

#[lurq_js::methods]
impl Db {
  fn save(&self, note: Note) -> Result<u64, DbError> { .. }
  async fn search(&self, query: String) -> Vec<Note> { .. }
  #[get] fn count(&self) -> Signal<f64> { self.count.clone() }
}

lurq_js::Runtime::new().object("db", db.clone())
```

```tsx
import { db } from "app"
db.save({ title: "Hi", body: "", pinned: false })
const found = await db.search("hi")
<Text>{db.count.get()} notes</Text>
```

The runtime holds the value; the app keeps its own clone, so both see the same data. `#[get]` and `#[set]` make
properties; a property that returns a signal is reactive as any signal is.

#### Classes

A Rust type JS makes instances of:

```rust
#[lurq_js::class]
struct Recorder { path: PathBuf, file: Option<File> }

#[lurq_js::methods]
impl Recorder {
  #[constructor] fn new(path: String) -> Self { .. }
  fn start(&mut self) -> Result<(), IoError> { .. }
  fn stop(&mut self) { .. }
  #[get] fn recording(&self) -> bool { self.file.is_some() }
  #[static_method] fn formats() -> Vec<String> { .. }
}

lurq_js::Runtime::new().class::<Recorder>("Recorder")
```

```tsx
import { Recorder } from "app"
const take = new Recorder("take1.wav")
take.start()
console.log(take.recording, Recorder.formats())
```

- An instance lives in the QuickJS heap; when the collector frees it, the Rust value is dropped (`Drop` runs).
- An instance passed back to Rust is borrowed for the call (`&Recorder`, `&mut Recorder`) or kept (`JsRef<Recorder>`,
  a handle of §3.1). A `Recorder` a Rust function returns becomes an instance of the class.
- `&mut self` is checked as a `RefCell` is: calling into an object that is already borrowed (a method that calls back
  into JS that calls the same object) throws, and is never undefined behaviour.
- An instance does not need `Send`: it lives on the UI thread.

#### Async methods

A method cannot hold `&self` across an `await` while the value belongs to JS. An `async fn` method is given a clone of
the value, so a type with async methods derives `Clone` and keeps what it shares in an `Arc`, as `Db` does; the macro
says so at compile time when it does not.

#### Why lurq's own macros

`#[lurq_js::class]` and `#[lurq_js::methods]` expand to `rquickjs`'s classes, but an app does not name `rquickjs`:
`lurq_js` can move to another version (or another engine, §6) without breaking apps, the same macros write the types
of `app.d.ts`, and they know lurq's signals and `DynValue`.

#### Typings

`Runtime::write_types("ui/app.d.ts")` (run in development, or from `build.rs`) writes the declarations of the module
`"app"`: every function, object, class and data type above, from what the derives and macros recorded. An app's
`tsconfig.json` includes it, so `saveNote` and `db.search` are checked as TypeScript.

### 4.6 Registering at run time, and plugins

Decided by Ivan on 2026-12-14: all of it, with isolation. What §4.1 and §4.5 register before `install` can also be
registered and removed while the app runs, from Rust or from JS, and code loaded while the app runs (a plugin) is
isolated from the app and from other plugins.

#### The handle

`install` returns a `JsRuntimeHandle`: `Clone + Send + Sync`, kept wherever the app likes (a plugin manager, a
service). Everything `Runtime`'s builder does, the handle does at any time:

```rust
let js = runtime.install(&mut app);
// later, from any thread
js.component::<SalesChart>("SalesChart");
js.object("db", db);
js.unregister("SalesChart");
```

A call from another thread is queued, applied on the UI thread at its next turn, and wakes the event loop.

#### The registry

Every name the app and its plugins register is in one registry: components (Rust and JS), functions, objects,
classes. The registry is a lurq signal, so what reads it renders again when a name comes or goes.

- **Static use** is unchanged: `import { SalesChart } from "app"` for what is registered when the module loads. A
  module importing a name that is not registered fails to load, with the name in the error.
- **Dynamic use** looks the name up at render time:

  ```tsx
  import { Dynamic, registry } from "lurq"

  <Dynamic name="SalesChart" data={rows} fallback={<Text>Loading…</Text>} />
  const Chart = registry.component("SalesChart")    // undefined while it is not registered; reactive
  registry.list("toolbar.button")                    // every component registered at that point, in order
  ```

- From Rust, `lurq_js::Js::named("notes.panel")` is the same lookup: a JS or Rust component by its registered name,
  with `.fallback(..)`.
- JS registers its own components, so that Rust and other JS find them by name and not by module path:
  `register("notes.panel", NotesPanel)`.
- **Names** are dotted. Each name has one owner (the app, or one plugin), and only its owner replaces or removes it.
  An **extension point** is a name the app opens to many owners (`js.extension_point("toolbar.button")`): each
  plugin adds to it, `registry.list` returns all of them, and a plugin's entries leave with the plugin.
- **Removing** a component unmounts its instances (their `onUnmounted` runs, their handles are freed) and their
  `<Dynamic>` / `Js::named` show their fallback. Removing a function, object or class makes what JS still holds of it
  dead: calling it throws `Error("db was removed")`; it is not kept alive by JS holding it.

#### Loading code at run time

```rust
let notes = js.load("plugins/notes.tsx")?;                    // a file, compiled by oxc as any module
let other = js.load_source("acme.chart", source_text)?;      // code from anywhere, by an id
js.unload(&notes);                                           // or notes.unload()
```

A loaded module runs once; what it registers is owned by it. Unloading it removes everything it registered (as
above), stops its timers and effects, cancels its futures, and frees its handles; a debug build asserts the count is
back where it was. Hot reload (§3.9) is an unload and a load of the changed module.

#### Isolation

Code the app loads at run time is a **plugin**, and a plugin is isolated:

```rust
js.load_with(
  "plugins/acme.tsx",
  Plugin::new("acme")
    .grant_object("db")                    // what of "app" it may import; nothing else is there
    .grant_function("saveNote")
    .grant_extension_point("toolbar.button")
    .fetch(["api.acme.com"])               // hosts it may fetch; no fetch by default
    .memory_limit(16 << 20)
    .time_limit(Duration::from_millis(50)), // per call into it: a render, a handler, a timer
)?;
```

- **Its own QuickJS runtime.** QuickJS limits memory and interrupts code per runtime, not per context, so a plugin
  with limits gets a runtime of its own (what one costs is measured
  in the spike). Its globals, its modules and its heap are its own:
  it cannot see the app's JS or another plugin's. The app's own modules share the main runtime (§3.1).
- **What crosses** between a plugin and the rest is what crosses any boundary in this design: data copied as
  `DynValue`, lurq signals (Rust values, shared as they are), components by name through the registry, and Rust
  functions and objects the app granted. No JS object of one runtime reaches another.
- **What it sees of `"app"`** is what it was granted, and `"lurq"` (UI, `ctx`, timers). Not granted: `fetch` beyond
  its hosts, the registry outside its own names (`acme.*`) and the extension points granted to it, the app's
  contexts unless granted (`grant_context("theme")`).
- **Limits.** Past its memory limit an allocation fails and throws in the plugin. Past its time limit the interrupt
  handler stops the call. Either way, and on any exception, its components draw the error box of §3.8 in their place,
  the app goes on, and the app hears it (`js.on_plugin_error(|plugin, error| ..)`) and may unload it.
- **What isolation does not cover.** A Rust function or object the app grants runs with the app's rights; granting
  it is the app's choice. A plugin's components draw where the app mounts them, and can draw anything there. Where
  plugin code comes from, and whether it is signed, is the app's to decide.

A module the app loads at run time with `js.load` and no `Plugin` is trusted: it runs in the main runtime and sees
what the app's own modules see.

## 5. What is not in the first version

React's hooks and APIs (they are not the model, §1), DOM APIs and CSS (there is no DOM: layout is lurq's `Row` /
`Column` / `Stack` and its modifiers), class components, Suspense, concurrent rendering, server components, portals
(lurq's overlays and modals take their place, bound in a later stage), `node_modules` and npm packages that need the
DOM or Node.

## 6. Platforms

- Windows and macOS: QuickJS is C compiled by `rquickjs-sys` with `cc`; nothing else to install.
- iOS: QuickJS interprets and has no JIT, which the App Store allows. `rquickjs-sys` ships no bindings for
  `aarch64-apple-ios`; its `bindgen` feature makes them with the libclang Xcode has, or the `aarch64-apple-darwin`
  ones are used (they are the same as `x86_64-apple-darwin`'s, so Apple's 64-bit targets share them). To be checked on
  a Mac (§9).
- Linux: it has to build (for publishing and docs.rs), nothing more.
- Web: a page already has a JavaScript engine. Not in the first version. Later the same `"lurq"` module can be served
  by the browser's engine through `wasm-bindgen` over the dynamic API of §3.2. (Correction from the spike:
  `rquickjs-sys` 0.15 does ship bindings and a C shim for `wasm32-unknown-unknown`, so QuickJS in the page is
  possible too, if one engine everywhere is ever worth a second engine in the page.)

## 7. Stages

Each stage ends merged into `feat/js` with its tests; the branch is merged to `master` and released when stage 5
works.

0. **Spike** (done on 2026-12-14, but for iOS: §9). `rquickjs` with and without `parallel` against lurq's
   `Send` bounds; a `Signal<JsValue>` of handles; oxc compiling TSX with the automatic runtime and a source map;
   QuickJS built for iOS; the size a release binary gains with and without oxc; what a second runtime costs in
   memory, and a memory limit and an interrupt handler stopping a runaway loop (§4.6). Decide §3.1 and the
   `rquickjs` features.
1. **Crate and runtime** (done on 2026-12-14, §10). `crates/lurq_js` in the workspace (`default-members` leaves it out
   so other runs do not build QuickJS), `Runtime` and `install`, the runtime on the UI thread started by the first JS
   component, the handle table, the module loader, oxc on load, `console`, and `Js::new(..)` in a Rust tree. A Rust app
   with a `.tsx` returning `<Text>Hello</Text>` among its components draws it.
2. **Dynamic builder API in lurq** (done on 2026-12-14, §11). `DynValue`, `set_dynamic`, the intrinsic registry, written
   by hand for the core: `Row`, `Column`, `Stack`, `Text`, `Rect`, `Spacer`, the scroll views, some 40 modifiers (size,
   padding, spacing, background, border, corner radius, flex, align, opacity, cursor, hover/active/focus styles) and the
   pointer and key events.
3. **Components and `ctx`** (done on 2026-12-14, §12). `JsComponent` with both forms, `JsProps` and its comparison,
   keys, fragments, children; `signal` (the four kinds), `memo`, `onEffect` with cleanup, `watch`, `createRef`,
   `elementRef`, lifecycle, context; state methods throwing outside `create`; handles freed on unmount. From Rust:
   `Js::prop`, `Js::signal` (one signal read and set on both sides), `Js::on`, `Runtime::context`.
4. **Inputs and the design system** (done on 2026-12-14, §13). `TextInput`, `Checkbox`, `Slider`, `Select` on signals
   and on `value` / `onChange`; the `ui` components the gallery shows, starting with Button, Input, Field, Checkbox,
   Switch, Select, Card.
5. **Async, errors and what an app gives JS** (done on 2026-12-14, but for the release: §14). `createTimeout`,
   `createInterval`, `future`, `futureAction`, `stream`, the timer globals, promises, `fetch`,
   `requestAnimationFrame`, error boxes with `.tsx` lines, `ErrorBoundary`, `Runtime::component` (§4.3),
   `Runtime::function`, `object` and `class` with their derives and macros and `app.d.ts` (§4.5), `lurq_js::App`
   (§4.4). Two examples in `crates/lurq_js/examples`: a Rust app with a JS panel sharing a signal and a `Db` object
   with its Rust side, and a todo list with a fetch in JS alone, written in both forms. First release.
   Then, in the same branch (decisions.md, 2026-12-14): **pictures, videos and sounds** (done on 2026-12-14, §15).
6. **Registry and plugins** (done on 2026-12-15, §16). `JsRuntimeHandle` and registering from any thread, the reactive registry, `Dynamic`,
   `registry.component` / `list`, `Js::named`, JS `register`, owners and extension points, `load`, `load_source`,
   `unload` with everything a module left freed, plugins in their own runtimes with grants, memory and time limits
   and `on_plugin_error` (§4.6). An example: a Rust app with a toolbar extension point and two plugins, one of them
   looping forever and being stopped.
7. **Generated coverage** (done on 2026-12-15, §17). The dynamic table generated from the builder macro for every modifier and every `ui`
   component; `lurq.d.ts` generated and checked by `tsc --noEmit` on the examples in CI.
8. **Development comfort** (done on 2026-12-15, §18). Hot reload, DevTools names, build-time bytecode for release, a docs page
   (`docs/src/content/docs/javascript.md`).
9. **Later.** The typed wrapper `lurq_js::component!` (§4.2), signals kept across hot reload, router / query / form
   bindings, overlays and modals, the `lurq-js` runner, the web through the browser's engine.

Checks along the way: unit tests of the bridge (descriptor to element, prop comparison, the signal kinds, state methods
outside `create`, owners of names), tree tests with lurq's test harness driving clicks and typing into JS components in
both forms inside a Rust tree, the handle count after unmounting and after unloading a module, a plugin reaching nothing
it was not granted, and a benchmark of a 1000-row list rendered from JS against the same list in Rust.

## 8. Open questions

- One main runtime per `App` (windows share module state) or one per `Tree`. The plan says per `App`.
- Whether a plugin without limits (`Plugin::new` with no memory or time limit) still gets a runtime of its own, or a
  context in the main runtime (cheaper, globals still apart, but one heap and no limits). The plan says its own
  runtime, so that a plugin is always one thing to unload and to account for.
- Styles as flat props (`<Column padding={12} background="#fff">`, as lurq's builders are) or also a `style={{..}}`
  object as React Native has. The plan says flat props only; `hoveredStyle` / `activeStyle` / `focusedStyle` take
  objects.
- Prop names: lurq's snake_case modifiers in camelCase (`corner_radius` → `cornerRadius`). The plan says so, as for
  `ctx`'s methods.
- What an app gives JS is imported from the module `"app"` (§4.5), or set as globals with no import. The plan says
  the module: an import says where a name comes from, and the typings attach to it.
- Android was taken into lurq on 2026-12-23 ([mobile-decisions.md](mobile-decisions.md)); nothing here is for it
  yet.

## 9. Stage 0: the spike

Branch `spike/js` (`c6237075`), crate `crates/lurq_js_spike`, run on Windows with Rust 1.98.1, 2026-12-14. Throwaway:
nothing of it is merged; what it settled is above.

**A JS component in a Rust tree works as §2 and §3 say.** A `.tsx` with a closure-form component is compiled by oxc,
loaded in QuickJS, and placed by a Rust component with `Element::component::<JsComponent>` beside a Rust `Text`. In a
headless tree (`tests/tree.rs`): it draws; a click calls the JS handler through a handle, which updates a
`ctx.signal` that is a lurq `Signal<f64>`, and only the component that owns it renders again; its child, given equal
props (a new object each render, compared shallowly), is not rendered again; `ctx.signal` called in a render throws
with the line; after the tree is replaced, every handle is freed (10 were live while two components were mounted).

**`Send`.** Settled in §3.1: handles in a thread-local table, no `parallel`, a free queue per runtime. Running two
tests at once (two threads, two runtimes) caught a queue shared by the process freeing the other runtime's handles.

**oxc** compiles TSX with the automatic runtime importing from `"lurq/jsx-runtime"`, strips types (`import { type
Ctx }` included), and writes a source map. 32 lines: 1.0 ms the first time, 17 µs after (release). A stack in QuickJS
names the line of the compiled JS, not of the `.tsx`: mapping it back through the source map is work for §3.8.

**Sizes** (release, Windows, an example that prints its arguments as the base): QuickJS-ng adds 1.03 MiB; oxc adds
2.79 MiB more. Hence the `compiler` feature off in release and bytecode instead (§3.7). The 32-line module is 1,058
bytes of JS and 2,789 of bytecode (with its line tables).

**Bytecode** written at build time loads and runs in a runtime with no compiler (`tests/bytecode.rs`). It is `unsafe`
to load and tied to the engine's version: the app's own modules only (§3.7).

**What a runtime costs and its limits** (`tests/limits.rs`): a runtime alone is 30 KiB of QuickJS's heap, with a full
context 106 KiB, with a thousand small objects 318 KiB, so a runtime per plugin is cheap. A memory limit of 4 MiB
throws `out of memory` inside the runaway code and the runtime is usable after. An interrupt handler with a deadline
per call stopped `while (true) {}` after 50 ms with `interrupted`, and the next call ran. Two runtimes see nothing of
each other's globals.

**The engine** is QuickJS-ng 0.18 (what `rquickjs-sys` 0.15 vendors), not Bellard's QuickJS.

**Found in lurq.** `Element` has none of the shared modifiers but `id` and `class` (`.on_click` is on the typed
builders only), so the bridge cannot set them on an element whose type it does not know: `set_dynamic` (§3.2) is
needed from the first intrinsic. And `lurq` built with `default-features = false` compiles with 23 dead-code
warnings.

**Not done here.** iOS: to build on a Mac, `cargo build -p lurq_js_spike --target aarch64-apple-ios --features
rquickjs/bindgen` on `spike/js`, and see that the bundled `aarch64-apple-darwin` bindings would do as well.

## 10. Stage 1: the crate and the runtime

Built on `feat/js`, 2026-12-14: `crates/lurq_js`, with `cargo test -p lurq_js` (11 tests with the compiler, 8 without
it) and `cargo run -p lurq_js --example hello`, a window with a Rust line and a TSX component under it.

- `Runtime::new().modules(dir).module(name, source).console(sink).install(&mut app)`. QuickJS starts with the first
  JS component (`lurq_js::started()`); installing again replaces the runtime.
- `Js::new(module, export).key(..)` is an `IntoComponent`, placed with `.child(..)`; its component is `JsComponent`.
  The closure form and a function that returns a tree both work; `ctx` and props are empty objects until stage 3.
- Modules: lurq's two (`"lurq"`, `"lurq/jsx-runtime"`), the app's embedded ones, and files from its folder; relative
  imports, names from the folder, extensions and `index` found, nothing out of the folder. `.ts`, `.tsx`, `.jsx`
  compiled by oxc; without the `compiler` feature they say they need it.
- `console.log/info/warn/error/debug` to the app's sink, or to `tracing` under `lurq_js`.
- What goes wrong (a module that does not load, a syntax error with its `file:line:column`, an export that is not a
  function, a throw with its stack, no runtime installed) is drawn in the component's place in red, and logged; the
  rest of the app goes on. Stage 5 makes it the error box of §3.8.
- `JSX` knows `<Text>` alone until stage 2 brings the dynamic builder API.
- Handles are freed when components unmount (`lurq_js::live_handles()` back to 0).

Found while building it:

- A component an element declares (`Element::component`, so `Js` too) is mounted by the render of the component it
  is found in. A tree set with `Tree::set_root` has none, and shows nothing there: lurq says so in its log, and `Js`'s
  documentation now does too.
- The workspace has `default-members` without `lurq_js`, so `cargo build` and `cargo test` at the root, on the
  nightly the main checkout uses (1.92), do not build QuickJS or oxc. `lurq_js` is built with a toolchain of 1.98 or
  later (`cargo +stable`, 1.99 here).
- `publish = false` and version 0.1.0 until its first release (stage 5), when it is versioned with lurq and added to
  `publish-crates.yml`.
- `install` takes the `App` it serves and does not use it yet: waking the event loop for timers and promises (stage
  5) is what it is for.

## 11. Stage 2: lurq's dynamic builder API

Built on `feat/js`, 2026-12-14. In `lurq`, behind the feature `dynamic` and `#[doc(hidden)]`, the module
`lurq::dynamic` (`crates/lurq/tests/dynamic_tests.rs`, 9 tests); `lurq_js` builds every element through it
(`crates/lurq_js/tests/elements.rs`, 7 tests, with the 11 of stage 1 and the example, which now has a square with a
hover look and a click handler).

- `DynValue` (null, bool, number, string, list, map, callback, element), `DynCallback`, `DynError`, `DynProps`, `Arg`
  (a value with its property's name, read as what the property takes).
- `Element::set_dynamic(name, value)`: 50 modifiers, each written once as its name, its `DynType`, a line of
  documentation and what applies it; the table `modifiers()` and the match that applies come from the same lines.
  Size and flex, padding (a number, `[vertical, horizontal]`, `[top, right, bottom, left]`, a map of sides), offset,
  background, foreground, opacity, corner radius, border, blur, clip, cursor, the looks of hovered, pressed,
  focused, focus-visible and disabled, disabled, focusable, tab index, id and classes, and the handlers of click,
  double click, mouse down, up, move, enter and leave, key down and up, focus and blur.
- `build(name, props, children)` and `intrinsics()`: `Row`, `Column` (spacing, align items, justify, wrap), `Stack`
  (stack align), `Text` (text, variant, text align, color, nowrap, max lines, selectable), `Rect`, `Spacer` and the
  three scroll views, each with its own properties and what children it takes.
- An error names the property, what it takes and what it was given: `padding takes a number, [vertical, horizontal],
  [top, right, bottom, left] or a map of sides, not "wide"`; `Row has no property colour`.
- An event is given to a callback as a map (`x`, `y`, `button`, the modifier keys, `from_keyboard`, `pointer`; `key`,
  `code` for keys); the callback's answer prevents or stops it (`prevent_default`, `stop_propagation`).

In `lurq_js`:

- Names are lurq's in snake case in `lurq::dynamic`, and the bridge renames: props and map keys from camel case
  (`cornerRadius`, `hoveredStyle={{ cornerRadius: 4 }}`), the values of a property that takes one of some names
  (`justify="spaceBetween"`, `cursor="notAllowed"`, found from the property's `DynType`), and the event's fields back
  (`event.fromKeyboard`). An event has `preventDefault()` and `stopPropagation()` as a browser's.
- The module `"lurq"` is written from `intrinsics()`, so a new intrinsic is importable with no change in `lurq_js`.
- Fragments, lists (`items.map(..)`), `null`, `false` and `{cond && <X />}` children, `key` on an intrinsic.
- A handler that throws is logged and the app goes on.

Found while building it:

- `Element` has no modifiers but `id`, `class` and `key`, as the spike found; `set_dynamic` reaches them through
  the crate-private `NodeUpdate` on the element's node, which is why the dynamic API lives in `lurq`.
- In a tree, the key down of Tab reaches the element the focus moves to (its `on_key_down` hears `Tab`). A browser
  gives it to the element the focus leaves. Noted, not changed: it is lurq's focus, not the binding's.

Not in this stage, as planned: the table generated from the builders' macro and the `ui` components (stage 6),
signals as `DynValue` (stage 3), a theme's palette colors by name, gradients, shadows, transitions.

## 12. Stage 3: components and `ctx`

Built on `feat/js`, 2026-12-14 (`crates/lurq_js/tests/components.rs`, 13 tests).

- Both forms (§3.3.1, §3.3.2) and a function that returns a tree are one `JsComponent`: lurq_js's own JS
  (`js/internals.js`) makes the instance, and Rust calls its `render`, `mounted`, `unmounted` and `afterLayout`.
  `component({ create, render, onMounted, onUnmounted, afterLayout, name })` and `createContext(default)` are in the
  module `"lurq"`.
- `ctx.signal` makes a lurq signal of the kind its initial value is (number, string, boolean, or a JS value; `{ kind:
  "value" }` asks for the last), as a JS object of a class (`Signal`) with `get`, `getUntracked`, `set`, `update`. A
  number signal set to a string throws. `update` may change an object in place and return nothing.
- `ctx.memo`, `ctx.onEffect` (its returned function is its cleanup, run before the next run and on unmount),
  `ctx.watch`, `ctx.createRef`, `ctx.provide` / `ctx.useContext` with `createContext`, `ctx.onMounted`,
  `ctx.onUnmounted`, `ctx.afterLayout`. Called outside `create`, a state method throws with its name.
- Components inside components in JSX, with keys (state follows a key when the list reorders) and `props.children`.
  A child renders again only when its props are not shallowly equal (`Object.is` on each); the test counts renders.
- From Rust: `Js::prop(name, value)` (numbers, strings, lists, maps: `Prop`), `Js::signal(name, signal)` (the same
  `Signal<f64 | String | bool>` read and set on both sides), `Js::on(name, f)` (JS calls Rust with one value, its keys
  in snake case), `Runtime::context::<T>(name, to_prop)` for `ctx.useContext("name")`.
- The engine is entered again from inside itself (JS → Rust → JS: an effect run by a signal JS set, a memo computed
  in `create`, a props comparison): the inner entry runs in the context already entered, with `Ctx::from_raw`, as
  QuickJS's lock is not reentrant.

Found while building it:

- **A bug in lurq, fixed:** `Effect::drop` set `alive` to false and kept its subscriptions, which its rerun holds. An
  effect whose closure holds a signal it reads (`let s = signal.clone(); on_effect(move || s.get())`) was never freed:
  the signal holds the rerun as a watcher, the rerun the closure, the closure the signal. Every unmounted component
  with such an effect leaked it and what it captured. `Effect::drop` now unsubscribes, and a run during which the
  effect is dropped subscribes to nothing again (the test
  `a_dropped_effect_frees_its_closure_even_when_it_holds_the_signal_it_reads` in `tests/reactivity/effect.rs`).
- Freeing a handle can free others (a JS object holding a Rust signal of a JS value): the queue is emptied until
  nothing is left, and `live_handles()` runs QuickJS's collector, which alone frees JS cycles.
- Effects, memos and watches run where the signal is set (lurq runs them on the notifying thread). A JS one whose
  signal is set off the UI thread finds no JS there: it is skipped and logged. Stage 5, which wakes the event loop,
  is where they move to the UI thread.

Moved to stage 4: `ctx.elementRef()` and focus, which go with the inputs.

## 13. Stage 4: controls and the design system

Built on `feat/js`, 2026-12-14 (`crates/lurq_js/tests/controls.rs`, 9 tests; the example is now a card with a field,
an input, a checkbox and a button).

- In `lurq::dynamic`: `DynValue::Signal` (a lurq signal of a number, a string or a boolean, shared) and
  `DynValue::Ref` (an element ref); `DynType::Value`, `Ref`, `Options`; handlers called with a control's new value
  (`EventKind::Value`); the modifier `ref_element`.
- Intrinsics: the engine's `TextInput`, and `lurq::ui`'s `Button`, `Input`, `Field`, `Checkbox`, `Switch`, `Slider`,
  `Select` and `Card` (`dynamic/controls.rs`), each with its own properties and an `id` of the control itself (what
  is pressed and typed in, as `ui::Input::id` is).
- A control takes a value with `onChange`, or a signal it is bound to: `<Checkbox checked={agreed}>` binds,
  `<Switch on={wifi.get()} onChange={..}>` is controlled. `Input` and `TextInput` are bound to a signal of a string
  alone in lurq, so the module `"lurq"` exports them as components of `js/lurq.js` that take a signal, `value` with
  `onChange` (controlled: what `onChange` does to the value is what the input shows, `toUpperCase` included), or
  `defaultValue`. A slider is held as a value whose change sets the signal (lurq's binds to `i32` or `f32`; JS
  numbers are `f64`). A select's values are strings, its options strings or `{ value, label }`.
- `ctx.elementRef()`, given as `ref={..}`: `bounds()`, `focused()`, `focus()`, `focusVisible()` from a handler, on
  lurq's `FocusHandle`.
- A JS `Input` edits a Rust `Signal<String>` given with `Js::signal`.

Changed from the plan: the engine's `Checkbox`, `Slider` and `Select` are not bound. The design system's are what an
app uses (the engine's styled ones are deprecated for them, design/decisions.md 2026-11-17), so the names
`Checkbox`, `Slider` and `Select` are `ui`'s.

Found while building it: a `ui::Field` shows its error in its description's place, by design; `ui::Input::name` is
behind the feature `form`, and the binding does not offer it yet.

## 14. Stage 5: async, errors and what an app gives JS

Built on `feat/js`, 2026-12-14 (`crates/lurq_js/tests/async.rs` 11 tests, `errors.rs` 4, `app.rs` 6, `examples.rs` 3;
the crate's suite is 68 tests and 5 doctests). A new crate, `crates/lurq_js_macros`, holds the derives and attributes.

- **Later.** `setTimeout`, `setInterval`, their `clear*`, `requestAnimationFrame` and `cancelAnimationFrame` are
  globals; `queueMicrotask`, `Promise` and `performance.now` are QuickJS's own. lurq's timers and frame callbacks
  belong to components, so the runtime's are driven through a pump: a timeout and a frame callback each JS component
  placed from Rust makes in its `create`, armed for the earliest timer (`lurq::dynamic::arm` and `timer_now`, on
  lurq's timer clock, so a test drives them as it drives a component's). The job queue is drained after every turn;
  a job that throws stops nothing after it. A promise rejected that nothing handled by the end of the drain is logged.
- **`ctx`.** `createTimeout`, `createInterval` (lurq's, started with `start()`), `onFrame` (lurq's `on_frame`), and in
  JS on `ctx.signal` and `onEffect`: `future(factory)` (the signals it reads before its first `await` run it again),
  `futureAction(f)` with `run(..)`, and `stream(factory)` over an async iterator. Their state is lurq's
  `FutureState`: `{ status, data, error }`, `data` the last value that succeeded. A late result of an older run is
  dropped, and nothing is set after unmount.
- **`fetch`** (feature `fetch`, ureq as lurq's `http`): a request on a thread of its own, the promise settled on the UI
  thread through the scheduler's inbox. `Response` with `ok`, `status`, `statusText`, `headers.get`, `text()`,
  `json()`; text bodies only as first built, bytes too since §14.1.
- **Errors.** oxc writes a source map; a stack's `(module:line:column)` is put back at the `.tsx`'s. A component that
  throws in `create` or a render draws the error box (where, what, the stack) in its place. `<ErrorBoundary
  fallback={(error, reset) => ..}>` (a component of `js/lurq.js` over `ctx.catchErrors`) takes what is thrown below it
  in a `create` or a render instead. What a handler, an effect or a timer throws is logged.
- **What an app gives JS**, imported from the module `"app"`: `Runtime::function(name, f)` (a closure or function of
  up to six `FromJs` arguments returning an `IntoJs`, a `Result`, or a future of one: a promise), `object(name,
  value)` and `class::<T>(name)` with `#[lurq_js::methods]` (`&self`, `&mut self`, async with a clone, `#[get]`,
  `#[set]`, `#[static_method]`, `#[constructor]`, `#[js(skip)]`) and `#[lurq_js::class]`, `component::<C>(name)` (a
  Rust component placed as `<Name ..props />`, its props by `FromJs`). `#[derive(FromJs, IntoJs)]` for structs with
  named fields (keys in camelCase) and enums of unit variants (strings). Data goes through `Prop`; a signal passes as
  itself, a JS function as a `Callback`. An argument that does not fit is a `TypeError` with its path (`shout:
  argument 1: mood: expected "calm" or "inAHurry", got "angry"`); `Err` is thrown with its text; a panic is thrown
  and the app goes on; calling into a value that is in use throws (`RefCell`). An instance's value is dropped when
  JS's collector frees it.
- **`app.d.ts`.** `Runtime::types()` and `write_types(path)` write the module `"app"`: the derived types, functions
  (arguments named `arg1`..), objects, classes and components.
- **`lurq_js::App`** (feature `app`, on by default): `App::new("app/main.tsx").title(..).size(..).runtime(..).run()`.
- Examples: `notes` (a Rust app with a TSX panel: a shared filter signal and a `Db` object, its `app.d.ts` written at
  start) and `todos` (JS alone, `fetch` of its first items, a component in each form). Run for 8 s each: no panic,
  `todos` logged `loaded 5 todos`. `tests/examples.rs` draws their modules without a window.

Changed from the plan, as the stage was first built (§14.1 fixes all but the last):

- A Rust future JS awaits ran on `lurq_js`'s own executor on the UI thread, never on Tokio.
- The runtime's timers waited for a JS component placed from Rust to be mounted (a pump of its `create`).
- What a handler, an effect or a timer threw was logged, not drawn.
- A class instance did not pass between Rust and JS (an argument `&Recorder`, a `Recorder` returned).
- A component's type in `app.d.ts` is `(props: Props) => unknown` until the JSX types of stage 7.

### 14.1 The deviations fixed

Built on `feat/js`, 2026-12-14, on Ivan's word to fix them rather than document them (decisions.md). The crate's
suite is 72 tests and 6 doctests with `fetch` and `tokio`; lurq's `dynamic_tests` gain one.

- **Timers without a mounted component.** lurq has a thread's own timeout and frame callback beside a component's
  and a window's: `lurq::dynamic::thread_timeout(f)` and `thread_frame(f)` (`app/ctx/thread_work.rs`). Every tree of
  the thread ticks the timeouts and counts them in its next timer; the frame callbacks run in the frames of the
  thread's first living tree; either, started from another thread, wakes the thread's loops (each tree notes its
  loop, as it does for media). The runtime's scheduler runs on one of each, made with the engine, so `setTimeout`,
  `setInterval`, `requestAnimationFrame` and what Rust futures and other threads settle run whether or not a JS
  component is mounted. The pump is gone.
- **Errors of what runs later, in place.** Each JS component has an owner (`owner.rs`): the component whose
  `create`, render, handler, effect or timer is running when JS makes a function lurq calls later, or sets a timer
  or a frame. What a handler, an effect, a memo, a watch, a timer or a frame callback throws is logged with its
  component; in a development build (`debug_assertions`) it goes to the `ErrorBoundary` above, or the component draws
  the error box in its place, as what a render throws does (§3.8). A promise's continuation belongs to no component.
- **Instances between Rust and JS.** `Prop::Instance(JsInstance)` is a handle to the JS value, so `Prop` stays `Send`.
  A function or a method takes `&T` or `&mut T` of a type given as a class or an object, borrowed for the call (a
  `RefCell`'s borrow: the same instance as `&mut self` and an argument throws "in use"), or keeps `JsRef<T>`
  (`with`, `with_mut`, `new`, `Send` and `Sync`, reached on the UI thread). A `#[lurq_js::class]` type returned to JS
  is an instance of its class (`#[class]` writes its `IntoJs`); a `JsRef` returned is the same JS value. Arguments
  go through a `JsArg` trait with a marker for each kind (taken, shared, exclusive), so a closure `|a: &Take, b:
  &Take|` is a function as `|note: Note|` is. `app.d.ts` names the class (`longest(arg1: Take, ...)`).
- **Futures on Tokio** (feature `tokio`). `Runtime::tokio(handle)` and `lurq_js::App::tokio` (which also gives lurq
  the handle). A function returns `lurq_js::on_tokio(future)`, an async method is marked `#[on_tokio]`: the future,
  `Send`, runs on that runtime (or the one the UI thread is in); its output is made into JS on the UI thread, a
  panic rejects the promise. Other futures stay on the UI thread's executor and need no `Send`.
- **`fetch` with bytes.** A request's body is a string (sent in UTF-8, with `Content-Type: text/plain;charset=UTF-8`
  unless the headers say one), an `ArrayBuffer` or a typed array's view. A response's body is bytes:
  `arrayBuffer()`, `bytes()` (a `Uint8Array`), and `text()` and `json()` read in UTF-8 in Rust (QuickJS has no
  `TextDecoder`), a byte that is not UTF-8 a replacement character. Still read whole: no streams.

Not done in this stage: the first release. It waits for Ivan's merge of `feat/js` into `master`; `lurq_js` and
`lurq_js_macros` are `publish = false` until then.

## 15. Pictures, videos and sounds

Built on `feat/js`, 2026-12-14, before stage 6 and in the same branch: a feature is not shipped half done
(decisions.md). `crates/lurq_js/tests/media.rs` has 8 tests (2 of them with `media`, 1 with `fetch`).

- **In lurq's dynamic API.** `DynValue::Source(resources::Source)`, `DynType::Source` and `Arg::source` (a source
  the binding made, an address, or a path as it is); `EventKind::Media` (`duration`, `width`, `height`, `sound`)
  and `EventKind::Failure` (`kind` in snake case, `message` in English, `status` for a server's answer). Four
  intrinsics (`dynamic/media.rs`): `Picture` (`src`, `id`, `label`, `decorative`, `width`, `height`,
  `aspect_ratio`, `fit`, `shape`, `bare`, `caption`, `lightbox`, `on_load`, `on_error`), `VideoPlayer` and `Video`
  (the same player, its controls off unless said), and `AudioPlayer` (`variant`). A player takes `src`, `playing`
  and `muted` (a boolean held with `on_playing_change` / `on_muted_change`, or a signal it sets), `looped`, `title`,
  `description`, `on_load`, `on_started`, `on_ended`, `on_error`; a video `controls` and `aspect`. Without the
  feature `media`, a player given `src` is an error that says so.
- **What JS names a source by** (`convert.rs`, for a property of type `Source`): an address; `{ url, headers }`; a
  path, from the module folder, or from the app's resources with none; a `Uint8Array` (its view alone) or an
  `ArrayBuffer`; a file imported as a module. Anything else is an error naming what a source is.
- **Files as modules** (`modules.rs`). A module whose extension is a picture's, a video's or a sound's (24 of them)
  is `export default` of an object marked `Symbol.for("lurq.asset")` with its name; it is found as any module is,
  so a missing file fails the import with the error box naming it. `Runtime::asset(name, bytes)` gives a file built
  into the app (`include_bytes!`) under a name, for an import or a path.
- **Features of `lurq_js`:** `image` (on by default, lurq's `image`), `svg` (lurq's `canvas`), `media` (lurq's
  `media`).
- The `notes` example shows a picture imported from its module folder (`accent.png`).

Found while building it: lurq's key of an address does not take its headers, so two pictures of one address with
other headers share their pixels; the test names two addresses. A sound or a video at an address opens once the
loader read it; a test drives one given as bytes.

## 16. Stage 6: the registry, loading while the app runs, and plugins

Built on `feat/js`, 2026-12-14 and 15, the plan's defaults kept (Ivan, 2026-12-14: one runtime for the app, and a
plugin always in a runtime of its own). `crates/lurq_js/tests/registry.rs` has 11 tests (one with `fetch`), and
`tests/examples.rs` checks the `plugins` example's toolbar.

- **Engines by id.** A thread runs the app's engine (id 0, started when first needed) and one for each plugin. A
  `Handle` names its engine and is read there alone; `runtime::with` enters the engine JS runs in now (a stack of the
  entered), and what runs later (a handler, a timer, a promise settled, a component's render) enters its handle's.
  Each engine's scheduler has its own thread timeout and frame.
- **What the app gives, live** (`given::Gifts`). The list `Runtime` gave, changed while the app runs. The module
  `"app"` is resolved as `app@<version>` and made from the list when a module imports it, so a module sees what was
  given when it loaded, and one that imports a name taken away fails to load with the name. Each gift has a flag
  every function, method and constructor of it checks: what JS holds of a gift taken away throws `<name> was
  removed`.
- **The registry** (`registry.rs`): names with one owner each (the app, a module `load`ed, a plugin), and the
  extension points the app opens to many, their entries in order. A lurq signal says when it changed. A plugin
  registers under `<name>.` and in its granted points, and sees only those; another owner's name is refused with who
  owns it.
- **By name** (`named.rs`). `<Dynamic name fallback ..props>` in JSX and `Js::named(name)` in Rust are a Rust
  component that renders what is registered there now: a JS component of any engine (keyed by the registering, so a
  new one mounts anew) with its props copied as `Prop`s, or a Rust component the app gives; its fallback while
  nothing is. `registry.component(name)` is the JS function itself where it is of the same engine, and one component
  over `Dynamic` otherwise (the same one each time, so a render keeps it); `registry.list(point)` the same for each
  entry. Removing a name shows the fallback, which unmounts what was there (its `onUnmounted` runs).
- **`JsRuntimeHandle`**, answered by `Runtime::install`: `function`, `object`, `class`, `component`, `unregister`,
  `extension_point`, `on_plugin_error`, `load`, `load_source`, `load_with`, `load_source_with`, `unload`. On the UI
  thread it acts at once (a load answers its error); from another, it is queued on a thread timeout of the UI thread,
  which wakes its loop (a load's error is logged).
- **Loading.** A module loaded trusted runs in the app's engine under a name of its own (`notes.tsx?load=3`), so
  loading it again runs it again; what it registers while it runs is its, and goes with it. A plugin's engine starts
  with its own module folder (the file's) or its source, what it was granted of `"app"` (installed then, and when the
  app gives a granted name later), the registry's rules, `fetch` limited to its hosts (or none), the contexts granted,
  QuickJS's memory limit, and an interrupt handler that stops a call past its time limit (each entry into its engine
  sets the deadline).
- **Failures.** A plugin's component that throws, a call stopped by its time limit, an allocation past its memory, or
  a plugin that does not load is drawn as §3.8 says (the error box, or its `ErrorBoundary`) and told to
  `on_plugin_error` with the plugin's name, which may unload it; the app goes on.
- **Unloading.** What it registered goes, and a trusted module's timers; a plugin's scheduler is cleared at once and its engine dropped with its last
  mounted component (each engine counts its JS components), and with it every value, timer and future of it.
- **Found while building it:** lurq reused a JS component in place when another component function came to the same
  place (an extension point's list after one entry left), keeping the old instance. A JS component's element is now
  keyed by its function (an id `internals.js` keeps in a `WeakMap`), so another function there is mounted anew, as
  React does.
- Example `plugins`: a Rust app whose toolbar (JS, the app's own) lists `toolbar.button`; the `clock` plugin adds a
  button that saves into the app's `notes` and a face the app places with `Js::named("clock.face")`; the `spin` plugin
  adds a button that loops forever, its time limit stops the call, and `on_plugin_error` unloads it.

- **A trusted module's timers.** A timer or a frame JS sets while a module `load` ran is that module's, and so is one
  set by such a timer's callback (it runs as the module); unloading the module drops them with what it registered.

## 17. Stage 7: generated coverage and lurq.d.ts

Built on `feat/js`, 2026-12-15. Ivan, 2026-12-15: Node.js and `tsc` in CI ("Так, додавай").

- **The modifiers, generated.** `#[lurq_macros::dynamic_table]` on lurq's `NodeUpdate` writes the table a binding sets
  modifiers by and the match that applies them, from the trait's own methods: about 230 modifiers, where 51 were
  written by hand. A parameter is read by its type: `T` and `impl Into<T>` by `lurq::dynamic::FromDyn`, an `impl
  IntoXxxHandler` by `dynamic::handlers` (the event as a map, its answer what the event allows), more than one as a
  list. What is the engine's own (a child, a grid's cell, a table's columns, a scroll state) is
  `#[dynamic(skip = "why")]`; `corner_radius` and `class` keep what bindings already gave them
  (`#[dynamic(apply = .., ty = ..)]`).
- **The design system's components, generated.** `#[lurq_macros::dynamic_component]` on each of the 148 components'
  impl generates the element built by name: its props from `new`'s parameters and its setters, its children from
  `children` / `child` or the text `new` takes. `#[dynamic_builder]` reads a value of a builder from a map of its
  setters (a part's style, a menu's item, a chart's series); `#[derive(DynEnum)]` an enum by its variants' names, both
  ways. Whether a type has a conversion is found out where the code is compiled (`dynamic::probe`, method lookup that
  prefers `Probe<T>` where `T: FromDyn` to `&Probe<T>`): a setter whose types have none is left out until one is
  written, and comes in by itself then. `ui::dynamic_coverage()` says what is left out; a test fails where a setter
  is neither read nor skipped with its reason. Every setter is read but 15 skipped (a scroll state, a fetcher, a
  tokenizer: handles and closures of Rust's), and `BackToTop`, which follows a scroll state. The controls written by
  hand (`Button`, `Input`, `Field`, `Checkbox`, `Switch`, `Slider`, `Select`, `Card`) and the media (`Picture`,
  `VideoPlayer`, `AudioPlayer`) keep theirs.
- **What it took of lurq's dynamic API.** `FromDyn` for the values of lurq and its ui (lengths of the theme, icons,
  placements, gradients, shadows, transforms, transitions, animations, glass, text styles, dates, sources, pairs,
  ranges, lists of any of them); `ToDyn` for what components tell callbacks (enums, colors, text input, media,
  files, marquees, signatures); a signal of any type, shared where the binding has one of it, mirrored both ways
  where a number's stands for an `f32`'s or an index's (`Signal::downgrade`, one mirror for each signal), or made
  from a value; `DynType`'s `Args`, `Struct`, `Element`, `Props`, `List`, `Signal`, and `EventKind::Fields` /
  `Values`. A builder whose `new` takes one text takes the text alone (`steps={["Home", "Docs"]}`).
- **In lurq_js.** A value is read by the type its prop takes: an element JSX describes, a map with each key by its
  own type, a list by its item's; a callback of more than one value gets them as arguments, and what a JS function
  answers goes back.
- **`lurq.d.ts`** (`lurq_js::typings`, `write_typings`): every element as a function of its props, its own and then
  the modifiers (`Omit` of the ones it shadows), in camelCase with their docs; the values built from props as named
  interfaces; the runtime's API (`ctx`, signals, `component`, the registry, `ErrorBoundary`, `Dynamic`); and the
  files imported as modules. `jsx-runtime.d.ts`: the JSX namespace, its `LibraryManagedAttributes` checking a
  component's props by its second parameter where the first is `ctx`, typed or not. Checked in at
  `crates/lurq_js/types` (LF, `.gitattributes`); a test fails where they are not what lurq writes, with every
  feature. A component an app gives is a JSX component in `app.d.ts`.
- **tsc in CI.** `crates/lurq_js/package.json` pins TypeScript 7.0.2; `npm run check-types` runs `tsc --noEmit` on
  each example's `tsconfig.json`. `.github/workflows/lurq-js.yml`: the crate's tests with every feature, lurq's
  dynamic tests, clippy and a build without default features on Windows; tsc on Ubuntu. It found the examples' types
  wrong in four places, fixed.

Found while building it: a setter of the same name as a parameter of `new` gave a prop twice (`new` wins); a
constructor under `#[cfg]` is not one an element is built by; the typings differ by feature (a video's source is
`media`'s), so the checked-in ones are written with every feature, as CI runs them.

## 18. Stage 8: hot reload, DevTools names, bytecode, the docs page

Built on `feat/js`, 2026-12-15.

- **Hot reload.** `Runtime::hot_reload(true)` watches the module folder: a thread compares the files' times every
  250 ms and wakes the UI thread with a thread timeout. `lurq_js::reload()` does what a change does:
  - the app's engine starts anew from the files, each start under an id of its own (`MAIN` stands for whichever runs
    now), so a handle of the old engine is `Gone`;
  - what the old engine registered goes (`Registry::remove_engine`);
  - the modules `load` ran run again, in their order;
  - every JS component placed from Rust is mounted anew, its state lost. `Js` places a `JsHost` that keys its
    `JsComponent` by the reload's count, read in its render.
  
  Plugins stay. A module that does not compile draws its error in the component's place until it compiles. The
  examples turn it on in debug builds. Tests: `tests/reload.rs` (new code of a module and of what it imports; a
  broken module and its fix; the watcher).
- **DevTools names.** `Component::tag_name(&self) -> Option<Arc<str>>`, asked once a component is created, names it
  in the tree, DevTools and a lookup by tag in place of its type's name. A JS component says its function's name,
  `component({ name })`'s, or its export's: `Screen`, `Greeting`, `Counter`, not `JsComponent`.
- **Bytecode at build time.** `lurq_js::build::modules("ui")` in `build.rs` (feature `compiler`, on in a build
  dependency) writes `$OUT_DIR/lurq_js_modules.bin`, and tells Cargo to run again when a file changes:
  - every module of the folder, compiled to QuickJS bytecode (TS, TSX and JSX by oxc first);
  - each module's line map, so an error is still shown at the `.tsx`'s lines;
  - every picture, video and sound of the folder, as it is.
  
  `Runtime::bundle(lurq_js::include_modules!())` loads it, with no folder and no compiler. QuickJS-ng finds a
  module's imports as it compiles it, so at build time each import is an empty module, and the imports are found and
  linked again when the app runs. Bytecode is written in the target's byte order.
  
  A bundle starts with which lurq_js and which QuickJS-ng wrote it and its byte order. `Runtime::bundle` panics on
  any other ("build it again"), because bytecode QuickJS did not write is undefined behaviour. A module given as source
  wins over the bundle, and the bundle wins over the folder. Plugins never load bytecode. Tests: `tests/bytecode.rs`.
- **The docs page** `docs/src/content/docs/javascript.md`, in the guides. It covers:
  - setup and features;
  - the two forms of a component and `ctx`;
  - the elements and the design system's components;
  - what the app gives JS;
  - plugins;
  - errors;
  - TypeScript;
  - hot reload;
  - release builds.

Found while building it:
- `Picture::new` is under `cfg(raster)`, so after the generator skipped such constructors nothing read a `Picture`,
  and `Avatar.picture` and `Lightbox` were left out with `media` and `canvas` on. A picture is now read as `<Picture>`'s
  props or its source alone.
- A Windows checkout turned the checked-in `.d.ts` files into CRLF, so CI found them changed. A `.gitattributes`
  keeps them LF, and what compares them reads CRLF as the same text.

Still open: the iOS build of QuickJS needs a Mac (§13).

## 19. Everything of lurq from JS

Built on `feat/js`, 2026-12-15 to 16. Ivan asked whether every component and building block is exported. The answer
was no: stage 7's coverage counted only what was annotated. About 30 components of `lurq::ui` had no generator at
all, nor did lurq's own building blocks or most of `Ctx`. Ivan, 2026-12-15: "Так, робимо".

**Coverage that sees everything.**
- A test now finds every element of `lurq::ui` in its sources (`impl From<X> for Element`) rather than among what is
  annotated. 181 elements, all built by name. The one left out is `ToastAction`, which is a `Button` or a `Link`,
  each built by its own name.
- Every setter is read, or skipped with its reason.
- A second test holds lurq's building blocks to the same, each found by its name.

**Generic components.**
- `DynKey` (a string, a number, a boolean or `null`) is the type a choice is told apart by.
- `#[dynamic_component(T = DynKey)]` takes an impl's type parameters. `M::Value` is qualified by `M`'s bound.
- `#[dynamic_setters(T = .., V = ..; ..)]` reads a block of setters apart from the constructor's, and
  `#[dynamic_component(.., setters)]` takes them.
- Each constructor is an element of its own: `Listbox`, `ListboxOptional`, `ListboxMultiple`.

**Signals of any value.**
- `DynSignal::Value(Signal<DynData>)` is a signal of data. A JS signal of a list, `null` or an object is mirrored as
  one and read as the prop's type.
- A signal of any `T` that converts both ways (`FromDyn + ToDyn`) mirrors a binding's.
- `ToDyn` is now asked of every signal's type. Where one was missing, the coverage test said so: dates, months,
  times, shortcuts, a dock's state as its text (`#[dynamic_builder(text)]`).

**Tables.** Rows are `DynData`, and columns are `TableColumn<DynData>`, whose functions are given the row. The types
of sorts, filters, layouts, ranges, groups, edits and labels convert, through `#[derive(DynStruct)]`: a struct as a
map of its fields.

**What a JS function gets and answers.**
- A JS function is given an event or a value by its prop's type. A table's row is not an event: before this it was
  answered with an event's flags, not with what the function returned.
- A JSX element a function returns is read as one. Elements carry a mark on their prototype.
- An answer without a default reads what `null` reads as (a check passed).
- `Fn(X) -> X` puts a binding's props on each `X` lurq makes (`DynApply`), and a value that does not fit is told,
  not lost.
- `FnMut` is read as `Fn`. A Rust function is given to JS as a callback (a playback's `seek`).

**Values of Rust's JS carries.** `DynValue::Native` holds them, and `ctx` makes them:
- a scroll state, for `ScrollArea`, `Sheet`, `SelectionMarquee`, `ZoomScroll` and `BackToTop`;
- a text input's controller;
- a link fetcher;
- a form and its fields;
- a canvas's 2D context.

**Building blocks.**
- `Grid`, `Pager`, `Popup` and `Svg` are generated.
- The blocks made of props (`X::mount(ctx, props, child)`) are read from their props' builder and declared with
  `Element::component` (`component_with` for a slot's content): `Draggable`, `DragContainer`, `PullToRefresh`,
  `SwipeRow`, `ZoomScroll`, `Markdown`, `ActivityIndicator`, `Form` and its inputs.
- `<VirtualizedList>`, `<Offstage>`, `<Router>`/`<Outlet>` and `<Canvas>` are lurq_js's own elements.

**`ctx`.**
- A JS render runs with its lurq `Ctx` at hand. In create or in a render:
  - `t`, `breakpoint`, `reducedMotion`, `safeArea`, `appearance`, `paletteColor`;
  - `window()`, `openUrl`, `share`;
  - `scrollIntoView`, `scrollToTop`, `historyBack`, `onClickOutside`.
- `persistent(key, initial)` is a signal kept on the disk as JSON. Its save holds the storage.
- `router(routes)` makes routes of JS components, with guards, layouts and a fallback. `navigator()` moves it, and
  `routePath`, `routeParams` and `routeQuery` read where a component is.
- `form(options)` takes defaults, a check of each field, `onSubmit` and `onInvalid`. `submit()` sends the values as
  the inputs would, a flag by being there.
- `query(name, args, fetch)` is cached in the app's `QueryClient`, one fetch for everyone. `JsQuery`'s `Send`
  future asks the UI thread to call the function and waits for its promise. `queries().invalidate(name)` uses
  lurq's new `QueryWhere`, and a JS host gives a `QueryClient` where the app gives none.
- A mutation is `futureAction` with an invalidation. `ctx.store` is a JS signal of a value.

**Features.**
- `router`, `form` and `query` are on by default, as they are in lurq.
- `markdown` and `storage` are not.
- The typings and CI are written and run with `markdown` and `storage`.

**Still skipped, with their reasons.**
- `Fieldset.field`: a `<Field>` is placed in the fieldset.
- `LinkPreview.fetcher`: the same as `sharedFetcher`, which JS gives.
- `Form.submit_action`: a Rust `FutureAction`; JS submits by `onSubmit` with its own async work.

Ivan, 2026-12-16, of the two gaps among the skipped ("Так, доробляй"):
- `Pagination.page_size` takes `[label, { value, options, .. }]`, a `ui::Select` of keys read from its props.
- A tokenizer of JS colors a language lurq does not know: `ctx.tokenizer((code) => [{ start, end, kind }])`, given to
  `CodeBlock` and `InlineCode`. Code is colored on the UI thread, where the function is called.
- A trait constant borrowed from another's (`TY = <Select<DynKey> as FromDyn>::TY`) overflowed rustc's stack; the
  table is named directly.
- What only the engine holds on a node.
- `GpuViewport`: frames a Rust renderer draws into a GPU slot. JS places a Rust component that has one
  (`Runtime::component`).

**Found while building it.**
- The building blocks of props were missing from lurq's list of intrinsics, though their coverage passed: the test
  now asks each by its name.
- `Option<T>` was typed as `T`. It is `T | null` (`DynType::Nullable`).
- The answer probes were in the wrong order of autoref: a `String` answer went the no-default way.

## 20. The release

With lurq 0.83.0 (2026-12-15), after PR 378 was merged. `lurq_js` is versioned with lurq: 0.83.0, built against
`lurq =0.83.0`. Each release of lurq bumps it with lurq, and its requirement on lurq to the same version, as
`mobile_demo`'s. `lurq_js_macros` has a version of its own (0.1.0), as `lurq_macros` has. `lurq_macros` is 0.1.5:
lurq 0.83 builds against the generators it gained.

`publish-crates.yml` publishes them after lurq, in the order they depend on each other: `lurq_macros`, `lurq`,
`lurq_js_macros`, `lurq_js`. Its checks also run lurq's `dynamic` tests, `lurq_js_macros`'s, `lurq_js`'s unit tests
and a build without default features. `lurq_js` needs Rust 1.98 (`rust-version`, oxc), and docs.rs builds it with
`fetch`, `tokio`, `svg`, `markdown` and `storage`.

`lurq_js_macros` passed `cargo publish --dry-run`. `lurq_js` cannot be dry-run before lurq 0.83.0 is on crates.io:
its packaged files were listed instead. They are the crate's sources, `js/`, `types/`, the examples and their files,
and its README, with no `node_modules`.

