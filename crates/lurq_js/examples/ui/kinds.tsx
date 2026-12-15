// The design system's generic components from TSX, checked by tsc against lurq.d.ts: keys, a list of keys, nothing
// chosen, rows of a table and the functions of its columns.
import { Column, DateFieldOptional, ListboxMultiple, Table, Tabs, Text, type Ctx, type Signal } from "lurq"

type Fruit = { name: string; count: number }

export function Kinds(ctx: Ctx) {
  const tab: Signal<string> = ctx.signal("list")
  const picked = ctx.signal<(string | number)[]>(["pear"])
  const day = ctx.signal<string | null>(null)
  const rows: Fruit[] = [
    { name: "pear", count: 2 },
    { name: "fig", count: 5 },
  ]
  return () => (
    <Column spacing={12}>
      <Tabs value={tab} tabs={[{ value: "list", label: "List" }, { value: "table", label: "Table" }]} />
      {tab.get() === "list" ? (
        <ListboxMultiple values={picked} options={[{ value: "pear", label: "Pear" }, { value: 7, label: "Seven" }]} label="Fruit" />
      ) : (
        <Table
          label="Fruit"
          columns={[
            { id: "name", title: "Name", text: (row: Fruit) => row.name },
            { id: "count", title: "Count", cell: (row: Fruit) => <Text>{`${row.count}`}</Text>, sortKey: (row: Fruit) => row.count },
          ]}
          rows={rows}
        />
      )}
      <DateFieldOptional value={day} />
    </Column>
  )
}
