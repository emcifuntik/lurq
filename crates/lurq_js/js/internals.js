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

  // The state of a future, a future action or a stream, as lurq's `FutureState`: `data` is the last value that
  // succeeded, kept while a later run is pending and after it is rejected.
  const futureState = (status, data, error) => ({ status, data, error })

  // What a future, a future action and a stream share: a state signal, runs counted so that a late result of an
  // older run is dropped, and nothing set once the component is gone.
  const futureSlot = (unmounted, initial) => {
    const state = native.signal(futureState(initial, undefined, undefined), true)
    let runs = 0
    let alive = true
    unmounted.push(() => {
      alive = false
      runs += 1
    })
    const begin = () => {
      runs += 1
      const id = runs
      const current = () => alive && id === runs
      return {
        current,
        pending: () => current() && state.set(futureState("pending", state.getUntracked().data, undefined)),
        fulfilled: (data) => current() && state.set(futureState("fulfilled", data, undefined)),
        rejected: (error) => current() && state.set(futureState("rejected", state.getUntracked().data, error)),
      }
    }
    const cancel = () => {
      runs += 1
    }
    return { state, begin, cancel }
  }

  const settle = (run, f, args) => {
    let promise
    try {
      promise = Promise.resolve(f(...args))
    } catch (error) {
      promise = Promise.reject(error)
    }
    return promise.then(
      (data) => {
        run.fulfilled(data)
        return data
      },
      (error) => {
        run.rejected(error)
        throw error
      },
    )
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
      // What the app is now, read in create or in a render: a render that reads it renders again when it changes.
      t: (key, args) => native.t(key, args),
      breakpoint: () => native.breakpoint(),
      reducedMotion: () => native.reducedMotion(),
      safeArea: () => native.safeArea(),
      appearance: () => native.appearance(),
      paletteColor: (role) => native.paletteColor(role),
      window: () => native.window(),
      openUrl: (url) => native.openUrl(url),
      share: ({ url, title, text }) => native.share(url, title, text),
      scrollIntoView: (element) => native.scrollIntoView(element),
      scrollToTop: () => native.scrollToTop(),
      // A scroll state, made in create: given to a scroll area or a sheet, followed by a back-to-top button.
      scrollState: state("scrollState", () => native.scrollState()),
      textInputController: state("textInputController", () => native.textInputController()),
      // What a link preview asks a page's title, description, site, picture and icon of: `fetch(url)`'s answer.
      linkFetcher: state("linkFetcher", (fetch) => native.linkFetcher(fetch)),
      // What colors code of a language lurq does not know: `tokens(code)` answers each token's bytes and kind.
      tokenizer: state("tokenizer", (tokens) => native.tokenizer(tokens)),
      historyBack: () => native.historyBack(),
      // Called with the press of the pointer outside `element`: asked in each render, as Rust's.
      onClickOutside: (element, f) => native.onClickOutside(element, f),
      // lurq's router: routes of JS components, made in create; where the component is, read in a render.
      router: state("router", (routes) => native.router(routes)),
      // lurq's queries: data a function fetches, cached by its name and arguments and shared, asked in a render.
      query: (name, args, fetch) => {
        const list = args === undefined ? [] : Array.isArray(args) ? args : [args]
        return native.query(name, JSON.stringify(list), fetch)
      },
      queries: () => {
        const client = native.queries()
        return { invalidate: (name, args) => client.invalidate(name, args === undefined ? undefined : JSON.stringify(Array.isArray(args) ? args : [args])) }
      },
      // lurq's form: its fields for the inputs (`form.text("name")`), given to `<Form form>`.
      form: state("form", (options) => native.form(options ?? {})),
      navigator: () => native.navigator(),
      routePath: () => native.routePath(),
      routeParams: () => native.routeParams(),
      routeQuery: () => native.routeQuery(),
      // A signal of a value kept on the disk under `key` as JSON: `initial` where nothing is kept yet.
      persistent: state("persistent", (key, initial) => {
        if (typeof native.persistent !== "function") throw new Error("ctx.persistent needs lurq_js's feature storage")
        const kept = native.persistent(key)
        let start = initial
        if (kept.value !== null && kept.value !== undefined) {
          try {
            start = JSON.parse(kept.value)
          } catch (_) {}
        }
        const signal = native.signal(start, typeof start === "object" && start !== null)
        native.watch(signal, (value) => kept.save(JSON.stringify(value)))
        return signal
      }),
      createRef: state("createRef", (current) => ({ current })),
      elementRef: state("elementRef", () => native.elementRef()),
      provide: state("provide", (context, value) => native.provide(context, value)),
      useContext: state("useContext", (context) => {
        const value = native.useContext(context)
        return value === undefined && context !== null && typeof context === "object" ? context.defaultValue : value
      }),
      createTimeout: state("createTimeout", (ms, f) => native.timer(ms, f, false)),
      createInterval: state("createInterval", (ms, f) => native.timer(ms, f, true)),
      onFrame: state("onFrame", (f) => native.frame((delta) => f({ time: performance.now(), delta }))),
      // `factory` returns a promise; the signals it reads before its first `await` are what runs it again.
      future: state("future", (factory) => {
        const slot = futureSlot(unmounted, "pending")
        const start = () => {
          const run = slot.begin()
          run.pending()
          settle(run, factory, []).catch(() => {})
        }
        native.effect(start)
        return { get: () => slot.state.get(), getUntracked: () => slot.state.getUntracked(), refetch: start, cancel: slot.cancel }
      }),
      futureAction: state("futureAction", (f) => {
        const slot = futureSlot(unmounted, "idle")
        return {
          get: () => slot.state.get(),
          getUntracked: () => slot.state.getUntracked(),
          run: (...args) => {
            const run = slot.begin()
            run.pending()
            return settle(run, f, args)
          },
          reset: () => {
            slot.cancel()
            slot.state.set(futureState("idle", undefined, undefined))
          },
          cancel: slot.cancel,
        }
      }),
      // `factory` returns an async iterable; each value it gives is the state's data.
      stream: state("stream", (factory) => {
        const slot = futureSlot(unmounted, "pending")
        let iterator
        const stop = () => {
          slot.cancel()
          iterator?.return?.()
          iterator = undefined
        }
        unmounted.push(stop)
        const start = () => {
          stop()
          const run = slot.begin()
          run.pending()
          let source
          try {
            source = factory()
            iterator = source[Symbol.asyncIterator]()
          } catch (error) {
            run.rejected(error)
            return
          }
          const own = iterator
          const next = () =>
            own.next().then(
              (step) => {
                if (!run.current()) return
                if (step.done) return
                run.fulfilled(step.value)
                return next()
              },
              (error) => run.rejected(error),
            )
          next()
        }
        native.effect(start)
        return { get: () => slot.state.get(), getUntracked: () => slot.state.getUntracked(), restart: start, cancel: stop }
      }),
      catchErrors: state("catchErrors", (handler) => native.catchErrors(handler)),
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

  // A number for each component function, the same for as long as it lives: what tells one component from another
  // at the same place, so that another function there is mounted anew, as React does.
  const identities = new WeakMap()
  let identified = 0
  const identity = (f) => {
    let id = identities.get(f)
    if (id === undefined) {
      identified += 1
      id = identified
      identities.set(f, id)
    }
    return id
  }

  // Settles a query's promise into Rust's: `then` with what it gives, `fail` with what it throws.
  const settleQuery = (value, then, fail) => {
    Promise.resolve(value).then(then, fail)
  }

  // Whether a value is an element JSX described (`jsx-runtime.js` marks them).
  const isElement = (value) => typeof value === "object" && value !== null && value[Symbol.for("lurq.element")] === true

  return { makeEvent, shallowEqual, instantiate, identity, isElement, settleQuery }
}
