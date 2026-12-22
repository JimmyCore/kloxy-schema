export type ContractVersion = 1;
export type EnsurePlantInput = {
  key: string;
  label: string;
  source: {
    confirmed: boolean;
    input: string;
    version: string;
  };
  type: "mixedHeating";
};
export type EnsurePlantResult = {
  plant: string;
  project: string;
  revision: string;
};
export type EnsurePlantError = {
  code: "invalidInput";
} | {
  code: "incompatibleVersion";
} | {
  code: "wrongProject";
} | {
  code: "staleRevision";
} | {
  code: "protectedEdit";
};
export type EnsurePumpInput = {
  connection: "wired";
  group: {
    plant: string;
    project: string;
    revision: string;
  };
  key: string;
  power: {
    state: "unknown";
  } | {
    state: "known";
    unit: "W";
    value: number;
  } | {
    reason: string;
    state: "excluded";
  } | {
    sources: [{
      confirmed: boolean;
      input: string;
      version: string;
    }, {
      confirmed: boolean;
      input: string;
      version: string;
    }];
    state: "conflicting";
  };
  source: {
    confirmed: boolean;
    input: string;
    version: string;
  };
};
export type EnsurePumpResult = {
  group: {
    plant: string;
    project: string;
    revision: string;
  };
  pump: string;
};
export type EnsurePumpError = {
  code: "invalidInput";
} | {
  code: "incompatibleVersion";
} | {
  code: "wrongProject";
} | {
  code: "staleRevision";
} | {
  code: "protectedEdit";
};
export interface HeatingApi {
  inputs: { require(input: string, options: { version: string }): EnsurePlantInput["source"] }
  plant: {
    ensure(request: EnsurePlantInput): {
      ref: EnsurePlantResult
      pump(request: Omit<EnsurePumpInput, "group">): { ref: EnsurePumpResult }
    }
  }
}
