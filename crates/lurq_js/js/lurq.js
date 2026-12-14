
// A component in the object form, as lurq's Rust trait is written (design/js-bindings.md §3.3.2):
// `component({ create, render, onMounted, onUnmounted, afterLayout, name })`.
export function component(spec) {
  if (typeof spec?.render !== "function") throw new TypeError("component({ render }) needs a render")
  const made = function () {
    throw new TypeError("a component made by component() is placed with JSX, not called")
  }
  Object.defineProperty(made, "name", { value: spec.name ?? "component" })
  made.$$lurq = spec
  return made
}

let contexts = 0

// A context: `ctx.provide(context, value)` in a component's create, `ctx.useContext(context)` below it.
export function createContext(defaultValue) {
  contexts += 1
  return { $$context: contexts, defaultValue }
}
