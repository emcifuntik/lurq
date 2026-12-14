import { Card, Field, Input, Checkbox, Button, Text } from "lurq"

export function Hello(ctx) {
  const name = ctx.signal("")
  const subscribed = ctx.signal(true)
  ctx.onEffect(() => console.log(`name is now "${name.get()}"`))

  return () => (
    <Card title="Hello from JavaScript" description="A TSX component in a Rust app" width={360}>
      <Field label="Your name">
        <Input value={name} placeholder="Ada" />
      </Field>
      <Checkbox checked={subscribed}>Send me news</Checkbox>
      <Text>{name.get() ? `Hello, ${name.get()}!` : "Type your name"}</Text>
      <Button variant="primary" onClick={() => console.log(`saved ${name.get()}, news ${subscribed.get()}`)}>
        Save
      </Button>
    </Card>
  )
}
