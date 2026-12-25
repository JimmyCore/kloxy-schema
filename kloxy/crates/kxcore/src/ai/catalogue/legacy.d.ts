type KloxyArticle = { id: string; origin: 'katalog' | 'artikeldaten'; maker: string; typ: string; article_no: string; name: string; group: string; price: number | null; price_date: string; supplier: string; etim: string; note: string; status: string; aggregate: string }
type KloxySymbol = {
  id: string; name: string; kind: string; device: boolean; pins: number; group: string; own: boolean
  library?: string; family?: string; variants?: { id: string; variant: string }[]
  meaning?: { device_class: string; title: string; role: string; view: string }
}
type KloxyEquipment = {
  version: 1; plant: string; aggregate: string; candidates: string[]; gaps: string[]; pages: number[]
  points: { id: string; key: string; io: string; signal: string; address: string; bus: string | null; channels: { station: number; slot: number; module: string; channel: string; terminals: string[] }[] }[]
  details: { kind: "port" | "pin"; page: number; pin: number; name: string; placement: number; connected: boolean; peers: number[] }[]
  next: string | null; truncated: boolean
}
type KloxyPlanning = KloxyAnswer<{
  id: string
  item: { kind: string; name: string; parent: string | null; quantity: number | null; fields: Record<string, KloxyRecord> }
  questions: { id: string; affected: string[]; blocker: boolean; key: string | null; source: KloxyRecord }[]
}> & { planning_revision: string; total: number; blockers: number; base: string; token: string | null }
type KloxyEstimate = { groups: number; equipment: Record<string, number>; points: number; minutes: number | null; cost_cents: number | null }
type KloxyRooms = {
  assigned: number; rooms: string[]; excluded: string[]; zones: Record<string, string[]>; missing: string[]
  individual: KloxyEstimate; shared: KloxyEstimate | null; question: string
}
type KloxyAdviceDecision = {
  key: string; kind: string; object: string; action: string; affected: string[]; targets: string[]; deferred: boolean; evidence: KloxyRecord
}
type KloxyAdvice = {
  revision: string; state: "incomplete" | "resolve" | "assess" | "deferred"; available: string[]; verified: false
  next: KloxyAdviceDecision | null; pending?: KloxyAdviceDecision[]; delegated?: string | null
  outputs?: KloxyRecord; screening?: KloxyRecord | null; preflight?: KloxyRecord | null
}
type KloxySelection = {
  matches: { purpose: string; source: KloxyRecord; reviewed_by: string; article: string; alternatives: string[]; unchecked: string[] }[]
  method: string; issue: string | null; safety_approved: false; unchecked: string; generated_article?: string; generation_gap?: string
}
type KloxyCapacity = { profile: KloxyRecord; wired: KloxyRecord; bus: KloxyRecord; provisional: true }
type KloxyCircuit = {
  placement: number; page: number; element: number; tag: string; symbol: string
  local_endpoints: Record<string, { page: number; tag: string; symbol: string; pin: string; placement: number }[]>
}
type KloxyPointExample = {
  source: string; revision: string; key?: string; signal?: string; io?: string; blocked: string[]; impact: KloxyRecord
}
