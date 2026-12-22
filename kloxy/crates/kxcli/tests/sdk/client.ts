import type { ContractVersion, EnsurePlantInput, EnsurePumpInput, EnsurePumpResult, HeatingApi } from "./engineering"

export function author(kx: HeatingApi) {
  const source = kx.inputs.require("heating", { version: "1" })
  const group = kx.plant.ensure({
    key: "heating/main", label: "H01", type: "mixedHeating", source
  })
  const pump = group.pump({
    key: "circulation", connection: "wired", power: { state: "unknown" }, source
  })
  return pump;
}

export function client(api: HeatingApi, input: EnsurePlantInput, request: EnsurePumpInput): EnsurePumpResult {
  const v: ContractVersion = 1
  const group = api.plant.ensure(input)
  const result = group.pump({ ...request, power: { state: "known", value: 120, unit: "W" } })
  // @ts-expect-error incompatible contract
  const major: typeof v = 2
  void major
  // @ts-expect-error host paths must not enter evidence
  api.plant.ensure({ ...input, source: { ...input.source, path: "private" } })
  // @ts-expect-error incompatible dimension
  group.pump({ ...request, power: { state: "known", value: 120, unit: "V" } })
  // @ts-expect-error the proposed power is never null
  group.pump({ ...request, power: null })
  // @ts-expect-error a conflict requires two sources
  group.pump({ ...request, power: { state: "conflicting", sources: [input.source] } })
  // @ts-expect-error a pump is not a plant
  const wrong: EnsurePumpInput = { ...request, group: result.ref }
  void wrong
  // @ts-expect-error no generic command dispatch in this capability
  api.run_command({ id: "file.save" })
  const pin: KloxyPin = { at: "1", tag: "PU001", pin: "R", page: 103, role: "feedback" }
  void pin
  // @ts-expect-error legacy pin identifiers are strings
  const badPin: KloxyPin = { at: "1", tag: "PU001", pin: 0, page: 103, role: "feedback" }
  void badPin
  return result.ref
}

export function legacy() {
  const pages: number[] = kx.list_pages().map(page => page.page)
  const symbols: KloxySymbol[] | { results: {query: string; hits: KloxySymbol[]}[] } = kx.search_symbols({ query: "pump" })
  // @ts-expect-error scripts cannot invoke other scripts
  kx.run_script({ code: "return 1" })
  return { pages, symbols }
}
