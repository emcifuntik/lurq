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

`cargo run -p lurq_js --example hello` shows it in a window.

Not released yet. What it is to become, and in what stages, is in
[design/js-bindings.md](../../design/js-bindings.md); this is its first stage. TypeScript, TSX and JSX are compiled in
the process by oxc (feature `compiler`, on by default), which needs Rust 1.98.
