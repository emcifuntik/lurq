// What the app gives JS: written by lurq_js (Runtime::write_types). Not to be edited.
declare module "app" {
  export interface Signal<T> {
    get(): T
    getUntracked(): T
    set(value: T): void
    update(f: (value: T) => T): void
  }
  export interface Note {
    title: string
    pinned: boolean
  }
  export const db: {
    save(note: Note): number
    find(filter: string): Note[]
    get count(): Signal<number>
  }
}
