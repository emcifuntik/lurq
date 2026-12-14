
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
