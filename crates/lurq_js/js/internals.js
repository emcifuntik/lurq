// lurq_js's own JS, evaluated once when QuickJS starts. `native` is what Rust gives it: the state methods of `ctx`,
// which reach the lurq `Ctx` of the component being created (design/js-bindings.md §3.3).
(native) => {
  const eventProto = {
    defaultPrevented: false,
    propagationStopped: false,
    preventDefault() { this.defaultPrevented = true },
    stopPropagation() { this.propagationStopped = true },
  }

  const makeEvent = (fields) => Object.assign(Object.create(eventProto), fields)

  // Props compared as lurq compares a Rust component's: equal props render nothing again. Shallow, by `Object.is`.
  const shallowEqual = (a, b) => {
    if (Object.is(a, b)) return true
    if (typeof a !== "object" || typeof b !== "object" || a === null || b === null) return false
    const keys = Object.keys(a)
    if (keys.length !== Object.keys(b).length) return false
    return keys.every((key) => Object.prototype.hasOwnProperty.call(b, key) && Object.is(a[key], b[key]))
  }

  const run = (list, ...args) => {
    for (const f of list.splice(0)) f(...args)
  }

  // A component's instance: what its Rust `JsComponent` calls. Both forms, and a function that returns a tree.
  const instantiate = (component, props) => {
    const mounted = []
    const unmounted = []
    const afterLayout = []
    let creating = true
    const state = (name, f) => (...args) => {
      if (!creating) throw new Error(`ctx.${name} is called in create, not in a render`)
      return f(...args)
    }
    const ctx = {
      props,
      signal: state("signal", (initial, options) => native.signal(initial, options?.kind === "value")),
      memo: state("memo", (compute) => native.memo(compute)),
      onEffect: state("onEffect", (effect) => {
        let cleanup
        native.effect(() => {
          if (typeof cleanup === "function") cleanup()
          cleanup = effect()
        })
        unmounted.push(() => {
          if (typeof cleanup === "function") cleanup()
        })
      }),
      watch: state("watch", (signal, f) => native.watch(signal, f)),
      createRef: state("createRef", (current) => ({ current })),
      elementRef: state("elementRef", () => native.elementRef()),
      provide: state("provide", (context, value) => native.provide(context, value)),
      useContext: state("useContext", (context) => {
        const value = native.useContext(context)
        return value === undefined && context !== null && typeof context === "object" ? context.defaultValue : value
      }),
      onMounted: state("onMounted", (f) => void mounted.push(f)),
      onUnmounted: state("onUnmounted", (f) => void unmounted.push(f)),
      afterLayout: state("afterLayout", (f) => void afterLayout.push(f)),
    }

    let render
    const spec = component.$$lurq
    if (spec) {
      const own = spec.create ? spec.create(ctx) : undefined
      if (spec.onMounted) mounted.push(() => spec.onMounted(own, ctx))
      if (spec.onUnmounted) unmounted.push(() => spec.onUnmounted(own, ctx))
      if (spec.afterLayout) afterLayout.push(() => spec.afterLayout(own, ctx))
      render = (current) => {
        ctx.props = current
        return spec.render(own, ctx)
      }
    } else {
      const made = component(ctx, props)
      if (typeof made === "function") {
        render = (current) => {
          ctx.props = current
          return made(current)
        }
      } else {
        // A function that returned a tree: the tree is its first render, and it is called again for the next.
        let first = { tree: made }
        render = (current) => {
          ctx.props = current
          if (first) {
            const { tree } = first
            first = null
            return tree
          }
          return component(ctx, current)
        }
      }
    }
    creating = false

    return {
      render,
      mounted: () => run(mounted),
      unmounted: () => run(unmounted),
      afterLayout: () => {
        for (const f of afterLayout) f()
      },
      hasAfterLayout: afterLayout.length > 0,
    }
  }

  return { makeEvent, shallowEqual, instantiate }
}
