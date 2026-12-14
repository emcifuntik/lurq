import { Text } from "lurq"

const who: string = "JavaScript"

export function Hello() {
  console.log("Hello is rendered")
  return <Text>Hello from {who}</Text>
}
