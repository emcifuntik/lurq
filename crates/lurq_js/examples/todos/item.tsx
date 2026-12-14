import { Button, Checkbox, Row, Text } from "lurq"

export type Todo = { id: number; title: string; done: boolean }

type Props = { todo: Todo; onToggle: (id: number) => void; onRemove: (id: number) => void }

// One row; it renders again only when its props change.
export function TodoItem(ctx, props: Props) {
  return (props: Props) => (
    <Row spacing={8}>
      <Checkbox checked={props.todo.done} onChange={() => props.onToggle(props.todo.id)}>
        {props.todo.title}
      </Checkbox>
      <Button variant="ghost" onClick={() => props.onRemove(props.todo.id)}>Remove</Button>
    </Row>
  )
}
