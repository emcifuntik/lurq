# lurq_js

Components written in JavaScript or TypeScript with JSX, on QuickJS, placed in a [lurq](../../README.md) app beside
its Rust components.

```rust
lurq_js::Runtime::new().modules("ui").install(&mut app);

// in a component's render
Column::new()
  .child(Text::new("Written in Rust"))
  .child(lurq_js::Js::new("hello.tsx", "Hello"))
```

```tsx
// ui/hello.tsx
import { Text } from "lurq"

export function Hello() {
  return <Text>Hello</Text>
}
```

What the app gives JS comes from the module `"app"`:

```rust
#[derive(lurq_js::FromJs, lurq_js::IntoJs)]
struct Note { title: String, pinned: bool }

lurq_js::Runtime::new()
  .modules("ui")
  .function("saveNote", |note: Note| -> Result<u64, String> { Ok(1) })
  .object("db", db.clone())          // its methods from #[lurq_js::methods]
  .class::<Recorder>("Recorder")     // #[lurq_js::class], made with `new` in JS
  .component::<SalesChart>("SalesChart")
  .install(&mut app);
```

```tsx
import { saveNote, db } from "app"
const id = saveNote({ title: "Hi", pinned: false })
const found = await db.search("hi")
```

`setTimeout`, `setInterval`, `requestAnimationFrame` and the promises Rust settles run on the UI thread's own timer,
whether or not a JS component is mounted. A component's own `ctx.createTimeout`, `createInterval` and `onFrame` run
while it is mounted. What a handler, an effect or a timer throws is logged; in a development build it is shown in its
component's place, or by the `ErrorBoundary` above it.

Pictures, videos and sounds are `lurq::ui`'s, read by the app's loader:

```tsx
import { Picture, VideoPlayer } from "lurq"
import lake from "./lake.jpg"   // a file in the module folder; Runtime::asset gives a built-in one

<Picture src={lake} width={320} label="The lake at dusk" />
<Picture src={{ url: "https://example.com/a.png", headers: { Authorization: "Bearer …" } }} />
<VideoPlayer src="clips/intro.mp4" playing={playing} onEnded={() => playing.set(false)} />
```

Features: `image` (on by default), `svg`, `media` (videos and sounds).

While the app runs, from any thread:

```rust
let js = lurq_js::Runtime::new().modules("ui").install(&mut app);
js.extension_point("toolbar.button");
js.function("saveNote", save_note);
let acme = js.load_with(
  "plugins/acme.tsx",
  lurq_js::Plugin::new("acme").grant_object("db").grant_extension_point("toolbar.button")
    .memory_limit(16 << 20).time_limit(Duration::from_millis(50)),
)?;
js.unload(&acme);
```

```tsx
import { Dynamic, register, registry } from "lurq"
register("acme.panel", Panel)                       // a plugin registers under its own name
<Dynamic name="acme.panel" fallback={<Text>…</Text>} />
registry.list("toolbar.button").map((Button, i) => <Button key={i} />)
```

`Js::named("acme.panel")` places one from Rust. A plugin runs in a QuickJS runtime of its own; see the `plugins`
example.

An app in JS alone:

```rust
lurq_js::App::new("app/main.tsx").title("Todos").run();
```

Examples: `cargo run -p lurq_js --example hello`, `--example notes` (a Rust app with a TSX panel sharing a signal and
an object), `--example todos --features fetch` (JS alone).

Not released yet. What it is to become, and in what stages, is in
[design/js-bindings.md](../../design/js-bindings.md); this is its fifth stage. TypeScript, TSX and JSX are compiled in
the process by oxc (feature `compiler`, on by default), which needs Rust 1.98.
