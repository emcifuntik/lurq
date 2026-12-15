// What JSX compiles to (oxc's automatic runtime, `jsxImportSource: "lurq"`): a descriptor the bridge turns into lurq
// elements. No diffing here; lurq is the reconciler (design/js-bindings.md §2).
// What tells an element from a map where nothing says which is expected (what a function of JS returns): on its
// prototype, so that its own keys are `type`, `props` and `key` alone.
const ELEMENT = Object.freeze({ [Symbol.for("lurq.element")]: true })

export function jsx(type, props, key) {
  const element = Object.create(ELEMENT)
  element.type = type
  element.props = props ?? {}
  element.key = key ?? null
  return element
}
export const jsxs = jsx
export const jsxDEV = jsx
export const Fragment = "Fragment"
