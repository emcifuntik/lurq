import { Column, Row, Text, Rect } from "lurq"

const who: string = "JavaScript"

export function Hello() {
  console.log("Hello is rendered")
  return (
    <Column spacing={8} padding={12} background="#f1f5f9" cornerRadius={8}>
      <Text variant="title">Hello from {who}</Text>
      <Row spacing={8} alignItems="center">
        <Rect
          width={24}
          height={24}
          cornerRadius={4}
          background="#2563eb"
          cursor="pointer"
          hoveredStyle={{ background: "#1d4ed8" }}
          onClick={(event) => console.log(`clicked at ${event.x}, ${event.y}`)}
        />
        <Text>Click the square</Text>
      </Row>
    </Column>
  )
}
