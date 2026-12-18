// Written by lurq_js (lurq_js::typings, from lurq's own tables). Not to be edited: see crates/lurq_js/src/typings.rs.
declare module "lurq" {
  // What lurq_js's own JavaScript gives: components, ctx, signals, the registry. The elements and their props below
  // are generated from lurq's tables (lurq_js::typings).

  /** An element JSX describes: what a component renders. */
  export interface LurqElement {
    readonly type: unknown
    readonly props: unknown
    readonly key?: string | number | null
  }

  /** What JSX takes as a child. */
  export type Child = LurqElement | string | number | boolean | null | undefined | Child[]

  /** A lurq signal: read in a render, it renders again when it changes. */
  export interface Signal<T> {
    get(): T
    getUntracked(): T
    set(value: T): void
    update(f: (value: T) => T): void
  }

  /** A value computed from signals, again when they change. */
  export interface Memo<T> {
    get(): T
    getUntracked(): T
  }

  /** What `ctx.elementRef()` gives: an element known by it. */
  export interface ElementRef {
    bounds(): { x: number; y: number; width: number; height: number } | null
    focused(): boolean
    focus(): void
    focusVisible(): void
  }

  /** A timer or frames of a component's, started by `start()`. */
  export interface TimerControls {
    start(): void
    restart(): void
    cancel(): void
    stop(): void
    isActive(): boolean
  }

  /** Where a future is: its last data, its error. */
  export interface FutureState<T> {
    status: "idle" | "pending" | "fulfilled" | "rejected"
    data: T | undefined
    error: unknown
  }

  export interface FutureHandle<T> extends Memo<FutureState<T>> {
    restart(): void
    cancel(): void
  }

  export interface FutureAction<A extends unknown[], T> extends Memo<FutureState<T>> {
    run(...args: A): void
    cancel(): void
  }

  export interface Context<T> {
    readonly defaultValue: T
  }

  /** What a component's `create` makes its state with: lurq's Ctx, its methods in camelCase. */
  export interface Ctx<P = Record<string, unknown>> {
    props: P
    signal<T>(initial: T, options?: { kind?: "value" }): Signal<T>
    memo<T>(compute: () => T): Memo<T>
    onEffect(effect: () => void | (() => void)): void
    watch<T>(signal: Signal<T>, f: (value: T) => void): void
    createRef<T>(current?: T): { current: T | undefined }
    elementRef(): ElementRef
    provide<T>(context: Context<T> | string, value: T): void
    useContext<T>(context: Context<T> | string): T
    createTimeout(ms: number, f: () => void): TimerControls
    createInterval(ms: number, f: () => void): TimerControls
    onFrame(f: (deltaMs: number) => boolean | void): TimerControls
    future<T>(factory: () => Promise<T>): FutureHandle<T>
    futureAction<A extends unknown[], T>(f: (...args: A) => Promise<T>): FutureAction<A, T>
    stream<T>(factory: () => AsyncIterable<T>): FutureHandle<T>
    catchErrors(handler: (error: { message: string; stack: string; component: string }) => void): void
    /** The app's words for `key` in its locale, `{name}` put in from `args`. */
    t(key: string, args?: Record<string, unknown>): string
    /** The width class of the window: `"compact"`, `"medium"`, `"expanded"`, or null. */
    breakpoint(): string | null
    /** Whether the person asked for less motion. */
    reducedMotion(): boolean
    /** What of the window the system's bars and the keyboard cover. */
    safeArea(): { top: number; right: number; bottom: number; left: number }
    /** `"light"` or `"dark"`. */
    appearance(): string
    /** A color of the theme's palette by its role: `"primary"`, `"muted_foreground"`. */
    paletteColor(role: string): string
    /** The window the component is in. */
    window(): {
      title(): string | null
      setTitle(title: string): void
      close(): void
      requestClose(): void
      setMinimized(on: boolean): void
      setMaximized(on: boolean): void
      setFullScreen(on: boolean): void
      copyToClipboard(text: string): void
    }
    /** Opens an address in the system's browser; throws where it cannot. */
    openUrl(url: string): void
    /** The system's share sheet. */
    share(share: { url: string; title?: string; text?: string }): void
    /** A scroll state, made in create: given to `<ScrollArea scrollState>`, followed by `<BackToTop scroll>`. */
    scrollState(): Native<"scroll state">
    /** What `<LinkPreview sharedFetcher>` asks a page of, made in create: `fetch(url)` answers what the page says. */
    linkFetcher(
      fetch: (url: string) => Promise<{ title?: string; description?: string; site?: string; image?: string; icon?: string }>,
    ): Native<"link fetcher">
    /**
     * A tokenizer, made in create, given to `<CodeBlock tokenizer>`: `tokens(code)` answers each token's byte range
     * and kind (`"keyword"`, `"comment"`, `"string"`), colored as the theme's code colors name them.
     */
    tokenizer(tokens: (code: string) => { start: number; end: number; kind: string }[]): Native<"tokenizer">
    /** A text input's controller, made in create: given to `<TokenInput controller>`. */
    textInputController(): Native<"text input controller">
    scrollIntoView(element: ElementRef): void
    scrollToTop(): void
    historyBack(): void
    /** Called with a press of the pointer outside `element`; asked in each render. */
    onClickOutside(element: ElementRef, f: (event: MouseEvent) => void): void
    /** A signal of a value kept on the disk under `key` (as JSON), `initial` where none is kept yet. */
    persistent<T>(key: string, initial: T): Signal<T>
    /**
     * Data `fetch` gives for `args`, cached under `name` and its arguments and shared by every component that asks:
     * asked in a render, which renders again when it settles or is fetched again.
     */
    query<T>(name: string, args: unknown, fetch: (...args: any[]) => Promise<T> | T): {
      data: T | undefined
      error: string | null
      loading: boolean
      fetching: boolean
      refresh(): void
      invalidate(): void
    }
    /** The app's cache of queries: what fetches a query again by its name (and its arguments). */
    queries(): { invalidate(name: string, args?: unknown): void }
    /** lurq's form, made in create: its defaults, each field's check, what is told its values or its errors. */
    form(options: {
      defaults?: Record<string, string | number | boolean | [number, number]>
      validate?: Record<string, FormCheck>
      onSubmit?: (values: Record<string, any>) => void
      onInvalid?: (errors: Record<string, string[]>) => void
    }): LurqForm
    /** lurq's router of these routes, made in create: draw it with `<Router router={..} />`. */
    router(routes: Route[]): Navigation
    /** The navigation of the router the component is under, or null. */
    navigator(): Navigation | null
    /** The path of the route the component is under. */
    routePath(): string
    /** The route's parameters: `{ id: "3" }` of `/notes/:id` at `/notes/3`. */
    routeParams(): Record<string, string>
    /** The address's query: `{ q: "lurq" }` of `?q=lurq`. */
    routeQuery(): Record<string, string>
    onMounted(f: () => void): void
    onUnmounted(f: () => void): void
    afterLayout(f: () => void): void
  }

  /** A route of `ctx.router`: a path and its component, layouts' children, a guard; or the fallback. */
  export type Route =
    | {
        path: string
        component: Component<any>
        children?: Route[]
        /** `true` lets the route be, `false` holds it, a path goes there instead. */
        guard?: (route: { path: string; params: Record<string, string> }) => boolean | string | void
      }
    | { fallback: true; component: Component<any> }

  /** A value of Rust's JS carries without reading it: a form's field, a form. */
  export interface Native<Kind extends string> {
    readonly kind: Kind
  }

  /** A canvas's 2D context, drawn through as a browser's: what `<Canvas paint>` is given. */
  export interface CanvasContext {
    size(): { width: number; height: number }
    save(): void
    restore(): void
    reset(): void
    clear(): void
    fillStyle: string
    strokeStyle: string
    globalAlpha: number
    globalCompositeOperation: string
    lineWidth: number
    lineCap: "butt" | "round" | "square"
    lineJoin: "miter" | "round" | "bevel"
    miterLimit: number
    setLineDash(dash: number[]): void
    getLineDash(): number[]
    lineDashOffset: number
    /** A CSS font: `"bold 14px Inter"`. */
    font: string
    textAlign: "left" | "center" | "right" | "start" | "end"
    textBaseline: "alphabetic" | "top" | "hanging" | "middle" | "bottom" | "ideographic"
    setTransform(a: number, b: number, c: number, d: number, e: number, f: number): void
    resetTransform(): void
    transform(a: number, b: number, c: number, d: number, e: number, f: number): void
    translate(x: number, y: number): void
    scale(x: number, y: number): void
    rotate(radians: number): void
    beginPath(): void
    closePath(): void
    moveTo(x: number, y: number): void
    lineTo(x: number, y: number): void
    quadraticCurveTo(cx: number, cy: number, x: number, y: number): void
    bezierCurveTo(ax: number, ay: number, bx: number, by: number, x: number, y: number): void
    rect(x: number, y: number, w: number, h: number): void
    roundRect(x: number, y: number, w: number, h: number, r: number): void
    arc(x: number, y: number, r: number, start: number, end: number, counterclockwise?: boolean): void
    ellipse(x: number, y: number, rx: number, ry: number, rotation: number, start: number, end: number, counterclockwise?: boolean): void
    arcTo(x1: number, y1: number, x2: number, y2: number, r: number): void
    fillRect(x: number, y: number, w: number, h: number): void
    strokeRect(x: number, y: number, w: number, h: number): void
    clearRect(x: number, y: number, w: number, h: number): void
    fill(rule?: "nonzero" | "evenodd"): void
    stroke(): void
    clip(rule?: "nonzero" | "evenodd"): void
    isPointInPath(x: number, y: number, rule?: "nonzero" | "evenodd"): boolean
    isPointInStroke(x: number, y: number): boolean
    fillText(text: string, x: number, y: number): void
    measureText(text: string): {
      width: number
      actualBoundingBoxAscent: number
      actualBoundingBoxDescent: number
      actualBoundingBoxLeft: number
      actualBoundingBoxRight: number
    }
  }

  /** A field's check: why it is not valid, or nothing. */
  export type FormCheck = (value: any, values: Record<string, any>) => string | null | undefined | void

  /** lurq's form: what `ctx.form` made, given to `<Form form>`. */
  export interface LurqForm extends Native<"form"> {
    text(name: string): Native<"text field">
    number(name: string): Native<"number field">
    flag(name: string): Native<"flag field">
    range(name: string): Native<"range field">
    values(): Record<string, string | number | boolean | [number, number]>
    errors(): Record<string, string[]>
    isDirty(): boolean
    isTouched(): boolean
    isSubmitting(): boolean
    setSubmitting(submitting: boolean): void
    setError(name: string, message: string): void
    clearErrors(): void
    validate(): boolean
    submit(): void
    reset(): void
  }

  /** Where a router is, and what moves it. */
  export interface Navigation {
    push(path: string): void
    replace(path: string): void
    back(): boolean
    forward(): boolean
    canBack(): boolean
    canForward(): boolean
  }

  /** A list of which only the rows in view (and a few beside) are mounted, each `item` given `{ item, index }`. */
  export function VirtualizedList<T>(props: {
    items: T[]
    item: Component<{ item: T; index: number }>
    keyOf?: (item: T, index: number) => string | number
    width?: Length
    height?: Length
    overscan?: number
  }): LurqElement

  /** `component` kept mounted while it is not `active`: its state stays, and it comes back as it was. */
  export function Offstage<P>(props: { component: Component<P>; props?: P; active?: boolean }): LurqElement

  /** Draws the route `router` is at. */
  export const Router: (props: { router: Navigation }) => LurqElement
  /** Where a layout's child route is drawn. */
  export const Outlet: (props: {}) => LurqElement

  /** A component: `(ctx, props) => render`, or a function that renders at once. */
  export type Component<P = {}> = (ctx: Ctx<P>, props: P) => Child | ((props: P) => Child)

  /** A component in the object form, as lurq's Rust trait is written. */
  export function component<P = {}, S = unknown>(spec: {
    name?: string
    create?(ctx: Ctx<P>): S
    render(state: S, ctx: Ctx<P>): Child
    onMounted?(state: S, ctx: Ctx<P>): void
    onUnmounted?(state: S, ctx: Ctx<P>): void
    afterLayout?(state: S, ctx: Ctx<P>): void
  }): Component<P>

  export function createContext<T>(defaultValue: T): Context<T>

  export const Fragment: (props: { children?: Child }) => LurqElement

  /** Draws `fallback` in place of what below it throws in a create or a render. */
  export const ErrorBoundary: (props: {
    fallback: Child | ((error: { message: string; stack: string; component: string }, reset: () => void) => Child)
    children?: Child
  }) => LurqElement

  /** What is registered at `name` now, its fallback while nothing is. */
  export const Dynamic: (props: { name: string; fallback?: Child; [prop: string]: unknown }) => LurqElement

  /** Registers `component` at `name`, or adds it to the extension point of that name. */
  export function register(name: string, component: Component<any>): void

  /** Removes what this code registered at `name`: whether there was something. */
  export function unregister(name: string): boolean

  export const registry: {
    component(name: string): Component<any> | undefined
    list(point: string): Component<any>[]
  }

  /** What a file imported as a module is (`import lake from "./lake.jpg"`): a picture's, a video's or a sound's source. */
  export interface Asset {
    readonly __lurqAsset: string
  }

  /** What a picture, a video or a sound is read from. */
  export type Source = string | Asset | Uint8Array | ArrayBuffer | { url: string; headers?: Record<string, string> }

  /** What a handler of a mouse's event answers to prevent its default or stop it. */
  export interface EventAnswer {
    preventDefault?: boolean
    stopPropagation?: boolean
  }

  export interface MouseEvent {
    x: number
    y: number
    button: "left" | "right" | "middle" | "back" | "forward" | string
    shift: boolean
    ctrl: boolean
    alt: boolean
    meta: boolean
    fromKeyboard: boolean
    pointer: "mouse" | "touch" | "pen"
    preventDefault(): void
    stopPropagation(): void
  }

  export interface KeyEvent {
    key: string
    code: string
    shift: boolean
    ctrl: boolean
    alt: boolean
    meta: boolean
    textInputFocused: boolean
    preventDefault(): void
    stopPropagation(): void
  }

  /** A look of a state (hovered, pressed, focused). */
  export interface Style {
    background?: string
    foreground?: string
    opacity?: number
    cornerRadius?: Corners
    border?: Border
    padding?: Edges
    width?: Length
    height?: Length
    cursor?: string
  }

  export type Length = number | string
  export type Edges =
    | number
    | [number, number]
    | [number, number, number, number]
    | { top?: number; right?: number; bottom?: number; left?: number; horizontal?: number; vertical?: number; start?: number; end?: number }
  export type Corners = number | [number, number, number, number]
  export type Border = [number, string] | { width: number; color: string; placement?: "inside" | "outside" | "center" }
  export type Option = string | { value: string; label: string }

  /** What every element takes: lurq's modifiers, in camelCase. */
  export interface Modifiers {
    key?: string | number
    /** The node's `id`. */
    id?: string
    /** The node's `class`. */
    class?: string | string[]
    /** The node's `spacing`. */
    spacing?: Length
    /** The node's `align_items`. */
    alignItems?: "start" | "center" | "end" | "stretch"
    /** The node's `justify`. */
    justify?: "start" | "end" | "center" | "spaceBetween" | "spaceAround" | "spaceEvenly"
    /** The node's `wrap`. */
    wrap?: boolean
    /** The node's `stack_align`. */
    stackAlign?: "topStart" | "topCenter" | "topEnd" | "centerStart" | "center" | "centerEnd" | "bottomStart" | "bottomCenter" | "bottomEnd"
    /** The node's `size`. */
    size?: [Length, Length]
    /** The node's `width`. */
    width?: Length
    /** The node's `height`. */
    height?: Length
    /** The node's `min_width`. */
    minWidth?: Length
    /** The node's `aspect_ratio`. */
    aspectRatio?: number
    /** The node's `max_width`. */
    maxWidth?: Length
    /** The node's `min_height`. */
    minHeight?: Length
    /** The node's `max_height`. */
    maxHeight?: Length
    /** The node's `min_size`. */
    minSize?: [Length, Length]
    /** The node's `max_size`. */
    maxSize?: [Length, Length]
    /** The node's `padding_left`. */
    paddingLeft?: Length
    /** The node's `padding_right`. */
    paddingRight?: Length
    /** The node's `padding_start`. */
    paddingStart?: Length
    /** The node's `padding_end`. */
    paddingEnd?: Length
    /** The node's `padding_top`. */
    paddingTop?: Length
    /** The node's `padding_bottom`. */
    paddingBottom?: Length
    /** The node's `padding_horizontal`. */
    paddingHorizontal?: Length
    /** The node's `padding_vertical`. */
    paddingVertical?: Length
    /** The node's `padding`. */
    padding?: Edges
    /** The node's `padding_custom`. */
    paddingCustom?: Edges
    /** The node's `frame`. */
    frame?: { width?: Length; height?: Length; minWidth?: Length; maxWidth?: Length; minHeight?: Length; maxHeight?: Length; aspectRatio?: number }
    /** The node's `offset`. */
    offset?: [number, number]
    /** The node's `offset_by_size`. */
    offsetBySize?: [number, number]
    /** The node's `relative`. */
    relative?: [number, number]
    /** The node's `absolute`. */
    absolute?: [number, number, Length, Length]
    /** The node's `absolute_position`. */
    absolutePosition?: [number, number]
    /** The node's `sticky`. */
    sticky?: { top?: number; right?: number; bottom?: number; left?: number }
    /** The node's `image_anchor`. */
    imageAnchor?: [number, number]
    /** The node's `fills_viewport_width`. */
    fillsViewportWidth?: boolean
    /** The node's `fits_viewport_width`. */
    fitsViewportWidth?: boolean
    /** The node's `scrollbars_clear_of_sticky`. */
    scrollbarsClearOfSticky?: boolean
    /** The node's `reserve_bar_across`. */
    reserveBarAcross?: boolean
    /** The node's `wheel_across`. */
    wheelAcross?: boolean
    /** The node's `track_span`. */
    trackSpan?: number
    /** The node's `align`. */
    align?: "start" | "center" | "end" | "stretch"
    /** The node's `flex`. */
    flex?: number
    /** The node's `flex_shrink`. */
    flexShrink?: number
    /** The node's `flex_full`. */
    flexFull?: [number, number, number | null]
    /** The node's `shrink_order`. */
    shrinkOrder?: number
    /** The node's `shrink_limit`. */
    shrinkLimit?: "minSize" | "content" | "contentFirst" | "drop"
    /** The node's `shrink_drop_below`. */
    shrinkDropBelow?: number
    /** The node's `shrink_then`. */
    shrinkThen?: [number, "minSize" | "content" | "contentFirst" | "drop"]
    /** The node's `drop_marker`. */
    dropMarker?: boolean
    /** The node's `background`. */
    background?: string
    /** The node's `background_gradient`. */
    backgroundGradient?: { kind?: "linear" | "radial" | "conic"; angle?: number; stops?: string | string[]; center?: [number, number] | number }
    /** The node's `foreground`. */
    foreground?: string
    /** The node's `outline`. */
    outline?: { width?: number; color?: string; offset?: number }
    /** The node's `caret_color`. */
    caretColor?: string
    /** The node's `selection_color`. */
    selectionColor?: string
    /** The node's `text_input_caret_mode`. */
    textInputCaretMode?: "persistent" | "blinking"
    /** The node's `corner_radius`. */
    cornerRadius?: Corners
    /** The node's `corner_radius_custom`. */
    cornerRadiusCustom?: Corners
    /** The node's `corner_radius_top_left`. */
    cornerRadiusTopLeft?: number
    /** The node's `corner_radius_top_right`. */
    cornerRadiusTopRight?: number
    /** The node's `corner_radius_bottom_right`. */
    cornerRadiusBottomRight?: number
    /** The node's `corner_radius_bottom_left`. */
    cornerRadiusBottomLeft?: number
    /** The node's `rounded`. */
    rounded?: number
    /** The node's `border_inside`. */
    borderInside?: [number, string]
    /** The node's `border_outside`. */
    borderOutside?: [number, string]
    /** The node's `border_center`. */
    borderCenter?: [number, string]
    /** The node's `border`. */
    border?: Border
    /** The node's `border_custom`. */
    borderCustom?: { top?: Border; right?: Border; bottom?: Border; left?: Border }
    /** The node's `border_top`. */
    borderTop?: Border
    /** The node's `border_right`. */
    borderRight?: Border
    /** The node's `border_bottom`. */
    borderBottom?: Border
    /** The node's `border_left`. */
    borderLeft?: Border
    /** The node's `box_shadow`. */
    boxShadow?: { offsetX?: number; offsetY?: number; blur?: number; spread?: number; color?: string; inset?: boolean }
    /** The node's `cursor`. */
    cursor?: "default" | "contextMenu" | "help" | "pointer" | "progress" | "wait" | "cell" | "crosshair" | "text" | "verticalText" | "alias" | "copy" | "move" | "noDrop" | "notAllowed" | "grab" | "grabbing" | "eResize" | "nResize" | "neResize" | "nwResize" | "sResize" | "seResize" | "swResize" | "wResize" | "ewResize" | "nsResize" | "neswResize" | "nwseResize" | "colResize" | "rowResize" | "allScroll" | "zoomIn" | "zoomOut" | "dndAsk" | "allResize" | "none"
    /** The node's `background_size`. */
    backgroundSize?: "stretch" | "cover" | "contain" | "natural"
    /** The node's `background_cover`. */
    backgroundCover?: boolean
    /** The node's `background_contain`. */
    backgroundContain?: boolean
    /** The node's `hovered_style`. */
    hoveredStyle?: Style
    /** The node's `active_style`. */
    activeStyle?: Style
    /** The node's `focused_style`. */
    focusedStyle?: Style
    /** The node's `focus_visible_style`. */
    focusVisibleStyle?: Style
    /** The node's `drag_over_style`. */
    dragOverStyle?: Style
    /** The node's `hovered`. */
    hovered?: Style
    /** The node's `active`. */
    active?: Style
    /** The node's `focused`. */
    focused?: Style
    /** The node's `focus_visible`. */
    focusVisible?: Style
    /** The node's `drag_over`. */
    dragOver?: Style
    /** The node's `disabled`. */
    disabled?: boolean
    /** Takes the node and everything in it out of the focus and the pointer: Tab and a focus group's keys pass it by, no focus request reaches it, no pointer hits it, and the focus in it leaves when it becomes inert. It is painted as before. A splitter's closed pane is inert. */
    inert?: boolean
    /** While the node is in the tree it takes every key of the window before anything else does: its own `on_key_down` and `on_key_up` handlers alone are told of a key, and nothing the window does with a key is done (Tab, Enter, Escape, the arrows of a focus group, a menu's Alt, typing in an input, the handlers of every other node, the accelerators of the app's menu). A shortcut recorder while it records. */
    capturesKeys?: boolean
    /** While the focus is on the node or in it, the node and its subtree hear a key before the rest of the tree, and a key a handler of theirs stops (`stop_propagation`) the rest of the tree does not hear. What the window does with the key by default is done as before, unless a handler prevents it. A panel over the page whose keys are its own while it has the focus: its Enter and its Escape are not also a dialog's under it. */
    keysFirst?: boolean
    /** What the node gives a form under its `name` where its kind gives nothing of its own (a text input gives its text, a checkbox `on`): a control of the design system that is no engine control, as a shortcut recorder's `Ctrl+Shift+P`. */
    formValue?: string | null
    /** What a selection over the node copies where it stands in a line of rich text, as an object of it. */
    copyText?: string | null
    /** The node's `disabled_style`. */
    disabledStyle?: Style
    /** The node's `when_disabled`. */
    whenDisabled?: Style
    /** The node's `within_style`. */
    withinStyle?: Style
    /** The node's `within_hovered_style`. */
    withinHoveredStyle?: Style
    /** The node's `within_pressed_style`. */
    withinPressedStyle?: Style
    /** The node's `interaction_group`. */
    interactionGroup?: boolean
    /** Draws the boxes of the node and of everything in it on whole device pixels: each edge of a fill or a border is moved to the device pixel nearest it when the frame is painted, so that at a scale that is no whole number (150%) an edge is crisp and not a column of half covered pixels. Two boxes that meet still meet. What is laid out, and what a pointer hits, is as before; a text, an image and a box that is turned are drawn where they are. */
    snapToPixels?: boolean
    /** Paints what the node holds again and again across its box; see `crate::layout::Repeat`. */
    repeat?: { gapX?: number; gapY?: number; stagger?: number } | null
    /** Says the element is one of the window's controls, in a title bar the app draws itself: the control that minimizes the window, maximizes it (or restores it) or closes it. The shell tells the system so, which on Windows answers the system's hit test with the minimize, the maximize or the close button where the element is laid out and nothing covers it, so that Windows 11 opens its snap layouts over the maximize control. The element is otherwise as before: its states, its `on_click`, its cursor and its keys are its own. On other platforms this does nothing. */
    windowControl?: "minimize" | "maximize" | "close"
    /** The node's `on_click`. */
    onClick?: (event: MouseEvent) => void
    /** The node's `off_click`. */
    offClick?: (event: MouseEvent) => void
    /** The node's `on_mouse_click`. */
    onMouseClick?: ["left" | "right" | "middle" | "back" | "forward", (event: MouseEvent) => void]
    /** The node's `off_mouse_click`. */
    offMouseClick?: ["left" | "right" | "middle" | "back" | "forward", (event: MouseEvent) => void]
    /** The node's `on_dblclick`. */
    onDblclick?: (event: MouseEvent) => void
    /** The node's `off_dblclick`. */
    offDblclick?: (event: MouseEvent) => void
    /** The node's `on_mouse_down`. */
    onMouseDown?: (event: MouseEvent) => void
    /** The node's `off_mouse_down`. */
    offMouseDown?: (event: MouseEvent) => void
    /** The node's `on_mouse_up`. */
    onMouseUp?: (event: MouseEvent) => void
    /** The node's `off_mouse_up`. */
    offMouseUp?: (event: MouseEvent) => void
    /** The node's `on_mouse_move`. */
    onMouseMove?: (event: MouseEvent) => void
    /** The node's `off_mouse_move`. */
    offMouseMove?: (event: MouseEvent) => void
    /** The node's `start_drag_buttons`. */
    startDragButtons?: string | string[]
    /** The node's `finger_drags`. */
    fingerDrags?: boolean
    /** The node's `drag_autoscroll`. */
    dragAutoscroll?: boolean
    /** The node's `on_drag_start`. */
    onDragStart?: (event: { x: number; y: number; startX: number; startY: number; deltaX: number; deltaY: number; totalDeltaX: number; totalDeltaY: number; button: string; outsideWindow: boolean; preventDefault(): void; stopPropagation(): void }) => void
    /** The node's `off_drag_start`. */
    offDragStart?: (event: { x: number; y: number; startX: number; startY: number; deltaX: number; deltaY: number; totalDeltaX: number; totalDeltaY: number; button: string; outsideWindow: boolean; preventDefault(): void; stopPropagation(): void }) => void
    /** The node's `on_drag_move`. */
    onDragMove?: (event: { x: number; y: number; startX: number; startY: number; deltaX: number; deltaY: number; totalDeltaX: number; totalDeltaY: number; button: string; outsideWindow: boolean; preventDefault(): void; stopPropagation(): void }) => void
    /** The node's `off_drag_move`. */
    offDragMove?: (event: { x: number; y: number; startX: number; startY: number; deltaX: number; deltaY: number; totalDeltaX: number; totalDeltaY: number; button: string; outsideWindow: boolean; preventDefault(): void; stopPropagation(): void }) => void
    /** The node's `on_drag_end`. */
    onDragEnd?: (event: { x: number; y: number; startX: number; startY: number; deltaX: number; deltaY: number; totalDeltaX: number; totalDeltaY: number; button: string; outsideWindow: boolean; preventDefault(): void; stopPropagation(): void }) => void
    /** The node's `off_drag_end`. */
    offDragEnd?: (event: { x: number; y: number; startX: number; startY: number; deltaX: number; deltaY: number; totalDeltaX: number; totalDeltaY: number; button: string; outsideWindow: boolean; preventDefault(): void; stopPropagation(): void }) => void
    /** The node's `on_drop`. */
    onDrop?: (event: { x: number; y: number; startX: number; startY: number; totalDeltaX: number; totalDeltaY: number; button: string; preventDefault(): void; stopPropagation(): void }) => void
    /** The node's `off_drop`. */
    offDrop?: (event: { x: number; y: number; startX: number; startY: number; totalDeltaX: number; totalDeltaY: number; button: string; preventDefault(): void; stopPropagation(): void }) => void
    /** The node's `on_file_drag_enter`. */
    onFileDragEnter?: (event: { x: number; y: number; paths: string[]; preventDefault(): void; stopPropagation(): void }) => void
    /** The node's `off_file_drag_enter`. */
    offFileDragEnter?: (event: { x: number; y: number; paths: string[]; preventDefault(): void; stopPropagation(): void }) => void
    /** The node's `on_file_drag_over`. */
    onFileDragOver?: (event: { x: number; y: number; paths: string[]; preventDefault(): void; stopPropagation(): void }) => void
    /** The node's `off_file_drag_over`. */
    offFileDragOver?: (event: { x: number; y: number; paths: string[]; preventDefault(): void; stopPropagation(): void }) => void
    /** The node's `on_file_drag_leave`. */
    onFileDragLeave?: () => void
    /** The node's `off_file_drag_leave`. */
    offFileDragLeave?: () => void
    /** The node's `on_file_drop`. */
    onFileDrop?: (event: { x: number; y: number; paths: string[]; preventDefault(): void; stopPropagation(): void }) => void
    /** The node's `off_file_drop`. */
    offFileDrop?: (event: { x: number; y: number; paths: string[]; preventDefault(): void; stopPropagation(): void }) => void
    /** The node's `on_paste`. */
    onPaste?: (event: { text: string | null; markdown: string | null; files: string[]; preventDefault(): void; stopPropagation(): void }) => void
    /** The node's `off_paste`. */
    offPaste?: (event: { text: string | null; markdown: string | null; files: string[]; preventDefault(): void; stopPropagation(): void }) => void
    /** The node's `on_copy`. */
    onCopy?: (event: { text: string | null; cut: boolean; preventDefault(): void; stopPropagation(): void }) => void
    /** The node's `off_copy`. */
    offCopy?: (event: { text: string | null; cut: boolean; preventDefault(): void; stopPropagation(): void }) => void
    /** The node's `on_undo`. */
    onUndo?: (event: { command: string; preventDefault(): void; stopPropagation(): void }) => void
    /** The node's `off_undo`. */
    offUndo?: (event: { command: string; preventDefault(): void; stopPropagation(): void }) => void
    /** The node's `on_redo`. */
    onRedo?: (event: { command: string; preventDefault(): void; stopPropagation(): void }) => void
    /** The node's `off_redo`. */
    offRedo?: (event: { command: string; preventDefault(): void; stopPropagation(): void }) => void
    /** The node's `on_select_all`. */
    onSelectAll?: (event: { command: string; preventDefault(): void; stopPropagation(): void }) => void
    /** The node's `off_select_all`. */
    offSelectAll?: (event: { command: string; preventDefault(): void; stopPropagation(): void }) => void
    /** The node's `on_mouse_enter`. */
    onMouseEnter?: () => void
    /** The node's `off_mouse_enter`. */
    offMouseEnter?: () => void
    /** The node's `on_mouse_leave`. */
    onMouseLeave?: () => void
    /** The node's `off_mouse_leave`. */
    offMouseLeave?: () => void
    /** The node's `on_key_down`. */
    onKeyDown?: (event: KeyEvent) => void
    /** The node's `off_key_down`. */
    offKeyDown?: (event: KeyEvent) => void
    /** The node's `on_key_up`. */
    onKeyUp?: (event: KeyEvent) => void
    /** The node's `off_key_up`. */
    offKeyUp?: (event: KeyEvent) => void
    /** The node's `on_focus`. */
    onFocus?: () => void
    /** The node's `off_focus`. */
    offFocus?: () => void
    /** The node's `on_blur`. */
    onBlur?: () => void
    /** The node's `off_blur`. */
    offBlur?: () => void
    /** The node's `on_scroll`. */
    onScroll?: (event: { x: number; y: number; deltaX: number; deltaY: number; phase: string; source: string; shift: boolean; ctrl: boolean; alt: boolean; meta: boolean; notched: boolean; preventDefault(): void; stopPropagation(): void }) => void
    /** The node's `off_scroll`. */
    offScroll?: (event: { x: number; y: number; deltaX: number; deltaY: number; phase: string; source: string; shift: boolean; ctrl: boolean; alt: boolean; meta: boolean; notched: boolean; preventDefault(): void; stopPropagation(): void }) => void
    /** The node's `on_wheel`. */
    onWheel?: (event: { x: number; y: number; deltaX: number; deltaY: number; phase: string; source: string; shift: boolean; ctrl: boolean; alt: boolean; meta: boolean; notched: boolean; preventDefault(): void; stopPropagation(): void }) => void
    /** The node's `off_wheel`. */
    offWheel?: (event: { x: number; y: number; deltaX: number; deltaY: number; phase: string; source: string; shift: boolean; ctrl: boolean; alt: boolean; meta: boolean; notched: boolean; preventDefault(): void; stopPropagation(): void }) => void
    /** The node's `on_scroll_start`. */
    onScrollStart?: (event: { x: number; y: number; deltaX: number; deltaY: number; phase: string; source: string; shift: boolean; ctrl: boolean; alt: boolean; meta: boolean; notched: boolean; preventDefault(): void; stopPropagation(): void }) => void
    /** The node's `off_scroll_start`. */
    offScrollStart?: (event: { x: number; y: number; deltaX: number; deltaY: number; phase: string; source: string; shift: boolean; ctrl: boolean; alt: boolean; meta: boolean; notched: boolean; preventDefault(): void; stopPropagation(): void }) => void
    /** The node's `on_scroll_end`. */
    onScrollEnd?: (event: { x: number; y: number; deltaX: number; deltaY: number; phase: string; source: string; shift: boolean; ctrl: boolean; alt: boolean; meta: boolean; notched: boolean; preventDefault(): void; stopPropagation(): void }) => void
    /** The node's `off_scroll_end`. */
    offScrollEnd?: (event: { x: number; y: number; deltaX: number; deltaY: number; phase: string; source: string; shift: boolean; ctrl: boolean; alt: boolean; meta: boolean; notched: boolean; preventDefault(): void; stopPropagation(): void }) => void
    /** The node's `on_scroll_reach_top`. */
    onScrollReachTop?: (event: { x: number; y: number; deltaX: number; deltaY: number; phase: string; source: string; shift: boolean; ctrl: boolean; alt: boolean; meta: boolean; notched: boolean; preventDefault(): void; stopPropagation(): void }) => void
    /** The node's `off_scroll_reach_top`. */
    offScrollReachTop?: (event: { x: number; y: number; deltaX: number; deltaY: number; phase: string; source: string; shift: boolean; ctrl: boolean; alt: boolean; meta: boolean; notched: boolean; preventDefault(): void; stopPropagation(): void }) => void
    /** The node's `on_scroll_reach_bottom`. */
    onScrollReachBottom?: (event: { x: number; y: number; deltaX: number; deltaY: number; phase: string; source: string; shift: boolean; ctrl: boolean; alt: boolean; meta: boolean; notched: boolean; preventDefault(): void; stopPropagation(): void }) => void
    /** The node's `off_scroll_reach_bottom`. */
    offScrollReachBottom?: (event: { x: number; y: number; deltaX: number; deltaY: number; phase: string; source: string; shift: boolean; ctrl: boolean; alt: boolean; meta: boolean; notched: boolean; preventDefault(): void; stopPropagation(): void }) => void
    /** The scroll container came to rest on another page, a page being as long as its viewport: the handler is given the page, counted from 0, along the way the container scrolls (down, where it scrolls both ways). Called once when the content has stopped there, whatever took it: a finger and the snap after it (`ScrollState::set_paging`), a wheel, the keys, the bar, an offset the app set. Not while the content is between two pages on its way. */
    onPageChange?: (event: { page: number; preventDefault(): void; stopPropagation(): void }) => void
    /** The node's `off_page_change`. */
    offPageChange?: (event: { page: number; preventDefault(): void; stopPropagation(): void }) => void
    /** The node's `on_history_swipe`. */
    onHistorySwipe?: (event: { direction: string; x: number; y: number; preventDefault(): void; stopPropagation(): void }) => void
    /** The node's `off_history_swipe`. */
    offHistorySwipe?: (event: { direction: string; x: number; y: number; preventDefault(): void; stopPropagation(): void }) => void
    /** The node's `on_history_back`. */
    onHistoryBack?: (event: { command: string; source: string; preventDefault(): void; stopPropagation(): void }) => void
    /** The node's `off_history_back`. */
    offHistoryBack?: (event: { command: string; source: string; preventDefault(): void; stopPropagation(): void }) => void
    /** The node's `on_history_forward`. */
    onHistoryForward?: (event: { command: string; source: string; preventDefault(): void; stopPropagation(): void }) => void
    /** The node's `off_history_forward`. */
    offHistoryForward?: (event: { command: string; source: string; preventDefault(): void; stopPropagation(): void }) => void
    /** The node's `on_touch_start`. */
    onTouchStart?: (event: { id: number; phase: string; x: number; y: number; force: number | null; preventDefault(): void; stopPropagation(): void }) => void
    /** The node's `off_touch_start`. */
    offTouchStart?: (event: { id: number; phase: string; x: number; y: number; force: number | null; preventDefault(): void; stopPropagation(): void }) => void
    /** The node's `on_touch_move`. */
    onTouchMove?: (event: { id: number; phase: string; x: number; y: number; force: number | null; preventDefault(): void; stopPropagation(): void }) => void
    /** The node's `off_touch_move`. */
    offTouchMove?: (event: { id: number; phase: string; x: number; y: number; force: number | null; preventDefault(): void; stopPropagation(): void }) => void
    /** The node's `on_touch_end`. */
    onTouchEnd?: (event: { id: number; phase: string; x: number; y: number; force: number | null; preventDefault(): void; stopPropagation(): void }) => void
    /** The node's `off_touch_end`. */
    offTouchEnd?: (event: { id: number; phase: string; x: number; y: number; force: number | null; preventDefault(): void; stopPropagation(): void }) => void
    /** The node's `on_touch_cancel`. */
    onTouchCancel?: (event: { id: number; phase: string; x: number; y: number; force: number | null; preventDefault(): void; stopPropagation(): void }) => void
    /** The node's `off_touch_cancel`. */
    offTouchCancel?: (event: { id: number; phase: string; x: number; y: number; force: number | null; preventDefault(): void; stopPropagation(): void }) => void
    /** The node's `on_long_press`. */
    onLongPress?: (event: { x: number; y: number; preventDefault(): void; stopPropagation(): void }) => void
    /** The node's `off_long_press`. */
    offLongPress?: (event: { x: number; y: number; preventDefault(): void; stopPropagation(): void }) => void
    /** The node's `on_pinch`. */
    onPinch?: (event: { phase: string; scale: number; delta: number; x: number; y: number; preventDefault(): void; stopPropagation(): void }) => void
    /** The node's `off_pinch`. */
    offPinch?: (event: { phase: string; scale: number; delta: number; x: number; y: number; preventDefault(): void; stopPropagation(): void }) => void
    /** The node's `on_rotate`. */
    onRotate?: (event: { phase: string; rotation: number; delta: number; x: number; y: number; preventDefault(): void; stopPropagation(): void }) => void
    /** The node's `off_rotate`. */
    offRotate?: (event: { phase: string; rotation: number; delta: number; x: number; y: number; preventDefault(): void; stopPropagation(): void }) => void
    /** The node's `on_tap`. */
    onTap?: (event: { fingers: number; count: number; x: number; y: number; preventDefault(): void; stopPropagation(): void }) => void
    /** The node's `off_tap`. */
    offTap?: (event: { fingers: number; count: number; x: number; y: number; preventDefault(): void; stopPropagation(): void }) => void
    /** The node's `on_double_tap`. */
    onDoubleTap?: (event: { fingers: number; count: number; x: number; y: number; preventDefault(): void; stopPropagation(): void }) => void
    /** The node's `off_double_tap`. */
    offDoubleTap?: (event: { fingers: number; count: number; x: number; y: number; preventDefault(): void; stopPropagation(): void }) => void
    /** The node's `on_swipe`. */
    onSwipe?: (event: { direction: string; fingers: number; velocity: number; x: number; y: number; preventDefault(): void; stopPropagation(): void }) => void
    /** The node's `off_swipe`. */
    offSwipe?: (event: { direction: string; fingers: number; velocity: number; x: number; y: number; preventDefault(): void; stopPropagation(): void }) => void
    /** The node's `on_pan`. */
    onPan?: (event: { phase: string; fingers: number; translationX: number; translationY: number; deltaX: number; deltaY: number; velocityX: number; velocityY: number; x: number; y: number; preventDefault(): void; stopPropagation(): void }) => void
    /** The node's `off_pan`. */
    offPan?: (event: { phase: string; fingers: number; translationX: number; translationY: number; deltaX: number; deltaY: number; velocityX: number; velocityY: number; x: number; y: number; preventDefault(): void; stopPropagation(): void }) => void
    /** The node's `on_edge_pan`. */
    onEdgePan?: (event: { phase: string; edge: string; translation: number; velocity: number; x: number; y: number; preventDefault(): void; stopPropagation(): void }) => void
    /** The node's `off_edge_pan`. */
    offEdgePan?: (event: { phase: string; edge: string; translation: number; velocity: number; x: number; y: number; preventDefault(): void; stopPropagation(): void }) => void
    /** The node's `opacity`. */
    opacity?: number
    /** The node's `blur`. */
    blur?: number
    /** The node's `backdrop_blur`. */
    backdropBlur?: number
    /** The node's `glass`. */
    glass?: { blur?: number; bend?: number; bezel?: number; dispersion?: number; saturation?: number; brightness?: number; tint?: string; rim?: number; glow?: number; amount?: number; ink?: string; interactive?: boolean; follows?: "backdrop" | "appearance" }
    /** The node's `glass_container`. */
    glassContainer?: number
    /** The node's `backdrop_group`. */
    backdropGroup?: number
    /** The node's `transform`. */
    transform?: { translate?: [number, number] | number; scale?: number; rotate?: number; skew?: [number, number] | number }
    /** The node's `transition`. */
    transition?: { duration?: number; delay?: number; easing?: "linear" | "ease" | "easeIn" | "easeOut" | "easeInOut"; property?: "backgroundColor" | "borderColor" | "width" | "height" | "opacity" | "blur" | "backdropBlur" | "offsetX" | "offsetY" | "transform" | "foreground" | "outline" | "boxShadow" | "glass" }
    /** The node's `animation`. */
    animation?: { keyframes?: number; duration?: number; delay?: number; easing?: "linear" | "ease" | "easeIn" | "easeOut" | "easeInOut"; direction?: "normal" | "reverse" | "alternate" | "alternateReverse"; fillMode?: "none" | "forwards" | "backwards" | "both"; iterations?: number; playsWithParent?: boolean }
    /** The node's `exit_animation`. */
    exitAnimation?: { keyframes?: number; duration?: number; delay?: number; easing?: "linear" | "ease" | "easeIn" | "easeOut" | "easeInOut"; direction?: "normal" | "reverse" | "alternate" | "alternateReverse"; fillMode?: "none" | "forwards" | "backwards" | "both"; iterations?: number; playsWithParent?: boolean }
    /** The node's `presence`. */
    presence?: boolean
    /** The node's `scrollbar`. */
    scrollbar?: { width?: number; minThumbLength?: number; trackColor?: string; thumbColor?: string; thumbHoveredColor?: string; thumbPressedColor?: string; thumbInset?: number; thumbRadius?: number; trackRadius?: number; padding?: number; visible?: "auto" | "always" | "never" | "onHover" | "whileScrolling"; fadeDelay?: number; fadeDuration?: number }
    /** The node's `scrollbar_hovered`. */
    scrollbarHovered?: { width?: number; minThumbLength?: number; trackColor?: string; thumbColor?: string; thumbHoveredColor?: string; thumbPressedColor?: string; thumbInset?: number; thumbRadius?: number; trackRadius?: number; padding?: number; visible?: "auto" | "always" | "never" | "onHover" | "whileScrolling"; fadeDelay?: number; fadeDuration?: number }
    /** The node's `culling`. */
    culling?: boolean
    /** The node's `middle_button_autoscroll`. */
    middleButtonAutoscroll?: boolean
    /** The node's `hit_test`. */
    hitTest?: "auto" | "none" | "contentOnly"
    /** The node's `pointer_events_none`. */
    pointerEventsNone?: boolean
    /** The node's `ref_element`. */
    refElement?: ElementRef
    /** The node's `focusable`. */
    focusable?: boolean
    /** The node's `tab_index`. */
    tabIndex?: number
    /** The node's `focus_group`. */
    focusGroup?: { axis?: "horizontal" | "vertical" | "both" | "none"; wrap?: boolean; activate?: boolean; followPointer?: boolean; typeahead?: boolean; nested?: boolean; menuRow?: boolean; pages?: boolean; shiftExtends?: boolean; panelRow?: boolean; oneStop?: boolean }
    /** The node's `focus_entry`. */
    focusEntry?: boolean
    /** The node's `stops_inside`. */
    stopsInside?: boolean
    /** The node's `autofocus`. */
    autofocus?: boolean
    /** The node's `focus_label`. */
    focusLabel?: string
    /** The node's `focus_level`. */
    focusLevel?: number
    /** The node's `focus_row`. */
    focusRow?: number
    /** The node's `focus_column`. */
    focusColumn?: number
    /** The node's `button_kind`. */
    buttonKind?: "button" | "submit"
    /** The node's `name`. */
    name?: string
    /** The node's `text_wrap`. */
    textWrap?: boolean
    /** The node's `text_overflow`. */
    textOverflow?: "clip" | "ellipsis" | "ellipsisStart" | "ellipsisMiddle"
    /** The node's `selectable`. */
    selectable?: boolean
    /** The node's `text_transform_mode`. */
    textTransformMode?: "bitmap" | "rasterized"
    /** The node's `text_variant`. */
    textVariant?: "heading" | "title" | "body" | "description" | "caption" | "label" | "fieldLabel" | "button" | "link" | "mono" | "heading1" | "heading2" | "heading3" | "heading4" | "heading5" | "heading6" | "prose" | "article"
    /** The node's `text_color`. */
    textColor?: string
    /** The node's `text_shadow`. */
    textShadow?: { offsetX?: number; offsetY?: number; blurRadius?: number; color?: string }
    /** The node's `text_underline`. */
    textUnderline?: { color?: string; thickness?: number; offset?: number }
    /** The node's `text_strikethrough`. */
    textStrikethrough?: { color?: string; thickness?: number }
    /** The node's `text_max_lines`. */
    textMaxLines?: number
    /** The node's `text_align`. */
    textAlign?: "start" | "left" | "center" | "right" | "justified" | "end"
    /** The node's `on_input`. */
    onInput?: (event: { oldValue: string; newValue: string; preventDefault(): void; stopPropagation(): void }) => void
    /** The node's `off_input`. */
    offInput?: (event: { oldValue: string; newValue: string; preventDefault(): void; stopPropagation(): void }) => void
    /** The node's `placeholder`. */
    placeholder?: string
    /** The node's `text_input_overflow`. */
    textInputOverflow?: "multiline" | "scroll"
    /** The node's `text_input_unfocused_overflow_anchor`. */
    textInputUnfocusedOverflowAnchor?: "start" | "end"
    /** The node's `text_input_mask`. */
    textInputMask?: boolean
    /** The node's `text_input_mask_char`. */
    textInputMaskChar?: string
    /** The node's `text_input_unmask`. */
    textInputUnmask?: boolean
    /** The node's `text_input_keyboard`. */
    textInputKeyboard?: "text" | "email" | "url" | "number" | "decimal" | "phone" | "search" | "none"
    /** The node's `text_input_return_key`. */
    textInputReturnKey?: "default" | "done" | "go" | "next" | "search" | "send"
    /** The node's `text_input_reveal_on_focus`. */
    textInputRevealOnFocus?: "withKeyboard" | "always" | "never"
    /** The node's `text_input_content`. */
    textInputContent?: "auto" | "none" | "name" | "email" | "username" | "password" | "newPassword" | "oneTimeCode" | "phone" | "url"
    /** The node's `text_input_style`. */
    textInputStyle?: { fontFamily?: string; fontSize?: number; lineHeight?: number; weight?: number; style?: "normal" | "italic"; textAlign?: "start" | "left" | "center" | "right" | "justified" | "end"; letterSpacing?: number; color?: string; shadow?: { offsetX?: number; offsetY?: number; blurRadius?: number; color?: string }; underline?: { color?: string; thickness?: number; offset?: number }; strikethrough?: { color?: string; thickness?: number }; case?: "asWritten" | "upper" | "lower" }
    /** The node's `text_input_placeholder_style`. */
    textInputPlaceholderStyle?: { fontFamily?: string; fontSize?: number; lineHeight?: number; weight?: number; style?: "normal" | "italic"; textAlign?: "start" | "left" | "center" | "right" | "justified" | "end"; letterSpacing?: number; color?: string; shadow?: { offsetX?: number; offsetY?: number; blurRadius?: number; color?: string }; underline?: { color?: string; thickness?: number; offset?: number }; strikethrough?: { color?: string; thickness?: number }; case?: "asWritten" | "upper" | "lower" }
    /** The node's `text_input_align`. */
    textInputAlign?: "start" | "left" | "center" | "right" | "justified" | "end"
    /** The node's `text_input_rows`. */
    textInputRows?: [number, number]
    /** The node's `text_input_min_rows`. */
    textInputMinRows?: number
    /** The node's `text_input_max_rows`. */
    textInputMaxRows?: number
    /** The node's `text_input_rows_exact`. */
    textInputRowsExact?: number
    /** The node's `range`. */
    range?: [number, number]
    /** The node's `range_f32`. */
    rangeF32?: [number, number]
    /** The node's `slider_step`. */
    sliderStep?: number
    /** The node's `slider_orientation`. */
    sliderOrientation?: "horizontal" | "vertical"
    /** The node's `slider_track_style`. */
    sliderTrackStyle?: { width?: number; height?: number; background?: string; cornerRadius?: Corners; border?: Border; outline?: { width?: number; color?: string; offset?: number } }
    /** The node's `slider_track_hovered_style`. */
    sliderTrackHoveredStyle?: { width?: number; height?: number; background?: string; cornerRadius?: Corners; border?: Border; outline?: { width?: number; color?: string; offset?: number } }
    /** The node's `slider_fill_style`. */
    sliderFillStyle?: { width?: number; height?: number; background?: string; cornerRadius?: Corners; border?: Border; outline?: { width?: number; color?: string; offset?: number } }
    /** The node's `slider_fill_hovered_style`. */
    sliderFillHoveredStyle?: { width?: number; height?: number; background?: string; cornerRadius?: Corners; border?: Border; outline?: { width?: number; color?: string; offset?: number } }
    /** The node's `slider_thumb_style`. */
    sliderThumbStyle?: { width?: number; height?: number; background?: string; cornerRadius?: Corners; border?: Border; outline?: { width?: number; color?: string; offset?: number } }
    /** The node's `slider_thumb_hovered_style`. */
    sliderThumbHoveredStyle?: { width?: number; height?: number; background?: string; cornerRadius?: Corners; border?: Border; outline?: { width?: number; color?: string; offset?: number } }
    /** The node's `slider_thumb_focused_style`. */
    sliderThumbFocusedStyle?: { width?: number; height?: number; background?: string; cornerRadius?: Corners; border?: Border; outline?: { width?: number; color?: string; offset?: number } }
    /** The node's `checkbox_box_style`. */
    checkboxBoxStyle?: { width?: number; height?: number; background?: string; cornerRadius?: Corners; border?: Border; indicatorWidth?: number; indicatorHeight?: number }
    /** The node's `checkbox_checked_box_style`. */
    checkboxCheckedBoxStyle?: { width?: number; height?: number; background?: string; cornerRadius?: Corners; border?: Border; indicatorWidth?: number; indicatorHeight?: number }
    /** The node's `checkbox_box_hovered_style`. */
    checkboxBoxHoveredStyle?: { width?: number; height?: number; background?: string; cornerRadius?: Corners; border?: Border; indicatorWidth?: number; indicatorHeight?: number }
    /** The node's `checkbox_checked_box_hovered_style`. */
    checkboxCheckedBoxHoveredStyle?: { width?: number; height?: number; background?: string; cornerRadius?: Corners; border?: Border; indicatorWidth?: number; indicatorHeight?: number }
    /** The node's `checkbox_box_focused_style`. */
    checkboxBoxFocusedStyle?: { width?: number; height?: number; background?: string; cornerRadius?: Corners; border?: Border; indicatorWidth?: number; indicatorHeight?: number }
    /** The node's `clip`. */
    clip?: boolean
    /** The node's `overflow_visible`. */
    overflowVisible?: boolean
    /** The node's `intrinsic`. */
    intrinsic?: [number, number]
  }

  /** Its children side by side. */
  export interface RowProps extends Omit<Modifiers, "spacing" | "alignItems" | "justify" | "wrap"> {
    /** Room between its children. */
    spacing?: number
    /** Where its children stand across it. */
    alignItems?: "start" | "center" | "end" | "stretch"
    /** How its children share its length. */
    justify?: "start" | "end" | "center" | "spaceBetween" | "spaceAround" | "spaceEvenly"
    /** Its children go on to another line when they do not fit. */
    wrap?: boolean
    children?: Child
  }
  export const Row: (props: RowProps) => LurqElement

  /** Its children one under another. */
  export interface ColumnProps extends Omit<Modifiers, "spacing" | "alignItems" | "justify" | "wrap"> {
    /** Room between its children. */
    spacing?: number
    /** Where its children stand across it. */
    alignItems?: "start" | "center" | "end" | "stretch"
    /** How its children share its length. */
    justify?: "start" | "end" | "center" | "spaceBetween" | "spaceAround" | "spaceEvenly"
    /** Its children go on to another line when they do not fit. */
    wrap?: boolean
    children?: Child
  }
  export const Column: (props: ColumnProps) => LurqElement

  /** Its children one over another, the last on top. */
  export interface StackProps extends Omit<Modifiers, "stackAlign"> {
    /** Where its children stand in it. */
    stackAlign?: "topStart" | "topCenter" | "topEnd" | "centerStart" | "center" | "centerEnd" | "bottomStart" | "bottomCenter" | "bottomEnd"
    children?: Child
  }
  export const Stack: (props: StackProps) => LurqElement

  /** A line or a paragraph of text. */
  export interface TextProps extends Omit<Modifiers, "textAlign" | "selectable"> {
    /** What it says. */
    text?: string
    /** The theme's typography it is set in. */
    variant?: "heading" | "title" | "body" | "description" | "caption" | "label" | "fieldLabel" | "button" | "link" | "mono" | "heading1" | "heading2" | "heading3" | "heading4" | "heading5" | "heading6" | "prose" | "article"
    /** How its lines line up. */
    textAlign?: "start" | "left" | "center" | "right" | "justified" | "end"
    /** Its color. */
    color?: string
    /** Stays on one line. */
    nowrap?: boolean
    /** The most lines it takes. */
    maxLines?: number
    /** Can be selected and copied. */
    selectable?: boolean
    children?: string | number | (string | number)[]
  }
  export const Text: (props: TextProps) => LurqElement

  /** A box of its own size and nothing in it. */
  export interface RectProps extends Omit<Modifiers, "width" | "height"> {
    /** Its width. */
    width?: Length
    /** Its height. */
    height?: Length
  }
  export const Rect: (props: RectProps) => LurqElement

  /** Nothing, taking room: with `flex`, what is left of its row or column. */
  export interface SpacerProps extends Modifiers {
  }
  export const Spacer: (props: SpacerProps) => LurqElement

  /** Its child, scrolled up and down when it is taller. */
  export interface ScrollVerticalProps extends Modifiers {
    children?: Child
  }
  export const ScrollVertical: (props: ScrollVerticalProps) => LurqElement

  /** Its child, scrolled sideways when it is wider. */
  export interface ScrollHorizontalProps extends Modifiers {
    children?: Child
  }
  export const ScrollHorizontal: (props: ScrollHorizontalProps) => LurqElement

  /** Its child, scrolled both ways. */
  export interface ScrollBothProps extends Modifiers {
    children?: Child
  }
  export const ScrollBoth: (props: ScrollBothProps) => LurqElement

  /** The engine's text input, unstyled: the signal of its text. */
  export interface TextInputProps extends Omit<Modifiers, "placeholder"> {
    /** The signal of the text it edits. */
    value?: string | Signal<string>
    /** What it shows while it is empty. */
    placeholder?: string
    /** Called with the text typed: with `value` a string, it is the app's to set. */
    onChange?: (text: string) => void
    defaultValue?: string
  }
  export const TextInput: (props: TextInputProps) => LurqElement

  /** The design system's button. */
  export interface ButtonProps extends Omit<Modifiers, "id" | "size" | "disabled" | "onClick"> {
    /** The id of the control itself: what is pressed, typed in and focused. */
    id?: string
    /** Its label: its text children. */
    text?: string
    /** The theme's variant: primary, secondary, ghost, danger… */
    variant?: string
    /** The theme's size: small, medium, large. */
    size?: string
    /** The icon before the label, by name. */
    icon?: string
    /** The icon after the label, by name. */
    trailingIcon?: string
    /** Shows the icon alone; the label is what a reader says. */
    iconOnly?: boolean
    /** Shows that what it does is under way. */
    loading?: boolean
    /** Takes no press. */
    disabled?: boolean
    /** As wide as its parent. */
    fullWidth?: boolean
    /** Pressed. */
    onClick?: (event: MouseEvent) => void
    children?: string | number | (string | number)[]
  }
  export const Button: (props: ButtonProps) => LurqElement

  /** The design system's text field. */
  export interface InputProps extends Omit<Modifiers, "id" | "placeholder" | "size" | "disabled"> {
    /** The id of the control itself: what is pressed, typed in and focused. */
    id?: string
    /** The signal of the text it edits. */
    value?: string | Signal<string>
    /** What it shows while it is empty. */
    placeholder?: string
    /** What a reader says it is, where no field labels it. */
    label?: string
    /** The icon at its start, by name. */
    icon?: string
    /** The theme's size. */
    size?: string
    /** Shows that its value is wrong. */
    invalid?: boolean
    /** Shows a warning. */
    warning?: boolean
    /** Shows that its value is right. */
    valid?: boolean
    /** Can be read and selected, not edited. */
    readOnly?: boolean
    /** Takes no input. */
    disabled?: boolean
    /** As wide as its parent. */
    fullWidth?: boolean
    /** Enter pressed in it. */
    onSubmit?: (value: string) => void
    /** Called with the text typed: with `value` a string, it is the app's to set. */
    onChange?: (text: string) => void
    defaultValue?: string
  }
  export const Input: (props: InputProps) => LurqElement

  /** A control with its label, description and error. */
  export interface FieldProps extends Omit<Modifiers, "disabled"> {
    /** What it asks for. */
    label?: string
    /** A line under the label that says more. */
    description?: string
    /** What is wrong with the value, shown under it. */
    error?: string
    /** Marks it as required. */
    required?: boolean
    /** Marks it as optional. */
    optional?: boolean
    /** Shows that its value is wrong. */
    invalid?: boolean
    /** Shows a warning. */
    warning?: boolean
    /** Shows that its value is right. */
    valid?: boolean
    /** Shows it disabled. */
    disabled?: boolean
    /** As wide as its parent. */
    fullWidth?: boolean
    children?: Child
  }
  export const Field: (props: FieldProps) => LurqElement

  /** The design system's checkbox. */
  export interface CheckboxProps extends Omit<Modifiers, "id" | "disabled"> {
    /** The id of the control itself: what is pressed, typed in and focused. */
    id?: string
    /** Its label: its text children. */
    text?: string
    /** Whether it is checked, or the signal it is bound to. */
    checked?: boolean | Signal<boolean>
    /** Shows neither checked nor not: some of a group are. */
    indeterminate?: boolean
    /** Shows that its value is wrong. */
    invalid?: boolean
    /** Takes no press. */
    disabled?: boolean
    /** Pressed: what it is to be now. */
    onChange?: (value: boolean) => void
    children?: string | number | (string | number)[]
  }
  export const Checkbox: (props: CheckboxProps) => LurqElement

  /** The design system's switch. */
  export interface SwitchProps extends Omit<Modifiers, "id" | "disabled"> {
    /** The id of the control itself: what is pressed, typed in and focused. */
    id?: string
    /** Its label: its text children. */
    text?: string
    /** Whether it is on, or the signal it is bound to. */
    on?: boolean | Signal<boolean>
    /** Shows that its value is wrong. */
    invalid?: boolean
    /** Takes no press. */
    disabled?: boolean
    /** Pressed: what it is to be now. */
    onChange?: (value: boolean) => void
    children?: string | number | (string | number)[]
  }
  export const Switch: (props: SwitchProps) => LurqElement

  /** The design system's slider. */
  export interface SliderProps extends Omit<Modifiers, "id" | "disabled"> {
    /** The id of the control itself: what is pressed, typed in and focused. */
    id?: string
    /** Its value, or the signal it is bound to. */
    value?: number | Signal<number>
    /** Its least value. */
    min?: number
    /** Its greatest value. */
    max?: number
    /** What its value moves by. */
    step?: number
    /** What a reader says it is. */
    label?: string
    /** Takes no input. */
    disabled?: boolean
    /** Moved: its new value. */
    onChange?: (value: number) => void
    /** Let go: its value. */
    onChangeEnd?: (value: number) => void
  }
  export const Slider: (props: SliderProps) => LurqElement

  /** The design system's select: one of its options. */
  export interface SelectProps extends Omit<Modifiers, "placeholder" | "size" | "disabled"> {
    /** The value chosen, or the signal it is bound to. */
    value?: string | Signal<string>
    /** What there is to choose: strings, or maps of value and label. */
    options?: Option[]
    /** What it shows while nothing is chosen. */
    placeholder?: string
    /** What a reader says it is. */
    label?: string
    /** The theme's size. */
    size?: string
    /** Shows that its value is wrong. */
    invalid?: boolean
    /** Takes no input. */
    disabled?: boolean
    /** Has a field to search its options. */
    searchable?: boolean
    /** Chosen: the value. */
    onChange?: (value: string) => void
  }
  export const Select: (props: SelectProps) => LurqElement

  /** The design system's card: a heading and what it holds. */
  export interface CardProps extends Omit<Modifiers, "id" | "size" | "disabled" | "onClick"> {
    /** The id of the control itself: what is pressed, typed in and focused. */
    id?: string
    /** Its heading. */
    title?: string
    /** A short word above its heading. */
    label?: string
    /** A line under its heading. */
    description?: string
    /** The theme's variant. */
    variant?: string
    /** The theme's size. */
    size?: string
    /** Shows it disabled. */
    disabled?: boolean
    /** Pressed, as a whole. */
    onClick?: (event: MouseEvent) => void
    children?: Child
  }
  export const Card: (props: CardProps) => LurqElement

  /** The design system's picture: what its source shows, read and decoded off the UI thread. */
  export interface PictureProps extends Omit<Modifiers, "id" | "width" | "height" | "aspectRatio"> {
    /** The id of the picture itself: what is found and pressed. */
    id?: string
    /** What it shows: an address, a path, bytes. With none it is its box, a glyph and its label. */
    src?: Source
    /** What it is, to a person who does not see it, and in its box while it is not there. */
    label?: string
    /** Nothing a person must know: what reads the screen skips it. */
    decorative?: boolean
    /** Its width; its height follows the picture's ratio unless said. */
    width?: number
    /** Its height. */
    height?: number
    /** The box's width over its height, before the pixels are there. */
    aspectRatio?: number
    /** How the pixels fill the box. */
    fit?: "cover" | "contain" | "fill" | "none"
    /** The box's shape. */
    shape?: "rounded" | "circle"
    /** No corners, no surface behind it: the pixels alone. */
    bare?: boolean
    /** What is said under it: it is then a figure. */
    caption?: string
    /** A press opens it on the whole screen. */
    lightbox?: boolean
    /** Called once its pixels are there. */
    onLoad?: () => void
    /** Called once it did not load, with why. */
    onError?: (why: { kind: string; message: string; status: number | null }) => void
  }
  export const Picture: (props: PictureProps) => LurqElement

  /** The design system's video player, with its controls. */
  export interface VideoPlayerProps extends Omit<Modifiers, "id"> {
    /** The id of the player itself: what is found and pressed. */
    id?: string
    /** What it plays: an address, a path, bytes. Played with the feature `media`. */
    src?: Source
    /** Whether it plays: a boolean the app holds (with `on_playing_change`), or a signal of one it sets. */
    playing?: boolean | Signal<boolean>
    /** Whether it is silent, as `playing` is held. */
    muted?: boolean | Signal<boolean>
    /** It goes on from its start at its end. */
    looped?: boolean
    /** What it is called. */
    title?: string
    /** What is said under its title. */
    description?: string
    /** Called with whether a person makes it play. */
    onPlayingChange?: (value: boolean) => void
    /** Called with whether a person mutes it. */
    onMutedChange?: (value: boolean) => void
    /** Called once it opened and is ready to play. */
    onLoad?: (info: { duration: number | null; width: number | null; height: number | null; sound: boolean }) => void
    /** Called each time it starts moving. */
    onStarted?: () => void
    /** Called each time it played to its end. */
    onEnded?: () => void
    /** Called once it cannot play, with why. */
    onError?: (why: { kind: string; message: string; status: number | null }) => void
    /** Whether its bar and its middle button are drawn. */
    controls?: boolean
    /** Its picture's width over its height: 16 by 9 unless said. */
    aspect?: number
  }
  export const VideoPlayer: (props: VideoPlayerProps) => LurqElement

  /** A video without the player's controls: its picture, as in a feed. */
  export interface VideoProps extends Omit<Modifiers, "id"> {
    /** The id of the player itself: what is found and pressed. */
    id?: string
    /** What it plays: an address, a path, bytes. Played with the feature `media`. */
    src?: Source
    /** Whether it plays: a boolean the app holds (with `on_playing_change`), or a signal of one it sets. */
    playing?: boolean | Signal<boolean>
    /** Whether it is silent, as `playing` is held. */
    muted?: boolean | Signal<boolean>
    /** It goes on from its start at its end. */
    looped?: boolean
    /** What it is called. */
    title?: string
    /** What is said under its title. */
    description?: string
    /** Called with whether a person makes it play. */
    onPlayingChange?: (value: boolean) => void
    /** Called with whether a person mutes it. */
    onMutedChange?: (value: boolean) => void
    /** Called once it opened and is ready to play. */
    onLoad?: (info: { duration: number | null; width: number | null; height: number | null; sound: boolean }) => void
    /** Called each time it starts moving. */
    onStarted?: () => void
    /** Called each time it played to its end. */
    onEnded?: () => void
    /** Called once it cannot play, with why. */
    onError?: (why: { kind: string; message: string; status: number | null }) => void
    /** Whether its bar and its middle button are drawn. */
    controls?: boolean
    /** Its picture's width over its height: 16 by 9 unless said. */
    aspect?: number
  }
  export const Video: (props: VideoProps) => LurqElement

  /** The design system's sound player. */
  export interface AudioPlayerProps extends Omit<Modifiers, "id"> {
    /** The id of the player itself: what is found and pressed. */
    id?: string
    /** What it plays: an address, a path, bytes. Played with the feature `media`. */
    src?: Source
    /** Whether it plays: a boolean the app holds (with `on_playing_change`), or a signal of one it sets. */
    playing?: boolean | Signal<boolean>
    /** Whether it is silent, as `playing` is held. */
    muted?: boolean | Signal<boolean>
    /** It goes on from its start at its end. */
    looped?: boolean
    /** What it is called. */
    title?: string
    /** What is said under its title. */
    description?: string
    /** Called with whether a person makes it play. */
    onPlayingChange?: (value: boolean) => void
    /** Called with whether a person mutes it. */
    onMutedChange?: (value: boolean) => void
    /** Called once it opened and is ready to play. */
    onLoad?: (info: { duration: number | null; width: number | null; height: number | null; sound: boolean }) => void
    /** Called each time it starts moving. */
    onStarted?: () => void
    /** Called each time it played to its end. */
    onEnded?: () => void
    /** Called once it cannot play, with why. */
    onError?: (why: { kind: string; message: string; status: number | null }) => void
    /** Its form: full, compact, voice, mini. */
    variant?: string
  }
  export const AudioPlayer: (props: AudioPlayerProps) => LurqElement

  /** lurq::ui's Table, built from its own setters. */
  export interface TableProps extends Omit<Modifiers, "height" | "maxHeight" | "disabled" | "id" | "focusable"> {
    /** What `Table` needs: its `columns`. */
    columns?: TableColumnOptions | TableColumnOptions[]
    /** What `Table` needs: its `rows`. */
    rows?: any | any[]
    /** What the rows are sorted by: the signal's list of columns, the first first, which a press of a sortable header sets to that column alone (ascending, descending, then none) and a press with Shift adds the column to or turns it in (`TableSort::after_press`). Where it holds more than one, each sorted header shows its place in it. The rows are given in that order by the app (`TableSort::sort_rows`). */
    sort?: (({ column?: string; direction?: "ascending" | "descending" }) | ({ column?: string; direction?: "ascending" | "descending" })[]) | Signal<({ column?: string; direction?: "ascending" | "descending" }) | ({ column?: string; direction?: "ascending" | "descending" })[]>
    /** What the rows are sorted by, as the app holds it: `on_change` is told the next at each press of a sortable header, and the table shows what the app gives it at the next render. */
    sortControlled?: [({ column?: string; direction?: "ascending" | "descending" }) | ({ column?: string; direction?: "ascending" | "descending" })[], (value0: ({ column?: string; direction?: "ascending" | "descending" }) | ({ column?: string; direction?: "ascending" | "descending" })[]) => any]
    /** Called with what the rows are to be sorted by at each press of a sortable header, bound to a signal or not; a second handler is called after the first. Given alone, it makes the headers sortable, and the table shows the sort the app gives it with `sort_controlled`. */
    onSortChange?: (value0: ({ column?: string; direction?: "ascending" | "descending" }) | ({ column?: string; direction?: "ascending" | "descending" })[]) => any
    /** What the rows are filtered by: the signal's filters, a filter for each column filtered, which the table applies to the rows it is given, showing those every filter lets through, in their order. A column says how it is filtered (`TableColumn::filter_text` and the others); a person sets one from the column's menu in a data grid. The count in the footer says how many of all are shown. */
    filters?: ({  }) | Signal<{  }>
    /** What the rows are filtered by, as the app holds it: `on_change` is told the next filters, and the table shows what the app gives it at the next render. */
    filtersControlled?: [{  }, (value0: {  }) => any]
    /** Called with the next filters each time a person changes them, bound to a signal or not; a second handler is called after the first. */
    onFiltersChange?: (value0: {  }) => any
    /** Whether a grid has a row of filters under its header: a filter in the cell of each column that filters (a box for a text, a number or a day, where `>10`, `<5` and `5..20` are ranges; a choice for values and for yes or no). It stays under the header while the rows scroll. */
    filterRow?: boolean
    /** What is searched for in the cells: the signal's query. Every match in the text of a cell of the rows shown is marked as a find marks it (`Highlight`), the current one stronger; F3 and Shift+F3 in the grid, and the find bar's buttons, go to the next and the one before, across rows not built yet, each brought into view. A cell whose content is an element is not searched. */
    search?: string | Signal<string>
    /** What is searched for, as the app holds it: `on_change` is told what the find bar has typed. */
    searchControlled?: [string, (value0: string) => any]
    /** Called with what is searched for each time the find bar's query changes. */
    onSearchChange?: (value0: string) => any
    /** How the query matches: the case of its letters, whole words, a regular expression. Ignoring the case, anywhere in a word, unless told; the find bar's toggles change it. */
    searchOptions?: { matchCase?: boolean; wholeWord?: boolean; regex?: boolean }
    /** Called with how many matches the search has and which is the current one, each time that changes. */
    onMatchesChange?: (value0: { count?: number; current?: number | null }) => any
    /** Whether Ctrl+F (Cmd+F) in the grid opens a find bar over it, its query the grid's search, its count the matches, its arrows the next and the one before. */
    findBar?: boolean
    /** What the grid's find bar is made of besides its query and its matches: its words, the toggles it shows. */
    findBarWith?: FindBarOptions
    /** Called with the sort, the filters and the search the rows are asked by, each time a person changes one, where the app gives the rows on demand (`DataGrid::on_demand`). */
    onQueryChange?: (value0: { sort?: ({ column?: string; direction?: "ascending" | "descending" }) | ({ column?: string; direction?: "ascending" | "descending" })[]; filters?: {  }; search?: string }) => any
    /** The words of rows the app gives on demand: what a range that failed says, and its button. */
    sourceLabels?: { failed?: string; retry?: string }
    /** Whether a grid's column menus have Export, which writes the rows shown or selected out as comma-separated or tab-separated text: on unless told. */
    export?: boolean
    /** Told the text of each export from a grid's menu (`GridExport`): the app saves it, or sends it. Without a handler the text goes on the clipboard. */
    onExport?: (value0: { format?: "csv" | "tsv"; scope?: "shown" | "selected"; text?: string; rows?: number }) => any
    /** The words of the export in a grid's menu. */
    exportLabels?: { export?: string; shownCsv?: string; shownTsv?: string; selectedCsv?: string; selectedTsv?: string }
    /** Every word of filtering: the column menu's items, the filter panel's and the filter row's. */
    filterLabels?: { filter?: string; clearFilter?: string; clearAll?: string; contains?: string; startsWith?: string; equals?: string; atLeast?: string; atMost?: string; from?: string; to?: string; all?: string; yes?: string; no?: string; selectAll?: string; selectNone?: string; placeholder?: string; rangePlaceholder?: string; several?: { one?: string; two?: string; few?: string; many?: string; other?: string } }
    /** The rows that are selected: those whose keys the signal has. The table has a column of checkboxes. The last key is where a range selected with Shift starts. */
    selected?: (number | number[]) | Signal<number | number[]>
    /** The rows that are selected, as the app holds them: `on_change` is told what is to be selected after each press or key that changes it, and the table shows what the app gives it at the next render. */
    selectedControlled?: [number | number[], (value0: number | number[]) => any]
    /** Called with the whole new selection after each press or key that changes it, bound to a signal or not: not for a press that leaves it as it is, nor when the app sets the signal. A second handler is called after the first. It hears a table that is selected (`selected`, `selected_controlled`); alone it selects nothing. */
    onSelectionChange?: (value0: number | number[]) => any
    /** Whether a table whose rows are selected has the column of checkboxes. It has unless told otherwise; without it a row is selected by a press of it, as the board's table shows one. */
    checkboxes?: boolean
    /** Called with the row a press of it is on, whatever it selects. */
    onRowClick?: (value0: number) => any
    /** Called with the row a double press or Enter activates: open what it is. */
    onRowActivate?: (value0: number) => any
    /** Brings the row of `key` into view, once for each new `request`: a mounted table scrolls the least that shows it, as it does for a row the keys go to, and makes it the row Tab stops on. For a row the app selects from outside the table (a thing picked elsewhere): the app counts its askings, and asking again with the same number does nothing, so a person who scrolls away is not brought back at the next render. */
    reveal?: [number, number]
    /** How much room a row takes, whatever the theme is at: tight for much to show, loose for a finger. */
    density?: "compact" | "default" | "comfortable" | "touch"
    /** The table's height: the header stays and the rows scroll in what is left under it. */
    height?: Length
    /** The most the table is high: as high as its rows up to it, and they scroll past it. */
    maxHeight?: Length
    /** The title of the empty state that stands under the header where there are no rows: "No rows" unless told. `empty` puts an element of the app's in its place. */
    emptyText?: string
    /** The name of the header's checkbox, which selects every row: "Select all" unless told. */
    selectAllLabel?: string
    /** The name of a row's checkbox: "Select row" unless told. */
    selectRowLabel?: string
    /** What the footer's count says, given how many rows it shows, how many there are and, where they are selected, how many are (`TableCount`): "24 rows", "3 of 24 rows selected", and filtered "12 of 340 rows" unless told. */
    countText?: (value0: { shown?: number; total?: number; selected?: number | null }) => any
    /** Whether a person makes the columns wider or narrower, each that says nothing of its own (`TableColumn::resizable`): by dragging the end of a column's header, or with Ctrl and Left or Right on it (with Shift, by more). Off unless told. A mounted table keeps the widths it is made; one converted into an element has no resizers. */
    resizable?: boolean
    /** Called with a column's id and its width as a person makes it wider or narrower, at each move; a second handler is called after the first. */
    onColumnResize?: (value0: string, value1: number) => any
    /** Called with a column's id and its width when a person has made it wider or narrower: the end of a drag that changed it, or a key. */
    onColumnResizeEnd?: (value0: string, value1: number) => any
    /** The name of a column's resizer to what reads the tree, given the column's title: "Resize Name" unless told. */
    resizeLabel?: (value0: string) => any
    /** What stands under the header where there are no rows: by default an empty state that says so. */
    empty?: Child
    /** Whether the rows are on their way: the header stays, and rows of skeletons stand where they will be. */
    loading?: boolean
    /** How many rows of skeletons stand while the table is loading: 4 unless it is said. */
    loadingRows?: number
    /** A footer under the rows with the count of them and this pagination at its end. */
    pagination?: Child
    /** Whether the table has a footer that counts its rows: "24 rows", and how many are selected. */
    count?: boolean
    /** How many rows there are in all, where the table shows some of them: a page. */
    total?: number
    /** What the table is called, to what reads the tree of the window. It draws nothing. */
    label?: string
    /** Whether no row and no header takes input. */
    disabled?: boolean
    /** Puts the table in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this table over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the root. A row's element has this id with `-row-` and its place after it, from 0; a header's, `-header-` and its column's id; the header's checkbox `-select-all`. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const Table: (props: TableProps) => LurqElement

  /** lurq::ui's DataGrid, built from its own setters. */
  export interface DataGridProps extends Omit<Modifiers, "height" | "maxHeight" | "disabled" | "id" | "focusable"> {
    /** What `DataGrid` needs: its `columns`. */
    columns?: TableColumnOptions | TableColumnOptions[]
    /** What `DataGrid` needs: its `rows`. */
    rows?: any | any[]
    /** Called with each edit a person commits: the row's key, the column's id and the new value. Return whether the app takes it: one refused leaves the editor open, said to be wrong. A second handler is called after the first, and the edit is taken only where none refused it. */
    onEdit?: (value0: { row?: number; column?: string; value?: "empty" }) => any
    /** The range of cells selected: the signal's, which a drag, Shift with the arrows or a press, and Ctrl+A set, and a press of a cell, a move of the focus and Escape clear. Without it, the grid keeps its own. */
    cellSelection?: ({ anchor?: { row?: number; column?: string }; extent?: { row?: number; column?: string }; rows?: number | number[]; columns?: string | string[] } | null) | Signal<{ anchor?: { row?: number; column?: string }; extent?: { row?: number; column?: string }; rows?: number | number[]; columns?: string | string[] } | null>
    /** The range of cells selected, as the app holds it: `on_change` is told the next after each drag, key or press that changes it, and the grid shows what the app gives it at the next render. */
    cellSelectionControlled?: [{ anchor?: { row?: number; column?: string }; extent?: { row?: number; column?: string }; rows?: number | number[]; columns?: string | string[] } | null, (value0: { anchor?: { row?: number; column?: string }; extent?: { row?: number; column?: string }; rows?: number | number[]; columns?: string | string[] } | null) => any]
    /** Called with the range of cells selected after each drag, key or press that changes it, bound to a signal or not: not when the app sets it. A second handler is called after the first. */
    onCellSelectionChange?: (value0: { anchor?: { row?: number; column?: string }; extent?: { row?: number; column?: string }; rows?: number | number[]; columns?: string | string[] } | null) => any
    /** How the columns are arranged: in what order, which are hidden, their widths and pins, the signal's, which a column's menu, a drag or the keys of a header and a resize set. Without it, the grid keeps its own; the columns given are as the app made them. */
    columnLayout?: ({ columns?: ({ id?: string; hidden?: boolean; width?: number | null; fit?: boolean; pin?: "none" | "start" | "end" }) | ({ id?: string; hidden?: boolean; width?: number | null; fit?: boolean; pin?: "none" | "start" | "end" })[] }) | Signal<{ columns?: ({ id?: string; hidden?: boolean; width?: number | null; fit?: boolean; pin?: "none" | "start" | "end" }) | ({ id?: string; hidden?: boolean; width?: number | null; fit?: boolean; pin?: "none" | "start" | "end" })[] }>
    /** How the columns are arranged, as the app holds it: `on_change` is told the whole of the next at each change, and the grid shows what the app gives it at the next render. */
    columnLayoutControlled?: [{ columns?: ({ id?: string; hidden?: boolean; width?: number | null; fit?: boolean; pin?: "none" | "start" | "end" }) | ({ id?: string; hidden?: boolean; width?: number | null; fit?: boolean; pin?: "none" | "start" | "end" })[] }, (value0: { columns?: ({ id?: string; hidden?: boolean; width?: number | null; fit?: boolean; pin?: "none" | "start" | "end" }) | ({ id?: string; hidden?: boolean; width?: number | null; fit?: boolean; pin?: "none" | "start" | "end" })[] }) => any]
    /** Called with the whole of the arrangement of the columns at each change, bound to a signal or not: to store it. A second handler is called after the first. */
    onColumnLayoutChange?: (value0: { columns?: ({ id?: string; hidden?: boolean; width?: number | null; fit?: boolean; pin?: "none" | "start" | "end" }) | ({ id?: string; hidden?: boolean; width?: number | null; fit?: boolean; pin?: "none" | "start" | "end" })[] }) => any
    /** Whether each header has a menu: sort, pin, size to fit, hide the column and show the others. On unless told. */
    columnMenu?: boolean
    /** The rows as a tree: `parent` gives the key of the row each is under (`row_key`), or `None` for a row at the top. Each row comes after the row it is under, the rows under one in the order given (the sort's), indented 18 a level in the first column, where a chevron opens and closes the rows under it: a press of it, or Right and Left on the first cell, Left on a row that is closed going to the row it is under. A row a filter keeps keeps the rows it is under; a row whose parent is not among the rows is at the top. The rows of a closed row are not built. A grid grouped by columns is no tree. */
    tree?: (value0: any) => any
    /** The rows of the tree that are open, by their keys: those the signal has. Without it, the grid keeps its own, every row closed at first. */
    expanded?: (number | number[]) | Signal<number | number[]>
    /** The rows of the tree that are open, as the app holds them: `on_change` is told the rows open after each press or key that opens or closes one. */
    expandedControlled?: [number | number[], (value0: number | number[]) => any]
    /** Called with each row of the tree a press or a key opens (`true`) or closes. */
    onExpandedChange?: (value0: number, value1: boolean) => any
    /** What a row shows under it while it is open: a panel as wide as the grid's view, which stays in it while the columns scroll sideways, as high as what it holds. Where the rows are no tree, the first cell's chevron opens and closes it, and Right and Left on that cell do. Its line is measured as it is laid out, as a row that wraps is; what is in it is reached with Tab, and the arrows go from row to row past it. */
    detail?: (value0: any) => any
    /** The rows whose detail is open, by their keys: those the signal has. Without it, the grid keeps its own, every detail closed at first. */
    details?: (number | number[]) | Signal<number | number[]>
    /** The rows whose detail is open, as the app holds them: `on_change` is told them after each press or key that opens or closes one. */
    detailsControlled?: [number | number[], (value0: number | number[]) => any]
    /** Called with each row whose detail a press or a key opens (`true`) or closes. */
    onDetailChange?: (value0: number, value1: boolean) => any
    /** Groups the rows by the values of these columns, by their ids: a group's row for each value of the first, with its value and how many rows it holds, and in it a group for each value of the next, then the rows. The groups are in the order their first rows are, the rows of each in theirs. A column grouped by may be hidden. */
    groupBy?: string | string[]
    /** The groups that are open: those the signal has. A press of a group's row, Enter or Space on it, Right and Left open and close it. The rows of a closed group are not built. Without it, the grid keeps its own, every group closed at first. */
    open?: (({ values?: string | string[] }) | ({ values?: string | string[] })[]) | Signal<({ values?: string | string[] }) | ({ values?: string | string[] })[]>
    /** The groups that are open, as the app holds them: `on_change` is told the groups open after each press or key that opens or closes one. */
    openControlled?: [({ values?: string | string[] }) | ({ values?: string | string[] })[], (value0: ({ values?: string | string[] }) | ({ values?: string | string[] })[]) => any]
    /** Called with each group a press or a key opens (`true`) or closes, bound to a signal or not. A second handler is called after the first. */
    onOpenChange?: (value0: { values?: string | string[] }, value1: boolean) => any
    /** The words of each column's menu: English unless told (`ColumnMenuLabels`). */
    columnMenuLabels?: { sortAscending?: string; sortDescending?: string; clearSort?: string; pinStart?: string; pinEnd?: string; unpin?: string; sizeToFit?: string; hide?: string; columns?: string; showAll?: string }
    /** The name of a column's menu trigger to what reads the tree, given the column's title: "Name column menu" unless told. */
    menuTriggerLabel?: (value0: string) => any
    /** The name of a group's row to what reads the tree, given the title of the column grouped by, the group's value and how many rows it holds: "Status: Passing, 3 rows" unless told. */
    groupLabel?: (value0: string, value1: string, value2: number) => any
    /** The words of the summary rows: what a sum, an average, a count, the least and the most say before their value, and what a summary row is called. English unless told (`SummaryLabels`). */
    summaryLabels?: { sum?: string; average?: string; count?: string; min?: string; max?: string; row?: string }
    /** The mark of the header of the rows' numbers: "#" unless told. What it is called is the select-all label's. */
    rowNumbersLabel?: string
    /** Whether the grid has a column of its rows' numbers at its start, which stays there while the rows scroll sideways: a number is pressed to select its row (with Ctrl adds it, with Shift the rows from the last selected one), its header to select every row, or none where all are. */
    rowNumbers?: boolean
    /** Whether no cell is edited: the cells take the focus and are read, and say so to what reads the tree. */
    readOnly?: boolean
    /** What the rows are sorted by: see `Table::sort`. */
    sort?: (({ column?: string; direction?: "ascending" | "descending" }) | ({ column?: string; direction?: "ascending" | "descending" })[]) | Signal<({ column?: string; direction?: "ascending" | "descending" }) | ({ column?: string; direction?: "ascending" | "descending" })[]>
    /** What the rows are sorted by, as the app holds it: see `Table::sort_controlled`. */
    sortControlled?: [({ column?: string; direction?: "ascending" | "descending" }) | ({ column?: string; direction?: "ascending" | "descending" })[], (value0: ({ column?: string; direction?: "ascending" | "descending" }) | ({ column?: string; direction?: "ascending" | "descending" })[]) => any]
    /** Called with the new sort at each press of a sortable header: see `Table::on_sort_change`. */
    onSortChange?: (value0: ({ column?: string; direction?: "ascending" | "descending" }) | ({ column?: string; direction?: "ascending" | "descending" })[]) => any
    /** The rows that are selected: see `Table::selected`. */
    selected?: (number | number[]) | Signal<number | number[]>
    /** The rows that are selected, as the app holds them: see `Table::selected_controlled`. */
    selectedControlled?: [number | number[], (value0: number | number[]) => any]
    /** Called with the whole new selection: see `Table::on_selection_change`. */
    onSelectionChange?: (value0: number | number[]) => any
    /** Whether a grid whose rows are selected has the column of checkboxes: see `Table::checkboxes`. */
    checkboxes?: boolean
    /** Called with the row a press of it is on: see `Table::on_row_click`. */
    onRowClick?: (value0: number) => any
    /** Called with the row Enter on a cell that is not edited, or a double press of one, activates. */
    onRowActivate?: (value0: number) => any
    /** Whether a person makes the columns wider or narrower, each that says nothing of its own: on unless told. */
    resizable?: boolean
    /** Called with a column's id and width while a person resizes it: see `Table::on_column_resize`. */
    onColumnResize?: (value0: string, value1: number) => any
    /** Called with a column's id and width when a person has resized it: see `Table::on_column_resize_end`. */
    onColumnResizeEnd?: (value0: string, value1: number) => any
    /** The name of a column's resizer, given the column's title: see `Table::resize_label`. */
    resizeLabel?: (value0: string) => any
    /** How much room a row takes, whatever the theme is at. */
    density?: "compact" | "default" | "comfortable" | "touch"
    /** The grid's height: the header stays and the rows scroll under it. */
    height?: Length
    /** The most the grid is high: as high as its rows up to it. */
    maxHeight?: Length
    /** The title of the empty state under the header where there are no rows: "No rows" unless told. */
    emptyText?: string
    /** What stands under the header where there are no rows, in place of the empty state. */
    empty?: Child
    /** Whether the rows are on their way: rows of skeletons stand where they will be. */
    loading?: boolean
    /** How many rows of skeletons stand while the grid is loading: 4 unless it is said. */
    loadingRows?: number
    /** A footer under the rows with their count and this pagination at its end. */
    pagination?: Child
    /** Whether the grid has a footer that counts its rows. */
    count?: boolean
    /** How many rows there are in all, where the grid shows some of them. */
    total?: number
    /** What the footer's count says: see `Table::count_text`. */
    countText?: (value0: { shown?: number; total?: number; selected?: number | null }) => any
    /** What the rows are filtered by: see `Table::filters`. A person sets the filter of a column that filters from its menu, and, with `filter_row`, in the row under the header. */
    filters?: ({  }) | Signal<{  }>
    /** What the rows are filtered by, as the app holds it: see `Table::filters_controlled`. */
    filtersControlled?: [{  }, (value0: {  }) => any]
    /** Called with the next filters each time a person changes them: see `Table::on_filters_change`. */
    onFiltersChange?: (value0: {  }) => any
    /** What is searched for in the cells, every match marked: see `Table::search`. */
    search?: string | Signal<string>
    /** What is searched for, as the app holds it: see `Table::search_controlled`. */
    searchControlled?: [string, (value0: string) => any]
    /** Called with what is searched for as the find bar's query changes: see `Table::on_search_change`. */
    onSearchChange?: (value0: string) => any
    /** How the query matches: see `Table::search_options`. */
    searchOptions?: { matchCase?: boolean; wholeWord?: boolean; regex?: boolean }
    /** Called with how many matches there are and which is current: see `Table::on_matches_change`. */
    onMatchesChange?: (value0: { count?: number; current?: number | null }) => any
    /** Whether each column's menu has Export, which writes the rows shown or selected out as comma-separated or tab-separated text, the titles of the columns shown first: on unless told. */
    export?: boolean
    /** Told the text of each export from the grid's menu (`GridExport`): its form, which rows, the text and how many rows it holds. The app saves it, or sends it; with no handler the text goes on the clipboard. */
    onExport?: (value0: { format?: "csv" | "tsv"; scope?: "shown" | "selected"; text?: string; rows?: number }) => any
    /** The words of the export in the grid's menu. */
    exportLabels?: { export?: string; shownCsv?: string; shownTsv?: string; selectedCsv?: string; selectedTsv?: string }
    /** The bar of the grid's tools over it, as the board's Table Toolbar draws it, built from a `Toolbar`: a search field that is the grid's search (the app's, or the grid's own), a tag for each filter set whose × takes it off, Filter (a menu of the columns that filter, each opening its filter), and at the end the density, which the grid takes once a person chooses one, the columns to show, and Export. What does not fit goes into the bar's menu, the search field last. Off unless told. */
    toolbar?: boolean
    /** The words of the grid's bar. */
    toolbarLabels?: { bar?: string; search?: string; filter?: string; columns?: string; export?: string; density?: string; comfortable?: string; default?: string; compact?: string }
    /** Whether Ctrl+F opens a find bar over the grid: see `Table::find_bar`. */
    findBar?: boolean
    /** What the grid's find bar is made of besides its query and matches: see `Table::find_bar_with`. */
    findBarWith?: FindBarOptions
    /** Called with what the rows are asked by each time a person changes it: see `Table::on_query_change`. */
    onQueryChange?: (value0: { sort?: ({ column?: string; direction?: "ascending" | "descending" }) | ({ column?: string; direction?: "ascending" | "descending" })[]; filters?: {  }; search?: string }) => any
    /** The words of rows the app gives on demand: see `Table::source_labels`. */
    sourceLabels?: { failed?: string; retry?: string }
    /** Whether the grid has a row of filters under its header: see `Table::filter_row`. */
    filterRow?: boolean
    /** Every word of filtering, in place of the English: see `Table::filter_labels`. */
    filterLabels?: { filter?: string; clearFilter?: string; clearAll?: string; contains?: string; startsWith?: string; equals?: string; atLeast?: string; atMost?: string; from?: string; to?: string; all?: string; yes?: string; no?: string; selectAll?: string; selectNone?: string; placeholder?: string; rangePlaceholder?: string; several?: { one?: string; two?: string; few?: string; many?: string; other?: string } }
    /** The name of the header's checkbox: "Select all" unless told. */
    selectAllLabel?: string
    /** The name of a row's checkbox: "Select row" unless told. */
    selectRowLabel?: string
    /** What the grid is called, to what reads the tree. It draws nothing. */
    label?: string
    /** Whether nothing in the grid takes input. */
    disabled?: boolean
    /** Puts the grid in a state the theme's recipe for a table names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of the grid over what the theme gives a table: its parts are a table's (`TablePart`). */
    style?: [string, PartStyleOptions]
    /** The id of the box; a row's is the grid's with `-row-` and its place. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const DataGrid: (props: DataGridProps) => LurqElement

  /** lurq::ui's Calendar, built from its own setters. */
  export interface CalendarProps extends Omit<Modifiers, "disabled" | "id" | "focusable"> {
    /** What `Calendar` needs: its `value`. */
    value?: (string | null) | Signal<string | null>
    /** The month the calendar shows, the app's: the first of them where it shows several. The buttons of its heading and the keys that leave it set it. */
    month?: string | Signal<string>
    /** The least date that can be chosen: the days before it cannot, and the months before its month are not shown. */
    min?: string
    /** The greatest date that can be chosen. */
    max?: string
    /** Which days cannot be chosen besides those out of the range: weekends, days that are booked. */
    disabledDays?: (value0: string) => any
    /** The day the weeks start on, in place of the locale's. */
    firstDay?: "monday" | "tuesday" | "wednesday" | "thursday" | "friday" | "saturday" | "sunday"
    /** How many months the calendar shows side by side: one, or two for a range. Each has its heading. */
    months?: number
    /** Whether the number of each week (ISO 8601) is before it. */
    weekNumbers?: boolean
    /** Whether the days of the months before and after fill the first and the last week, as the design draws them. A calendar of several months shows them in none: they are in the month beside. */
    outsideDays?: boolean
    /** The day the calendar marks as today, in place of the system's. */
    today?: string
    /** Whether the calendar takes no input. */
    disabled?: boolean
    /** What stands under the months, across the panel, in the part `Footer`: the app's own buttons (Today, Clear), a line of what the days mean. What is in it is the app's, and is not in the focus group of the days: a button in it is a stop of Tab of its own. A second footer takes the place of the first. */
    footer?: Child
    /** How the headings are laid out: the month between the buttons, by default, or the month first and both buttons at the end (`CalendarHeading::MonthThenNav`). */
    heading?: "centered" | "monthThenNav"
    /** Where the keys are read: by the days, which take the focus, by default; or by the panel, wherever the app keeps the focus while the calendar is shown (`CalendarKeys::Panel`), in a popover that leaves the focus in the app's field or panel (`Popover::keeps_focus`). There the days take no focus, and one is the one the keys are on (state `CalendarState::Cursor`, `cursor` to tooling): the chosen day, else today, else the first of the month to begin with. Left and Right move it a day, Up and Down a week, PageUp and PageDown a month and, with Shift, a year, showing its month; Enter chooses it, which tells `on_choose`. A key a handler before took (`prevent_default`), a key with Ctrl, Alt or Cmd, and Enter where the focus is on what takes Enter itself (a button of the footer) are left alone; Home and End are the field's. The day the keys are on is kept where the month is (`mount`, `memory`); it goes back to the chosen one after a choice, and to the day Tab would enter at where its month is no longer shown. */
    keys?: "days" | "panel"
    /** Called when a person chooses, with what is chosen: a press or Enter on a day, or for a range the second press, which ends it, whether or not it is what was chosen already, as `on_change` is not. What closes a picker of the app's that holds the calendar. A second handler is called after the first. */
    onChoose?: (value0: string) => any
    /** Called when a person chooses another value, with it: a press or Enter on a day, or for a range the second press, which ends it. Bound to a signal, the value is set already. Not called for what is chosen already, nor when the app sets the value. A second handler is called after the first. */
    onChange?: (value0: string) => any
    /** What the calendar is called to what reads the tree: its panel, which is then a `group`. Each month is a `grid` called by its month whatever this says. */
    label?: string
    /** What the button that shows the month before is called to what reads the tree: "Previous month" in English. */
    previousLabel?: string
    /** What the button that shows the month after is called to what reads the tree: "Next month" in English. */
    nextLabel?: string
    /** Puts the calendar in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this calendar over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of its panel. Each day has it with `-day-` and the date after it: `due-day-2026-11-12`; each weekday's name with `-weekday-` and its English short name (`due-weekday-mon`); the buttons have it with `-nav-previous` and `-nav-next`; its other parts with `-` and the part's name (`due-title`). */
    id?: string
    /** What keeps the month the calendar shows, the first press of a range and where the range would end, from one render to the next: the app's, made once. A calendar with one follows the value to its month when the app sets it to a date that is not shown. */
    memory?: DateMemoryOptions
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
    /** The other end of a range this calendar's date is one end of: a day the calendar marks, in the state `CalendarState::OtherEnd`, tinted as the days inside a range are, while a person chooses this end. A range chosen in two pickers of one date each (a start and an end) gives each the date of the other; with `min` or `max` at it, the days past it cannot be chosen. `None` marks none. The day that is chosen is drawn chosen, whatever this says. Tooling reads it on the day as `range_other_end`. */
    otherEnd?: string | null
  }
  export const Calendar: (props: CalendarProps) => LurqElement

  /** lurq::ui's DateField, built from its own setters. */
  export interface DateFieldProps extends Omit<Modifiers, "focusable"> {
    /** What `DateField` needs: its `value`. */
    value?: string | Signal<string>
    /** The day an empty year starts at under the arrows: today, in place of the system's. */
    today?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const DateField: (props: DateFieldProps) => LurqElement

  /** lurq::ui's DateFieldOptional, built from its own setters. */
  export interface DateFieldOptionalProps extends Omit<Modifiers, "focusable"> {
    /** What `DateFieldOptional` needs: its `value`. */
    value?: (string | null) | Signal<string | null>
    /** The day an empty year starts at under the arrows: today, in place of the system's. */
    today?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const DateFieldOptional: (props: DateFieldOptionalProps) => LurqElement

  /** lurq::ui's TimeField, built from its own setters. */
  export interface TimeFieldProps extends Omit<Modifiers, "focusable"> {
    /** What `TimeField` needs: its `value`. */
    value?: string | Signal<string>
    /** The minutes Up and Down step the minutes by: 1 by default, 15 for a quarter of an hour. What is typed may be any minute. */
    step?: number
    /** Whether the field has a segment for the seconds. */
    seconds?: boolean
    /** How the hours are counted, in place of the locale's: from 0 to 23, or from 1 to 12 with a segment for the half of the day. */
    hourCycle?: "h23" | "h12"
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const TimeField: (props: TimeFieldProps) => LurqElement

  /** lurq::ui's TimeFieldOptional, built from its own setters. */
  export interface TimeFieldOptionalProps extends Omit<Modifiers, "focusable"> {
    /** What `TimeFieldOptional` needs: its `value`. */
    value?: (string | null) | Signal<string | null>
    /** The minutes Up and Down step the minutes by: 1 by default, 15 for a quarter of an hour. What is typed may be any minute. */
    step?: number
    /** Whether the field has a segment for the seconds. */
    seconds?: boolean
    /** How the hours are counted, in place of the locale's: from 0 to 23, or from 1 to 12 with a segment for the half of the day. */
    hourCycle?: "h23" | "h12"
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const TimeFieldOptional: (props: TimeFieldOptionalProps) => LurqElement

  /** lurq::ui's TimePicker, built from its own setters. */
  export interface TimePickerProps extends Omit<Modifiers, "placeholder" | "size" | "disabled" | "onInput" | "offset" | "name" | "id" | "focusable"> {
    /** What `TimePicker` needs: its `value`. */
    value?: string | Signal<string>
    /** What the field says while it is empty. */
    placeholder?: string
    /** A `TimePickerSize` (an input's), or a size the theme's recipe names. */
    size?: string
    /** Whether what the picker holds is wrong. Of invalid, warning and valid, the first that is set is the one shown. */
    invalid?: boolean
    /** Its `warning`. */
    warning?: boolean
    /** Its `valid`. */
    valid?: boolean
    /** Whether the field can be read and not changed: it opens no panel. */
    readOnly?: boolean
    /** Its `disabled`. */
    disabled?: boolean
    /** What the field is called, to what reads the tree. A `Field` around it gives it its label. */
    label?: string
    /** Whether the field is as wide as what holds it, in place of the design's 160. */
    fullWidth?: boolean
    /** The least time that can be typed or chosen: the hours and minutes before it are not offered. */
    min?: string
    /** The greatest time that can be typed or chosen. */
    max?: string
    /** The minutes the panel offers apart: 15 as the design draws them (00, 15, 30, 45), 5, 1. What is typed may be any minute. */
    step?: number
    /** How the hours are counted, in place of the locale's: from 0 to 23, or from 1 to 12 with a column of the halves of the day. */
    hourCycle?: "h23" | "h12"
    /** Whether the panel is open, the app's: in place of what a mounted picker keeps. */
    open?: boolean | Signal<boolean>
    /** What keeps whether the panel is open and the field it opens under, from one render to the next: the app's, made once. A picker in a `Field` keeps them so; a mounted one keeps its own. */
    memory?: DateMemoryOptions
    /** Called when a person changes the value, by typing or a choice, with what it holds now. Bound to a signal, the value is set already. Not called for what it holds already, nor when the app sets the value. A choice of a minute closes the panel before it is called. A second handler is called after the first. */
    onChange?: (value0: string) => any
    /** Called before an edit of the field's text, which it may refuse: what is refused is not read. A second handler is called after the first. */
    onInput?: (value0: { oldValue?: string; newValue?: string }) => any
    /** Called on Enter in the field, once its text is put right, with what it holds then. */
    onSubmit?: (value0: string) => any
    /** Called when the panel opens or closes, with whether it is open. Not when the app sets `Self::open`'s signal. */
    onOpenChange?: (value0: boolean) => any
    /** Called when a person closed the panel with Escape or a press outside it, not by a choice. */
    onDismiss?: () => any
    /** Where the panel opens beside the field: under its start by default. */
    placement?: "topStart" | "top" | "topEnd" | "bottomStart" | "bottom" | "bottomEnd" | "leftStart" | "left" | "leftEnd" | "rightStart" | "right" | "rightEnd"
    /** How far the panel is from the field: the theme's smallest spacing by default. */
    offset?: Length
    /** What the panel does where there is no room for it on its side. */
    collision?: "none" | "clamp" | "flip" | "flipThenClamp"
    /** Draws the panel in place under the field, open or not, and not over the window: for a gallery or a test. */
    inline?: boolean
    /** What the button that opens the panel is called to what reads the tree: "Choose time" in English. */
    triggerLabel?: string
    /** What the panel, a dialog, is called to what reads the tree: "Choose time" in English. */
    panelLabel?: string
    /** The name the value has in the form it is in: the field's text is what the form holds. */
    name?: string
    /** Puts the picker in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this picker over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the field: what is typed in and focused. The button has it with `-trigger` after it, the panel `-panel`, and each item `-hour-9`, `-minute-30`, `-period-pm`. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const TimePicker: (props: TimePickerProps) => LurqElement

  /** lurq::ui's TimePickerOptional, built from its own setters. */
  export interface TimePickerOptionalProps extends Omit<Modifiers, "placeholder" | "size" | "disabled" | "onInput" | "offset" | "name" | "id" | "focusable"> {
    /** What `TimePickerOptional` needs: its `value`. */
    value?: (string | null) | Signal<string | null>
    /** What the field says while it is empty. */
    placeholder?: string
    /** A `TimePickerSize` (an input's), or a size the theme's recipe names. */
    size?: string
    /** Whether what the picker holds is wrong. Of invalid, warning and valid, the first that is set is the one shown. */
    invalid?: boolean
    /** Its `warning`. */
    warning?: boolean
    /** Its `valid`. */
    valid?: boolean
    /** Whether the field can be read and not changed: it opens no panel. */
    readOnly?: boolean
    /** Its `disabled`. */
    disabled?: boolean
    /** What the field is called, to what reads the tree. A `Field` around it gives it its label. */
    label?: string
    /** Whether the field is as wide as what holds it, in place of the design's 160. */
    fullWidth?: boolean
    /** The least time that can be typed or chosen: the hours and minutes before it are not offered. */
    min?: string
    /** The greatest time that can be typed or chosen. */
    max?: string
    /** The minutes the panel offers apart: 15 as the design draws them (00, 15, 30, 45), 5, 1. What is typed may be any minute. */
    step?: number
    /** How the hours are counted, in place of the locale's: from 0 to 23, or from 1 to 12 with a column of the halves of the day. */
    hourCycle?: "h23" | "h12"
    /** Whether the panel is open, the app's: in place of what a mounted picker keeps. */
    open?: boolean | Signal<boolean>
    /** What keeps whether the panel is open and the field it opens under, from one render to the next: the app's, made once. A picker in a `Field` keeps them so; a mounted one keeps its own. */
    memory?: DateMemoryOptions
    /** Called when a person changes the value, by typing or a choice, with what it holds now. Bound to a signal, the value is set already. Not called for what it holds already, nor when the app sets the value. A choice of a minute closes the panel before it is called. A second handler is called after the first. */
    onChange?: (value0: string | null) => any
    /** Called before an edit of the field's text, which it may refuse: what is refused is not read. A second handler is called after the first. */
    onInput?: (value0: { oldValue?: string; newValue?: string }) => any
    /** Called on Enter in the field, once its text is put right, with what it holds then. */
    onSubmit?: (value0: string | null) => any
    /** Called when the panel opens or closes, with whether it is open. Not when the app sets `Self::open`'s signal. */
    onOpenChange?: (value0: boolean) => any
    /** Called when a person closed the panel with Escape or a press outside it, not by a choice. */
    onDismiss?: () => any
    /** Where the panel opens beside the field: under its start by default. */
    placement?: "topStart" | "top" | "topEnd" | "bottomStart" | "bottom" | "bottomEnd" | "leftStart" | "left" | "leftEnd" | "rightStart" | "right" | "rightEnd"
    /** How far the panel is from the field: the theme's smallest spacing by default. */
    offset?: Length
    /** What the panel does where there is no room for it on its side. */
    collision?: "none" | "clamp" | "flip" | "flipThenClamp"
    /** Draws the panel in place under the field, open or not, and not over the window: for a gallery or a test. */
    inline?: boolean
    /** What the button that opens the panel is called to what reads the tree: "Choose time" in English. */
    triggerLabel?: string
    /** What the panel, a dialog, is called to what reads the tree: "Choose time" in English. */
    panelLabel?: string
    /** The name the value has in the form it is in: the field's text is what the form holds. */
    name?: string
    /** Puts the picker in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this picker over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the field: what is typed in and focused. The button has it with `-trigger` after it, the panel `-panel`, and each item `-hour-9`, `-minute-30`, `-period-pm`. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const TimePickerOptional: (props: TimePickerOptionalProps) => LurqElement

  /** lurq::ui's MonthPicker, built from its own setters. */
  export interface MonthPickerProps extends Omit<Modifiers, "focusable"> {
    /** What `MonthPicker` needs: its `value`. */
    value?: string | Signal<string>
    /** The month marked as this month, in place of the system's. */
    today?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const MonthPicker: (props: MonthPickerProps) => LurqElement

  /** lurq::ui's MonthPickerOptional, built from its own setters. */
  export interface MonthPickerOptionalProps extends Omit<Modifiers, "focusable"> {
    /** What `MonthPickerOptional` needs: its `value`. */
    value?: (string | null) | Signal<string | null>
    /** The month marked as this month, in place of the system's. */
    today?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const MonthPickerOptional: (props: MonthPickerOptionalProps) => LurqElement

  /** lurq::ui's YearPicker, built from its own setters. */
  export interface YearPickerProps extends Omit<Modifiers, "focusable"> {
    /** What `YearPicker` needs: its `value`. */
    value?: number | Signal<number>
    /** The year marked as this year, in place of the system's. */
    today?: number
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const YearPicker: (props: YearPickerProps) => LurqElement

  /** lurq::ui's YearPickerOptional, built from its own setters. */
  export interface YearPickerOptionalProps extends Omit<Modifiers, "focusable"> {
    /** What `YearPickerOptional` needs: its `value`. */
    value?: (number | null) | Signal<number | null>
    /** The year marked as this year, in place of the system's. */
    today?: number
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const YearPickerOptional: (props: YearPickerOptionalProps) => LurqElement

  /** lurq::ui's ColorField, built from its own setters. */
  export interface ColorFieldProps extends Omit<Modifiers, "placeholder" | "size" | "disabled" | "name" | "id" | "focusable"> {
    /** What `ColorField` needs: its `value`. */
    value?: string | Signal<string>
    /** What the box says while it holds no color. */
    placeholder?: string
    /** What the field is called, to what reads the tree. The `Field` it is in gives it its label. */
    label?: string
    /** A `ColorFieldSize`: an input's, `Sm` 32, `Md` 36 (the default), `Lg` 40, with a swatch of 20, 24 and 32. */
    size?: string
    /** Whether what it holds is wrong: its edge in the destructive color. */
    invalid?: boolean
    /** Whether what it holds is allowed, with a caveat: its edge in the warning color. */
    warning?: boolean
    /** Whether what it holds was checked and is right: its edge in the success color. */
    valid?: boolean
    /** Whether it can be read and copied, and not changed: nothing typed is taken, and the picker does not open. */
    readOnly?: boolean
    /** Whether it takes no input. */
    disabled?: boolean
    /** Whether it is as wide as what holds it, in place of 180. */
    fullWidth?: boolean
    /** Whether the picker has a rail of alpha, and the box writes the alpha. */
    alpha?: boolean
    /** The fields of the picker: see `ColorPicker::format`. */
    format?: "hex" | "rgb" | "hsl"
    /** The fields of the picker a person switches between: see `ColorPicker::formats`. */
    formats?: ("hex" | "rgb" | "hsl") | ("hex" | "rgb" | "hsl")[]
    /** A swatch of the picker after those it has. */
    swatch?: string
    /** Swatches of the picker after those it has. */
    swatches?: string | string[]
    /** Where the picker opens beside the field: under it at its start where there is room (the default). */
    placement?: "topStart" | "top" | "topEnd" | "bottomStart" | "bottom" | "bottomEnd" | "leftStart" | "left" | "leftEnd" | "rightStart" | "right" | "rightEnd"
    /** Whether the eyedropper stands at the box's end, where the platform picks colors from the screen (`EyeDropper::is_supported`); it is never shown where it cannot. On by default. The swatch at the box's start and Down open the picker either way. */
    eyedropper?: boolean
    /** What the eyedropper at the box's end is called, to what reads the tree. "Pick a color from the screen". */
    triggerLabel?: string
    /** What the swatch at the box's start, which opens the picker, is called to what reads the tree. "Choose color". */
    swatchLabel?: string
    /** What the popover of the picker is called, to what reads the tree. "Color". */
    panelLabel?: string
    /** Called with the value each time a person changes it: typed and committed, chosen in the picker, emptied. Not called for what is so already, nor when the app sets it. Each call adds a handler. */
    onChange?: (value0: string) => any
    /** The name of its value in the form it is in. */
    name?: string
    /** Puts the field in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this field over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the box that is typed in. The swatch is `{id}-swatch`, the eyedropper `{id}-trigger`, the popover `{id}-panel` and the picker in it `{id}-picker`. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const ColorField: (props: ColorFieldProps) => LurqElement

  /** lurq::ui's ColorFieldOptional, built from its own setters. */
  export interface ColorFieldOptionalProps extends Omit<Modifiers, "placeholder" | "size" | "disabled" | "name" | "id" | "focusable"> {
    /** What `ColorFieldOptional` needs: its `value`. */
    value?: (string | null) | Signal<string | null>
    /** What the box says while it holds no color. */
    placeholder?: string
    /** What the field is called, to what reads the tree. The `Field` it is in gives it its label. */
    label?: string
    /** A `ColorFieldSize`: an input's, `Sm` 32, `Md` 36 (the default), `Lg` 40, with a swatch of 20, 24 and 32. */
    size?: string
    /** Whether what it holds is wrong: its edge in the destructive color. */
    invalid?: boolean
    /** Whether what it holds is allowed, with a caveat: its edge in the warning color. */
    warning?: boolean
    /** Whether what it holds was checked and is right: its edge in the success color. */
    valid?: boolean
    /** Whether it can be read and copied, and not changed: nothing typed is taken, and the picker does not open. */
    readOnly?: boolean
    /** Whether it takes no input. */
    disabled?: boolean
    /** Whether it is as wide as what holds it, in place of 180. */
    fullWidth?: boolean
    /** Whether the picker has a rail of alpha, and the box writes the alpha. */
    alpha?: boolean
    /** The fields of the picker: see `ColorPicker::format`. */
    format?: "hex" | "rgb" | "hsl"
    /** The fields of the picker a person switches between: see `ColorPicker::formats`. */
    formats?: ("hex" | "rgb" | "hsl") | ("hex" | "rgb" | "hsl")[]
    /** A swatch of the picker after those it has. */
    swatch?: string
    /** Swatches of the picker after those it has. */
    swatches?: string | string[]
    /** Where the picker opens beside the field: under it at its start where there is room (the default). */
    placement?: "topStart" | "top" | "topEnd" | "bottomStart" | "bottom" | "bottomEnd" | "leftStart" | "left" | "leftEnd" | "rightStart" | "right" | "rightEnd"
    /** Whether the eyedropper stands at the box's end, where the platform picks colors from the screen (`EyeDropper::is_supported`); it is never shown where it cannot. On by default. The swatch at the box's start and Down open the picker either way. */
    eyedropper?: boolean
    /** What the eyedropper at the box's end is called, to what reads the tree. "Pick a color from the screen". */
    triggerLabel?: string
    /** What the swatch at the box's start, which opens the picker, is called to what reads the tree. "Choose color". */
    swatchLabel?: string
    /** What the popover of the picker is called, to what reads the tree. "Color". */
    panelLabel?: string
    /** Called with the value each time a person changes it: typed and committed, chosen in the picker, emptied. Not called for what is so already, nor when the app sets it. Each call adds a handler. */
    onChange?: (value0: string | null) => any
    /** The name of its value in the form it is in. */
    name?: string
    /** Puts the field in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this field over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the box that is typed in. The swatch is `{id}-swatch`, the eyedropper `{id}-trigger`, the popover `{id}-panel` and the picker in it `{id}-picker`. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const ColorFieldOptional: (props: ColorFieldOptionalProps) => LurqElement

  /** lurq::ui's Rating, built from its own setters. */
  export interface RatingProps extends Omit<Modifiers, "disabled" | "size" | "id" | "focusable"> {
    /** What `Rating` needs: its `stars`. */
    stars?: number | Signal<number>
    /** How many stars there are: 5 unless told. */
    max?: number
    /** Whether a press and a key choose whole stars or halves: whole unless told. A value the app gives is drawn as it is, whatever this says. */
    precision?: "whole" | "half"
    /** Whether a press of the star that is the value takes it back, to none; and 0, Backspace and Delete with it. */
    clearable?: boolean
    /** Whether it is shown and not chosen from: no press, no key, no stop of Tab. */
    readOnly?: boolean
    /** Whether it takes no input: dimmed, and no stop of Tab. */
    disabled?: boolean
    /** Whether what it holds is wrong: its stars that are not lit are in the destructive color, at half its opacity. */
    invalid?: boolean
    /** A `RatingSize`, or a size the theme's recipe names: `Md` unless told, the board's. */
    size?: string
    /** The icon of a lit star, by its name in the theme's set: the solid star unless told. A heart for a rating of how much something is liked. */
    icon?: string
    /** The icon of a star that is not lit: the solid star unless told, in its own color. */
    emptyIcon?: string
    /** What it is called to tooling: "Rating" unless told. It draws nothing: a field gives it its own label. */
    label?: string
    /** What it says it holds to tooling, given the stars (`None` for none) and how many there are: "3 of 5 stars" and "No rating" unless told. */
    valueText?: (value0: number | null, value1: number) => any
    /** Called with the value a press or a key sets, after the signal it is bound to is set. Not for a press that changes nothing, nor when the app sets the signal. A second handler is called after the first. */
    onChange?: (value0: number) => any
    /** Puts the rating in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this rating over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the row of stars: what takes the focus. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const Rating: (props: RatingProps) => LurqElement

  /** lurq::ui's RatingOptional, built from its own setters. */
  export interface RatingOptionalProps extends Omit<Modifiers, "disabled" | "size" | "id" | "focusable"> {
    /** What `RatingOptional` needs: its `stars`. */
    stars?: (number | null) | Signal<number | null>
    /** How many stars there are: 5 unless told. */
    max?: number
    /** Whether a press and a key choose whole stars or halves: whole unless told. A value the app gives is drawn as it is, whatever this says. */
    precision?: "whole" | "half"
    /** Whether a press of the star that is the value takes it back, to none; and 0, Backspace and Delete with it. */
    clearable?: boolean
    /** Whether it is shown and not chosen from: no press, no key, no stop of Tab. */
    readOnly?: boolean
    /** Whether it takes no input: dimmed, and no stop of Tab. */
    disabled?: boolean
    /** Whether what it holds is wrong: its stars that are not lit are in the destructive color, at half its opacity. */
    invalid?: boolean
    /** A `RatingSize`, or a size the theme's recipe names: `Md` unless told, the board's. */
    size?: string
    /** The icon of a lit star, by its name in the theme's set: the solid star unless told. A heart for a rating of how much something is liked. */
    icon?: string
    /** The icon of a star that is not lit: the solid star unless told, in its own color. */
    emptyIcon?: string
    /** What it is called to tooling: "Rating" unless told. It draws nothing: a field gives it its own label. */
    label?: string
    /** What it says it holds to tooling, given the stars (`None` for none) and how many there are: "3 of 5 stars" and "No rating" unless told. */
    valueText?: (value0: number | null, value1: number) => any
    /** Called with the value a press or a key sets, after the signal it is bound to is set. Not for a press that changes nothing, nor when the app sets the signal. A second handler is called after the first. */
    onChange?: (value0: number | null) => any
    /** Puts the rating in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this rating over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the row of stars: what takes the focus. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const RatingOptional: (props: RatingOptionalProps) => LurqElement

  /** lurq::ui's ShortcutRecorder, built from its own setters. */
  export interface ShortcutRecorderProps extends Omit<Modifiers, "placeholder" | "size" | "disabled" | "name" | "id" | "focusable"> {
    /** What `ShortcutRecorder` needs: its `shortcut`. */
    shortcut?: string | Signal<string>
    /** Called with the value a combination pressed and taken sets, or an emptying, after the signal it is bound to is set. Not for a combination that is already its shortcut, nor when the app sets the signal. A second handler is called after the first. */
    onChange?: (value0: string) => any
    /** What the app says of a combination pressed: `Err` refuses it with a sentence the box says under it ("Already used by Command Palette"), and it keeps what it held. Each call adds a check; a combination is taken where every one takes it. */
    validate?: (value0: string) => any
    /** Whether a combination needs a modifier held with its key: it does unless told, but a function key (F1 to F24) is taken alone. */
    requireModifier?: boolean
    /** Whose names the keys are drawn with: the platform the app runs on unless told. */
    platform?: "standard" | "mac"
    /** What it is called to tooling: "Shortcut" unless told. It draws nothing: a field gives it its own label. */
    label?: string
    /** What the box says where it holds no shortcut: "Record shortcut" unless told. */
    placeholder?: string
    /** What the box says while it records and no modifier is held: "Press shortcut…" unless told. */
    recordingText?: string
    /** What the cross that empties it is called to tooling: "Clear shortcut" unless told. */
    clearLabel?: string
    /** What the box says under it of a combination refused for having no modifier: "Hold Ctrl, Alt, Shift or the system key with it." unless told. */
    modifierText?: string
    /** A `ShortcutRecorderSize`, or a size the theme's recipe names: `Sm`, 32 high, the board's, unless told. */
    size?: string
    /** Whether what it holds is wrong: its edge is the destructive color. */
    invalid?: boolean
    /** Whether what it holds is allowed, with a caveat: its edge is the warning color. */
    warning?: boolean
    /** Whether what it holds was checked and is right: its edge is the success color. */
    valid?: boolean
    /** Whether it is read and not changed: it does not record, and has no cross. */
    readOnly?: boolean
    /** Whether it takes no input: dimmed, and no stop of Tab. */
    disabled?: boolean
    /** Whether it is as wide as what holds it, in place of the board's 230. */
    fullWidth?: boolean
    /** The name its shortcut has in the form it is in, written as `Accelerator` writes it: `Ctrl+Shift+P`. */
    name?: string
    /** Puts it in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of it over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the box: what is pressed and focused. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const ShortcutRecorder: (props: ShortcutRecorderProps) => LurqElement

  /** lurq::ui's ShortcutRecorderOptional, built from its own setters. */
  export interface ShortcutRecorderOptionalProps extends Omit<Modifiers, "placeholder" | "size" | "disabled" | "name" | "id" | "focusable"> {
    /** What `ShortcutRecorderOptional` needs: its `shortcut`. */
    shortcut?: (string | null) | Signal<string | null>
    /** Called with the value a combination pressed and taken sets, or an emptying, after the signal it is bound to is set. Not for a combination that is already its shortcut, nor when the app sets the signal. A second handler is called after the first. */
    onChange?: (value0: string | null) => any
    /** What the app says of a combination pressed: `Err` refuses it with a sentence the box says under it ("Already used by Command Palette"), and it keeps what it held. Each call adds a check; a combination is taken where every one takes it. */
    validate?: (value0: string) => any
    /** Whether a combination needs a modifier held with its key: it does unless told, but a function key (F1 to F24) is taken alone. */
    requireModifier?: boolean
    /** Whose names the keys are drawn with: the platform the app runs on unless told. */
    platform?: "standard" | "mac"
    /** What it is called to tooling: "Shortcut" unless told. It draws nothing: a field gives it its own label. */
    label?: string
    /** What the box says where it holds no shortcut: "Record shortcut" unless told. */
    placeholder?: string
    /** What the box says while it records and no modifier is held: "Press shortcut…" unless told. */
    recordingText?: string
    /** What the cross that empties it is called to tooling: "Clear shortcut" unless told. */
    clearLabel?: string
    /** What the box says under it of a combination refused for having no modifier: "Hold Ctrl, Alt, Shift or the system key with it." unless told. */
    modifierText?: string
    /** A `ShortcutRecorderSize`, or a size the theme's recipe names: `Sm`, 32 high, the board's, unless told. */
    size?: string
    /** Whether what it holds is wrong: its edge is the destructive color. */
    invalid?: boolean
    /** Whether what it holds is allowed, with a caveat: its edge is the warning color. */
    warning?: boolean
    /** Whether what it holds was checked and is right: its edge is the success color. */
    valid?: boolean
    /** Whether it is read and not changed: it does not record, and has no cross. */
    readOnly?: boolean
    /** Whether it takes no input: dimmed, and no stop of Tab. */
    disabled?: boolean
    /** Whether it is as wide as what holds it, in place of the board's 230. */
    fullWidth?: boolean
    /** The name its shortcut has in the form it is in, written as `Accelerator` writes it: `Ctrl+Shift+P`. */
    name?: string
    /** Puts it in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of it over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the box: what is pressed and focused. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const ShortcutRecorderOptional: (props: ShortcutRecorderOptionalProps) => LurqElement

  /** lurq::ui's TreeView, built from its own setters. */
  export interface TreeViewProps extends Omit<Modifiers, "disabled" | "id" | "focusable"> {
    /** What `TreeView` needs: its `selected`. */
    selected?: (string | number | boolean | null) | Signal<string | number | boolean | null>
    /** What `TreeView` needs: its `items`. */
    items?: TreeItemOptions | TreeItemOptions[]
    /** The rows that are open: those whose values the signal has. Opening a row adds it, closing one takes it out. */
    open?: ((string | number | boolean | null) | (string | number | boolean | null)[]) | Signal<(string | number | boolean | null) | (string | number | boolean | null)[]>
    /** The rows that are open, as the app holds them: those of `open`, and `toggle` is told of each row a press or a key asks to open (`true`) or to close. */
    openIds?: [(string | number | boolean | null) | (string | number | boolean | null)[], (value0: string | number | boolean | null, value1: boolean) => any]
    /** Whether a line runs down each level, under the chevron of the row it is in. */
    guides?: boolean
    /** Whether the whole label of a row is said in a tooltip while it is cut with an ellipsis, as `Tooltip::when_cut` says: shown after the theme's delay, and only while the last layout cut the label. Off unless told; a cut label ends in an ellipsis either way. */
    labelTooltipWhenCut?: boolean
    /** The widest the tooltip of a cut label is before its text wraps, in place of the tooltip recipe's, as `Tooltip::max_width` says: an app whose tooltips wrap at 340 says 340. */
    labelTooltipMaxWidth?: Length
    /** Whether no row takes input. */
    disabled?: boolean
    /** What the tree is called, to what reads the tree of the window. It draws nothing. */
    label?: string
    /** Called with what a click, Space, a key with Shift or Ctrl+A selected: the row (`&T`) of a tree of one, the whole new selection (`&T`) of a tree of any number. Not called for a row that was selected already, nor when the app sets the selection. */
    onChange?: (value0: string | number | boolean | null) => any
    /** Called with the row a double press or Enter activates: open the file. */
    onActivate?: (value0: string | number | boolean | null) => any
    /** Called with a row a person asks for beside what is open, in place of pressing it: a press of the middle button, or a press with Ctrl held (Cmd on macOS) and Ctrl+Enter while the row has the focus, in a tree of one selected row (in a tree of any number Ctrl with a press adds the row to the selection, as it does without this). An app with tabs opens the row's place in a new one. Such a press neither selects nor activates the row. It is given the press, whose `shift` asks for a tab that is switched to, as `ListItem::on_open_aside` is. A second handler is called after the first. */
    onOpenAside?: (value0: string | number | boolean | null, value1: MouseEvent) => any
    /** Called with each row a press or a key opens (`true`) or closes: where a lazy item's children are brought as it opens. */
    onOpenChange?: (value0: string | number | boolean | null, value1: boolean) => any
    /** The commands of a row's context menu, for its value, which a press of the row with the secondary button, a long press, the Menu key and Shift+F10 open: the ones the row's ⋯ button opens, Rename, Move, Archive. A row that is disabled has none. Two trees with menus in one window are told apart by their `id`. */
    contextMenu?: (value0: string | number | boolean | null) => any
    /** Called with a row dragged and let go over another, that one, and where it goes by it: before it, into it or after it. Once this is given a row is dragged by a press that moves past 4 pixels; while it is, a line before or after the row under the pointer, or that row marked, shows where it would go. The app moves it: the tree shows what the app then gives. A row is never let go into itself or what it holds, nor where `can_move` says no. Two trees that are dragged in one window are told apart by their `id`. */
    onMove?: (value0: string | number | boolean | null, value1: string | number | boolean | null, value2: "before" | "inside" | "after") => any
    /** Asked, while a row is dragged, whether it may go there: the row dragged, the row under the pointer, and where by it. A place it may not go is not shown and nothing is moved there; where *inside* may not, the tree asks for before or after, by the half of the row the pointer is in. Into an archived folder, a file into a file. Each one given must say yes. */
    canMove?: (value0: string | number | boolean | null, value1: string | number | boolean | null, value2: "before" | "inside" | "after") => any
    /** Puts every row in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this tree over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the root: the rows' column. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const TreeView: (props: TreeViewProps) => LurqElement

  /** lurq::ui's TreeViewMultiple, built from its own setters. */
  export interface TreeViewMultipleProps extends Omit<Modifiers, "disabled" | "id" | "focusable"> {
    /** What `TreeViewMultiple` needs: its `selected`. */
    selected?: ((string | number | boolean | null) | (string | number | boolean | null)[]) | Signal<(string | number | boolean | null) | (string | number | boolean | null)[]>
    /** What `TreeViewMultiple` needs: its `items`. */
    items?: TreeItemOptions | TreeItemOptions[]
    /** The rows that are open: those whose values the signal has. Opening a row adds it, closing one takes it out. */
    open?: ((string | number | boolean | null) | (string | number | boolean | null)[]) | Signal<(string | number | boolean | null) | (string | number | boolean | null)[]>
    /** The rows that are open, as the app holds them: those of `open`, and `toggle` is told of each row a press or a key asks to open (`true`) or to close. */
    openIds?: [(string | number | boolean | null) | (string | number | boolean | null)[], (value0: string | number | boolean | null, value1: boolean) => any]
    /** Whether a line runs down each level, under the chevron of the row it is in. */
    guides?: boolean
    /** Whether the whole label of a row is said in a tooltip while it is cut with an ellipsis, as `Tooltip::when_cut` says: shown after the theme's delay, and only while the last layout cut the label. Off unless told; a cut label ends in an ellipsis either way. */
    labelTooltipWhenCut?: boolean
    /** The widest the tooltip of a cut label is before its text wraps, in place of the tooltip recipe's, as `Tooltip::max_width` says: an app whose tooltips wrap at 340 says 340. */
    labelTooltipMaxWidth?: Length
    /** Whether no row takes input. */
    disabled?: boolean
    /** What the tree is called, to what reads the tree of the window. It draws nothing. */
    label?: string
    /** Called with what a click, Space, a key with Shift or Ctrl+A selected: the row (`&T`) of a tree of one, the whole new selection (`&T`) of a tree of any number. Not called for a row that was selected already, nor when the app sets the selection. */
    onChange?: (value0: (string | number | boolean | null) | (string | number | boolean | null)[]) => any
    /** Called with the row a double press or Enter activates: open the file. */
    onActivate?: (value0: string | number | boolean | null) => any
    /** Called with a row a person asks for beside what is open, in place of pressing it: a press of the middle button, or a press with Ctrl held (Cmd on macOS) and Ctrl+Enter while the row has the focus, in a tree of one selected row (in a tree of any number Ctrl with a press adds the row to the selection, as it does without this). An app with tabs opens the row's place in a new one. Such a press neither selects nor activates the row. It is given the press, whose `shift` asks for a tab that is switched to, as `ListItem::on_open_aside` is. A second handler is called after the first. */
    onOpenAside?: (value0: string | number | boolean | null, value1: MouseEvent) => any
    /** Called with each row a press or a key opens (`true`) or closes: where a lazy item's children are brought as it opens. */
    onOpenChange?: (value0: string | number | boolean | null, value1: boolean) => any
    /** The commands of a row's context menu, for its value, which a press of the row with the secondary button, a long press, the Menu key and Shift+F10 open: the ones the row's ⋯ button opens, Rename, Move, Archive. A row that is disabled has none. Two trees with menus in one window are told apart by their `id`. */
    contextMenu?: (value0: string | number | boolean | null) => any
    /** Called with a row dragged and let go over another, that one, and where it goes by it: before it, into it or after it. Once this is given a row is dragged by a press that moves past 4 pixels; while it is, a line before or after the row under the pointer, or that row marked, shows where it would go. The app moves it: the tree shows what the app then gives. A row is never let go into itself or what it holds, nor where `can_move` says no. Two trees that are dragged in one window are told apart by their `id`. */
    onMove?: (value0: string | number | boolean | null, value1: string | number | boolean | null, value2: "before" | "inside" | "after") => any
    /** Asked, while a row is dragged, whether it may go there: the row dragged, the row under the pointer, and where by it. A place it may not go is not shown and nothing is moved there; where *inside* may not, the tree asks for before or after, by the half of the row the pointer is in. Into an archived folder, a file into a file. Each one given must say yes. */
    canMove?: (value0: string | number | boolean | null, value1: string | number | boolean | null, value2: "before" | "inside" | "after") => any
    /** Puts every row in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this tree over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the root: the rows' column. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const TreeViewMultiple: (props: TreeViewMultipleProps) => LurqElement

  /** lurq::ui's TreeSelect, built from its own setters. */
  export interface TreeSelectProps extends Omit<Modifiers, "placeholder" | "size" | "disabled" | "offset" | "name" | "id" | "focusable"> {
    /** What `TreeSelect` needs: its `value`. */
    value?: (string | number | boolean | null) | Signal<string | number | boolean | null>
    /** What `TreeSelect` needs: its `items`. */
    items?: TreeItemOptions | TreeItemOptions[]
    /** Called with what is chosen after each choice a person makes, after the signal is set: the value of a select of one, `&Option<T>` of an `optional` one, the whole new set of one of any number. Not called for the row chosen already, nor when the app sets the signal. A second handler is called after the first. A handler of another type does not compile: */
    onChange?: (value0: string | number | boolean | null) => any
    /** Whether the panel is open, where the app keeps it. Without one a mounted select keeps it itself. */
    open?: boolean | Signal<boolean>
    /** The branches of the tree that are open: those whose values the signal has. Opening one adds it, closing one takes it out. Without it a mounted select keeps them itself, and opens those the chosen rows are in as its panel opens. */
    branches?: ((string | number | boolean | null) | (string | number | boolean | null)[]) | Signal<(string | number | boolean | null) | (string | number | boolean | null)[]>
    /** The branches that are open, as the app holds them: those of `open`, and `on_branch_change` is told of each a press or a key asks to open (`true`) or to close. */
    branchesControlled?: [(string | number | boolean | null) | (string | number | boolean | null)[], (value0: string | number | boolean | null, value1: boolean) => any]
    /** Called with each branch a press or a key opens (`true`) or closes: where a lazy item's children are brought. */
    onBranchChange?: (value0: string | number | boolean | null, value1: boolean) => any
    /** Whether only the rows that hold nothing can be chosen: a press of a row that holds others opens or closes it in place of choosing it. A select of files, whose folders only lead to them. */
    leavesOnly?: boolean
    /** Whether the trigger of a select of one says the whole path to what is chosen, as the board's does ("crates / lurq / lib.rs"), or its label alone. It says the path unless told otherwise. */
    path?: boolean
    /** What stands between the steps of the path the trigger says: " / " unless it is told otherwise. */
    separatorText?: string
    /** How many labels the trigger of a select of any number says at most: the rest are counted after them, "+2". */
    maxShown?: number
    /** What the trigger says while nothing is chosen. */
    placeholder?: string
    /** What the select is called, to what reads the tree. The field it is in shows its label. */
    label?: string
    /** A `TreeSelectSize`, or a size the theme's recipe names. */
    size?: string
    /** Whether what is chosen is wrong, or nothing is and something has to be. Of invalid, warning and valid, the first that is set is the one shown. */
    invalid?: boolean
    /** Whether what is chosen is allowed with a caveat. */
    warning?: boolean
    /** Whether what is chosen was checked and is right. */
    valid?: boolean
    /** Whether what is chosen can be read and not changed: the panel does not open. It keeps the focus and is read by what reads the tree. */
    readOnly?: boolean
    /** Whether the select takes no input. */
    disabled?: boolean
    /** Whether the select is as wide as what holds it, in place of the design's 260. */
    fullWidth?: boolean
    /** Whether the trigger has a cross before its chevron, while something is chosen, that takes it away: of a select that may hold none (`optional`, `multiple`). */
    clearable?: boolean
    /** What the clear control is called to what reads the tree: "Clear" unless it is told otherwise. */
    clearLabel?: string
    /** What the panel says where the tree has no items: "No options" unless it is told otherwise. */
    emptyText?: string
    /** What the panel and its tree are called to what reads the tree, in place of the select's label. */
    panelLabel?: string
    /** Which side of the trigger the panel is on, and which edge of it it lines up with: under it at its start by default. */
    placement?: "topStart" | "top" | "topEnd" | "bottomStart" | "bottom" | "bottomEnd" | "leftStart" | "left" | "leftEnd" | "rightStart" | "right" | "rightEnd"
    /** How far the panel is from the trigger, along the side it is on: the theme's smallest spacing by default. */
    offset?: Length
    /** What the panel does where there is no room for it on its side. */
    collision?: "none" | "clamp" | "flip" | "flipThenClamp"
    /** Draws the panel in place under the trigger, open or not: for a gallery, a screenshot, a test. */
    inline?: boolean
    /** Whether Escape closes the panel. `true` by default. */
    dismissOnEscape?: boolean
    /** Whether a press outside the panel and the trigger closes it. `true` by default. */
    dismissOnOutsidePress?: boolean
    /** Called with whether the panel is open after each change a person makes: a press of the trigger, a choice, Escape, a press outside. Not called when the app sets the signal. */
    onOpenChange?: (value0: boolean) => any
    /** Called after a person closed the panel by Escape or a press outside it: not by a choice, nor a press of the trigger. */
    onDismiss?: () => any
    /** The name the select's value has in the form it is in: what the trigger says. */
    name?: string
    /** Puts the select in a state the theme's recipe names (`TreeSelectState`), or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this select over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the trigger: what is pressed and focused. Its panel has this id with `-panel` after it, its tree with `-tree`, and its clear control with `-clear`. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const TreeSelect: (props: TreeSelectProps) => LurqElement

  /** lurq::ui's TreeSelectOptional, built from its own setters. */
  export interface TreeSelectOptionalProps extends Omit<Modifiers, "placeholder" | "size" | "disabled" | "offset" | "name" | "id" | "focusable"> {
    /** What `TreeSelectOptional` needs: its `value`. */
    value?: (string | number | boolean | null) | Signal<string | number | boolean | null>
    /** What `TreeSelectOptional` needs: its `items`. */
    items?: TreeItemOptions | TreeItemOptions[]
    /** Called with what is chosen after each choice a person makes, after the signal is set: the value of a select of one, `&Option<T>` of an `optional` one, the whole new set of one of any number. Not called for the row chosen already, nor when the app sets the signal. A second handler is called after the first. A handler of another type does not compile: */
    onChange?: (value0: string | number | boolean | null) => any
    /** Whether the panel is open, where the app keeps it. Without one a mounted select keeps it itself. */
    open?: boolean | Signal<boolean>
    /** The branches of the tree that are open: those whose values the signal has. Opening one adds it, closing one takes it out. Without it a mounted select keeps them itself, and opens those the chosen rows are in as its panel opens. */
    branches?: ((string | number | boolean | null) | (string | number | boolean | null)[]) | Signal<(string | number | boolean | null) | (string | number | boolean | null)[]>
    /** The branches that are open, as the app holds them: those of `open`, and `on_branch_change` is told of each a press or a key asks to open (`true`) or to close. */
    branchesControlled?: [(string | number | boolean | null) | (string | number | boolean | null)[], (value0: string | number | boolean | null, value1: boolean) => any]
    /** Called with each branch a press or a key opens (`true`) or closes: where a lazy item's children are brought. */
    onBranchChange?: (value0: string | number | boolean | null, value1: boolean) => any
    /** Whether only the rows that hold nothing can be chosen: a press of a row that holds others opens or closes it in place of choosing it. A select of files, whose folders only lead to them. */
    leavesOnly?: boolean
    /** Whether the trigger of a select of one says the whole path to what is chosen, as the board's does ("crates / lurq / lib.rs"), or its label alone. It says the path unless told otherwise. */
    path?: boolean
    /** What stands between the steps of the path the trigger says: " / " unless it is told otherwise. */
    separatorText?: string
    /** How many labels the trigger of a select of any number says at most: the rest are counted after them, "+2". */
    maxShown?: number
    /** What the trigger says while nothing is chosen. */
    placeholder?: string
    /** What the select is called, to what reads the tree. The field it is in shows its label. */
    label?: string
    /** A `TreeSelectSize`, or a size the theme's recipe names. */
    size?: string
    /** Whether what is chosen is wrong, or nothing is and something has to be. Of invalid, warning and valid, the first that is set is the one shown. */
    invalid?: boolean
    /** Whether what is chosen is allowed with a caveat. */
    warning?: boolean
    /** Whether what is chosen was checked and is right. */
    valid?: boolean
    /** Whether what is chosen can be read and not changed: the panel does not open. It keeps the focus and is read by what reads the tree. */
    readOnly?: boolean
    /** Whether the select takes no input. */
    disabled?: boolean
    /** Whether the select is as wide as what holds it, in place of the design's 260. */
    fullWidth?: boolean
    /** Whether the trigger has a cross before its chevron, while something is chosen, that takes it away: of a select that may hold none (`optional`, `multiple`). */
    clearable?: boolean
    /** What the clear control is called to what reads the tree: "Clear" unless it is told otherwise. */
    clearLabel?: string
    /** What the panel says where the tree has no items: "No options" unless it is told otherwise. */
    emptyText?: string
    /** What the panel and its tree are called to what reads the tree, in place of the select's label. */
    panelLabel?: string
    /** Which side of the trigger the panel is on, and which edge of it it lines up with: under it at its start by default. */
    placement?: "topStart" | "top" | "topEnd" | "bottomStart" | "bottom" | "bottomEnd" | "leftStart" | "left" | "leftEnd" | "rightStart" | "right" | "rightEnd"
    /** How far the panel is from the trigger, along the side it is on: the theme's smallest spacing by default. */
    offset?: Length
    /** What the panel does where there is no room for it on its side. */
    collision?: "none" | "clamp" | "flip" | "flipThenClamp"
    /** Draws the panel in place under the trigger, open or not: for a gallery, a screenshot, a test. */
    inline?: boolean
    /** Whether Escape closes the panel. `true` by default. */
    dismissOnEscape?: boolean
    /** Whether a press outside the panel and the trigger closes it. `true` by default. */
    dismissOnOutsidePress?: boolean
    /** Called with whether the panel is open after each change a person makes: a press of the trigger, a choice, Escape, a press outside. Not called when the app sets the signal. */
    onOpenChange?: (value0: boolean) => any
    /** Called after a person closed the panel by Escape or a press outside it: not by a choice, nor a press of the trigger. */
    onDismiss?: () => any
    /** The name the select's value has in the form it is in: what the trigger says. */
    name?: string
    /** Puts the select in a state the theme's recipe names (`TreeSelectState`), or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this select over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the trigger: what is pressed and focused. Its panel has this id with `-panel` after it, its tree with `-tree`, and its clear control with `-clear`. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const TreeSelectOptional: (props: TreeSelectOptionalProps) => LurqElement

  /** lurq::ui's TreeSelectMultiple, built from its own setters. */
  export interface TreeSelectMultipleProps extends Omit<Modifiers, "placeholder" | "size" | "disabled" | "offset" | "name" | "id" | "focusable"> {
    /** What `TreeSelectMultiple` needs: its `values`. */
    values?: ((string | number | boolean | null) | (string | number | boolean | null)[]) | Signal<(string | number | boolean | null) | (string | number | boolean | null)[]>
    /** What `TreeSelectMultiple` needs: its `items`. */
    items?: TreeItemOptions | TreeItemOptions[]
    /** Called with what is chosen after each choice a person makes, after the signal is set: the value of a select of one, `&Option<T>` of an `optional` one, the whole new set of one of any number. Not called for the row chosen already, nor when the app sets the signal. A second handler is called after the first. A handler of another type does not compile: */
    onChange?: (value0: (string | number | boolean | null) | (string | number | boolean | null)[]) => any
    /** Whether the panel is open, where the app keeps it. Without one a mounted select keeps it itself. */
    open?: boolean | Signal<boolean>
    /** The branches of the tree that are open: those whose values the signal has. Opening one adds it, closing one takes it out. Without it a mounted select keeps them itself, and opens those the chosen rows are in as its panel opens. */
    branches?: ((string | number | boolean | null) | (string | number | boolean | null)[]) | Signal<(string | number | boolean | null) | (string | number | boolean | null)[]>
    /** The branches that are open, as the app holds them: those of `open`, and `on_branch_change` is told of each a press or a key asks to open (`true`) or to close. */
    branchesControlled?: [(string | number | boolean | null) | (string | number | boolean | null)[], (value0: string | number | boolean | null, value1: boolean) => any]
    /** Called with each branch a press or a key opens (`true`) or closes: where a lazy item's children are brought. */
    onBranchChange?: (value0: string | number | boolean | null, value1: boolean) => any
    /** Whether only the rows that hold nothing can be chosen: a press of a row that holds others opens or closes it in place of choosing it. A select of files, whose folders only lead to them. */
    leavesOnly?: boolean
    /** Whether the trigger of a select of one says the whole path to what is chosen, as the board's does ("crates / lurq / lib.rs"), or its label alone. It says the path unless told otherwise. */
    path?: boolean
    /** What stands between the steps of the path the trigger says: " / " unless it is told otherwise. */
    separatorText?: string
    /** How many labels the trigger of a select of any number says at most: the rest are counted after them, "+2". */
    maxShown?: number
    /** What the trigger says while nothing is chosen. */
    placeholder?: string
    /** What the select is called, to what reads the tree. The field it is in shows its label. */
    label?: string
    /** A `TreeSelectSize`, or a size the theme's recipe names. */
    size?: string
    /** Whether what is chosen is wrong, or nothing is and something has to be. Of invalid, warning and valid, the first that is set is the one shown. */
    invalid?: boolean
    /** Whether what is chosen is allowed with a caveat. */
    warning?: boolean
    /** Whether what is chosen was checked and is right. */
    valid?: boolean
    /** Whether what is chosen can be read and not changed: the panel does not open. It keeps the focus and is read by what reads the tree. */
    readOnly?: boolean
    /** Whether the select takes no input. */
    disabled?: boolean
    /** Whether the select is as wide as what holds it, in place of the design's 260. */
    fullWidth?: boolean
    /** Whether the trigger has a cross before its chevron, while something is chosen, that takes it away: of a select that may hold none (`optional`, `multiple`). */
    clearable?: boolean
    /** What the clear control is called to what reads the tree: "Clear" unless it is told otherwise. */
    clearLabel?: string
    /** What the panel says where the tree has no items: "No options" unless it is told otherwise. */
    emptyText?: string
    /** What the panel and its tree are called to what reads the tree, in place of the select's label. */
    panelLabel?: string
    /** Which side of the trigger the panel is on, and which edge of it it lines up with: under it at its start by default. */
    placement?: "topStart" | "top" | "topEnd" | "bottomStart" | "bottom" | "bottomEnd" | "leftStart" | "left" | "leftEnd" | "rightStart" | "right" | "rightEnd"
    /** How far the panel is from the trigger, along the side it is on: the theme's smallest spacing by default. */
    offset?: Length
    /** What the panel does where there is no room for it on its side. */
    collision?: "none" | "clamp" | "flip" | "flipThenClamp"
    /** Draws the panel in place under the trigger, open or not: for a gallery, a screenshot, a test. */
    inline?: boolean
    /** Whether Escape closes the panel. `true` by default. */
    dismissOnEscape?: boolean
    /** Whether a press outside the panel and the trigger closes it. `true` by default. */
    dismissOnOutsidePress?: boolean
    /** Called with whether the panel is open after each change a person makes: a press of the trigger, a choice, Escape, a press outside. Not called when the app sets the signal. */
    onOpenChange?: (value0: boolean) => any
    /** Called after a person closed the panel by Escape or a press outside it: not by a choice, nor a press of the trigger. */
    onDismiss?: () => any
    /** The name the select's value has in the form it is in: what the trigger says. */
    name?: string
    /** Puts the select in a state the theme's recipe names (`TreeSelectState`), or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this select over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the trigger: what is pressed and focused. Its panel has this id with `-panel` after it, its tree with `-tree`, and its clear control with `-clear`. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const TreeSelectMultiple: (props: TreeSelectMultipleProps) => LurqElement

  /** lurq::ui's Cascader, built from its own setters. */
  export interface CascaderProps extends Omit<Modifiers, "placeholder" | "size" | "disabled" | "offset" | "name" | "id" | "focusable"> {
    /** What `Cascader` needs: its `value`. */
    value?: (string | number | boolean | null) | Signal<string | number | boolean | null>
    /** What `Cascader` needs: its `items`. */
    items?: TreeItemOptions | TreeItemOptions[]
    /** Called with what is chosen after each choice a person makes, after the signal is set: the value of a cascader of one, `&Option<T>` of an `optional` one. Not called for the option chosen already, nor when the app sets the signal. A second handler is called after the first. A handler of another type does not compile: */
    onChange?: (value0: string | number | boolean | null) => any
    /** Whether the panel is open, where the app keeps it. Without one a mounted cascader keeps it itself. */
    open?: boolean | Signal<boolean>
    /** Called with an item marked `lazy` that holds nothing yet, when its column opens: where the app brings its children and gives them to it. A second handler is called after the first. */
    onLoad?: (value0: string | number | boolean | null) => any
    /** Whether only an option that holds nothing can be chosen, as the board's cascader has it: a press of one that holds others opens its column. `true` unless told otherwise; without it a press or Enter chooses any option, and a choice of one that holds others leaves the panel open on its column. */
    leavesOnly?: boolean
    /** Whether the pointer on an option that holds others opens its column, as a menu's submenu opens, in place of a press. A press opens it either way. */
    openOnHover?: boolean
    /** Whether the trigger says the whole path to what is chosen, as the board's does ("Europe / Ukraine / Kyiv"), or its label alone. It says the path unless told otherwise. */
    path?: boolean
    /** What stands between the steps of the path the trigger says: " / " unless it is told otherwise. */
    separatorText?: string
    /** What the trigger says while nothing is chosen. */
    placeholder?: string
    /** What the cascader is called, to what reads the tree. The field it is in shows its label. */
    label?: string
    /** A `CascaderSize`, or a size the theme's recipe names. */
    size?: string
    /** Whether what is chosen is wrong, or nothing is and something has to be. Of invalid, warning and valid, the first that is set is the one shown. */
    invalid?: boolean
    /** Whether what is chosen is allowed with a caveat. */
    warning?: boolean
    /** Whether what is chosen was checked and is right. */
    valid?: boolean
    /** Whether what is chosen can be read and not changed: the panel does not open. */
    readOnly?: boolean
    /** Whether the cascader takes no input. */
    disabled?: boolean
    /** Whether the trigger is as wide as what holds it, in place of the design's 260. */
    fullWidth?: boolean
    /** Whether the trigger has a cross before its chevron, while something is chosen, that takes it away: of a cascader that may hold none (`optional`). */
    clearable?: boolean
    /** What the clear control is called to what reads the tree: the locale's "Clear" unless it is told otherwise. */
    clearLabel?: string
    /** What the panel says where there are no items: the locale's "No options" unless it is told otherwise. */
    emptyText?: string
    /** What the spinner of a column whose options are on their way is called to what reads the tree: the locale's "Loading" unless it is told otherwise. */
    loadingLabel?: string
    /** What the panel and its columns are called to what reads the tree, in place of the cascader's label. */
    panelLabel?: string
    /** Which side of the trigger the panel is on, and which edge of it it lines up with: under it at its start by default. */
    placement?: "topStart" | "top" | "topEnd" | "bottomStart" | "bottom" | "bottomEnd" | "leftStart" | "left" | "leftEnd" | "rightStart" | "right" | "rightEnd"
    /** How far the panel is from the trigger, along the side it is on: the theme's smallest spacing by default. */
    offset?: Length
    /** What the panel does where there is no room for it on its side. */
    collision?: "none" | "clamp" | "flip" | "flipThenClamp"
    /** Draws the panel in place under the trigger, open or not: for a gallery, a screenshot, a test. */
    inline?: boolean
    /** Whether Escape closes the panel. `true` by default. */
    dismissOnEscape?: boolean
    /** Whether a press outside the panel and the trigger closes it. `true` by default. */
    dismissOnOutsidePress?: boolean
    /** Called with whether the panel is open after each change a person makes: a press of the trigger, a choice, Escape, a press outside. Not called when the app sets the signal. */
    onOpenChange?: (value0: boolean) => any
    /** Called after a person closed the panel by Escape or a press outside it: not by a choice, nor a press of the trigger. */
    onDismiss?: () => any
    /** The name the cascader's value has in the form it is in: what the trigger says. */
    name?: string
    /** Puts the cascader in a state the theme's recipe names (`CascaderState`), or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this cascader over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the trigger: what is pressed and focused. Its panel has this id with `-panel` after it, its columns with `-columns` (each column that and `-column-` and its place), and its clear control with `-clear`. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const Cascader: (props: CascaderProps) => LurqElement

  /** lurq::ui's CascaderOptional, built from its own setters. */
  export interface CascaderOptionalProps extends Omit<Modifiers, "placeholder" | "size" | "disabled" | "offset" | "name" | "id" | "focusable"> {
    /** What `CascaderOptional` needs: its `value`. */
    value?: (string | number | boolean | null) | Signal<string | number | boolean | null>
    /** What `CascaderOptional` needs: its `items`. */
    items?: TreeItemOptions | TreeItemOptions[]
    /** Called with what is chosen after each choice a person makes, after the signal is set: the value of a cascader of one, `&Option<T>` of an `optional` one. Not called for the option chosen already, nor when the app sets the signal. A second handler is called after the first. A handler of another type does not compile: */
    onChange?: (value0: string | number | boolean | null) => any
    /** Whether the panel is open, where the app keeps it. Without one a mounted cascader keeps it itself. */
    open?: boolean | Signal<boolean>
    /** Called with an item marked `lazy` that holds nothing yet, when its column opens: where the app brings its children and gives them to it. A second handler is called after the first. */
    onLoad?: (value0: string | number | boolean | null) => any
    /** Whether only an option that holds nothing can be chosen, as the board's cascader has it: a press of one that holds others opens its column. `true` unless told otherwise; without it a press or Enter chooses any option, and a choice of one that holds others leaves the panel open on its column. */
    leavesOnly?: boolean
    /** Whether the pointer on an option that holds others opens its column, as a menu's submenu opens, in place of a press. A press opens it either way. */
    openOnHover?: boolean
    /** Whether the trigger says the whole path to what is chosen, as the board's does ("Europe / Ukraine / Kyiv"), or its label alone. It says the path unless told otherwise. */
    path?: boolean
    /** What stands between the steps of the path the trigger says: " / " unless it is told otherwise. */
    separatorText?: string
    /** What the trigger says while nothing is chosen. */
    placeholder?: string
    /** What the cascader is called, to what reads the tree. The field it is in shows its label. */
    label?: string
    /** A `CascaderSize`, or a size the theme's recipe names. */
    size?: string
    /** Whether what is chosen is wrong, or nothing is and something has to be. Of invalid, warning and valid, the first that is set is the one shown. */
    invalid?: boolean
    /** Whether what is chosen is allowed with a caveat. */
    warning?: boolean
    /** Whether what is chosen was checked and is right. */
    valid?: boolean
    /** Whether what is chosen can be read and not changed: the panel does not open. */
    readOnly?: boolean
    /** Whether the cascader takes no input. */
    disabled?: boolean
    /** Whether the trigger is as wide as what holds it, in place of the design's 260. */
    fullWidth?: boolean
    /** Whether the trigger has a cross before its chevron, while something is chosen, that takes it away: of a cascader that may hold none (`optional`). */
    clearable?: boolean
    /** What the clear control is called to what reads the tree: the locale's "Clear" unless it is told otherwise. */
    clearLabel?: string
    /** What the panel says where there are no items: the locale's "No options" unless it is told otherwise. */
    emptyText?: string
    /** What the spinner of a column whose options are on their way is called to what reads the tree: the locale's "Loading" unless it is told otherwise. */
    loadingLabel?: string
    /** What the panel and its columns are called to what reads the tree, in place of the cascader's label. */
    panelLabel?: string
    /** Which side of the trigger the panel is on, and which edge of it it lines up with: under it at its start by default. */
    placement?: "topStart" | "top" | "topEnd" | "bottomStart" | "bottom" | "bottomEnd" | "leftStart" | "left" | "leftEnd" | "rightStart" | "right" | "rightEnd"
    /** How far the panel is from the trigger, along the side it is on: the theme's smallest spacing by default. */
    offset?: Length
    /** What the panel does where there is no room for it on its side. */
    collision?: "none" | "clamp" | "flip" | "flipThenClamp"
    /** Draws the panel in place under the trigger, open or not: for a gallery, a screenshot, a test. */
    inline?: boolean
    /** Whether Escape closes the panel. `true` by default. */
    dismissOnEscape?: boolean
    /** Whether a press outside the panel and the trigger closes it. `true` by default. */
    dismissOnOutsidePress?: boolean
    /** Called with whether the panel is open after each change a person makes: a press of the trigger, a choice, Escape, a press outside. Not called when the app sets the signal. */
    onOpenChange?: (value0: boolean) => any
    /** Called after a person closed the panel by Escape or a press outside it: not by a choice, nor a press of the trigger. */
    onDismiss?: () => any
    /** The name the cascader's value has in the form it is in: what the trigger says. */
    name?: string
    /** Puts the cascader in a state the theme's recipe names (`CascaderState`), or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this cascader over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the trigger: what is pressed and focused. Its panel has this id with `-panel` after it, its columns with `-columns` (each column that and `-column-` and its place), and its clear control with `-clear`. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const CascaderOptional: (props: CascaderOptionalProps) => LurqElement

  /** lurq::ui's ColumnView, built from its own setters. */
  export interface ColumnViewProps extends Omit<Modifiers, "disabled" | "id" | "focusable"> {
    /** What `ColumnView` needs: its `path`. */
    path?: ((string | number | boolean | null) | (string | number | boolean | null)[]) | Signal<(string | number | boolean | null) | (string | number | boolean | null)[]>
    /** What `ColumnView` needs: its `items`. */
    items?: TreeItemOptions | TreeItemOptions[]
    /** Called with the whole new path after a press or a key changes it, after the signal is set: the values from the top down to the item chosen. Not called for the path chosen already, nor when the app sets the signal. A second handler is called after the first. */
    onChange?: (value0: (string | number | boolean | null) | (string | number | boolean | null)[]) => any
    /** Called with the item a double press or Enter activates: open the file. */
    onActivate?: (value0: string | number | boolean | null) => any
    /** Whether a single press of an item activates it as well as choosing it, in place of a double press: a menu of columns, a cascader's. */
    pressActivates?: boolean
    /** Whether an item that holds others is activated by Enter and by the press that activates. It is unless told otherwise; without it Enter goes into what the item holds, as Right does, and only an item that holds nothing is activated: a cascader of which only the leaves are chosen. */
    activateBranches?: boolean
    /** Whether the pointer on an item that holds others chooses it, opening its column, as a menu's submenu opens. */
    openOnHover?: boolean
    /** Whether no item takes input. */
    disabled?: boolean
    /** What the view is called, to what reads the tree of the window. It draws nothing. */
    label?: string
    /** What the spinner of a column whose items are on their way is called to what reads the tree: "Loading" unless it is told otherwise. */
    loadingLabel?: string
    /** Puts the view in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this view over what the theme gives it: `style(ColumnViewPart::Root, |s| s.height(320.0))`. */
    style?: [string, PartStyleOptions]
    /** The id of the root. Each column has this id with `-column-` and its place after it, from 0. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const ColumnView: (props: ColumnViewProps) => LurqElement

  /** lurq::ui's Transfer, built from its own setters. */
  export interface TransferProps extends Omit<Modifiers, "disabled" | "id" | "focusable"> {
    /** What `Transfer` needs: its `value`. */
    value?: ((string | number | boolean | null) | (string | number | boolean | null)[]) | Signal<(string | number | boolean | null) | (string | number | boolean | null)[]>
    /** What `Transfer` needs: its `items`. */
    items?: SelectOptionOptions | SelectOptionOptions[]
    /** Called with the whole new value, the items on the right, after a move, after the signal is set. Not called when the app sets the signal. A second handler is called after the first. */
    onChange?: (value0: (string | number | boolean | null) | (string | number | boolean | null)[]) => any
    /** What is checked, in either list, where the app keeps it: the values the signal has. Without it a mounted transfer keeps it itself. A move takes what it moved out of it. */
    checked?: ((string | number | boolean | null) | (string | number | boolean | null)[]) | Signal<(string | number | boolean | null) | (string | number | boolean | null)[]>
    /** What is checked, as the app holds it: `checked`, and `on_checked_change` is told what a press or a key asks it to be. */
    checkedControlled?: [(string | number | boolean | null) | (string | number | boolean | null)[], (value0: (string | number | boolean | null) | (string | number | boolean | null)[]) => any]
    /** Called with the whole of what is checked, in both lists, after each press, key or move that changes it. */
    onCheckedChange?: (value0: (string | number | boolean | null) | (string | number | boolean | null)[]) => any
    /** What the left list is called, in its header and to what reads the tree: the locale's "Available" unless it is told otherwise. */
    sourceTitle?: string
    /** What the right list is called: the locale's "Selected" unless it is told otherwise. */
    targetTitle?: string
    /** What a list's header says of how many of its items are checked, of how many: "1/3" unless it is told otherwise. */
    countText?: (value0: number, value1: number) => any
    /** What the checkbox in a list's header is called to what reads the tree: the locale's "Select all" unless it is told otherwise. */
    selectAllLabel?: string
    /** What the button that moves to the right is called: the locale's "Add" unless it is told otherwise. */
    addLabel?: string
    /** What the button that moves back to the left is called: the locale's "Remove" unless it is told otherwise. */
    removeLabel?: string
    /** What a list with no items says: the locale's "No items" unless it is told otherwise. */
    emptyText?: string
    /** What the transfer is called, to what reads the tree. It draws nothing. */
    label?: string
    /** Whether nothing in the transfer takes input. */
    disabled?: boolean
    /** The density its items are at, whatever the theme is at: how high each is. */
    density?: "compact" | "default" | "comfortable" | "touch"
    /** Puts the transfer in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this transfer over what the theme gives it: `style(TransferPart::List, |s| s.width(240.0))`. */
    style?: [string, PartStyleOptions]
    /** The id of the root. The left list's box has this id with `-source` after it, its items `-source-0` and on, its header's checkbox `-source-all`; the right list's the same with `-target`; the buttons `-add` and `-remove`. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const Transfer: (props: TransferProps) => LurqElement

  /** lurq::ui's SortableList, built from its own setters. */
  export interface SortableListProps extends Omit<Modifiers, "disabled" | "id" | "focusable"> {
    /** What `SortableList` needs: its `items`. */
    items?: SortableItemOptions | SortableItemOptions[]
    /** Called when a person moves one row: with where it was and where it goes, as it is taken out of the list and put back (`rows.insert(to, rows.remove(from))`), by a drag or by Alt with a key. A drag that Escape ends, and one let go where the row was, tell nothing. The app reorders its rows. A second handler is called after the first. */
    onReorder?: (value0: number, value1: number) => any
    /** Called when a person moves several selected rows together: with where they were, in order, and where the first of them goes in the list without them (`move_rows` does it to a `Vec`). One row moved is told to `on_reorder`. */
    onReorderMany?: (value0: number | number[], value1: number) => any
    /** The rows that are selected: those whose values the signal has. A press selects a row, with Ctrl and Shift as a list of files has them, and the selected rows are dragged together. A list without it has no selection. */
    selected?: ((string | number | boolean | null) | (string | number | boolean | null)[]) | Signal<(string | number | boolean | null) | (string | number | boolean | null)[]>
    /** The rows that are selected, as the app holds them: `selected`, and `on_selected_change` is told the whole new selection a press or a key asks for. */
    selectedControlled?: [(string | number | boolean | null) | (string | number | boolean | null)[], (value0: (string | number | boolean | null) | (string | number | boolean | null)[]) => any]
    /** Called with the whole new selection after a press or a key changes it, after the signal is set. Not called when the app sets the signal. */
    onSelectedChange?: (value0: (string | number | boolean | null) | (string | number | boolean | null)[]) => any
    /** Whether each row has its grip at its start. It has unless told otherwise. */
    handle?: boolean
    /** Whether a row is dragged by its grip alone, and not by the rest of it: for rows that hold what is pressed or selected itself. */
    handleOnly?: boolean
    /** Whether no row is moved or selected. */
    disabled?: boolean
    /** What the list is called, to what reads the tree. It draws nothing. */
    label?: string
    /** Puts the list in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this list over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the list's root. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const SortableList: (props: SortableListProps) => LurqElement

  /** lurq::ui's Timeline, built from its own setters. */
  export interface TimelineProps extends Omit<Modifiers, "size" | "align" | "id" | "focusable"> {
    /** What `Timeline` needs: its `items`. */
    items?: TimelineItemOptions | TimelineItemOptions[]
    /** Adds an item after those it has. */
    item?: TimelineItemOptions
    /** Which way the items run: `Vertical`, one under another, the line down (the default and the board's), or `Horizontal`, side by side, the line across and each item's text under its mark. */
    orientation?: "horizontal" | "vertical"
    /** A `TimelineSize`, or a size the theme's recipe names. */
    size?: string
    /** Where the items' text stands about the line: a `TimelineAlign`. */
    align?: "start" | "alternate" | "timeColumn"
    /** Called with the value of the item pressed, after the item's own handlers: every item that is not disabled is then pressed. A second handler is called after the first. */
    onSelect?: (value0: string | number | boolean | null) => any
    /** Called when the item at the end that shows more is pressed: there is more to load. A timeline with it has that item; the app stops giving it once it has loaded everything. A second handler is called after the first. */
    onLoadMore?: () => any
    /** Whether the next page is being loaded: the item that shows more has a spinner for its mark and takes no press. */
    loading?: boolean
    /** What the button that shows more says: "Show more" when not given. */
    moreLabel?: string
    /** What that button says while the next page is loading: "Loading" when not given. */
    loadingText?: string
    /** What the timeline is called, to what reads the tree: "History". */
    label?: string
    /** Puts the timeline in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this timeline over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the list of the items. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const Timeline: (props: TimelineProps) => LurqElement

  /** lurq::ui's CommandBar, built from its own setters. */
  export interface CommandBarProps extends Omit<Modifiers, "disabled" | "id" | "focusable"> {
    /** What `CommandBar` needs: its `value`. */
    value?: (string | number | boolean | null) | Signal<string | number | boolean | null>
    /** What `CommandBar` needs: its `tabs`. */
    tabs?: CommandBarTabOptions | CommandBarTabOptions[]
    /** Called when a person selects a tab other than the selected one, with its value: after the signal is set where the bar is bound. */
    onChange?: (value0: string | number | boolean | null) => any
    /** What the bar is called, to what reads the tree: "Commands" by default. The row of its commands is called by the selected tab. */
    label?: string
    /** Whether the bar's tabs and commands take no input: a window that is busy. */
    disabled?: boolean
    /** What the button at the end of the bar is called, in its tooltip and to what reads the tree: "More commands" by default. */
    moreLabel?: string
    /** Puts the bar in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this bar over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the bar. Its row of tabs has this id with `-tabs` after it, the row of commands `-bar`, the button at its end `-bar-more` and the menu `-bar-menu`. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const CommandBar: (props: CommandBarProps) => LurqElement

  /** lurq::ui's RadioCardGroup, built from its own setters. */
  export interface RadioCardGroupProps extends Omit<Modifiers, "focusable"> {
    /** What `RadioCardGroup` needs: its `selected`. */
    selected?: (string | number | boolean | null) | Signal<string | number | boolean | null>
    /** What `RadioCardGroup` needs: its `cards`. */
    cards?: ([string | number | boolean | null, RadioCardOptions]) | ([string | number | boolean | null, RadioCardOptions])[]
    /** Called on a press of a card that is not the one selected, with its value, after the signal the group is bound to is set. A press of the one selected calls nothing; that the app sets the signal calls nothing. A second handler is called after the first. */
    onChange?: (value0: string | number | boolean | null) => any
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const RadioCardGroup: (props: RadioCardGroupProps) => LurqElement

  /** lurq::ui's CheckboxCardGroup, built from its own setters. */
  export interface CheckboxCardGroupProps extends Omit<Modifiers, "focusable"> {
    /** What `CheckboxCardGroup` needs: its `checked`. */
    checked?: ((string | number | boolean | null) | (string | number | boolean | null)[]) | Signal<(string | number | boolean | null) | (string | number | boolean | null)[]>
    /** What `CheckboxCardGroup` needs: its `cards`. */
    cards?: ([string | number | boolean | null, CheckboxCardOptions]) | ([string | number | boolean | null, CheckboxCardOptions])[]
    /** Called on a press, with the whole new set of values checked, after the signal the group is bound to is set. That the app sets the signal calls nothing. A second handler is called after the first. */
    onChange?: (value0: (string | number | boolean | null) | (string | number | boolean | null)[]) => any
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const CheckboxCardGroup: (props: CheckboxCardGroupProps) => LurqElement

  /** lurq::ui's EventCalendar, built from its own setters. */
  export interface EventCalendarProps extends Omit<Modifiers, "disabled" | "id" | "focusable"> {
    /** What `EventCalendar` needs: its `value`. */
    value?: (string | null) | Signal<string | null>
    /** What `EventCalendar` needs: its `events`. */
    events?: CalendarEventOptions | CalendarEventOptions[]
    /** Adds an event. */
    event?: CalendarEventOptions
    /** What the calendar shows at once: a week (the default, the design's), a month, or one day. */
    period?: "month" | "week" | "day"
    /** The date whose week, month or day the calendar shows, the app's. The buttons of its header and the keys that leave the period set it. */
    shown?: string | Signal<string>
    /** Whether Saturdays and Sundays are shown: they are unless told. Without them a week is the five days the design draws. */
    weekends?: boolean
    /** Whether the calendar has its header: the buttons that show the period before and after, what the period is, and the button that shows today. It has unless told; the design draws the days alone. */
    header?: boolean
    /** How many events of a day are shown at most: with more, one fewer are shown, and "+N more" in the place of the last. Four in a week and three in a month unless told, as many as their days are high; a day alone shows all. */
    maxShown?: number
    /** The day the weeks start on, in place of the locale's. */
    firstDay?: "monday" | "tuesday" | "wednesday" | "thursday" | "friday" | "saturday" | "sunday"
    /** The day the calendar marks as today, in place of the system's. */
    today?: string
    /** Whether the calendar takes no input. */
    disabled?: boolean
    /** Called when a person chooses another day, with it: a press or Enter on a day, or a press of its "+N more". Bound to a signal, the value is set already. Not called for the day chosen already, nor when the app sets the value. A second handler is called after the first. */
    onChange?: (value0: string) => any
    /** Called when an event is pressed, with what the event is to the app, after the event's own handlers. A press of an event does not choose its day. A second handler is called after the first. */
    onSelect?: (value0: string | number | boolean | null) => any
    /** Called when the "+N more" of a day is pressed, with the day, after the day is chosen: an app shows the day alone, or a list of what is on it. */
    onMore?: (value0: string) => any
    /** What the calendar is called to what reads the tree: its box, which is then a `group`. Its days are a `grid` called by the period shown whatever this says. */
    label?: string
    /** What the button that shows the period before is called to what reads the tree, in place of the locale's "Previous month", "Previous week" or "Previous day". */
    previousLabel?: string
    /** What the button that shows the period after is called, in place of the locale's. */
    nextLabel?: string
    /** What the button that shows today says, in place of the locale's "Today". */
    todayLabel?: string
    /** What stands for the events of a day that are not shown, given how many: "+2 more" unless told. */
    moreText?: (value0: number) => any
    /** Puts the calendar in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this calendar over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of its box. Each day has it with `-day-` and the date after it: `team-day-2026-11-12`; the buttons have it with `-nav-previous`, `-nav-next` and `-today`, the "+N more" of a day with `-more-` and the date, each weekday's name with `-weekday-` and its English short name (`team-weekday-mon`), and its other parts with `-` and the part's name. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const EventCalendar: (props: EventCalendarProps) => LurqElement

  /** lurq::ui's Gallery, built from its own setters. */
  export interface GalleryProps extends Omit<Modifiers, "focusable" | "aspectRatio" | "size" | "width" | "selectable" | "disabled" | "id"> {
    /** What `Gallery` needs: its `pictures`. */
    pictures?: PictureOptions | PictureOptions[]
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
    /** One more picture, after the others. */
    picture?: PictureOptions
    /** One more picture with its key, after the others. */
    item?: [number, PictureOptions]
    /** The most pictures that stand in a row: 4 unless told. A room too narrow for that many pictures of `min_picture_width` has fewer in a row, down to one. */
    columns?: number
    /** The least width of a picture: where the room cannot give every column that much, a row has fewer pictures. 92 unless told, the board's thumbnail; 0 keeps `columns` in a row in any room. */
    minPictureWidth?: number
    /** The room between pictures, across and down: 8 unless told. */
    gap?: number
    /** The width of a picture's room to its height: 92 to 68 unless told. */
    aspectRatio?: number
    /** The form of its pictures (`PictureSize`): the small one unless told. */
    size?: string
    /** How wide the gallery is: all the room there is unless told. */
    width?: Length
    /** The most pictures it shows. With more than that, the last one shown lies under a veil that says how many more there are, itself among them. */
    maxShown?: number
    /** What the veil says, from how many more pictures there are: "+5" unless told. */
    moreText?: (value0: number) => any
    /** Whether its pictures can be chosen: a press chooses one, and takes it out again. */
    selectable?: boolean
    /** The keys of the pictures that are chosen, to read and to set. Without it the gallery keeps them. */
    selected?: (number | number[]) | Signal<number | number[]>
    /** The keys of the pictures that are chosen, as the app says them each time: the gallery asks for another list with `on_change` and shows what it is told. */
    selectedControlled?: [number | number[], (value0: number | number[]) => any]
    /** Called when a picture is chosen or taken out, with the keys of all that are chosen now. */
    onSelectionChange?: (value0: number | number[]) => any
    /** Whether a picture opens in a lightbox that holds them all: it does unless told. */
    lightbox?: boolean
    /** Which picture is open in the lightbox, counted from 0, and `None` while it is closed: to read and to set. Without it the gallery keeps it. */
    open?: (number | null) | Signal<number | null>
    /** Called when a picture is opened, another is turned to, or the lightbox is closed. */
    onOpenChange?: (value0: number | null) => any
    /** Called on a press of a picture, with its place, in a gallery that neither chooses nor opens. */
    onSelect?: (value0: number) => any
    /** What it is called to tooling that reads the tree. */
    label?: string
    /** Half the opacity on its pictures; it takes nothing. */
    disabled?: boolean
    /** Turns a state a recipe's rules name on or off. */
    state?: [string, boolean]
    /** The style of one part, over the theme's. */
    style?: [string, PartStyleOptions]
    /** Its `id`. */
    id?: string
  }
  export const Gallery: (props: GalleryProps) => LurqElement

  /** lurq::ui's GalleryKeyed, built from its own setters. */
  export interface GalleryKeyedProps extends Omit<Modifiers, "aspectRatio" | "size" | "width" | "selectable" | "disabled" | "id"> {
    /** What `GalleryKeyed` needs: its `items`. */
    items?: ([string | number | boolean | null, PictureOptions]) | ([string | number | boolean | null, PictureOptions])[]
    /** One more picture with its key, after the others. */
    item?: [string | number | boolean | null, PictureOptions]
    /** The most pictures that stand in a row: 4 unless told. A room too narrow for that many pictures of `min_picture_width` has fewer in a row, down to one. */
    columns?: number
    /** The least width of a picture: where the room cannot give every column that much, a row has fewer pictures. 92 unless told, the board's thumbnail; 0 keeps `columns` in a row in any room. */
    minPictureWidth?: number
    /** The room between pictures, across and down: 8 unless told. */
    gap?: number
    /** The width of a picture's room to its height: 92 to 68 unless told. */
    aspectRatio?: number
    /** The form of its pictures (`PictureSize`): the small one unless told. */
    size?: string
    /** How wide the gallery is: all the room there is unless told. */
    width?: Length
    /** The most pictures it shows. With more than that, the last one shown lies under a veil that says how many more there are, itself among them. */
    maxShown?: number
    /** What the veil says, from how many more pictures there are: "+5" unless told. */
    moreText?: (value0: number) => any
    /** Whether its pictures can be chosen: a press chooses one, and takes it out again. */
    selectable?: boolean
    /** The keys of the pictures that are chosen, to read and to set. Without it the gallery keeps them. */
    selected?: ((string | number | boolean | null) | (string | number | boolean | null)[]) | Signal<(string | number | boolean | null) | (string | number | boolean | null)[]>
    /** The keys of the pictures that are chosen, as the app says them each time: the gallery asks for another list with `on_change` and shows what it is told. */
    selectedControlled?: [(string | number | boolean | null) | (string | number | boolean | null)[], (value0: (string | number | boolean | null) | (string | number | boolean | null)[]) => any]
    /** Called when a picture is chosen or taken out, with the keys of all that are chosen now. */
    onSelectionChange?: (value0: (string | number | boolean | null) | (string | number | boolean | null)[]) => any
    /** Whether a picture opens in a lightbox that holds them all: it does unless told. */
    lightbox?: boolean
    /** Which picture is open in the lightbox, counted from 0, and `None` while it is closed: to read and to set. Without it the gallery keeps it. */
    open?: (number | null) | Signal<number | null>
    /** Called when a picture is opened, another is turned to, or the lightbox is closed. */
    onOpenChange?: (value0: number | null) => any
    /** Called on a press of a picture, with its place, in a gallery that neither chooses nor opens. */
    onSelect?: (value0: number) => any
    /** What it is called to tooling that reads the tree. */
    label?: string
    /** Half the opacity on its pictures; it takes nothing. */
    disabled?: boolean
    /** Turns a state a recipe's rules name on or off. */
    state?: [string, boolean]
    /** The style of one part, over the theme's. */
    style?: [string, PartStyleOptions]
    /** Its `id`. */
    id?: string
  }
  export const GalleryKeyed: (props: GalleryKeyedProps) => LurqElement

  /** lurq::ui's Accordion, built from its own setters. */
  export interface AccordionProps extends Omit<Modifiers, "disabled" | "id" | "focusable"> {
    /** What `Accordion` needs: its `open`. */
    open?: (string | number | boolean | null) | Signal<string | number | boolean | null>
    /** What `Accordion` needs: its `items`. */
    items?: AccordionItemOptions | AccordionItemOptions[]
    /** Called on a press of a header, after the signal is set where the accordion is bound, with the accordion's value now: the item open or none (`&Option<T>`), or every item open (`&T`). A value the app sets is told to none of them. A second handler is called after the first. */
    onChange?: (value0: string | number | boolean | null) => any
    /** Whether no header of the accordion takes input. */
    disabled?: boolean
    /** What the accordion is called, to what reads the tree: "Questions". It is a group of that name. */
    label?: string
    /** Puts the accordion and each of its items in a state the theme's recipe names, or takes them out. */
    state?: [string, boolean]
    /** Styles one part of this accordion over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the root: the items. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const Accordion: (props: AccordionProps) => LurqElement

  /** lurq::ui's AccordionMultiple, built from its own setters. */
  export interface AccordionMultipleProps extends Omit<Modifiers, "disabled" | "id" | "focusable"> {
    /** What `AccordionMultiple` needs: its `open`. */
    open?: ((string | number | boolean | null) | (string | number | boolean | null)[]) | Signal<(string | number | boolean | null) | (string | number | boolean | null)[]>
    /** What `AccordionMultiple` needs: its `items`. */
    items?: AccordionItemOptions | AccordionItemOptions[]
    /** Called on a press of a header, after the signal is set where the accordion is bound, with the accordion's value now: the item open or none (`&Option<T>`), or every item open (`&T`). A value the app sets is told to none of them. A second handler is called after the first. */
    onChange?: (value0: (string | number | boolean | null) | (string | number | boolean | null)[]) => any
    /** Whether no header of the accordion takes input. */
    disabled?: boolean
    /** What the accordion is called, to what reads the tree: "Questions". It is a group of that name. */
    label?: string
    /** Puts the accordion and each of its items in a state the theme's recipe names, or takes them out. */
    state?: [string, boolean]
    /** Styles one part of this accordion over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the root: the items. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const AccordionMultiple: (props: AccordionMultipleProps) => LurqElement

  /** lurq::ui's ChipGroup, built from its own setters. */
  export interface ChipGroupProps extends Omit<Modifiers, "disabled" | "id" | "focusable"> {
    /** What `ChipGroup` needs: its `value`. */
    value?: (string | number | boolean | null) | Signal<string | number | boolean | null>
    /** What `ChipGroup` needs: its `choices`. */
    choices?: ChoiceOptions | ChoiceOptions[]
    /** Called as a person changes what is chosen, after the handlers there are, with the new value: `&T` for a group of one, the whole new set `&T` for a group of any number. Not called where the app sets the signal, nor for a press of what is already so. */
    onChange?: (value0: string | number | boolean | null) => any
    /** What the group is called to what reads the tree: what the chips are a choice of. */
    label?: string
    /** Whether the whole group takes no input. */
    disabled?: boolean
    /** Whether what is chosen is wrong: each chip has a line in the destructive color. */
    invalid?: boolean
    /** Puts the group in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this group over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** Its `id`. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const ChipGroup: (props: ChipGroupProps) => LurqElement

  /** lurq::ui's ChipGroupMultiple, built from its own setters. */
  export interface ChipGroupMultipleProps extends Omit<Modifiers, "disabled" | "id" | "focusable"> {
    /** What `ChipGroupMultiple` needs: its `values`. */
    values?: ((string | number | boolean | null) | (string | number | boolean | null)[]) | Signal<(string | number | boolean | null) | (string | number | boolean | null)[]>
    /** What `ChipGroupMultiple` needs: its `choices`. */
    choices?: ChoiceOptions | ChoiceOptions[]
    /** Called as a person changes what is chosen, after the handlers there are, with the new value: `&T` for a group of one, the whole new set `&T` for a group of any number. Not called where the app sets the signal, nor for a press of what is already so. */
    onChange?: (value0: (string | number | boolean | null) | (string | number | boolean | null)[]) => any
    /** What the group is called to what reads the tree: what the chips are a choice of. */
    label?: string
    /** Whether the whole group takes no input. */
    disabled?: boolean
    /** Whether what is chosen is wrong: each chip has a line in the destructive color. */
    invalid?: boolean
    /** Puts the group in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this group over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** Its `id`. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const ChipGroupMultiple: (props: ChipGroupMultipleProps) => LurqElement

  /** lurq::ui's CheckboxGroup, built from its own setters. */
  export interface CheckboxGroupProps extends Omit<Modifiers, "disabled" | "id" | "focusable"> {
    /** What `CheckboxGroup` needs: its `checked`. */
    checked?: ((string | number | boolean | null) | (string | number | boolean | null)[]) | Signal<(string | number | boolean | null) | (string | number | boolean | null)[]>
    /** What `CheckboxGroup` needs: its `choices`. */
    choices?: ChoiceOptions | ChoiceOptions[]
    /** Called on a press, with the whole new set of values checked, after the signal the group is bound to is set. That the app sets the signal calls nothing. A second handler is called after the first. */
    onChange?: (value0: (string | number | boolean | null) | (string | number | boolean | null)[]) => any
    /** Which way the checkboxes stand: one under the other, unless told. Side by side they go on to the next line where there is no room. */
    orientation?: "horizontal" | "vertical"
    /** What the group is called, to what reads the tree. It draws nothing: a field gives it its own label. */
    label?: string
    /** Whether what is checked is not accepted: every box's edge says so. */
    invalid?: boolean
    /** Whether the whole group takes no input. */
    disabled?: boolean
    /** Puts the group in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this group over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the group. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const CheckboxGroup: (props: CheckboxGroupProps) => LurqElement

  /** lurq::ui's RadioGroup, built from its own setters. */
  export interface RadioGroupProps extends Omit<Modifiers, "disabled" | "id" | "focusable"> {
    /** What `RadioGroup` needs: its `selected`. */
    selected?: (string | number | boolean | null) | Signal<string | number | boolean | null>
    /** What `RadioGroup` needs: its `choices`. */
    choices?: ChoiceOptions | ChoiceOptions[]
    /** Called on a press of a radio that is not the one selected, with its value, after the signal the group is bound to is set. A press of the one selected calls nothing; that the app sets the signal calls nothing. A second handler is called after the first. */
    onChange?: (value0: string | number | boolean | null) => any
    /** Which way the radios stand: one under the other, unless told. Side by side they go on to the next line where there is no room. */
    orientation?: "horizontal" | "vertical"
    /** What the group is called, to what reads the tree. It draws nothing: a field gives it its own label. */
    label?: string
    /** Whether the choice was made wrongly, or not at all: every radio's edge says so. */
    invalid?: boolean
    /** Whether the whole group takes no input. */
    disabled?: boolean
    /** Whether each radio is pressed as a whole, its mark and its label one control with a choice's id on it (`Radio::whole`). The group is one stop of Tab still, and the arrow keys move between the wholes. */
    whole?: boolean
    /** Puts the group in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this group over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the group. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const RadioGroup: (props: RadioGroupProps) => LurqElement

  /** lurq::ui's SegmentedControl, built from its own setters. */
  export interface SegmentedControlProps extends Omit<Modifiers, "size" | "disabled" | "id" | "focusable"> {
    /** What `SegmentedControl` needs: its `value`. */
    value?: (string | number | boolean | null) | Signal<string | number | boolean | null>
    /** What `SegmentedControl` needs: its `choices`. */
    choices?: ChoiceOptions | ChoiceOptions[]
    /** Called as a person chooses another segment, after the handlers there are, with its value (`|period: &Period| ..`). Not called where the app sets the signal, nor for a press of the chosen one. */
    onChange?: (value0: string | number | boolean | null) => any
    /** What the control is called to what reads the tree: what its segments are a choice of. */
    label?: string
    /** Whether what is chosen is wrong: the track has a line in the destructive color. */
    invalid?: boolean
    /** Puts the control in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** A `SegmentedControlSize`, or a size the theme's recipe names. */
    size?: string
    /** Whether the control takes no input. */
    disabled?: boolean
    /** Whether the control is as wide as what it is in, with its segments sharing the width. */
    fullWidth?: boolean
    /** Whether Tab stops in the control; it does, once, unless told otherwise. `false` is a control the pointer and the app's own shortcuts reach: Tab passes its segments by, and a press of one chooses it and leaves the focus where it was. A segment the app focuses is pressed by Enter and Space and its arrow keys move along the segments as before, and they are the same to what reads the tree. */
    tabStop?: boolean
    /** Styles one part of this control over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** Its `id`. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const SegmentedControl: (props: SegmentedControlProps) => LurqElement

  /** lurq::ui's ToggleGroup, built from its own setters. */
  export interface ToggleGroupProps extends Omit<Modifiers, "size" | "disabled" | "id" | "focusable"> {
    /** What `ToggleGroup` needs: its `value`. */
    value?: (string | number | boolean | null) | Signal<string | number | boolean | null>
    /** What `ToggleGroup` needs: its `choices`. */
    choices?: ChoiceOptions | ChoiceOptions[]
    /** Called as a person changes what is on, after the handlers there are, with the new value: `&T` for a group of one, the whole new set `&T` for a group of any number. Not called where the app sets the signal, nor for a press of what is already so. */
    onChange?: (value0: string | number | boolean | null) => any
    /** What the group is called to what reads the tree: what the toggles are a choice of. */
    label?: string
    /** The size of every toggle in the group: a `ToggleGroupSize`. */
    size?: string
    /** Which way the toggles run: along a row (the default), or down a column. */
    orientation?: "horizontal" | "vertical"
    /** Whether the whole group takes no input. */
    disabled?: boolean
    /** Whether what is chosen is wrong: the group's line is in the destructive color. */
    invalid?: boolean
    /** Puts the group in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this group over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** Its `id`. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const ToggleGroup: (props: ToggleGroupProps) => LurqElement

  /** lurq::ui's ToggleGroupMultiple, built from its own setters. */
  export interface ToggleGroupMultipleProps extends Omit<Modifiers, "size" | "disabled" | "id" | "focusable"> {
    /** What `ToggleGroupMultiple` needs: its `values`. */
    values?: ((string | number | boolean | null) | (string | number | boolean | null)[]) | Signal<(string | number | boolean | null) | (string | number | boolean | null)[]>
    /** What `ToggleGroupMultiple` needs: its `choices`. */
    choices?: ChoiceOptions | ChoiceOptions[]
    /** Called as a person changes what is on, after the handlers there are, with the new value: `&T` for a group of one, the whole new set `&T` for a group of any number. Not called where the app sets the signal, nor for a press of what is already so. */
    onChange?: (value0: (string | number | boolean | null) | (string | number | boolean | null)[]) => any
    /** What the group is called to what reads the tree: what the toggles are a choice of. */
    label?: string
    /** The size of every toggle in the group: a `ToggleGroupSize`. */
    size?: string
    /** Which way the toggles run: along a row (the default), or down a column. */
    orientation?: "horizontal" | "vertical"
    /** Whether the whole group takes no input. */
    disabled?: boolean
    /** Whether what is chosen is wrong: the group's line is in the destructive color. */
    invalid?: boolean
    /** Puts the group in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this group over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** Its `id`. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const ToggleGroupMultiple: (props: ToggleGroupMultipleProps) => LurqElement

  /** lurq::ui's Combobox, built from its own setters. */
  export interface ComboboxProps extends Omit<Modifiers, "placeholder" | "size" | "disabled" | "name" | "id" | "focusable"> {
    /** What `Combobox` needs: its `value`. */
    value?: (string | number | boolean | null) | Signal<string | number | boolean | null>
    /** What `Combobox` needs: its `options`. */
    options?: SelectOptionOptions | SelectOptionOptions[]
    /** Called with the new value when a person chooses an option, or keeps a value of its own (`Combobox::allow_custom`), or clears it: not when the app sets the signal, and not for what is chosen already. The handler takes the type of the value: `on_change(|framework: &&str| ..)` of a combobox of `&str`, `&Option<T>` of an `optional` one; a handler of another type does not compile. */
    onChange?: (value0: string | number | boolean | null) => any
    /** What the box says while nothing is typed. */
    placeholder?: string
    /** What the combobox is called, to what reads the tree. The field it is in shows its label. */
    label?: string
    /** A `ComboboxSize`, or a size the theme's recipe names. */
    size?: string
    /** Whether what is chosen is wrong, or nothing is and something has to be. Of invalid, warning and valid, the first that is set is the one shown. */
    invalid?: boolean
    /** Whether what is chosen is allowed with a caveat. */
    warning?: boolean
    /** Whether what is chosen was checked and is right. */
    valid?: boolean
    /** Whether what is chosen can be read and not changed: the list does not open, what is typed is not taken, and there is no clear control. It keeps the focus and is read by what reads the tree. */
    readOnly?: boolean
    /** Whether the combobox takes no input. */
    disabled?: boolean
    /** Whether the combobox is as wide as what holds it, in place of the design's 260. */
    fullWidth?: boolean
    /** Which options are shown while something is typed: `filter(label, typed)`. By default those whose label contains what was typed, without regard to case. */
    filter?: (value0: string, value1: string) => any
    /** Called with what the box will hold at each edit: for an app that fetches its options as a person types. Its options then are what it fetched, which it may show all of with a `filter` that keeps every one. */
    onQuery?: (value0: string) => any
    /** Called on Enter with what the box holds, where Enter chooses nothing: the list is closed, or nothing in it is highlighted. Enter on a highlighted option chooses it and submits nothing. */
    onSubmit?: (value0: string) => any
    /** Whether more options are loading: the list ends in a row with a spinner that says so. */
    loading?: boolean
    /** What the list says while what is typed leaves no option: "No results" unless it is told otherwise. */
    emptyText?: string
    /** What the row of `Combobox::loading` says: "Loading results…" unless it is told otherwise. */
    loadingText?: string
    /** Whether what is typed may be no option's label. Typing then highlights nothing, and Enter, or the focus leaving, keeps what was typed: an option whose label it is, without regard to case, is chosen, and anything else becomes the value of a combobox of `String`. The app hears it as it is typed (`Combobox::on_query`). */
    allowCustom?: boolean
    /** A cross at the end of the box, while something is chosen, that takes the value and what is typed away: the value is `None` of an `optional` combobox and the empty text of a combobox of `String`. A combobox of a value that cannot be none has no cross. */
    clearable?: boolean
    /** What the clear control is called to what reads the tree: "Clear" unless it is told otherwise. */
    clearLabel?: string
    /** The signal of what is typed, where the app keeps it: to read it, or to set it. Without one the combobox keeps it itself while it is in the tree, one for each signal of a value. */
    query?: string | Signal<string>
    /** Puts the combobox in a state the theme's recipe names, or takes it out. `state(ComboboxState::Open, true)` draws the box as it is while the list is open, with the list closed: for a gallery or a test. */
    state?: [string, boolean]
    /** The name the combobox's value has in the form it is in: the label of the chosen option. */
    name?: string
    /** Styles one part of this combobox over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the combobox's node: the box the list opens under. Its input has the id with `-input` after it. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const Combobox: (props: ComboboxProps) => LurqElement

  /** lurq::ui's ComboboxOptional, built from its own setters. */
  export interface ComboboxOptionalProps extends Omit<Modifiers, "placeholder" | "size" | "disabled" | "name" | "id" | "focusable"> {
    /** What `ComboboxOptional` needs: its `value`. */
    value?: (string | number | boolean | null) | Signal<string | number | boolean | null>
    /** What `ComboboxOptional` needs: its `options`. */
    options?: SelectOptionOptions | SelectOptionOptions[]
    /** Called with the new value when a person chooses an option, or keeps a value of its own (`Combobox::allow_custom`), or clears it: not when the app sets the signal, and not for what is chosen already. The handler takes the type of the value: `on_change(|framework: &&str| ..)` of a combobox of `&str`, `&Option<T>` of an `optional` one; a handler of another type does not compile. */
    onChange?: (value0: string | number | boolean | null) => any
    /** What the box says while nothing is typed. */
    placeholder?: string
    /** What the combobox is called, to what reads the tree. The field it is in shows its label. */
    label?: string
    /** A `ComboboxSize`, or a size the theme's recipe names. */
    size?: string
    /** Whether what is chosen is wrong, or nothing is and something has to be. Of invalid, warning and valid, the first that is set is the one shown. */
    invalid?: boolean
    /** Whether what is chosen is allowed with a caveat. */
    warning?: boolean
    /** Whether what is chosen was checked and is right. */
    valid?: boolean
    /** Whether what is chosen can be read and not changed: the list does not open, what is typed is not taken, and there is no clear control. It keeps the focus and is read by what reads the tree. */
    readOnly?: boolean
    /** Whether the combobox takes no input. */
    disabled?: boolean
    /** Whether the combobox is as wide as what holds it, in place of the design's 260. */
    fullWidth?: boolean
    /** Which options are shown while something is typed: `filter(label, typed)`. By default those whose label contains what was typed, without regard to case. */
    filter?: (value0: string, value1: string) => any
    /** Called with what the box will hold at each edit: for an app that fetches its options as a person types. Its options then are what it fetched, which it may show all of with a `filter` that keeps every one. */
    onQuery?: (value0: string) => any
    /** Called on Enter with what the box holds, where Enter chooses nothing: the list is closed, or nothing in it is highlighted. Enter on a highlighted option chooses it and submits nothing. */
    onSubmit?: (value0: string) => any
    /** Whether more options are loading: the list ends in a row with a spinner that says so. */
    loading?: boolean
    /** What the list says while what is typed leaves no option: "No results" unless it is told otherwise. */
    emptyText?: string
    /** What the row of `Combobox::loading` says: "Loading results…" unless it is told otherwise. */
    loadingText?: string
    /** Whether what is typed may be no option's label. Typing then highlights nothing, and Enter, or the focus leaving, keeps what was typed: an option whose label it is, without regard to case, is chosen, and anything else becomes the value of a combobox of `String`. The app hears it as it is typed (`Combobox::on_query`). */
    allowCustom?: boolean
    /** A cross at the end of the box, while something is chosen, that takes the value and what is typed away: the value is `None` of an `optional` combobox and the empty text of a combobox of `String`. A combobox of a value that cannot be none has no cross. */
    clearable?: boolean
    /** What the clear control is called to what reads the tree: "Clear" unless it is told otherwise. */
    clearLabel?: string
    /** The signal of what is typed, where the app keeps it: to read it, or to set it. Without one the combobox keeps it itself while it is in the tree, one for each signal of a value. */
    query?: string | Signal<string>
    /** Puts the combobox in a state the theme's recipe names, or takes it out. `state(ComboboxState::Open, true)` draws the box as it is while the list is open, with the list closed: for a gallery or a test. */
    state?: [string, boolean]
    /** The name the combobox's value has in the form it is in: the label of the chosen option. */
    name?: string
    /** Styles one part of this combobox over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the combobox's node: the box the list opens under. Its input has the id with `-input` after it. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const ComboboxOptional: (props: ComboboxOptionalProps) => LurqElement

  /** lurq::ui's MultiSelect, built from its own setters. */
  export interface MultiSelectProps extends Omit<Modifiers, "placeholder" | "size" | "disabled" | "name" | "id" | "focusable"> {
    /** What `MultiSelect` needs: its `value`. */
    value?: ((string | number | boolean | null) | (string | number | boolean | null)[]) | Signal<(string | number | boolean | null) | (string | number | boolean | null)[]>
    /** What `MultiSelect` needs: its `options`. */
    options?: SelectOptionOptions | SelectOptionOptions[]
    /** Called with the whole new set when a person chooses an option, takes one back or away, or clears them: not when the app sets the signal. The handler takes the type of the values: `on_change(|languages: &&str| ..)` of a multi select of `&str`; a handler of another type does not compile. */
    onChange?: (value0: (string | number | boolean | null) | (string | number | boolean | null)[]) => any
    /** What the box says while nothing is chosen and nothing is typed. */
    placeholder?: string
    /** What the multi select is called, to what reads the tree. The field it is in shows its label. */
    label?: string
    /** A `MultiSelectSize`, or a size the theme's recipe names: the least height of the box, and the size of its tags. */
    size?: string
    /** Whether what is chosen is wrong. Of invalid, warning and valid, the first that is set is the one shown. */
    invalid?: boolean
    /** Whether what is chosen is allowed with a caveat. */
    warning?: boolean
    /** Whether what is chosen was checked and is right. */
    valid?: boolean
    /** Whether what is chosen can be read and not changed: the list does not open, what is typed is not taken, the tags have no cross, and there is no clear control. It keeps the focus and is read by what reads the tree. */
    readOnly?: boolean
    /** Whether the multi select takes no input: its tags cannot be taken away either. */
    disabled?: boolean
    /** Whether the multi select is as wide as what holds it, in place of the design's 280. */
    fullWidth?: boolean
    /** Which options are shown while something is typed: `filter(label, typed)`. By default those whose label contains what was typed, without regard to case. */
    filter?: (value0: string, value1: string) => any
    /** Called with what the box will hold at each edit: for an app that fetches its options as a person types. */
    onQuery?: (value0: string) => any
    /** Whether more options are loading: the list ends in a row with a spinner that says so. */
    loading?: boolean
    /** What the list says while what is typed leaves no option: "No results" unless it is told otherwise. */
    emptyText?: string
    /** What the row of `MultiSelect::loading` says: "Loading results…" unless it is told otherwise. */
    loadingText?: string
    /** How many tags the box shows at most: the rest are one tag that counts them, "+3". */
    maxShown?: number
    /** Whether the box has a cross at its end, while something is chosen, that takes every chosen value away. */
    clearable?: boolean
    /** What the clear control is called to what reads the tree: "Clear" unless it is told otherwise. */
    clearLabel?: string
    /** The signal of what is typed, where the app keeps it. Without one the multi select keeps it itself while it is in the tree. */
    query?: string | Signal<string>
    /** Puts the multi select in a state the theme's recipe names (`MultiSelectState`), or takes it out. */
    state?: [string, boolean]
    /** The name the multi select's value has in the form it is in. */
    name?: string
    /** Styles one part of this multi select over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the multi select's node: the box the list opens under. Its input has the id with `-input` after it. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const MultiSelect: (props: MultiSelectProps) => LurqElement

  /** lurq::ui's Listbox, built from its own setters. */
  export interface ListboxProps extends Omit<Modifiers, "disabled" | "scrollbar" | "id" | "focusable"> {
    /** What `Listbox` needs: its `value`. */
    value?: (string | number | boolean | null) | Signal<string | number | boolean | null>
    /** What `Listbox` needs: its `options`. */
    options?: SelectOptionOptions | SelectOptionOptions[]
    /** Of a listbox of one, whether the choice follows the focus: the arrows choose as they move, as in a radio group. It does unless told otherwise; without it the arrows move the focus alone, and Space, Enter or a press choose. */
    followFocus?: boolean
    /** Of a listbox of any number, whether each option has a checkbox before its label, ticked while it is chosen, in place of the check at its end and the highlight: a list of things to check, as a transfer's lists are. A press of an option then checks it or unchecks it and leaves the rest as they are, and a press with Shift, or Shift with the keys, checks the range from where the checking started and keeps what else is checked. */
    checkboxes?: boolean
    /** Called with what is chosen after each press or key that changes it, after the signal is set: the value of a listbox of one, `&Option<T>` of an `optional` one, and the whole new set of one of any number. It is not called for what is already so (a press of the chosen option), nor when the app sets the signal. A second handler is called after the first. A handler of another type does not compile: */
    onChange?: (value0: string | number | boolean | null) => any
    /** What the listbox is called, to what reads the tree. The field it is in shows its label. */
    label?: string
    /** Whether what is chosen is wrong, or nothing is and something has to be: its edge is in the destructive color. */
    invalid?: boolean
    /** Whether no option can be chosen. */
    disabled?: boolean
    /** Whether the listbox is as wide as what holds it, in place of the board's 220. */
    fullWidth?: boolean
    /** The density its options are at, whatever the theme is at: how high each is. */
    density?: "compact" | "default" | "comfortable" | "touch"
    /** Puts the listbox in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this listbox over what the theme gives it: `style(ListboxPart::Root, |s| s.max_height(240.0))` for one whose options scroll. */
    style?: [string, PartStyleOptions]
    /** The bar of the options that scroll, in place of the theme's (`Theme::scrollbar`): the scrollbar of the `Content` part, which is what scrolls. With `ScrollBarPlacement::Reserved` the bar has a lane of its own at the end of what scrolls, and the options end before it: a count or a mark at an option's end is never under its thumb (issue #376). A theme's recipe says it the same way, on `Content`. */
    scrollbar?: { width?: number; minThumbLength?: number; trackColor?: string; thumbColor?: string; thumbHoveredColor?: string; thumbPressedColor?: string; thumbInset?: number; thumbRadius?: number; trackRadius?: number; padding?: number; visible?: "auto" | "always" | "never" | "onHover" | "whileScrolling"; fadeDelay?: number; fadeDuration?: number }
    /** The id of the root. Each option's element has the id of the root followed by `-` and its place, from 0. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const Listbox: (props: ListboxProps) => LurqElement

  /** lurq::ui's ListboxOptional, built from its own setters. */
  export interface ListboxOptionalProps extends Omit<Modifiers, "disabled" | "scrollbar" | "id" | "focusable"> {
    /** What `ListboxOptional` needs: its `value`. */
    value?: (string | number | boolean | null) | Signal<string | number | boolean | null>
    /** What `ListboxOptional` needs: its `options`. */
    options?: SelectOptionOptions | SelectOptionOptions[]
    /** Of a listbox of one, whether the choice follows the focus: the arrows choose as they move, as in a radio group. It does unless told otherwise; without it the arrows move the focus alone, and Space, Enter or a press choose. */
    followFocus?: boolean
    /** Of a listbox of any number, whether each option has a checkbox before its label, ticked while it is chosen, in place of the check at its end and the highlight: a list of things to check, as a transfer's lists are. A press of an option then checks it or unchecks it and leaves the rest as they are, and a press with Shift, or Shift with the keys, checks the range from where the checking started and keeps what else is checked. */
    checkboxes?: boolean
    /** Called with what is chosen after each press or key that changes it, after the signal is set: the value of a listbox of one, `&Option<T>` of an `optional` one, and the whole new set of one of any number. It is not called for what is already so (a press of the chosen option), nor when the app sets the signal. A second handler is called after the first. A handler of another type does not compile: */
    onChange?: (value0: string | number | boolean | null) => any
    /** What the listbox is called, to what reads the tree. The field it is in shows its label. */
    label?: string
    /** Whether what is chosen is wrong, or nothing is and something has to be: its edge is in the destructive color. */
    invalid?: boolean
    /** Whether no option can be chosen. */
    disabled?: boolean
    /** Whether the listbox is as wide as what holds it, in place of the board's 220. */
    fullWidth?: boolean
    /** The density its options are at, whatever the theme is at: how high each is. */
    density?: "compact" | "default" | "comfortable" | "touch"
    /** Puts the listbox in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this listbox over what the theme gives it: `style(ListboxPart::Root, |s| s.max_height(240.0))` for one whose options scroll. */
    style?: [string, PartStyleOptions]
    /** The bar of the options that scroll, in place of the theme's (`Theme::scrollbar`): the scrollbar of the `Content` part, which is what scrolls. With `ScrollBarPlacement::Reserved` the bar has a lane of its own at the end of what scrolls, and the options end before it: a count or a mark at an option's end is never under its thumb (issue #376). A theme's recipe says it the same way, on `Content`. */
    scrollbar?: { width?: number; minThumbLength?: number; trackColor?: string; thumbColor?: string; thumbHoveredColor?: string; thumbPressedColor?: string; thumbInset?: number; thumbRadius?: number; trackRadius?: number; padding?: number; visible?: "auto" | "always" | "never" | "onHover" | "whileScrolling"; fadeDelay?: number; fadeDuration?: number }
    /** The id of the root. Each option's element has the id of the root followed by `-` and its place, from 0. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const ListboxOptional: (props: ListboxOptionalProps) => LurqElement

  /** lurq::ui's ListboxMultiple, built from its own setters. */
  export interface ListboxMultipleProps extends Omit<Modifiers, "disabled" | "scrollbar" | "id" | "focusable"> {
    /** What `ListboxMultiple` needs: its `values`. */
    values?: ((string | number | boolean | null) | (string | number | boolean | null)[]) | Signal<(string | number | boolean | null) | (string | number | boolean | null)[]>
    /** What `ListboxMultiple` needs: its `options`. */
    options?: SelectOptionOptions | SelectOptionOptions[]
    /** Of a listbox of one, whether the choice follows the focus: the arrows choose as they move, as in a radio group. It does unless told otherwise; without it the arrows move the focus alone, and Space, Enter or a press choose. */
    followFocus?: boolean
    /** Of a listbox of any number, whether each option has a checkbox before its label, ticked while it is chosen, in place of the check at its end and the highlight: a list of things to check, as a transfer's lists are. A press of an option then checks it or unchecks it and leaves the rest as they are, and a press with Shift, or Shift with the keys, checks the range from where the checking started and keeps what else is checked. */
    checkboxes?: boolean
    /** Called with what is chosen after each press or key that changes it, after the signal is set: the value of a listbox of one, `&Option<T>` of an `optional` one, and the whole new set of one of any number. It is not called for what is already so (a press of the chosen option), nor when the app sets the signal. A second handler is called after the first. A handler of another type does not compile: */
    onChange?: (value0: (string | number | boolean | null) | (string | number | boolean | null)[]) => any
    /** What the listbox is called, to what reads the tree. The field it is in shows its label. */
    label?: string
    /** Whether what is chosen is wrong, or nothing is and something has to be: its edge is in the destructive color. */
    invalid?: boolean
    /** Whether no option can be chosen. */
    disabled?: boolean
    /** Whether the listbox is as wide as what holds it, in place of the board's 220. */
    fullWidth?: boolean
    /** The density its options are at, whatever the theme is at: how high each is. */
    density?: "compact" | "default" | "comfortable" | "touch"
    /** Puts the listbox in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this listbox over what the theme gives it: `style(ListboxPart::Root, |s| s.max_height(240.0))` for one whose options scroll. */
    style?: [string, PartStyleOptions]
    /** The bar of the options that scroll, in place of the theme's (`Theme::scrollbar`): the scrollbar of the `Content` part, which is what scrolls. With `ScrollBarPlacement::Reserved` the bar has a lane of its own at the end of what scrolls, and the options end before it: a count or a mark at an option's end is never under its thumb (issue #376). A theme's recipe says it the same way, on `Content`. */
    scrollbar?: { width?: number; minThumbLength?: number; trackColor?: string; thumbColor?: string; thumbHoveredColor?: string; thumbPressedColor?: string; thumbInset?: number; thumbRadius?: number; trackRadius?: number; padding?: number; visible?: "auto" | "always" | "never" | "onHover" | "whileScrolling"; fadeDelay?: number; fadeDuration?: number }
    /** The id of the root. Each option's element has the id of the root followed by `-` and its place, from 0. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const ListboxMultiple: (props: ListboxMultipleProps) => LurqElement

  /** lurq::ui's DocumentTabs, built from its own setters. */
  export interface DocumentTabsProps extends Omit<Modifiers, "disabled" | "id" | "focusable"> {
    /** What `DocumentTabs` needs: its `value`. */
    value?: (string | number | boolean | null) | Signal<string | number | boolean | null>
    /** What `DocumentTabs` needs: its `tabs`. */
    tabs?: DocumentTabOptions | DocumentTabOptions[]
    /** A tab, after those it has. */
    tab?: DocumentTabOptions
    /** Called when a person shows another tab, after the signal is set where the tabs are bound, with the new value. Not when the app sets the signal, nor for a press of the tab shown. A second handler is called after the first. */
    onChange?: (value0: string | number | boolean | null) => any
    /** Called with the value of the tab a person closes, after its own handlers: by its close control, by a press of it with the middle button, by Ctrl+W while it is focused. The app takes it out of the tabs, and says which is shown where it was the one shown. A second handler is called after the first. */
    onClose?: (value0: string | number | boolean | null) => any
    /** Called with the value of a preview tab a person presses twice: the app keeps the document open, as a tab that is no preview. */
    onKeep?: (value0: string | number | boolean | null) => any
    /** Called when a person moves a tab: from where it is to where it is to be, both counted in the tabs as they are before and after the move (`tabs.insert(to, tabs.remove(from))`). By a drag along the bar, of mounted tabs, and by Ctrl+Shift+PageUp and PageDown on a focused tab. A pinned tab moves among the pinned ones, and another among the others. The bar moves nothing itself. */
    onReorder?: (value0: number, value1: number) => any
    /** Called while a person drags a tab away from the bar, of mounted tabs: with each move of the pointer while it is farther from the bar than the bar is high (or outside the window), and with the last event when the tab is let go there, whose `drop_result` is `Some`. While it is away the bar shows no place among the tabs and moves nothing when it is let go: where it goes is the app's (a dock layout docks it elsewhere). Back over the bar, it is a drag along the bar again. */
    onDragAway?: (value0: string | number | boolean | null, value1: { x?: number; y?: number; startX?: number; startY?: number; deltaX?: number; deltaY?: number; totalDeltaX?: number; totalDeltaY?: number; outsideWindow?: boolean }) => any
    /** Called on a press of the new tab button after the tabs, which is there once this is given. */
    onAdd?: () => any
    /** The commands of a tab's context menu, for its value, which a press of a tab with the secondary button, a long press, the Menu key and Shift+F10 open on mounted tabs: Close Others, Copy Path, Reveal. */
    contextMenu?: (value0: string | number | boolean | null) => any
    /** What the tabs are called to what reads the tree: "Open files". */
    label?: string
    /** What a tab's close control is called to what reads the tree, before the tab's name: "Close" unless told. */
    closeLabel?: string
    /** What the new tab button is called: "New tab" unless told. */
    addLabel?: string
    /** What the More button is called to what reads the tree: "Show the hidden tabs" unless told. It shows how many it holds. */
    moreLabel?: string
    /** Whether no tab takes input. */
    disabled?: boolean
    /** Whether the editor's keys work from anywhere in the window, the focus in the document or elsewhere: Ctrl+Tab and Ctrl+Shift+Tab (and on Windows and Linux Ctrl+PageDown and Ctrl+PageUp) show the next tab and the one before, round at the ends; Ctrl+W (Cmd+W on macOS) closes the tab shown, but a pinned one; Ctrl+Shift+PageDown and PageUp move it. On unless told otherwise. Where the window's title bar has `WindowTabs` with its keys on too, a press is the documents': the window's tabs pass by a key these took. An app that wants the window's to have them turns these off. */
    shortcuts?: boolean
    /** Puts the bar and each of its tabs in a state the theme's recipe names, or takes them out. */
    state?: [string, boolean]
    /** Styles one part of these tabs over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the bar. Its tabs have none unless given; its buttons have ids after it: `{id}-add`, `{id}-more`. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const DocumentTabs: (props: DocumentTabsProps) => LurqElement

  /** lurq::ui's DocumentTabsOptional, built from its own setters. */
  export interface DocumentTabsOptionalProps extends Omit<Modifiers, "disabled" | "id" | "focusable"> {
    /** What `DocumentTabsOptional` needs: its `value`. */
    value?: (string | number | boolean | null) | Signal<string | number | boolean | null>
    /** What `DocumentTabsOptional` needs: its `tabs`. */
    tabs?: DocumentTabOptions | DocumentTabOptions[]
    /** A tab, after those it has. */
    tab?: DocumentTabOptions
    /** Called when a person shows another tab, after the signal is set where the tabs are bound, with the new value. Not when the app sets the signal, nor for a press of the tab shown. A second handler is called after the first. */
    onChange?: (value0: string | number | boolean | null) => any
    /** Called with the value of the tab a person closes, after its own handlers: by its close control, by a press of it with the middle button, by Ctrl+W while it is focused. The app takes it out of the tabs, and says which is shown where it was the one shown. A second handler is called after the first. */
    onClose?: (value0: string | number | boolean | null) => any
    /** Called with the value of a preview tab a person presses twice: the app keeps the document open, as a tab that is no preview. */
    onKeep?: (value0: string | number | boolean | null) => any
    /** Called when a person moves a tab: from where it is to where it is to be, both counted in the tabs as they are before and after the move (`tabs.insert(to, tabs.remove(from))`). By a drag along the bar, of mounted tabs, and by Ctrl+Shift+PageUp and PageDown on a focused tab. A pinned tab moves among the pinned ones, and another among the others. The bar moves nothing itself. */
    onReorder?: (value0: number, value1: number) => any
    /** Called while a person drags a tab away from the bar, of mounted tabs: with each move of the pointer while it is farther from the bar than the bar is high (or outside the window), and with the last event when the tab is let go there, whose `drop_result` is `Some`. While it is away the bar shows no place among the tabs and moves nothing when it is let go: where it goes is the app's (a dock layout docks it elsewhere). Back over the bar, it is a drag along the bar again. */
    onDragAway?: (value0: string | number | boolean | null, value1: { x?: number; y?: number; startX?: number; startY?: number; deltaX?: number; deltaY?: number; totalDeltaX?: number; totalDeltaY?: number; outsideWindow?: boolean }) => any
    /** Called on a press of the new tab button after the tabs, which is there once this is given. */
    onAdd?: () => any
    /** The commands of a tab's context menu, for its value, which a press of a tab with the secondary button, a long press, the Menu key and Shift+F10 open on mounted tabs: Close Others, Copy Path, Reveal. */
    contextMenu?: (value0: string | number | boolean | null) => any
    /** What the tabs are called to what reads the tree: "Open files". */
    label?: string
    /** What a tab's close control is called to what reads the tree, before the tab's name: "Close" unless told. */
    closeLabel?: string
    /** What the new tab button is called: "New tab" unless told. */
    addLabel?: string
    /** What the More button is called to what reads the tree: "Show the hidden tabs" unless told. It shows how many it holds. */
    moreLabel?: string
    /** Whether no tab takes input. */
    disabled?: boolean
    /** Whether the editor's keys work from anywhere in the window, the focus in the document or elsewhere: Ctrl+Tab and Ctrl+Shift+Tab (and on Windows and Linux Ctrl+PageDown and Ctrl+PageUp) show the next tab and the one before, round at the ends; Ctrl+W (Cmd+W on macOS) closes the tab shown, but a pinned one; Ctrl+Shift+PageDown and PageUp move it. On unless told otherwise. Where the window's title bar has `WindowTabs` with its keys on too, a press is the documents': the window's tabs pass by a key these took. An app that wants the window's to have them turns these off. */
    shortcuts?: boolean
    /** Puts the bar and each of its tabs in a state the theme's recipe names, or takes them out. */
    state?: [string, boolean]
    /** Styles one part of these tabs over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the bar. Its tabs have none unless given; its buttons have ids after it: `{id}-add`, `{id}-more`. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const DocumentTabsOptional: (props: DocumentTabsOptionalProps) => LurqElement

  /** lurq::ui's WindowTabs, built from its own setters. */
  export interface WindowTabsProps extends Omit<Modifiers, "disabled" | "id" | "focusable"> {
    /** What `WindowTabs` needs: its `value`. */
    value?: (string | number | boolean | null) | Signal<string | number | boolean | null>
    /** What `WindowTabs` needs: its `tabs`. */
    tabs?: WindowTabOptions | WindowTabOptions[]
    /** A tab after the others. */
    tab?: WindowTabOptions
    /** Called when a person selects a tab other than the selected one, by a press, a drag, the arrow keys or the window's shortcuts, with its value: after the signal is set where the tabs are bound. A value the app sets is told to none of them, and so is a press of the selected tab. A second handler is called after the first. */
    onChange?: (value0: string | number | boolean | null) => any
    /** Called with the value of a tab a person closes: its close button pressed, a press of the middle button on it, Delete on it, or Ctrl+W (Cmd+W on macOS) while it is the selected one. After the tab's own `on_close`; the app removes the tab, and selects another where it was the selected one. A second handler is called after the first. */
    onClose?: (value0: string | number | boolean | null) => any
    /** Called when a person presses the add button, which is shown once this is given: the app adds a tab, and selects it where it should be. A second handler is called after the first. */
    onAdd?: () => any
    /** The add button cannot be pressed now, for `reason`: it is shown, with or without `on_add`, in the `Disabled` state of its part (faded), a press of it does nothing, and its tooltip says the reason, which tooling reads as what describes it. An empty reason makes it available again. */
    addUnavailable?: string
    /** Called when a person moves a tab: `from` its place, `to` the place it is to have once it is taken out of the list and put back (`tabs.insert(to, tabs.remove(from))`), by a drag along the strip or by Ctrl+Shift+PageDown and PageUp. A drag that Escape ends tells nothing. The app reorders its list. A second handler is called after the first. */
    onReorder?: (value0: number, value1: number) => any
    /** Called with the value of a tab a person dragged out of the strip and let go away from it: more than the strip's height above or below it, or past the window's top or start edge. The app takes the tab out of the list, to open what it holds in a window of its own. A second handler is called after the first. */
    onDetach?: (value0: string | number | boolean | null) => any
    /** Whether the window's shortcuts work, from anywhere in the window: Ctrl+Tab and Ctrl+Shift+Tab (and on Windows and Linux Ctrl+PageDown and Ctrl+PageUp) select the next tab and the one before, round at the ends; Ctrl+W (Cmd+W on macOS) closes the selected tab; Ctrl+Shift+PageDown and PageUp move it. On unless told otherwise. */
    shortcuts?: boolean
    /** Whether no tab can be selected, closed or dragged, and no new one asked for. */
    disabled?: boolean
    /** What the tabs do where the strip has less room than they need at their most: share it and then scroll (`WindowTabsOverflow::Scroll`, the default), keep their width and leave the strip into the menu of a button at its end (`WindowTabsOverflow::List`), or share it and then leave it (`WindowTabsOverflow::ShrinkThenList`). The list needs the tabs `mount`ed, which learns which left; converted into an element on their own they are cut at the strip's end. */
    overflow?: "scroll" | "list" | "shrinkThenList"
    /** What the More button of the list mode opens: a menu of the tabs that left the strip (`WindowTabsMenu::Hidden`, the default), or the list of every open tab (`WindowTabsMenu::All`), with a search field once it holds more than eight, a mark on the selected tab and on each tab not in the strip, and a close button on each row. Ctrl+W (Cmd+W on macOS) on a row of it closes that row's tab. */
    menu?: "hidden" | "all"
    /** Whether Ctrl+Shift+A (Cmd+Shift+A on macOS) opens and closes the More button's menu of the list mode, from anywhere in the window, apart from the window's other `shortcuts`: off unless told. The menu of the hidden tabs opens only while a tab is hidden; the list of every tab opens at any time, hanging from the tabs, its end at theirs, while none is hidden and the More button is not laid out. The More button's tooltip says the keys. */
    listShortcut?: boolean
    /** Whether the strip of the list modes (`WindowTabsOverflow::List` and `ShrinkThenList`) keeps its selected tab whole while what is beside it in its line can still give way. It gives way in two steps (`shrink_then`): first down to the room of its selected tab whole, with the More button and the add button, every other tab gone; and only once every other child of the line is at its floor, on down to that tab at its least width, its label cut, so the strip ends where its room ends. A neighbour in a later shrink order gives way before the selected tab's label is cut, where a strip that gives way down to nothing (the default) has it cut while a neighbour could still give way. */
    minSelectedWhole?: boolean
    /** Whether a tab whose title is cut says it whole in a tooltip, as `Tooltip::when_cut` says: it does unless told otherwise. The tooltip is shown under the tab after the theme's delay, only while the last layout cut the label with an ellipsis, and says the label, or the words the tab was given in its place (`WindowTab::tooltip`). A tab whose title is whole shows none. `false` and no tab shows one, its own words neither. */
    titleTooltipWhenCut?: boolean
    /** Whether the More button's menu of the list mode is open: the app's signal, in place of one the strip keeps. The strip sets it as the menu opens and closes, and the app may set it to open or close the menu: the list of every tab opens whether a tab is hidden or not, as by the `list_shortcut`. The list of every tab takes its keys while it has the focus (`keys_first`): Ctrl+W (Cmd+W), Enter, Escape, the arrows and every key without Ctrl, Alt or Cmd are not also heard by the page under it. */
    menuOpen?: boolean | Signal<boolean>
    /** Called when a person opens or closes the More button's menu, with whether it is open now: the button, the list shortcut, a choice in it, Escape or a press outside. Not when the app sets `menu_open`, nor when the menu closes as the last hidden tab comes back into the strip. A second handler is called after the first. */
    onMenuOpenChange?: (value0: boolean) => any
    /** Makes the list of every tab stand clear of the box of `element` (the title bar the strip is in) on the side it opens on, in place of the More button's: 4 under its bottom edge, lined up with the button along it. */
    listClearOf?: ElementRef
    /** How far the list of every tab stays inside the window's edges: 8 unless told otherwise. It is moved in from the end of a window too narrow for it, and is never lower than that above the window's bottom, its rows scrolling. */
    listInset?: number
    /** What the More button's tooltip says for how many tabs left the strip, and what the button says of itself to what reads the tree: "3 hidden tabs" in the locale's words unless told otherwise. */
    moreTooltip?: (value0: number) => any
    /** Where the dot of a tab with unsaved changes stands: in the close slot, the x in its place under the pointer (`WindowTabsDirtyMark::InCloseSlot`, the default), or right after the label, beside a close button that stays (`WindowTabsDirtyMark::AfterLabel`). */
    dirtyMark?: "inCloseSlot" | "afterLabel"
    /** Whether Tab stops in the strip; it does unless told otherwise. `false` is a strip the pointer and the app's own shortcuts reach: Tab passes its tabs, its add button and its More button by, and a press of one leaves the focus where it was. A tab the app focuses still takes Left, Right and Delete, and the window's keys work as before; what reads the tree sees the same tabs. */
    tabStop?: boolean
    /** What the list of tabs is called, to what reads the tree: "Open files". */
    label?: string
    /** What the add button is called, to what reads the tree: "New tab" unless told otherwise. */
    addLabel?: string
    /** The word a close button is called by, before the label of its tab, to what reads the tree: "Close", which makes "Close blur.rs". */
    closeLabel?: string
    /** What the More button of `WindowTabsOverflow::List` is called, to what reads the tree, and its menu: "Show the hidden tabs" unless told otherwise. It shows how many tabs it holds. */
    moreLabel?: string
    /** Puts the tabs in a state the theme's recipe names, or takes them out. */
    state?: [string, boolean]
    /** Styles one part of these tabs over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the strip. Its list of tabs has this id with `-list` after it, its add button `-add`, and its More button `-more`; a tab chosen in the More button's menu is the tab's id with `-item` after it. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const WindowTabs: (props: WindowTabsProps) => LurqElement

  /** lurq::ui's WindowTabsOptional, built from its own setters. */
  export interface WindowTabsOptionalProps extends Omit<Modifiers, "disabled" | "id" | "focusable"> {
    /** What `WindowTabsOptional` needs: its `value`. */
    value?: (string | number | boolean | null) | Signal<string | number | boolean | null>
    /** What `WindowTabsOptional` needs: its `tabs`. */
    tabs?: WindowTabOptions | WindowTabOptions[]
    /** A tab after the others. */
    tab?: WindowTabOptions
    /** Called when a person selects a tab other than the selected one, by a press, a drag, the arrow keys or the window's shortcuts, with its value: after the signal is set where the tabs are bound. A value the app sets is told to none of them, and so is a press of the selected tab. A second handler is called after the first. */
    onChange?: (value0: string | number | boolean | null) => any
    /** Called with the value of a tab a person closes: its close button pressed, a press of the middle button on it, Delete on it, or Ctrl+W (Cmd+W on macOS) while it is the selected one. After the tab's own `on_close`; the app removes the tab, and selects another where it was the selected one. A second handler is called after the first. */
    onClose?: (value0: string | number | boolean | null) => any
    /** Called when a person presses the add button, which is shown once this is given: the app adds a tab, and selects it where it should be. A second handler is called after the first. */
    onAdd?: () => any
    /** The add button cannot be pressed now, for `reason`: it is shown, with or without `on_add`, in the `Disabled` state of its part (faded), a press of it does nothing, and its tooltip says the reason, which tooling reads as what describes it. An empty reason makes it available again. */
    addUnavailable?: string
    /** Called when a person moves a tab: `from` its place, `to` the place it is to have once it is taken out of the list and put back (`tabs.insert(to, tabs.remove(from))`), by a drag along the strip or by Ctrl+Shift+PageDown and PageUp. A drag that Escape ends tells nothing. The app reorders its list. A second handler is called after the first. */
    onReorder?: (value0: number, value1: number) => any
    /** Called with the value of a tab a person dragged out of the strip and let go away from it: more than the strip's height above or below it, or past the window's top or start edge. The app takes the tab out of the list, to open what it holds in a window of its own. A second handler is called after the first. */
    onDetach?: (value0: string | number | boolean | null) => any
    /** Whether the window's shortcuts work, from anywhere in the window: Ctrl+Tab and Ctrl+Shift+Tab (and on Windows and Linux Ctrl+PageDown and Ctrl+PageUp) select the next tab and the one before, round at the ends; Ctrl+W (Cmd+W on macOS) closes the selected tab; Ctrl+Shift+PageDown and PageUp move it. On unless told otherwise. */
    shortcuts?: boolean
    /** Whether no tab can be selected, closed or dragged, and no new one asked for. */
    disabled?: boolean
    /** What the tabs do where the strip has less room than they need at their most: share it and then scroll (`WindowTabsOverflow::Scroll`, the default), keep their width and leave the strip into the menu of a button at its end (`WindowTabsOverflow::List`), or share it and then leave it (`WindowTabsOverflow::ShrinkThenList`). The list needs the tabs `mount`ed, which learns which left; converted into an element on their own they are cut at the strip's end. */
    overflow?: "scroll" | "list" | "shrinkThenList"
    /** What the More button of the list mode opens: a menu of the tabs that left the strip (`WindowTabsMenu::Hidden`, the default), or the list of every open tab (`WindowTabsMenu::All`), with a search field once it holds more than eight, a mark on the selected tab and on each tab not in the strip, and a close button on each row. Ctrl+W (Cmd+W on macOS) on a row of it closes that row's tab. */
    menu?: "hidden" | "all"
    /** Whether Ctrl+Shift+A (Cmd+Shift+A on macOS) opens and closes the More button's menu of the list mode, from anywhere in the window, apart from the window's other `shortcuts`: off unless told. The menu of the hidden tabs opens only while a tab is hidden; the list of every tab opens at any time, hanging from the tabs, its end at theirs, while none is hidden and the More button is not laid out. The More button's tooltip says the keys. */
    listShortcut?: boolean
    /** Whether the strip of the list modes (`WindowTabsOverflow::List` and `ShrinkThenList`) keeps its selected tab whole while what is beside it in its line can still give way. It gives way in two steps (`shrink_then`): first down to the room of its selected tab whole, with the More button and the add button, every other tab gone; and only once every other child of the line is at its floor, on down to that tab at its least width, its label cut, so the strip ends where its room ends. A neighbour in a later shrink order gives way before the selected tab's label is cut, where a strip that gives way down to nothing (the default) has it cut while a neighbour could still give way. */
    minSelectedWhole?: boolean
    /** Whether a tab whose title is cut says it whole in a tooltip, as `Tooltip::when_cut` says: it does unless told otherwise. The tooltip is shown under the tab after the theme's delay, only while the last layout cut the label with an ellipsis, and says the label, or the words the tab was given in its place (`WindowTab::tooltip`). A tab whose title is whole shows none. `false` and no tab shows one, its own words neither. */
    titleTooltipWhenCut?: boolean
    /** Whether the More button's menu of the list mode is open: the app's signal, in place of one the strip keeps. The strip sets it as the menu opens and closes, and the app may set it to open or close the menu: the list of every tab opens whether a tab is hidden or not, as by the `list_shortcut`. The list of every tab takes its keys while it has the focus (`keys_first`): Ctrl+W (Cmd+W), Enter, Escape, the arrows and every key without Ctrl, Alt or Cmd are not also heard by the page under it. */
    menuOpen?: boolean | Signal<boolean>
    /** Called when a person opens or closes the More button's menu, with whether it is open now: the button, the list shortcut, a choice in it, Escape or a press outside. Not when the app sets `menu_open`, nor when the menu closes as the last hidden tab comes back into the strip. A second handler is called after the first. */
    onMenuOpenChange?: (value0: boolean) => any
    /** Makes the list of every tab stand clear of the box of `element` (the title bar the strip is in) on the side it opens on, in place of the More button's: 4 under its bottom edge, lined up with the button along it. */
    listClearOf?: ElementRef
    /** How far the list of every tab stays inside the window's edges: 8 unless told otherwise. It is moved in from the end of a window too narrow for it, and is never lower than that above the window's bottom, its rows scrolling. */
    listInset?: number
    /** What the More button's tooltip says for how many tabs left the strip, and what the button says of itself to what reads the tree: "3 hidden tabs" in the locale's words unless told otherwise. */
    moreTooltip?: (value0: number) => any
    /** Where the dot of a tab with unsaved changes stands: in the close slot, the x in its place under the pointer (`WindowTabsDirtyMark::InCloseSlot`, the default), or right after the label, beside a close button that stays (`WindowTabsDirtyMark::AfterLabel`). */
    dirtyMark?: "inCloseSlot" | "afterLabel"
    /** Whether Tab stops in the strip; it does unless told otherwise. `false` is a strip the pointer and the app's own shortcuts reach: Tab passes its tabs, its add button and its More button by, and a press of one leaves the focus where it was. A tab the app focuses still takes Left, Right and Delete, and the window's keys work as before; what reads the tree sees the same tabs. */
    tabStop?: boolean
    /** What the list of tabs is called, to what reads the tree: "Open files". */
    label?: string
    /** What the add button is called, to what reads the tree: "New tab" unless told otherwise. */
    addLabel?: string
    /** The word a close button is called by, before the label of its tab, to what reads the tree: "Close", which makes "Close blur.rs". */
    closeLabel?: string
    /** What the More button of `WindowTabsOverflow::List` is called, to what reads the tree, and its menu: "Show the hidden tabs" unless told otherwise. It shows how many tabs it holds. */
    moreLabel?: string
    /** Puts the tabs in a state the theme's recipe names, or takes them out. */
    state?: [string, boolean]
    /** Styles one part of these tabs over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the strip. Its list of tabs has this id with `-list` after it, its add button `-add`, and its More button `-more`; a tab chosen in the More button's menu is the tab's id with `-item` after it. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const WindowTabsOptional: (props: WindowTabsOptionalProps) => LurqElement

  /** lurq::ui's SwatchPicker, built from its own setters. */
  export interface SwatchPickerProps extends Omit<Modifiers, "size" | "disabled" | "id" | "focusable"> {
    /** What `SwatchPicker` needs: its `value`. */
    value?: string | Signal<string>
    /** What `SwatchPicker` needs: its `swatches`. */
    swatches?: SwatchOptions | SwatchOptions[]
    /** Called as a person chooses another swatch, with its value (`|color: &Color| ..`). Not called where the app sets the signal, nor for the swatch chosen already. Each call adds a handler. */
    onChange?: (value0: string) => any
    /** A swatch after those it has. */
    swatch?: SwatchOptions
    /** How many swatches a row holds: 6, the board's, unless given. Up and Down move the focus by as many. */
    columns?: number
    /** Whether it is a panel of its own (the default): the popover's fill, an edge, the large radius, a shadow and a padding of 10. Out of it the grid alone, for a popover or a picker that frames it. */
    framed?: boolean
    /** The size of its swatches: a `ColorSwatchSize`, `Md` 24 (the board's) unless given. */
    size?: string
    /** What the picker is called to what reads the tree: what its swatches are a choice of. It draws nothing. */
    label?: string
    /** Whether what is chosen is wrong: the panel's edge is in the destructive color. */
    invalid?: boolean
    /** Whether no swatch takes input. */
    disabled?: boolean
    /** Puts the picker in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this picker over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the root. A swatch has an id of its own where it is given one. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const SwatchPicker: (props: SwatchPickerProps) => LurqElement

  /** lurq::ui's SwatchPickerOptional, built from its own setters. */
  export interface SwatchPickerOptionalProps extends Omit<Modifiers, "size" | "disabled" | "id" | "focusable"> {
    /** What `SwatchPickerOptional` needs: its `value`. */
    value?: (string | null) | Signal<string | null>
    /** What `SwatchPickerOptional` needs: its `swatches`. */
    swatches?: SwatchOptions | SwatchOptions[]
    /** Called as a person chooses another swatch, with its value (`|color: &Color| ..`). Not called where the app sets the signal, nor for the swatch chosen already. Each call adds a handler. */
    onChange?: (value0: string | null) => any
    /** A swatch after those it has. */
    swatch?: SwatchOptions
    /** How many swatches a row holds: 6, the board's, unless given. Up and Down move the focus by as many. */
    columns?: number
    /** Whether it is a panel of its own (the default): the popover's fill, an edge, the large radius, a shadow and a padding of 10. Out of it the grid alone, for a popover or a picker that frames it. */
    framed?: boolean
    /** The size of its swatches: a `ColorSwatchSize`, `Md` 24 (the board's) unless given. */
    size?: string
    /** What the picker is called to what reads the tree: what its swatches are a choice of. It draws nothing. */
    label?: string
    /** Whether what is chosen is wrong: the panel's edge is in the destructive color. */
    invalid?: boolean
    /** Whether no swatch takes input. */
    disabled?: boolean
    /** Puts the picker in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this picker over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the root. A swatch has an id of its own where it is given one. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const SwatchPickerOptional: (props: SwatchPickerOptionalProps) => LurqElement

  /** lurq::ui's ActionBar, built from its own setters. */
  export interface ActionBarProps extends Omit<Modifiers, "id" | "focusable"> {
    /** What `ActionBar` needs: its `count`. */
    count?: number
    /** What the bar says of the selection, in place of "3 selected": "3 files". */
    countText?: string
    /** What the bar is called to what reads the tree, in place of what it says of the selection: "Actions on 3 files". */
    label?: string
    /** Adds an action on what is selected, after the ones the bar has: a button, which the bar makes a ghost one of its size. A bar has several. */
    action?: ButtonOptions
    /** Adds actions on what is selected, after the ones the bar has. */
    actions?: ButtonOptions | ButtonOptions[]
    /** Adds an action that destroys what is selected: drawn in the destructive color. */
    destructiveAction?: ButtonOptions
    /** Adds actions that destroy what is selected, after the ones the bar has. */
    destructiveActions?: ButtonOptions | ButtonOptions[]
    /** What clearing the selection does, after the handlers there are: the button at the end of the bar, and Escape where `escape_clears`. Without one the bar has no clear button. */
    onClear?: () => any
    /** What the clear button is called, to what reads the tree: "Clear selection" by default. */
    clearLabel?: string
    /** What the button that opens the menu of the actions a mounted bar has no room for is called: "More actions" by default. */
    moreLabel?: string
    /** The edge of what it acts on that the bar stands at: the bottom, or the top. */
    side?: "bottom" | "top"
    /** Whether Escape clears the selection while the bar is shown, wherever the focus is, unless what has the focus took the key itself. */
    escapeClears?: boolean
    /** Where the focus goes when the bar leaves with the focus in it: the selection cleared by its clear button or by Escape, or emptied by one of its actions. The list the bar acts on, or the row the selection started at; without it the focus leaves with the bar. A bar does this where it is mounted (`mount`), which keeps where the focus is. */
    returnFocus?: ElementRef
    /** Styles one part of this bar over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** Puts the bar in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** The id of the bar. Its clear button has this id with `-clear` after it. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const ActionBar: (props: ActionBarProps) => LurqElement

  /** lurq::ui's ActionSheet, built from its own setters. */
  export interface ActionSheetProps extends Omit<Modifiers, "id"> {
    /** What `ActionSheet` needs: its `open`. */
    open?: boolean | Signal<boolean>
    /** What `ActionSheet` needs: its `items`. */
    items?: MenuItemOptions | MenuItemOptions[]
    /** One more option, after the others. */
    item?: MenuItemOptions
    /** What the sheet is about, over its options, in the muted role. */
    title?: string
    /** What Cancel says: the locale's word ("Cancel" in English) unless told. */
    cancelLabel?: string
    /** Called when it is closed without an option: Cancel, the scrim, Escape. */
    onDismiss?: () => any
    /** The sheet where it is declared, open or not, without the scrim and not over the screen: for a gallery, a screenshot, a test. */
    inline?: boolean
    /** Turns a state a recipe's rules name on or off. */
    state?: [string, boolean]
    /** The style of one part, over the theme's. */
    style?: [string, PartStyleOptions]
    /** The id of the sheet; its options are `<id>-option-<n>` and Cancel `<id>-cancel`. */
    id?: string
  }
  export const ActionSheet: (props: ActionSheetProps) => LurqElement

  /** lurq::ui's AiLabel, built from its own setters. */
  export interface AiLabelProps extends Omit<Modifiers, "size" | "id"> {
    /** The word it draws in place of "AI": the app's word for it, or the word in another language. */
    text?: string
    /** What it is called to tooling that reads the tree, where that is more than the word it draws: "Generated by AI". */
    label?: string
    /** The icon before the word, by its name in the theme's set, in place of the sparkles; `None` for no icon. */
    icon?: string
    /** An `AiLabelSize`, or a size the theme's recipe names. */
    size?: string
    /** Puts the label in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this label over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the label's root. */
    id?: string
  }
  export const AiLabel: (props: AiLabelProps) => LurqElement

  /** lurq::ui's Alert, built from its own setters. */
  export interface AlertProps extends Omit<Modifiers, "id" | "focusable"> {
    /** What `Alert` needs: its `title`. */
    title?: string
    /** More of it, under the title. */
    description?: string
    /** Its tone: an `AlertVariant`, or a variant a theme adds, which has the neutral one's icon and role. */
    variant?: string
    /** An icon of the theme's set in place of the variant's, or none: `icon(None)`. */
    icon?: string
    /** Adds something that can be done about it, after the actions already there: a button, a link. An alert has several, the least first and the main one last, at its end before the close control, or under its words where it is `stacked`. A second call adds, and does not take the place of the first. Beside the words the actions take at most half of the alert: a button whose label is longer cuts it with an ellipsis, and the words keep the rest. */
    action?: Child
    /** Adds each of `actions`, as `action` does. */
    actions?: Child | Child[]
    /** Whether its actions are under its words, at their start, wrapping where one line does not hold them, and not at its end: for words long enough to need the alert's width, or more actions than its end has room for. */
    stacked?: boolean
    /** Whether what is in it stands at the top and not on the middle of its actions: the icon, the words, the actions at its end and the close control on its first line, however many lines the words take. */
    alignTop?: boolean
    /** A quieter line after its actions, under its words: what a press of them does not say ("A new token is shown once"). */
    note?: string
    /** Whether it is laid out for a narrow column, as an inspector has it: the icon beside the title alone, and the description, the body, the actions and the note under them across the whole alert. Its actions are under its words, as a `stacked` one's are. */
    compact?: boolean
    /** Whether its actions, where they are under its words (a stacked or a compact alert), stand at their far end and not at their start. */
    actionsEnd?: boolean
    /** Adds elements under the description. */
    children?: Child | Child[]
    /** What it is called to tooling that reads the tree, in place of its title. */
    label?: string
    /** What it is to tooling that reads the tree, in place of its variant's: `"status"` for a warning that is no news, `"alert"` for an informative one that is urgent. */
    role?: string
    /** Puts the alert in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Called on a press of its close control, which it has once it is given one: an alert with no `on_close` has no close control. The app takes the alert away. A second handler is called after the first. */
    onClose?: () => any
    /** Styles one part of this alert over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the box. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const Alert: (props: AlertProps) => LurqElement

  /** lurq::ui's AngleSlider, built from its own setters. */
  export interface AngleSliderProps extends Omit<Modifiers, "wrap" | "disabled" | "id" | "focusable"> {
    /** What `AngleSlider` needs: its `angle`. */
    angle?: number | Signal<number>
    /** The least angle: 0 unless told. */
    min?: number
    /** The greatest angle: 360 unless told. A range of more than a turn is turned round more than once. */
    max?: number
    /** How far apart the angles it takes are, from the least: what an arrow key moves it by and what a drag snaps to. 1 unless told. */
    step?: number
    /** What Page Up and Page Down move it by: 15 unless told, in whole steps and at least one. */
    pageStep?: number
    /** Whether it goes round, past its greatest angle to its least and back: where its range is a whole turn, as the 0 to 360 it has unless told is. On unless told; off, or with a range of less or more than a turn, it stops at its ends, and a drag past an end stays there until it comes back. */
    wrap?: boolean
    /** Called each time a person changes the angle, with the new angle: as a drag moves it, a press, a key. Not called when the app sets the signal, nor for a press that leaves it as it is. A second handler is called after the first. */
    onChange?: (value0: number) => any
    /** Called when an interaction is over, with the angle as it then is, where it is another than it was as the interaction began: the drag let go, the key's step made. A second handler is called after the first. */
    onChangeEnd?: (value0: number) => any
    /** What it is called to tooling: the locale's "Angle" unless told. A field gives it its label. */
    label?: string
    /** What it says the angle is, in the middle of the dial and to tooling: "45°" unless told, with the decimals of the step ("22.5°"). */
    valueText?: (value0: number) => any
    /** Whether it takes no input: dimmed, and no stop of Tab. */
    disabled?: boolean
    /** Puts the dial in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this dial over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the dial: what is dragged and focused. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const AngleSlider: (props: AngleSliderProps) => LurqElement

  /** lurq::ui's AreaChart, built from its own setters. */
  export interface AreaChartProps extends Modifiers {
    /** What `AreaChart` needs: its `categories`. */
    categories?: string | string[]
    /** What `AreaChart` needs: its `series`. */
    series?: ChartSeriesOptions | ChartSeriesOptions[]
    /** Whether the areas are stacked, one on another, the first at the bottom: a whole and its parts. Overlaid unless told. */
    stacked?: boolean
    /** How a line goes from one value to the next: straight, as the board draws it, or smooth. */
    curve?: "straight" | "smooth"
    /** The texts under the plot, spread from its start to its end, in place of the categories' names. */
    axisLabels?: string | string[]
  }
  export const AreaChart: (props: AreaChartProps) => LurqElement

  /** lurq::ui's AudioQueue, built from its own setters. */
  export interface AudioQueueProps extends Omit<Modifiers, "disabled" | "id" | "focusable"> {
    /** What `AudioQueue` needs: its `current`. */
    current?: (number | null) | Signal<number | null>
    /** What `AudioQueue` needs: its `items`. */
    items?: AudioQueueItemOptions | AudioQueueItemOptions[]
    /** Adds a track at the end. */
    item?: AudioQueueItemOptions
    /** Whether the current track plays: the equalizer for its number. */
    playing?: boolean
    /** Called with the index of a row pressed, where it is another than the current one and can be played. Each call adds a handler. */
    onChange?: (value0: number) => any
    /** What the queue is called, to what reads the tree: "Queue" unless told. */
    label?: string
    /** What a row's "more" button is called: "More" unless told. */
    moreLabel?: string
    /** What the equalizer of the row that plays is called: "Now playing" unless told. */
    playingLabel?: string
    /** Whether the queue takes no input. */
    disabled?: boolean
    /** Puts the queue in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this queue over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** Its `id`. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const AudioQueue: (props: AudioQueueProps) => LurqElement

  /** lurq::ui's Avatar, built from its own setters. */
  export interface AvatarProps extends Omit<Modifiers, "name" | "size" | "presence" | "id"> {
    /** What `Avatar` needs: its `name`. */
    name?: string
    /** The letters the face shows, in place of the initials it takes from the name: the app's own way of making them ("Ada Lovelace" as "AL" where the first two words give them, a project's one letter). The name stays what tooling that reads the tree calls the avatar. Empty letters show the icon of a person, as a name with no letters does. */
    initials?: string
    /** A picture of the person in place of the initials, which fills the avatar and is clipped to its shape: a `Picture` of pixels the app has, of a file or bytes it decodes, of a resource or an address the app's loader reads, with a cache key and a size to decode to where it wants them. While the picture is on its way, and when it did not come, the avatar shows its initials or its icon, and they go out over the picture when it is there. */
    picture?: PictureOptions
    /** An icon in place of the initials, by its name in the theme: for what is not a person, a bot or a team. `None` is no icon at all, not even the person a name with no letters has. */
    icon?: string
    /** An `AvatarSize`, or a size the theme's recipe names. */
    size?: string
    /** Its `shape`. */
    shape?: "circle" | "square"
    /** The dot at its corner that says whether the person is there; `None` for no dot. */
    presence?: "online" | "away" | "busy" | "offline" | null
    /** What the dot says to tooling that reads the tree, after the name, in place of the presence's own word ("online", "away", "busy", "offline"): the app's word for it, or the word in another language. */
    presenceLabel?: string
    /** Puts the avatar in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this avatar over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the avatar's root. */
    id?: string
  }
  export const Avatar: (props: AvatarProps) => LurqElement

  /** lurq::ui's AvatarGroup, built from its own setters. */
  export interface AvatarGroupProps extends Omit<Modifiers, "size" | "id"> {
    /** What `AvatarGroup` needs: its `avatars`. */
    avatars?: AvatarOptions | AvatarOptions[]
    /** The most avatars the group shows; after them it shows how many it leaves out. */
    maxShown?: number
    /** The size of every avatar in the group: an `AvatarSize`, or a size the theme's recipe names. */
    size?: string
    /** What the group is called to tooling that reads the tree: "Reviewers". Without one it is called by the names of the avatars it shows and how many it leaves out. */
    label?: string
    /** Puts the group in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this group over what the theme gives it: on a card, the ring is the card's color. */
    style?: [string, PartStyleOptions]
    /** Its `id`. */
    id?: string
  }
  export const AvatarGroup: (props: AvatarGroupProps) => LurqElement

  /** lurq::ui's BackToTop, built from its own setters. */
  export interface BackToTopProps extends Omit<Modifiers, "disabled" | "onClick" | "id" | "focusable"> {
    /** What `BackToTop` needs: its `scroll`. */
    scroll?: Native<"scroll state">
    /** What the button is called to tooling that reads the tree, in place of "Back to top". */
    label?: string
    /** The icon of the button, by its name in the theme's set, in place of the arrow that points up. */
    icon?: string
    /** How far down the content is scrolled before the button shows, in logical pixels: 300 (`BACK_TO_TOP_THRESHOLD`) unless told. At 0 it shows as soon as the content leaves its top. */
    threshold?: number
    /** Shows the button wherever the content is scrolled to (`Some(true)`), or never (`Some(false)`); `None`, as it starts, leaves it to the scroll. For a gallery, a test. */
    forceShown?: boolean | null
    /** Whether the button takes no input. */
    disabled?: boolean
    /** Called on a press, and on Enter and Space while the button is focused, before the content is scrolled: a handler that prevents the event's default keeps the content where it is. A second handler is called after the first. */
    onClick?: (event: MouseEvent) => void
    /** Puts the button in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this button over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the button. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const BackToTop: (props: BackToTopProps) => LurqElement

  /** lurq::ui's Badge, built from its own setters. */
  export interface BadgeProps extends Omit<Modifiers, "size" | "id"> {
    /** What `Badge` needs: its `label`. */
    label?: string
    /** A `BadgeVariant`, or a variant the theme's recipe names. */
    variant?: string
    /** A `BadgeSize`, or a size the theme's recipe names. */
    size?: string
    /** The shape of its corners. */
    shape?: "pill" | "square"
    /** An icon before the text, by its name in the theme's set. */
    icon?: string
    /** Whether a dot in the variant's color stands before the text: online, away. The badge is then drawn with an edge and no fill, and the variant colors the dot. */
    dot?: boolean
    /** Whether the badge is a dot alone, in the variant's color. Its text is not drawn, and is still what it is called. */
    dotOnly?: boolean
    /** The most a count shows: past it the count is `max` and a plus, "99+". 99 unless told. */
    max?: number
    /** Whether a count of 0 is drawn. It is not, unless told. */
    showZero?: boolean
    /** Whether the badge gives way where it has less room than its word: down to its dot, its icon and its padding, its word ending in an ellipsis. What reads the tree is still told the whole word. Off unless told: a badge keeps its width. */
    truncate?: boolean
    /** Whether the whole word is said in a tooltip while it is cut, as `Tooltip::when_cut` says: a badge that gives way in a narrow row. It shows only while the last layout cut the word, and not on a badge on an element. Off unless told. */
    tooltipWhenCut?: boolean
    /** Refers to the word's text once it is laid out: whether the last layout cut it (`ElementRef::text_cut`), for a tooltip of the app's own (`Tooltip::when_cut(&word)`, with a hint while it is whole). `tooltip_when_cut` reads it too where it is given. */
    wordRef?: ElementRef
    /** Puts the badge on the top end corner of `element`, the round end of the badge centred a little in from the corner, with a ring of the background around it: a dot or a count on what it is about. The two are one element, as large as `element`; the badge reaches past it, so what holds them gives it room or does not clip. A count that is not drawn leaves `element` alone. */
    on?: Child
    /** Puts the badge in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this badge over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the badge itself (its root), not of what it is on. */
    id?: string
    children?: string | number | (string | number)[]
  }
  export const Badge: (props: BadgeProps) => LurqElement

  /** lurq::ui's Banner, built from its own setters. */
  export interface BannerProps extends Omit<Modifiers, "sticky" | "id" | "focusable"> {
    /** What `Banner` needs: its `text`. */
    text?: string
    /** Its tone: an `AlertVariant`, or a variant a theme adds, which has the neutral one's icon and role. */
    variant?: string
    /** An icon of the theme's set in place of the variant's, or none: `icon(None)`. */
    icon?: string
    /** What can be done about it, after the text: a button, or any element. It is the one action: a second, or a `link`, takes its place. */
    action?: Child
    /** A link as the action, after the text, in the variant's color and semibold: "Update now". It takes the place of an action given before. */
    link?: LinkOptions
    /** Whether it is shown: the app's to say, which a press of the close control does not change. It is unless it says; taken away it fades out. */
    open?: boolean
    /** Whether what is in it stands in its middle, as a bar at the top of a window has it, rather than from its start. */
    centered?: boolean
    /** Whether it sticks to the top of what scrolls the page it is on. */
    sticky?: boolean
    /** What it is called to tooling that reads the tree, in place of its text. */
    label?: string
    /** What it is to tooling that reads the tree, in place of its variant's. */
    role?: string
    /** Puts the banner in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Called on a press of its close control, which it has once it is given one: a banner with no `on_close` has no close control. The app takes the banner away: `open(false)`. A second handler is called after the first. */
    onClose?: () => any
    /** Styles one part of this banner over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the bar. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
    children?: string | number | (string | number)[]
  }
  export const Banner: (props: BannerProps) => LurqElement

  /** lurq::ui's BarChart, built from its own setters. */
  export interface BarChartProps extends Modifiers {
    /** What `BarChart` needs: its `categories`. */
    categories?: string | string[]
    /** What `BarChart` needs: its `series`. */
    series?: ChartSeriesOptions | ChartSeriesOptions[]
    /** Which way the bars run: standing up from the bottom (`Vertical`, the board's), or lying across from the start (`Horizontal`), the names of the categories at the start and the values under the plot. Long names read better across. */
    orientation?: "horizontal" | "vertical"
    /** Whether the series are stacked, one on another in each category, the first at the bottom: a whole and its parts. Side by side unless told. */
    stacked?: boolean
    /** The category that is current, the latest release: its bars are in their colors and the others in the input's. */
    current?: number
  }
  export const BarChart: (props: BarChartProps) => LurqElement

  /** lurq::ui's BarList, built from its own setters. */
  export interface BarListProps extends Omit<Modifiers, "id" | "focusable"> {
    /** What `BarList` needs: its `items`. */
    items?: BarListItemOptions | BarListItemOptions[]
    /** Adds a row after those it has. */
    item?: BarListItemOptions
    /** What the list shows, over its rows: "Slowest tests". It is the list's name to tooling unless it has a label. */
    title?: string
    /** The line under the title: what the values are, "Seconds". */
    description?: string
    /** What the list is called, to what reads the tree, where it has no title or another name is wanted. */
    label?: string
    /** The value a bar fills its track at. Not given, the largest value rounded up to a round number. */
    max?: number
    /** The color the bars are drawn in, a role of the palette or a color, as a chart's series takes it: the first of the chart colors, `Chart1` (`series_color(0)`), unless given. */
    color?: string
    /** Writes a row's value as the app does: `|seconds| format!("{seconds:.1} s")`. Not given, the values are written with as many decimals as the most precise of them has, up to 2. */
    valueText?: (value0: number) => any
    /** What a list with no rows says: "No data" when not given. */
    emptyText?: string
    /** Whether the list is drawn in the board's card, as it is unless told otherwise: off, the rows stand on what holds them (a card of the app's, a panel). */
    framed?: boolean
    /** Called with the key of the row pressed (its name, unless it has a `key`), after the row's own handlers: every row that is not disabled is then pressed. A second handler is called after the first. */
    onSelect?: (value0: string) => any
    /** Puts the list in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this list over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the list's box. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const BarList: (props: BarListProps) => LurqElement

  /** lurq::ui's Blockquote, built from its own setters. */
  export interface BlockquoteProps extends Omit<Modifiers, "id"> {
    /** What `Blockquote` needs: its `text`. */
    text?: string
    /** Adds elements under the text. */
    children?: Child | Child[]
    /** Its name to what reads the tree: who said it, where it is from. */
    label?: string
    /** Puts it in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** Its `id`. */
    id?: string
  }
  export const Blockquote: (props: BlockquoteProps) => LurqElement

  /** lurq::ui's Breadcrumb, built from its own setters. */
  export interface BreadcrumbProps extends Omit<Modifiers, "disabled" | "id" | "focusable"> {
    /** What `Breadcrumb` needs: its `steps`. */
    steps?: BreadcrumbStepOptions | BreadcrumbStepOptions[]
    /** A `BreadcrumbVariant`, or a variant the theme's recipe names. */
    variant?: string
    /** Whether the steps the breadcrumb has no room for go into the menu of the ellipsis: the ones nearest the first first, the first and the last never, and back as it is given room. It is what a mounted breadcrumb does (`mount`): it keeps which steps its row dropped. With `max_shown` too, no more than that many are shown where there is room for more. On a breadcrumb that is not mounted it does nothing: built on its own a breadcrumb is its still form, which cuts its last step and folds none. */
    overflow?: boolean
    /** Whether the last step is the page one is on: it is unless told otherwise. `false` is a trail that ends with a link, as every step before it is (unless that step is told `link(false)`): the way to a page that is not in the trail itself. The same as `BreadcrumbStep::link(true)` on the last step. */
    current?: boolean
    /** A step, after the steps the breadcrumb has already. The last is the page one is on. */
    step?: BreadcrumbStepOptions
    /** The most steps shown: with more, the first, an ellipsis and the last `max - 1`. Never fewer than two, the first and the last; all of them without it. */
    maxShown?: number
    /** What the breadcrumb is called to what reads the tree: "Breadcrumb" unless told otherwise. */
    label?: string
    /** What the ellipsis is called to what reads the tree: "Show the hidden steps" unless told otherwise. */
    moreLabel?: string
    /** What stands between two steps: a chevron to the right unless it is given another. */
    separator?: string
    /** Whether the menu of the hidden steps is open, and what it hangs from: the app's `Signal<bool>`, which a press of the ellipsis turns, and choosing a step, a press outside and Escape set to `false`. The anchor is the ellipsis's own: the app keeps it so that the menu stays the same menu while it is open. A mounted breadcrumb keeps its own where it is not given them; one built on its own without them opens nothing. */
    menu?: [boolean | Signal<boolean>, ElementRef]
    /** Whether the breadcrumb takes no input: no step is followed. */
    disabled?: boolean
    /** Whether Tab stops at the links of the steps and at the ellipsis; it does unless told otherwise. `false` is a breadcrumb the pointer and the app's own shortcuts reach: Tab passes them by, and a press of one follows it and leaves the focus where it was. A link the app focuses is followed by Enter and Space as before, and they are the same to what reads the tree. */
    tabStop?: boolean
    /** The most a link is wide: a longer name is cut there with an ellipsis, and a tooltip says it whole while it is cut. A link keeps its room, so the page one is on gives way where the row is short. A number of logical pixels, or another `Length`. */
    linkMaxWidth?: Length
    /** Puts the breadcrumb in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Called when a step is followed, with its value, after the step's own handlers. */
    onSelect?: (value0: string) => any
    /** Styles one part of this breadcrumb over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the root, and the prefix of the ids of its parts by the part-ids rule: the ellipsis `x-ellipsis`, the separators `x-separator`, `x-separator-2`, `x-separator-3` in their order (a repeated part with no key of its own is numbered from its second node, as in every component, so there is no `x-separator-1`). A step's own id is on the step. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const Breadcrumb: (props: BreadcrumbProps) => LurqElement

  /** lurq::ui's BulletedList, built from its own setters. */
  export interface BulletedListProps extends Omit<Modifiers, "id"> {
    /** What `BulletedList` needs: its `items`. */
    items?: BulletedListItemOptions | BulletedListItemOptions[]
    /** Adds an item. */
    item?: BulletedListItemOptions
    /** What stands before each item: a `BulletedListMarker`, or the name of an icon of the theme's set. */
    marker?: "bullet" | "number" | "none"
    /** The number of the first item of a numbered list, in place of 1. */
    start?: number
    /** How a numbered list writes the number of an item, in place of `1.`: `a)`, `i.`, a number in another script. */
    numberText?: (value0: number) => any
    /** Its name to what reads the tree. */
    label?: string
    /** Puts it in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** Its `id`. */
    id?: string
  }
  export const BulletedList: (props: BulletedListProps) => LurqElement

  /** lurq::ui's ButtonGroup, built from its own setters. */
  export interface ButtonGroupProps extends Omit<Modifiers, "size" | "disabled" | "id" | "focusable"> {
    /** What `ButtonGroup` needs: its `buttons`. */
    buttons?: ButtonOptions | ButtonOptions[]
    /** A `ButtonGroupVariant`, or a variant the theme's recipe names. */
    variant?: string
    /** The size of every button in the group: a `ButtonGroupSize`. */
    size?: string
    /** A button of the group, after the ones it has. */
    button?: ButtonOptions
    /** What the group is called to what reads the tree: what its buttons are for together. */
    label?: string
    /** Whether the whole group takes no input: every button in it is disabled. */
    disabled?: boolean
    /** Puts the group in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this group over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** Its `id`. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const ButtonGroup: (props: ButtonGroupProps) => LurqElement

  /** lurq::ui's Callout, built from its own setters. */
  export interface CalloutProps extends Omit<Modifiers, "id"> {
    /** What `Callout` needs: its `text`. */
    text?: string
    /** What it is, in a word, over its text: "Note", "Tip", "Warning". */
    title?: string
    /** Adds elements under the text. */
    children?: Child | Child[]
    /** Its tone: an `AlertVariant`, or a variant a theme adds, which has the neutral one's icon. */
    variant?: string
    /** An icon of the theme's set in place of the variant's, or none: `icon(None)`. */
    icon?: string
    /** Whether it has a bar along its start in the variant's color, its title in that color with the icon before it, as a note of a document has. */
    bar?: boolean
    /** What it is called to tooling that reads the tree, in place of its title. */
    label?: string
    /** What it is to tooling that reads the tree, in place of a `note`. */
    role?: string
    /** Puts the callout in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this callout over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the box. */
    id?: string
  }
  export const Callout: (props: CalloutProps) => LurqElement

  /** lurq::ui's Carousel, built from its own setters. */
  export interface CarouselProps extends Omit<Modifiers, "focusable" | "wrap" | "width" | "disabled" | "id"> {
    /** What `Carousel` needs: its `slides`. */
    slides?: Child | Child[]
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
    /** One more slide, after the others. */
    slide?: Child
    /** Which slide the carousel is at, counted from 0, to read and to set: the first one shown, where it shows several. Without it the carousel keeps it, and starts at the first. */
    index?: number | Signal<number>
    /** Which slide the carousel is at, as the app says it each time: the carousel asks for another with `on_change` and shows what it is told. */
    indexControlled?: [number, (value0: number) => any]
    /** Called when the carousel comes to another slide, with the one it is. */
    onIndexChange?: (value0: number) => any
    /** How many slides the room shows at once, each as wide as its share: 1 unless told. A turn moves by one. */
    perView?: number
    /** The room between two slides: 12 unless told. */
    gap?: number
    /** Whether the first slide comes after the last, and the last before the first. */
    wrap?: boolean
    /** Whether the round buttons beside the slides show: they do unless told. */
    arrows?: boolean
    /** Whether the dots under the slides show: they do unless told, where there is more than one place to be at. */
    dots?: boolean
    /** Turns to the next slide by itself every `every`, from the last to the first. It waits while the pointer is over the carousel and while the focus is in it from the keyboard, and stops for good once a person turns it. */
    autoplay?: number
    /** How wide the carousel is, its buttons with it: all the room there is unless told, and never wider than its room. The slides share what the buttons leave. */
    width?: Length
    /** Half the opacity; it takes nothing. */
    disabled?: boolean
    /** What it is called to tooling that reads the tree: "Carousel" unless told. */
    label?: string
    /** What the button before is called: "Previous slide" unless told. */
    previousLabel?: string
    /** What the button after is called: "Next slide" unless told. */
    nextLabel?: string
    /** What a slide and its dot are called, from which it is, counted from 1, and how many there are: "Slide 2 of 4" unless told. */
    slideLabel?: (value0: number, value1: number) => any
    /** Turns a state a recipe's rules name on or off. */
    state?: [string, boolean]
    /** The style of one part, over the theme's. */
    style?: [string, PartStyleOptions]
    /** Its `id`. */
    id?: string
  }
  export const Carousel: (props: CarouselProps) => LurqElement

  /** lurq::ui's ChartLegend, built from its own setters. */
  export interface ChartLegendProps extends Omit<Modifiers, "size" | "id"> {
    /** What `ChartLegend` needs: its `items`. */
    items?: ChartLegendItemOptions | ChartLegendItemOptions[]
    /** An item more. */
    item?: ChartLegendItemOptions
    /** The mark of each series: the board's square unless told. */
    shape?: "square" | "dot"
    /** How the items stand: in a row that wraps unless told, or one under another, each as wide as the legend with its value at its end and its name in the foreground, as the board's pie has them. */
    orientation?: "horizontal" | "vertical"
    /** The size of the chart it stands in, which the items one under another follow: 7 apart with names of 12 in `Sm`, 8 apart with names of 13 in `Md`. */
    size?: "sm" | "md"
    /** The series hidden, by their names: those the signal has. A press of an item hides its series, or shows it again. */
    hidden?: (string | string[]) | Signal<string | string[]>
    /** The series hidden, as the app holds them: `on_change` is told the next after each press. */
    hiddenControlled?: [string | string[], (value0: string | string[]) => any]
    /** Called with the series hidden after each press that changes them, bound or not. A second handler is called after the first. */
    onHiddenChange?: (value0: string | string[]) => any
    /** What the legend is called to tooling: "Legend" unless told. */
    label?: string
    /** Its `state`. */
    state?: [string, boolean]
    /** Its `style`. */
    style?: [string, PartStyleOptions]
    /** The id of the row; an item's is the legend's with `-item-` and its place. */
    id?: string
  }
  export const ChartLegend: (props: ChartLegendProps) => LurqElement

  /** lurq::ui's ChartTooltip, built from its own setters. */
  export interface ChartTooltipProps extends Omit<Modifiers, "id"> {
    /** What `ChartTooltip` needs: its `title`. */
    title?: string
    /** A row more. */
    row?: ChartTooltipRowOptions
    /** Rows more. */
    rows?: ChartTooltipRowOptions | ChartTooltipRowOptions[]
    /** Its `state`. */
    state?: [string, boolean]
    /** Its `style`. */
    style?: [string, PartStyleOptions]
    /** Its `id`. */
    id?: string
    children?: string | number | (string | number)[]
  }
  export const ChartTooltip: (props: ChartTooltipProps) => LurqElement

  /** lurq::ui's CheckboxCard, built from its own setters. */
  export interface CheckboxCardProps extends Omit<Modifiers, "focusable"> {
    /** What `CheckboxCard` needs: its `title`. */
    title?: string
    /** Whether the card is checked: its box is, and its edge is the primary color. */
    checked?: boolean
    /** Checked while `checked` is true, which a press turns. Handlers of `CheckboxCard::on_change` are told of a press after the signal is set, and not when the app sets it. */
    bind?: boolean | Signal<boolean>
    /** Called on a press, with what the card is to be: checked if it was not. A second handler is called after the first. */
    onChange?: (value0: boolean) => any
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
    children?: string | number | (string | number)[]
  }
  export const CheckboxCard: (props: CheckboxCardProps) => LurqElement

  /** lurq::ui's Chip, built from its own setters. */
  export interface ChipProps extends Omit<Modifiers, "disabled" | "id" | "focusable"> {
    /** What `Chip` needs: its `label`. */
    label?: string
    /** An icon before the text while the chip is not chosen, by its name in the theme's set. While it is chosen the check is in its place. */
    icon?: string
    /** Whether the chip is chosen. */
    selected?: boolean
    /** Chosen while `selected` is true, which a press turns. */
    bind?: boolean | Signal<boolean>
    /** Whether the chip takes no input. */
    disabled?: boolean
    /** Puts the chip in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Called on a press, with what the chip is to be: chosen if it was not. */
    onChange?: (value0: boolean) => any
    /** Styles one part of this chip over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** Its `id`. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
    children?: string | number | (string | number)[]
  }
  export const Chip: (props: ChipProps) => LurqElement

  /** lurq::ui's CodeBlock, built from its own setters. */
  export interface CodeBlockProps extends Omit<Modifiers, "wrap" | "minHeight" | "maxHeight" | "copyText" | "onCopy" | "selectable" | "id" | "focusable"> {
    /** What `CodeBlock` needs: its `code`. */
    code?: string
    /** The language of the code (`rust`, `toml`): whose tokenizer tells its words apart (`code::register_tokenizer` gives a language one), what the bar shows where the block has no title, and what tooling is told. A language with no tokenizer is plain text. */
    language?: string
    /** Tells the tokens of this block's code apart with `tokenizer`, in place of its language's. Made once and cloned into each render, what it gave is kept and not asked again. */
    tokenizer?: Native<"tokenizer">
    /** Styles the tokens named `name` (`"keyword"`, `"string.escape"`, `"function.macro"`) over the theme's code colors: a part of that name in the block's recipe. A token with no style of its own name takes its less particular name's (`keyword.control.rust`, `keyword.control`, `keyword`). */
    tokenStyle?: [string, PartStyleOptions]
    /** Draws its tokens in the colors of `scheme` in place of the theme's: a block that looks apart from the rest of the app's code, as a terminal's. `token_style` styles a name over it. */
    codeScheme?: {  }
    /** What the bar shows in place of the language: a file's name. On one line, ending in an ellipsis where the bar has no room. */
    title?: string
    /** What the bar shows after its title, before the copy button: what the app says of the code, as how many lines it has ("22 lines"). On one line; the title gives way first where the bar has no room. */
    barMeta?: string
    /** Where the bar's other text (`bar_meta`) stands: by the copy button unless told, or after the title, the copy button alone at the bar's end. */
    barMetaAt?: "byCopy" | "byTitle"
    /** Its name to what reads the tree: its title, or its language, unless told. */
    label?: string
    /** Numbers the lines, in a column at their start that a selection does not take. Off by default. */
    lineNumbers?: boolean
    /** The number of the first line, where the code is a part of a file: 1 by default. */
    firstLine?: number
    /** Picks lines out, by their numbers (from `first_line`): a band behind each across the block, its number in the color of the code. */
    highlightLines?: number | number[]
    /** Wraps the lines at the block's width, where they are one line each that scrolls sideways otherwise. */
    wrap?: boolean
    /** The least height of the block, its bar with it: a short snippet stands in a room this high. */
    minHeight?: Length
    /** The greatest height of the block, its bar with it: the code scrolls down past it. */
    maxHeight?: Length
    /** Shows the first `lines` lines of a longer code alone, and a button under them (`show_all_text`) that shows all of them in place, and fewer again (`show_less_text`). The copy button copies the whole code, folded or not. A code of no more lines is shown whole, with no button. */
    fold?: number
    /** Whether a block that folds starts with all its lines shown, its button saying `show_less_text`: a block at rest in its shown state. Folded unless told. Mounted, the block keeps what the person made it after that. */
    foldOpen?: boolean
    /** Whether the block is folded, held by the app: `true` folded, `false` all its lines shown. A press of its button sets it; the app sets it to fold or unfold the block, and keeps it across a block mounted again. In place of `fold_open` and of the state the block keeps itself. */
    folded?: boolean | Signal<boolean>
    /** Told whether the block is folded after a press of its button: `true` folded, `false` unfolded. */
    onFold?: (value0: boolean) => any
    /** Whether the button under a folded block has a chevron after its text (`CodeBlockPart::FoldIcon`): down while the block is folded, up once it is unfolded. Off unless told. */
    foldIcon?: boolean
    /** Where the chevron of the button under a folded block stands (`fold_icon`): after the button's text unless told, or before it. */
    foldIconAt?: "trailing" | "leading"
    /** What the button under a folded block says ("Show all"). */
    showAllText?: string
    /** What the button under an unfolded block says ("Show less"). */
    showLessText?: string
    /** Whether the bar has the button that copies the code: shown unless told otherwise. */
    copyButton?: boolean
    /** The copy button's name ("Copy code"). */
    copyLabel?: string
    /** The copy button's name while it shows that it copied ("Copied"), mounted. */
    copiedText?: string
    /** The copy button's name while it shows that the clipboard did not take the code ("Couldn't copy"), mounted. */
    copyFailedText?: string
    /** What the copy button puts on the clipboard in place of the code it shows: a command shown short and copied whole, a snippet copied without its prompts. `on_copy` is told it. */
    copyText?: string
    /** Told the code a press of the copy button put on the clipboard, or its `copy_text`. */
    onCopy?: (value0: string) => any
    /** Whether a person selects the code: on unless told otherwise. Selectable, the code is a stop of Tab, read only, whose arrows move a caret through it, Shift with them selecting, Ctrl+A taking it all and Ctrl+C copying what is selected; the pointer selects it across its lines. Off, it is text that what holds it may make selectable (a Markdown document's own selection). */
    selectable?: boolean
    /** Whether it is drawn in a frame of its own, as it is unless told otherwise: a fill, an edge and round corners. Off, the bar and the code stand on what holds them (a card of the app's that frames them). */
    framed?: boolean
    /** Whether it has its bar over the code. Unless told, it has it where it has a title, a language or a copy button; told not to, the language still colors the code and is told to tooling. */
    header?: boolean
    /** How high each line of the code is, in pixels: `CODE_BLOCK_ROW_HEIGHT` unless told. The code keeps its padding of the board around the lines. */
    rowHeight?: number
    /** Puts it in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** Its id. Its bar's title is `{id}-title`, the bar's other text `{id}-meta`, its copy button `{id}-copy`, its code `{id}-code`, the scroll area it scrolls in `{id}-scroll`, and the button that unfolds it `{id}-fold`. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const CodeBlock: (props: CodeBlockProps) => LurqElement

  /** lurq::ui's Collapsible, built from its own setters. */
  export interface CollapsibleProps extends Omit<Modifiers, "disabled" | "id" | "focusable"> {
    /** What `Collapsible` needs: its `label`. */
    label?: string
    /** What `Collapsible` needs: its `content`. */
    content?: Child
    /** An element of the app's in the header in place of the label's text: a title with a count and marks of its own. The label is still what the header is called to what reads the tree, and the whole header is pressed. */
    header?: Child
    /** Whether what it holds is shown. */
    open?: boolean
    /** Open while `open` is true, which a press of the header turns. The handlers of `on_open_change` are told of a press after the signal is set; a value the app sets is told to none of them. */
    bind?: boolean | Signal<boolean>
    /** Whether the header takes no input. */
    disabled?: boolean
    /** The icon of the chevron, by its name in the theme's set, in place of `chevrons-vertical`; or none, `icon(None)`, and the header has no chevron. */
    icon?: string
    /** The icon of the chevron while the collapsible is open, in place of its `icon`; or none, `open_icon(None)`. */
    openIcon?: string
    /** Puts the collapsible in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Called on a press of the header, with what the collapsible is to be: open if it was closed. */
    onOpenChange?: (value0: boolean) => any
    /** Styles one part of this collapsible over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the header: what is pressed. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
    children?: string | number | (string | number)[]
  }
  export const Collapsible: (props: CollapsibleProps) => LurqElement

  /** lurq::ui's ColorPicker, built from its own setters. */
  export interface ColorPickerProps extends Omit<Modifiers, "disabled" | "id" | "focusable"> {
    /** What `ColorPicker` needs: its `value`. */
    value?: string | Signal<string>
    /** Whether the button that picks a color from the screen stands at the end of the fields, where the platform can pick (`EyeDropper::is_supported`); it is never shown where it cannot. On by default. */
    eyedropper?: boolean
    /** What the eyedropper is called, to what reads the tree. "Pick a color from the screen". */
    eyedropperLabel?: string
    /** Whether it has a rail of alpha, over a checkerboard, and the fields say the alpha. Without it the alpha of the color is kept as it is. */
    alpha?: boolean
    /** The fields shown: one of hex (the default, the board's), or one of each channel of RGB or HSL. */
    format?: "hex" | "rgb" | "hsl"
    /** The fields a person switches between with a button before them, in order, starting at `ColorPicker::format` where it is among them. One or none: no button. */
    formats?: ("hex" | "rgb" | "hsl") | ("hex" | "rgb" | "hsl")[]
    /** A swatch of `color` after those it has: a press of it makes the color it. */
    swatch?: string
    /** Swatches after those it has, in a row between the rails and the fields. */
    swatches?: string | string[]
    /** What the picker is called, to what reads the tree: a group of its sliders and fields. */
    label?: string
    /** Whether it takes no input: dimmed, and nothing in it is pressed, dragged or typed in. */
    disabled?: boolean
    /** Whether it is drawn without its panel: the room inside it is kept, its fill, edge, corners and shadow are not. What a popover that holds it has. */
    bare?: boolean
    /** The word for saturation in what the area says to tooling. "Saturation". */
    saturationLabel?: string
    /** The word for brightness in what the area says to tooling. "Brightness". */
    brightnessLabel?: string
    /** The name of the rail of hue. "Hue". */
    hueLabel?: string
    /** The name of the rail of alpha. "Alpha". */
    alphaLabel?: string
    /** The name of the button that switches the fields. "Format". */
    formatLabel?: string
    /** Called with the color each time a person changes it: as a thumb moves, as a key steps, as a swatch is pressed, as a field is committed. Not called for what is so already, nor when the app sets the color. Each call adds a handler. */
    onChange?: (value0: string) => any
    /** Called with the color when a change is over, where it is another than it was as the change began: a drag let go, a key's step, a swatch's press, a field committed. Each call adds a handler. */
    onChangeEnd?: (value0: string) => any
    /** Puts the picker in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this picker over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the panel. The area is `{id}-area`, the rails `{id}-hue` and `{id}-alpha`, the hex field `{id}-hex`, the swatches `{id}-swatch-0` and on, the button of the fields `{id}-format`. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const ColorPicker: (props: ColorPickerProps) => LurqElement

  /** lurq::ui's ColorSwatch, built from its own setters. */
  export interface ColorSwatchProps extends Omit<Modifiers, "size" | "disabled" | "onClick" | "id" | "focusable"> {
    /** What `ColorSwatch` needs: its `color`. */
    color?: string
    /** What the swatch is called, to what reads the tree: "Brand blue". Its color's hex where it is not given. */
    label?: string
    /** A `ColorSwatchSize`: `Sm` 20, `Md` 24 (the default), `Lg` 32. Or a size the theme's recipe names. */
    size?: string
    /** A square with the small radius (the default) or a circle. */
    shape?: "square" | "round"
    /** Whether it is the one chosen: a ring of 2 in the foreground around it. */
    selected?: boolean
    /** Whether it takes no input: dimmed, and not pressed. */
    disabled?: boolean
    /** Called with the event of a press, or of Enter or Space while it has the focus: the swatch is then a button. Each call adds a handler. */
    onClick?: (event: MouseEvent) => void
    /** Puts the swatch in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this swatch over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the swatch's node. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const ColorSwatch: (props: ColorSwatchProps) => LurqElement

  /** lurq::ui's CommandBarCommand, built from its own setters. */
  export interface CommandBarCommandProps extends Omit<Modifiers, "disabled" | "id"> {
    /** What `CommandBarCommand` needs: its `label`. */
    label?: string
    /** Its icon, by its name in the theme's set. */
    icon?: string
    /** Whether its icon stands over its label, in a command as high as two small ones: what a person reaches for first in a group. */
    large?: boolean
    /** Whether it is on: with it the command is a toggle, picked out while on, and a press tells `on_change` the other value. */
    on?: boolean
    /** Whether it cannot be run. */
    disabled?: boolean
    /** What running it does, by a press, the keyboard or its item in the menu, after the handlers it has. */
    onSelect?: () => any
    /** Called for a toggle (`on`) a person presses, with the value it is to have: after `on_select`'s handlers. */
    onChange?: (value0: boolean) => any
    /** Puts the command in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this command over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the command: its item in the menu has it with `-item` after it. */
    id?: string
    children?: string | number | (string | number)[]
  }
  export const CommandBarCommand: (props: CommandBarCommandProps) => LurqElement

  /** lurq::ui's CommandPalette, built from its own setters. */
  export interface CommandPaletteProps extends Omit<Modifiers, "placeholder" | "id"> {
    /** What `CommandPalette` needs: its `open`. */
    open?: boolean | Signal<boolean>
    /** What the input says while nothing is typed. "Type a command or search" by default. */
    placeholder?: string
    /** A command with no group, after what the palette holds already. */
    item?: CommandItemOptions
    /** Commands with no group, in order, after what the palette holds already. */
    items?: CommandItemOptions | CommandItemOptions[]
    /** A group of commands under `label`, what they are about: "Suggestions", "Pages", "Settings". A group with no command shown for what is typed is not shown. */
    group?: [string, CommandItemOptions | CommandItemOptions[]]
    /** Which commands are shown while something is typed, in place of the palette's own filter (`matches_every_word`): a fuzzy match, or every command for an app that fetches its own (`Self::on_query`). */
    filter?: (value0: { label?: string; detail?: string; shortcut?: string; keywords?: string | string[]; disabled?: boolean; id?: string }, value1: string) => any
    /** Called with what the input will hold, each time it is edited: an app that fetches its commands asks for those of the new text, and gives the palette what it found. A second handler is called after the first. */
    onQuery?: (value0: string) => any
    /** The app's own signal for what is typed, in place of the palette's: to read it, or to open the palette with something typed already. */
    query?: string | Signal<string>
    /** Whether more commands are on their way: the list ends with a spinner while they are. */
    loading?: boolean
    /** What the list says when nothing is found for what is typed. "No results" by default. */
    emptyText?: string
    /** What the list says beside its spinner while more commands are on their way. "Loading…" by default. */
    loadingText?: string
    /** Whether the palette ends with a row of the keys that work in it: the arrows, Enter and Escape. */
    keyHints?: boolean
    /** The palette's name to what reads the tree: "Commands", "Go to page". What its input says otherwise. */
    label?: string
    /** Called when a person closes the palette other than by running a command: Escape on an empty input, a press on the veil. Not when the app sets its signal. A second handler is called after the first. */
    onDismiss?: () => any
    /** Whether Escape on an empty input closes the palette. On by default; off, Escape only clears what is typed. */
    dismissOnEscape?: boolean
    /** Whether a press on the veil closes the palette. On by default. */
    dismissOnVeil?: boolean
    /** Draws the panel where the palette is declared, open or not, without the veil and without taking the window: for a gallery or a test. It still filters, highlights and runs what is chosen. */
    inline?: boolean
    /** Puts the palette in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this palette over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the panel. */
    id?: string
  }
  export const CommandPalette: (props: CommandPaletteProps) => LurqElement

  /** lurq::ui's ContextMenu, built from its own setters. */
  export interface ContextMenuProps extends Omit<Modifiers, "offset" | "disabled" | "id" | "focusable"> {
    /** What `ContextMenu` needs: its `open`. */
    open?: boolean | Signal<boolean>
    /** What `ContextMenu` needs: its `target`. */
    target?: Child
    /** A command, after what the menu holds already. */
    item?: MenuItemOptions
    /** Commands, in order, after what the menu holds already. */
    items?: MenuItemOptions | MenuItemOptions[]
    /** A line that ends one group of items and starts the next. */
    separator?: boolean
    /** A heading over the items after it, which says what they are about. */
    heading?: string
    /** The menu's name to what reads the tree: what it is the menu of, "report.pdf". */
    label?: string
    /** Draws the panel in place of the element, open or not, and not over the window: for a gallery or a test. Choosing an item still calls its handler and sets the open signal to `false`. */
    inline?: boolean
    /** Called when a person closes the menu other than by choosing: Escape, a press outside it, or Tab. Not when the app sets its signal. A second handler is called after the first. */
    onDismiss?: () => any
    /** Whether Escape closes the menu. On by default. */
    dismissOnEscape?: boolean
    /** Whether a press outside the menu closes it. On by default. */
    dismissOnOutsidePress?: boolean
    /** How far the menu's corner is from the point it was asked for, down and toward the end, or how far it is under its element when the keyboard asked for it. */
    offset?: Length
    /** What the menu does where the window has no room for it down or toward the end from the point: the engine's `CollisionStrategy`, which opens it up or back by default. */
    collision?: "none" | "clamp" | "flip" | "flipThenClamp"
    /** Whether the commands are in one row, as the board's edit menu over selected text has them: Cut, Copy, Paste, Select All. The board's items there are labels alone; a separator is a line down the row, and a label of a group is left out. Left and Right move the focus between them. */
    bar?: boolean
    /** Whether the element has no context menu now: it is as it would be without one. */
    disabled?: boolean
    /** Puts the context menu in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this context menu over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the panel. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const ContextMenu: (props: ContextMenuProps) => LurqElement

  /** lurq::ui's DataList, built from its own setters. */
  export interface DataListProps extends Omit<Modifiers, "align" | "id"> {
    /** An item: `term`, and what the app puts as its value (a badge, a link, a row of tags). */
    item?: [string, Child]
    /** Items of `(term, value)`, each as `item` adds it. */
    items?: ([string, Child]) | ([string, Child])[]
    /** An item whose value is a text, in the value's type. */
    text?: [string, string]
    /** Items whose values are texts, each as `text` adds it. */
    texts?: ([string, string]) | ([string, string])[]
    /** Which way each term stands to its value: beside it (`Horizontal`, unless told otherwise), or over it (`Vertical`), for a narrow column. */
    orientation?: "horizontal" | "vertical"
    /** How a term and its value stand to each other across, side by side: `Center` (unless told), the term centered on its value's height; or `Start`, the term at the top of its value, where values wrap onto several lines or are elements of several lines. */
    align?: "start" | "center" | "end" | "stretch"
    /** What the list is called, to what reads the tree. It draws nothing. */
    label?: string
    /** Puts the list in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this list over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the list's root. */
    id?: string
  }
  export const DataList: (props: DataListProps) => LurqElement

  /** lurq::ui's DatePicker, built from its own setters. */
  export interface DatePickerProps extends Omit<Modifiers, "focusable"> {
    /** What `DatePicker` needs: its `value`. */
    value?: (string | null) | Signal<string | null>
    /** The other end of a range this picker's date is one end of, which its calendar marks while a person chooses this end: the date of the range's other picker. See `Calendar::other_end`. */
    otherEnd?: string | null
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const DatePicker: (props: DatePickerProps) => LurqElement

  /** lurq::ui's DateRangePicker, built from its own setters. */
  export interface DateRangePickerProps extends Omit<Modifiers, "focusable"> {
    /** What `DateRangePicker` needs: its `value`. */
    value?: ([string, string] | null) | Signal<[string, string] | null>
    /** How many months the calendar shows side by side: one as the design draws it, or two. */
    months?: number
    /** A range offered beside the calendar under `label`, after those offered already: "Last 7 days", "This month". */
    preset?: [string, [string, string]]
    /** Ranges offered beside the calendar, each under its label, after those offered already. */
    presets?: ([string, [string, string]]) | ([string, [string, string]])[]
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const DateRangePicker: (props: DateRangePickerProps) => LurqElement

  /** lurq::ui's Dialog, built from its own setters. */
  export interface DialogProps extends Omit<Modifiers, "size" | "width" | "id"> {
    /** What `Dialog` needs: its `open`. */
    open?: boolean | Signal<boolean>
    /** What the dialog asks or says: "Delete workspace?". It is also what the dialog is called to tooling that reads the tree. */
    title?: string
    /** More of it, under the title, in the muted color. */
    description?: string
    /** An icon before the title, in its well (the part `mark`), by its name in the theme's set: what the dialog is about, a warning, a deletion. */
    icon?: string
    /** An element of the app's before the title, in the well in place of the icon: a tile of its own, an avatar. */
    media?: Child
    /** Puts the mark on the title's row alone, level with the title, and the description under both, as wide as the header: a short title by its icon over a longer text. Off unless told: the mark stands beside the title and the description together. State `MarkWithTitle` while it is on and the dialog has a mark. */
    markWithTitle?: boolean
    /** Quiet words at the start of the footer, the buttons at its end: why the action cannot be taken yet, what a key does. An empty text is none. */
    note?: string
    /** An icon before the note's words, by its name in the theme's set. */
    noteIcon?: string
    /** A key cap and the words of what the key does, in the note after its words and what was added before: "Enter" and "Delete", "Esc" and "cancels". `keys` is written as `Kbd::shortcut` writes it, for the platform the app runs on ("Mod+Enter"); the words are in the note's type. A note of keys alone is a note, with no words of its own. An empty `words` is the key cap alone. */
    noteKey?: [string, string]
    /** A key cap that says `cap`, the app's own word for the key as it is written ("Enter", "Введення"), in place of the platform's name or glyph, and the words of what the key does after it, as `note_key` puts them. An empty `words` is the key cap alone. */
    noteKeyWorded?: [string, string]
    /** An element of the app's in the note, after its words and what was added before: a link, a mark of its own, a reason. It gives way where the note is short, down to nothing, so that a text in it wraps on to the next lines, and it is never wider than the note. */
    noteChild?: Child
    /** How much of the top of the window the veil leaves to what is under it, in logical pixels, over the title bar of a `WindowChrome`, which it leaves without being told: a bar the app draws itself. What is under that band takes the pointer as while no dialog is open (the bar's buttons, its drag), and the panel stands in the middle of the rest. Keys are the dialog's wherever the band is. 0 unless told. */
    insetTop?: number
    /** Called when Enter is pressed while the dialog is open: its main action, which the app runs (and closes the dialog after, where it should). Not where the focus is on something Enter does a thing of its own with (a button, which Enter presses, a link, a select, a text input of several lines), nor for an Enter an input method composes, nor with Ctrl, Alt or Cmd held. A second handler is called after the first. */
    onConfirm?: () => any
    /** Where the focus goes as the dialog opens: to the control marked `autofocus`, else its first stop of Tab, by default; or to the panel itself (`DialogFocus::Panel`), so that Enter confirms and no control is pressed by it. As the dialog closes the focus goes back to what had it, either way. */
    initialFocus?: "firstControl" | "panel"
    /** Adds elements to the body. */
    children?: Child | Child[]
    /** Adds an element to the footer, after those already there: the footer is a row at the end of the dialog, its least action first and its main one last. The app puts `Button`s there. */
    footer?: Child
    /** A `DialogSize`, or a size the theme's recipe names. */
    size?: string
    /** A width of its own over its size's: logical pixels, or any `Length`. A dialog is never wider than the window. */
    width?: Length
    /** Whether the dialog is laid out for a body that scrolls: a header and a footer of their own heights, each set off by a line, with the body between them. For terms, a long form, a list. Any dialog is as high as its content while that fits in the window, and its body gives way and scrolls when it does not. */
    scrollable?: boolean
    /** Whether the header has a button that closes the dialog, at its end. */
    closeButton?: boolean
    /** What the close button is called to tooling that reads the tree: "Close" when not given. */
    closeLabel?: string
    /** Whether a press on the veil closes the dialog. On by default; off for a dialog that has to be answered. */
    dismissOnVeil?: boolean
    /** Whether Escape closes the dialog. On by default. */
    dismissOnEscape?: boolean
    /** What runs when the dialog is dismissed, after its signal is set to `false`: by a press on the veil, by its close button, or by Escape, wherever the focus is. A button of the app's that closes it, or the app setting the signal, does not run it. A second handler runs after the first. */
    onDismiss?: () => any
    /** Whether the dialog asks something that has to be answered before anything else: an `alertdialog`, and not a `dialog`, to tooling that reads the tree. */
    alert?: boolean
    /** What the dialog is called to tooling that reads the tree, over its title: for one whose title is drawn by what it holds and not given to `Dialog::title`. */
    label?: string
    /** What the dialog is described by to tooling that reads the tree: the message under its title. */
    described?: string
    /** Draws the panel where the dialog is declared, whether or not it is open, without the veil and without taking the window: for a gallery, a screenshot, a test. */
    inline?: boolean
    /** Puts the dialog in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this dialog over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the panel. */
    id?: string
  }
  export const Dialog: (props: DialogProps) => LurqElement

  /** lurq::ui's DockLayout, built from its own setters. */
  export interface DockLayoutProps extends Omit<Modifiers, "id" | "focusable"> {
    /** What `DockLayout` needs: its `state`. */
    state?: DockStateOptions | Signal<DockStateOptions>
    /** What `DockLayout` needs: its `panels`. */
    panels?: DockPanelOptions | DockPanelOptions[]
    /** A panel, after those it has. */
    panel?: DockPanelOptions
    /** Called with the new arrangement when a person changes it: after the signal is set. Not when the app sets it. Each call adds. */
    onChange?: (value0: string) => any
    /** Called with the id of a panel let go outside the window: the app may open it in a window of its own. The layout changes nothing by itself. Each call adds. */
    onDetach?: (value0: string) => any
    /** What the area of documents shows while no document is in it. */
    empty?: Child
    /** What the layout is called to tooling: "Dock layout" unless told. */
    label?: string
    /** The name of the button and the item that maximize a group: "Maximize". */
    maximizeLabel?: string
    /** The name of the button and the item that give a maximized group its place back: "Restore". */
    restoreLabel?: string
    /** The name of a panel's close control and its menu's item: "Close". */
    closeLabel?: string
    /** The name of a panel header's button that opens its menu: "More". */
    moreLabel?: string
    /** The menu's item that floats a panel: "Float". */
    floatLabel?: string
    /** The menu's item that hides a panel into a strip: "Hide". */
    hideLabel?: string
    /** The button and the item that put a hidden panel back in its group: "Put back". */
    putBackLabel?: string
    /** The menu's item that docks a panel along the left edge: "Move to the left". */
    moveLeftLabel?: string
    /** The menu's item that docks a panel along the right edge: "Move to the right". */
    moveRightLabel?: string
    /** The menu's item that docks a panel along the top: "Move to the top". */
    moveTopLabel?: string
    /** The menu's item that docks a panel along the bottom: "Move to the bottom". */
    moveBottomLabel?: string
    /** What a strip of hidden panels is called to tooling: "Hidden panels". */
    stripLabel?: string
    /** Styles one part of the layout over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the layout's root; its parts are found by ids after it: `{id}-tab-{panel}`, `{id}-group-{panel}` (a group by the first of its panels, and `{id}-body-{panel}` its body, which F6 focuses), `{id}-strip-{panel}`, `{id}-flyout-{panel}`, `{id}-float-{panel}` (a floating group by its first panel), `{id}-maximize-{panel}`, `{id}-close-{panel}`, and `{id}-split-{path}` a split, by the indices from the root (`root` for the root), whose dividers are `{id}-split-{path}-divider-{n}`. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const DockLayout: (props: DockLayoutProps) => LurqElement

  /** lurq::ui's Tabs, built from its own setters. */
  export interface TabsProps extends Omit<Modifiers, "disabled" | "id" | "focusable"> {
    /** What `Tabs` needs: its `value`. */
    value?: (string | number | boolean | null) | Signal<string | number | boolean | null>
    /** What `Tabs` needs: its `tabs`. */
    tabs?: TabOptions | TabOptions[]
    /** Called when a person selects a tab other than the selected one, by a press, the arrow keys or the menu of the overflowing form, with its value: after the signal is set where the tabs are bound. A value the app sets is told to none of them, and so is a press of the selected tab, unless the tabs reselect. A second handler is called after the first. */
    onChange?: (value0: string | number | boolean | null) => any
    /** A `TabsVariant`, or a variant the theme's recipe names. */
    variant?: string
    /** Which way the list runs: along the top, or down the start side with the panel beside it. */
    orientation?: "horizontal" | "vertical"
    /** Whether no tab can be selected. */
    disabled?: boolean
    /** Whether the arrow keys move the focus alone, and Enter or Space selects the tab it is on: for panels that are slow to build. Otherwise the selection follows the focus. */
    manual?: boolean
    /** Whether Tab stops in the list; it does, once, unless told otherwise. `false` is a list the pointer and the app's own shortcuts reach: Tab passes its tabs and its More button by, and a press of one leaves the focus where it was. A tab the app focuses is pressed by Enter and Space and its arrow keys move along the list as before, and the tabs are the same to what reads the tree. The panel is a stop of Tab as before. */
    tabStop?: boolean
    /** What the list is called, to what reads the tree: "Settings". */
    label?: string
    /** Draws a list that runs along the top as the overflowing form whether or not it fits: the list scrolls between two scroll buttons, and a More button at its end opens a menu of every tab. Tabs put in the tree with `mount` keep where the list is scrolled and whether the menu is open, and take this form themselves while their list has no room, scrolled to the selected tab; converted into an element on their own they are its still form, whose menu does not open. A list that runs down scrolls with what holds it, and takes no notice of this. */
    overflow?: boolean
    /** Quiet words at the end of the list's line, after the tabs: why a tab cannot be opened, when the list was read. They give way first where the line is short, and end in an ellipsis. In the default form they stand in the rail after the tabs; in the overflowing form at the end of the list that scrolls. An empty text is none. */
    note?: string
    /** An element of the app's at the end of the list's line, after the tabs and the note: a button that acts on the page, a count of the app's. It is no tab: the arrow keys of the list do not move to it, and it is a stop of Tab of its own where it takes the focus. A second takes the place of the first. */
    end?: Child
    /** Whether each tab's label keeps the room it takes in the selected tab's style, a heavier weight, selected or not, so that selecting another tab moves none after it, as a browser's tab bar keeps its tabs in place. Off unless told: a tab is as wide as its label is drawn. A list that gives way in a room too narrow for it (tabs built with nothing kept) keeps no room. */
    reserveSelectedWidth?: boolean
    /** Whether a press of the selected tab, and choosing it in the menu of the overflowing form, tells `on_change` its value again: a page whose selected tab is a place of its own, which a press opens again (back to the top of a list, out of a record opened from it). The signal of bound tabs is not set, its value being the same. Off unless told: a press of the selected tab tells nothing. The arrow keys never reselect, nor does an inert tab. */
    reselect?: boolean
    /** What the scroll button at the start of the overflowing list is called, to what reads the tree: "Scroll back". */
    scrollBackLabel?: string
    /** What the scroll button at the end of the overflowing list is called, to what reads the tree: "Scroll on". */
    scrollOnLabel?: string
    /** What the More button of the overflowing form says, and what it is called to what reads the tree. It says "More", and is called "More tabs", unless told otherwise. */
    moreLabel?: string
    /** Puts the tabs in a state the theme's recipe names, or takes them out. */
    state?: [string, boolean]
    /** Styles one part of these tabs over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the root: the list and the panel. In the overflowing form the scroll buttons have this id with `-back` and `-on` after it, and the More button with `-more`. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const Tabs: (props: TabsProps) => LurqElement

  /** lurq::ui's Drawer, built from its own setters. */
  export interface DrawerProps extends Omit<Modifiers, "width" | "height" | "id"> {
    /** What `Drawer` needs: its `open`. */
    open?: boolean | Signal<boolean>
    /** The side of the layout the drawer stands at. At the start or the end it opens with its width, at the top or the bottom with its height. */
    side?: "start" | "end" | "top" | "bottom"
    /** What the drawer is called to tooling that reads the tree: "Navigation". */
    label?: string
    /** Adds elements to the drawer. */
    children?: Child | Child[]
    /** A width of its own at the start or the end, over the board's 300: logical pixels, or any `Length`. */
    width?: Length
    /** A height of its own at the top or the bottom, over the height of what it holds: logical pixels, or any `Length`. */
    height?: Length
    /** Whether the drawer lies over the page with a veil, as a `Sheet` at its edge, rather than beside it: for a window too narrow to push the page aside. It then takes no room in the layout, Escape and a press on the veil close it, and it is a dialog to tooling. */
    overlay?: boolean
    /** Whether what the drawer holds scrolls where the drawer is too small for it. It does unless told otherwise; what does not is laid out at the panel's height, for what holds a scroll of its own with something that stays beside it: a sidebar with its header and its footer. */
    bodyScrolls?: boolean
    /** Whether a press on the veil of a drawer that lies over the page closes it. On by default. */
    dismissOnVeil?: boolean
    /** Whether Escape closes a drawer that lies over the page. On by default. */
    dismissOnEscape?: boolean
    /** What runs when a person closes a drawer that lies over the page, after its signal is set to `false`: by a press on the veil or by Escape, as `Sheet::on_dismiss` says. A drawer beside the page is closed by the app alone, and does not run it. A second handler runs after the first. */
    onDismiss?: () => any
    /** Draws a drawer that lies over the page as its panel where it is declared, whether or not it is open, without the veil and without taking the window: for a gallery, a screenshot, a test. A drawer beside the page is drawn where it is declared already. */
    inline?: boolean
    /** Puts the drawer in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this drawer over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the panel. */
    id?: string
  }
  export const Drawer: (props: DrawerProps) => LurqElement

  /** lurq::ui's DropZone, built from its own setters. */
  export interface DropZoneProps extends Omit<Modifiers, "maxSize" | "disabled" | "id" | "focusable"> {
    /** The files it takes: extensions (`"png"` or `".png"`) and kinds (`"image/*"`, `"video/*"`, `"audio/*"`, `"text/*"`, `"archive/*"`), in any case. A second call adds to them. Nothing accepted takes every file. */
    accept?: string | string[]
    /** Whether it takes more than one file at once: it does unless told. */
    multiple?: boolean
    /** The greatest size of a file it takes, in bytes. A file whose size is not known is taken. */
    maxSize?: number
    /** Where its dialog chooses the files from, in place of what it accepts: see `FileDialog::sources`. */
    sources?: ("files" | "photoLibrary" | "camera") | ("files" | "photoLibrary" | "camera")[]
    /** The most files it takes at once: those past it are refused as too many. */
    maxFiles?: number
    /** The icon over its words in place of the upload icon, or `None` for none. */
    icon?: string
    /** What it says, in place of "Drop files here". */
    title?: string
    /** What it says under its title, in place of "or click to browse": what it takes, say. */
    description?: string
    /** No words under its title. */
    noDescription?: boolean
    /** What it says while files it takes are dragged over it, in place of "Drop to add". */
    dropText?: string
    /** What it says while files it takes none of are dragged over it, in place of "These files can't be added". */
    rejectText?: string
    /** What it is called to what reads the tree, and the title of its dialog; its title where it has none. */
    label?: string
    /** Whether what it was given is wrong: its edge in the destructive color. */
    invalid?: boolean
    /** Whether it takes no files: no drop, no press, dimmed. */
    disabled?: boolean
    /** Called with the files it took from a drop or from its dialog, in their order. A second handler is called after the first. */
    onFiles?: (value0: ({ name?: string; size?: number; path?: string }) | ({ name?: string; size?: number; path?: string })[]) => any
    /** Called with the files of a drop or of its dialog it did not take, and why. A second handler is called after the first. */
    onReject?: (value0: ({ file?: { name?: string; size?: number; path?: string }; reason?: string }) | ({ file?: { name?: string; size?: number; path?: string }; reason?: string })[]) => any
    /** Puts the zone in a state the theme's recipe names, or takes it out: `DragOver` and `Rejected` draw a drag with none, for a gallery or a test. */
    state?: [string, boolean]
    /** Styles one part of this zone over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the zone's element. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const DropZone: (props: DropZoneProps) => LurqElement

  /** lurq::ui's Editable, built from its own setters. */
  export interface EditableProps extends Omit<Modifiers, "placeholder" | "disabled" | "id" | "focusable"> {
    /** What `Editable` needs: its `value`. */
    value?: string | Signal<string>
    /** Called with the new text when an edit that changed it is kept: by Enter, the button, or leaving the field. Bound, the signal is set first. Not when the app sets the signal, and not for an edit that changed nothing. */
    onChange?: (value0: string) => any
    /** Called when an edit is dropped: by Escape or the button. */
    onCancel?: () => any
    /** Whether it is being edited, in the app's signal: the app starts an edit by setting it, and it is set as a person starts one and as one ends. Without it a mounted editable keeps this itself. */
    editing?: boolean | Signal<boolean>
    /** Whether an editable that keeps this itself is being edited as it is first shown: a name just made. */
    defaultEditing?: boolean
    /** Called when a person starts an edit, with `true`, and when one ends, with `false`: after the signal is set, and after `on_change` or `on_cancel`. Not when the app sets the signal. */
    onEditingChange?: (value0: boolean) => any
    /** What the reading form shows while the text is empty, and the field while nothing is typed. */
    placeholder?: string
    /** What the text is, to what reads the tree: "Project name". It draws nothing. */
    label?: string
    /** Whether the editing form has the buttons that keep the edit and drop it: it has unless told. Without them Enter and Escape do. */
    actions?: boolean
    /** What stands at the end of the field while it is edited, over the end of its box: a key cap that says Enter keeps the name. The field's text keeps clear of the room the `End` part is wide, 40 unless a recipe says; what is wider is styled wider. Only what it holds takes the pointer. */
    end?: Child
    /** Whether leaving the field keeps what was typed: it does unless told, and then leaving drops it. */
    submitOnBlur?: boolean
    /** Whether what is typed is wrong: the field's edge says so. */
    invalid?: boolean
    /** Whether the text is read and cannot be edited. */
    readOnly?: boolean
    /** Whether it takes no input. */
    disabled?: boolean
    /** Whether the editable is as wide as what holds it: its text is cut where it is longer, and its field fills the room its buttons leave. */
    fullWidth?: boolean
    /** What the button that keeps the edit is called: "Save" by default. */
    confirmLabel?: string
    /** What the button that drops the edit is called: "Cancel" by default. */
    cancelLabel?: string
    /** Puts the editable in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this editable over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the reading form. The field has this id with `-field` after it, and the buttons `-confirm` and `-cancel`. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const Editable: (props: EditableProps) => LurqElement

  /** lurq::ui's EmptyState, built from its own setters. */
  export interface EmptyStateProps extends Omit<Modifiers, "size" | "width" | "height" | "id"> {
    /** What `EmptyState` needs: its `title`. */
    title?: string
    /** What it is called to what reads the tree, in place of its title. */
    label?: string
    /** Why it is empty, or what to do, under the title. */
    description?: string
    /** An icon over the title, in its well, by its name in the theme's set. */
    icon?: string
    /** An element of the app's over the title in place of the icon and its well: an illustration, a picture. */
    media?: Child
    /** Adds something to do under the text, after what is there: a button, a link. An empty state has one or two; the main one last. */
    action?: Child
    /** Adds each of `actions` under the text, as `action` does. */
    actions?: Child | Child[]
    /** An `EmptyStateSize`, or a size the theme's recipe names. */
    size?: string
    /** Whether it has an edge around it. The medium size has one unless told; the small and the large have none. */
    bordered?: boolean
    /** A width of its own in place of all of the room it is given. */
    width?: Length
    /** A height of its own, in which what it holds is centred: `Length::Fill` for all of the room a parent that stretches it gives. */
    height?: Length
    /** Puts it in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the root. */
    id?: string
    children?: string | number | (string | number)[]
  }
  export const EmptyState: (props: EmptyStateProps) => LurqElement

  /** lurq::ui's ErrorSummary, built from its own setters. */
  export interface ErrorSummaryProps extends Omit<Modifiers, "id"> {
    /** What `ErrorSummary` needs: its `errors`. */
    errors?: FieldErrorOptions | FieldErrorOptions[]
    /** Adds a line after the others. */
    error?: FieldErrorOptions
    /** The title in words of the app's own, in place of the count: in another language. */
    title?: string
    /** Whether the summary is as wide as what holds it, in place of the 400 the board gives it. */
    fullWidth?: boolean
    /** Puts the summary in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this summary over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the summary's root. */
    id?: string
  }
  export const ErrorSummary: (props: ErrorSummaryProps) => LurqElement

  /** lurq::ui's ExpandableTile, built from its own setters. */
  export interface ExpandableTileProps extends Omit<Modifiers, "disabled" | "id" | "focusable"> {
    /** What `ExpandableTile` needs: its `title`. */
    title?: string
    /** What `ExpandableTile` needs: its `detail`. */
    detail?: Child
    /** Adds elements the tile always shows. */
    children?: Child | Child[]
    /** Whether what it opens is shown. */
    open?: boolean
    /** Open while `open` is true, which a press of the tile turns. The handlers of `on_open_change` are told of a press after the signal is set; a value the app sets is told to none of them. */
    bind?: boolean | Signal<boolean>
    /** Whether the tile takes no input. */
    disabled?: boolean
    /** Whether the tile is as wide as what holds it, in place of the design's 260. */
    fullWidth?: boolean
    /** The icon of the chevron, by its name in the theme's set, in place of `chevron-down`; or none, `icon(None)`, and the header has no chevron. */
    icon?: string
    /** The icon of the chevron while the tile is open, in place of `chevron-up`, or of its `icon` where it was given one; or none, `open_icon(None)`. */
    openIcon?: string
    /** What the tile is called to what reads the tree, in place of its title. */
    label?: string
    /** Puts the tile in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Called on a press of the tile, with what it is to be: open if it was closed. A second handler is called after the first. */
    onOpenChange?: (value0: boolean) => any
    /** Styles one part of this tile over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the tile: what is pressed. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const ExpandableTile: (props: ExpandableTileProps) => LurqElement

  /** lurq::ui's Fab, built from its own setters. */
  export interface FabProps extends Omit<Modifiers, "disabled" | "onClick" | "id" | "focusable"> {
    /** What `Fab` needs: its `label`. */
    label?: string
    /** What `Fab` needs: its `icon`. */
    icon?: string
    /** A `ButtonVariant`, or a variant the theme's recipe for a button names. */
    variant?: string
    /** Whether the button shows its label beside its icon. */
    extended?: boolean
    /** Its `disabled`. */
    disabled?: boolean
    /** Whether what the button started is under way: see `Button::loading`. */
    loading?: boolean
    /** Called on a click, and on Enter and Space while the button is focused. */
    onClick?: (event: MouseEvent) => void
    /** Puts the button in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this button over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** Its `id`. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
    children?: string | number | (string | number)[]
  }
  export const Fab: (props: FabProps) => LurqElement

  /** lurq::ui's FadingText, built from its own setters. */
  export interface FadingTextProps extends Omit<Modifiers, "id"> {
    /** What `FadingText` needs: its `text`. */
    text?: string
    /** Puts the text in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this text over what the theme gives it: the type and the color of its words. */
    style?: [string, PartStyleOptions]
    /** Its `id`. */
    id?: string
    children?: string | number | (string | number)[]
  }
  export const FadingText: (props: FadingTextProps) => LurqElement

  /** lurq::ui's Fieldset, built from its own setters. */
  export interface FieldsetProps extends Omit<Modifiers, "disabled" | "id"> {
    /** What `Fieldset` needs: its `legend`. */
    legend?: string
    /** A `FieldsetVariant`, or a variant the theme's recipe names: `GroupBox` is a small legend over a box of what it holds. */
    variant?: string
    /** More of what the fields are, under the legend, in the muted color. */
    description?: string
    /** Adds elements under those already there. */
    children?: Child | Child[]
    /** Whether the fieldset takes no input: no control in it is pressed, focused or typed in, and it is dimmed. */
    disabled?: boolean
    /** Whether the fieldset is as wide as what holds it, in place of the 400 the board gives it (250 as a group box). */
    fullWidth?: boolean
    /** Puts the fieldset in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this fieldset over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the fieldset's root. */
    id?: string
  }
  export const Fieldset: (props: FieldsetProps) => LurqElement

  /** lurq::ui's FileUpload, built from its own setters. */
  export interface FileUploadProps extends Omit<Modifiers, "maxSize" | "disabled" | "id" | "focusable"> {
    /** What `FileUpload` needs: its `files`. */
    files?: (UploadFileOptions | UploadFileOptions[]) | Signal<UploadFileOptions | UploadFileOptions[]>
    /** The files it takes: as a drop zone's `accept`. */
    accept?: string | string[]
    /** Whether it takes more than one file: it does unless told. */
    multiple?: boolean
    /** The greatest size of a file it takes, in bytes. */
    maxSize?: number
    /** Where its dialog chooses the files from, in place of what it accepts: see `FileDialog::sources`. */
    sources?: ("files" | "photoLibrary" | "camera") | ("files" | "photoLibrary" | "camera")[]
    /** The most files its list holds: what would be past it is refused as too many. */
    maxFiles?: number
    /** Whether files are given by a drop zone over the list, in place of the button. */
    zone?: boolean
    /** The zone's title, where it has a zone, in place of "Drop files here". */
    title?: string
    /** The zone's description, where it has a zone, in place of "or click to browse". */
    description?: string
    /** What the button says, in place of "Choose files". */
    chooseLabel?: string
    /** What a file's remove control is called before its name, in place of "Remove". */
    removeLabel?: string
    /** What a failed file's retry control is called before its name, in place of "Retry". */
    retryLabel?: string
    /** How a file's size is said, in place of "4 KB", "1.2 MB". */
    sizeText?: (value0: number) => any
    /** What it is called to what reads the tree, and the title of its dialog. */
    label?: string
    /** Whether what was given is wrong: the button's or the zone's edge in the destructive color. */
    invalid?: boolean
    /** Whether it takes no files, and no file is removed or sent again. */
    disabled?: boolean
    /** Called with the whole new list when a person gives or removes files; bound, after the signal is set. A second handler is called after the first. */
    onChange?: (value0: ({ id?: string; file?: { name?: string; size?: number; path?: string }; state?: string; progress?: number; error?: string }) | ({ id?: string; file?: { name?: string; size?: number; path?: string }; state?: string; progress?: number; error?: string })[]) => any
    /** Called with the files given, after the list: those to send. A second handler is called after the first. */
    onFiles?: (value0: ({ name?: string; size?: number; path?: string }) | ({ name?: string; size?: number; path?: string })[]) => any
    /** Called with the files it refused, and why. A second handler is called after the first. */
    onReject?: (value0: ({ file?: { name?: string; size?: number; path?: string }; reason?: string }) | ({ file?: { name?: string; size?: number; path?: string }; reason?: string })[]) => any
    /** Called with a file a person removed from the list, after the list: one being sent is to be stopped. A second handler is called after the first. */
    onRemove?: (value0: { id?: string; file?: { name?: string; size?: number; path?: string }; state?: string; progress?: number; error?: string }) => any
    /** Called with a failed file a person asked to send again; the app sets it uploading. A second handler is called after the first. */
    onRetry?: (value0: { id?: string; file?: { name?: string; size?: number; path?: string }; state?: string; progress?: number; error?: string }) => any
    /** Puts the upload in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this upload over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the upload's element. Its button or zone has the id `<id>-trigger`, each file `<id>-<file's id>`. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const FileUpload: (props: FileUploadProps) => LurqElement

  /** lurq::ui's FindBar, built from its own setters. */
  export interface FindBarProps extends Omit<Modifiers, "disabled" | "placeholder" | "id" | "focusable"> {
    /** What `FindBar` needs: its `query`. */
    query?: string | Signal<string>
    /** Called after each edit of the field, with what it holds then: where the app finds it again. */
    onQuery?: (value0: string) => any
    /** What going to the next match does: Enter in the field, F3, the down arrow. */
    onNext?: () => any
    /** What going to the match before does: Shift+Enter in the field, Shift+F3, the up arrow. */
    onPrevious?: () => any
    /** How many matches there are, and which of them is current, counted from 1 (0 where none is): the bar says "3 of 12", or "No results" for none. Without it the bar says nothing of the count. */
    matches?: [number, number]
    /** What the bar says of the count, in place of "3 of 12" and "No results": told the current match and how many there are. */
    countText?: (value0: number, value1: number) => any
    /** Whether the search matches the case of what is typed, bound to the app's signal: with it the bar has the option "Aa" in its field. */
    matchCase?: boolean | Signal<boolean>
    /** Whether the search matches the case, held by the app: each press tells `on_change` the other value. */
    matchCaseControlled?: [boolean, (value0: boolean) => any]
    /** Called when a person turns matching the case on or off, after the signal is set. */
    onMatchCaseChange?: (value0: boolean) => any
    /** Whether the search matches whole words only, bound to the app's signal: with it the bar has the option "ab" in its field. */
    wholeWord?: boolean | Signal<boolean>
    /** Whether the search matches whole words only, held by the app. */
    wholeWordControlled?: [boolean, (value0: boolean) => any]
    /** Called when a person turns matching whole words on or off, after the signal is set. */
    onWholeWordChange?: (value0: boolean) => any
    /** Whether what is typed is a regular expression, bound to the app's signal: with it the bar has the option ".*" in its field. */
    regex?: boolean | Signal<boolean>
    /** Whether what is typed is a regular expression, held by the app. */
    regexControlled?: [boolean, (value0: boolean) => any]
    /** Called when a person turns the regular expression on or off, after the signal is set. */
    onRegexChange?: (value0: boolean) => any
    /** What the matches are replaced with: with it the bar has the replace row under its field, with the buttons that replace the current match and all of them. */
    replace?: string | Signal<string>
    /** Whether the replace row is shown, bound to the app's signal: with it the bar has the chevron before its field that shows the row and hides it. Without it the row is always shown where there is a replace text. */
    replaceOpen?: boolean | Signal<boolean>
    /** What replacing the current match does, with the replace text: its button, and Enter in the replace field. */
    onReplace?: (value0: string) => any
    /** What replacing every match does, with the replace text. */
    onReplaceAll?: (value0: string) => any
    /** Whether the bar is open, bound to the app's signal, which Escape and the close button set to false. Without it the bar is always shown. */
    open?: boolean | Signal<boolean>
    /** Called when a person dismisses the bar, by Escape or its close button: after the signal is set. */
    onDismiss?: () => any
    /** Called with false when a person closes the bar, after `on_dismiss`. */
    onOpenChange?: (value0: boolean) => any
    /** Where the focus goes when the bar closes with the focus in it: the view it searched. Without it the focus leaves with the bar. A bar does this where it is mounted (`mount`). */
    returnFocus?: ElementRef
    /** Whether the bar's controls take no input. */
    disabled?: boolean
    /** What the bar and its field are called to what reads the tree: "Find" by default. */
    label?: string
    /** What the field shows while it is empty: "Find" by default. */
    placeholder?: string
    /** What the replace field shows while it is empty, and what it is called: "Replace" by default. */
    replacePlaceholder?: string
    /** What the button to the match before is called: "Previous match" by default. */
    previousLabel?: string
    /** What the button to the next match is called: "Next match" by default. */
    nextLabel?: string
    /** What the close button is called: "Close" by default. */
    closeLabel?: string
    /** What the option that matches the case is called: "Match case" by default. */
    matchCaseLabel?: string
    /** What the option that matches whole words is called: "Match whole word" by default. */
    wholeWordLabel?: string
    /** What the option of a regular expression is called: "Use regular expression" by default. */
    regexLabel?: string
    /** What the option that matches the case shows: "Aa" by default. */
    matchCaseText?: string
    /** What the option that matches whole words shows: "ab" by default. */
    wholeWordText?: string
    /** What the option of a regular expression shows: ".*" by default. */
    regexText?: string
    /** What the button that opens the menu of the options is called, where the field has no room for them in it: "Search options" by default. */
    optionsLabel?: string
    /** What the button that replaces the current match is called: "Replace" by default. */
    replaceLabel?: string
    /** What the button that replaces every match is called: "Replace all" by default. */
    replaceAllLabel?: string
    /** What the chevron that shows the replace row is called: "Toggle replace" by default. */
    toggleReplaceLabel?: string
    /** Styles one part of this bar over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** Puts the bar in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** The id of the bar. Its field has this id with `-field` after it; its buttons `-previous`, `-next`, `-close`, `-toggle-replace`, `-replace` and `-replace-all`; its options `-match-case`, `-whole-word` and `-regex`; the replace field `-replace-field`. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const FindBar: (props: FindBarProps) => LurqElement

  /** lurq::ui's FloatingPanel, built from its own setters. */
  export interface FloatingPanelProps extends Omit<Modifiers, "size" | "minSize" | "id"> {
    /** What `FloatingPanel` needs: its `title`. */
    title?: string
    /** Free content of the panel, in order, after what it holds. */
    children?: Child | Child[]
    /** An element of the app's between the grip and the title: an icon, a swatch. */
    media?: Child
    /** A button of the title bar, after those it has and before its own: its icon, what it is called to tooling, and what a press runs. */
    button?: [string, string, () => any]
    /** The menu the "more" button of its title bar opens: whether it is open is the app's, and `items` makes its items each time the panel is drawn. */
    menu?: [boolean | Signal<boolean>, () => any]
    /** Whether it shows what it holds (`true`) or its title bar alone: the app's signal, which its collapse button turns. Without one the panel keeps its own. */
    open?: boolean | Signal<boolean>
    /** Whether it is open as it first shows, where the app gives no signal: it is unless told. */
    defaultOpen?: boolean
    /** Called with whether it is open when its collapse button turns it. Not when the app sets the signal. A second handler is called after the first. */
    onOpenChange?: (value0: boolean) => any
    /** Called with whether it is the active panel, its title in the foreground, when that changes by what a person does: a press in it, or the focus coming into it, makes it active; a press outside it (on the content it floats over, on another panel) or the focus going to something outside it makes it not. A panel starts not active. Not when the app sets the active panel of a `FloatingPanels`. A second handler is called after the first. */
    onActiveChange?: (value0: boolean) => any
    /** Whether its title bar has the button that collapses it to its title bar: it has unless told. */
    collapsible?: boolean
    /** Called when a person closes it: its close button, or Escape in it. The app takes it away. A second handler is called after the first. */
    onDismiss?: () => any
    /** Whether its title bar has a close button where it has `on_dismiss`: it has unless told. */
    closeButton?: boolean
    /** Whether Escape anywhere in it closes it, where it has `on_dismiss`: it does unless told. */
    dismissOnEscape?: boolean
    /** Its place in the room it floats in, from its top start: the app's signal, which a drag and the keys set. Without one the panel keeps its own, 16 in from the top start unless `FloatingPanel::default_position` says. */
    position?: ([number, number]) | Signal<[number, number]>
    /** Its place, the app's to hold: `on_position_change` is told where a drag and the keys move it, and it stands where the app says next. */
    positionControlled?: [[number, number], (value0: [number, number]) => any]
    /** Where it first stands, where the app gives no place of its own. */
    defaultPosition?: [number, number]
    /** Called with its new place when a person moves it. Not when the app sets the signal. A second handler is called after the first. */
    onPositionChange?: (value0: [number, number]) => any
    /** Its size: the app's signal, which a person resizing it sets. `None` is the board's width of 240 and the height of what it holds; a size of its own makes what it holds scroll in it. Without a signal the panel keeps its own. */
    size?: ([number, number] | null) | Signal<[number, number] | null>
    /** Its size, the app's to hold: `on_size_change` is told the size a person resizes it to, and it has the size the app says next. */
    sizeControlled?: [[number, number] | null, (value0: [number, number]) => any]
    /** The size it first has, where the app gives none of its own. */
    defaultSize?: [number, number]
    /** Called with its new size when a person resizes it. Not when the app sets the signal. A second handler is called after the first. */
    onSizeChange?: (value0: [number, number]) => any
    /** The least size a person resizes it to: 160 by 80 unless told. */
    minSize?: [number, number]
    /** Whether its edges and its corner resize it: they do unless told. */
    resizable?: boolean
    /** What it is called to tooling: its title unless told. */
    label?: string
    /** What its grip, which moves it, is called to tooling: "Move" unless told. */
    moveLabel?: string
    /** What its corner grip, which resizes it, is called to tooling: "Resize" unless told. */
    resizeLabel?: string
    /** What its collapse button is called to tooling, open or not: "Collapse" unless told. Whether it is open the button says on its own. */
    collapseLabel?: string
    /** What its "more" button is called to tooling: "More" unless told. */
    moreLabel?: string
    /** What its close button is called to tooling: "Close" unless told. */
    closeLabel?: string
    /** Puts it in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of it over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the panel. Its grip is `{id}-grip`, its corner grip `{id}-resize`, its collapse button `{id}-collapse` and its close button `{id}-close`. */
    id?: string
  }
  export const FloatingPanel: (props: FloatingPanelProps) => LurqElement

  /** lurq::ui's Gauge, built from its own setters. */
  export interface GaugeProps extends Omit<Modifiers, "id"> {
    /** What `Gauge` needs: its `value`. */
    value?: number
    /** The least value, at the start of the ring: 0 unless given. */
    min?: number
    /** The greatest value, at its end: 100 unless given. */
    max?: number
    /** Where the low part of the range ends, as a `Meter`'s: with it or `high`, the value's share is in the tone of its part. */
    low?: number
    /** Where the high part of the range starts. */
    high?: number
    /** The best value: the part of the range it is in is good. The least value unless given. */
    optimum?: number
    /** The color of the value's share where the gauge has no parts, a role of the palette or a color: `Chart1` unless given. */
    color?: string
    /** What the gauge measures, under the ring between its bounds: "CPU". Its name to tooling. */
    label?: string
    /** Writes the reading as the app does: `|degrees| format!("{degrees}°")`. Not given, the value's share of the range in percent, "70%". */
    valueText?: (value0: number) => any
    /** Writes the bounds under the ring as the app does. Not given, as they are: "0", "100". */
    boundText?: (value0: number) => any
    /** Puts the gauge in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this gauge over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the gauge's root. */
    id?: string
  }
  export const Gauge: (props: GaugeProps) => LurqElement

  /** lurq::ui's Heatmap, built from its own setters. */
  export interface HeatmapProps extends Omit<Modifiers, "range"> {
    /** What `Heatmap` needs: its `columns`. */
    columns?: string | string[]
    /** What `Heatmap` needs: its `rows`. */
    rows?: ChartSeriesOptions | ChartSeriesOptions[]
    /** How many steps the scale has, two at least: five unless told, the board's. */
    steps?: number
    /** The values the scale runs between: a value at or under `least` is the lowest step, one at or over `most` the highest. From zero (or the least value, where one is under zero) to the most value unless told. */
    range?: [number, number]
    /** The side of a cell: the board's 14 unless told. Cells are smaller where the grid is wider than the frame (the plot keeps the height of cells of this side, so give a grid of many columns a side that fits), and as tall as the rows can be in the plot's `height` where it is given one. */
    cellSize?: number
    /** Whether the columns' names are written under the grid, as many as have room, the first at its start. Off unless told, as the board's; the tooltip and tooling say a cell's column either way. */
    columnAxis?: boolean
    /** The word at the scale's lowest end: "Less" unless told. */
    lessText?: string
    /** The word at the scale's highest end: "More" unless told. */
    moreText?: string
    /** What the tooltip and tooling say of a cell that has no value: "No value" unless told. */
    missingText?: string
  }
  export const Heatmap: (props: HeatmapProps) => LurqElement

  /** lurq::ui's Highlight, built from its own setters. */
  export interface HighlightProps extends Omit<Modifiers, "id"> {
    /** What `Highlight` needs: its `text`. */
    text?: string
    /** A mark on bytes `range` of the text, after the ones it has. */
    mark?: [number, number]
    /** Marks on ranges of the text, after the ones it has: the matches of a search. */
    marks?: ([number, number]) | ([number, number])[]
    /** Which of the marks is the current one, by its index: drawn stronger, and brought into view where the highlight is mounted. `None` for none. */
    current?: number | null
    /** Whether the marks' words keep the text's weight, whatever the recipe gives a mark: the find in a text, which must not wrap again as the query is typed. The board's weight, 500, by default. */
    keepWeight?: boolean
    /** Puts the highlight in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this highlight over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the text. */
    id?: string
    children?: string | number | (string | number)[]
  }
  export const Highlight: (props: HighlightProps) => LurqElement

  /** lurq::ui's HoverCard, built from its own setters. */
  export interface HoverCardProps extends Omit<Modifiers, "offset" | "disabled" | "width" | "id"> {
    /** What tooling calls the card, in place of its title: for a card with no title, or one whose title says too little alone. */
    label?: string
    /** What the card is about, at the top of its text: a name, a page's title. What tooling calls it, unless its label says otherwise. */
    title?: string
    /** A line or two about it, under the title. */
    description?: string
    /** What stands at the start of the panel, beside the text: an avatar, the icon of a file. */
    media?: Child
    /** Adds a fact under the description, after those it has: a short text, "Joined March 2024", and before it an icon of the theme's set by its name, or `None` for no icon. */
    fact?: [string, string]
    /** Adds several facts, each its text and its icon or `None`. */
    facts?: ([string, string]) | ([string, string])[]
    /** Adds several things the card holds. */
    children?: Child | Child[]
    /** Which side of what it is about the card is on, and which edge of it it lines up with: under it and centered (`Placement::Bottom`) by default. */
    placement?: "topStart" | "top" | "topEnd" | "bottomStart" | "bottom" | "bottomEnd" | "leftStart" | "left" | "leftEnd" | "rightStart" | "right" | "rightEnd"
    /** How far the card stands from what it is about, in place of what the theme gives it (8 in the design's). The pointer crosses it to the card without the card closing. */
    offset?: Length
    /** What the card does where there is no room for it on its side: goes to the other side, then is moved into the window, by default. */
    collision?: "none" | "clamp" | "flip" | "flipThenClamp"
    /** Whether a triangle points from the panel to what it is about. */
    arrow?: boolean
    /** How long the pointer rests on the element before the card opens: a duration of the theme's (the slower one by default), or a set one. The keyboard's focus opens it at once. */
    openDelay?: number
    /** How long the card stays after the pointer left both it and the element: time to cross the room between them. The theme's slow duration by default. */
    closeDelay?: number
    /** Shows the card whatever the pointer and the focus do (`Some(true)`), or never (`Some(false)`); `None`, as it starts, leaves it to them. For a gallery, a test. */
    forceOpen?: boolean | null
    /** Whether the card never opens: the element is as it would be without it. */
    disabled?: boolean
    /** Whether the pointer passes through the card to what is under it: the card takes no pointer, so what it covers is hovered and pressed as if it were not there, and it goes as soon as the pointer leaves the element it is about, with no close delay. A card of words over a bar the pointer moves along: a status bar's item. The keyboard's focus and Escape show and put it away as they do any card. Off by default: the card stays while the pointer is on it, and what it holds can be pressed. */
    passThrough?: boolean
    /** How wide the panel is, in place of what the theme gives it. */
    width?: Length
    /** Puts the card in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this card over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the card's root: what shows. */
    id?: string
  }
  export const HoverCard: (props: HoverCardProps) => LurqElement

  /** lurq::ui's Icon, built from its own setters. */
  export interface IconProps extends Omit<Modifiers, "name" | "size" | "id"> {
    /** What `Icon` needs: its `name`. */
    name?: string
    /** Whether the icon is the one it is named in either direction: an arrow that points at a side of the screen (a panel docked at the left, a key of the keyboard), and not along a line. It is not unless told. */
    sided?: boolean
    /** The side of the icon: a step of the theme's icon sizes, an `IconSize` (`Md` unless told), or a number of logical pixels. It takes a `Length`, not a size the theme's recipe names as other components' `size` does: an icon has no recipe, and the components it is in give it the length their own recipes resolve to. */
    size?: Length
    /** A color for the icon in place of the foreground of what it is in. */
    color?: string
    /** Whether the icon turns, once in `SPIN_PERIOD`: a spinner. It turns as its `spin_motion` says, or the theme's (`Theme::spin_motion`). */
    spin?: boolean
    /** How the icon turns where it spins, in place of the theme's motion: in steps, still where motion is reduced. */
    spinMotion?: number
    /** Its `id`. */
    id?: string
  }
  export const Icon: (props: IconProps) => LurqElement

  /** lurq::ui's InfoLabel, built from its own setters. */
  export interface InfoLabelProps extends Omit<Modifiers, "offset" | "id" | "focusable"> {
    /** What `InfoLabel` needs: its `label`. */
    label?: string
    /** What the mark explains, in a few words: the text of its tooltip. An empty one is none. */
    info?: string
    /** What the mark is called to tooling that reads the tree, in place of "More information". */
    infoLabel?: string
    /** The icon of the mark, by its name in the theme's set, in place of the "i". */
    icon?: string
    /** Which side of the label the tooltip is on, and which edge of it it lines up with: above it, from its start (`Placement::TopStart`), as the design draws it, unless told. */
    placement?: "topStart" | "top" | "topEnd" | "bottomStart" | "bottom" | "bottomEnd" | "leftStart" | "left" | "leftEnd" | "rightStart" | "right" | "rightEnd"
    /** How far the tooltip stands from the label, in place of what the theme gives a tooltip (6 in the design's). */
    offset?: Length
    /** What the tooltip does where there is no room for it on its side: goes to the other side, then is moved into the window, by default. */
    collision?: "none" | "clamp" | "flip" | "flipThenClamp"
    /** Whether a triangle points from the tooltip to the label. */
    arrow?: boolean
    /** Shows the tooltip whatever the pointer and the focus do (`Some(true)`), or never (`Some(false)`); `None`, as it starts, leaves it to them. For a gallery, a test. */
    forceOpen?: boolean | null
    /** Puts the label in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this label over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the label's root. Its mark is `<id>-mark`. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
    children?: string | number | (string | number)[]
  }
  export const InfoLabel: (props: InfoLabelProps) => LurqElement

  /** lurq::ui's InlineCode, built from its own setters. */
  export interface InlineCodeProps extends Omit<Modifiers, "id"> {
    /** What `InlineCode` needs: its `text`. */
    text?: string
    /** The language of the text (`rust`, `sql`): its words are told apart by the language's tokenizer and drawn in the theme's code colors, as in a code block. Plain where the language has no tokenizer. */
    language?: string
    /** Tells the tokens of the text apart with `tokenizer`, in place of its language's. */
    tokenizer?: Native<"tokenizer">
    /** Styles the tokens named `name` over the theme's code colors, as a code block's `token_style` does. */
    tokenStyle?: [string, PartStyleOptions]
    /** Puts it in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** Its `id`. */
    id?: string
    children?: string | number | (string | number)[]
  }
  export const InlineCode: (props: InlineCodeProps) => LurqElement

  /** lurq::ui's InputGroup, built from its own setters. */
  export interface InputGroupProps extends Omit<Modifiers, "size" | "disabled" | "name" | "id" | "onInput"> {
    /** What `InputGroup` needs: its `input`. */
    input?: InputOptions
    /** What stands before the input, after what stands there already: a text with `.leading("https://")`. */
    leading?: string
    /** What stands after the input, after what stands there already. */
    trailing?: string
    /** An `InputSize`, or a size the theme's recipe names: the input's, and each button's and select's in the group. */
    size?: string
    /** Whether what the input holds is wrong: the box's edge is in the destructive color. */
    invalid?: boolean
    /** Whether what the input holds is allowed with a caveat. */
    warning?: boolean
    /** Whether what the input holds was checked and is right. */
    valid?: boolean
    /** Whether nothing in the group takes input. */
    disabled?: boolean
    /** Whether the input can be read, selected and copied, and not changed. */
    readOnly?: boolean
    /** What the input is called, to what reads the tree. A field gives it its label. */
    label?: string
    /** The name the input's value has in the form it is in. */
    name?: string
    /** Whether the group is as wide as what holds it, in place of the design's 280. */
    fullWidth?: boolean
    /** Puts the group in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this group over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the group's box. The input keeps its own. */
    id?: string
    /** Called before an edit of the input is made, with what it will hold. A second handler is called after the first. */
    onInput?: (value0: { oldValue?: string; newValue?: string }) => any
    /** Called with what the input holds when Enter is pressed in it. A second handler is called after the first. */
    onSubmit?: (value0: string) => any
  }
  export const InputGroup: (props: InputGroupProps) => LurqElement

  /** lurq::ui's InputOtp, built from its own setters. */
  export interface InputOtpProps extends Omit<Modifiers, "size" | "disabled" | "name" | "id" | "focusable"> {
    /** What `InputOtp` needs: its `value`. */
    value?: string | Signal<string>
    /** How many characters the code has: a cell for each. At least one. */
    length?: number
    /** How the cells are grouped, from the first: `3, 3` is three cells, a separator, and three more. Cells past the groups are a group of their own; groups past the length are left out. */
    groups?: number | number[]
    /** What the code is made of: digits, or letters and digits. */
    kind?: "digits" | "alphanumeric"
    /** Whether a letter typed or pasted is taken as a capital, so that a code is the same however it was typed. */
    uppercase?: boolean
    /** Whether the cells show a dot for each character in place of it, as a PIN is shown. */
    mask?: boolean
    /** Called with the code when a person changes it: a character typed, pasted or deleted. Not when the app sets the signal. A second handler is called after the first. */
    onChange?: (value0: string) => any
    /** Called with the code when an edit fills its last cell: what verifies it, or moves on. A second handler is called after the first. */
    onComplete?: (value0: string) => any
    /** An `InputOtpSize`, or a size the theme's recipe names. */
    size?: string
    /** Whether the code is wrong. Of invalid, warning and valid, the first that is set is the one shown. */
    invalid?: boolean
    /** Whether the code is allowed with a caveat. */
    warning?: boolean
    /** Whether the code was checked and is right. */
    valid?: boolean
    /** Whether the code can be read and copied, and not changed. It is still a stop of Tab, and Left and Right still move. */
    readOnly?: boolean
    /** Whether the code takes no input. */
    disabled?: boolean
    /** What the code is called, to what reads the tree. It draws nothing: the label a person reads is the field's, above it, which gives the code this name unless it has its own. */
    label?: string
    /** Puts the code in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** The name the code has in the form it is in: its value is the whole code. */
    name?: string
    /** Styles one part of this code over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the input under the cells: what is typed in and focused. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const InputOtp: (props: InputOtpProps) => LurqElement

  /** lurq::ui's Kbd, built from its own setters. */
  export interface KbdProps extends Omit<Modifiers, "size" | "id"> {
    /** What `Kbd` needs: its `key`. */
    key?: string
    /** Whose names the keys are written with: words unless told. `KeyPlatform::current` is the platform the app runs on. */
    platform?: "standard" | "mac"
    /** A `KbdVariant`, or a variant the theme's recipe names. */
    variant?: string
    /** A `KbdSize`, or a size the theme's recipe names. */
    size?: string
    /** The word that stands between the steps of a sequence, and that they are called by between them: "then" unless told. */
    separatorText?: string
    /** What the keys are called to what reads the tree, in place of their words: "Search" for `Ctrl+K`. */
    label?: string
    /** Puts the keys in a state the theme's recipe names, or takes them out. */
    state?: [string, boolean]
    /** Styles one part over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the root. */
    id?: string
  }
  export const Kbd: (props: KbdProps) => LurqElement

  /** lurq::ui's Lightbox, built from its own setters. */
  export interface LightboxProps extends Omit<Modifiers, "wrap" | "width" | "height" | "id"> {
    /** What `Lightbox` needs: its `open`. */
    open?: boolean | Signal<boolean>
    /** What `Lightbox` needs: its `pictures`. */
    pictures?: PictureOptions | PictureOptions[]
    /** One more picture, after the others. */
    picture?: PictureOptions
    /** Which picture is shown, counted from 0, to read and to set. Without it the lightbox keeps it, and starts at the first. */
    index?: number | Signal<number>
    /** Which picture is shown, as the app says it each time: the lightbox asks for another with `on_change` and shows what it is told. */
    indexControlled?: [number, (value0: number) => any]
    /** Called when another picture is turned to, with the one it is. */
    onIndexChange?: (value0: number) => any
    /** How close the picture is, 1 where it fits, to read and to set. Without it the lightbox keeps it. */
    zoom?: number | Signal<number>
    /** Called when the picture is brought closer or further, with how close it is. */
    onZoomChange?: (value0: number) => any
    /** How many pictures each way of the one shown are brought on once it is there, so that an arrow shows the next at once: 1 unless told, 0 for none. */
    preload?: number
    /** The closest the picture is brought, as a multiple of the size it fits at: 4 unless set. */
    zoomMax?: number
    /** Whether the strip of small pictures shows: with more than one picture unless told. */
    filmstrip?: boolean
    /** Whether the counter shows: with more than one picture unless told. */
    counter?: boolean
    /** What the counter says, from which picture is shown, counted from 1, and how many there are: "3 / 12" unless told. */
    counterText?: (value0: number, value1: number) => any
    /** Whether the first picture comes after the last, and the last before the first. */
    wrap?: boolean
    /** Shows the Download button, and is called with the picture shown when it is pressed. */
    onDownload?: (value0: number) => any
    /** Shows the Share button on a phone, and is called with the picture shown when it is pressed. */
    onShare?: (value0: number) => any
    /** An item of the menu behind More on a phone, after Download. More shows where the menu has an item. */
    menuItem?: MenuItemOptions
    /** Items of the menu behind More on a phone. */
    menuItems?: MenuItemOptions | MenuItemOptions[]
    /** The form (`LightboxVariant`): the phone's where the person points with a finger (`Pointer::Coarse`, `touch_form`), whatever the window's width and the theme's density, unless told. In a narrow window of a desktop it is the desktop's, laid out narrow. Open, it keeps the form it opened in until it closes (in a page, the one it was first shown in), so a finger that lands on it does not change it under itself; the app setting the pointer changes it at once. */
    variant?: string
    /** What Share is called: "Share" unless told. */
    shareLabel?: string
    /** What More is called: "More" unless told. */
    moreLabel?: string
    /** A button of the app's in the top row, before Download. */
    action?: Child
    /** Buttons of the app's in the top row. */
    actions?: Child | Child[]
    /** Stands in the page where it is declared, in place of over the window: open or not, it is there. */
    inline?: boolean
    /** How wide it is where it stands in a page: all the room unless told. */
    width?: Length
    /** How high it is where it stands in a page: all the room unless told. */
    height?: Length
    /** Called when it is dismissed: by Escape, by a press on what is around the picture, or by Close. */
    onDismiss?: () => any
    /** Whether Escape closes it: it does unless told. */
    dismissOnEscape?: boolean
    /** Whether a press on the room around the picture closes it: it does unless told. */
    dismissOnVeil?: boolean
    /** Whether it has a Close button: it has unless told. */
    closeButton?: boolean
    /** What it is called to tooling that reads the tree: "Pictures" unless told. */
    label?: string
    /** Its `close_label`. */
    closeLabel?: string
    /** Its `previous_label`. */
    previousLabel?: string
    /** Its `next_label`. */
    nextLabel?: string
    /** Its `zoom_in_label`. */
    zoomInLabel?: string
    /** Its `zoom_out_label`. */
    zoomOutLabel?: string
    /** Its `fit_label`. */
    fitLabel?: string
    /** Its `download_label`. */
    downloadLabel?: string
    /** Turns a state a recipe's rules name on or off. */
    state?: [string, boolean]
    /** The style of one part, over the theme's. */
    style?: [string, PartStyleOptions]
    /** Its `id`. */
    id?: string
  }
  export const Lightbox: (props: LightboxProps) => LurqElement

  /** lurq::ui's LineChart, built from its own setters. */
  export interface LineChartProps extends Modifiers {
    /** What `LineChart` needs: its `categories`. */
    categories?: string | string[]
    /** What `LineChart` needs: its `series`. */
    series?: ChartSeriesOptions | ChartSeriesOptions[]
    /** How a line goes from one value to the next: straight, as the board draws it, or smooth. */
    curve?: "straight" | "smooth"
    /** The texts under the plot, spread from its start to its end, in place of the categories' names: an axis of its own, `0 min`, `10`, `20`. Without them the chart writes the names of the categories, at most eight of them. */
    axisLabels?: string | string[]
  }
  export const LineChart: (props: LineChartProps) => LurqElement

  /** lurq::ui's Link, built from its own setters. */
  export interface LinkProps extends Omit<Modifiers, "disabled" | "onClick" | "id" | "focusable"> {
    /** What `Link` needs: its `label`. */
    label?: string
    /** An icon after the text, by its name in the theme's set. */
    trailingIcon?: string
    /** Whether the link leaves the app: it has an arrow up and to the right after its text, where it has no trailing icon of its own. */
    external?: boolean
    /** The address it goes to: a press opens it in the browser (`open_url`)), after the link's `on_click` handlers are told, unless one of them calls `prevent_default`. An app with a router gives it none, and goes to its route in `on_click`. */
    href?: string
    /** Whether the link takes no input. */
    disabled?: boolean
    /** Puts the link in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Called on a click, and on Enter and Space while the link is focused. */
    onClick?: (event: MouseEvent) => void
    /** Styles one part of this link over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** Its `id`. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
    children?: string | number | (string | number)[]
  }
  export const Link: (props: LinkProps) => LurqElement

  /** lurq::ui's LinkPreview, built from its own setters. */
  export interface LinkPreviewProps extends Omit<Modifiers, "width" | "disabled" | "id" | "focusable"> {
    /** What `LinkPreview` needs: its `url`. */
    url?: string
    /** The title, in place of the page's. It is also what the preview is called to tooling. */
    title?: string
    /** A line or two about the page, in place of the page's. */
    description?: string
    /** The name of the site, in place of the page's: "lurq.dev". Where neither says one, it is the domain of the address. */
    site?: string
    /** The picture, in place of the page's: an address, a `Source`, or a `Picture` of the app's. */
    image?: Source
    /** No picture, whatever the page has: the text alone. */
    noImage?: boolean
    /** No name of the site beside its icon: the title alone in a sentence. Tooling still reads it. */
    noSite?: boolean
    /** The site's icon, in place of the page's: an address, a `Source`, or a `Picture`. */
    icon?: Source
    /** No icon of the site's, whatever the page has: the link mark. */
    noIcon?: boolean
    /** The page is a video, `length` seconds long where that is known: the play mark and the length over its picture. */
    video?: number | null
    /** A `LinkPreviewVariant`, or a form the theme's recipe names. */
    variant?: string
    /** A width of its own in place of the form's: a number of logical pixels, or another `Length`. It is never wider than its room. */
    width?: Length
    /** Shows the skeleton whatever is known: for an app that reads the page itself and has nothing to give yet. */
    loading?: boolean
    /** Whether the preview takes no input: it is dimmed, is no stop of Tab, and opens nothing. */
    disabled?: boolean
    /** What the preview is called to tooling, in place of its title. */
    label?: string
    /** The same, shared with other previews. */
    sharedFetcher?: Native<"link fetcher">
    /** The line under the address of a page that told nothing: "No preview for this page." unless told. */
    noPreviewText?: string
    /** The name of the close button: "Remove preview" unless told. */
    removeLabel?: string
    /** Called with the address on a click, Enter or Space, in place of opening it in the browser: the app decides where it goes. */
    onOpen?: (value0: string) => any
    /** Called when the close button is pressed: the preview has one once this is given. The app takes the preview out of what it shows, and puts the focus where the person goes on writing. */
    onRemove?: () => any
    /** Where the focus goes once the close button is pressed and the app has taken the preview out: `element`. Without one it goes on to what follows the preview in the order of Tab, or to what comes before it where nothing follows, and is never left to nothing. */
    returnFocus?: ElementRef
    /** Puts the preview in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this preview over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the link; the close button is `{id}-remove`. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const LinkPreview: (props: LinkPreviewProps) => LurqElement

  /** lurq::ui's List, built from its own setters. */
  export interface ListProps extends Omit<Modifiers, "id" | "focusable"> {
    /** A row, after those it holds already. */
    item?: ListItemOptions
    /** Rows, in order, after those it holds already. */
    items?: ListItemOptions | ListItemOptions[]
    /** Whether it is a contained list: its rows in a box, touching, with a line between each two, under its header. */
    contained?: boolean
    /** What the header over the rows says, in a contained list. It is written in capitals, as the board's is. */
    title?: string
    /** What stands at the end of the header: a button that acts on the list. It is the one action: a second takes its place. */
    action?: Child
    /** Whether a line runs between each two rows. A contained list has them unless told otherwise. */
    separators?: boolean
    /** How far from the start the lines between rows start: the room of what is before the rows' text, so that a line runs under the text alone. 0 unless told. */
    inset?: number
    /** What the list is called, to what reads the tree. It draws nothing; a contained list is called by its title. */
    label?: string
    /** The density its rows are at, whatever the theme is at. */
    density?: "compact" | "default" | "comfortable" | "touch"
    /** Puts the list in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this list over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the list's root. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const List: (props: ListProps) => LurqElement

  /** lurq::ui's ListItem, built from its own setters. */
  export interface ListItemProps extends Omit<Modifiers, "disabled" | "onClick" | "id" | "focusable"> {
    /** What `ListItem` needs: its `title`. */
    title?: string
    /** A second line under the title, in the muted color: who, what, when. */
    description?: string
    /** Whether the title is still read: a bone stands in place of its words, as wide and as high as the recipe's part `title_skeleton` says, on a line of the title's height, so that the words that come move nothing. The row is still called by its title (what the app has, or a word that says what it is) and tells tooling it is busy. */
    titlePending?: boolean
    /** Whether the description is still read: a bone stands in its place, as wide and as high as the recipe's part `description_skeleton` says, on a line of the description's height, whether the row has a description yet or not. The row is drawn as one of two lines, and tells tooling it is busy. */
    descriptionPending?: boolean
    /** An element after the title, on its line, after those given before: a `Tag` that says *Default* or *Changed*, a `Badge`. The title gives way before them. */
    tag?: Child
    /** Whether the whole title is said in a tooltip while it is cut with an ellipsis, as `Tooltip::when_cut` says: shown after the theme's delay, and only while the last layout cut the title. Off unless told. */
    titleTooltipWhenCut?: boolean
    /** Refers to the title's text once it is laid out: whether the last layout cut it (`ElementRef::text_cut`), for a tooltip of the app's own (`Tooltip::when_cut(&title)`). The tooltip of `title_tooltip_when_cut` reads it too where it is given. It is the text the default content draws: a theme's renderer builds its own. */
    titleRef?: ElementRef
    /** What the row needs explained, in a few words: the mark of an `InfoLabel` after the title and its tags, an "i" in a circle, with the words in a tooltip above it wherever the row is rendered. A press of the mark is not the row's. An empty text is no mark. */
    info?: string
    /** An element of the app's on a line of its own under the title's line and over the description, after those given before: the value a setting names, such as a program's path, with the description that says more under it. Its presses are its own, not the row's. Its part is `subtitle`, `x-subtitle`. */
    subtitle?: Child
    /** An element of the app's under the description, in the text's column, after those given before: a `Link` that says more, a path on a line of its own. Its presses are its own, not the row's. */
    detail?: Child
    /** What the row says under itself, after what was given before: a problem, a question, a code to copy. It stands across the row, under the line of its title and what is at its end, as part of the row (a list's line is under it), and a press of it is not a press of the row. */
    below?: Child
    /** What stands before the text: an `Avatar`, a picture, a mark of the app's. */
    leading?: Child
    /** An icon before the text, by its name in the theme's set. */
    icon?: string
    /** A checkbox before the text, checked or not: the row is the checkbox, which its press checks and unchecks through `on_click`. */
    checkbox?: boolean
    /** A radio before the text, chosen or not: the row is the radio, which its press chooses through `on_click`. */
    radio?: boolean
    /** A value at the end, in the muted color: what a setting is set to. */
    value?: string
    /** A note at the end, small and in the mono type: a time, a size. */
    meta?: string
    /** What stands at the end, after the value: a `Switch`, a `Badge`, a button. */
    trailing?: Child
    /** Whether what stands after the text stands at the top of the row, by the title, in place of the middle of the whole row: a row that grows under its title (chips, a block it opens) keeps its controls by its title. What is before the text, an icon, stands at the top with it. */
    trailingAtTop?: boolean
    /** Where what stands before the text stands across the row: in the middle of the text (the default), at its top, or in the middle of the title's line, where a description that wraps makes the text taller than it. With `trailing_at_top` it is at the top unless told. */
    leadingAlign?: "center" | "top" | "firstLine"
    /** An element on the title's line, before the title, in the text's column (part `title_leading`): a status dot. What is under the title (a subtitle, the description, a detail) starts under it, at the text's start, where under `leading` it would start under the title. */
    titleLeading?: Child
    /** The keys that do what the row does, at its end, as `Kbd::shortcut` writes them: "Mod+N". */
    shortcut?: string
    /** Whether a chevron stands at the very end: the row leads somewhere. */
    chevron?: boolean
    /** Whether the row is the one selected, or one of them. */
    selected?: boolean
    /** Whether the row takes no input: it is dimmed, and is not pressed. */
    disabled?: boolean
    /** What a press of the row does, given the press: the row is pressed, a stop of Tab, and a button to what reads the tree. A second handler is called after the first. */
    onClick?: (event: MouseEvent) => void
    /** Called when a person asks for what the row opens beside what is open, in place of pressing it: a press of the middle button, or a press with Ctrl held (Cmd on macOS), and Enter with it while the row is focused. An app with tabs opens the place in a new one. Such a press is the handler's alone: the row's `on_click` is not called, its `href` is not gone to, it takes no focus and does not reach what is around it. It is given the press, whose `shift` asks for a tab that is switched to. A row with only this handler is pressed too, and a plain press of it does nothing. A second handler is called after the first. */
    onOpenAside?: (event: MouseEvent) => void
    /** Whether Tab stops at a row that is pressed; it does unless told otherwise. `false` is a row the pointer and the app's own shortcuts reach: Tab passes it by (what stands at its end is a stop of its own as before), and a press of it leaves the focus where it was. Focused by the app or by the arrows of the list it is in, it is pressed by Enter and Space as before, and it is the same row to what reads the tree. */
    tabStop?: boolean
    /** Where a press of the row goes, in the app's router: the row is pressed, and a link to what reads the tree. Outside a router it goes nowhere, and its `on_click` is still called. */
    href?: string
    /** The density the row is at, whatever its theme is at: how high it is. */
    density?: "compact" | "default" | "comfortable" | "touch"
    /** Puts the row in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this row over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the row's element: what is pressed and focused. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
    children?: string | number | (string | number)[]
  }
  export const ListItem: (props: ListItemProps) => LurqElement

  /** lurq::ui's LoadingOverlay, built from its own setters. */
  export interface LoadingOverlayProps extends Omit<Modifiers, "id"> {
    /** What `LoadingOverlay` needs: its `loading`. */
    loading?: boolean
    /** What `LoadingOverlay` needs: its `content`. */
    content?: Child
    /** The spinner in the middle of the veil, in place of a plain one. */
    spinner?: SpinnerOptions
    /** Puts the overlay in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this overlay over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the root. */
    id?: string
    children?: string | number | (string | number)[]
  }
  export const LoadingOverlay: (props: LoadingOverlayProps) => LurqElement

  /** lurq::ui's MediaSpeedMenu, built from its own setters. */
  export interface MediaSpeedMenuProps extends Omit<Modifiers, "offset" | "id" | "focusable"> {
    /** What `MediaSpeedMenu` needs: its `open`. */
    open?: boolean | Signal<boolean>
    /** What `MediaSpeedMenu` needs: its `anchor`. */
    anchor?: ElementRef
    /** What `MediaSpeedMenu` needs: its `rate`. */
    rate?: number
    /** The speeds it offers, in place of `MEDIA_RATES`. Each is named by `media_rate_text`. */
    rates?: number | number[]
    /** The words over the speeds: "Playback speed" unless told. */
    headingText?: string
    /** The menu's name to what reads the tree: its heading unless told. */
    label?: string
    /** Called with the speed a person chooses, where it is another than the one in use, after the menu has closed. A second handler is called after the first. */
    onChange?: (value0: number) => any
    /** Called when a person closes the menu other than by choosing: Escape, a press outside it, or Tab. Not when the app sets its signal. A second handler is called after the first. */
    onDismiss?: () => any
    /** Called with `false` when a person closes the menu: a choice, Escape, a press outside it, or Tab; after `on_dismiss`. A second handler is called after the first. */
    onOpenChange?: (value0: boolean) => any
    /** Where the panel opens beside its anchor: under it from its start unless told. In a player's bar, at the bottom of a picture, `Placement::TopEnd`. */
    placement?: "topStart" | "top" | "topEnd" | "bottomStart" | "bottom" | "bottomEnd" | "leftStart" | "left" | "leftEnd" | "rightStart" | "right" | "rightEnd"
    /** How far the panel is from its anchor, along the side it opens on, in place of the menu's 4. */
    offset?: Length
    /** What the panel does where the window has no room for it on the side it asks for. */
    collision?: "none" | "clamp" | "flip" | "flipThenClamp"
    /** Draws the panel where the menu is in the tree, open or not: for a gallery or a test. A choice still tells `on_change` and sets the open signal to `false`. */
    inline?: boolean
    /** Puts the menu in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this menu over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the panel. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const MediaSpeedMenu: (props: MediaSpeedMenuProps) => LurqElement

  /** lurq::ui's MediaTime, built from its own setters. */
  export interface MediaTimeProps extends Omit<Modifiers, "size" | "onClick" | "id" | "focusable"> {
    /** What `MediaTime` needs: its `position`. */
    position?: number
    /** What `MediaTime` needs: its `duration`. */
    duration?: number | null
    /** Whether it reads what is left, with a minus before it, and nothing else. */
    remaining?: boolean
    /** Whether it stands over a picture: white, the same in a light and a dark theme. */
    onMedia?: boolean
    /** Whether what plays is live: a badge in the destructive color reads "LIVE" in place of the time. */
    live?: boolean
    /** What the badge of a live stream reads: "LIVE" unless told. */
    liveText?: string
    /** A `MediaTimeSize`, or a size the theme's recipe names. */
    size?: string
    /** What it is called, to what reads the tree: what it reads unless told ("1:24 of 4:10"). */
    label?: string
    /** Called on a press: a player turns the reading between elapsed and remaining. Each call adds a handler. */
    onClick?: (event: MouseEvent) => void
    /** Puts the time in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this time over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** Its `id`. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const MediaTime: (props: MediaTimeProps) => LurqElement

  /** lurq::ui's MediaVolume, built from its own setters. */
  export interface MediaVolumeProps extends Omit<Modifiers, "size" | "disabled" | "id" | "focusable"> {
    /** What `MediaVolume` needs: its `volume`. */
    volume?: number | Signal<number>
    /** Muted while `muted` is true, which a press of the button turns, and which dragging the slider up from nothing turns off. */
    muted?: boolean | Signal<boolean>
    /** Muted while `muted` is true, held by the app, which is told what a press makes it. */
    mutedControlled?: [boolean, (value0: boolean) => any]
    /** Called with the volume each time a person moves it. Bound, after the signal is set. A second handler is called after the first. */
    onChange?: (value0: number) => any
    /** Called with the volume when a drag is let go or a key's step is made. A second handler is called after the first. */
    onChangeEnd?: (value0: number) => any
    /** Called with whether it is to be muted: on a press of the button, and with `false` when the slider is dragged up from nothing while muted. A second handler is called after the first. */
    onMutedChange?: (value0: boolean) => any
    /** Whether it is the button alone, the slider coming under the pointer and with the focus: where a bar has no room for the slider. The slider comes and goes only where the control is mounted. */
    collapsed?: boolean
    /** Whether it stands over a picture: white, the same in a light and a dark theme. */
    onMedia?: boolean
    /** Its size, a `MediaVolumeSize` or one the theme's recipe names. */
    size?: string
    /** How long the slider is, in pixels, in place of the recipe's 72. */
    length?: number
    /** What the slider is called, to what reads the tree: "Volume" unless told. */
    label?: string
    /** What the button is called while a press would mute: "Mute" unless told. */
    muteLabel?: string
    /** What the button is called while a press would bring the sound back: "Unmute" unless told. */
    unmuteLabel?: string
    /** Whether it takes no input: the button and the slider are dimmed, and Tab passes them by. */
    disabled?: boolean
    /** Puts the control in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this control over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the button. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const MediaVolume: (props: MediaVolumeProps) => LurqElement

  /** lurq::ui's Mentions, built from its own setters. */
  export interface MentionsProps extends Omit<Modifiers, "placeholder" | "size" | "disabled" | "onInput" | "name" | "id" | "focusable"> {
    /** What `Mentions` needs: its `value`. */
    value?: string | Signal<string>
    /** What `Mentions` needs: its `controller`. */
    controller?: MentionsControllerOptions
    /** Offers `options` after `trigger`: a list of `Mention`s, narrowed to what is typed after the trigger, or a function of what is typed. */
    trigger?: [string, MentionOptions | MentionOptions[]]
    /** Called with the text of an offer as it is chosen. */
    onMention?: (value0: string) => any
    /** Other tokens of the app's in the text, besides the mentions: how it finds them. */
    findTokens?: (value0: string) => any
    /** The rows the field shows while it holds less, and grows to before it scrolls: 2 and 8 unless told. */
    rows?: [number, number]
    /** Whether the field is as wide as what holds it, in place of the design's 280. */
    fullWidth?: boolean
    /** What the field says while it is empty. */
    placeholder?: string
    /** A `MentionsSize`: the type of its text and mentions, 13, 14 or 15. */
    size?: string
    /** Whether what the field holds is wrong. */
    invalid?: boolean
    /** Whether what the field holds is allowed with a caveat. */
    warning?: boolean
    /** Whether what the field holds was checked and is right. */
    valid?: boolean
    /** Whether the field can be read and not changed: a trigger opens nothing. */
    readOnly?: boolean
    /** Whether the field takes no input. */
    disabled?: boolean
    /** What the field is called, to what reads the tree. */
    label?: string
    /** Called before an edit is made, with what the field will hold; a handler may refuse it. Choosing an offer is an edit too. */
    onInput?: (value0: { oldValue?: string; newValue?: string }) => any
    /** The name the field's value has in the form it is in. */
    name?: string
    /** Puts the field in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this field over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** Lays rules over the token input the field is: its box and its tokens. */
    inputRules?: RecipeOptions
    /** The id of the control: what is typed in and focused. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const Mentions: (props: MentionsProps) => LurqElement

  /** lurq::ui's Menu, built from its own setters. */
  export interface MenuProps extends Omit<Modifiers, "offset" | "id" | "focusable"> {
    /** What `Menu` needs: its `open`. */
    open?: boolean | Signal<boolean>
    /** What `Menu` needs: its `anchor`. */
    anchor?: ElementRef
    /** Anything a menu holds, after what it holds already: an item, a separator, a heading, an element or a section that scrolls. */
    entry?: "separator"
    /** A section after what the menu holds already that scrolls where `entries` are higher than `max_height`, in logical pixels (the part `MenuPart::Scroll`): the skills under a menu's commands, the files after an `@`, the branches of a long list. Its items are the menu's as any other: choosing one closes the menu, they are named after the menu's id, the arrows and typing reach them, and the one the focus goes to is scrolled into view. In a menu that keeps the focus they are among the items the keys move, and the active one is scrolled into view; the section goes back to its top as the menu opens and whenever what it holds changes, unless the active item stays by its key (`keeps_focus`). */
    scrolling?: ["separator" | "separator"[], number]
    /** What opens the submenus of the menu's items: the pointer coming onto an item (`SubmenuOpen::Hover`, the default), or only a press of it (`SubmenuOpen::Press`), as a menu whose items open lists beside it on a click. */
    submenus?: "hover" | "press"
    /** Whether the anchor is the trigger of a dropdown: while another popup is open, a press of it closes that one and goes on to the anchor, so one press switches from one to the other. `true` by default. `false` for a menu whose anchor a press does something else to: a menu `at` the pointer over a row, which the row's secondary press opens, or one the app opens by itself. A menu that keeps the focus, a submenu and a context menu are never one. */
    switchOnAnchorPress?: boolean
    /** A command, after what the menu holds already. */
    item?: MenuItemOptions
    /** Commands, in order, after what the menu holds already. */
    items?: MenuItemOptions | MenuItemOptions[]
    /** A line that ends one group of items and starts the next. */
    separator?: boolean
    /** Elements of the app's, in order, after what the menu holds already: see `child`. */
    children?: Child | Child[]
    /** A heading over the items after it, which says what they are about: "Zoom", "Workspace". */
    heading?: string
    /** The menu's name to what reads the tree: "File", "Account". */
    label?: string
    /** Where the panel opens beside its anchor: under it from its start, by default, and a submenu beside its item from its top. */
    placement?: "topStart" | "top" | "topEnd" | "bottomStart" | "bottom" | "bottomEnd" | "leftStart" | "left" | "leftEnd" | "rightStart" | "right" | "rightEnd"
    /** How far the panel is from its anchor, along the side it opens on, in place of the design's 4. A submenu's first item stays level with its item. For a context menu, how far its corner is from the point it was asked for, down and toward the end. */
    offset?: Length
    /** How far the panel is moved along the edge of its anchor it stands on, besides `offset` away from it: toward the end for a menu under or over its anchor, down for one beside it, and back with a negative value. A title bar's switcher whose menu starts 12 before its edge: `cross_offset(-12.0)`, as a popover's `cross_offset`. None by default; not used by a context menu, nor with `at`. */
    crossOffset?: Length
    /** What the panel does where the window has no room for it on the side it asks for: the engine's `CollisionStrategy`, which turns it to the other side by default. */
    collision?: "none" | "clamp" | "flip" | "flipThenClamp"
    /** Keeps the menu inside the box of `element` besides the window, a panel it belongs in: where its collision flips and clamps it, it does so in that box too (`Overlay::within`). A submenu is kept inside what its own menu is given. */
    within?: ElementRef
    /** Places the menu by the box of `element` in place of its anchor's, as it was last laid out: at its placement of that box, `offset` away, and flipped and clamped there (`Overlay::placed_by`). The anchor stays what opens it and where the focus goes back. A menu at the end of a row that a button inside the row opens. */
    placedBy?: ElementRef
    /** A point of the window, in logical pixels, that the menu stands at in place of its anchor: its corner there, `offset` away on both axes, opening down and toward the end, and the other way where the window has no room (`Overlay::at`). The placement is not used. The anchor is still what opens it. `None`, the default, places it by its anchor. */
    at?: [number, number] | null
    /** Called when a person closes the menu other than by choosing: Escape, a press outside it, or Tab. Not when the app sets its signal. A second handler is called after the first. */
    onDismiss?: () => any
    /** Called with `false` when a person closes the menu: a choice, Escape, a press outside it, or Tab. The menu is opened by its anchor, which the app wires. A second handler is called after the first. */
    onOpenChange?: (value0: boolean) => any
    /** Which item's page the menu shows in its place, by the item's place among what the menu holds (items, separators and headings counted): `None` for the menu's own items. Choosing an item that has a `page` sets it, and so does Right on that item; the row at the top of the page, Left and a person closing the menu set it back to `None`. A menu whose items have pages is given this; without it a press of such an item shows nothing. */
    page?: (number | null) | Signal<number | null>
    /** What the row that goes back from a page is called to what reads the tree, before the page's title: "Back" unless told. */
    backLabel?: string
    /** Whether Escape closes the menu. On by default. */
    dismissOnEscape?: boolean
    /** Whether a press outside the menu closes it. On by default. */
    dismissOnOutsidePress?: boolean
    /** Leaves the focus in the app's field as the menu opens, where a person goes on typing: a combobox's list, the commands after a `/`, the people after an `@`. The panel takes no focus, nor does a press of an item; one item is the active one (state `MenuItemState::Active`, `a11y_selected` to tooling), the first that can be chosen as the menu opens and the one the pointer comes onto. Where what the menu holds changes while it is open (a row that opens its own rows under it), the active item stays the item of the same `key` where there is one that can be chosen, and its section stays where it is scrolled to; an item with no key, or one gone, gives way to the first, as in a list that typing filters. While the field `keys` was made with has the focus, the panel reads its keys (`MenuKeys::key_down`): Up and Down move the active item, Enter chooses it, Ctrl+Enter (Cmd+Enter on macOS) asks for it aside, Escape closes the menu, and every other key is the field's. A press outside the panel, in the field too, closes the menu and goes on to what it was on, unless `dismiss_on_outside_press` says otherwise; a press of the anchor opens nothing. The items of an item's page and of a submenu are not reached by these keys. */
    keepsFocus?: MenuKeysOptions
    /** Draws the panel where the menu is in the tree, open or not, and not over the window from its anchor: for a gallery, a test, or a list of commands that is part of a page. Choosing an item still calls its handler and sets the open signal to `false`. */
    inline?: boolean
    /** Puts the menu in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this menu over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the panel. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const Menu: (props: MenuProps) => LurqElement

  /** lurq::ui's MenuItem, built from its own setters. */
  export interface MenuItemProps extends Omit<Modifiers, "disabled" | "id" | "focusable"> {
    /** What `MenuItem` needs: its `label`. */
    label?: string
    /** Whether the item says its label whole in a tooltip while the menu cuts it with an ellipsis (issue #377). On by default: a menu is at most 360 wide, and a long label, a path or a long step of a breadcrumb, cannot be read whole otherwise. An item of the app's own `content` draws no label, and has none. */
    tooltipWhenCut?: boolean
    /** Refers to the label's text once it is laid out: whether the last layout cut it (`ElementRef::text_cut`), for a tooltip of the app's own (`Tooltip::when_cut(&label)`). The item's own tooltip while it is cut (`tooltip_when_cut`) reads it too. It is the text the default label draws: a theme's renderer of the label builds its own. */
    labelRef?: ElementRef
    /** Whether choosing the item leaves its menu open: its handlers are called, and the menu, the focus in it and, in a menu that keeps the focus in the app's field, the active item stay where they are. An option of a filter that chooses several, `checked` or not as the app says. `false` by default. An item that opens a submenu or a page does that, and asking for it aside still closes the menu. */
    keepsOpen?: boolean
    /** An icon before the label, by its name in the theme's set (`icons`). */
    icon?: string
    /** Whether the item's icon names a side of the screen, and is the one it is named in either direction (`Icon::sided`): the arrow of an item that moves a panel to the window's left edge. It is not unless told: an arrow or a chevron points the way the line runs. */
    iconSided?: boolean
    /** An element before the label in place of the icon, where an icon by name is not enough: an avatar of whom the item is about, a mark of a service. It is drawn in the part `MenuItemPart::Leading`. */
    leading?: Child
    /** All the item shows, the app's own element, in place of its icon, its label, its detail and what is at its end: a row of the app's design that is still the menu's item. The item keeps the rest: it is pressed, reached by the arrows and matched by typing its label, called by its label to tooling, checked, disabled or unavailable for its reason (which it says to tooling, and the app draws or not), destructive, and choosing it closes the menu and calls its handlers; a submenu still hangs from it. Its root has the item's style, the fill under the pointer and the keyboard's focus included, and is as high as the element and never lower than a row (the state `MenuItemState::Content`). What the element draws in a state (dimmed, the destructive color) is the app's. */
    content?: Child
    /** A second line under the label that says more of the item: "gpt-5 · high" under an agent's name. The item is as high as its two lines. */
    detail?: string
    /** The item cannot be chosen now, for `reason`: it is disabled, ends in a lock, and says the reason as its detail where it has none of its own. Tooling reads the reason as what describes the item. An empty reason makes it available again. */
    unavailable?: string
    /** The keys that do the same, written at the end of the item: "Ctrl+Z", "F2". The item only shows them: the app binds the keys. */
    shortcut?: string
    /** Whether what the item turns on is on: a check at its end. An item given this is one that is checked or not, to what reads the tree. */
    checked?: boolean
    /** Whether the item is the one selected of several that follow one another, as a zoom of 50%, 100% or 200%: a dot at its end. An item given this is a radio, selected or not, to what reads the tree. The app says which is selected, and is told by `on_select`. */
    radio?: boolean
    /** Whether the item removes, or cannot be undone: it is drawn in the destructive color. */
    destructive?: boolean
    /** Whether the item cannot be chosen: it is dimmed, and the arrow keys pass it by. */
    disabled?: boolean
    /** A menu the item opens beside it, with a chevron at its end: "Export as", and the formats beside it. The submenu hangs from this item, by the anchor it was made with; a press of the item and the pointer on it open it, and the pointer on another item of the menu closes it. Choosing an item of the submenu closes both menus. The item opens its submenu and is not chosen itself: it has no `on_select`. */
    submenu?: MenuOptions
    /** Puts the item in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Items the item shows in its menu's place, with a row at their top that goes back: a player's "Quality" and its qualities. The item has a chevron at its end and is not chosen itself; its menu shows the page by its `page` signal, and its label is the page's title. Choosing an item of the page closes the menu and calls that item's handlers. */
    page?: MenuItemOptions | MenuItemOptions[]
    /** Its `on_select`. */
    onSelect?: () => any
    /** Called when a person asks for what the item stands for beside what is open, in place of choosing it: a press of the middle button, or a press with Ctrl held (Cmd on macOS), and Enter with it while the item is focused or, in a menu that keeps the focus in the app's field, is the active one. An app with tabs opens the place in a new one. Such a press is the handler's alone: `on_select` is not called, the item takes no focus, and the menu closes, with the menus it is in, as after a choice. It is given the press, whose `shift` asks for a tab that is switched to. An item that is disabled, or opens a submenu or a page, is asked for nothing. A second handler is called after the first. */
    onOpenAside?: (event: MouseEvent) => void
    /** Styles one part of this item over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the item: what is pressed. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
    children?: string | number | (string | number)[]
  }
  export const MenuItem: (props: MenuItemProps) => LurqElement

  /** lurq::ui's Menubar, built from its own setters. */
  export interface MenubarProps extends Omit<Modifiers, "disabled" | "id" | "focusable"> {
    /** What `Menubar` needs: its `open`. */
    open?: (number | null) | Signal<number | null>
    /** A menu, after the bar's others. */
    menu?: MenubarMenuOptions
    /** Menus, in order, after the bar's others. */
    menus?: MenubarMenuOptions | MenubarMenuOptions[]
    /** The bar's name to what reads the tree: "Application", "Editor". */
    label?: string
    /** Whether no menu of the bar can be opened. */
    disabled?: boolean
    /** Puts the bar in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this bar over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the bar. Its items are `{id}-0`, `{id}-1` and on, and the panel of each menu `{id}-0-menu`, but for a menu that has an id of its own. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const Menubar: (props: MenubarProps) => LurqElement

  /** lurq::ui's MessageBox, built from its own setters. */
  export interface MessageBoxProps extends Omit<Modifiers, "width" | "id"> {
    /** What `MessageBox` needs: its `open`. */
    open?: boolean | Signal<boolean>
    /** A `MessageBoxVariant`, or a variant the theme's recipe names: the icon and its colors. */
    variant?: string
    /** An icon of the theme's set in place of the variant's: `trash` for a question that deletes. `None` for no icon, and no mark it stands in. */
    icon?: string
    /** What the message box asks or says: "Replace existing file?". It is also what the message box is called to tooling that reads the tree. */
    title?: string
    /** More of it, under the title, in the muted color. */
    description?: string
    /** What the message box is called to tooling that reads the tree, over its title. */
    label?: string
    /** A text a person opens to see more, under the description: what failed and where. It is open while `open` holds `true`, and its trigger turns it. */
    detail?: [string, boolean | Signal<boolean>]
    /** The label of what opens the detail: "Details" when not given. */
    detailLabel?: string
    /** A checkbox at the start of the footer, checked while `checked` holds `true`: "Don't ask again". */
    checkbox?: [string, boolean | Signal<boolean>]
    /** An answer: a button with `label`, which closes the message box and then runs `handler`. The plain answers stand at the start of the footer in the order they are given; at its end the cancel answer stands first and the others after it in their order. */
    answer?: [string, "default" | "cancel" | "destructive" | "plain", () => any]
    /** A width of its own over the board's 400: logical pixels, or any `Length`. */
    width?: Length
    /** Whether Escape gives the cancel answer. On by default; a message box with no cancel answer is not closed by Escape either way. */
    dismissOnEscape?: boolean
    /** Whether a press of the veil gives the cancel answer. On by default; a message box with no cancel answer is not closed by the veil either way. */
    dismissOnVeil?: boolean
    /** Draws the panel where the message box is declared, whether or not it is open, without the veil: for a gallery, a screenshot, a test. */
    inline?: boolean
    /** Puts the message box in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this message box over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the panel. */
    id?: string
  }
  export const MessageBox: (props: MessageBoxProps) => LurqElement

  /** lurq::ui's Meter, built from its own setters. */
  export interface MeterProps extends Omit<Modifiers, "id"> {
    /** What `Meter` needs: its `value`. */
    value?: number
    /** The least value of the range, 0 unless given. */
    min?: number
    /** The greatest value of the range, 100 unless given. */
    max?: number
    /** Where the low part of the range ends: a value under it is in the low part. */
    low?: number
    /** Where the high part of the range starts: a value over it is in the high part. */
    high?: number
    /** The best value: the part of the range it is in is good. The least value unless given: a disk, the less used the better. A battery's is its greatest. */
    optimum?: number
    /** A `MeterVariant`, or a variant a theme adds: the tone of every filled segment of a meter that has no `low` and no `high`. */
    variant?: string
    /** How many segments the range is cut into: the board's 16 unless given, at least 1. */
    segments?: number
    /** What the meter measures, over its segments: "Disk space". Its name to tooling. */
    label?: string
    /** The line under the segments: what the value means, "Running low. Free up space soon." It is in the tone of the value where the value is in a part that is a warning or bad. */
    description?: string
    /** Writes the value as the app does: `|used| format!("{used} of 128 GB")`. Not given, "96 of 128". */
    valueText?: (value0: number) => any
    /** Puts the meter in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this meter over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the meter's root. */
    id?: string
  }
  export const Meter: (props: MeterProps) => LurqElement

  /** lurq::ui's Navbar, built from its own setters. */
  export interface NavbarProps extends Omit<Modifiers, "focusable" | "sticky" | "id"> {
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
    /** What it is called to tooling that reads the tree: "Main". "Main" unless told otherwise. */
    label?: string
    /** What the button that opens the links over the page on a narrow window is called to tooling: "Menu" unless told. Whether the links are open it says on its own. */
    menuLabel?: string
    /** What stands at its start: a `NavbarBrand`, or an element of the app's. */
    brand?: Child
    /** A link, or what opens a panel of links, after those it holds. */
    item?: NavItemOptions
    /** Items, in order, after those it holds. */
    items?: NavItemOptions | NavItemOptions[]
    /** What stands after the links, after what stands there already: a `SearchField`, a `Button`, an `Avatar` with its `Menu`. */
    trailing?: Child
    /** Whether it stays at the top of the page that scrolls it. */
    sticky?: boolean
    /** Which item's panel is open, by its index among the items: the app's (see `NavigationMenu::open`). */
    open?: (number | null) | Signal<number | null>
    /** What hears a panel of its links open, another take its place, or the open one close (see `NavigationMenu::on_open_change`). */
    onOpenChange?: (value0: number | null) => any
    /** What hears the menu button open the links over the page, or close them. */
    onMenuOpenChange?: (value0: boolean) => any
    /** On a narrow window, whether the links are open over the page: the app's signal, which the menu button turns, and choosing a link, Escape and a press on the veil clear. Without one the bar keeps its own. */
    menuOpen?: boolean | Signal<boolean>
    /** Whether its links are behind the menu button, whatever the window's width: they are below the `md` breakpoint unless told. */
    narrow?: boolean
    /** Puts the bar in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this bar over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the bar. Its links are `{id}-links`, with the ids a `NavigationMenu` gives its items from it (`{id}-links-0`, its panel `{id}-links-0-panel`), the menu button `{id}-menu`, and the links over the page `{id}-drawer`. */
    id?: string
  }
  export const Navbar: (props: NavbarProps) => LurqElement

  /** lurq::ui's NavbarBrand, built from its own setters. */
  export interface NavbarBrandProps extends Omit<Modifiers, "name" | "id" | "focusable"> {
    /** What `NavbarBrand` needs: its `name`. */
    name?: string
    /** An icon of the theme's set as its mark. */
    icon?: string
    /** A picture of the app's as its mark, in place of an icon: a logo. */
    media?: Child
    /** What pressing it does: going home. */
    onSelect?: () => any
    /** Puts the brand in a state the theme's recipe for a navbar names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of the brand over what the theme's recipe for a navbar gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the brand: what is pressed, where it is. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const NavbarBrand: (props: NavbarBrandProps) => LurqElement

  /** lurq::ui's NavigationMenu, built from its own setters. */
  export interface NavigationMenuProps extends Omit<Modifiers, "focusable" | "disabled" | "id"> {
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
    /** What it is called to tooling that reads the tree: "Main", "Docs". "Main" unless told otherwise. */
    label?: string
    /** An item, after those it holds. */
    item?: NavItemOptions
    /** Items, in order, after those it holds. */
    items?: NavItemOptions | NavItemOptions[]
    /** Which item's panel is open, by its index among the items: the app's, which a press, the pointer and the keys set, and Escape, a press outside, a choice and the pointer going clear. Without one the menu keeps its own. */
    open?: (number | null) | Signal<number | null>
    /** What hears a panel open, another take its place, or the open one close: the index of the item whose panel is open now, `None` when none is. */
    onOpenChange?: (value0: number | null) => any
    /** How its items look: a `NavigationMenuVariant`, or a variant a theme's recipe names. `Menu` unless told. */
    variant?: string
    /** How long the pointer rests on an item before its panel opens: the theme's base duration unless told. */
    openDelay?: number
    /** How long an open panel stays after the pointer has left it and its item: the theme's slow duration unless told, time to cross from the item to the panel. */
    closeDelay?: number
    /** Whether no item can be pressed. */
    disabled?: boolean
    /** Puts the menu in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this menu over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the row. Its items are `{id}-0`, `{id}-1` and on, unless they have ids of their own, the panel of each `{id}-0-panel`, and the links of a panel `{id}-0-0`, `{id}-0-1` and on. */
    id?: string
    /** What the item that stands for the items the row has no room for says, and is called to tooling: "More" unless told. */
    moreLabel?: string
  }
  export const NavigationMenu: (props: NavigationMenuProps) => LurqElement

  /** lurq::ui's Notification, built from its own setters. */
  export interface NotificationProps extends Omit<Modifiers, "onClick" | "id" | "focusable"> {
    /** What `Notification` needs: its `title`. */
    title?: string
    /** More of it, under the title. */
    description?: string
    /** Who or what it is from, before the text in place of its icon: an `Avatar`, an app's mark. */
    media?: Child
    /** An icon of the theme's set in place of the bell, or none: `icon(None)`. */
    icon?: string
    /** When it happened, as the app words it: "2m", "Yesterday". */
    time?: string
    /** Whether it was not read: it has the dot, and a row's title is heavier. */
    unread?: boolean
    /** Adds a button under the text, and what a press of it does: the first is the primary one, the others ghosts. */
    button?: [string, () => any]
    /** Adds something of the app's own to the actions, after what is there: a link, a menu's button. A notification has several actions, so a second call adds and does not replace. */
    action?: Child
    /** Adds elements under the description. */
    children?: Child | Child[]
    /** How it is drawn: a `NotificationVariant`, or a name the theme's recipe gives. */
    variant?: string
    /** What it is called to tooling that reads the tree, in place of its title. */
    label?: string
    /** What dismisses it says and is called: "Dismiss" by default. */
    closeLabel?: string
    /** What its dot is called to tooling that reads the tree: "Unread" by default. */
    unreadLabel?: string
    /** What a press of the notification does, given the press: it opens what it is about. The notification is pressed as a whole, a stop of Tab, and a button to what reads the tree; its own buttons are pressed apart from it. A second handler is called after the first. */
    onClick?: (event: MouseEvent) => void
    /** Called on a press of what dismisses it, which it has once it is given one. The app takes the notification out of what it lists. A second handler is called after the first. */
    onClose?: () => any
    /** Puts the notification in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this notification over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the box. What dismisses it is `<id>-close`, and its buttons `<id>-action-0`, `<id>-action-1`. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const Notification: (props: NotificationProps) => LurqElement

  /** lurq::ui's NotificationCenter, built from its own setters. */
  export interface NotificationCenterProps extends Omit<Modifiers, "offset" | "width" | "maxHeight" | "id"> {
    /** What `NotificationCenter` needs: its `open`. */
    open?: boolean | Signal<boolean>
    /** What `NotificationCenter` needs: its `anchor`. */
    anchor?: ElementRef
    /** What opens and closes it: the bell, a `Button` or a `Badge` with its count on one. It is put before the panel, is its anchor, and a press of it turns the signal. It says to what reads the tree whether the panel is open. */
    trigger?: Child
    /** What the panel is called, at its top and to tooling: "Notifications" by default. */
    title?: string
    /** Adds a notification under those it lists. It is drawn as a row. */
    item?: NotificationOptions
    /** Adds several notifications. */
    items?: NotificationOptions | NotificationOptions[]
    /** What stands in place of the list while there is nothing in it, in place of the icon and the words it draws: an `EmptyState` of the app's. */
    empty?: Child
    /** What it says while there is nothing in it: "No notifications" by default. */
    emptyText?: string
    /** What the control that marks all read says: "Mark all read" by default. */
    markAllReadLabel?: string
    /** What the control that clears the list says: "Clear all" by default. */
    clearLabel?: string
    /** What the row at the bottom says: "View all" by default. */
    viewAllLabel?: string
    /** Called on a press of "Mark all read", which the header has once it is given one: the app marks its notifications read. The control takes no press while none of them is unread. A second handler is called after the first. */
    onMarkAllRead?: () => any
    /** Called on a press of "Clear all", which the header has once it is given one: the app empties its list. The control takes no press while the list is empty. A second handler is called after the first. */
    onClear?: () => any
    /** Called on a press of the row at the bottom, "View all", which the panel has once it is given one, after the panel closed: the app goes to where all of them are. A second handler is called after the first. */
    onViewAll?: () => any
    /** What runs after a person closed the panel by a press outside it or Escape; not when the app sets the signal, and not on "View all". A second handler is called after the first. */
    onDismiss?: () => any
    /** Whether Escape closes the panel. `true` by default. */
    dismissOnEscape?: boolean
    /** Whether a press outside the panel and its bell closes it. `true` by default. */
    dismissOnOutsidePress?: boolean
    /** Which side of the bell the panel is on, and which edge of it it lines up with: under it, its end at the bell's end (`Placement::BottomEnd`), by default. */
    placement?: "topStart" | "top" | "topEnd" | "bottomStart" | "bottom" | "bottomEnd" | "leftStart" | "left" | "leftEnd" | "rightStart" | "right" | "rightEnd"
    /** How far the panel is from the bell, along the side it is on: the theme's smallest spacing by default. */
    offset?: Length
    /** What the panel does where there is no room for it on its side: goes to the other side, then is moved into the window, by default. */
    collision?: "none" | "clamp" | "flip" | "flipThenClamp"
    /** How wide the panel is, in place of what the theme gives it (360 in the design's). */
    width?: Length
    /** How high the list is at most before it scrolls, in place of what the theme gives it (360 in the design's). */
    maxHeight?: Length
    /** Draws the panel where it is declared, whether or not it is open, and not over the window beside its bell: for a panel that is part of a page, a gallery, a test. Its trigger is not drawn, and Escape and a press outside do not close it. */
    inline?: boolean
    /** What the panel is called to tooling that reads the tree, in place of its title. */
    label?: string
    /** Puts the notification center in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this notification center over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the panel. Its controls are `<id>-mark-all-read`, `<id>-clear` and `<id>-view-all`. */
    id?: string
  }
  export const NotificationCenter: (props: NotificationCenterProps) => LurqElement

  /** lurq::ui's NumberInput, built from its own setters. */
  export interface NumberInputProps extends Omit<Modifiers, "placeholder" | "size" | "disabled" | "onBlur" | "name" | "id" | "focusable"> {
    /** What `NumberInput` needs: its `value`. */
    value?: number | Signal<number>
    /** The least value. None where it is not given: Home then moves the caret, and a minus can be typed. */
    min?: number
    /** The greatest value. None where it is not given: End then moves the caret. */
    max?: number
    /** How far apart the values a step takes it to are, from the least: 1 where it is not given. Page Up and Page Down take ten. */
    step?: number
    /** How many decimals the value keeps and shows. Where it is not given, as many as the step has: none for whole steps, which then take no decimal separator. */
    precision?: number
    /** How the number is written: see `NumberFormat`. */
    format?: NumberFormatOptions
    /** Where the buttons are, or that there are none. */
    layout?: "split" | "stacked" | "bare"
    /** What the input says while it is empty. */
    placeholder?: string
    /** A `NumberInputSize`, or a size the theme's recipe names. */
    size?: string
    /** Whether what the input holds is wrong. Of invalid, warning and valid, the first that is set is the one shown. */
    invalid?: boolean
    /** Whether what the input holds is allowed with a caveat. */
    warning?: boolean
    /** Whether what the input holds was checked and is right. */
    valid?: boolean
    /** Whether the input can be read, selected and copied, and not changed: typing, the keys and the buttons do nothing. It is still a stop of Tab. */
    readOnly?: boolean
    /** Whether the input takes no input. */
    disabled?: boolean
    /** What the input is called, to what reads the tree. A field gives it its label. */
    label?: string
    /** Whether the input is as wide as what holds it, in place of the design's 132. */
    fullWidth?: boolean
    /** Called with the value each time a person changes it: as a number is typed, stepped, put right or emptied. Not called for what is already so. Each call adds a handler. */
    onChange?: (value0: number | null) => any
    /** Called with the value when a change is over, where the value is another than it was as it began: Enter or the focus leaving after typing, each step of a key, Home and End, and the release of a button held down, however many steps it took. Each call adds a handler. */
    onChangeEnd?: (value0: number | null) => any
    /** Called with the value when the focus leaves the input, after what was typed is put right: by Tab, by a press elsewhere, or by the app. Called whether or not the value changed, where a form checks it as the person leaves the field. Each call adds a handler. */
    onBlur?: (value0: number | null) => any
    /** What the button that steps up is called, to what reads the tree: "Increase" where it is not given. */
    increaseLabel?: string
    /** What the button that steps down is called, to what reads the tree: "Decrease" where it is not given. */
    decreaseLabel?: string
    /** Puts the input in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** The name the input's text has in the form it is in. A form's number (`FormHandle::number`) bound with `NumberInput::new` holds its value. */
    name?: string
    /** Styles one part of this input over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the control: what is typed in and focused. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const NumberInput: (props: NumberInputProps) => LurqElement

  /** lurq::ui's Outcome, built from its own setters. */
  export interface OutcomeProps extends Omit<Modifiers, "width" | "height" | "id"> {
    /** What `Outcome` needs: its `title`. */
    title?: string
    /** What came of it, which its mark and its colors say: an `OutcomeVariant`, or a variant the theme's recipe names. The mark of a variant that is none of these is the information sign. */
    variant?: string
    /** What it is called to what reads the tree, in place of its title. */
    label?: string
    /** More of it, under the title. */
    description?: string
    /** Another icon of the theme's set in the mark, in place of the variant's, still in the variant's colors; `None` for no mark. */
    icon?: string
    /** An element of the app's in place of the mark: an illustration, a picture. */
    media?: Child
    /** Adds each of `children` under the text, as `child` does. */
    children?: Child | Child[]
    /** Adds a button at the bottom, after those there: an outcome has several, the least first, the main one last. */
    action?: Child
    /** Adds each of `actions` at the bottom, as `action` does. */
    actions?: Child | Child[]
    /** Whether it is a box of its own, with a fill and an edge: it is unless told. One with none stands on a page or in a dialog. */
    bordered?: boolean
    /** A width of its own in place of the design's 300: `Length::Fill` for all of the room it is given. */
    width?: Length
    /** A height of its own, what it holds centred in it: `Length::Fill` for all of the room it is given. */
    height?: Length
    /** Puts it in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the root. */
    id?: string
  }
  export const Outcome: (props: OutcomeProps) => LurqElement

  /** lurq::ui's PageLoader, built from its own setters. */
  export interface PageLoaderProps extends Omit<Modifiers, "id"> {
    /** What `PageLoader` needs: its `title`. */
    title?: string
    /** What is being done meanwhile, under the title in the muted color: "Loading your workspace…". It describes the loader to tooling. */
    description?: string
    /** A spinner in place of the ring of 28, as it is given: its kind, its size and its color. It is no status of its own in the loader, which says what is being done. */
    spinner?: SpinnerOptions
    /** Puts the loader in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this loader over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the root. */
    id?: string
    children?: string | number | (string | number)[]
  }
  export const PageLoader: (props: PageLoaderProps) => LurqElement

  /** lurq::ui's Pagination, built from its own setters. */
  export interface PaginationProps extends Omit<Modifiers, "disabled" | "id" | "focusable"> {
    /** What `Pagination` needs: its `page`. */
    page?: number | Signal<number>
    /** What `Pagination` needs: its `pages`. */
    pages?: number
    /** The pages are those of `total` items, `page_size` to a page: in place of a number of pages, and with what the compact form says of them. */
    items?: [number, number]
    /** How many pages are drawn on each side of the current one, between the first and the last: 1 unless it is said. */
    siblings?: number
    /** Whether it is previous and next with where the list is, and no pages: "1–20 of 284 ‹ ›", for the footer of a table. */
    compact?: boolean
    /** Whether no button of it takes input. */
    disabled?: boolean
    /** What the pagination is called to what reads the tree: "Pagination" unless it is said. */
    label?: string
    /** What it says of where the list is, in place of its own "1–20 of 284" or "Page 3 of 12": in another language, or of other things. Said in the compact form, and in the full form too once it is given. */
    summaryText?: string
    /** What the button of the page before is called: "Previous page" unless told otherwise. */
    previousLabel?: string
    /** What the button of the page after is called: "Next page" unless told otherwise. */
    nextLabel?: string
    /** The word before the number in the name of a page's button: "Page", of "Page 3", unless told otherwise. */
    pageLabel?: string
    /** A select of how many to a page, after `label`, at the start: the pagination is then as wide as what holds it, with the select at one end and the pages at the other. The select is the app's, bound to its own signal; the pagination sizes its trigger. */
    pageSize?: [string, SelectOptions]
    /** Called with the page of each press, after the signal is set. */
    onChange?: (value0: number) => any
    /** Puts the pagination in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this pagination over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the whole. Its buttons have ids after it: `{id}-previous`, `{id}-next` and `{id}-page-3`. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const Pagination: (props: PaginationProps) => LurqElement

  /** lurq::ui's PanelHeader, built from its own setters. */
  export interface PanelHeaderProps extends Omit<Modifiers, "id"> {
    /** What `PanelHeader` needs: its `title`. */
    title?: string
    /** An element of the app's before the title: an icon, an avatar. */
    media?: Child
    /** A button at its end, after those it has: its icon, what it is called to tooling, and what a press runs. */
    button?: [string, string, () => any]
    /** The menu its "more" button opens, after its buttons: whether it is open is the app's, and `items` makes its items. */
    menu?: [boolean | Signal<boolean>, () => any]
    /** Called on a press of its close button, which it shows once this is given. A second handler is called after the first. */
    onClose?: () => any
    /** What its "more" button is called to tooling: "More" unless told. */
    moreLabel?: string
    /** What its close button is called to tooling: "Close" unless told. */
    closeLabel?: string
    /** The level of the heading it is to tooling: 2 unless told. */
    level?: number
    /** Puts it in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of it over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the bar. */
    id?: string
    children?: string | number | (string | number)[]
  }
  export const PanelHeader: (props: PanelHeaderProps) => LurqElement

  /** lurq::ui's PasswordInput, built from its own setters. */
  export interface PasswordInputProps extends Omit<Modifiers, "placeholder" | "size" | "disabled" | "onInput" | "name" | "id" | "focusable"> {
    /** What `PasswordInput` needs: its `value`. */
    value?: string | Signal<string>
    /** What the input says while it is empty. */
    placeholder?: string
    /** A glyph of the theme's set at the start of the box: a lock. */
    icon?: string
    /** An `InputSize`, or a size the theme's recipe names. */
    size?: string
    /** Whether the password is shown as it is typed, in place of its mask. */
    reveal?: boolean
    /** Shown while `revealed` is true, which the button turns. */
    bindReveal?: boolean | Signal<boolean>
    /** Called on a press of the button with whether the password is to be shown. A second handler is called after the first. */
    onReveal?: (value0: boolean) => any
    /** Whether the button that shows the password is drawn: it is unless the app says not. */
    revealButton?: boolean
    /** What the button is called to tooling while the password is hidden, in place of "Show password". */
    showLabel?: string
    /** What the button is called to tooling while the password is shown, in place of "Hide password". */
    hideLabel?: string
    /** The strength the meter under the input shows, with what it says of it. `None` draws no meter. */
    strength?: "weak" | "fair" | "good" | "strong" | null
    /** What the meter says of the strength, in place of "Strong password" and the others. */
    strengthText?: string
    /** Whether the password is being chosen, not entered: the platform may offer a strong one. */
    newPassword?: boolean
    /** Whether what the input holds is wrong. */
    invalid?: boolean
    /** Whether what the input holds is allowed with a caveat. */
    warning?: boolean
    /** Whether what the input holds was checked and is right. */
    valid?: boolean
    /** Whether the input can be read and not changed. A masked one cannot be copied either. */
    readOnly?: boolean
    /** Whether the input and its button take no input. */
    disabled?: boolean
    /** What the input is called, to what reads the tree. A field gives it its label. */
    label?: string
    /** Whether the input is as wide as what holds it, in place of the design's 260. */
    fullWidth?: boolean
    /** Called before an edit is made, with what the input will hold: a handler may refuse it. */
    onInput?: (value0: { oldValue?: string; newValue?: string }) => any
    /** The name the password has in the form it is in. */
    name?: string
    /** Puts the password input in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this password input over what the theme gives it. The box is styled with `input_rules`. */
    style?: [string, PartStyleOptions]
    /** Lays rules over the theme's recipe for the input it is made of: its box, its text, its placeholder. */
    inputRules?: RecipeOptions
    /** The id of the control: what is typed in and focused. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const PasswordInput: (props: PasswordInputProps) => LurqElement

  /** lurq::ui's PathField, built from its own setters. */
  export interface PathFieldProps extends Omit<Modifiers, "placeholder" | "size" | "disabled" | "onInput" | "name" | "id" | "focusable"> {
    /** What `PathField` needs: its `value`. */
    value?: string | Signal<string>
    /** What the path is the path of: what the system's dialog chooses when the button of a mounted field opens it, and what the field takes of what is dropped on it (a folder, or a file). Without it the button opens nothing: it tells `on_browse`, and what is dropped is taken whatever it is. */
    picks?: "folder" | "file" | "saveFile"
    /** The system's dialog as the button opens it: its title, the kinds of file it shows, the name a file to save starts with. It opens where the field's path is unless it is given a folder of its own. */
    dialog?: FileDialogOptions
    /** What the field says while it is empty. */
    placeholder?: string
    /** The glyph at the start of the box, by its name in the theme's set, in place of the folder (the file, for a field that picks one); or none, `icon(None)`. */
    icon?: string
    /** What the button says, and is called to tooling, in place of "Browse…". */
    browseLabel?: string
    /** The variant of the button that browses, with its looks at rest, under the pointer and held down: `Outline` unless told. The `Button` part is laid over it. */
    buttonVariant?: "primary" | "secondary" | "outline" | "ghost" | "destructive"
    /** Called on a press of the button, before the system's dialog opens where the field opens one. A second handler is called after the first. */
    onBrowse?: () => any
    /** Called with the path a person chose in the system's dialog, or dropped on the field, once it is set on the signal. Not for what is typed (`on_input`), nor for what the app sets. A second handler is called after the first. */
    onPick?: (value0: string) => any
    /** A `PathFieldSize`, or a size the theme's recipe names: the input's and the button's. Small unless told. */
    size?: string
    /** Whether the path is wrong. Of invalid, warning and valid, the first that is set is the one shown. */
    invalid?: boolean
    /** Whether the path is allowed with a caveat. */
    warning?: boolean
    /** Whether the path was checked and is right. */
    valid?: boolean
    /** Whether the path can be read, selected and copied, and not changed: the button takes nothing either. */
    readOnly?: boolean
    /** Whether the field and its button take no input. */
    disabled?: boolean
    /** What the field is called, to what reads the tree. A `Field` gives it its label. */
    label?: string
    /** Whether the field is as wide as what holds it, in place of the design's 440. */
    fullWidth?: boolean
    /** Called before an edit is made, with what the input will hold: a handler may refuse it. */
    onInput?: (value0: { oldValue?: string; newValue?: string }) => any
    /** Called with the path when Enter is pressed in the field: a path typed, to go to. */
    onSubmit?: (value0: string) => any
    /** The name the path has in the form it is in. */
    name?: string
    /** Puts the path field in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this path field over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the control: what is typed in and focused. The button has it with `-browse` after it. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const PathField: (props: PathFieldProps) => LurqElement

  /** lurq::ui's Persona, built from its own setters. */
  export interface PersonaProps extends Omit<Modifiers, "name" | "presence" | "size" | "id"> {
    /** What `Persona` needs: its `name`. */
    name?: string
    /** The line under the name, in the muted color: "Available · Kyiv". */
    description?: string
    /** Whether the person is there: the dot at the corner of the avatar. `None` leaves the avatar as it was given. */
    presence?: "online" | "away" | "busy" | "offline" | null
    /** What the dot says to tooling, in place of the presence's own word: see `Avatar::presence_label`. */
    presenceLabel?: string
    /** An avatar in place of the one the name gives: with a picture, an icon or a shape of its own. The persona gives it its size, and its presence where it has one. */
    avatar?: AvatarOptions
    /** A `PersonaSize`, or a size the theme's recipe names: the avatar's, 32 unless told, and the text to match. */
    size?: string
    /** Puts the persona in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this persona over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the persona's root. */
    id?: string
  }
  export const Persona: (props: PersonaProps) => LurqElement

  /** lurq::ui's PieChart, built from its own setters. */
  export interface PieChartProps extends Modifiers {
    /** What `PieChart` needs: its `names`. */
    names?: string | string[]
    /** What `PieChart` needs: its `series`. */
    series?: ChartSeriesOptions
    /** Whether it is a donut: a ring with a hole of 0.66 of its radius, as the board's Donut Chart, `Md` unless told a size. A pie, `Sm`, unless told. */
    donut?: boolean
    /** The color of each slice, in their order, a role of the palette or a color, in place of the theme's chart colors: for more slices than the five chart colors, or a slice whose color means something. */
    colors?: string | string[]
    /** What each item of the legend says after its slice's name: its share unless told. */
    legendValue?: "share" | "value" | "none"
    /** How a share, from 0 to 1, is written in the legend and to tooling: a whole percent unless told. */
    shareText?: (value0: number) => any
    /** The words a donut writes in its hole under the total of the slices shown (written with `value_text`): what the total is. Nothing in the hole unless told, as the board's; a pie has no hole to write in. */
    totalText?: string
  }
  export const PieChart: (props: PieChartProps) => LurqElement

  /** lurq::ui's PlayButton, built from its own setters. */
  export interface PlayButtonProps extends Omit<Modifiers, "disabled" | "size" | "id" | "focusable"> {
    /** Whether it plays: the glyph is then the pause one. */
    playing?: boolean
    /** Whether what it would play is still being fetched: a spinner for the glyph, and a press does nothing. */
    loading?: boolean
    /** Whether what it played has ended: the glyph is the one of playing again, and a press tells `true`. */
    replay?: boolean
    /** Whether it takes no input. */
    disabled?: boolean
    /** Its size, a `PlayButtonSize` or one the theme's recipe names. */
    size?: string
    /** What it stands on, a `PlayButtonVariant` or one the theme's recipe names. */
    variant?: string
    /** What it is called while a press would play: "Play" unless told. */
    playLabel?: string
    /** What it is called while a press would pause: "Pause" unless told. */
    pauseLabel?: string
    /** What it is called while a press would play again from the start: "Replay" unless told. */
    replayLabel?: string
    /** Called on a press, with what it is to be: playing if it was paused or had ended. A second handler is called after the first. Not called while it is loading or disabled. */
    onChange?: (value0: boolean) => any
    /** Puts the play button in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this play button over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the disc: what is pressed. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const PlayButton: (props: PlayButtonProps) => LurqElement

  /** lurq::ui's Popconfirm, built from its own setters. */
  export interface PopconfirmProps extends Omit<Modifiers, "offset" | "width" | "id"> {
    /** What `Popconfirm` needs: its `open`. */
    open?: boolean | Signal<boolean>
    /** What `Popconfirm` needs: its `anchor`. */
    anchor?: ElementRef
    /** What is pressed to ask: a button. It is put before the popconfirm, is its anchor, and a press of it turns the signal. */
    trigger?: Child
    /** The icon before the title: one of the theme's set in place of the warning sign, or `None` for no icon. */
    icon?: string
    /** The question: "Delete this file?". */
    title?: string
    /** More of it, under the title. */
    description?: string
    /** The button that confirms: its label ("Yes" when not given) and what it does after it closes the popconfirm. */
    confirm?: [string, () => any]
    /** The button that cancels: its label ("No" when not given) and what it does after it closes the popconfirm. Escape and a press outside run it too. */
    cancel?: [string, () => any]
    /** Whether what it confirms removes something or cannot be undone: the confirm button is destructive. */
    destructive?: boolean
    /** Which side of the anchor it is on: under it at its start by default, as a popover is. */
    placement?: "topStart" | "top" | "topEnd" | "bottomStart" | "bottom" | "bottomEnd" | "leftStart" | "left" | "leftEnd" | "rightStart" | "right" | "rightEnd"
    /** How far it is from its anchor, along the side it is on, as `Popover::offset`: the popover's by default. */
    offset?: Length
    /** What it does where there is no room for it on its side, as `Popover::collision`: the popover's by default. */
    collision?: "none" | "clamp" | "flip" | "flipThenClamp"
    /** How wide the panel is, in place of what the theme gives it. */
    width?: Length
    /** What the popconfirm is called to tooling that reads the tree, in place of its title. */
    label?: string
    /** What runs after a person closed the popconfirm by Escape or a press outside it, after what the cancel button runs; not on a press of either button, and not when the app sets the signal. A second handler is called after the first. */
    onDismiss?: () => any
    /** Whether Escape closes the popconfirm. `true` by default. */
    dismissOnEscape?: boolean
    /** Whether a press outside the popconfirm and its anchor closes it. `true` by default. */
    dismissOnOutsidePress?: boolean
    /** Draws the panel where the popconfirm is declared, whether or not it is open, and not over the window beside its anchor: for a gallery, a screenshot, a test. Its trigger is not drawn; its buttons still answer and set the signal to `false`. */
    inline?: boolean
    /** Puts the popconfirm in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this popconfirm over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the panel. */
    id?: string
  }
  export const Popconfirm: (props: PopconfirmProps) => LurqElement

  /** lurq::ui's Popover, built from its own setters. */
  export interface PopoverProps extends Omit<Modifiers, "offset" | "width" | "id"> {
    /** What `Popover` needs: its `open`. */
    open?: boolean | Signal<boolean>
    /** What `Popover` needs: its `anchor`. */
    anchor?: ElementRef
    /** What opens and closes the popover: a button. It is put before the popover, is its anchor, and a press of it turns the signal. While another popup is open a press of it closes that one and opens this one. It says to what reads the tree whether the popover is open. */
    trigger?: Child
    /** What the popover is about, at the top of it. */
    title?: string
    /** What it is for, under the title. */
    description?: string
    /** Adds several things the popover holds. */
    children?: Child | Child[]
    /** Which side of the anchor the popover is on, and which edge of it it lines up with. Under the anchor at its start by default. */
    placement?: "topStart" | "top" | "topEnd" | "bottomStart" | "bottom" | "bottomEnd" | "leftStart" | "left" | "leftEnd" | "rightStart" | "right" | "rightEnd"
    /** How far the popover is from its anchor, away from it on the side it is on: the theme's smallest spacing by default. Over its anchor too it is away from it, up: a negative offset moves it toward the anchor, over it. */
    offset?: Length
    /** How far the popover is moved along the edge of its anchor it stands on, besides `offset` away from it: toward the end over or under its anchor, and down beside it. A negative one moves it toward the start (up): a popover at the end of a bar, 12 in from the bar's end, is `placement(Placement::TopEnd)` and `cross_offset(-12.0)`. None by default. With `at` it is not used. */
    crossOffset?: Length
    /** What the popover does where there is no room for it on its side: goes to the other side, then is moved into the window, by default. */
    collision?: "none" | "clamp" | "flip" | "flipThenClamp"
    /** Keeps the popover inside the box of `element` besides the window, a column it belongs in: where its collision flips and clamps it, it does so in that box too (`Overlay::within`). */
    within?: ElementRef
    /** Keeps the popover inside the box of `element` less `inset` on each side, as `within` keeps it in the box: a popover that ends 12 or more before the end of the column it belongs in is `within_inset(column, Padding::new().right(12.0))`, and with `CollisionStrategy::Clamp` it moves back toward the start just as far as that takes. */
    withinInset?: [ElementRef, Edges]
    /** Places the popover by the box of `element` in place of its anchor's, as it was last laid out: at its placement of that box, and flipped and clamped there. The anchor stays its trigger and where the focus goes back. A popover over a status bar and at its end, opened by an item of the bar (`Overlay::placed_by`). */
    placedBy?: ElementRef
    /** A point of the window, in logical pixels, that the popover stands at in place of its anchor: down and toward the end from it, `offset` away on both axes, and on the other side where the window has no room (`Overlay::at`). The placement is not used. `None`, the default, places it by its anchor. */
    at?: [number, number] | null
    /** How wide the panel is, in place of what the theme gives it. */
    width?: Length
    /** Whether the popover asks something that has to be answered: an `alertdialog`, and not a `dialog`, to tooling that reads the tree. */
    alert?: boolean
    /** What the popover is called to tooling that reads the tree, in place of its title: for one whose title is drawn by what it holds and not given to `Popover::title`. */
    label?: string
    /** What the popover is described by to tooling that reads the tree. */
    described?: string
    /** What runs after a person closed the popover by a press outside it or Escape; not when the app sets the signal. A second handler is called after the first. */
    onDismiss?: () => any
    /** Whether Escape closes the popover. `true` by default. */
    dismissOnEscape?: boolean
    /** Whether a press outside the popover and its anchor closes it. `true` by default. */
    dismissOnOutsidePress?: boolean
    /** Whether its anchor is the trigger of a dropdown, which a press opens: while another popup is open, a press of the anchor closes that one and goes on to the anchor, so one press switches from one to the other. `true` by default. `false` for a popover the app opens by itself (a question at a card, a popover at a row's pointer), whose anchor a press does something else to: a press of the anchor while another popup is open then only closes that one, as a press elsewhere does. */
    switchOnAnchorPress?: boolean
    /** Whether the popover leaves the focus where it is as it opens, in the app's field or panel, in place of taking it: a list of choices under a field being typed in, a calendar whose keys the app reads where it keeps the focus (`Calendar::keys`). A press outside it then closes it, where it closes it, and goes on to what it was on. `false` by default: the focus goes into the popover and back as it closes. */
    keepsFocus?: boolean
    /** Draws the panel where the popover is declared, whether or not it is open, and not over the window beside its anchor: for a gallery, a screenshot, a test. Its trigger is not drawn, and Escape and a press outside do not close it. */
    inline?: boolean
    /** Puts the popover in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this popover over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the panel. */
    id?: string
  }
  export const Popover: (props: PopoverProps) => LurqElement

  /** lurq::ui's Presence, built from its own setters. */
  export interface PresenceProps extends Omit<Modifiers, "presence" | "size" | "id"> {
    /** What `Presence` needs: its `presence`. */
    presence?: "online" | "away" | "busy" | "offline"
    /** The size of the avatar whose dot this is: an `AvatarSize`, or a size the theme's recipe for an avatar names. The dots are 6, 8, 10, 12 and 14. */
    size?: string
    /** What the dot is called to tooling that reads the tree, in place of the presence's own word. */
    label?: string
    /** Puts the dot in a state the theme's recipe for an avatar names, or takes it out. */
    state?: [string, boolean]
    /** Styles a part of the avatar's recipe for this dot over what the theme gives it: `AvatarPart::Presence` is the dot. */
    style?: [string, PartStyleOptions]
    /** Its `id`. */
    id?: string
  }
  export const Presence: (props: PresenceProps) => LurqElement

  /** lurq::ui's Progress, built from its own setters. */
  export interface ProgressProps extends Omit<Modifiers, "size" | "width" | "id"> {
    /** What `Progress` needs: its `value`. */
    value?: number
    /** The least value: none of the work done. 0 when not given. */
    min?: number
    /** The greatest value: the whole of the work. 1 when not given: the value is then a fraction of one. */
    max?: number
    /** A `ProgressVariant`, or a variant the theme's recipe names. */
    variant?: string
    /** A `ProgressSize`, or a size the theme's recipe names. */
    size?: string
    /** What the work is, over the start of the rail, and what the progress is called. */
    label?: string
    /** Whether the label is said to tooling and not drawn: a bar whose work the text beside it already says. */
    labelHidden?: boolean
    /** The line under the rail: what is left, or what the work is doing, "2 minutes left". It describes the bar to tooling. */
    description?: string
    /** Whether the value is said over the end of the rail: as a percentage, or as `Progress::value_text` writes it. A progress that does not know how far it is says none. Off unless told, as the design's bar draws none; a `RingProgress` says its value unless told, as the design's ring does. */
    showValue?: boolean
    /** Writes the value as the app does, given the value as it is: `|done| format!("{done} of 128")`. Not given, its share of the range as a percentage, "62%". It is what tooling reads of the value too. */
    valueText?: (value0: number) => any
    /** Whether it is the thin bar across the top of a window or of a surface: 3 high, with no rail under what is filled, as wide as what holds it. Put it first in what it is the top of. */
    topBar?: boolean
    /** How wide the progress is: 240 when not given, and all the room there is for a top bar. */
    width?: Length
    /** Puts the progress in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this progress over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the root: the progress with its label. */
    id?: string
  }
  export const Progress: (props: ProgressProps) => LurqElement

  /** lurq::ui's ProgressDialog, built from its own setters. */
  export interface ProgressDialogProps extends Omit<Modifiers, "width" | "id"> {
    /** What `ProgressDialog` needs: its `open`. */
    open?: boolean | Signal<boolean>
    /** An icon of the theme's set before the title: what kind of work it is. */
    icon?: string
    /** What is being done: "Copying 128 items". It is also what the dialog is called to tooling that reads the tree. */
    title?: string
    /** A line more of it, under the title: where from, where to, which file. */
    description?: string
    /** What the dialog is called to tooling that reads the tree, over its title. */
    label?: string
    /** How far the work is, of the greatest value: a fraction of one unless `ProgressDialog::max` says otherwise. Without one the work's end is not known. */
    value?: number
    /** The greatest value: the whole of the work. 1 when not given. */
    max?: number
    /** Says how much is done as the app does, given the value and the greatest: "42 of 128". A percentage when not given. */
    format?: (value0: number, value1: number) => any
    /** What the app says of the rest of the work, under the end of the bar: "about 2 min left". */
    status?: string
    /** A text a person opens to see more, under the footer: the file being copied, a log. It is open while `open` holds `true`, and its trigger at the start of the footer turns it. */
    detail?: [string, boolean | Signal<boolean>]
    /** The label of what opens the detail: "Details" when not given. */
    detailLabel?: string
    /** Adds a button of the app's before the cancel one, after those already there: "Pause". It does not close the dialog. */
    button?: [string, () => any]
    /** What the cancel button does: the dialog has one only with this. It does not close the dialog; the app does, once the work has stopped. A second handler runs after the first. */
    onCancel?: () => any
    /** The label of the cancel button: "Cancel" when not given. */
    cancelLabel?: string
    /** A width of its own over the board's 420: logical pixels, or any `Length`. */
    width?: Length
    /** Draws the panel where the dialog is declared, whether or not it is open, without the veil: for a gallery, a screenshot, a test. */
    inline?: boolean
    /** Puts the dialog in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this dialog over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the panel. */
    id?: string
  }
  export const ProgressDialog: (props: ProgressDialogProps) => LurqElement

  /** lurq::ui's PropertyGrid, built from its own setters. */
  export interface PropertyGridProps extends Omit<Modifiers, "height" | "disabled" | "id" | "focusable"> {
    /** The header over the categories, with this title: "Properties", which the design writes in capitals. */
    title?: string
    /** What stands at the end of the header: its buttons. */
    trailing?: () => any
    /** Adds a category after those it has. */
    category?: PropertyCategoryOptions
    /** Adds categories after those it has. */
    categories?: PropertyCategoryOptions | PropertyCategoryOptions[]
    /** The width of the names, in place of the board's 84: where the mounted grid's divider starts. */
    nameWidth?: number
    /** The height of the grid, its rows scrolling in it: a long inspector's. Mounted, it builds only the rows in view and those near them, the keys reaching every row. */
    height?: Length
    /** What the grid is called to what reads the tree: its title, else "Properties". */
    label?: string
    /** Whether every value is read and not changed. */
    readOnly?: boolean
    /** Whether nothing in it takes input, dimmed. */
    disabled?: boolean
    /** Whether it is as wide as what holds it, in place of the board's 300: an inspector's column. */
    fullWidth?: boolean
    /** Called with the id of a property a person changed (its `id`, else its name), after its value is set: at once for a box, a choice, a color, a slider and a number, as each edit is made for a text, and as its reset is pressed. Not when the app sets a value. A second handler is called after the first. */
    onChange?: (value0: string) => any
    /** Puts the grid in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this grid over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the grid. A category's row is `<id>-<category's id or title>`, a property's `<id>-<property's id or name>`, its editor's holder `<id>-<property>-editor`, its reset `<id>-<property>-reset`, the divider `<id>-divider`. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const PropertyGrid: (props: PropertyGridProps) => LurqElement

  /** lurq::ui's QrCode, built from its own setters. */
  export interface QrCodeProps extends Omit<Modifiers, "id"> {
    /** What `QrCode` needs: its `text`. */
    text?: string
    /** How much of the code can be lost and it still read: `Medium` unless the app says another. A code with a logo is made at `High` whatever this says. */
    level?: "low" | "medium" | "quartile" | "high"
    /** How many modules of light the code has around it inside the card's padding: none unless the app says. The card's padding of 10 is light already, and is the quiet zone a phone needs where the modules are small; a code of large modules, or one printed on a page, takes a quiet zone of 2 to 4. */
    quietZone?: number
    /** The side of the code, its card and padding included: 160 unless the app or a recipe says another. The modules are as large as fit in whole logical pixels, and the code stands in the middle of what is left. */
    length?: Length
    /** A logo over the middle of the code, in a well of the light fill: the code is made at the highest level, which still reads with a fifth of its side covered. The well is that fifth, or the logo's size with its padding where the logo is larger: a logo larger than a fifth of the side may leave a code no phone reads. */
    media?: Child
    /** What tooling calls the code: the locale's "QR code" unless the app says what it is for ("Pair your phone"). */
    label?: string
    /** Puts the code in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this code over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the root. */
    id?: string
    children?: string | number | (string | number)[]
  }
  export const QrCode: (props: QrCodeProps) => LurqElement

  /** lurq::ui's RadarChart, built from its own setters. */
  export interface RadarChartProps extends Modifiers {
    /** What `RadarChart` needs: its `axes`. */
    axes?: string | string[]
    /** What `RadarChart` needs: its `series`. */
    series?: ChartSeriesOptions | ChartSeriesOptions[]
  }
  export const RadarChart: (props: RadarChartProps) => LurqElement

  /** lurq::ui's Radio, built from its own setters. */
  export interface RadioProps extends Omit<Modifiers, "disabled" | "id" | "focusable"> {
    /** What `Radio` needs: its `label`. */
    label?: string
    /** Whether the radio is its mark alone. Its label stays what it is called. */
    labelHidden?: boolean
    /** Whether the label goes on to more lines within the width the radio is given, the mark beside its first line and centered on it: a label that may be long. The radio is then no wider than what holds it. Not unless told: the label is on one line. */
    labelWraps?: boolean
    /** Whether the mark and its label are one control: what is pressed, focused and ringed is the whole of them, one stop of Tab, and its id is on the whole, the mark, the dot, the label and the count named after it (`x-mark`, `x-dot`, `x-label`, `x-count`), the element ref referring to the whole. Not unless told: the mark is what is pressed, and has the id. */
    whole?: boolean
    /** Whether the radio is its mark alone: the round mark with its dot while it is selected, in the recipe's parts and states, for a row that is pressed as a whole (a choice among grouped rows). It takes no press, no focus and no stop of Tab, has no label and no count, and is hidden from what reads the tree: the row around it is the control, and says that it is chosen. Its id and its element ref are on the mark, its dot `x-dot`. Not unless told. */
    markOnly?: boolean
    /** A number after the label: how many things the choice holds. "24", "99+". */
    count?: string
    /** Refers to the mark, what is pressed, once it is laid out: what a popup the radio opens hangs from. */
    elementRef?: ElementRef
    /** Whether the radio is the one of several that is selected. */
    selected?: boolean
    /** Whether what the radio is part of was answered wrongly, or not at all. */
    invalid?: boolean
    /** Whether the radio takes no input. */
    disabled?: boolean
    /** Puts the radio in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Called on a press of the radio while it is not selected, with what it is to be: selected, `true`. A press of the one selected calls nothing. A second handler is called after the first. */
    onChange?: (value0: boolean) => any
    /** Styles one part of this radio over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the mark: what is pressed. The id of the whole where it is `whole`. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
    children?: string | number | (string | number)[]
  }
  export const Radio: (props: RadioProps) => LurqElement

  /** lurq::ui's RadioCard, built from its own setters. */
  export interface RadioCardProps extends Omit<Modifiers, "focusable"> {
    /** What `RadioCard` needs: its `title`. */
    title?: string
    /** Whether the card is the one of several selected: the dot in its mark, and its edge in the primary color. */
    selected?: boolean
    /** Called on a press of the card while it is not selected, with what it is to be: selected, `true`. A press of the one selected calls nothing. A second handler is called after the first. */
    onChange?: (value0: boolean) => any
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
    children?: string | number | (string | number)[]
  }
  export const RadioCard: (props: RadioCardProps) => LurqElement

  /** lurq::ui's RangeSlider, built from its own setters. */
  export interface RangeSliderProps extends Modifiers {
    /** What `RangeSlider` needs: its `values`. */
    values?: ([number, number]) | Signal<[number, number]>
    /** Called each time a person changes either value, with the two, the low one first: as a drag moves a thumb, a press on the track, a key. Not called when the app sets the signal. Each call adds a handler. */
    onChange?: (value0: [number, number]) => any
    /** Called when an interaction is over, with the two values as they then are, where they are others than they were as it began: the drag let go, the press on the track or the key's step made. Each call adds a handler. */
    onChangeEnd?: (value0: [number, number]) => any
  }
  export const RangeSlider: (props: RangeSliderProps) => LurqElement

  /** lurq::ui's Reveal, built from its own setters. */
  export interface RevealProps extends Omit<Modifiers, "id" | "focusable"> {
    /** What `Reveal` needs: its `open`. */
    open?: boolean
    /** What `Reveal` needs: its `content`. */
    content?: Child
    /** Puts the reveal in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this reveal over what the theme gives it: its time, a padding round what it holds. */
    style?: [string, PartStyleOptions]
    /** Its `id`. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
    children?: string | number | (string | number)[]
  }
  export const Reveal: (props: RevealProps) => LurqElement

  /** lurq::ui's RichTextEditor, built from its own setters. */
  export interface RichTextEditorProps extends Omit<Modifiers, "placeholder" | "disabled" | "name" | "id" | "focusable"> {
    /** What `RichTextEditor` needs: its `value`. */
    value?: string | Signal<string>
    /** Called with the document after each change a person makes: typing, a tool, a key, undo. Not when the app sets the signal. Bound, the signal is set first. A second handler is called after the first. */
    onChange?: (value0: string) => any
    /** Called with a link's target when the link is followed: the app opens it. In an editor that takes changes a link is followed by a click with Ctrl held (Cmd on a Mac), and a plain click places the caret. In one that takes none (`read_only`) a link is followed as a `Markdown` document's is: by a plain press, and by Enter while it has the focus. There each link is a stop of Tab under the pointer's cursor, and a press on it is the link's alone: it moves neither the caret nor the selection, and what is around the editor is not told of the click. The handler runs inside the input's dispatch, so `is_synthetic_input` tells a person's press from synthetic input. */
    onLinkClick?: (value0: string) => any
    /** Called when a person asks for a link beside what is open, in place of following it, in an editor that takes no change, as `MarkdownProps::on_link_open_aside` is for a document: a middle press, or a press or Enter with Ctrl (Cmd on a Mac) or Shift held. An app with tabs opens the link in a new one. It is given the link (its `destination` is the target, its `text` the words, its `index` its place among the document's links) and the press, with its button and its keys. Such a press is its alone: `on_link_click` is not called. Without it a middle press does nothing, and a press with a key follows the link. A second call takes the place of the first. */
    onLinkOpenAside?: (value0: { destination?: string; title?: string; text?: string }, value1: MouseEvent) => any
    /** Decides how each link is shown, by the link, as `MarkdownProps::link_presentation` does for a document: one closure serves both. It is called once for each link as the editor is built, with the link's target (`destination`), its title, its words and its place among the document's links; wiki links go through it as the others do. Without it every link is in the theme's look (`ThemeTextMarks::link`). */
    linkPresentation?: (value0: { destination?: string; title?: string; text?: string }) => any
    /** Told where the caret is each time it moves or the selection changes while the editor has the focus: a click, a drag that selects, a key, select-all, a tool and the app's own `RichTextController::select`, as `TextInput::on_caret` tells it. What a bar of the app's that floats over the selection is drawn again on, with `TextInputController::selection_bounds`. */
    onCaret?: (value0: { caret?: number; anchor?: number; line?: number; column?: number }) => any
    /** What the image tool does: with it the bar has the tool (`RichTextTool::Image`) unless `Self::tools` leaves it out. The app asks for a picture (the system's dialog for a file, a panel of its own) and puts it in the text with `RichTextController::insert_picture`. */
    onImage?: () => any
    /** What is drawn for a picture of the document, in place of a `Picture` of its source: `element` is given the picture's record (its source, its label, its width) and builds the element. An app whose pictures are not files or addresses (bytes it holds, a resource, a key of its own store) draws them here. The element is laid out in the room the text has and takes the room it needs in its row; the pointer and the focus do not reach what it holds. */
    picture?: (value0: { kind?: "picture" | "markdown" | "code" | "view"; at?: number; source?: string; label?: string }) => any
    /** What is done with a picture pasted as pixels: a screenshot, an image copied in another app. `keep` is given the pixels, keeps them where the app keeps its pictures (a file it writes, a store of its own), and answers with the source the document is to name them by; the editor puts a picture of that source at the caret, as one step of the undo. `None` puts nothing in. Without it a paste of pixels does nothing: a document names its pictures and holds no pixels itself. A second call takes the place of the first. */
    onPasteImage?: (value0: { width?: number; height?: number; rgba?: Source }) => any
    /** The app's handle on the editor: its tools' commands, run from outside it. */
    controller?: RichTextControllerOptions
    /** What the box shows while it holds nothing. */
    placeholder?: string
    /** What an empty block says while the caret is in it, as a block editor draws it: *Type / for blocks* in a new paragraph after Enter, or on an empty line between two others. It is in the block's own type, in the placeholder's role, where its text would stand, and changes neither the block's height nor the caret's place; nothing is selected or copied of it. While the whole document is empty the `placeholder` is drawn in place of it, where there is one. See `InputBlockPlaceholder`. */
    blockPlaceholder?: string
    /** Whether the `block_placeholder` is drawn in every empty block, with the focus or without it, and not only in the one the caret is in. Off unless told. */
    blockPlaceholderInEveryEmptyBlock?: boolean
    /** What the editor is called, to what reads the tree. It draws nothing: the label a person reads is its field's, which gives the editor this name unless it has its own. */
    label?: string
    /** Whether its selection stays painted while another element has the focus, as `TextInput::keep_selection` says: a toolbar of the app's over the selected words takes the focus and the words stay marked. Off unless told. `RichTextController::input` gives where they are (`TextInputController::selection_bounds`). */
    keepSelection?: boolean
    /** The rows of body text the box shows at least, while it holds less, and at most, before its text scrolls: 6 and 16 unless told. */
    rows?: [number, number]
    /** The tools of the bar, in the order given: a line stands between two of different groups (the style, the marks, the blocks, the link and the image, the history), and the history stands at the bar's end. */
    tools?: ("style" | "bold" | "italic" | "underline" | "strikethrough" | "bullet" | "ordered" | "quote" | "checklist" | "divider" | "table" | "code" | "link" | "image" | "undo" | "redo") | ("style" | "bold" | "italic" | "underline" | "strikethrough" | "bullet" | "ordered" | "quote" | "checklist" | "divider" | "table" | "code" | "link" | "image" | "undo" | "redo")[]
    /** Whether the editor has its bar of tools: it has unless told. Without it the keys still format. */
    toolbar?: boolean
    /** Whether the editor has the row under its box, which says that Markdown shortcuts are on and counts the words: it has unless told. */
    footer?: boolean
    /** Whether what is typed as Markdown becomes what it says (`## ` a heading, `**bold**` bold): it does unless told. */
    markdownShortcuts?: boolean
    /** What the bar over a block of code says for its language, in place of the fence's word: `label` is given the word (`bash`) and answers with the name to show (*Bash*), as a `CodeBlock`'s `title` names its card. The document keeps the word. A block with no language has no bar either way. */
    codeBarLabel?: (value0: string) => any
    /** Draws each block of code as a `CodeBlock` draws it, by what the block lurq builds for it is given by `blocks`, as `MarkdownProps::code_blocks` gives a document's: one closure serves both, and a document read in a `Markdown` and in an editor that takes no change has its blocks of code as high in the one as in the other. `blocks` is given the block (its code, its language) with the run's code and language, and what it returns is drawn: */
    codeBlocks?: (value0: {  }, value1: { code?: string; language?: string }) => any
    /** A string that opens a list of links as it is typed (`[`, `KON-`), anchored under it and narrowed by what is typed after it. Up and Down move the offer Enter (or Tab) chooses, a click chooses one, and Escape puts the list away while the caret stays after that trigger. A choice puts a link in place of the trigger and what was typed after it, as one step of the undo: a link of the document, which [`on_link_click` is told of and Markdown writes, a wiki link where the trigger or the offer says so. The list closes when the caret leaves what was typed. A trigger opens nothing in a block or a run of code, in a link, or in an editor that takes no change. Any number of triggers; a second of the same string takes the place of the first. */
    linkTrigger?: LinkTriggerOptions
    /** Turns wiki links on: `title` gives the title of a link's target (a page's, by its slug), `None` where it has none. A paste of Markdown that has `[target]` or `[target|words]` in it puts them in as wiki links, each with its words or else its title. A document is read with them by `RichText::from_markdown_with_wiki_links`, given the same `title`, and `RichText::to_markdown` writes them back as they were: a link whose words are still the title it was read with as `[target]`. */
    wikiLinks?: (value0: string) => any
    /** Fills behind ranges of the document's text, as `MarkdownProps::highlights` gives a document that is read: what a teammate's version changed, the matches of a search. One fill per laid-out row a range covers, each in its own color, with its padding, its radius and its edge, over a mark's own fill and a block of code's and under the selection and the glyphs; the text is not moved. Ranges are in bytes of the editor's text (`RichText::text`), and may run over several paragraphs. They are the app's to find again after an edit: see `TextInput::highlights`. */
    highlights?: TextHighlightOptions | TextHighlightOptions[]
    /** Whether what it holds is wrong. Of invalid, warning and valid, the first that is set is the one shown. */
    invalid?: boolean
    /** Whether what it holds is allowed with a caveat. */
    warning?: boolean
    /** Whether what it holds was checked and is right. */
    valid?: boolean
    /** Whether it can be read, selected and copied, and not changed: its tools take no input. */
    readOnly?: boolean
    /** When it is scrolled into view as it takes the focus: with the on-screen keyboard unless told otherwise, so that a focus the app asks for leaves its page where it is read. See `RevealOnFocus`. */
    revealOnFocus?: "withKeyboard" | "always" | "never"
    /** Whether it takes no input. */
    disabled?: boolean
    /** Whether the editor is as wide as what holds it, in place of the design's 560. */
    fullWidth?: boolean
    /** What the style of a heading is called, told its level: "Heading 2" by default. */
    headingText?: (value0: number) => any
    /** What the footer says of the count of words, told the count: "18 words" by default. */
    countText?: (value0: number) => any
    /** The name the document has in the form the editor is in: its value there is the document as Markdown. */
    name?: string
    /** Puts the editor in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this editor over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the editor. The box that is typed in has this id with `-content` after it, the bar `-toolbar`, a tool `-bold`, `-italic`, `-underline`, `-strikethrough`, `-bullet`, `-ordered`, `-quote`, `-code`, `-link`, `-image`, `-undo` and `-redo`, the style's control `-style`, the footer's count `-count`, and the field of a link `-link-field`. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const RichTextEditor: (props: RichTextEditorProps) => LurqElement

  /** lurq::ui's RingProgress, built from its own setters. */
  export interface RingProgressProps extends Omit<Modifiers, "size" | "id"> {
    /** What `RingProgress` needs: its `value`. */
    value?: number
    /** The least value: none of the work done. 0 when not given. */
    min?: number
    /** The greatest value: the whole of the work. 1 when not given. */
    max?: number
    /** A `ProgressVariant`, or a variant the theme's recipe names. */
    variant?: string
    /** A `ProgressSize`, or a size the theme's recipe names. */
    size?: string
    /** What the ring is called, to what reads the tree. The board draws no text beside a ring. */
    label?: string
    /** Whether the value is said in the middle: as a percentage, or as `RingProgress::value_text` writes it. It is unless told otherwise, as the design's ring says it; a `Progress` bar says none unless told. */
    showValue?: boolean
    /** Writes the value as the app does, given the value as it is. Not given, its share of the range as a percentage. */
    valueText?: (value0: number) => any
    /** Puts the ring in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this ring over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the root. */
    id?: string
  }
  export const RingProgress: (props: RingProgressProps) => LurqElement

  /** lurq::ui's ScatterChart, built from its own setters. */
  export interface ScatterChartProps extends Modifiers {
    /** What `ScatterChart` needs: its `series`. */
    series?: ChartSeriesOptions | ChartSeriesOptions[]
    /** Whether the straight line that fits the first series shown best (by least squares) is drawn over the points, from its least x to its most: what the others stand apart from. */
    trend?: boolean
    /** How a number on the axis across is written, under the plot and in a tooltip: `2k`. As every other number unless told (`value_text`). */
    xText?: (value0: number) => any
  }
  export const ScatterChart: (props: ScatterChartProps) => LurqElement

  /** lurq::ui's ScrollArea, built from its own setters. */
  export interface ScrollAreaProps extends Omit<Modifiers, "width" | "height" | "maxHeight" | "id" | "focusable"> {
    /** What scrolls, after what the area has. */
    children?: Child | Child[]
    /** Which way it scrolls: down (the default), across, or `ScrollAreaOrientation::Both`. */
    orientation?: "vertical" | "horizontal" | "both"
    /** When its bars show: while the content overflows (the default), always, under the pointer, only while it scrolls, or never. */
    scrollbars?: "auto" | "always" | "hover" | "scrolling" | "never"
    /** Whether its bars stand in a lane of their own beside the content, as the board's list has it, and not over the content's edge. The lane is kept while a bar fades. */
    gutter?: boolean
    /** Whether what scrolls across is laid out at least as wide as the area: items that grow share the room there is, and scroll sideways only once they need more. Of an area that scrolls across. */
    fillWidth?: boolean
    /** The app's `ScrollState`: where the content is scrolled to, read and set by the app. */
    scrollState?: Native<"scroll state">
    /** What the area is called to what reads the tree: it is a region of that name, and a stop of Tab whose keys scroll it. */
    label?: string
    /** How wide it is: a number, a share of what holds it, or what fills it. */
    width?: Length
    /** How high it is: a number, a share of what holds it, or what fills it. */
    height?: Length
    /** The most it is high: as high as its content up to this, and scrolling past it. */
    maxHeight?: Length
    /** Puts the area in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this area over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** Its `id`. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const ScrollArea: (props: ScrollAreaProps) => LurqElement

  /** lurq::ui's SearchField, built from its own setters. */
  export interface SearchFieldProps extends Omit<Modifiers, "placeholder" | "refElement" | "onInput" | "size" | "disabled" | "name" | "id" | "focusable"> {
    /** What `SearchField` needs: its `value`. */
    value?: string | Signal<string>
    /** What the field says while it is empty. */
    placeholder?: string
    /** The key that reaches the field, shown at its end while it is empty: `/`, `Ctrl K`. The app binds the key. */
    shortcut?: string
    /** What the clear button is called to tooling, in place of "Clear search": in another language. */
    clearLabel?: string
    /** Whether the field has its clear button while it holds something, and Escape empties it: on unless the app says otherwise, a search field being what is emptied to search again. */
    clearable?: boolean
    /** The icon before the text, in place of the search icon, or none: `icon(None)`. */
    icon?: string
    /** The ref of the field's text input: what the app focuses on the key the hint shows (`ctx.focus`). */
    refElement?: ElementRef
    /** Called on Enter with what the field holds. The focus stays in the field. A second handler is called after the first. */
    onSubmit?: (value0: string) => any
    /** Called before an edit is made, with what the field will hold: a handler may refuse it. */
    onInput?: (value0: { oldValue?: string; newValue?: string }) => any
    /** An `InputSize`, or a size the theme's recipe names. */
    size?: string
    /** Whether what the field holds is wrong. */
    invalid?: boolean
    /** Whether what the field holds is allowed with a caveat. */
    warning?: boolean
    /** Whether what the field holds was checked and is right. */
    valid?: boolean
    /** Whether the field can be read and not changed: it has no clear button, and Escape does not empty it. */
    readOnly?: boolean
    /** Whether the field takes no input. */
    disabled?: boolean
    /** What the field is called, to what reads the tree. A field gives it its label. */
    label?: string
    /** Whether the field is as wide as what holds it, in place of the design's 280. */
    fullWidth?: boolean
    /** The name the query has in the form it is in. */
    name?: string
    /** Puts the search field in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this search field over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** Lays rules over the theme's recipe for the input it is made of, and over what the field says of it. */
    inputRules?: RecipeOptions
    /** The id of the control: what is typed in and focused. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const SearchField: (props: SearchFieldProps) => LurqElement

  /** lurq::ui's SeekBar, built from its own setters. */
  export interface SeekBarProps extends Omit<Modifiers, "size" | "disabled" | "id" | "focusable"> {
    /** What `SeekBar` needs: its `position`. */
    position?: number | Signal<number>
    /** What `SeekBar` needs: its `duration`. */
    duration?: number
    /** How far what is played is loaded, in seconds from its start: drawn between what is played and the rest. */
    buffered?: number
    /** Where the chapters start, in seconds: the bar is cut there. The first starts at 0, given or not. */
    chapters?: number | number[]
    /** How many seconds an arrow key moves it: 5 unless told. */
    step?: number
    /** Whether it stands over a picture: white, the same in a light and a dark theme. */
    onMedia?: boolean
    /** Whether nothing is loaded: the track alone, with nothing played or loaded and no thumb, and it takes no input. A player draws it while it loads and after an error. */
    empty?: boolean
    /** Whether what plays is a live stream with nothing to go back in: the bar is full with the thumb at its end, and a press and the keys tell nothing. It is no stop of Tab. */
    live?: boolean
    /** A `SeekBarSize`, or a size the theme's recipe names: `SeekBarSize::Lg` on a phone. */
    size?: string
    /** What it is called, to what reads the tree: "Seek" unless told. */
    label?: string
    /** Whether it takes no input: half its opacity, and nothing of what is loaded. */
    disabled?: boolean
    /** Called with the position, in seconds, each time a person moves it. Each call adds a handler. */
    onChange?: (value0: number) => any
    /** Called with the position, in seconds, when a drag is let go or a key's step is made, where it moved. Each call adds a handler. */
    onChangeEnd?: (value0: number) => any
    /** Called with the time under the pointer, in seconds, as the pointer moves over a mounted bar, and with `None` when it leaves. Each call adds a handler. */
    onHover?: (value0: number | null) => any
    /** What shows the moment under the pointer, given its time in seconds: a frame of the video, shown in a frame of 128 by 72 over the time. Shown by a mounted bar. */
    preview?: (value0: number) => any
    /** Puts the bar in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this bar over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of what is dragged and focused. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const SeekBar: (props: SeekBarProps) => LurqElement

  /** lurq::ui's SelectionMarquee, built from its own setters. */
  export interface SelectionMarqueeProps extends Omit<Modifiers, "disabled" | "id"> {
    /** What `SelectionMarquee` needs: its `child`. */
    child?: Child
    /** The state of the scroll container the surface is in: the rectangle keeps its start on the content while the container scrolls under the drag, by the wheel or at its edge. */
    scroll?: Native<"scroll state">
    /** Called once with the rectangle as a drag becomes a marquee: where the app keeps what was selected before it. A second handler is called after the first. */
    onStart?: (value0: { x?: number; y?: number; width?: number; height?: number; mode?: string }) => any
    /** Called with the rectangle each time it changes, after `on_start`: as the pointer moves, and as the surface scrolls under it. */
    onChange?: (value0: { x?: number; y?: number; width?: number; height?: number; mode?: string }) => any
    /** Called with the last rectangle when the button comes up. Not called for a marquee Escape ended. */
    onChangeEnd?: (value0: { x?: number; y?: number; width?: number; height?: number; mode?: string }) => any
    /** Called when Escape ends a marquee: where the app puts back what was selected before it. */
    onCancel?: () => any
    /** Whether the surface takes no drag. */
    disabled?: boolean
    /** What the surface is called, to what reads the tree. It draws nothing. */
    label?: string
    /** Draws the rectangle at `x`, `y` of the surface, `width` by `height`, with nothing dragging it: for a gallery, a screenshot, a test. */
    rect?: [number, number, number, number]
    /** Puts the marquee in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this marquee over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the surface. The rectangle has this id with `-marquee` after it. */
    id?: string
  }
  export const SelectionMarquee: (props: SelectionMarqueeProps) => LurqElement

  /** lurq::ui's Separator, built from its own setters. */
  export interface SeparatorProps extends Omit<Modifiers, "id"> {
    /** Which way it runs: across a column, or down a row. */
    orientation?: "horizontal" | "vertical"
    /** A word in the middle of the line, with the line on either side of it: "or". */
    label?: string
    /** How long the separator is, in logical pixels, over the room it would take: its width across a column, its height down a row, whichever way it is told to run before or after. */
    length?: number
    /** Whether the separator is decoration alone, which tooling that reads the tree passes by. On by default; off for one that separates parts a person moves between, which tooling is then told is a separator. */
    decorative?: boolean
    /** Puts the separator in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this separator over what the theme gives it: an inset is the root's padding. */
    style?: [string, PartStyleOptions]
    /** Its `id`. */
    id?: string
  }
  export const Separator: (props: SeparatorProps) => LurqElement

  /** lurq::ui's SettingsCard, built from its own setters. */
  export interface SettingsCardProps extends Omit<Modifiers, "disabled" | "width" | "id" | "focusable"> {
    /** What `SettingsCard` needs: its `setting`. */
    setting?: ListItemOptions
    /** A row, after those it holds already: one of the settings of a group, or one of those the card of one setting opens to. */
    item?: ListItemOptions
    /** Rows, in order, after those it holds already. */
    items?: ListItemOptions | ListItemOptions[]
    /** Whether the rows under the card's own row are shown. The card does not keep it: the app says so, and hears of a press with `on_open_change`. */
    open?: boolean
    /** Open while `open` is true, which a press of the card's own row turns. The handlers of `on_open_change` are told of a press after the signal is set; a value the app sets is told to none of them. */
    bind?: boolean | Signal<boolean>
    /** Whether the card starts open, where it keeps that itself: mounted, with neither `open` nor `bind`. */
    defaultOpen?: boolean
    /** Called on a press of the card's own row, with what the card is to be: open if it was closed. Not for what the app sets. A second handler is called after the first. */
    onOpenChange?: (value0: boolean) => any
    /** What the card is called, to what reads the tree, in place of the title of its own row. It draws nothing: a heading over a group of settings is the page's. */
    label?: string
    /** Whether the card takes no input: nothing in it is pressed or focused, and it is dimmed. */
    disabled?: boolean
    /** The density its rows are at, whatever the theme is at. */
    density?: "compact" | "default" | "comfortable" | "touch"
    /** A width of its own in place of all the room it is given: a number of logical pixels, or another `Length`. */
    width?: Length
    /** Puts the card in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this card over what the theme gives it. A row is styled on the row (`ListItem::style`). */
    style?: [string, PartStyleOptions]
    /** The id of the card's root. A row has the id the app gave it. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const SettingsCard: (props: SettingsCardProps) => LurqElement

  /** lurq::ui's Sheet, built from its own setters. */
  export interface SheetProps extends Omit<Modifiers, "size" | "id"> {
    /** What `Sheet` needs: its `open`. */
    open?: boolean | Signal<boolean>
    /** The edge of the window the sheet comes from. */
    side?: "start" | "end" | "top" | "bottom"
    /** What the sheet is: "Edit profile". It is also what the sheet is called to tooling that reads the tree. */
    title?: string
    /** More of it, under the title, in the muted color. */
    description?: string
    /** What the sheet is called to tooling that reads the tree, where it has no title: "Navigation". */
    label?: string
    /** Adds elements to the body. */
    children?: Child | Child[]
    /** Adds an element to the footer, after those already there: the least action first and the main one last. At the start, the end and the top the footer is a row at the panel's end, under a line; at the bottom it is a column of buttons as wide as the sheet, the main one on top. The app puts `Button`s there. */
    footer?: Child
    /** A `SheetSize`, or a size the theme's recipe names. */
    size?: string
    /** Whether the header has a button that closes the sheet, at its end. */
    closeButton?: boolean
    /** What the close button is called to tooling that reads the tree: "Close" when not given. */
    closeLabel?: string
    /** Whether the panel has the grabber at its top. A sheet at the bottom has it unless told otherwise; a sheet at another edge has none. */
    grabber?: boolean
    /** Whether a press on the veil closes the sheet. On by default; off for a sheet that has to be answered. For a mounted sheet, also whether a finger drags it down to close it. */
    dismissOnVeil?: boolean
    /** Whether Escape closes the sheet. On by default. */
    dismissOnEscape?: boolean
    /** What runs when a person closes the sheet, after its signal is set to `false`: by a press on the veil, by its close button, by Escape wherever the focus is, and for a mounted sheet at the bottom by a finger that drags it down and away or taps beside it. A button of the app's that closes it, or the app setting the signal, does not run it. A second handler runs after the first. */
    onDismiss?: () => any
    /** The heights a mounted sheet at the bottom stands at (`Sheet::mount`): it comes up at the first, and a finger moves it between them. Without them it stands at the height of its size, or of its content. */
    detents?: ("medium" | "large" | "content") | ("medium" | "large" | "content")[]
    /** Which of the detents a mounted sheet is at, by its place in them: the sheet goes where the signal says, and says here where a finger put it. */
    detent?: number | Signal<number>
    /** The state of the body's scrolling, which the app keeps. A mounted sheet gives a finger that goes down on the body to the body while it has something above to show, and to the sheet once it is at its top. */
    scrollState?: Native<"scroll state">
    /** Whether the body scrolls. It does unless told otherwise; one that does not is laid out in the room the panel has for it, at the start and the end the panel's height less the header and the footer, for what holds a scroll of its own with something that stays beside it: a sidebar with its header and its footer. */
    bodyScrolls?: boolean
    /** Draws the panel where the sheet is declared, whether or not it is open, without the veil and without taking the window: for a gallery, a screenshot, a test. */
    inline?: boolean
    /** Puts the sheet in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this sheet over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the panel. */
    id?: string
  }
  export const Sheet: (props: SheetProps) => LurqElement

  /** lurq::ui's Sidebar, built from its own setters. */
  export interface SidebarProps extends Omit<Modifiers, "id" | "focusable"> {
    /** What it is called to tooling that reads the tree: "Workspace". "Sidebar" unless told otherwise. */
    label?: string
    /** What stays at its top: a `SidebarHeading` of the app or the workspace, a search. It has one header: a second call takes the place of the first. */
    header?: Child
    /** What the rail shows at its top in place of the header: the header's mark alone. Nothing unless told. */
    headerCollapsed?: Child
    /** What stays at its bottom: a `SidebarHeading` of who is signed in, the settings. It has one footer, where a card or a dialog adds to a row of buttons: a second call takes the place of the first. */
    footer?: Child
    /** What the rail shows at its bottom in place of the footer: an avatar alone. Nothing unless told. */
    footerCollapsed?: Child
    /** A group of items, after those it holds already. */
    group?: SidebarGroupOptions
    /** Groups of items, in order, after those it holds already. */
    groups?: SidebarGroupOptions | SidebarGroupOptions[]
    /** An element of the app's in the body, after what it holds already, in a group of no label: a `TreeView` of pages. It scrolls with the body; the rail does not show it. A group with a label over it is `SidebarGroup::content`. */
    content?: Child
    /** An item in a group of no label, after what it holds already. */
    item?: SidebarItemOptions
    /** Items in a group of no label, in order, after what it holds already. */
    items?: SidebarItemOptions | SidebarItemOptions[]
    /** Whether it is the rail of the items' icons: the value of the app's `Signal<bool>` that `SidebarTrigger` turns, `collapsed.get()`. Its width moves between the two. */
    collapsed?: boolean
    /** On a narrow window, whether it is open over the page: the app's signal, which `SidebarTrigger` sets, and choosing an item, Escape and a press on the veil clear. Without one it keeps its own, which only it closes. */
    open?: boolean | Signal<boolean>
    /** Which item is selected, by the app's signal: the one whose key is the signal's value (its `key`, or its name where it has none), beside any that says so itself (`SidebarItem::selected`). A value no item has selects none. */
    selected?: string | Signal<string>
    /** Whether it lies over the page, whatever the window's width: a sidebar does below the `md` breakpoint unless told. */
    narrow?: boolean
    /** Puts the sidebar in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this sidebar over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of its root. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const Sidebar: (props: SidebarProps) => LurqElement

  /** lurq::ui's SidebarHeading, built from its own setters. */
  export interface SidebarHeadingProps extends Omit<Modifiers, "onClick" | "id" | "focusable"> {
    /** What `SidebarHeading` needs: its `title`. */
    title?: string
    /** The line under the title: "Workspace", an address. */
    description?: string
    /** The mark: an icon of the theme's set on the mark's fill. */
    icon?: string
    /** An element of the app's in place of the icon on its fill: an `Avatar`. */
    media?: Child
    /** The icon at its end: `chevrons-vertical` of a switcher, `more-horizontal` of a menu. */
    trailingIcon?: string
    /** Which of the board's headings it is: `SidebarHeadingVariant::Workspace` (the header's, the default) or `Account` (the footer's), or a variant a theme names. */
    variant?: string
    /** Whether it is its mark alone, as the rail shows it. */
    collapsed?: boolean
    /** Called on a press: a click, or Enter or Space while it has the focus. A heading with a handler is pressed: a button. */
    onClick?: (event: MouseEvent) => void
    /** The anchor of what it opens: the `Menu` of a workspace switcher hangs from it. */
    anchor?: ElementRef
    /** Puts the heading in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this heading over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the row, or of what is pressed. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
    children?: string | number | (string | number)[]
  }
  export const SidebarHeading: (props: SidebarHeadingProps) => LurqElement

  /** lurq::ui's SidebarTrigger, built from its own setters. */
  export interface SidebarTriggerProps extends Omit<Modifiers, "id" | "focusable"> {
    /** What `SidebarTrigger` needs: its `collapsed`. */
    collapsed?: boolean | Signal<boolean>
    /** The signal of the sidebar over the page, which the button opens on a narrow window. */
    open?: boolean | Signal<boolean>
    /** Whether the window is narrow, as the sidebar is told: below the `md` breakpoint unless told. */
    narrow?: boolean
    /** What it is called while the sidebar is beside the page: "Collapse sidebar" unless told otherwise. */
    collapseLabel?: string
    /** What it is called while the sidebar is the rail: "Expand sidebar" unless told otherwise. */
    expandLabel?: string
    /** What it is called on a narrow window while the sidebar is closed: "Open sidebar" unless told otherwise. */
    openLabel?: string
    /** What it is called on a narrow window while the sidebar is open over the page: "Close sidebar" unless told otherwise. */
    closeLabel?: string
    /** Its `id`. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const SidebarTrigger: (props: SidebarTriggerProps) => LurqElement

  /** lurq::ui's SignaturePad, built from its own setters. */
  export interface SignaturePadProps extends Omit<Modifiers, "placeholder" | "disabled" | "width" | "height" | "id" | "focusable"> {
    /** What `SignaturePad` needs: its `signature`. */
    signature?: SignatureOptions | Signal<SignatureOptions>
    /** Called with the signature after a stroke is drawn, after Undo and after Clear, once the signal it is bound to is set. Not while a stroke is drawn, nor when the app sets the signal. A second handler is called after the first. */
    onChange?: (value0: { width?: number; height?: number; strokes?: number }) => any
    /** What it is called to tooling: the locale's "Signature" unless told. A field gives it its label. */
    label?: string
    /** The words under the line: the locale's "Sign above the line" unless told. They stay once it is signed, as the board draws them. Empty (`placeholder("")`), there are none, and the line is alone. */
    placeholder?: string
    /** The name of the button that takes back the last stroke: the locale's "Undo" unless told. */
    undoLabel?: string
    /** The name of the button that takes back every stroke: the locale's "Clear" unless told. */
    clearLabel?: string
    /** What the pad says to tooling once it is signed: the locale's "Signed" unless told. */
    signedText?: string
    /** What the pad says to tooling while nothing is signed: the locale's "Not signed" unless told. */
    emptyText?: string
    /** Whether it shows the signature and takes nothing: no stroke, no buttons, no stop of Tab. */
    readOnly?: boolean
    /** Whether it takes no input: dimmed, no buttons, and no stop of Tab. */
    disabled?: boolean
    /** Whether what it holds is wrong: its edge in the destructive color. */
    invalid?: boolean
    /** Whether it is as wide as what holds it, in place of the board's 280. */
    fullWidth?: boolean
    /** Its width: the board's 280 unless given, and no wider than what holds it. */
    width?: Length
    /** Its height: the board's 124 unless given. */
    height?: Length
    /** Puts the pad in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this pad over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the pad: what takes the focus. Its surface is `<id>-surface`, its buttons `<id>-undo` and `<id>-clear`. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const SignaturePad: (props: SignaturePadProps) => LurqElement

  /** lurq::ui's Skeleton, built from its own setters. */
  export interface SkeletonProps extends Omit<Modifiers, "animation" | "width" | "height" | "minWidth" | "maxWidth" | "minHeight" | "maxHeight" | "flex" | "flexShrink" | "id"> {
    /** How the skeleton moves while it waits, in place of the theme's (`Theme::skeleton_animation`), a pulse unless the theme says otherwise. */
    animation?: "pulse" | "shimmer" | "none"
    /** How it pulses or shimmers, in place of the theme's (`Theme::skeleton_motion`): smoothly, or in steps. */
    motion?: number
    /** How wide the skeleton is: a number of logical pixels, or `Length::Fill`. For a paragraph, the width of all of it. */
    width?: Length
    /** How high the skeleton is. For a paragraph, the height of each line. */
    height?: Length
    /** The least it is wide: `0.0` lets a line that shares a row with others give its room up. For a paragraph, of all of it. */
    minWidth?: Length
    /** The most it is wide, however much room it has. For a paragraph, all of it. */
    maxWidth?: Length
    /** The least it is high. For a paragraph, each line. */
    minHeight?: Length
    /** The most it is high. For a paragraph, each line. */
    maxHeight?: Length
    /** How round its corners are, in place of its shape's: a step of the theme's radii, or logical pixels. For a paragraph, each line's. */
    radius?: number
    /** Its share of the room left in the row or the column it is in, as an element's `flex` is. */
    flex?: number
    /** How much of its size it gives up where the row or the column it is in has too little room: `0.0` keeps it whole. */
    flexShrink?: number
    /** Puts the skeleton in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this skeleton over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the root. */
    id?: string
  }
  export const Skeleton: (props: SkeletonProps) => LurqElement

  /** lurq::ui's Sparkline, built from its own setters. */
  export interface SparklineProps extends Omit<Modifiers, "width" | "height" | "id"> {
    /** What `Sparkline` needs: its `values`. */
    values?: number | number[]
    /** The value at the bottom: the least of the values unless given. */
    min?: number
    /** The value at the top: the greatest of the values unless given. */
    max?: number
    /** The color the line is drawn in, a role of the palette or a color, as a chart's series takes it: the first of the chart colors, `Chart1`, unless given; a tone where the series is good or bad (the board's frames are `Success`). */
    color?: string
    /** What the sparkline shows, to tooling: "Frames per second, the last minute". */
    label?: string
    /** Writes what the values are, which tooling reads as the picture's description: `|values| ..`. Not given, "8 values from 118 to 144, the last 144". */
    summaryText?: (value0: number | number[]) => any
    /** What a sparkline of no values says to tooling: "No data" when not given. */
    emptyText?: string
    /** Its width, the board's 80 unless given. */
    width?: Length
    /** Its height, the board's 28 unless given. */
    height?: Length
    /** Puts the sparkline in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this sparkline over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of its canvas. */
    id?: string
  }
  export const Sparkline: (props: SparklineProps) => LurqElement

  /** lurq::ui's Spinner, built from its own setters. */
  export interface SpinnerProps extends Omit<Modifiers, "size" | "id"> {
    /** How the ring, the dots or the bars move, in place of the theme's motion (`Theme::spin_motion`): in steps, still where motion is reduced. */
    motion?: number
    /** What the spinner draws: a ring, dots or bars. */
    kind?: "ring" | "dots" | "bars"
    /** A `SpinnerVariant`, or a variant the theme's recipe names. */
    variant?: string
    /** A `SpinnerSize`, or a size the theme's recipe names. */
    size?: string
    /** What is being done, drawn beside the spinner and what it is called: "Loading results…". */
    label?: string
    /** Whether the label is not drawn. It stays what the spinner is called. */
    labelHidden?: boolean
    /** Whether the spinner is no status of its own, where what it is in says already what is being done: a button that is loading. */
    decorative?: boolean
    /** Puts the spinner in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this spinner over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the root: the spinner with its label. */
    id?: string
  }
  export const Spinner: (props: SpinnerProps) => LurqElement

  /** lurq::ui's Splitter, built from its own setters. */
  export interface SplitterProps extends Omit<Modifiers, "disabled" | "id" | "focusable"> {
    /** Which way the panes are laid: side by side (`Horizontal`, the default), or one over the other (`Vertical`). */
    orientation?: "horizontal" | "vertical"
    /** Adds a pane after the others, with a divider before it. */
    pane?: SplitterPaneOptions
    /** Adds panes after the others. */
    panes?: SplitterPaneOptions | SplitterPaneOptions[]
    /** The sizes of the panes, the app's: a pixel length along the splitter for each pane, as a divider last left them (0 for a closed pane), which the splitter writes as a divider moves. Empty to begin with the sizes the panes were given. Set from a saved layout, a pane of pixels takes its pixels, and one of a share takes the share its pixels were of the room they were saved in. */
    sizes?: (number | number[]) | Signal<number | number[]>
    /** Called with the sizes of the panes each time a divider moves: while it is dragged, and for each key that moves it. */
    onResize?: (value0: number | number[]) => any
    /** Called with the sizes of the panes once a divider has moved: when a drag that moved it is let go, and after a key, a double press or Enter moved it. */
    onResizeEnd?: (value0: number | number[]) => any
    /** How many pixels an arrow key moves a divider: 10 when not given. */
    step?: number
    /** How many pixels an arrow key moves a divider with Shift held: 50 when not given. */
    largeStep?: number
    /** Whether each divider has a grip in its middle: the board's Resizable. */
    grip?: boolean
    /** Whether the splitter is drawn as a box of its own, with a fill, an edge and round corners: the board's specimen. A splitter that is a window's layout has none. */
    framed?: boolean
    /** Whether the dividers take no input. */
    disabled?: boolean
    /** What a divider is called to tooling where the pane before it has no label. */
    label?: string
    /** Puts the splitter in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this splitter over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the splitter's root. Its dividers are `{id}-divider-{n}`, from 0 at the first. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const Splitter: (props: SplitterProps) => LurqElement

  /** lurq::ui's StatCard, built from its own setters. */
  export interface StatCardProps extends Omit<Modifiers, "size" | "onClick" | "id" | "focusable"> {
    /** What `StatCard` needs: its `label`. */
    label?: string
    /** What `StatCard` needs: its `value`. */
    value?: string
    /** How the number moved, as the app writes it: "+12.5%". Drawn as a badge in the variant's tone. */
    delta?: string
    /** What the change is measured against: "vs 0.59", "since last week". */
    description?: string
    /** What stands at the end of the number's row: a `Sparkline` of its last values. */
    media?: Child
    /** A `StatCardVariant`, or a variant a theme adds: the tone of the change, whether it is for the better or the worse. */
    variant?: string
    /** A `StatCardSize`, or a size the theme's recipe names: `Md`, the board's stat card, unless given. */
    size?: string
    /** Called when the card is pressed, given the event, or when Enter or Space is pressed while it has the focus: a card with a handler is pressed and a stop of Tab. A second handler is called after the first. */
    onClick?: (event: MouseEvent) => void
    /** Puts the card in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this card over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the card. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
    children?: string | number | (string | number)[]
  }
  export const StatCard: (props: StatCardProps) => LurqElement

  /** lurq::ui's StatusBar, built from its own setters. */
  export interface StatusBarProps extends Omit<Modifiers, "id" | "focusable"> {
    /** Items at the start of the bar, after those it has there. */
    leading?: StatusItemOptions | StatusItemOptions[]
    /** Items at the end of the bar, after those it has there. */
    trailing?: StatusItemOptions | StatusItemOptions[]
    /** The tone of the whole bar, a `StatusBarVariant`: an app that is debugging, offline. Each item is in it unless it has its own. */
    variant?: string
    /** Which end gives way first where the bar is too narrow: the trailing unless told. Items of a higher priority stay longer, wherever they are. */
    dropsFirst?: "leading" | "trailing"
    /** What the bar is called to what reads the tree: "Editor status". */
    label?: string
    /** Puts the bar and each of its items in a state the theme's recipe names, or takes them out. */
    state?: [string, boolean]
    /** Styles one part of this bar over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** Its `id`. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const StatusBar: (props: StatusBarProps) => LurqElement

  /** lurq::ui's StatusLabel, built from its own setters. */
  export interface StatusLabelProps extends Omit<Modifiers, "size" | "id"> {
    /** What `StatusLabel` needs: its `label`. */
    label?: string
    /** The icon before the words, by its name in the theme's set. */
    icon?: string
    /** Whether the icon turns, as a spinner does: what the label says is under way. It turns as the theme's `SpinMotion` says, or its own (`spin_motion`). */
    spin?: boolean
    /** How the icon turns where it spins, in place of the theme's motion. */
    spinMotion?: number
    /** A `StatusLabelVariant`, or a tone the theme's recipe names. */
    variant?: string
    /** A `StatusLabelSize`, or a size the theme's recipe names. */
    size?: string
    /** Whether the whole words are said in a tooltip while they are cut, as `Tooltip::when_cut` says: a status with a detail in a narrow row. It shows only while the last layout cut them. Off unless told. */
    tooltipWhenCut?: boolean
    /** Refers to the words' text once it is laid out: whether the last layout cut it (`ElementRef::text_cut`), for a tooltip of the app's own (`Tooltip::when_cut(&words)`, with a hint while they are whole). `tooltip_when_cut` reads it too where it is given. */
    wordRef?: ElementRef
    /** Puts the label in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this label over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the label's root. Its icon is `<id>-icon`, its words `<id>-label`. */
    id?: string
    children?: string | number | (string | number)[]
  }
  export const StatusLabel: (props: StatusLabelProps) => LurqElement

  /** lurq::ui's Steps, built from its own setters. */
  export interface StepsProps extends Omit<Modifiers, "disabled" | "id" | "focusable"> {
    /** What `Steps` needs: its `current`. */
    current?: number | Signal<number>
    /** What `Steps` needs: its `steps`. */
    steps?: StepOptions | StepOptions[]
    /** Which way the steps run: in a row, or in a column. */
    orientation?: "horizontal" | "vertical"
    /** Whether a step that is done is pressed to go back to it. A handler given with `Steps::on_change` says so too; this is for steps bound to a signal that need no handler. */
    pressable?: boolean
    /** Whether a step to come is pressed too, where steps are pressed: a process whose steps can be taken in any order. */
    ahead?: boolean
    /** Whether the steps take no input: none is pressed, and they are dimmed. */
    disabled?: boolean
    /** What the steps are called to what reads the tree: "Checkout". */
    label?: string
    /** Puts the steps in a state the theme's recipe names, or takes them out. */
    state?: [string, boolean]
    /** Called when a person makes another step current, with its index from 0: a press of it, or Enter or Space on it. Not when the app sets the signal. Makes the steps that are done pressable; where the current step is a signal, the press sets it first. A second handler is called after the first. */
    onChange?: (value0: number) => any
    /** Styles one part of these steps over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the whole. Each step has the id `<id>-<index>`, its mark `<id>-<index>-marker`, and the line after it `<id>-<index>-line`. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const Steps: (props: StepsProps) => LurqElement

  /** lurq::ui's TableOfContents, built from its own setters. */
  export interface TableOfContentsProps extends Omit<Modifiers, "id" | "focusable"> {
    /** What `TableOfContents` needs: its `entries`. */
    entries?: TableOfContentsEntryOptions | TableOfContentsEntryOptions[]
    /** Adds an entry. */
    entry?: TableOfContentsEntryOptions
    /** What the list is called, over its entries, in place of "On this page": in another language, or for another kind of list. An empty one draws no title. */
    title?: string
    /** The container whose scroll the list follows: the element that scrolls the sections, by the ref the app gave it. The reading line is measured from its top. With none it is measured from the top of the window. */
    container?: ElementRef
    /** How far under the top of the container a section's top is when the section becomes the one being read: 24 unless told. More for a container whose top is under a bar that sticks over it. */
    readingLine?: number
    /** The entry marked, the app's: the list sets it as the page scrolls and as an entry is pressed, and marks what the app sets. Without it a mounted list keeps the entry itself. */
    current?: number | Signal<number>
    /** Called when another section becomes the one being read, by the scroll or by a press, with its place in the list: after the signal is set where the list has one, and not when the app sets it. A second handler is called after the first. */
    onChange?: (value0: number) => any
    /** Called when an entry is pressed, with its place in the list, before the list goes to its section. A second handler is called after the first. */
    onSelect?: (value0: number) => any
    /** What the list is called to what reads the tree, in place of its title. */
    label?: string
    /** Puts the list in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this list over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the list. Each entry has its own, where it was given one. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const TableOfContents: (props: TableOfContentsProps) => LurqElement

  /** lurq::ui's Tag, built from its own setters. */
  export interface TagProps extends Omit<Modifiers, "size" | "disabled" | "id" | "focusable"> {
    /** What `Tag` needs: its `label`. */
    label?: string
    /** A `TagVariant`, or a variant the theme's recipe names. */
    variant?: string
    /** A `TagSize`, or a size the theme's recipe names. */
    size?: string
    /** An icon before the text, by its name in the theme's set. */
    icon?: string
    /** A term before the text, in the part `Term`: what the text is the value of, `branch:` before `main`. It is shown as it is written, its punctuation too, and quieter than the text. The tag is still called by its text, and its remove button "Remove main". */
    term?: string
    /** The shape of the tag: `TagShape::Pill` is round at both ends, with no line around it. */
    shape?: "default" | "pill"
    /** What the remove button is called to what reads the tree: "Remove" and the tag's text by default ("Remove rust"). */
    removeLabel?: string
    /** Whether the tag takes no input: it is dimmed, and its remove button is not pressed. */
    disabled?: boolean
    /** Whether Tab stops at the remove button; it does unless told otherwise. `false` is a tag whose remove button the pointer reaches, and the app's own keys: Tab passes it by, and a press of it takes the tag away and leaves the focus where it was. Focused by the app, a click, Enter, Space, Backspace and Delete press it as before, and it is the same button to what reads the tree. */
    tabStop?: boolean
    /** Puts the tag in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Called on a press of its remove button, which a tag with a handler has. */
    onRemove?: () => any
    /** `on_remove` given what took the tag away: the press of its remove button or the key on it. A tag in a row a press opens stops it (`event.stop_propagation()`), so the row hears nothing. A second handler is called after the first, and with `on_remove`'s in the order they were given. */
    onRemoveEvent?: (value0: { by?: string }) => any
    /** Styles one part of this tag over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the tag's root. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
    children?: string | number | (string | number)[]
  }
  export const Tag: (props: TagProps) => LurqElement

  /** lurq::ui's TeachingTip, built from its own setters. */
  export interface TeachingTipProps extends Omit<Modifiers, "offset" | "width" | "id"> {
    /** What `TeachingTip` needs: its `open`. */
    open?: boolean | Signal<boolean>
    /** What `TeachingTip` needs: its `anchor`. */
    anchor?: ElementRef
    /** What tooling calls it, in place of its title: for a tip with no title, or one whose title says too little alone. */
    label?: string
    /** What it points at, in a few words, at the top of its text. What tooling calls it, unless its label says otherwise. */
    title?: string
    /** What it is for, under the title. */
    description?: string
    /** A picture or an icon at the top of the panel, on a muted fill as wide as it. */
    media?: Child
    /** Adds several things it holds. */
    children?: Child | Child[]
    /** That it is the step `step` of `of`, counted from 1: "2 of 4" in the footer. */
    step?: [number, number]
    /** The button that goes on, at the end of the footer, "Next", "Got it", and what a press of it does. A second call takes the place of the first. */
    primary?: [string, () => any]
    /** The button before it, "Back", "Not now", and what a press of it does. */
    secondary?: [string, () => any]
    /** A quiet button before the others, "Skip", "Remind me later", and what a press of it does. */
    tertiary?: [string, () => any]
    /** What is told after its close control, Escape or a press outside it (where `dismiss_on_outside_press` says so) closed it: the signal is `false` already. A second handler is called after the first. */
    onDismiss?: () => any
    /** Whether Escape closes it, as its close control does. It does by default. */
    dismissOnEscape?: boolean
    /** Whether a press outside it closes it, as its close control does. It does not by default: a press elsewhere is the person going on with what they do beside it. */
    dismissOnOutsidePress?: boolean
    /** Whether it has a close control at the end of its title. It has by default. */
    closeButton?: boolean
    /** How it looks: `TeachingTipVariant`, or a name the theme's recipe gives. */
    variant?: string
    /** Which side of what it points at it is on, and which edge of it it lines up with: under it and centered (`Placement::Bottom`) by default. */
    placement?: "topStart" | "top" | "topEnd" | "bottomStart" | "bottom" | "bottomEnd" | "leftStart" | "left" | "leftEnd" | "rightStart" | "right" | "rightEnd"
    /** How far it stands from what it points at, in place of what the theme gives it (4 in the design's, and its arrow's 9). */
    offset?: Length
    /** What it does where there is no room for it on its side: goes to the other side, then is moved into the window, by default. */
    collision?: "none" | "clamp" | "flip" | "flipThenClamp"
    /** Whether a triangle points from the panel at what it is about. It does by default. */
    arrow?: boolean
    /** Whether the focus goes into it as it opens, and back to what had it as it closes: for a tip a person is to act on before going on. Off by default, when Tab goes from what it points at into its buttons. */
    takesFocus?: boolean
    /** Whether Tab stays in it while the focus is in it, going round from its last button to its first: for a tip a person is to finish before going on. Off by default, when Tab goes on from its last button to what follows what it points at; a `Tour` turns it on for its card. */
    trapsTab?: boolean
    /** How wide the panel is, in place of what the theme gives it. */
    width?: Length
    /** Puts the teaching tip in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this teaching tip over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of its root, what shows. Its close control is `<id>-close`, and its buttons `<id>-primary`, `<id>-secondary` and `<id>-tertiary`. */
    id?: string
  }
  export const TeachingTip: (props: TeachingTipProps) => LurqElement

  /** lurq::ui's Textarea, built from its own setters. */
  export interface TextareaProps extends Omit<Modifiers, "placeholder" | "size" | "disabled" | "onInput" | "onBlur" | "name" | "id" | "focusable"> {
    /** What `Textarea` needs: its `value`. */
    value?: string | Signal<string>
    /** Wavy lines in the destructive color under ranges of what it holds, bytes of its text: what a spelling checker of the app's marks. */
    squiggles?: ([number, number]) | ([number, number])[]
    /** What it shows while it holds nothing. */
    placeholder?: string
    /** What it is called, to what reads the tree. It draws nothing: the label a person reads is the field's, above it, which gives the textarea this name unless it has its own. */
    label?: string
    /** The rows it shows at least, while it holds less, and at most, before its text scrolls. Three and eight unless it is told. */
    rows?: [number, number]
    /** A `TextareaSize`, or a size the theme's recipe names: the type of its text, and so the height of its rows. */
    size?: string
    /** Whether what it holds is wrong. Of invalid, warning and valid, the first that is set is the one shown. */
    invalid?: boolean
    /** Whether what it holds is allowed with a caveat. */
    warning?: boolean
    /** Whether what it holds was checked and is right. */
    valid?: boolean
    /** Whether it can be read, selected and copied, and not changed. It is still a stop of Tab. */
    readOnly?: boolean
    /** When it is scrolled into view as it takes the focus: with the on-screen keyboard unless told otherwise, so that a focus the app asks for leaves its page where it is read. See `RevealOnFocus`. */
    revealOnFocus?: "withKeyboard" | "always" | "never"
    /** Whether it takes no input. */
    disabled?: boolean
    /** Puts the textarea in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Whether the textarea is as wide as what holds it, in place of the design's 260. */
    fullWidth?: boolean
    /** Called before an edit is made, with what the textarea will hold (`event.new_value`): a handler may refuse it (`TextInputEvent::prevent_default`). A read-only textarea makes no edit. A second handler is called after the first. */
    onInput?: (value0: { oldValue?: string; newValue?: string }) => any
    /** Called with what the textarea holds when the focus leaves it: by Tab, by a press elsewhere, or by the app. Where a form checks a value as the person leaves the field. A second handler is called after the first. */
    onBlur?: (value0: string) => any
    /** The name the textarea's value has in the form it is in. */
    name?: string
    /** Styles one part of this textarea over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the box: what is typed into. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const Textarea: (props: TextareaProps) => LurqElement

  /** lurq::ui's Toast, built from its own setters. */
  export interface ToastProps extends Omit<Modifiers, "id" | "focusable"> {
    /** What `Toast` needs: its `title`. */
    title?: string
    /** More of what happened, under the title. */
    description?: string
    /** Its tone: a `ToastVariant`, or a variant a theme adds, which has no icon of its own. */
    variant?: string
    /** An icon of the theme's set in place of the variant's, which a neutral toast has none of, or none: `icon(None)`. */
    icon?: string
    /** What can be done about it, before the close control: a `Button` or a `Link`. A toast shown by a `Toasts` leaves when it is pressed. It is the one action: a second takes its place. */
    action?: ButtonOptions
    /** Whether the toast has its close control. It has unless told otherwise: what a toast is for is to be closed or to leave. */
    closeButton?: boolean
    /** What it is called to tooling that reads the tree, in place of its title. */
    label?: string
    /** Whether the toast has a rail along its bottom edge that says how long it has left. */
    timer?: boolean
    /** How long a `Toasts` shows it: `TOAST_DURATION` if it says nothing. */
    duration?: number
    /** Whether it stays until it is closed, or its action is pressed. */
    persistent?: boolean
    /** Puts the toast in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Called on a press of its close control. A toast shown by a `Toasts` leaves then too. A second handler is called after the first. */
    onClose?: () => any
    /** Styles one part of this toast over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the panel. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
    children?: string | number | (string | number)[]
  }
  export const Toast: (props: ToastProps) => LurqElement

  /** lurq::ui's Toggle, built from its own setters. */
  export interface ToggleProps extends Omit<Modifiers, "size" | "disabled" | "id" | "focusable"> {
    /** What `Toggle` needs: its `label`. */
    label?: string
    /** What a press of the toggle gives the focus to, in place of taking it itself: the text a toggle of an editor's bar works on, which goes on being typed in. The toggle is still a stop of Tab. */
    focuses?: ElementRef
    /** A `ToggleSize`, or a size the theme's recipe names. */
    size?: string
    /** An icon before the label, by its name in the theme's set. */
    icon?: string
    /** An element before the label, where an icon by name is not enough: the dot of a recording. It stands where the icon would, before one that is given too. */
    leading?: Child
    /** Whether the toggle is its icon alone: a square as wide as it is high. */
    iconOnly?: boolean
    /** Whether the toggle is on. */
    on?: boolean
    /** On while `on` is true, which a press turns. The handlers of `on_change` are called after the signal is set. */
    bind?: boolean | Signal<boolean>
    /** Whether the toggle takes no input. */
    disabled?: boolean
    /** Puts the toggle in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Called on a press, with what the toggle is to be: on if it was off. */
    onChange?: (value0: boolean) => any
    /** Styles one part of this toggle over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** Its `id`. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
    children?: string | number | (string | number)[]
  }
  export const Toggle: (props: ToggleProps) => LurqElement

  /** lurq::ui's Toggletip, built from its own setters. */
  export interface ToggletipProps extends Omit<Modifiers, "offset" | "disabled" | "width" | "id" | "focusable"> {
    /** What `Toggletip` needs: its `label`. */
    label?: string
    /** The icon of the button, by its name in the theme's set, in place of the "i". */
    icon?: string
    /** What the panel says. */
    text?: string
    /** A link under the text, "Learn more", with an arrow after it, and what its press does. A second call takes the place of the first. */
    link?: [string, () => any]
    /** Adds several things the panel holds. */
    children?: Child | Child[]
    /** Which side of the button the panel is on, and which edge of it it lines up with: above it and centered (`Placement::Top`) by default. */
    placement?: "topStart" | "top" | "topEnd" | "bottomStart" | "bottom" | "bottomEnd" | "leftStart" | "left" | "leftEnd" | "rightStart" | "right" | "rightEnd"
    /** How far the panel stands from the button, in place of what the theme gives it (6 in the design's). */
    offset?: Length
    /** What the panel does where there is no room for it on its side: goes to the other side, then is moved into the window, by default. */
    collision?: "none" | "clamp" | "flip" | "flipThenClamp"
    /** Whether a triangle points from the panel to the button. */
    arrow?: boolean
    /** Shows the panel whatever the button says (`Some(true)`), or never (`Some(false)`); `None`, as it starts, leaves it to the button. For a gallery, a test. */
    forceOpen?: boolean | null
    /** What is told after a person closed the panel, by another press of its button, a press outside it or Escape. A second handler is called after the first. */
    onDismiss?: () => any
    /** Whether Escape closes the panel. It does by default. */
    dismissOnEscape?: boolean
    /** Whether a press outside the panel and its button closes it. It does by default. */
    dismissOnOutsidePress?: boolean
    /** Whether the button takes nothing. */
    disabled?: boolean
    /** How wide the panel is, in place of what the theme gives it. */
    width?: Length
    /** Puts the toggletip in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this toggletip over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of its button. The root of its panel, what shows, is `<id>-panel`. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const Toggletip: (props: ToggletipProps) => LurqElement

  /** lurq::ui's TokenInput, built from its own setters. */
  export interface TokenInputProps extends Omit<Modifiers, "placeholder" | "size" | "disabled" | "onInput" | "onBlur" | "name" | "id" | "focusable"> {
    /** What `TokenInput` needs: its `value`. */
    value?: string | Signal<string>
    /** The characters that make an item of the draft as Enter does, in place of the comma: of a list (`TokenInput::list`). An item cannot hold one of them; with none, only Enter makes an item. */
    separators?: string | string[]
    /** Whether an item the list already has is not added again: of a list. What was typed is dropped. */
    unique?: boolean
    /** The signal that holds the draft, what is typed and is no item yet, of a list: the query the app reads for suggestions, as a `Combobox`'s is. What the app sets on it is what the input shows after its tokens. */
    query?: string | Signal<string>
    /** Whether the draft becomes an item when the focus leaves the input, of a list. Otherwise it stays typed. */
    commitOnBlur?: boolean
    /** How the token of each item of a list is dressed: called with the item and its token, for a variant by what the item is, or a token without a cross. */
    dressToken?: (value0: string, value1: { range?: [number, number]; variant?: string; removable?: boolean; atomic?: boolean }) => any
    /** Called with the list when a person changed it: an item made of the draft, pasted, or taken away. Of a list. */
    onChange?: (value0: string | string[]) => any
    /** Called with the draft when a person changed it: what is typed and is no item yet, the query for suggestions. Of a list. */
    onQuery?: (value0: string) => any
    /** How the app finds the tokens in the text: called with the text in every render. A list's tokens are its items, and this is not asked. Tokens that overlap one before them, that hold a line break or that are not on the text's characters are left out. */
    findTokens?: (value0: string) => any
    /** Text on several rows: the input is as high as `min_rows` while it holds less, grows to `max_rows`, and then scrolls. Tokens and text share each row and wrap as words do. */
    rows?: [number, number]
    /** What the input says while it is empty. */
    placeholder?: string
    /** Whether the placeholder is also drawn after the tokens while nothing is typed after them: `KON-63 × Add a task…`, a prompt for the next item. It stands where the caret at the end does, in the placeholder's part's style, and goes as a character is typed or an input method composes; it is no part of the value. Off by default: the placeholder is drawn only while the input is empty. */
    placeholderAfterTokens?: boolean
    /** A `TokenInputSize`, or a size the theme's recipe names. */
    size?: string
    /** Whether what the input holds is wrong. Of invalid, warning and valid, the first that is set is the one shown. */
    invalid?: boolean
    /** Whether what the input holds is allowed with a caveat. */
    warning?: boolean
    /** Whether what the input holds was checked and is right. */
    valid?: boolean
    /** Whether the input can be read, selected and copied, and not changed. Its tokens have no cross. */
    readOnly?: boolean
    /** Whether the input takes no input. Its tokens have no cross. */
    disabled?: boolean
    /** What the input is called, to what reads the tree. A field gives it its label unless it has its own. */
    label?: string
    /** Whether the input is as wide as what holds it, in place of the design's 260. */
    fullWidth?: boolean
    /** Puts the input in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Called before an edit is made, with what the input will hold: a handler may refuse it (`TextInputEvent::prevent_default`). Taking a token away by its cross is an edit too. Over a list the text of the event is the one the input keeps the list as: `TokenInput::on_change` and `TokenInput::on_query` say what a person did there. */
    onInput?: (value0: { oldValue?: string; newValue?: string }) => any
    /** Called when the focus leaves the input, by Tab, by a press elsewhere or by the app, with what is typed in it: the text it holds, or of a list the draft, after `TokenInput::commit_on_blur` made an item of it. Where a form checks what was typed as the person leaves the field; the list is the app's signal. A second handler is called after the first. */
    onBlur?: (value0: string) => any
    /** The controller the app keeps for this input, which reads its selection and puts text at it: a token chosen from a picker of the app's. */
    controller?: Native<"text input controller">
    /** The name the input's value has in the form it is in. */
    name?: string
    /** Styles one part of this input over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the control: what is typed in and focused. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const TokenInput: (props: TokenInputProps) => LurqElement

  /** lurq::ui's Toolbar, built from its own setters. */
  export interface ToolbarProps extends Omit<Modifiers, "size" | "disabled" | "id" | "focusable"> {
    /** A thing of the bar, after the ones it has: a button, a toggle, a group of toggles, a select, a `ToolbarItem`, a `ToolbarGroup`, `Toolbar::separator`, `Toolbar::spacer`. */
    item?: Child
    /** Its `items`. */
    items?: Child | Child[]
    /** A `ToolbarVariant`, or a variant the theme's recipe names. */
    variant?: string
    /** The size of the bar's buttons and toggles: a `ToolbarSize`, small by default, as the board draws the bar. The bar is as high as they are and its padding. */
    size?: string
    /** Whether the controls that do not fit go into a menu at the end of the bar. Without it, a bar narrower than its controls cuts them off. */
    overflow?: boolean
    /** What the bar is called, to what reads the tree: "Formatting". */
    label?: string
    /** What the More button is called, in its tooltip and to what reads the tree: "More" by default. */
    moreLabel?: string
    /** A command that is never in the bar, only in the menu of its More button, after what did not fit: a command a person seldom needs ("Settings", "Customize"). With one, the More button is always there. */
    secondaryCommand?: ToolbarCommandOptions
    /** Commands that are only in the menu, after the ones the bar has. */
    secondaryCommands?: ToolbarCommandOptions | ToolbarCommandOptions[]
    /** The icon of the More button, by its name in the theme's set: three dots by default, a command bar's chevron. */
    moreIcon?: string
    /** Whether the bar's controls take no input: a bar of a document that is read only. Each button, toggle and group of toggles in it is disabled, and so are the items of its menu and its More button. An element given as it is (`ToolbarItem::element`) is the app's to disable. */
    disabled?: boolean
    /** Puts the bar in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this toolbar over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the bar. Its More button has this id with `-more` after it, and the menu `-menu`. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export const Toolbar: (props: ToolbarProps) => LurqElement

  /** lurq::ui's Tooltip, built from its own setters. */
  export interface TooltipProps extends Omit<Modifiers, "maxWidth" | "offset" | "disabled" | "id"> {
    /** What `Tooltip` needs: its `text`. */
    text?: string
    /** The keys of a shortcut that does what the element does, after the text: "Ctrl+B". */
    shortcut?: string
    /** A second line under the text, which says more: "Signed in as ada@example.com" under "Switch account". The text is then its title, in a medium weight; both wrap at the box's greatest width. */
    note?: string
    /** Whether its text is a path, a command or code, set in the theme's mono family. */
    mono?: boolean
    /** The widest the box is before its text wraps, in place of the recipe's (200 in the design's): a path says itself on one line where the tooltip is given room for it. */
    maxWidth?: Length
    /** Shows the tooltip only while the text whose ref `text` is is cut, as the last layout drew it: ended by an ellipsis where its room ran out, or cut to a limit of lines (`ElementRef::text_cut`). A label that says itself whole in its tooltip has one only where it is not whole already. The pointer and the focus show it as they would; a text that fits shows nothing, and is not described by it to what reads the tree, since it says the same itself. `text` is the label's own ref, in the element the tooltip is mounted on or anywhere else. With a `hint` it says the hint while the text is whole, and is shown then too. */
    whenCut?: ElementRef
    /** What the tooltip says while the text `when_cut` names is whole, in place of showing nothing: a tab whose label is a short key says the page's title while the key fits, and the title is its text, said while the key is cut too. Tooling is told the element is described by the hint. An empty hint is none. */
    hint?: string
    /** Keeps the tooltip clear of `frame`, an element around the one it describes, on the side it opens on: its distance is measured from the frame's edge, and along it the tooltip lines up with its element as its placement says. A chip's tooltip over the field the chip sits in, not over the chip. Where the frame has no room on that side it goes to the frame's other side (`Overlay::clear_of`). */
    over?: ElementRef
    /** Which side of what it describes the tooltip is on, where there is room, and which edge of it it lines up with: above it and centered (`Placement::Top`) by default. */
    placement?: "topStart" | "top" | "topEnd" | "bottomStart" | "bottom" | "bottomEnd" | "leftStart" | "left" | "leftEnd" | "rightStart" | "right" | "rightEnd"
    /** How far the tooltip stands from what it describes, in place of what the theme gives it (6 in the design's). The pointer crosses it to the tooltip without the tooltip going. */
    offset?: Length
    /** What the tooltip does where there is no room for it on its side: goes to the other side, then is moved into the window, by default. */
    collision?: "none" | "clamp" | "flip" | "flipThenClamp"
    /** Whether a triangle points from the box to what it describes. */
    arrow?: boolean
    /** How long the pointer rests on the element before the tooltip shows: a duration of the theme's, or a set one; `TOOLTIP_DELAY` unless this says otherwise. The keyboard's focus shows it at once, and so does the pointer within `TOOLTIP_SKIP_DELAY` of another tooltip going. */
    openDelay?: number
    /** How long the tooltip stays after the pointer left both it and the element: time to cross the room between them. 100 ms by default. */
    closeDelay?: number
    /** Shows the tooltip whatever the pointer and the focus do (`Some(true)`), or never (`Some(false)`); `None`, as it starts, leaves it to them. For a gallery, a test, a tour of the app. */
    forceOpen?: boolean | null
    /** Whether the tooltip never shows: the element is as it would be without it. */
    disabled?: boolean
    /** Puts the tooltip in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this tooltip over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the tooltip's root: what shows. */
    id?: string
    children?: string | number | (string | number)[]
  }
  export const Tooltip: (props: TooltipProps) => LurqElement

  /** lurq::ui's Tour, built from its own setters. */
  export interface TourProps extends Omit<Modifiers, "offset" | "id"> {
    /** What `Tour` needs: its `current`. */
    current?: (number | null) | Signal<number | null>
    /** Adds a step after those it has. */
    step?: TourStepOptions
    /** Adds several steps. */
    steps?: TourStepOptions | TourStepOptions[]
    /** The label of the button that goes back a step: "Back" by default. */
    backLabel?: string
    /** The label of the button that goes on a step: "Next" by default. */
    nextLabel?: string
    /** The label of the button that goes on from the last step and ends the tour: "Done" by default. */
    doneLabel?: string
    /** The label of the button that leaves the tour before its end: "Skip" by default. */
    skipLabel?: string
    /** Whether every step but the last has a quiet button that leaves the tour, "Skip", before the others. A press of it leaves as Escape does. It has none by default, as the design draws none. */
    skipButton?: boolean
    /** How its tips look. */
    variant?: string
    /** Which side of what they point at its tips are on, where a step does not say: under it and centered (`Placement::Bottom`) by default. */
    placement?: "topStart" | "top" | "topEnd" | "bottomStart" | "bottom" | "bottomEnd" | "leftStart" | "left" | "leftEnd" | "rightStart" | "right" | "rightEnd"
    /** How far its tips stand from what they point at, in place of what the theme gives them. */
    offset?: Length
    /** What its tips do where there is no room for them on their side: go to the other side, then are moved into the window, by default. */
    collision?: "none" | "clamp" | "flip" | "flipThenClamp"
    /** Whether its tips have an arrow. They have by default. */
    arrow?: boolean
    /** Whether the focus goes into the step's card as the tour starts, and back to what had it as the tour ends. It does by default: a tour is gone through before a person goes on. Without, Tab goes into the card from what it points at. */
    takesFocus?: boolean
    /** Whether Tab stays in the step's card while the focus is in it: from its last button Tab goes to its first, and Shift+Tab from its first to its last. It does by default; without, Tab goes on from the card's last button to what follows what the step points at. The card closes nothing behind it either way: the page answers the pointer, and Escape leaves the tour. */
    trapsTab?: boolean
    /** Whether Escape leaves the tour. It does by default. */
    dismissOnEscape?: boolean
    /** Whether a press outside the step's tip leaves the tour. It does not by default. */
    dismissOnOutsidePress?: boolean
    /** Told the step the tour is at after a person changed it, `None` as they end or leave it: after a bound signal is set, and before `on_finish` and `on_dismiss`. Not told when the app sets the signal, nor for a step it is at already. A second handler is called after the first. */
    onChange?: (value0: number | null) => any
    /** What is told when the last step's button is pressed, after the signal is `None`; not when Escape leaves the tour. A second handler is called after the first. */
    onFinish?: () => any
    /** What is told after Escape, "Skip" or a press outside left the tour, the signal `None` already; not when its last step's button ends it. A second handler is called after the first. */
    onDismiss?: () => any
    /** Puts its tips in a state the theme's recipe names, or takes them out of it. */
    state?: [string, boolean]
    /** Styles one part of its tips over what the theme gives them. */
    style?: [string, PartStyleOptions]
    /** The id of the root of the tip that shows, whichever step it is, where the step has none of its own. Its buttons are `<id>-primary`, `<id>-secondary` and, for "Skip", `<id>-tertiary`. */
    id?: string
  }
  export const Tour: (props: TourProps) => LurqElement

  /** lurq::ui's TrayPopover, built from its own setters. */
  export interface TrayPopoverProps extends Omit<Modifiers, "offset" | "width" | "id"> {
    /** What `TrayPopover` needs: its `title`. */
    title?: string
    /** The app's mark before its title, in place of an icon on the tile: its own picture, 28 by 28. */
    media?: Child
    /** The app's mark as an icon of the theme's set, on a tile of the primary color. */
    icon?: string
    /** How the app is doing, under its title after a dot: "Synced just now". */
    status?: string
    /** The tone of the status, which colors its dot: a `TrayStatusVariant`, `Success` by default, or a name the theme's recipe gives. */
    statusVariant?: string
    /** Adds a row under those it has: a `TrayAction`, a `TrayToggle`, or a `TrayItem`. */
    item?: "separator"
    /** Adds several rows. */
    items?: "separator" | "separator"[]
    /** Adds a line under the rows it has, between two groups of them. The line under the header is there by itself. */
    separator?: boolean
    /** Adds several things of the app's own. */
    children?: Child | Child[]
    /** Shows the panel over the window beside `anchor` while `open` is `true`, in place of where it is declared: under it, its end at the anchor's end, 6 from it. */
    anchored?: [boolean | Signal<boolean>, ElementRef]
    /** Which side of its anchor an anchored panel is on, and which edge of it it lines up with: `Placement::BottomEnd` by default, as under a menu bar; `Placement::TopEnd` over a taskbar. */
    placement?: "topStart" | "top" | "topEnd" | "bottomStart" | "bottom" | "bottomEnd" | "leftStart" | "left" | "leftEnd" | "rightStart" | "right" | "rightEnd"
    /** How far an anchored panel is from its anchor, along the side it is on: 6 by default. */
    offset?: Length
    /** What an anchored panel does where there is no room for it on its side: goes to the other side, then is moved into the window, by default. */
    collision?: "none" | "clamp" | "flip" | "flipThenClamp"
    /** Whether Escape closes an anchored panel. `true` by default. */
    dismissOnEscape?: boolean
    /** Whether a press outside an anchored panel and its anchor closes it. `true` by default. */
    dismissOnOutsidePress?: boolean
    /** What runs after a person closed an anchored panel by a press outside it or Escape; not when the app sets the signal, and not on a command. A second handler is called after the first. */
    onDismiss?: () => any
    /** How wide the panel is, in place of what the theme gives it (280 in the design's). */
    width?: Length
    /** What the panel is called to tooling that reads the tree, in place of its title. */
    label?: string
    /** Puts the tray popover in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this tray popover over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the panel. */
    id?: string
  }
  export const TrayPopover: (props: TrayPopoverProps) => LurqElement

  /** lurq::ui's Watermark, built from its own setters. */
  export interface WatermarkProps extends Omit<Modifiers, "offset" | "id"> {
    /** What `Watermark` needs: its `text`. */
    text?: string
    /** A picture repeated in place of the text: a logo, a stamp. It is the app's, at the size it gives it; it is turned as the text would be, and faint. */
    media?: Child
    /** The room between one mark's box and the next, across and down, before the marks are turned: the design's 27 and 29. */
    gap?: [number, number]
    /** How far each mark is turned, in degrees, clockwise where it is more than nothing: the design's -20, rising to the right. Nothing lays the marks level. */
    angle?: number
    /** Where the first mark's box is from the top left of what is covered, before it is turned: the design's -20 and 18. The marks go on from it every way. */
    offset?: [number, number]
    /** How much further along every other row is: the design's 40, so the rows do not line up. Nothing lines them up. */
    stagger?: number
    /** What the watermark covers, more than one thing laid one over another from its top left. */
    children?: Child | Child[]
    /** Puts the watermark in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this watermark over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the root. */
    id?: string
  }
  export const Watermark: (props: WatermarkProps) => LurqElement

  /** lurq::ui's Waveform, built from its own setters. */
  export interface WaveformProps extends Omit<Modifiers, "disabled" | "id"> {
    /** What `Waveform` needs: its `progress`. */
    progress?: number | Signal<number>
    /** What `Waveform` needs: its `peaks`. */
    peaks?: number | number[]
    /** Whether nothing of it was heard yet: every bar is then in the color of the part not played. */
    unheard?: boolean
    /** How far an arrow key moves it, from 0 to 1: a twentieth unless told. */
    step?: number
    /** What it is called, to what reads the tree: "Seek" unless told. */
    label?: string
    /** Whether it takes no input: half its opacity. */
    disabled?: boolean
    /** Called with where a person moves it to, from 0 to 1. Each call adds a handler. */
    onChange?: (value0: number) => any
    /** Called with where it is when a drag is let go, a press is over or a key's step is made, where it moved. Each call adds a handler. */
    onChangeEnd?: (value0: number) => any
    /** Puts the waveform in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this waveform over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the waveform: of what is pressed and focused, where it is operated. */
    id?: string
  }
  export const Waveform: (props: WaveformProps) => LurqElement

  /** lurq::ui's WindowChrome, built from its own setters. */
  export interface WindowChromeProps extends Omit<Modifiers, "border" | "id"> {
    /** Draws the bar as `platform` has it, in place of the platform the app runs on (`WindowPlatform::current`). */
    platform?: "windows" | "macos" | "gnome" | "kde"
    /** The app's icon in the bar, where the platform shows one (Windows and KDE): a name of the theme's icons, an image of the app's (`ImageData`, with the `raster` feature), or `None` for none. By default the window's own: the image the app set as the window's icon (`WindowHandle::set_icon` or the shell's `with_icon`), or a box where it has none. See `WindowChromeIcon`. */
    icon?: "window" | "none"
    /** The window's title, shown in the bar (before the tabs in a bar with tabs) and given to the window, where the system shows it (the task bar, the window switcher). It ends with an ellipsis where the bar has no room for it. */
    title?: string
    /** The bar's name to what reads the tree. Its title by default. */
    label?: string
    /** What the app puts at the start of the bar, after the icon (after the lights on macOS): a menubar, as an editor has its menus there; a button. A press there is the element's: it does not drag the window. It gives way when the bar is short of room as its own flex settings say (`flex_shrink`, a least width, a give-way order): with none, it keeps its width. */
    leading?: Child
    /** What the app puts at the end of the bar, before the window's controls (after the title on macOS): a search, an account. A press there is the element's: it does not drag the window. */
    trailing?: Child
    /** Tabs in the bar (`WindowTabs`): the bar is the board's bar with tabs, higher, with no line under it, the app's icon and title (where it has them) before the tabs, the tabs on its bottom edge so that the selected one runs into the content. The bar's room the tabs leave still drags the window. */
    tabs?: Child
    /** The window's controls: which there are, their names, and what the close one tells the app. */
    controls?: WindowControlsOptions
    /** What the window shows under the bar. */
    content?: Child
    /** A layer laid over the whole window, under the title bar's inset, as the engine's chrome has them. */
    overlay?: Child
    /** Layers laid over the whole window, in order. */
    overlays?: Child | Child[]
    /** When the app draws the window's chrome: the engine's `WindowChromeMode`. On Windows and macOS by default. */
    mode?: "platformDefault" | "customDesktop" | "alwaysCustom" | "disabled"
    /** The zones along the window's edges that resize it: the engine's `ResizeHandlePolicy`. */
    resizeHandles?: "platformDefault" | "disabled"
    /** The line around the window: the engine's `ChromeBorderPolicy`, in the theme's `Border` by default. */
    border?: "platformDefault" | "hidden"
    /** Puts the chrome in a state the theme's recipe names, or takes it out: `WindowChromeState::Inactive` and `WindowChromeState::Maximized` for the still form, which has no window to read them from. */
    state?: [string, boolean]
    /** Styles one part of this chrome over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the bar. Its icon is `{id}-icon`, its title `{id}-title`, its controls `{id}-minimize`, `{id}-maximize` and `{id}-close`. */
    id?: string
  }
  export const WindowChrome: (props: WindowChromeProps) => LurqElement

  /** lurq::ui's Grid, built from its own setters. */
  export interface GridProps extends Omit<Modifiers, "alignItems"> {
    /** Its `with_children`. */
    withChildren?: Child | Child[]
    /** The columns, from the left. An item placed past the last of them adds columns as wide as their content. */
    columns?: Length | Length[]
    /** The rows, from the top. The rows the items need past the last of them are as tall as their content. */
    rows?: Length | Length[]
    /** The gap between columns and between rows: logical pixels or a `SpacingSize` role. */
    gap?: Length
    /** Its `column_gap`. */
    columnGap?: Length
    /** Its `row_gap`. */
    rowGap?: Length
    /** How an item sits in its cell from top to bottom. `Alignment::Stretch`, the default, makes it as tall as the cell. */
    alignItems?: "start" | "center" | "end" | "stretch"
    /** How an item sits in its cell from side to side. `Alignment::Stretch`, the default, makes it as wide as the cell. */
    justifyItems?: "start" | "center" | "end" | "stretch"
    children?: Child
  }
  export const Grid: (props: GridProps) => LurqElement

  /** lurq::ui's Pager, built from its own setters. */
  export interface PagerProps extends Omit<Modifiers, "width" | "height" | "id"> {
    /** What `Pager` needs: its `count`. */
    count?: number
    /** What `Pager` needs: its `page`. */
    page?: (value0: number) => any
    /** The page it is at, held by the app: the pager shows the page `index` says and goes there when it changes (over a few frames to a page that is built, at once to one further away), and sets it to the page a person brought it to, once it is at rest there. A pager given none starts at its first page and keeps where it is itself. */
    index?: number | Signal<number>
    /** Called with the page a person brought the pager to (a finger, a wheel, a key), once it is at rest there and after its `index` was set. Not called for a page the app set itself. Each call adds a handler. */
    onIndexChange?: (value0: number) => any
    /** Pages one under another, which is what it does unless told. */
    vertical?: boolean
    /** Pages one beside another. */
    horizontal?: boolean
    /** How many pages are built on each side of the one shown: 1 unless told, and never none, since the page a finger drags in must be there. More keeps what is further away alive at the cost of what it holds. */
    beside?: number
    /** Whether the keys turn it: they do unless told. */
    keys?: boolean
    /** How wide it is: all of its room unless told. */
    width?: Length
    /** How high it is: all of its room unless told. */
    height?: Length
    /** The id of its box. The list the pages scroll in is `{id}-pages`, and a page `{id}-page-{index}`. */
    id?: string
  }
  export const Pager: (props: PagerProps) => LurqElement

  /** lurq::ui's Popup, built from its own setters. */
  export interface PopupProps extends Omit<Modifiers, "offset" | "hitTest"> {
    /** What `Popup` needs: its `anchor`. */
    anchor?: ElementRef
    /** What `Popup` needs: its `content`. */
    content?: Child
    /** Its `open`. */
    open?: boolean | Signal<boolean>
    /** Its `open_signal`. */
    openSignal?: boolean | Signal<boolean>
    /** Its `open_when`. */
    openWhen?: boolean
    /** Its `placement`. */
    placement?: "topStart" | "top" | "topEnd" | "bottomStart" | "bottom" | "bottomEnd" | "leftStart" | "left" | "leftEnd" | "rightStart" | "right" | "rightEnd"
    /** Its `offset`. */
    offset?: [number, number]
    /** Its `match_anchor_width`. */
    matchAnchorWidth?: boolean
    /** Keeps the popup inside the box of `element` besides the window: see `Overlay::within`. */
    within?: ElementRef
    /** Keeps the popup inside the box of `element` less an inset on each side, top, right, bottom and left: see `Overlay::within_inset`. */
    withinInset?: [ElementRef, number, number, number, number]
    /** Places the popup by the box of `element` in place of its anchor's: see `Overlay::placed_by`. */
    placedBy?: ElementRef
    /** Keeps the popup clear of the box of `element` on the side it opens on: see `Overlay::clear_of`. */
    clearOf?: ElementRef
    /** Its `collision`. */
    collision?: "none" | "clamp" | "flip" | "flipThenClamp"
    /** Its `hit_test`. */
    hitTest?: "auto" | "none" | "contentOnly"
    /** Its `dismiss_on_outside_click`. */
    dismissOnOutsideClick?: boolean
    /** Whether the press that closes the popup also reaches the element under the pointer. Defaults to `OutsidePress::Consume`: the press only closes it. */
    outsidePress?: "consume" | "passThrough"
    /** Whether the keyboard focus goes into the popup as it opens and back as it closes, and Tab goes through it right after its anchor: see `Overlay::takes_focus`. Off by default. */
    takesFocus?: boolean
    /** Whether Tab goes through the popup right after its anchor while the focus stays where it is as it opens: see `Overlay::tab_after_anchor`. Off by default. */
    tabAfterAnchor?: boolean
    /** Whether Tab stays in the popup while the focus is in it, going round from its last element to its first: see `Overlay::traps_tab`. Off by default. */
    trapsTab?: boolean
    /** Its `dismiss_on_escape`. */
    dismissOnEscape?: boolean
    /** What runs after a press outside the popup or Escape closed it: see `Overlay::on_dismiss`. */
    onDismiss?: () => any
    /** A point of the window, in logical pixels, that the popup stands at in place of its anchor, kept inside the window: see `Overlay::at`. A context menu's. */
    at?: [number, number] | null
    /** Whether the anchor is this popup's trigger, which a left press opens. While another dropdown is open, a press on a trigger closes it and goes on to the trigger, so one press switches dropdowns. Defaults to `true`; set `false` when a left press on the anchor does something else, as for a context menu or an autocomplete list. */
    switchOnAnchorPress?: boolean
    children?: string | number | (string | number)[]
  }
  export const Popup: (props: PopupProps) => LurqElement

  /** lurq::ui's Svg, built from its own setters. */
  export interface SvgProps extends Modifiers {
    /** What `Svg` needs: its `svg`. */
    svg?: string
  }
  export const Svg: (props: SvgProps) => LurqElement

  /** lurq's Draggable: its child moved by a drag, told its start, its moves and its end. */
  export interface DraggableProps extends Omit<Modifiers, "onDragStart" | "onDragMove" | "onDragEnd" | "startDragButtons"> {
    /** Its `on_drag_start`. */
    onDragStart?: (value0: { x?: number; y?: number; startX?: number; startY?: number; deltaX?: number; deltaY?: number; totalDeltaX?: number; totalDeltaY?: number; outsideWindow?: boolean }) => any
    /** Its `on_drag_move`. */
    onDragMove?: (value0: { x?: number; y?: number; startX?: number; startY?: number; deltaX?: number; deltaY?: number; totalDeltaX?: number; totalDeltaY?: number; outsideWindow?: boolean }) => any
    /** Its `on_drag_end`. */
    onDragEnd?: (value0: { x?: number; y?: number; startX?: number; startY?: number; deltaX?: number; deltaY?: number; totalDeltaX?: number; totalDeltaY?: number; outsideWindow?: boolean }) => any
    /** Its `start_drag_buttons`. */
    startDragButtons?: string | string[]
    /** Its `drop_miss_behavior`. */
    dropMissBehavior?: "keepPosition" | "revertToDragStart"
    /** Its `override_policy`. */
    overridePolicy?: "keep" | "clear"
    /** Its `movement`. */
    movement?: "automatic" | "manual"
    /** Its `element_ref`. */
    elementRef?: ElementRef
    /** Its `follower`. */
    follower?: ElementRef
    /** Its `followers`. */
    followers?: ElementRef | ElementRef[]
    /** Its `payload`. */
    payload?: any
    children?: Child
  }
  export const Draggable: (props: DraggableProps) => LurqElement

  /** lurq's DragContainer: the bounds its draggable children are kept in. */
  export interface DragContainerProps extends Modifiers {
    /** Its `bounds`. */
    bounds?: "none" | "selfBounds"
    children?: Child
  }
  export const DragContainer: (props: DragContainerProps) => LurqElement

  /** lurq's ActivityIndicator: a spinner of the platform's look. */
  export interface ActivityIndicatorProps extends Omit<Modifiers, "size"> {
    /** Its `size`. */
    size?: number
    /** Its `color`. */
    color?: string
    /** Its `animating`. */
    animating?: boolean
  }
  export const ActivityIndicator: (props: ActivityIndicatorProps) => LurqElement

  /** lurq's PullToRefresh: its list refreshed by a pull past its top. */
  export interface PullToRefreshProps extends Modifiers {
    /** What `PullToRefreshProps` needs: its `refreshing`. */
    refreshing?: boolean | Signal<boolean>
    /** What `PullToRefreshProps` needs: its `scroll`. */
    scroll?: Native<"scroll state">
    /** What is called when the list asks for a refresh, after `refreshing` is set. */
    onRefresh?: () => any
    /** How far under the list's top its content starts: a bar the list goes on under. The spinner stands under it. */
    top?: number
    /** Its `style`. */
    style?: PullToRefreshStyleOptions
    children?: Child
  }
  export const PullToRefresh: (props: PullToRefreshProps) => LurqElement

  /** lurq's SwipeRow: its content swiped aside to show its actions. */
  export interface SwipeRowProps extends Modifiers {
    /** The actions shown at the row's trailing edge, the first of them at the edge: the one a swipe all the way does. */
    trailing?: SwipeActionOptions | SwipeActionOptions[]
    /** The actions shown at the row's leading edge, the first of them at the edge. */
    leading?: SwipeActionOptions | SwipeActionOptions[]
    /** Its `style`. */
    style?: { actionWidth?: number; titleSize?: number; fullSwipe?: number; throw?: number; duration?: number; haptic?: boolean }
    /** Which side of the row is open, to read and to set: 0 for neither, -1 for the trailing actions and 1 for the leading ones. A list that lets one row be open at a time closes the others with it. */
    open?: number | Signal<number>
    children?: Child
  }
  export const SwipeRow: (props: SwipeRowProps) => LurqElement

  /** lurq's ZoomScroll: its content zoomed by a pinch, a wheel or a double tap, and scrolled. */
  export interface ZoomScrollProps extends Omit<Modifiers, "width" | "height" | "range"> {
    /** What `ZoomScrollProps` needs: its `width`. */
    width?: number
    /** What `ZoomScrollProps` needs: its `height`. */
    height?: number
    /** The smallest and the largest scale a pinch goes to: 1 and 4 unless set. A photo larger than the screen has a smallest scale below 1, the one it fits at. */
    range?: [number, number]
    /** The scale a double tap goes to from the smallest, as a share of the smallest: 2 unless set. `None` leaves a double tap to the content. */
    doubleTap?: number | null
    /** A mouse's wheel brings the content closer and further about the pointer, by `step` at a notch (1.5: half as large again), in place of scrolling it: how a photo or a map is looked at with a mouse. Away from the hand is closer, toward it further. Without it the wheel scrolls the content, as in any list, and zooms with Ctrl held (by 1.5 at a notch). A touchpad's two fingers scroll the content either way; Ctrl and them, or their pinch, zoom by `step` for the travel of a notch. */
    wheelZoom?: number
    /** A press held and moved carries the content with it, as a finger does: for a mouse, which scrolls no list by dragging it. */
    dragPan?: boolean
    /** Whether the scroll bars show where the content is larger than the view: they do unless told. A viewer that pans by a drag and by the keys, over a picture's black, shows none. */
    scrollbars?: boolean
    /** The scale the content is shown at, to read and to set. A scale set from outside (a button, a key) keeps the middle of the view where it is. */
    zoom?: number | Signal<number>
    /** The state of the list that scrolls the content, for the app to read where it is and to scroll it. */
    scroll?: Native<"scroll state">
    children?: Child
  }
  export const ZoomScroll: (props: ZoomScrollProps) => LurqElement

  /** lurq's Markdown: a document of Markdown, drawn. */
  export interface MarkdownProps extends Omit<Modifiers, "selectable" | "width"> {
    /** What `MarkdownProps` needs: its `source`. */
    source?: string
    /** Puts the document in a state the theme's `RichTextEditor` recipe names, or takes it out. A document is drawn from the parts of that recipe, as an editor that is read only is: one in the same states looks the same. */
    state?: [string, boolean]
    /** Styles one part of the `RichTextEditor` recipe for this document, over what the theme gives it (`RichTextEditorPart`): a heading, a list, a quote, a table. */
    partStyle?: [string, PartStyleOptions]
    /** Reads `[target]` and `[target|words]` as wiki links: links to `target`, which show their words, or where they have none the title `title` gives the target, else the target itself. A press follows one as it does any link: `on_link_select` and `on_link_activate` are told it, its `destination` the target, and without them a target that is a path of the app (`/slug`) navigates the router. Without this `[target]` is text. */
    wikiLinks?: (value0: string) => any
    /** Gives each of the document's code blocks what a `CodeBlock` has, as the block lurq builds is given to `blocks` with its code and its language, and what it returns is drawn: a fold after 8 lines and a bar that says how many lines it has, a state of the theme's recipe, a scroll part of its own. */
    codeBlocks?: (value0: {  }, value1: { code?: string; language?: string }) => any
    /** Called when a person checks or unchecks a task (`-  `, `- x`), with the task's index among the document's tasks, from 0, and whether it is checked now. The source is the app's: it writes the change into it. Without it a task's box is read only: it says whether the task is done, takes neither the pointer nor the focus, and is in the checkbox's disabled look. It is also in the checkbox's state `read_only`, which a theme's rules for `Checkbox` can draw apart from a disabled checkbox's, as `recipe.when(Selector::new().state("read_only"), CheckboxPart::Root, |s| s.opacity(1.0))`. */
    onTaskChange?: (value0: number, value1: boolean) => any
    /** Its `style`. */
    style?: { fontFamily?: string; fontSize?: number; lineHeight?: number; weight?: number; style?: "normal" | "italic"; textAlign?: "start" | "left" | "center" | "right" | "justified" | "end"; letterSpacing?: number; color?: string; shadow?: { offsetX?: number; offsetY?: number; blurRadius?: number; color?: string }; underline?: { color?: string; thickness?: number; offset?: number }; strikethrough?: { color?: string; thickness?: number }; case?: "asWritten" | "upper" | "lower" }
    /** Fills behind ranges of the document's words, such as the matches of a search: one per laid-out line a range covers, each in its own color, under the glyphs and under a selection. Ranges are in bytes of the document's rendered text (`Self::rendered_text`), not of its source; a range may run over several paragraphs. Links, code and lists render as without them. */
    highlights?: TextHighlightOptions | TextHighlightOptions[]
    /** Its `selectable`. */
    selectable?: boolean
    /** Its `width`. */
    width?: Length
    /** Sizes the document to its content instead of filling its container, like CSS `width: fit-content; max-width: 100%`: the document is as wide as its widest block, and never wider than its container, where its text wraps. Off by default: the document and every block in it fill the container's width. */
    fitContent?: boolean
    /** Called when a link is followed: clicked with the left button, or Enter while it has keyboard focus. It runs inside the input's dispatch, so `is_synthetic_input` tells a person's press from synthetic input (an MCP client's). It is given the same `MarkdownLink` the presentation hook saw, with its `index`. Without it and without `on_link_activate`, a link to an in-app path (`/`, `#` or `?`) navigates the router, when there is one. */
    onLinkSelect?: (value0: { destination?: string; title?: string; text?: string }) => any
    /** Called when a link is activated, with the input that did it: a left click, a middle click, or Enter while the link has keyboard focus. The `MouseEvent` says which: its `button` (`Left` or `Middle`; `Left` for Enter), its modifiers (`shift`, `ctrl`, `alt`, and `meta`: Cmd on macOS, the Windows key on Windows) and `from_keyboard` for Enter. An app follows browser rules with it: a middle click or Ctrl+click (Cmd+click on macOS) opens the link in the background, Ctrl+Shift+click opens it in front. */
    onLinkActivate?: (value0: { destination?: string; title?: string; text?: string }, value1: MouseEvent) => any
    /** Called when a person asks for a link beside what is open, in place of following it, as `ListItem::on_open_aside` is: a middle click, or a click with Ctrl held (Cmd on macOS) and Ctrl+Enter while the link has the focus. An app with tabs opens the link in a new one. It is given the link and the press, whose `shift` asks for a tab that is switched to. Such a press is its alone: `on_link_select` is not called and the router is not navigated. `on_link_activate`, where it is set too, is told of the press first, as of every one. */
    onLinkOpenAside?: (value0: { destination?: string; title?: string; text?: string }, value1: MouseEvent) => any
    /** Decides how each link is shown: as a link with its own looks, trailing runs and tooltip, or as text (`MarkdownLinkPresentation`). It is called once per link and render with the exact link the document follows, so what a link shows always comes from the destination it opens. Without it, every link is a link in the theme's looks. */
    linkPresentation?: (value0: { destination?: string; title?: string; text?: string }) => any
    /** Lets the app draw a list block itself: called for every list of the document, it returns the element to draw instead, or `None` to draw the list as usual. Decide from `MarkdownList::items` before drawing anything with the list's `inlines` or `blocks`, since drawing numbers the links it draws. */
    listView?: (value0: { ordered?: boolean; start?: number; count?: number }) => any
  }
  export const Markdown: (props: MarkdownProps) => LurqElement

  /** lurq's Form: the fields of the form it is given, submitted by Enter and its submit button. */
  export interface FormProps extends Modifiers {
    /** What `FormProps` needs: its `form`. */
    form?: Native<"form">
    /** Its `on_submit_data`. */
    onSubmitData?: (value0: ([string, string]) | ([string, string])[]) => any
    children?: Child
  }
  export const Form: (props: FormProps) => LurqElement

  /** lurq's FormTextInput: a text field of a form, its label, hint and error. */
  export interface FormTextInputProps extends Omit<Modifiers, "placeholder" | "height"> {
    /** What `FormTextInputProps` needs: its `control`. */
    control?: Native<"text field">
    /** Its `label`. */
    label?: string
    /** Its `hint`. */
    hint?: string
    /** Its `placeholder`. */
    placeholder?: string
    /** Its `height`. */
    height?: Length
    /** Its `multiline`. */
    multiline?: boolean
  }
  export const FormTextInput: (props: FormTextInputProps) => LurqElement

  /** lurq's FormCheckboxInput: a flag field of a form. */
  export interface FormCheckboxInputProps extends Modifiers {
    /** What `FormCheckboxInputProps` needs: its `control`. */
    control?: Native<"flag field">
    /** Its `label`. */
    label?: string
    /** Its `hint`. */
    hint?: string
  }
  export const FormCheckboxInput: (props: FormCheckboxInputProps) => LurqElement

  /** lurq's FormSliderInput: a number field of a form, by a slider. */
  export interface FormSliderInputProps extends Omit<Modifiers, "range"> {
    /** What `FormSliderInputProps` needs: its `control`. */
    control?: Native<"number field">
    /** Its `label`. */
    label?: string
    /** Its `hint`. */
    hint?: string
    /** Its `range`. */
    range?: [number, number]
  }
  export const FormSliderInput: (props: FormSliderInputProps) => LurqElement

  /** lurq's FormRangeSliderInput: a range field of a form, by a slider of two thumbs. */
  export interface FormRangeSliderInputProps extends Omit<Modifiers, "range"> {
    /** What `FormRangeSliderInputProps` needs: its `control`. */
    control?: Native<"range field">
    /** Its `label`. */
    label?: string
    /** Its `hint`. */
    hint?: string
    /** Its `range`. */
    range?: [number, number]
  }
  export const FormRangeSliderInput: (props: FormRangeSliderInputProps) => LurqElement

  /** lurq's FormPrimaryButton: a form's button, its submit where it says so. */
  export interface FormPrimaryButtonProps extends Omit<Modifiers, "onClick"> {
    /** What `FormPrimaryButtonProps` needs: its `label`. */
    label?: string
    /** Its `submit`. */
    submit?: boolean
    /** Its `button`. */
    button?: boolean
    /** Its `on_click`. */
    onClick?: (value0: MouseEvent) => any
  }
  export const FormPrimaryButton: (props: FormPrimaryButtonProps) => LurqElement

  /** lurq's FormSecondaryButton: a form's other button. */
  export interface FormSecondaryButtonProps extends Omit<Modifiers, "onClick"> {
    /** What `FormSecondaryButtonProps` needs: its `label`. */
    label?: string
    /** Its `submit`. */
    submit?: boolean
    /** Its `button`. */
    button?: boolean
    /** Its `on_click`. */
    onClick?: (value0: MouseEvent) => any
  }
  export const FormSecondaryButton: (props: FormSecondaryButtonProps) => LurqElement

  /** lurq's FormField: the label, hint and error of a text field around its own control. */
  export interface FormFieldProps extends Modifiers {
    /** What `FormFieldProps` needs: its `control`. */
    control?: Native<"text field">
    /** Its `label`. */
    label?: string
    /** Its `hint`. */
    hint?: string
    /** Its `maybe_label`. */
    maybeLabel?: string | null
    /** Its `maybe_hint`. */
    maybeHint?: string | null
    children?: Child
  }
  export const FormField: (props: FormFieldProps) => LurqElement

  /** lurq's FormField of a number field around its own control. */
  export interface FormNumberFieldProps extends Modifiers {
    /** What `FormFieldProps` needs: its `control`. */
    control?: Native<"number field">
    /** Its `label`. */
    label?: string
    /** Its `hint`. */
    hint?: string
    /** Its `maybe_label`. */
    maybeLabel?: string | null
    /** Its `maybe_hint`. */
    maybeHint?: string | null
    children?: Child
  }
  export const FormNumberField: (props: FormNumberFieldProps) => LurqElement

  /** lurq's FormField of a flag field around its own control. */
  export interface FormFlagFieldProps extends Modifiers {
    /** What `FormFieldProps` needs: its `control`. */
    control?: Native<"flag field">
    /** Its `label`. */
    label?: string
    /** Its `hint`. */
    hint?: string
    /** Its `maybe_label`. */
    maybeLabel?: string | null
    /** Its `maybe_hint`. */
    maybeHint?: string | null
    children?: Child
  }
  export const FormFlagField: (props: FormFlagFieldProps) => LurqElement

  /** lurq's FormField of a range field around its own control. */
  export interface FormRangeFieldProps extends Modifiers {
    /** What `FormFieldProps` needs: its `control`. */
    control?: Native<"range field">
    /** Its `label`. */
    label?: string
    /** Its `hint`. */
    hint?: string
    /** Its `maybe_label`. */
    maybeLabel?: string | null
    /** Its `maybe_hint`. */
    maybeHint?: string | null
    children?: Child
  }
  export const FormRangeField: (props: FormRangeFieldProps) => LurqElement

  /** lurq's Canvas: a surface its paint function draws on, through a 2D context. */
  export interface CanvasProps extends Modifiers {
    /** Draws the canvas: given its 2D context, as a browser's canvas has one. */
    paint?: (value0: CanvasContext) => any
    /** What says the drawing changed: the canvas is painted again when it does. Without it, at each render. */
    paintKey?: number
    /** Drawn by the CPU, not the GPU. */
    software?: boolean
  }
  export const Canvas: (props: CanvasProps) => LurqElement

  export interface AccordionItemOptions {
    /** What `AccordionItem` needs: its `value`. */
    value?: string | number | boolean | null
    /** What `AccordionItem` needs: its `label`. */
    label?: string
    /** What `AccordionItem` needs: its `content`. */
    content?: Child
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
    /** Whether the item's header takes no input: it stays as it is, open or closed. */
    disabled?: boolean
    /** The id of the item's header: what is pressed. */
    id?: string
  }
  export interface AudioQueueItemOptions {
    /** What `AudioQueueItem` needs: its `title`. */
    title?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
    /** Who it is by, under the title. */
    description?: string
    /** The artwork, cut to a box of 32. Where there is none, the `music` glyph on the muted fill stands for it. */
    media?: Child
    /** How long it is, in seconds. */
    duration?: number
    /** Whether it cannot be played: half the opacity, and a press does nothing. */
    disabled?: boolean
    /** Called on a press of the row, after the queue's `on_change`. Each call adds a handler. */
    onSelect?: () => any
    /** Called on a press of the row's "more" button. Each call adds a handler. The button is there once one is given. */
    onMore?: () => any
    /** The ref the row's "more" button takes: what a menu of the app hangs from. */
    moreAnchor?: ElementRef
    /** The id of the row; its "more" button has it with `-more` after it. */
    id?: string
  }
  export interface AvatarOptions {
    /** What `Avatar` needs: its `name`. */
    name?: string
    /** The letters the face shows, in place of the initials it takes from the name: the app's own way of making them ("Ada Lovelace" as "AL" where the first two words give them, a project's one letter). The name stays what tooling that reads the tree calls the avatar. Empty letters show the icon of a person, as a name with no letters does. */
    initials?: string
    /** A picture of the person in place of the initials, which fills the avatar and is clipped to its shape: a `Picture` of pixels the app has, of a file or bytes it decodes, of a resource or an address the app's loader reads, with a cache key and a size to decode to where it wants them. While the picture is on its way, and when it did not come, the avatar shows its initials or its icon, and they go out over the picture when it is there. */
    picture?: PictureOptions
    /** An icon in place of the initials, by its name in the theme: for what is not a person, a bot or a team. `None` is no icon at all, not even the person a name with no letters has. */
    icon?: string
    /** An `AvatarSize`, or a size the theme's recipe names. */
    size?: string
    /** Its `shape`. */
    shape?: "circle" | "square"
    /** The dot at its corner that says whether the person is there; `None` for no dot. */
    presence?: "online" | "away" | "busy" | "offline" | null
    /** What the dot says to tooling that reads the tree, after the name, in place of the presence's own word ("online", "away", "busy", "offline"): the app's word for it, or the word in another language. */
    presenceLabel?: string
    /** Puts the avatar in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this avatar over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the avatar's root. */
    id?: string
  }
  export interface BarListItemOptions {
    /** What `BarListItem` needs: its `name`. */
    name?: string
    /** What `BarListItem` needs: its `value`. */
    value?: number
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
    /** The color this row's bar is drawn in, a role of the palette or a color, in place of the list's: the one row to point at. */
    color?: string
    /** Called when the row is pressed, or Enter or Space is pressed while it has the focus, before the list's `on_select`. A row with a handler is pressed. A second handler is called after the first. */
    onSelect?: () => any
    /** Whether a row that is pressed takes nothing now: it is faded and the keys pass it by. */
    disabled?: boolean
    /** The id of the row. */
    id?: string
  }
  export interface BreadcrumbStepOptions {
    /** What `BreadcrumbStep` needs: its `label`. */
    label?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
    /** What the step stands for, which the breadcrumb's handler is told when it is followed: a route, a path, a key. */
    value?: string
    /** An icon before the text, by its name in the theme's set. */
    icon?: string
    /** Whether the step is not followed: it is dimmed, not a stop of Tab, and its item in the menu of the hidden steps is disabled. A place one may not go to from here. */
    disabled?: boolean
    /** Whether the step is a link, over what its place makes it: every step but the last is one unless told otherwise, and the last is the page one is on. `link(true)` on the last step makes it a link like the others, and the trail then has no current page: an editor's form whose trail ends with the record it edits. `link(false)` on a step before it makes it plain text (`BreadcrumbPart::Text`): a place on the way that cannot be gone to, which is no stop of Tab, is not followed, and is disabled in the menu of the hidden steps. `link(false)` on the last step leaves it the page one is on. */
    link?: boolean
    /** Puts this step alone in a state the theme's recipe names, or takes it out: the parts of the step (its link or its page, its icon) are styled in it, and the other steps and the separators are not. A key in the family of code, the page's title in a title's type, a last step drawn as the steps before it: `recipe.when(Selector::new().state("ancestor"), BreadcrumbPart::Page, |s| s.foreground(MutedForeground))`. */
    state?: [string, boolean]
    /** Called when the step is followed: a click of it, Enter or Space while it is focused, or choosing it in the menu of the hidden steps. The page one is on, and a step that is no link, are not followed. */
    onSelect?: () => any
    /** Called when a person asks for the step's place beside what is open, in place of following the step: a press of its link with the middle button, or with Ctrl held (Cmd on macOS), and Enter with it while the link is focused. An app with tabs opens the place in a new one. Such a press is the handler's alone: the step is not followed, so neither its `on_select` nor the breadcrumb's is called, and the link takes no focus. It is given the press, whose `shift` asks for a tab that is switched to. The last step, the page, has no link, and a hidden step's item in the menu is chosen as before. A second handler is called after the first. */
    onOpenAside?: (event: MouseEvent) => void
    /** The id of what is pressed to follow the step, or of the page for the last one. A hidden step's item in the menu has it. */
    id?: string
  }
  export interface BulletedListItemOptions {
    /** What `BulletedListItem` needs: its `text`. */
    text?: string
    /** Adds an element under the item's line: a paragraph, a block of code. */
    child?: Child
    /** Adds elements under the item's line. */
    children?: Child | Child[]
    /** A list in the item, under what it says and what it holds: its bullets are rings, and it keeps the marker it was given (numbers in a list of bullets). */
    list?: BulletedListOptions
    /** An icon of the theme's set as the mark of this item, in place of the list's. */
    icon?: string
    /** An element of the app's as the mark of this item, in place of the list's: a status dot, a picture. It stands in the middle of the item's first line. */
    media?: Child
    /** The id of the item's row. */
    id?: string
  }
  export interface BulletedListOptions {
    /** What `BulletedList` needs: its `items`. */
    items?: BulletedListItemOptions | BulletedListItemOptions[]
    /** Adds an item. */
    item?: BulletedListItemOptions
    /** What stands before each item: a `BulletedListMarker`, or the name of an icon of the theme's set. */
    marker?: "bullet" | "number" | "none"
    /** The number of the first item of a numbered list, in place of 1. */
    start?: number
    /** How a numbered list writes the number of an item, in place of `1.`: `a)`, `i.`, a number in another script. */
    numberText?: (value0: number) => any
    /** Its name to what reads the tree. */
    label?: string
    /** Puts it in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** Its `id`. */
    id?: string
  }
  export interface ButtonOptions {
    /** What `Button` needs: its `label`. */
    label?: string
    /** A `ButtonVariant`, or a variant the theme's recipe names. */
    variant?: string
    /** A `ButtonSize`, or a size the theme's recipe names. */
    size?: string
    /** A second line under the label that says more of what the button does: "Schedule", and under it "Pick a date and time". The button is then as high as the two lines, with a larger icon beside them. */
    description?: string
    /** Whether the description goes on to the next lines in the room the button has, in place of one line cut with an ellipsis: an answer that says what a press of it leads to. The button is as high as its lines. */
    descriptionWraps?: boolean
    /** The shape of the button's corners. */
    shape?: "default" | "pill"
    /** An icon before the label, by its name in the theme's set (`icons`). It is drawn in the color of the label, at the size the recipe gives `ButtonPart::Icon` for the button's size. */
    icon?: string
    /** An icon after the label: a chevron, an arrow. */
    trailingIcon?: string
    /** Whether the button is its icon alone: a square as wide as it is high, or a circle with `ButtonShape::Pill`. Its label is not drawn, and stays what the button is called. */
    iconOnly?: boolean
    /** Whether what the button started is under way: a spinner turns in the place of its icon, or before its label, and a click, Enter and Space do nothing until it is over. The label is the app's to change: "Saving…". */
    loading?: boolean
    /** An element before the label, where an icon by name is not enough. */
    leading?: Child
    /** An element after the label. */
    trailing?: Child
    /** Whether the button takes no input: it is not pressed, hovered or focused, and Tab passes it by. */
    disabled?: boolean
    /** Whether the button is as wide as what it is in. */
    fullWidth?: boolean
    /** Whether the label takes the room the button has: what is before it stands at the button's start, and what is after it (a `trailing_icon`, a `trailing` element) at its end, as a select's chevron does. Its description, where it has one, takes that room too. A button as wide as its content looks the same; one that is wider (`full_width`, or a width of the app's) puts its room between the label and what is after it. */
    fillLabel?: boolean
    /** Puts the button in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Called on a click, and on Enter and Space while the button is focused. */
    onClick?: (event: MouseEvent) => void
    /** Called when a person asks for what the button opens beside what is open, in place of pressing it: a press of the middle button, or a press with Ctrl held (Cmd on macOS), and Enter with it while the button is focused. An app with tabs opens the place in a new one. Such a press is the handler's alone: the button's `on_click` is not called, it takes no focus, submits no form and does not reach what is around it. It is given the press, whose `shift` asks for a tab that is switched to. A second handler is called after the first. */
    onOpenAside?: (event: MouseEvent) => void
    /** Called when the button takes the focus: from Tab, from the arrows of a group it is in, or from the app. A press of a button that is a stop of Tab focuses it too; one that is not (`tab_stop`) is focused by no press. What it says beside it may follow the button the keyboard is on. A second handler is called after the first. */
    onFocus?: () => any
    /** Whether Tab stops at the button; it does unless told otherwise. `false` is a button the pointer and the app's own shortcuts reach, as a toolbar's or a list's are in many desktop apps: Tab passes it by, and a press of it leaves the focus where it was. Focused by the app, it is pressed by Enter and Space as before, and it is the same button to what reads the tree. */
    tabStop?: boolean
    /** Whether the button takes the focus; it does unless told otherwise. `false` is a button that never takes it, by a press, by Tab or by a request (`Ctx::focus`), the engine's `focusable(false)`: a press of it does what it did and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. `tab_stop(false)` is the lesser: the app can still focus that one. */
    focusable?: boolean
    /** Whether the focus goes to the button as the dialog, the popover or the menu it is in opens, in place of their first stop of Tab: a dialog's main action, so that Enter does it. It is a stop of Tab as it was, in its place. Off unless told. */
    autofocus?: boolean
    /** Styles one part of this button over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** Its `id`. */
    id?: string
    /** The ref of the button's element: what an app focuses or measures. */
    refElement?: ElementRef
    /** What a press of the button gives the focus to, in place of taking it itself: the text a button of an editor's bar works on, which goes on being typed in. The button is still a stop of Tab, and a press of it from the keyboard gives the focus on too. */
    focuses?: ElementRef
    /** The tooltip `mount` puts on the button, in place of the one an icon alone has of its label: its label with the keys of a shortcut, on another side, or a tooltip for a button with words. */
    tooltip?: TooltipOptions
    /** Whether the whole label is said in a tooltip while it is cut, as `Tooltip::when_cut` says: a button narrower than its label, whose label ends in an ellipsis. It shows only while the last layout cut the label, and not on a button that is its icon alone or that was given a `tooltip` of its own. Off unless told. */
    tooltipWhenCut?: boolean
    /** Refers to the label's text once it is laid out: whether the last layout cut it (`ElementRef::text_cut`), for a tooltip of the app's own (`Tooltip::when_cut(&label)`, with a hint while it is whole). `tooltip_when_cut` reads it too where it is given. It is the text the default label draws: a theme's renderer of the label builds its own. */
    labelRef?: ElementRef
    /** Whether the button is the one that submits the form it is in. */
    submit?: boolean
  }
  export interface CalendarEventOptions {
    /** What `CalendarEvent` needs: its `value`. */
    value?: string | number | boolean | null
    /** What `CalendarEvent` needs: its `date`. */
    date?: string
    /** What `CalendarEvent` needs: its `title`. */
    title?: string
    /** Its kind: a `CalendarEventVariant`, or a variant the theme's recipe names. */
    variant?: string
    /** Whether the event takes no input. */
    disabled?: boolean
    /** Called when the event is pressed, before the calendar's own `on_select`. A second handler is called after the first. */
    onSelect?: () => any
    /** The id of the event's element. */
    id?: string
  }
  export interface ChartLegendItemOptions {
    /** What `ChartLegendItem` needs: its `name`. */
    name?: string
    /** What `ChartLegendItem` needs: its `color`. */
    color?: string
    /** What it says after its name, in the mono type: a slice's share, a series' total. The app's words. */
    value?: string
  }
  export interface ChartSeriesOptions {
    /** What `ChartSeries` needs: its `name`. */
    name?: string
    /** What `ChartSeries` needs: its `values`. */
    values?: number | number[]
    /** Its color: a role of the palette or a color, in place of the theme's chart color of its place. */
    color?: string
  }
  export interface ChartTooltipRowOptions {
    /** What `ChartTooltipRow` needs: its `color`. */
    color?: string
    /** What `ChartTooltipRow` needs: its `name`. */
    name?: string
    /** What `ChartTooltipRow` needs: its `value`. */
    value?: string
  }
  export interface CheckboxCardOptions {
    /** What `CheckboxCard` needs: its `title`. */
    title?: string
    /** Whether the card is checked: its box is, and its edge is the primary color. */
    checked?: boolean
    /** Checked while `checked` is true, which a press turns. Handlers of `CheckboxCard::on_change` are told of a press after the signal is set, and not when the app sets it. */
    bind?: boolean | Signal<boolean>
    /** Called on a press, with what the card is to be: checked if it was not. A second handler is called after the first. */
    onChange?: (value0: boolean) => any
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export interface ChoiceOptions {
    /** What `Choice` needs: its `value`. */
    value?: string | number | boolean | null
    /** What `Choice` needs: its `label`. */
    label?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
    /** The id of what is pressed to make the choice (a segment, a radio's mark), after which its parts are named: `<id>-label`, `<id>-count`. */
    id?: string
    /** A number after the label: how many things the choice holds. "24", "99+". */
    count?: string
    /** Puts the choice alone in a state the theme's recipe names, or takes it out: a choice that warns. */
    state?: [string, boolean]
    /** Refers to what is pressed to make the choice, once it is laid out: what a popup it opens hangs from. */
    elementRef?: ElementRef
    /** An icon before the label, by its name in the theme's set. */
    icon?: string
    /** Whether the choice is its icon alone. Its label stays what it is called. */
    iconOnly?: boolean
    /** Whether the choice cannot be made. */
    disabled?: boolean
  }
  export interface CommandBarTabOptions {
    /** What `CommandBarTab` needs: its `value`. */
    value?: string | number | boolean | null
    /** What `CommandBarTab` needs: its `label`. */
    label?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
    /** A thing of the tab's bar, after the ones it has: what `Toolbar::item` takes, and a `CommandBarCommand`. */
    item?: Child
    /** Its `items`. */
    items?: Child | Child[]
    /** A command that is never in the bar, only in the menu at its end, after what did not fit: one a person seldom needs ("Customize"). */
    secondaryCommand?: ToolbarCommandOptions
    /** Commands that are only in the menu, after the ones the tab has. */
    secondaryCommands?: ToolbarCommandOptions | ToolbarCommandOptions[]
    /** Whether the tab cannot be selected. */
    disabled?: boolean
    /** The id of the tab in the row of tabs. */
    id?: string
  }
  export interface CommandItemOptions {
    /** What `CommandItem` needs: its `label`. */
    label?: string
    /** An icon before the label, by its name in the theme's set (`icons`). */
    icon?: string
    /** A second text after the label, in the muted color: the folder of a file, the page a setting is on. */
    detail?: string
    /** The keys that do the same, at the end of the row, as a menu writes them: "Ctrl+D". The palette only shows them: the app binds the keys. */
    shortcut?: string
    /** Words that find the command and are not shown: "theme" for "Toggle dark mode". */
    keywords?: string | string[]
    /** Whether the command cannot be run now: it is shown dimmed, and the keys and the pointer pass it by. */
    disabled?: boolean
    /** Called when the command is run, before the palette closes. */
    onSelect?: () => any
    /** The id of the row. */
    id?: string
  }
  export interface DateMemoryOptions {
  }
  export interface DockPanelOptions {
    /** What `DockPanel` needs: its `id`. */
    id?: string
    /** What `DockPanel` needs: its `title`. */
    title?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
    /** The icon of the panel: on its button in a strip, and before its title in the documents' tabs. */
    icon?: string
    /** What the panel holds, after what it has. It is kept while the panel moves: what is typed in it, where it is scrolled, what is open in it. */
    child?: Child
    /** What the panel holds, after what it has. */
    children?: Child | Child[]
    /** Whether it has a close control, and its menu a Close: it has unless told. */
    closeButton?: boolean
    /** Whether it may float over the layout: let go over nothing, or from its menu. It may unless told. */
    floatable?: boolean
    /** Whether it may be hidden into a strip at an edge. It may unless told. */
    hideable?: boolean
    /** Whether a person may move it at all: drag it, float it, move it from its menu. It may unless told. */
    movable?: boolean
    /** The least size of the panel, which the splits that hold it keep: 120 by 80 unless told. */
    minSize?: [number, number]
    /** A count after its title in a tab of capitals (problems: 3); `None` shows none. */
    count?: number | null
    /** Whether what it holds has changes not saved: a dot on its tab in the area of documents. */
    dirty?: boolean
    /** What it is called to tooling: its title unless told. */
    label?: string
  }
  export interface DockStateOptions {
    /** The state brought to the rules (see `make_valid`). */
    valid?: (value0: string) => any
  }
  export interface DocumentTabOptions {
    /** What `DocumentTab` needs: its `value`. */
    value?: string | number | boolean | null
    /** What `DocumentTab` needs: its `label`. */
    label?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
    /** An icon before the name, by its name in the theme's set: the kind of the document. */
    icon?: string
    /** Whether the document has changes that are not saved: a dot in place of the close control, which shows again under the pointer. */
    dirty?: boolean
    /** Whether the tab is pinned: a square of the pin at the start, with no close control, which is never put in the menu of what does not fit. The app keeps its pinned tabs first; a drag moves a tab among its kind. */
    pinned?: boolean
    /** Whether the tab is a preview, its name in italics: the app opens the next document in its place. A double press of it tells `DocumentTabs::on_keep`. */
    preview?: boolean
    /** Whether the tab takes no input: it is dimmed, and the arrow keys pass it by. */
    disabled?: boolean
    /** Called when a person closes this tab, before the bar's `on_close`. A second handler is called after the first. */
    onClose?: () => any
    /** The id of the tab. */
    id?: string
  }
  export interface FieldErrorOptions {
    /** What `FieldError` needs: its `label`. */
    label?: string
    /** What `FieldError` needs: its `error`. */
    error?: string
    /** The id of the line's element. */
    id?: string
    /** A press of the line focuses `field`: the first element that takes the focus under the one the ref is on. A `Field`'s control is under the field's root, so a ref on a row around the field will do. */
    focuses?: ElementRef
  }
  export interface FileDialogOptions {
    /** Where the files are chosen from, in place of what the filters take. On a phone the menu before the dialog has these, of what the device has (the camera where it has one and the app's Info.plist says why it uses it), and one alone opens at once. On a desktop, which has no camera to choose from (`FileSource::Camera` is a phone's alone): on macOS the photo library of Photos where it is the one source, on Windows the dialog of files opened in the user's Pictures where the photo library is among them; the dialog of files otherwise. */
    sources?: ("files" | "photoLibrary" | "camera") | ("files" | "photoLibrary" | "camera")[]
    /** What its title bar says, where the system draws one. */
    title?: string
    /** A choice of the files it shows: `name` and the extensions it holds, without the dot. A second filter is another choice. */
    filter?: [string, string | string[]]
    /** Whether several files can be chosen at once. On a phone the camera then takes several photos before it closes (`FileSource::Camera`). */
    multiple?: boolean
    /** The name a dialog for where to save (`pick_save`) starts with, where the system follows it. */
    fileName?: string
  }
  export interface FindBarOptions {
    /** What `FindBar` needs: its `query`. */
    query?: string | Signal<string>
    /** Called after each edit of the field, with what it holds then: where the app finds it again. */
    onQuery?: (value0: string) => any
    /** What going to the next match does: Enter in the field, F3, the down arrow. */
    onNext?: () => any
    /** What going to the match before does: Shift+Enter in the field, Shift+F3, the up arrow. */
    onPrevious?: () => any
    /** How many matches there are, and which of them is current, counted from 1 (0 where none is): the bar says "3 of 12", or "No results" for none. Without it the bar says nothing of the count. */
    matches?: [number, number]
    /** What the bar says of the count, in place of "3 of 12" and "No results": told the current match and how many there are. */
    countText?: (value0: number, value1: number) => any
    /** Whether the search matches the case of what is typed, bound to the app's signal: with it the bar has the option "Aa" in its field. */
    matchCase?: boolean | Signal<boolean>
    /** Whether the search matches the case, held by the app: each press tells `on_change` the other value. */
    matchCaseControlled?: [boolean, (value0: boolean) => any]
    /** Called when a person turns matching the case on or off, after the signal is set. */
    onMatchCaseChange?: (value0: boolean) => any
    /** Whether the search matches whole words only, bound to the app's signal: with it the bar has the option "ab" in its field. */
    wholeWord?: boolean | Signal<boolean>
    /** Whether the search matches whole words only, held by the app. */
    wholeWordControlled?: [boolean, (value0: boolean) => any]
    /** Called when a person turns matching whole words on or off, after the signal is set. */
    onWholeWordChange?: (value0: boolean) => any
    /** Whether what is typed is a regular expression, bound to the app's signal: with it the bar has the option ".*" in its field. */
    regex?: boolean | Signal<boolean>
    /** Whether what is typed is a regular expression, held by the app. */
    regexControlled?: [boolean, (value0: boolean) => any]
    /** Called when a person turns the regular expression on or off, after the signal is set. */
    onRegexChange?: (value0: boolean) => any
    /** What the matches are replaced with: with it the bar has the replace row under its field, with the buttons that replace the current match and all of them. */
    replace?: string | Signal<string>
    /** Whether the replace row is shown, bound to the app's signal: with it the bar has the chevron before its field that shows the row and hides it. Without it the row is always shown where there is a replace text. */
    replaceOpen?: boolean | Signal<boolean>
    /** What replacing the current match does, with the replace text: its button, and Enter in the replace field. */
    onReplace?: (value0: string) => any
    /** What replacing every match does, with the replace text. */
    onReplaceAll?: (value0: string) => any
    /** Whether the bar is open, bound to the app's signal, which Escape and the close button set to false. Without it the bar is always shown. */
    open?: boolean | Signal<boolean>
    /** Called when a person dismisses the bar, by Escape or its close button: after the signal is set. */
    onDismiss?: () => any
    /** Called with false when a person closes the bar, after `on_dismiss`. */
    onOpenChange?: (value0: boolean) => any
    /** Where the focus goes when the bar closes with the focus in it: the view it searched. Without it the focus leaves with the bar. A bar does this where it is mounted (`mount`). */
    returnFocus?: ElementRef
    /** Whether the bar's controls take no input. */
    disabled?: boolean
    /** What the bar and its field are called to what reads the tree: "Find" by default. */
    label?: string
    /** What the field shows while it is empty: "Find" by default. */
    placeholder?: string
    /** What the replace field shows while it is empty, and what it is called: "Replace" by default. */
    replacePlaceholder?: string
    /** What the button to the match before is called: "Previous match" by default. */
    previousLabel?: string
    /** What the button to the next match is called: "Next match" by default. */
    nextLabel?: string
    /** What the close button is called: "Close" by default. */
    closeLabel?: string
    /** What the option that matches the case is called: "Match case" by default. */
    matchCaseLabel?: string
    /** What the option that matches whole words is called: "Match whole word" by default. */
    wholeWordLabel?: string
    /** What the option of a regular expression is called: "Use regular expression" by default. */
    regexLabel?: string
    /** What the option that matches the case shows: "Aa" by default. */
    matchCaseText?: string
    /** What the option that matches whole words shows: "ab" by default. */
    wholeWordText?: string
    /** What the option of a regular expression shows: ".*" by default. */
    regexText?: string
    /** What the button that opens the menu of the options is called, where the field has no room for them in it: "Search options" by default. */
    optionsLabel?: string
    /** What the button that replaces the current match is called: "Replace" by default. */
    replaceLabel?: string
    /** What the button that replaces every match is called: "Replace all" by default. */
    replaceAllLabel?: string
    /** What the chevron that shows the replace row is called: "Toggle replace" by default. */
    toggleReplaceLabel?: string
    /** Styles one part of this bar over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** Puts the bar in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** The id of the bar. Its field has this id with `-field` after it; its buttons `-previous`, `-next`, `-close`, `-toggle-replace`, `-replace` and `-replace-all`; its options `-match-case`, `-whole-word` and `-regex`; the replace field `-replace-field`. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export interface InputOptions {
    /** What `Input` needs: its `value`. */
    value?: string | Signal<string>
    /** What would complete what is typed, drawn after it in the muted foreground while the input has the focus with the caret at its end: Tab puts it there, as an edit of the input's. The app gives the rest of the word or the line, for what the input holds now, and none (`""`) where it has nothing to offer. */
    completion?: string
    /** Wavy lines in the destructive color under ranges of what the input holds, bytes of its text: what a spelling checker of the app's marks. */
    squiggles?: ([number, number]) | ([number, number])[]
    /** What the input says while it is empty. */
    placeholder?: string
    /** A glyph of the theme's set at the start of the box: a search's magnifier. */
    icon?: string
    /** An `InputSize`, or a size the theme's recipe names. */
    size?: string
    /** Whether what the input holds is wrong. Of invalid, warning and valid, the first that is set is the one shown. */
    invalid?: boolean
    /** Whether what the input holds is allowed with a caveat. */
    warning?: boolean
    /** Whether what the input holds was checked and is right. */
    valid?: boolean
    /** Whether the input can be read, selected and copied, and not changed. It is still a stop of Tab. */
    readOnly?: boolean
    /** When it is scrolled into view as it takes the focus: with the on-screen keyboard unless told otherwise, so that a focus the app asks for leaves its page where it is read. See `RevealOnFocus`. */
    revealOnFocus?: "withKeyboard" | "always" | "never"
    /** Whether the input takes no input. */
    disabled?: boolean
    /** What the input is called, to what reads the tree. It draws nothing: the label a person reads is the field's, above it, which gives the input this name unless it has its own. */
    label?: string
    /** Whether the input is as wide as what holds it, in place of the design's 260. */
    fullWidth?: boolean
    /** Puts the input in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Called before an edit is made, with what the input will hold: a handler may refuse it (`TextInputEvent::prevent_default`). */
    onInput?: (value0: { oldValue?: string; newValue?: string }) => any
    /** Called with what the input holds when Enter is pressed in it, outside a composition and with no modifier: a search to run, a name to accept. Enter does nothing else then. A second handler is called after the first. */
    onSubmit?: (value0: string) => any
    /** Called with what the input holds when the focus leaves it: by Tab, by a press elsewhere, or by the app. Where a form checks a value as the person leaves the field, not at each key and not only on Enter. A second handler is called after the first. */
    onBlur?: (value0: string) => any
    /** The name the input's value has in the form it is in. */
    name?: string
    /** Styles one part of this input over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the control: what is typed in and focused. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export interface LinkOptions {
    /** What `Link` needs: its `label`. */
    label?: string
    /** An icon after the text, by its name in the theme's set. */
    trailingIcon?: string
    /** Whether the link leaves the app: it has an arrow up and to the right after its text, where it has no trailing icon of its own. */
    external?: boolean
    /** The address it goes to: a press opens it in the browser (`open_url`)), after the link's `on_click` handlers are told, unless one of them calls `prevent_default`. An app with a router gives it none, and goes to its route in `on_click`. */
    href?: string
    /** Whether the link takes no input. */
    disabled?: boolean
    /** Puts the link in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Called on a click, and on Enter and Space while the link is focused. */
    onClick?: (event: MouseEvent) => void
    /** Styles one part of this link over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** Its `id`. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export interface LinkTriggerOptions {
    /** What `LinkTrigger` needs: its `text`. */
    text?: string
    /** Whether the links it puts in are wiki links (`WikiLink`), written `[target]` in Markdown: not unless told. An offer may say otherwise (`LinkOffer::wiki`). */
    wiki?: boolean
    /** Whether what is typed after it may have spaces in it, as a page's title has: not unless told, and a space then ends it. */
    spaces?: boolean
  }
  export interface ListItemOptions {
    /** What `ListItem` needs: its `title`. */
    title?: string
    /** A second line under the title, in the muted color: who, what, when. */
    description?: string
    /** Whether the title is still read: a bone stands in place of its words, as wide and as high as the recipe's part `title_skeleton` says, on a line of the title's height, so that the words that come move nothing. The row is still called by its title (what the app has, or a word that says what it is) and tells tooling it is busy. */
    titlePending?: boolean
    /** Whether the description is still read: a bone stands in its place, as wide and as high as the recipe's part `description_skeleton` says, on a line of the description's height, whether the row has a description yet or not. The row is drawn as one of two lines, and tells tooling it is busy. */
    descriptionPending?: boolean
    /** An element after the title, on its line, after those given before: a `Tag` that says *Default* or *Changed*, a `Badge`. The title gives way before them. */
    tag?: Child
    /** Whether the whole title is said in a tooltip while it is cut with an ellipsis, as `Tooltip::when_cut` says: shown after the theme's delay, and only while the last layout cut the title. Off unless told. */
    titleTooltipWhenCut?: boolean
    /** Refers to the title's text once it is laid out: whether the last layout cut it (`ElementRef::text_cut`), for a tooltip of the app's own (`Tooltip::when_cut(&title)`). The tooltip of `title_tooltip_when_cut` reads it too where it is given. It is the text the default content draws: a theme's renderer builds its own. */
    titleRef?: ElementRef
    /** What the row needs explained, in a few words: the mark of an `InfoLabel` after the title and its tags, an "i" in a circle, with the words in a tooltip above it wherever the row is rendered. A press of the mark is not the row's. An empty text is no mark. */
    info?: string
    /** An element of the app's on a line of its own under the title's line and over the description, after those given before: the value a setting names, such as a program's path, with the description that says more under it. Its presses are its own, not the row's. Its part is `subtitle`, `x-subtitle`. */
    subtitle?: Child
    /** An element of the app's under the description, in the text's column, after those given before: a `Link` that says more, a path on a line of its own. Its presses are its own, not the row's. */
    detail?: Child
    /** What the row says under itself, after what was given before: a problem, a question, a code to copy. It stands across the row, under the line of its title and what is at its end, as part of the row (a list's line is under it), and a press of it is not a press of the row. */
    below?: Child
    /** What stands before the text: an `Avatar`, a picture, a mark of the app's. */
    leading?: Child
    /** An icon before the text, by its name in the theme's set. */
    icon?: string
    /** A checkbox before the text, checked or not: the row is the checkbox, which its press checks and unchecks through `on_click`. */
    checkbox?: boolean
    /** A radio before the text, chosen or not: the row is the radio, which its press chooses through `on_click`. */
    radio?: boolean
    /** A value at the end, in the muted color: what a setting is set to. */
    value?: string
    /** A note at the end, small and in the mono type: a time, a size. */
    meta?: string
    /** What stands at the end, after the value: a `Switch`, a `Badge`, a button. */
    trailing?: Child
    /** Whether what stands after the text stands at the top of the row, by the title, in place of the middle of the whole row: a row that grows under its title (chips, a block it opens) keeps its controls by its title. What is before the text, an icon, stands at the top with it. */
    trailingAtTop?: boolean
    /** Where what stands before the text stands across the row: in the middle of the text (the default), at its top, or in the middle of the title's line, where a description that wraps makes the text taller than it. With `trailing_at_top` it is at the top unless told. */
    leadingAlign?: "center" | "top" | "firstLine"
    /** An element on the title's line, before the title, in the text's column (part `title_leading`): a status dot. What is under the title (a subtitle, the description, a detail) starts under it, at the text's start, where under `leading` it would start under the title. */
    titleLeading?: Child
    /** The keys that do what the row does, at its end, as `Kbd::shortcut` writes them: "Mod+N". */
    shortcut?: string
    /** Whether a chevron stands at the very end: the row leads somewhere. */
    chevron?: boolean
    /** Whether the row is the one selected, or one of them. */
    selected?: boolean
    /** Whether the row takes no input: it is dimmed, and is not pressed. */
    disabled?: boolean
    /** What a press of the row does, given the press: the row is pressed, a stop of Tab, and a button to what reads the tree. A second handler is called after the first. */
    onClick?: (event: MouseEvent) => void
    /** Called when a person asks for what the row opens beside what is open, in place of pressing it: a press of the middle button, or a press with Ctrl held (Cmd on macOS), and Enter with it while the row is focused. An app with tabs opens the place in a new one. Such a press is the handler's alone: the row's `on_click` is not called, its `href` is not gone to, it takes no focus and does not reach what is around it. It is given the press, whose `shift` asks for a tab that is switched to. A row with only this handler is pressed too, and a plain press of it does nothing. A second handler is called after the first. */
    onOpenAside?: (event: MouseEvent) => void
    /** Whether Tab stops at a row that is pressed; it does unless told otherwise. `false` is a row the pointer and the app's own shortcuts reach: Tab passes it by (what stands at its end is a stop of its own as before), and a press of it leaves the focus where it was. Focused by the app or by the arrows of the list it is in, it is pressed by Enter and Space as before, and it is the same row to what reads the tree. */
    tabStop?: boolean
    /** Where a press of the row goes, in the app's router: the row is pressed, and a link to what reads the tree. Outside a router it goes nowhere, and its `on_click` is still called. */
    href?: string
    /** The density the row is at, whatever its theme is at: how high it is. */
    density?: "compact" | "default" | "comfortable" | "touch"
    /** Puts the row in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this row over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the row's element: what is pressed and focused. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export interface MentionOptions {
    /** What `Mention` needs: its `label`. */
    label?: string
    /** The text the offer puts in the field, the trigger included: the app's text for it, which the field's value holds and tooling reads. */
    text?: string
    /** An avatar before the label: a person's. */
    avatar?: AvatarOptions
    /** An icon before the label, by its name in the theme's set, where the offer has no avatar. */
    icon?: string
    /** Whether the offer is shown dimmed and cannot be chosen: a click does nothing, and Up and Down pass it by. */
    disabled?: boolean
    /** The id of the offer's row in the list. */
    id?: string
  }
  export interface MentionsControllerOptions {
  }
  export interface MenuItemOptions {
    /** What `MenuItem` needs: its `label`. */
    label?: string
    /** Whether the item says its label whole in a tooltip while the menu cuts it with an ellipsis (issue #377). On by default: a menu is at most 360 wide, and a long label, a path or a long step of a breadcrumb, cannot be read whole otherwise. An item of the app's own `content` draws no label, and has none. */
    tooltipWhenCut?: boolean
    /** Refers to the label's text once it is laid out: whether the last layout cut it (`ElementRef::text_cut`), for a tooltip of the app's own (`Tooltip::when_cut(&label)`). The item's own tooltip while it is cut (`tooltip_when_cut`) reads it too. It is the text the default label draws: a theme's renderer of the label builds its own. */
    labelRef?: ElementRef
    /** Whether choosing the item leaves its menu open: its handlers are called, and the menu, the focus in it and, in a menu that keeps the focus in the app's field, the active item stay where they are. An option of a filter that chooses several, `checked` or not as the app says. `false` by default. An item that opens a submenu or a page does that, and asking for it aside still closes the menu. */
    keepsOpen?: boolean
    /** An icon before the label, by its name in the theme's set (`icons`). */
    icon?: string
    /** Whether the item's icon names a side of the screen, and is the one it is named in either direction (`Icon::sided`): the arrow of an item that moves a panel to the window's left edge. It is not unless told: an arrow or a chevron points the way the line runs. */
    iconSided?: boolean
    /** An element before the label in place of the icon, where an icon by name is not enough: an avatar of whom the item is about, a mark of a service. It is drawn in the part `MenuItemPart::Leading`. */
    leading?: Child
    /** All the item shows, the app's own element, in place of its icon, its label, its detail and what is at its end: a row of the app's design that is still the menu's item. The item keeps the rest: it is pressed, reached by the arrows and matched by typing its label, called by its label to tooling, checked, disabled or unavailable for its reason (which it says to tooling, and the app draws or not), destructive, and choosing it closes the menu and calls its handlers; a submenu still hangs from it. Its root has the item's style, the fill under the pointer and the keyboard's focus included, and is as high as the element and never lower than a row (the state `MenuItemState::Content`). What the element draws in a state (dimmed, the destructive color) is the app's. */
    content?: Child
    /** A second line under the label that says more of the item: "gpt-5 · high" under an agent's name. The item is as high as its two lines. */
    detail?: string
    /** The item cannot be chosen now, for `reason`: it is disabled, ends in a lock, and says the reason as its detail where it has none of its own. Tooling reads the reason as what describes the item. An empty reason makes it available again. */
    unavailable?: string
    /** The keys that do the same, written at the end of the item: "Ctrl+Z", "F2". The item only shows them: the app binds the keys. */
    shortcut?: string
    /** Whether what the item turns on is on: a check at its end. An item given this is one that is checked or not, to what reads the tree. */
    checked?: boolean
    /** Whether the item is the one selected of several that follow one another, as a zoom of 50%, 100% or 200%: a dot at its end. An item given this is a radio, selected or not, to what reads the tree. The app says which is selected, and is told by `on_select`. */
    radio?: boolean
    /** Whether the item removes, or cannot be undone: it is drawn in the destructive color. */
    destructive?: boolean
    /** Whether the item cannot be chosen: it is dimmed, and the arrow keys pass it by. */
    disabled?: boolean
    /** A menu the item opens beside it, with a chevron at its end: "Export as", and the formats beside it. The submenu hangs from this item, by the anchor it was made with; a press of the item and the pointer on it open it, and the pointer on another item of the menu closes it. Choosing an item of the submenu closes both menus. The item opens its submenu and is not chosen itself: it has no `on_select`. */
    submenu?: MenuOptions
    /** Puts the item in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Items the item shows in its menu's place, with a row at their top that goes back: a player's "Quality" and its qualities. The item has a chevron at its end and is not chosen itself; its menu shows the page by its `page` signal, and its label is the page's title. Choosing an item of the page closes the menu and calls that item's handlers. */
    page?: MenuItemOptions | MenuItemOptions[]
    /** Its `on_select`. */
    onSelect?: () => any
    /** Called when a person asks for what the item stands for beside what is open, in place of choosing it: a press of the middle button, or a press with Ctrl held (Cmd on macOS), and Enter with it while the item is focused or, in a menu that keeps the focus in the app's field, is the active one. An app with tabs opens the place in a new one. Such a press is the handler's alone: `on_select` is not called, the item takes no focus, and the menu closes, with the menus it is in, as after a choice. It is given the press, whose `shift` asks for a tab that is switched to. An item that is disabled, or opens a submenu or a page, is asked for nothing. A second handler is called after the first. */
    onOpenAside?: (event: MouseEvent) => void
    /** Styles one part of this item over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the item: what is pressed. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export interface MenuKeysOptions {
    /** What `MenuKeys` needs: its `field`. */
    field?: ElementRef
  }
  export interface MenuOptions {
    /** What `Menu` needs: its `open`. */
    open?: boolean | Signal<boolean>
    /** What `Menu` needs: its `anchor`. */
    anchor?: ElementRef
    /** Anything a menu holds, after what it holds already: an item, a separator, a heading, an element or a section that scrolls. */
    entry?: "separator"
    /** A section after what the menu holds already that scrolls where `entries` are higher than `max_height`, in logical pixels (the part `MenuPart::Scroll`): the skills under a menu's commands, the files after an `@`, the branches of a long list. Its items are the menu's as any other: choosing one closes the menu, they are named after the menu's id, the arrows and typing reach them, and the one the focus goes to is scrolled into view. In a menu that keeps the focus they are among the items the keys move, and the active one is scrolled into view; the section goes back to its top as the menu opens and whenever what it holds changes, unless the active item stays by its key (`keeps_focus`). */
    scrolling?: ["separator" | "separator"[], number]
    /** What opens the submenus of the menu's items: the pointer coming onto an item (`SubmenuOpen::Hover`, the default), or only a press of it (`SubmenuOpen::Press`), as a menu whose items open lists beside it on a click. */
    submenus?: "hover" | "press"
    /** Whether the anchor is the trigger of a dropdown: while another popup is open, a press of it closes that one and goes on to the anchor, so one press switches from one to the other. `true` by default. `false` for a menu whose anchor a press does something else to: a menu `at` the pointer over a row, which the row's secondary press opens, or one the app opens by itself. A menu that keeps the focus, a submenu and a context menu are never one. */
    switchOnAnchorPress?: boolean
    /** A command, after what the menu holds already. */
    item?: MenuItemOptions
    /** Commands, in order, after what the menu holds already. */
    items?: MenuItemOptions | MenuItemOptions[]
    /** A line that ends one group of items and starts the next. */
    separator?: boolean
    /** Elements of the app's, in order, after what the menu holds already: see `child`. */
    children?: Child | Child[]
    /** A heading over the items after it, which says what they are about: "Zoom", "Workspace". */
    heading?: string
    /** The menu's name to what reads the tree: "File", "Account". */
    label?: string
    /** Where the panel opens beside its anchor: under it from its start, by default, and a submenu beside its item from its top. */
    placement?: "topStart" | "top" | "topEnd" | "bottomStart" | "bottom" | "bottomEnd" | "leftStart" | "left" | "leftEnd" | "rightStart" | "right" | "rightEnd"
    /** How far the panel is from its anchor, along the side it opens on, in place of the design's 4. A submenu's first item stays level with its item. For a context menu, how far its corner is from the point it was asked for, down and toward the end. */
    offset?: Length
    /** How far the panel is moved along the edge of its anchor it stands on, besides `offset` away from it: toward the end for a menu under or over its anchor, down for one beside it, and back with a negative value. A title bar's switcher whose menu starts 12 before its edge: `cross_offset(-12.0)`, as a popover's `cross_offset`. None by default; not used by a context menu, nor with `at`. */
    crossOffset?: Length
    /** What the panel does where the window has no room for it on the side it asks for: the engine's `CollisionStrategy`, which turns it to the other side by default. */
    collision?: "none" | "clamp" | "flip" | "flipThenClamp"
    /** Keeps the menu inside the box of `element` besides the window, a panel it belongs in: where its collision flips and clamps it, it does so in that box too (`Overlay::within`). A submenu is kept inside what its own menu is given. */
    within?: ElementRef
    /** Places the menu by the box of `element` in place of its anchor's, as it was last laid out: at its placement of that box, `offset` away, and flipped and clamped there (`Overlay::placed_by`). The anchor stays what opens it and where the focus goes back. A menu at the end of a row that a button inside the row opens. */
    placedBy?: ElementRef
    /** A point of the window, in logical pixels, that the menu stands at in place of its anchor: its corner there, `offset` away on both axes, opening down and toward the end, and the other way where the window has no room (`Overlay::at`). The placement is not used. The anchor is still what opens it. `None`, the default, places it by its anchor. */
    at?: [number, number] | null
    /** Called when a person closes the menu other than by choosing: Escape, a press outside it, or Tab. Not when the app sets its signal. A second handler is called after the first. */
    onDismiss?: () => any
    /** Called with `false` when a person closes the menu: a choice, Escape, a press outside it, or Tab. The menu is opened by its anchor, which the app wires. A second handler is called after the first. */
    onOpenChange?: (value0: boolean) => any
    /** Which item's page the menu shows in its place, by the item's place among what the menu holds (items, separators and headings counted): `None` for the menu's own items. Choosing an item that has a `page` sets it, and so does Right on that item; the row at the top of the page, Left and a person closing the menu set it back to `None`. A menu whose items have pages is given this; without it a press of such an item shows nothing. */
    page?: (number | null) | Signal<number | null>
    /** What the row that goes back from a page is called to what reads the tree, before the page's title: "Back" unless told. */
    backLabel?: string
    /** Whether Escape closes the menu. On by default. */
    dismissOnEscape?: boolean
    /** Whether a press outside the menu closes it. On by default. */
    dismissOnOutsidePress?: boolean
    /** Leaves the focus in the app's field as the menu opens, where a person goes on typing: a combobox's list, the commands after a `/`, the people after an `@`. The panel takes no focus, nor does a press of an item; one item is the active one (state `MenuItemState::Active`, `a11y_selected` to tooling), the first that can be chosen as the menu opens and the one the pointer comes onto. Where what the menu holds changes while it is open (a row that opens its own rows under it), the active item stays the item of the same `key` where there is one that can be chosen, and its section stays where it is scrolled to; an item with no key, or one gone, gives way to the first, as in a list that typing filters. While the field `keys` was made with has the focus, the panel reads its keys (`MenuKeys::key_down`): Up and Down move the active item, Enter chooses it, Ctrl+Enter (Cmd+Enter on macOS) asks for it aside, Escape closes the menu, and every other key is the field's. A press outside the panel, in the field too, closes the menu and goes on to what it was on, unless `dismiss_on_outside_press` says otherwise; a press of the anchor opens nothing. The items of an item's page and of a submenu are not reached by these keys. */
    keepsFocus?: MenuKeysOptions
    /** Draws the panel where the menu is in the tree, open or not, and not over the window from its anchor: for a gallery, a test, or a list of commands that is part of a page. Choosing an item still calls its handler and sets the open signal to `false`. */
    inline?: boolean
    /** Puts the menu in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this menu over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the panel. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export interface MenubarMenuOptions {
    /** What `MenubarMenu` needs: its `title`. */
    title?: string
    /** What `MenubarMenu` needs: its `entries`. */
    entries?: "separator" | "separator"[]
    /** Whether the menu cannot be opened: its item is dimmed, and the arrows pass it by. */
    disabled?: boolean
    /** The id of the menu's item on the bar: what is pressed. Its panel is `{id}-menu`. */
    id?: string
  }
  export interface NavItemOptions {
    /** What `NavItem` needs: its `label`. */
    label?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
    /** The path of the app's router it goes to when it is chosen. An item that opens a panel goes nowhere itself. */
    href?: string
    /** What choosing it does, beside going to its path. An item that opens a panel is not chosen. */
    onSelect?: () => any
    /** Whether it is the page shown. */
    current?: boolean
    /** An icon of the theme's set before its text. */
    icon?: string
    /** Whether it cannot be pressed: it is dimmed, and its panel does not open. */
    disabled?: boolean
    /** The panel of links it opens under it, in place of going somewhere: it is a button with a chevron. */
    panel?: NavPanelOptions
    /** The id of the item: what is pressed. Its panel is `{id}-panel`. */
    id?: string
  }
  export interface NavLinkOptions {
    /** What `NavLink` needs: its `title`. */
    title?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
    /** A line or two about where it goes, under its title. */
    description?: string
    /** An icon of the theme's set at its start. */
    icon?: string
    /** The path of the app's router it goes to when it is chosen. */
    href?: string
    /** What choosing it does, beside going to its path. Choosing it closes its panel first, and then calls this. */
    onSelect?: () => any
    /** Whether it is the page shown: its item is marked as holding it. */
    current?: boolean
    /** Whether it cannot be chosen: it is dimmed, and the keys pass it by. */
    disabled?: boolean
    /** The id of the link: what is pressed. */
    id?: string
  }
  export interface NavPanelOptions {
    /** A link, after those it holds. */
    link?: NavLinkOptions
    /** Links, in order, after those it holds. */
    links?: NavLinkOptions | NavLinkOptions[]
    /** How many columns its links are in: the first column is filled first, each holding as many as the others or one more. One unless told. */
    columns?: number
    /** What the app features at the start of the panel, a column of its own beside the links: a `Card` of the newest release. */
    featured?: Child
  }
  export interface NotificationOptions {
    /** What `Notification` needs: its `title`. */
    title?: string
    /** More of it, under the title. */
    description?: string
    /** Who or what it is from, before the text in place of its icon: an `Avatar`, an app's mark. */
    media?: Child
    /** An icon of the theme's set in place of the bell, or none: `icon(None)`. */
    icon?: string
    /** When it happened, as the app words it: "2m", "Yesterday". */
    time?: string
    /** Whether it was not read: it has the dot, and a row's title is heavier. */
    unread?: boolean
    /** Adds a button under the text, and what a press of it does: the first is the primary one, the others ghosts. */
    button?: [string, () => any]
    /** Adds something of the app's own to the actions, after what is there: a link, a menu's button. A notification has several actions, so a second call adds and does not replace. */
    action?: Child
    /** Adds elements under the description. */
    children?: Child | Child[]
    /** How it is drawn: a `NotificationVariant`, or a name the theme's recipe gives. */
    variant?: string
    /** What it is called to tooling that reads the tree, in place of its title. */
    label?: string
    /** What dismisses it says and is called: "Dismiss" by default. */
    closeLabel?: string
    /** What its dot is called to tooling that reads the tree: "Unread" by default. */
    unreadLabel?: string
    /** What a press of the notification does, given the press: it opens what it is about. The notification is pressed as a whole, a stop of Tab, and a button to what reads the tree; its own buttons are pressed apart from it. A second handler is called after the first. */
    onClick?: (event: MouseEvent) => void
    /** Called on a press of what dismisses it, which it has once it is given one. The app takes the notification out of what it lists. A second handler is called after the first. */
    onClose?: () => any
    /** Puts the notification in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this notification over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the box. What dismisses it is `<id>-close`, and its buttons `<id>-action-0`, `<id>-action-1`. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export interface NumberFormatOptions {
    /** What is written before the number: a currency's sign. */
    prefix?: string
    /** What is written after the number: a unit. */
    suffix?: string
    /** Whether the thousands are set apart: `1,234,567`. */
    grouping?: boolean
    /** The separator of decimals, the one that is typed, and the one between thousands: a locale's. */
    separators?: [string, string]
  }
  export interface PartAnimationOptions {
    /** What `PartAnimation` needs: its `duration`. */
    duration?: "fast" | "base" | "slow" | "slower"
  }
  export interface PartStyleOptions {
    /** Its `background`. */
    background?: string
    /** Its `foreground`. */
    foreground?: string
    /** A border on every side. */
    border?: Border
    /** A line along the bottom of the part, in place of a border on every side: the underline of a link. */
    underline?: Border
    /** A line along the start side of the part, in place of a border on every side: the mark of the chosen tab of a list that runs down. The start is the left, and the right where the part is built in a right-to-left direction (`current_direction`). */
    startLine?: Border
    /** A line along the end side of the part, in place of a border on every side: the edge of a sheet at the window's start. */
    endLine?: Border
    /** A line along the top of the part, in place of a border on every side: the edge of a drawer at the bottom of a layout. */
    topLine?: Border
    /** Its `radius`. */
    radius?: number
    /** A radius for each corner, from the top left clockwise: a part that is round at one end and square at the other, as the fill of a bar that starts at the window's edge is. */
    corners?: [number, number, number, number]
    /** Its `shadow`. */
    shadow?: { offsetX?: number; offsetY?: number; blur?: number; spread?: number; color?: string; inset?: boolean }
    /** A color laid over the part's background, under its content. */
    veil?: string
    /** Its `outline`. */
    outline?: { width?: number; color?: string; offset?: number }
    /** The theme's focus ring as the part's outline: its width, offset and color. */
    focusRing?: boolean
    /** Its `padding_x`. */
    paddingX?: Length
    /** Its `padding_y`. */
    paddingY?: Length
    /** The padding over the part's content alone, where it is not what is under it: a label that sits a pixel low in its row. It is laid over `padding_y`. */
    paddingTop?: Length
    /** The padding under the part's content alone. It is laid over `padding_y`. */
    paddingBottom?: Length
    /** The padding before the part's content alone, at its left. It is laid over `padding_x`. */
    paddingStart?: Length
    /** The padding after the part's content alone, at its right. It is laid over `padding_x`. */
    paddingEnd?: Length
    /** Its `gap`. */
    gap?: Length
    /** Where the part's children stand along it, where it is a row or a column: `Justify::End` puts the text of a part with a `width` of its own at its end. Where the part's renderer puts them unless told. */
    justify?: "start" | "end" | "center" | "spaceBetween" | "spaceAround" | "spaceEvenly"
    /** Whether the part's `enter` plays where the part comes in with what holds it, in the same frame: a page's first paint. `false` has the part there at once then, and play its enter only where it comes into what was there: a panel keyed by its tab fades in as another tab is chosen, and not as the page is first painted. It does unless told. */
    enterWithParent?: boolean
    /** Turns the part about its middle by `degrees`, clockwise, without moving what is around it: a chevron of a section that turns as it opens, which a transition of its transform (`Transition::transform()`) runs. */
    rotate?: number
    /** Its `width`. */
    width?: Length
    /** Its `height`. */
    height?: Length
    /** Its `min_width`. */
    minWidth?: Length
    /** The least the part is high: it is higher for what is in it. */
    minHeight?: Length
    /** Its `max_width`. */
    maxWidth?: Length
    /** The most the part is high: what is in it is cut, or scrolls, past it. */
    maxHeight?: Length
    /** A width and a height that are the same: an icon, a square button. */
    square?: Length
    /** The typography role of the part's text: every field of its text at once. */
    typography?: "heading" | "title" | "body" | "description" | "caption" | "label" | "fieldLabel" | "button" | "link" | "mono" | "heading1" | "heading2" | "heading3" | "heading4" | "heading5" | "heading6" | "prose" | "article"
    /** Its `font_family`. */
    fontFamily?: "sans" | "mono"
    /** The size of the part's text, in logical pixels. */
    fontSize?: number
    /** Its `weight`. */
    weight?: number
    /** Its `font_style`. */
    fontStyle?: "normal" | "italic"
    /** Its text in the bold weight. */
    bold?: boolean
    /** Its text leaning. */
    italic?: boolean
    /** Its `line_height`. */
    lineHeight?: number
    /** Its `letter_spacing`. */
    letterSpacing?: number
    /** Adds a transition of the part. */
    transition?: PartTransitionOptions
    /** What the part plays as it appears. */
    enter?: PartAnimationOptions
    /** What the part plays as it leaves. */
    exit?: PartAnimationOptions
    /** What the part plays as it appears while motion is reduced, in place of its `enter`: a fade where the enter moves, or `None`, for a part that is there at once. A part that does not say plays its enter. */
    reducedEnter?: PartAnimationOptions | null
    /** What the part plays as it leaves while motion is reduced, in place of its `exit`: a fade where the exit moves, or `None`, for a part that is gone at once. A part that does not say plays its exit. */
    reducedExit?: PartAnimationOptions | null
    /** Its `cursor`. */
    cursor?: "default" | "contextMenu" | "help" | "pointer" | "progress" | "wait" | "cell" | "crosshair" | "text" | "verticalText" | "alias" | "copy" | "move" | "noDrop" | "notAllowed" | "grab" | "grabbing" | "eResize" | "nResize" | "neResize" | "nwResize" | "sResize" | "seResize" | "swResize" | "wResize" | "ewResize" | "nsResize" | "neswResize" | "nwseResize" | "colResize" | "rowResize" | "allScroll" | "zoomIn" | "zoomOut" | "dndAsk" | "allResize" | "none"
    /** Gives a part that scrolls its own bars: a thin one in a lane of its own, where the theme's lies over the content. */
    scrollbar?: { width?: number; minThumbLength?: number; trackColor?: string; thumbColor?: string; thumbHoveredColor?: string; thumbPressedColor?: string; thumbInset?: number; thumbRadius?: number; trackRadius?: number; padding?: number; visible?: "auto" | "always" | "never" | "onHover" | "whileScrolling"; fadeDelay?: number; fadeDuration?: number }
    /** This style with `over` laid on it. */
    merged?: PartStyleOptions
  }
  export interface PartTransitionOptions {
    /** What `PartTransition` needs: its `what`. */
    what?: { duration?: number; delay?: number; easing?: "linear" | "ease" | "easeIn" | "easeOut" | "easeInOut"; property?: "backgroundColor" | "borderColor" | "width" | "height" | "opacity" | "blur" | "backdropBlur" | "offsetX" | "offsetY" | "transform" | "foreground" | "outline" | "boxShadow" | "glass" }
    /** What `PartTransition` needs: its `duration`. */
    duration?: "fast" | "base" | "slow" | "slower"
  }
  export interface PictureOptions {
    /** The id of the picture itself: what is found and pressed. */
    id?: string
    /** What it shows: an address, a path, bytes. With none it is its box, a glyph and its label. */
    src?: Source
    /** What it is, to a person who does not see it, and in its box while it is not there. */
    label?: string
    /** Nothing a person must know: what reads the screen skips it. */
    decorative?: boolean
    /** Its width; its height follows the picture's ratio unless said. */
    width?: number
    /** Its height. */
    height?: number
    /** The box's width over its height, before the pixels are there. */
    aspectRatio?: number
    /** How the pixels fill the box. */
    fit?: "cover" | "contain" | "fill" | "none"
    /** The box's shape. */
    shape?: "rounded" | "circle"
    /** No corners, no surface behind it: the pixels alone. */
    bare?: boolean
    /** What is said under it: it is then a figure. */
    caption?: string
    /** A press opens it on the whole screen. */
    lightbox?: boolean
    /** Called once its pixels are there. */
    onLoad?: () => void
    /** Called once it did not load, with why. */
    onError?: (why: { kind: string; message: string; status: number | null }) => void
  }
  export interface PropertyCategoryOptions {
    /** What `PropertyCategory` needs: its `title`. */
    title?: string
    /** Whether it is open as the grid is first shown: it is unless told. The mounted grid keeps it after. */
    defaultOpen?: boolean
    /** Whether nothing in it takes input. */
    disabled?: boolean
    /** The id of its row's element under the grid's id. */
    id?: string
  }
  export interface PullToRefreshStyleOptions {
  }
  export interface RadioCardOptions {
    /** What `RadioCard` needs: its `title`. */
    title?: string
    /** Whether the card is the one of several selected: the dot in its mark, and its edge in the primary color. */
    selected?: boolean
    /** Called on a press of the card while it is not selected, with what it is to be: selected, `true`. A press of the one selected calls nothing. A second handler is called after the first. */
    onChange?: (value0: boolean) => any
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
  }
  export interface RecipeOptions {
    /** A rule for the case `selector` describes. */
    when?: [SelectorOptions, string, PartStyleOptions]
    /** A rule that always holds. */
    base?: [string, PartStyleOptions]
    /** A rule for a variant. */
    variant?: [string, string, PartStyleOptions]
    /** A rule for a size. */
    size?: [string, string, PartStyleOptions]
    /** A rule for a density of the theme: a row that is lower in a compact tool and higher under a finger. */
    density?: ["compact" | "default" | "comfortable" | "touch", string, PartStyleOptions]
    /** The rules that move a row of `part`, `height` high at the default density, by the steps of the others in the case of `selector`: 8 lower in a compact theme, 8 higher in a comfortable one and 12 higher under a finger, as a row of 36 is 28, 44 and 48 (`ROW_STEPS`). */
    rowDensity?: [SelectorOptions, string, number]
    /** A rule for a state of the component: checked, disabled, loading, or a state an app names. */
    state?: [string, string, PartStyleOptions]
    /** A rule for a part under the pointer, whatever the variant. */
    hovered?: [string, PartStyleOptions]
    /** A rule for a part held down. */
    pressed?: [string, PartStyleOptions]
    /** A rule for a part focused from the keyboard. */
    focusVisible?: [string, PartStyleOptions]
    /** A rule for a part while the interaction group it is in is under the pointer or holds the focus: an action at the end of a row that shows only then. See `Selector::within`. */
    within?: [string, PartStyleOptions]
    /** A rule for a part while the interaction group it is in is under the pointer: laid over `within`. */
    withinHovered?: [string, PartStyleOptions]
    /** A rule for a part while the interaction group it is in is held down: laid over `within_hovered`. */
    withinPressed?: [string, PartStyleOptions]
    /** Adds the rules of `other` after this recipe's: where both style a case, `other` wins. */
    extend?: RecipeOptions
    /** Says `value` of the component's root under `name` to tooling that reads the tree, the DevTools and the MCP tree, as an element's own `describe` does: the state an app's tests and an agent read, `("tone", "warning")`. It is said on the node of the root part (`Themed::ROOT`) when the renderer gives it the part's style, before what the component says of itself, so a reader that takes the first value of a name takes this one. What `Styled::describe` lays over an instance. Like an element's `describe`, it says nothing unless a tooling feature (`devtools`, `mcp`) is on. */
    describe?: [string, string]
  }
  export interface RichTextControllerOptions {
  }
  export interface SelectOptionOptions {
    /** What `SelectOption` needs: its `value`. */
    value?: string | number | boolean | null
    /** What `SelectOption` needs: its `label`. */
    label?: string
    /** A second, smaller line under the label, styled by `SelectStyle::option_detail`. */
    detail?: string
    /** The font family the option's `detail` line is drawn in, in place of the family every detail line of the select has: one of the theme's two, or one by name, as `font_family` is for the label. A sentence under words, among paths in the mono family under names. The size, the weight and the color stay the select's. */
    detailFontFamily?: "sans" | "mono"
    /** A short second part that follows the label directly and stays whole while the label is cut: *· 5 steps* after a name a person chose. It stands `SelectStyle::option_suffix_gap` (4) after the label, in the open list and on the closed field while the option is the selected one, in the style of `SelectStyle::option_suffix` over the label's. Where the row is short the label gives way first, with an ellipsis, and a tooltip that says the label while it is cut says the label alone. The option's name for type-ahead and automation stays its label. An empty text is no suffix. */
    suffix?: string
    /** A glyph of the theme's set before the label, by its name, which the select draws: in the side and the color of `SelectStyle::option_icon` in the open list, and of `SelectStyle::value_icon` on the closed field while the option is the selected one, so a theme says once how every option's icon looks, and whether the field shows one. With no side it is the icon's own (16), with no color the color of the label beside it. An element given with `leading` stands in its place. */
    icon?: string
    /** An element drawn before the label, such as an icon or a brand mark. It keeps its own size, sits `SelectStyle::option_adornment_gap` from the label and is centred on the label's line. The closed field of a single-select shows it for the selected option. */
    leading?: Child
    /** An element drawn after the label, at the row's trailing edge; otherwise like `leading`. */
    trailing?: Child
    /** A short text at the end of the row, after the trailing element: a note such as "beta", styled by `SelectStyle::option_hint`. The closed field does not show it. */
    hint?: string
    /** Starts a group of options at this one: the menu draws the separator (`SelectStyle::separator`) above it, unless it is the first row, and `label` over it (`SelectStyle::group_label`) unless the label is empty. The options after it are in the group until another starts one. */
    group?: string
    /** The typography role the option's label is drawn in, in place of its row's: a role of the theme, which sets the family, the size, the weight and the line's height at once. The closed field draws the label so too while the option is the selected one. The color, the row's height and what the row looks like under the pointer, selected and disabled stay the select's; so do the detail line and the hint. */
    typography?: "heading" | "title" | "body" | "description" | "caption" | "label" | "fieldLabel" | "button" | "link" | "mono" | "heading1" | "heading2" | "heading3" | "heading4" | "heading5" | "heading6" | "prose" | "article"
    /** The font family the option's label is drawn in, in place of its row's: one of the theme's two, or one by name. A sentence in prose among code identifiers drawn in the mono family says `FontFamily::Sans`. Over the family of a `typography` role where the option has both; otherwise as that says. */
    fontFamily?: "sans" | "mono"
    /** What the option says in a tooltip: its whole label where the list cuts it with an ellipsis, or more than its label says. The tooltip stands beside the open list, level with the option, at the list's end side or at its start side where there is no room, and covers no other option. It shows after a tooltip's usual wait while the pointer rests on the option, and after the arrow keys, Home, End or a letter typed put the highlight on it; an option that cannot be chosen shows it under the pointer alone. Tooling reads it as what describes the option. An empty text is no tooltip. */
    tooltip?: string
    /** Whether its `tooltip` shows only while the open list cuts its label with an ellipsis: a long branch's name said whole, and a short one that fits not said again. Off unless told: the tooltip shows whether the label is cut or not. Tooling reads the tooltip as what describes the option either way. An option of a `Listbox` is told the same, and its tooltip waits for the listbox to cut its label. */
    tooltipWhenCut?: boolean
    /** Its `disabled`. */
    disabled?: boolean
    /** Whether the open list leaves the option out: what is typed in the list's search row (`Select::search`) does not match it. It is an option still: the field shows its label while it is chosen, and it keeps its place among the others, so the highlight and what is chosen stay on the options they were on. The arrow keys, Home, End and the letters typed pass over it, and a group none of whose options is shown has no label in the list. */
    hidden?: boolean
    /** Whether the option is drawn faded beside the others, as one that cannot be chosen is, while a press and the keys still choose it: a value that is there to be picked but is secondary, an archived item in a filter, an item from an older source (issue #373). It is said to be so to nothing that reads the tree: it is an option as any other. A disabled option is drawn as disabled whether faded or not. */
    faded?: boolean
    /** Where the label gives way with an ellipsis where its row has no room for it: at its end, the default, at its start or in its middle (issue #371), in the open list and in the closed field while it is chosen. A `TextOverflow::Clip` is taken as the end. */
    labelOverflow?: "clip" | "ellipsis" | "ellipsisStart" | "ellipsisMiddle"
    /** Where the second line (`detail`) gives way with an ellipsis: at its end, the default, at its start or in its middle. A `TextOverflow::Clip` is taken as the end. */
    detailOverflow?: "clip" | "ellipsis" | "ellipsisStart" | "ellipsisMiddle"
  }
  export interface SelectOptions {
    /** What `Select` needs: its `value`. */
    value?: (string | number | boolean | null) | Signal<string | number | boolean | null>
    /** What `Select` needs: its `options`. */
    options?: SelectOptionOptions | SelectOptionOptions[]
    /** Whether the open list has a search row at its top: a text input that is typed in to filter a long list, the branches of a repository or the languages of an app. The row has the focus while the list is open and stays in place while the options scroll under it. What is typed leaves the options whose label contains it, or whose second line does (`SelectOption::detail`), without regard to case; a group keeps its label while one of its options is left, and the list says "No results" (`empty_text`) while none is. The first option left is highlighted; Down and Up move through those left, Enter chooses, Escape closes, and Tab closes and goes on. What was typed is taken away as the list closes. The row says "Search" in the app's locale while nothing is typed, or its `search_placeholder`. */
    searchable?: boolean
    /** What the search row of the open list says while nothing is typed, in place of the locale's "Search". A select given it is `searchable`. */
    searchPlaceholder?: string
    /** What the list of a `searchable` select says while what is typed leaves no option, in place of the locale's "No results". */
    emptyText?: string
    /** Refers to the text the chosen option's label is drawn in, once it is laid out: whether the last layout cut it (`ElementRef::text_cut`), for a tooltip of the app's own (`Tooltip::when_cut(&value)`). `value_tooltip_when_cut` reads it too where it is given. It is the text the engine's trigger draws: a theme's renderer that builds a trigger of its own draws none. */
    valueRef?: ElementRef
    /** Whether the chosen option is said whole in a tooltip while the field cuts its label, as `Tooltip::when_cut` says: a select narrower than its value, which ends in an ellipsis. The tooltip says the option's own tooltip words where it has them (`SelectOption::tooltip`, what the open list says of it), else its label. It shows only while the last layout cut the label, and not while the placeholder is shown. Off unless told, as `Button::tooltip_when_cut`. */
    valueTooltipWhenCut?: boolean
    /** Called with the new value when a person chooses an option: not when the app sets the signal, and not for the option chosen already. The handler takes the type of the value, `&Option<T>` of an `optional` one; a handler of another type does not compile: */
    onChange?: (value0: string | number | boolean | null) => any
    /** What the trigger says while no option is chosen. */
    placeholder?: string
    /** What the select is called, to what reads the tree. The field it is in shows its label. */
    label?: string
    /** A `SelectSize`, or a size the theme's recipe names. */
    size?: string
    /** Whether what is chosen is wrong, or nothing is and something has to be. Of invalid, warning and valid, the first that is set is the one shown, as an input shows them. */
    invalid?: boolean
    /** Whether what is chosen is allowed with a caveat. */
    warning?: boolean
    /** Whether what is chosen was checked and is right. */
    valid?: boolean
    /** Whether what is chosen can be read and not changed: the list does not open. It keeps the focus and is read by what reads the tree; the trigger is on the muted fill in the border's color. */
    readOnly?: boolean
    /** Whether the select takes no input. */
    disabled?: boolean
    /** Whether the select is as wide as what holds it, in place of the design's 260. */
    fullWidth?: boolean
    /** Whether the list is as wide as its longest option, in place of as wide as its trigger: for a trigger that hugs the one value it shows, as a toolbar's control does. The panel's `min_width` still holds. */
    fitOptions?: boolean
    /** Puts the select in a state the theme's recipe names, or takes it out. `state(SelectState::Open, true)` draws the trigger as it is while the list is open, with the list closed: for a gallery or a test. */
    state?: [string, boolean]
    /** The name the select's value has in the form it is in: the label of the chosen option. */
    name?: string
    /** Styles one part of this select over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the select's node: what is pressed and focused. */
    id?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. The search row of a `searchable` one is typed in, and takes the focus while the list is open all the same: it gives it back to what had it as the list closes. */
    focusable?: boolean
  }
  export interface SelectorOptions {
    /** Its `variant`. */
    variant?: string
    /** Its `size`. */
    size?: string
    /** While the theme is at `density` (`Theme::density`). */
    density?: "compact" | "default" | "comfortable" | "touch"
    /** While the component is in `state` too. */
    state?: string
    /** Its `hovered`. */
    hovered?: boolean
    /** Its `pressed`. */
    pressed?: boolean
    /** Its `focus_visible`. */
    focusVisible?: boolean
    /** While the pointer is on the element the part is in that is an interaction group, or the focus is on it or in it (`.interaction_group(true)`, which a component puts on what is pressed: a row, an item); a part in no group answers to the innermost button it is in, as to a group (the label of a button). What it sets is painted only, never sized. With `hovered` or `pressed`, while the group is under the pointer or held down, and not while it only holds the focus: the veil of a row on a cell of it that covers the row's. With another interaction, as without one. */
    within?: boolean
  }
  export interface SidebarGroupOptions {
    /** What `SidebarGroup` needs: its `label`. */
    label?: string
    /** How many it has, at the end of its label. */
    count?: number
    /** An action at the end of its label: a small ghost `Button` that adds to the group. */
    action?: Child
    /** Whether its label opens and closes it. */
    collapsible?: boolean
    /** Whether a group that opens and closes is open when the sidebar first shows it. It is, unless told otherwise; the sidebar keeps whether it is open from then on. */
    defaultOpen?: boolean
    /** An item, after those it holds already. */
    item?: SidebarItemOptions
    /** Items, in order, after those it holds already. */
    items?: SidebarItemOptions | SidebarItemOptions[]
    /** An element of the app's under its items: a `TreeView` of pages, a list of its own. It scrolls with the sidebar's body, opens and closes with a group that does, and is as wide as the group. The items' arrow keys pass it by: a tree in it is a stop of Tab of its own after the items, with its own keys. The rail does not show it. A second call takes the place of the first. */
    content?: Child
  }
  export interface SidebarItemOptions {
    /** What `SidebarItem` needs: its `label`. */
    label?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
    /** The icon before its name, by its name in the theme's set: what the rail shows of it. */
    icon?: string
    /** A badge at its end: a `Badge`, "New". */
    badge?: Child
    /** How many things it holds, at its end: the unread of an inbox. */
    count?: number
    /** The keys that go to it, at its end, as `Kbd::shortcut` writes them: "Mod+1". */
    shortcut?: string
    /** Whether it is where the app is. */
    selected?: boolean
    /** Whether it takes no input. */
    disabled?: boolean
    /** Whether its nested items are open when the sidebar first shows it: they are where one of them is selected, unless told otherwise. The sidebar keeps whether they are open from then on. */
    defaultOpen?: boolean
    /** Called when it is chosen: pressed, or Enter or Space while it has the focus. */
    onSelect?: () => any
    /** Called when a person asks for it beside what is open, in place of going to it: a press of the middle button on it, or a press with Ctrl held (Cmd on macOS). An app with tabs opens it in a new one. Such a press does not choose the item: `on_select` is not called, its path is not gone to, its nested items stay as they are and the sidebar over the page stays open. It is given the press, whose `shift` asks for a tab that is switched to, as `ListItem::on_open_aside` is. A second handler is called after the first. */
    onOpenAside?: (event: MouseEvent) => void
    /** The path of the app's router it goes to when it is chosen. It is a link to tooling. */
    href?: string
    /** A nested item, after those it holds already. */
    child?: SidebarItemOptions
    /** Nested items, in order, after those it holds already. */
    children?: SidebarItemOptions | SidebarItemOptions[]
    /** The id of what is pressed. */
    id?: string
  }
  export interface SignatureOptions {
    /** What `Signature` needs: its `width`. */
    width?: number
    /** What `Signature` needs: its `height`. */
    height?: number
  }
  export interface SortableItemOptions {
    /** What `SortableItem` needs: its `value`. */
    value?: string | number | boolean | null
    /** What `SortableItem` needs: its `title`. */
    title?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
    /** A second line under the title, in the muted color. */
    description?: string
    /** An icon after the handle, by its name in the theme's set. */
    icon?: string
    /** What stands at the row's end: a switch, a badge, a button. */
    trailing?: Child
    /** Whether the row takes no input: it is not dragged, moved by the keys or selected, and it is dimmed. Other rows are still put before it and after it. */
    disabled?: boolean
    /** The id of the row's element: what is pressed, focused and dragged. Its handle has this id with `-handle` after it. */
    id?: string
  }
  export interface SpinnerOptions {
    /** How the ring, the dots or the bars move, in place of the theme's motion (`Theme::spin_motion`): in steps, still where motion is reduced. */
    motion?: number
    /** What the spinner draws: a ring, dots or bars. */
    kind?: "ring" | "dots" | "bars"
    /** A `SpinnerVariant`, or a variant the theme's recipe names. */
    variant?: string
    /** A `SpinnerSize`, or a size the theme's recipe names. */
    size?: string
    /** What is being done, drawn beside the spinner and what it is called: "Loading results…". */
    label?: string
    /** Whether the label is not drawn. It stays what the spinner is called. */
    labelHidden?: boolean
    /** Whether the spinner is no status of its own, where what it is in says already what is being done: a button that is loading. */
    decorative?: boolean
    /** Puts the spinner in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this spinner over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the root: the spinner with its label. */
    id?: string
  }
  export interface SplitterPaneOptions {
    /** What `SplitterPane` needs: its `content`. */
    content?: Child
    /** How many pixels long the pane is along the splitter to begin with. It keeps them as the splitter grows and shrinks: a side bar. */
    length?: number
    /** What share of the splitter the pane takes to begin with, from 0 to 1. It keeps its share as the splitter grows and shrinks. */
    share?: number
    /** The least the pane is, in pixels: no divider and no window makes it smaller while it is open. */
    min?: number
    /** The most the pane is, in pixels. */
    max?: number
    /** Whether the pane closes when a divider is dragged under half its least size, and opens again by a drag back, by a double press on the divider or by Enter on it. The pane that takes the rest of the room does not close. */
    collapsible?: boolean
    /** What the pane is called: the divider after it is called so too, to tooling that reads the tree. */
    label?: string
    /** Whether the pane keeps its size: no divider beside it moves it, by the pointer or by the keys, and it does not close. The splitter still gives it what the window takes from or adds to a pane that takes the rest. */
    disabled?: boolean
    /** The id of the pane's element. */
    id?: string
  }
  export interface StatusItemOptions {
    /** What `StatusItem` needs: its `label`. */
    label?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
    /** An icon before the text, by its name in the theme's set. */
    icon?: string
    /** Whether the item shows its icon alone: its text is its name to what reads the tree. */
    iconOnly?: boolean
    /** The tone of the item, a `StatusItemVariant`: the bar's unless told. */
    variant?: string
    /** Called when the item is pressed: by a click, or by Space or Enter while it is focused. An item with a handler is pressed; one without says what it says. A second handler is called after the first. */
    onSelect?: () => any
    /** What a tooltip over the item says, of a mounted bar: "3 warnings, 0 errors". */
    tooltip?: string
    /** How far what the item says has gone, from 0 to 1: a rail after its text. */
    progress?: number
    /** How long the item stays where the bar is too narrow: the lower leave first, 0 unless told. */
    priority?: number
    /** Whether a pressed item takes no input: it is dimmed. */
    disabled?: boolean
    /** Its `id`. */
    id?: string
  }
  export interface StepOptions {
    /** What `Step` needs: its `title`. */
    title?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
    /** A line under the title that says more. */
    description?: string
    /** An icon of the theme's set in place of the step's number, until the step is done. */
    icon?: string
    /** Whether the step has gone wrong: its mark and its title say so, whatever else it is. */
    invalid?: boolean
    /** Whether the step takes no input: it is not pressed, Tab and the arrows pass it by, and it is dimmed. */
    disabled?: boolean
    /** The id of the step's element, in place of `<id>-<index>`. Its mark and the line after it keep the ids of its index. */
    id?: string
  }
  export interface SwatchOptions {
    /** What `Swatch` needs: its `color`. */
    color?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
    /** What the swatch is called, to what reads the tree: "Red". Its color's hex where it is not given. */
    label?: string
    /** Whether it cannot be chosen: dimmed, and the keys pass it by. */
    disabled?: boolean
    /** The id of the swatch's node. */
    id?: string
  }
  export interface SwipeActionOptions {
    /** What `SwipeAction` needs: its `title`. */
    title?: string
    /** What `SwipeAction` needs: its `on_press`. */
    onPress?: () => any
    /** Its `background`. */
    background?: string
    /** Its `color`. */
    color?: string
    /** Its `icon`. */
    icon?: Child
  }
  export interface TabOptions {
    /** What `Tab` needs: its `value`. */
    value?: string | number | boolean | null
    /** What `Tab` needs: its `label`. */
    label?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
    /** An icon before the label, by its name in the theme's set. */
    icon?: string
    /** A count after the label: how many things are in the tab. "12", "99+". */
    count?: string
    /** A count after the label in a pill: how many things in the tab wait for the person. "3", "99+". Beside a `count`, after it. */
    badge?: string
    /** Whether the count is still being read: a bone stands in its place, as wide as one digit, so that a count of one digit takes its place without moving the tabs after it. The tab is busy to tooling. A `count` given beside it is shown in place of the bone. */
    countPending?: boolean
    /** Whether a press leaves the tab alone: it is drawn as it is, selected or not, and not dimmed, but a press of it, its item in the menu of the overflowing form and the arrow keys neither select it nor focus it, and its `on_open_aside` is not called. The selected tab of a page that keeps the panel it shows whatever is pressed; a tab that is there to be seen. */
    inert?: boolean
    /** An icon after the label, and after its count, its badge and its dot, by its name in the theme's set: a lock on a tab whose page is not built yet. It is drawn in the part `TabsPart::TrailingIcon`, and is beside an `icon` before the label. */
    trailingIcon?: string
    /** Whether the tab stands at the end of the list's line, with the other tabs so placed, after the room that grows and after the note and the app's element: a page's Settings after its lists. It is still a tab of the list: its arrow keys reach it after the tabs at the start, and the menu of the overflowing form lists it in its order. A list that runs down puts it after the others. */
    atEnd?: boolean
    /** Whether the tab cannot be selected: it is dimmed, and the arrow keys pass it by. */
    disabled?: boolean
    /** The tab cannot be selected, for `reason`: it is disabled, and the reason is its tooltip and its description to tooling: "Comes with the next release". An empty reason is none, and leaves the tab as it was. */
    disabledReason?: string
    /** Puts this tab alone in a state the theme's recipe names, or takes it out: every part of the tab (its label, its count, its badge, its dot, its icons) is styled in it, beside its own states (selected, disabled, inert), and the other tabs are not. A count of what waits for the person painted in the warning color: `recipe.when(Selector::new().state("waits"), TabsPart::Count, |s| s.foreground(PaletteColor::Warning))`. */
    state?: [string, boolean]
    /** A tooltip on the tab, whether it can be selected or not: what a tab that opens says more of itself, an explanation beside its lock. It takes the place of the tooltip of a `disabled_reason`, which stays the tab's description to tooling. A second takes the place of the first. */
    tooltip?: TooltipOptions
    /** A tooltip on the tab that says `text`: `tooltip` with a `Tooltip::new`. An empty text is none, and leaves the tab as it was. */
    hint?: string
    /** Whether a line before the tab sets it apart from those before it: the archived after the rest. */
    separated?: boolean
    /** What the tab shows while it is the selected one, built only then. */
    panel?: () => any
    /** Called when a person asks for what the tab stands for beside what is open, in place of selecting it: a press of the middle button, or a press with Ctrl held (Cmd on macOS), and Enter with it while the tab is focused. Such a press is the handler's alone: the tab is not selected, takes no focus, and the tabs' `on_change` is not called. It is given the press, whose `shift` asks for a tab that is switched to. Its item in the menu of the overflowing form is chosen as before. A second handler is called after the first. */
    onOpenAside?: (event: MouseEvent) => void
    /** The id of the tab: what is pressed. Its item in the menu of the overflowing form has this id with `-item` after it. */
    id?: string
  }
  export interface TableColumnOptions {
    /** What `TableColumn` needs: its `id`. */
    id?: string
    /** What `TableColumn` needs: its `title`. */
    title?: string
    /** Whether its header draws its title: it does unless told. Hidden, the header is empty and the column is still called by its title to what reads the tree, as an `actions` column is: a narrow column of a state's glyph with no room for a word. */
    titleHidden?: boolean
    /** A row's cell is this text, in the cell's type: the common case. */
    text?: (value0: any) => any
    /** A row's cell is what this builds: a badge, an avatar with a name, a progress. */
    cell?: (value0: any) => any
    /** The column is `px` wide. */
    width?: number
    /** The column takes `share` of the room the others leave: two of 1 and 2 split it one to two. Where the table is as wide as its content, it is as wide as its widest cell. */
    share?: number
    /** The column is as wide as the widest of its cells the table has shown, and its header. */
    fit?: boolean
    /** The least the column is: a share does not narrow past it, and the table scrolls sideways instead. */
    minWidth?: number
    /** The most the column is. */
    maxWidth?: number
    /** Where the content of its cells and its header sits. */
    align?: "start" | "center" | "end"
    /** A column of numbers: at its end, in the mono type, smaller and muted, as the board draws a size. */
    numeric?: boolean
    /** Whether its text wraps onto as many lines as it needs, its row growing to hold them: a note, a message. A row is never lower than the table's rows. A mounted table measures the rows it builds as they are laid out and keeps what is in view still as their heights become known; the rows it has not built are taken to be as high as a row. */
    wrap?: boolean
    /** Whether a text cell that is cut with an ellipsis says its whole text in a tooltip, as `Tooltip::when_cut` says: shown after the theme's delay, and only while the last layout cut it. Of a column of `text` that does not `wrap`. Off unless told. */
    tooltipWhenCut?: boolean
    /** Whether the rows are filtered by its text: those whose text contains a text, starts with it or is it, whatever its case (`ColumnFilter::Text`), or those whose text is one of the values ticked among those the column has (`ColumnFilter::Set`). */
    filterText?: boolean
    /** Whether the rows are filtered by ticking the values of its text the column has, as a status is (`ColumnFilter::Set`); a filter of text matches them too. */
    filterSet?: boolean
    /** The rows are filtered by ticking the values `value` gives them, for a column whose cell is an element (a badge): `ColumnFilter::Set`. */
    filterValues?: (value0: any) => any
    /** The rows are filtered by the number `value` gives them: a range, or a comparison (`ColumnFilter::Number`). */
    filterNumber?: (value0: any) => any
    /** The rows are filtered by the day `value` gives them, from one day to another (`ColumnFilter::Date`); a row with no day is let through by no filter of days. */
    filterDate?: (value0: any) => any
    /** The rows are filtered by whether `value` holds for them (`ColumnFilter::Bool`). */
    filterBool?: (value0: any) => any
    /** Whether its text is in the mono type: a path, an id. */
    mono?: boolean
    /** Whether its text is in the muted color: a date, a note. */
    muted?: boolean
    /** Puts the column's cells in a state the theme's recipe names, or takes them out of it. */
    kind?: [string, boolean]
    /** Whether a press of its header sorts the rows by it: see `Table::sort`. */
    sortable?: boolean
    /** How two rows compare in this column, for `TableSort::sort`: the column is sortable. */
    sortBy?: (value0: any, value1: any) => any
    /** What a row is sorted by in this column, for `TableSort::sort`: the column is sortable. */
    sortKey?: (value0: any) => any
    /** Where the column stays while the rows scroll sideways under the others: at the start or at the end. The columns pinned at the start are the first ones, one after another, the column of checkboxes before them; those at the end are the last ones. A column pinned where others between it and its end are not scrolls with them. Pinned columns after the first are best given a width of their own: where each stays is reckoned from the widths of those before it. */
    pin?: "none" | "start" | "end"
    /** Whether a person makes the column wider or narrower, by dragging the end of its header or with Ctrl and Left or Right on its header: as the table says unless told (`Table::resizable`). Only a mounted table keeps the width it is made. */
    resizable?: boolean
    /** Whether its cells hold what is pressed, buttons, a menu, a switch: a press in them is theirs and does not select or press the row. */
    controls?: boolean
    /** How a `DataGrid` edits the column's cells in place: a text, a number, a choice or a box ticked. A table shows them and edits nothing. A column edited with a checkbox that builds no cell of its own shows the box. */
    editor?: { text?: (value0: any) => any; number?: (value0: any) => any; checkbox?: (value0: any) => any; choice?: [string | string[], (value0: any) => any] }
    /** What the column says in a `DataGrid`'s summary rows, of a column of numbers: the sum, the average, the count, the least or the most of the rows summed up, the grid's whole or a group's. Its numbers are the values its editor edits, or those its text starts with ("12 KB"). A count is of any column. */
    summary?: "sum" | "average" | "count" | "min" | "max"
    /** What the column says in a data grid's summary rows, as the app computes it from the rows summed up. */
    summaryText?: (value0: any | any[]) => any
  }
  export interface TableOfContentsEntryOptions {
    /** What `TableOfContentsEntry` needs: its `label`. */
    label?: string
    /** What `TableOfContentsEntry` needs: its `anchor`. */
    anchor?: ElementRef
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
    /** How deep the section is: 1, the default, for a section of the page, 2 for a section of a section, which is set in. */
    level?: number
    /** Whether the entry takes no input. */
    disabled?: boolean
    /** Its `id`. */
    id?: string
  }
  export interface TextHighlightOptions {
    /** What `TextHighlight` needs: its `range`. */
    range?: [number, number]
    /** What `TextHighlight` needs: its `color`. */
    color?: string
    /** Corner radius of each line's fill, in logical pixels. */
    radius?: number
    /** How far each line's fill reaches past the range's glyphs: `x` before and after them, `y` above and below. A mark of a search, a little wider than its words; a negative one draws inside them, as a box of code lower than the paragraph's line. The text is shaped and placed as without it. */
    padding?: [number, number]
    /** A line of `width` around each line's fill, inside it, in `color`: the current match of a search, set apart from the others. */
    border?: [number, string]
  }
  export interface TimelineItemOptions {
    /** What `TimelineItem` needs: its `value`. */
    value?: string | number | boolean | null
    /** What `TimelineItem` needs: its `title`. */
    title?: string
    /** The text under the title. It wraps. */
    description?: string
    /** When it happened, as the app writes it: "Nov 10", "2 hours ago", "14:02". It is under the description, beside the title in the small size, or in a column of its own (`TimelineAlign`). */
    time?: string
    /** An icon in a well for its mark, in place of the dot. */
    icon?: string
    /** The app's mark in place of the dot: an `Avatar` of who did it. */
    media?: Child
    /** A `TimelineVariant`, or a variant a theme adds: the color of its mark. One that failed is `Destructive`. */
    variant?: string
    /** Whether it is the one that is now: its mark is ringed, and it says `a11y_current` to tooling. */
    current?: boolean
    /** Whether it is to come: its dot is hollow. */
    upcoming?: boolean
    /** Whether it is running: a spinner stands for its mark, and it says `a11y_busy` to tooling. */
    pending?: boolean
    /** Content under the time: a card, a comment, a list of files. A second is put after the first. */
    child?: Child
    /** Content under the time, after what it has. */
    children?: Child | Child[]
    /** The one action, at the end of the item beside its title: a `Button` or a `Link`. A second takes the place of the first. */
    action?: Child
    /** Called when the item is pressed, or Enter or Space is pressed while it has the focus, before the timeline's `on_select`. An item with a handler is pressed. A second handler is called after the first. */
    onSelect?: () => any
    /** Whether an item that is pressed takes nothing now: it is faded and the keys pass it by. */
    disabled?: boolean
    /** The id of the item. */
    id?: string
  }
  export interface ToolbarCommandOptions {
    /** What `ToolbarCommand` needs: its `label`. */
    label?: string
    /** The id of the item in the menu. */
    id?: string
    /** An icon before the label, by its name in the theme's set. */
    icon?: string
    /** Whether it is checked: an item with a check mark, on or off. */
    checked?: boolean
    /** Whether it cannot be chosen. */
    disabled?: boolean
    /** What choosing it does, after the handlers it has. */
    onSelect?: () => any
  }
  export interface TooltipOptions {
    /** What `Tooltip` needs: its `text`. */
    text?: string
    /** The keys of a shortcut that does what the element does, after the text: "Ctrl+B". */
    shortcut?: string
    /** A second line under the text, which says more: "Signed in as ada@example.com" under "Switch account". The text is then its title, in a medium weight; both wrap at the box's greatest width. */
    note?: string
    /** Whether its text is a path, a command or code, set in the theme's mono family. */
    mono?: boolean
    /** The widest the box is before its text wraps, in place of the recipe's (200 in the design's): a path says itself on one line where the tooltip is given room for it. */
    maxWidth?: Length
    /** Shows the tooltip only while the text whose ref `text` is is cut, as the last layout drew it: ended by an ellipsis where its room ran out, or cut to a limit of lines (`ElementRef::text_cut`). A label that says itself whole in its tooltip has one only where it is not whole already. The pointer and the focus show it as they would; a text that fits shows nothing, and is not described by it to what reads the tree, since it says the same itself. `text` is the label's own ref, in the element the tooltip is mounted on or anywhere else. With a `hint` it says the hint while the text is whole, and is shown then too. */
    whenCut?: ElementRef
    /** What the tooltip says while the text `when_cut` names is whole, in place of showing nothing: a tab whose label is a short key says the page's title while the key fits, and the title is its text, said while the key is cut too. Tooling is told the element is described by the hint. An empty hint is none. */
    hint?: string
    /** Keeps the tooltip clear of `frame`, an element around the one it describes, on the side it opens on: its distance is measured from the frame's edge, and along it the tooltip lines up with its element as its placement says. A chip's tooltip over the field the chip sits in, not over the chip. Where the frame has no room on that side it goes to the frame's other side (`Overlay::clear_of`). */
    over?: ElementRef
    /** Which side of what it describes the tooltip is on, where there is room, and which edge of it it lines up with: above it and centered (`Placement::Top`) by default. */
    placement?: "topStart" | "top" | "topEnd" | "bottomStart" | "bottom" | "bottomEnd" | "leftStart" | "left" | "leftEnd" | "rightStart" | "right" | "rightEnd"
    /** How far the tooltip stands from what it describes, in place of what the theme gives it (6 in the design's). The pointer crosses it to the tooltip without the tooltip going. */
    offset?: Length
    /** What the tooltip does where there is no room for it on its side: goes to the other side, then is moved into the window, by default. */
    collision?: "none" | "clamp" | "flip" | "flipThenClamp"
    /** Whether a triangle points from the box to what it describes. */
    arrow?: boolean
    /** How long the pointer rests on the element before the tooltip shows: a duration of the theme's, or a set one; `TOOLTIP_DELAY` unless this says otherwise. The keyboard's focus shows it at once, and so does the pointer within `TOOLTIP_SKIP_DELAY` of another tooltip going. */
    openDelay?: number
    /** How long the tooltip stays after the pointer left both it and the element: time to cross the room between them. 100 ms by default. */
    closeDelay?: number
    /** Shows the tooltip whatever the pointer and the focus do (`Some(true)`), or never (`Some(false)`); `None`, as it starts, leaves it to them. For a gallery, a test, a tour of the app. */
    forceOpen?: boolean | null
    /** Whether the tooltip never shows: the element is as it would be without it. */
    disabled?: boolean
    /** Puts the tooltip in a state the theme's recipe names, or takes it out. */
    state?: [string, boolean]
    /** Styles one part of this tooltip over what the theme gives it. */
    style?: [string, PartStyleOptions]
    /** The id of the tooltip's root: what shows. */
    id?: string
  }
  export interface TourStepOptions {
    /** What `TourStep` needs: its `anchor`. */
    anchor?: ElementRef
    /** What `TourStep` needs: its `title`. */
    title?: string
    /** What it is for, under the title. */
    description?: string
    /** A picture or an icon at the top of the panel. */
    media?: Child
    /** Which side of what it points at it is on, in place of the tour's. */
    placement?: "topStart" | "top" | "topEnd" | "bottomStart" | "bottom" | "bottomEnd" | "leftStart" | "left" | "leftEnd" | "rightStart" | "right" | "rightEnd"
    /** The id of its tip's root while it shows, in place of the tour's. Its buttons are `<id>-primary` and `<id>-secondary`. */
    id?: string
  }
  export interface TreeItemOptions {
    /** What `TreeItem` needs: its `value`. */
    value?: string | number | boolean | null
    /** What `TreeItem` needs: its `label`. */
    label?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
    /** The icon before the label, by its name in the theme's set; `None` for none, in place of a folder's or a file's. */
    icon?: string
    /** The icon before the label while the item is open, in place of its `icon`; `None` for the same icon open and closed. */
    openIcon?: string
    /** An element in the label's place and width, in place of its text: a field that names the row in place, for a new page or *Rename*. The label's text stays the row's name to what reads the tree and to typeahead. What it holds is in no focus group of the tree's: the arrows and the letters typed in a field there are the field's, and an Enter it takes does not activate the row. */
    labelContent?: Child
    /** What stands at the row's end: a count, a badge. */
    trailing?: Child
    /** Whether what stands at the row's end shows only while the pointer is on the row or the focus is on it or in it, and always where the theme is at the touch density: an action, as a new file on a folder's row. */
    trailingOnHover?: boolean
    /** Whether the row takes no input: it is not selected, opened or closed, and the keys pass it by. What it holds is shown if it is open. */
    disabled?: boolean
    /** Whether the item has children the app has not brought yet: it opens as a folder does, and while it is open with no children its chevron is a spinner. The app is told it opened (`TreeView::on_open_change`) and gives it its children, or makes it not lazy where it has none. */
    lazy?: boolean
    /** An item inside this one, after those it holds already. */
    item?: TreeItemOptions
    /** Items inside this one, after those it holds already. */
    items?: TreeItemOptions | TreeItemOptions[]
    /** The id of the row's element: what is pressed and focused. */
    id?: string
  }
  export interface UploadFileOptions {
    /** Being sent, `progress` of it (from 0 to 1). */
    uploading?: number
    /** Sent. */
    done?: boolean
    /** Not sent, because of `error`. */
    failed?: string
    /** Waiting to be sent again. */
    waiting?: boolean
    /** What the app finds it by, in place of its path or name. */
    id?: string
    /** Whether a person may not remove it nor send it again. */
    disabled?: boolean
  }
  export interface WindowControlsOptions {
    /** Whether the window has a minimize control. On by default. */
    minimizable?: boolean
    /** Whether the window has a maximize control: off for a window of a size of its own. On by default. */
    maximizable?: boolean
    /** The minimize control's name to what reads the tree. "Minimize" by default. */
    minimizeLabel?: string
    /** The maximize control's name while the window is not maximized. "Maximize" by default. */
    maximizeLabel?: string
    /** The maximize control's name while the window is maximized, when it restores it. "Restore" by default. */
    restoreLabel?: string
    /** The close control's name to what reads the tree. "Close" by default. */
    closeLabel?: string
    /** Called when the close control is pressed, before the window is asked to close. A second handler is called after the first. */
    onClose?: () => any
  }
  export interface WindowTabOptions {
    /** What `WindowTab` needs: its `value`. */
    value?: string | number | boolean | null
    /** What `WindowTab` needs: its `label`. */
    label?: string
    /** Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus, by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts on, as a toolbar's over an editor. */
    focusable?: boolean
    /** An icon before the label, by its name in the theme's set. */
    icon?: string
    /** Whether what the tab holds has changes that are not saved: a dot, in its close slot with the x in its place while the pointer is on the tab, or after its label where the strip says so (`dirty_mark`). */
    dirty?: boolean
    /** Whether the tab shows a close button: shown unless told otherwise. A tab without one is still closed by a person in the other ways (the middle button, Delete, the window's shortcut) where it is `closable`. */
    closeButton?: boolean
    /** Whether a person may close the tab: they may unless told otherwise. A tab that may not (a home tab) is closed by nothing a person does, and shows no close button. */
    closable?: boolean
    /** Called when a person closes this tab: its close button pressed, a press of the middle button on it, Delete on it, or the window's shortcut while it is the selected one. Before the strip's `on_close`; a second handler is called after the first. The app removes the tab. */
    onClose?: () => any
    /** Whether the tab cannot be selected, closed or dragged: it is dimmed, and the keys pass it by. */
    disabled?: boolean
    /** Whether the tab shows its icon alone, as a home tab does: no label, no close slot, and the width of the recipe's tab of an icon alone (28). The label is still its name to what reads the tree. */
    iconOnly?: boolean
    /** The width of this tab, in place of what the recipe and the room give it: it neither grows nor gives way. */
    width?: number
    /** The most this tab is wide, under the recipe's most: a cap of the app's on a long label, which ends in an ellipsis there. */
    maxWidth?: number
    /** Makes the tab as wide as what it shows (its icon, its label, its marks and its close slot) up to `max`, where its label ends in an ellipsis: in place of the recipe's width, and with no measuring of the app's. It is never narrower than the recipe's least width. In the list mode it keeps that width and leaves the strip whole; in the scroll mode it gives way down to its least width where the tabs do not fit, and the strip, which cannot know the width of a label before it is laid out, is reckoned with it at `max`. A `width` of its own wins, and a `max_width` caps it too. */
    fitContent?: number
    /** An element of the app's after the label (a count, a mark that something waits, with its tooltip), in the tab's `marks` part; a second one after the first. It keeps its width, and the label gives way first. */
    trailing?: Child
    /** What the tab's row in the list of every tab (`WindowTabsMenu::All`) says in place of its label, and is called by to what reads the tree: the page, where the tab says its project and its page. A search matches it as it matches the label. */
    listLabel?: string
    /** A quiet text after the label of the tab's row in the list of every tab, in its `item_detail` part, which takes the room the label leaves and ends in an ellipsis where it is not enough: the project of a page. A search matches it too. */
    listDetail?: string
    /** An element of the app's in the tab's row in the list of every tab, after the mark of a tab not in the strip and before the check of the selected one, in the row's `item_marks` part; a second one after the first. It is an element of its own, apart from the tab's `trailing`, and its id should be another. */
    listTrailing?: Child
    /** What the tab's tooltip says in place of its label: the whole of a title the label shortens, the page with its project. It is the tooltip of a cut title (`WindowTabs::title_tooltip_when_cut`): shown while the label is cut, and not while it is whole. A tab of its icon alone draws no label, and shows these words whenever the pointer rests on it. An empty text is none. */
    tooltip?: string
    /** Says `value` of the tab under `name` to tooling that reads the tree, the DevTools and the MCP tree, as `Styled::describe` does of a component: the state and the route an app's tests and an agent read of it. It is said on the tab's node before what the strip says of the tab, so a reader that takes the first value of a name takes the app's. It says nothing unless a tooling feature (`devtools`, `mcp`) is on. */
    describe?: [string, string]
    /** The id of the tab: what is pressed. Its close button has this id with `-close` after it, and the parts in it are named after it: `{id}-title`, `{id}-marks`. */
    id?: string
  }
}

declare module "*.png" {
  const source: import("lurq").Asset
  export default source
}

declare module "*.jpg" {
  const source: import("lurq").Asset
  export default source
}

declare module "*.jpeg" {
  const source: import("lurq").Asset
  export default source
}

declare module "*.gif" {
  const source: import("lurq").Asset
  export default source
}

declare module "*.webp" {
  const source: import("lurq").Asset
  export default source
}

declare module "*.bmp" {
  const source: import("lurq").Asset
  export default source
}

declare module "*.tif" {
  const source: import("lurq").Asset
  export default source
}

declare module "*.tiff" {
  const source: import("lurq").Asset
  export default source
}

declare module "*.ico" {
  const source: import("lurq").Asset
  export default source
}

declare module "*.svg" {
  const source: import("lurq").Asset
  export default source
}

declare module "*.avif" {
  const source: import("lurq").Asset
  export default source
}

declare module "*.mp4" {
  const source: import("lurq").Asset
  export default source
}

declare module "*.m4v" {
  const source: import("lurq").Asset
  export default source
}

declare module "*.mov" {
  const source: import("lurq").Asset
  export default source
}

declare module "*.webm" {
  const source: import("lurq").Asset
  export default source
}

declare module "*.mkv" {
  const source: import("lurq").Asset
  export default source
}

declare module "*.mp3" {
  const source: import("lurq").Asset
  export default source
}

declare module "*.m4a" {
  const source: import("lurq").Asset
  export default source
}

declare module "*.aac" {
  const source: import("lurq").Asset
  export default source
}

declare module "*.wav" {
  const source: import("lurq").Asset
  export default source
}

declare module "*.ogg" {
  const source: import("lurq").Asset
  export default source
}

declare module "*.oga" {
  const source: import("lurq").Asset
  export default source
}

declare module "*.opus" {
  const source: import("lurq").Asset
  export default source
}

declare module "*.flac" {
  const source: import("lurq").Asset
  export default source
}
