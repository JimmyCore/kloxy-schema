export interface HeatingApi {
  drawMixed(request: { title: string; feedback: "independentContact"; input: "E0" }): { ready: boolean; missing: string[] }
  context: { query(request: ContextQuery): ProjectContext }
  inputs: { require(input: string, options: { version: string }): EnsurePlantInput["source"] }
  plant: {
    ensure(request: EnsurePlantInput): {
      ref: EnsurePlantResult
      assembly(request: Omit<EnsurePumpInput, "group">): { ref: EnsurePumpResult; plan: ProjectContext }
      pump(request: Omit<EnsurePumpInput, "group">): { ref: EnsurePumpResult }
    }
  }
}
