import { Button, Text, register } from "lurq"
import { notes } from "app"

// A plugin: a button in the app's toolbar, and a face of its own the app places by name.
register("toolbar.button", (ctx) => {
  const presses = ctx.signal(0)
  return () => (
    <Button onClick={() => { presses.update((n) => n + 1); notes.save(`clock pressed ${presses.getUntracked()}`) }}>
      {`Clock ${presses.get()}`}
    </Button>
  )
})

register("clock.face", (ctx) => {
  const seconds = ctx.signal(0)
  ctx.createInterval(1000, () => seconds.update((n) => n + 1)).start()
  return () => <Text>{`The clock plugin has run ${seconds.get()} s`}</Text>
})
