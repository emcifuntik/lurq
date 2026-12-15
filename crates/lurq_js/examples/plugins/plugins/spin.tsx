import { Button, register } from "lurq"

// A plugin that hangs when pressed: its time limit stops the call, and the app unloads it.
register("toolbar.button", () => (
  <Button variant="danger" onClick={() => { for (;;) {} }}>Spin forever</Button>
))
