export interface HeatingApi {
  inputs: { require(input: string, options: { version: string }): EnsurePlantInput["source"] }
  plant: {
    ensure(request: EnsurePlantInput): {
      ref: EnsurePlantResult
      pump(request: Omit<EnsurePumpInput, "group">): { ref: EnsurePumpResult }
    }
  }
}
