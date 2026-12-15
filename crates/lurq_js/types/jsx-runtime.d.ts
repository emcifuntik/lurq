// Written by lurq_js (lurq_js::typings). Not to be edited: see crates/lurq_js/src/typings.rs.
declare module "lurq/jsx-runtime" {
  import type { Child, Ctx, LurqElement } from "lurq"

  export namespace JSX {
    type Element = LurqElement
    /** What JSX places: an element of lurq's (typed as a function of its props), or a component. */
    type ElementType = string | ((...args: any[]) => any)
    interface ElementChildrenAttribute {
      children: {}
    }
    interface IntrinsicAttributes {
      key?: string | number
    }
    /** A component's props: its second parameter where its first is `ctx` (typed, or not), else its first. */
    type LibraryManagedAttributes<C, P> = C extends (first: infer First, ...rest: infer Rest) => any
      ? (0 extends 1 & First ? true : First extends Ctx<any> ? true : false) extends true
        ? Rest extends [infer Second, ...any[]]
          ? Second
          : {}
        : First
      : P
    interface IntrinsicElements {}
  }

  export function jsx(type: any, props: any, key?: string | number): LurqElement
  export function jsxs(type: any, props: any, key?: string | number): LurqElement
  export function jsxDEV(type: any, props: any, key?: string | number): LurqElement
  export const Fragment: (props: { children?: Child }) => LurqElement
}
