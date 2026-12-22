const source = kx.inputs.require("heating", { version: "1" })
const group = kx.plant.ensure({
  key: "heating/main", label: "H01", type: "mixedHeating", source
})
const pump = group.pump({
  key: "circulation", connection: "wired", power: { state: "unknown" }, source
})
return pump;
