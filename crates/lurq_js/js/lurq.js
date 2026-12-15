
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

import { jsx } from "lurq/jsx-runtime"

const isSignal = (value) =>
  value !== null && typeof value === "object" && typeof value.get === "function" &&
  typeof value.set === "function" && typeof value.update === "function"

// A control lurq binds to a signal of a string, taking what a JSX writer gives too: `value` and `onChange`
// (controlled), `defaultValue` (uncontrolled), or a signal as `value`. It keeps the signal of its own the control is
// bound to, sets it when `value` changes, and calls `onChange` with what is typed.
function controlled(intrinsic) {
  const Controlled = (ctx, props) => {
    const given = typeof props.value === "string" ? props.value : props.defaultValue
    const own = ctx.signal(typeof given === "string" ? given : "")
    ctx.watch(own, (text) => {
      const current = ctx.props
      if (!isSignal(current.value) && text !== current.value) current.onChange?.(text)
    })
    return (props) => {
      const { onChange, defaultValue, ...rest } = props
      if (isSignal(props.value)) return jsx(intrinsic, rest)
      if (typeof props.value === "string" && props.value !== own.getUntracked()) own.set(props.value)
      return jsx(intrinsic, { ...rest, value: own })
    }
  }
  Object.defineProperty(Controlled, "name", { value: intrinsic })
  return Controlled
}

export const Input = controlled("Input")
export const TextInput = controlled("TextInput")

// What a component below it throws in its create or its render is drawn as `fallback` instead of the error box:
// `fallback(error, reset)` with `error` as `{ message, stack, component }`, or an element. `reset()` tries again.
export const ErrorBoundary = component({
  name: "ErrorBoundary",
  create(ctx) {
    const error = ctx.signal(null, { kind: "value" })
    ctx.catchErrors((thrown) => {
      if (error.getUntracked() === null) error.set(thrown)
    })
    return error
  },
  render(error, ctx) {
    const thrown = error.get()
    if (thrown === null) return ctx.props.children ?? null
    const { fallback } = ctx.props
    return typeof fallback === "function" ? fallback(thrown, () => error.set(null)) : (fallback ?? null)
  },
})

// The registry (design/js-bindings.md §4.6): components by name, from any module, plugin or the Rust side.
const registryNatives = globalThis[Symbol.for("lurq.registry")]

// `<Dynamic name="notes.panel" fallback={..} {...props} />`: what is registered at the name now.
export const Dynamic = "Dynamic"

// Registers `component` at `name` (dotted: `notes.panel`), or adds it to the extension point of that name.
export function register(name, component) {
  if (typeof component !== "function") throw new TypeError(`register(${JSON.stringify(name)}, ..) takes a component`)
  registryNatives.register(String(name), component)
}

// Removes what this code registered at `name`: whether there was something.
export function unregister(name) {
  return registryNatives.unregister(String(name))
}

// One component function for each registering, so that a render that asks again gets the same one.
const named = new Map()
const asComponent = (found) => {
  if (!found) return undefined
  if (typeof found.component === "function") return found.component
  const key = found.seq > 0 ? `#${found.seq}` : found.name
  let made = named.get(key)
  if (!made) {
    made = (ctx, props) =>
      found.seq > 0 ? jsx("Dynamic", { ...props, $$entry: found.seq }) : jsx("Dynamic", { ...props, name: found.name })
    Object.defineProperty(made, "name", { value: found.name })
    named.set(key, made)
  }
  return made
}

export const registry = {
  // The component at `name`, or `undefined` while nothing is there; a render that asks renders again when it changes.
  component(name) {
    return asComponent(registryNatives.lookup(String(name)))
  },
  // Every component added to the extension point, in the order they came.
  list(point) {
    return registryNatives.list(String(point)).map(asComponent)
  },
}

// lurq's router: where `ctx.router` draws the route it is at, and where a layout's child route goes.
export const Router = "Router"
export const Outlet = "Outlet"

// lurq's virtualized list: only the rows in view mounted, each `item` given `{ item, index }`.
export const VirtualizedList = "VirtualizedList"

// A JS component kept mounted while it is not shown: its state stays, and it comes back as it was.
export const Offstage = "Offstage"
