import { Button, Card, Checkbox, Field, Input, Picture, Text } from "lurq"
import { db, type Signal } from "app"
// A file in the module folder, imported as what a picture shows.
import accent from "./accent.png"

// The JS panel of the notes example: it saves into the Rust `Db`, and the filter it edits is the Rust side's signal.
export function Notes(ctx, props: { filter: Signal<string> }) {
  const title = ctx.signal("")
  const pinned = ctx.signal(false)
  const problem = ctx.signal("")

  const save = () => {
    try {
      db.save({ title: title.get(), pinned: pinned.get() })
      title.set("")
      problem.set("")
    } catch (error) {
      problem.set((error as Error).message)
    }
  }

  return () => (
    <Card title="Written in TSX" description={`${db.count.get()} notes in the Rust Db`} width={360}>
      <Picture src={accent} label="The panel's accent" width={64} decorative />
      <Field label="Filter, shared with Rust">
        <Input value={props.filter} placeholder="Shown in the list on the left" />
      </Field>
      <Field label="New note" error={problem.get() || undefined}>
        <Input value={title} placeholder="Milk" />
      </Field>
      <Checkbox checked={pinned}>Pinned</Checkbox>
      <Button variant="primary" onClick={save}>Save</Button>
      <Text>{`${db.find(props.filter.get()).length} match the filter`}</Text>
    </Card>
  )
}
