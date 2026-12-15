import { Card, Row, Text, registry } from "lurq"

// The app's toolbar: every button a plugin added to the extension point, in the order they came.
export function Toolbar() {
  return () => {
    const buttons = registry.list("toolbar.button")
    return (
      <Card title="Toolbar" description={`${buttons.length} buttons from plugins`} width={420}>
        <Row spacing={8}>
          {buttons.length === 0 ? <Text>No plugin added a button</Text> : buttons.map((Button, index) => <Button key={index} />)}
        </Row>
      </Card>
    )
  }
}
