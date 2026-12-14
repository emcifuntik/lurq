// What JSX compiles to (oxc's automatic runtime, `jsxImportSource: "lurq"`): a descriptor the bridge turns into lurq
// elements. No diffing here; lurq is the reconciler (design/js-bindings.md §2).
export function jsx(type, props, key) {
  return { type, props: props ?? {}, key: key ?? null }
}
export const jsxs = jsx
export const jsxDEV = jsx
export const Fragment = "Fragment"
