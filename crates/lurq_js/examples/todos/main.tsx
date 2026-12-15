import { Button, Card, Column, Input, Row, Text, component, type Signal } from "lurq"
import { TodoItem, type Todo } from "./item.tsx"

const SOURCE = "https://jsonplaceholder.typicode.com/todos?_limit=5"

// The list, in the closure form: `create` is the function's body, its render the function it returns.
export default function Todos(ctx) {
  const todos = ctx.signal([] as Todo[], { kind: "value" })
  const draft = ctx.signal("")
  let next = 1000

  const loaded = ctx.future(async () => {
    const response = await fetch(SOURCE)
    if (!response.ok) throw new Error(`${response.status} ${response.statusText}`)
    const items: { id: number; title: string; completed: boolean }[] = await response.json()
    todos.set(items.map((item) => ({ id: item.id, title: item.title, done: item.completed })))
    console.log(`loaded ${items.length} todos`)
    return items.length
  })

  const add = () => {
    const title = draft.get().trim()
    if (!title) return
    todos.update((list) => [...list, { id: next++, title, done: false }])
    draft.set("")
  }
  const toggle = (id: number) => todos.update((list) => list.map((todo) => (todo.id === id ? { ...todo, done: !todo.done } : todo)))
  const remove = (id: number) => todos.update((list) => list.filter((todo) => todo.id !== id))

  return () => {
    const { status, error } = loaded.get()
    const list = todos.get()
    return (
      <Column padding={24} spacing={12}>
        <Card title="Todos" description={`${list.filter((todo) => !todo.done).length} left`}>
          <Row spacing={8}>
            <Input value={draft} placeholder="What next?" width={300} />
            <Button variant="primary" onClick={add}>Add</Button>
          </Row>
          {status === "pending" && <Text>Loading…</Text>}
          {status === "rejected" && <Text>{`Not loaded: ${error.message}`}</Text>}
          {list.map((todo) => <TodoItem key={String(todo.id)} todo={todo} onToggle={toggle} onRemove={remove} />)}
        </Card>
        <Counter label="Kept while the app runs" />
      </Column>
    )
  }
}

// A component in the object form, as lurq's Rust trait is written: `create` makes its state, `render` draws it.
const Counter = component<{ label: string }, { seconds: Signal<number> }>({
  name: "Counter",
  create(ctx) {
    const seconds = ctx.signal(0)
    const tick = ctx.createInterval(1000, () => seconds.update((n) => n + 1))
    tick.start()
    return { seconds }
  },
  render({ seconds }, ctx) {
    return <Text>{`${ctx.props.label}: ${seconds.get()} s`}</Text>
  },
})
