# Kloxy schematic editor

[Documentation](docs/README.md) · [Open work](docs/STATUS.md) · [Current iteration](docs/plans/checked-draft.md#next-iteration)

Kloxy combines manual electrical drawing and AI-assisted engineering for building automation. A Kloxy
schematic (`.kxs`) works alone or in a project (`.kxp`). EWF remains the supported MacSchema adapter.
[Create a blank KXS schematic or start from a native template](docs/reference/architecture.md#creating-a-schematic).

| Looking for | Read |
|---|---|
| Implementation | [Architecture](docs/reference/architecture.md) and [checks by step](docs/guides/schema-delivery.md) |
| How the parts work together | [H01 acceptance scenario](docs/reference/schematic-integration.md) |
| Build and test | [Desktop instructions](kloxy/README.md) and [testing guide](docs/guides/testing.md) |
| Automation | [Runnable SDK workflows](docs/reference/engineering-sdk.md#available-workflows) |
| Longer-term product direction | [Kloxy Studio](docs/reference/studio.md) |

## Repository

| Path | Contents |
|---|---|
| `kloxy/` | Rust crates, desktop app and project tools |
| `docs/` | Work plan, decisions, technical reference, guides and measurements |
| `vendor/ewf/downloads/` | Local MacSchema downloads |
| `vendor/ewf/referenz/MacSchema_Data/` | Symbol libraries, article data and forms |
| `vendor/ewf/referenz/MacSchema_Package/` | Installer, sample schematic and macros |

See [manual acceptance](docs/plans/checked-draft.md#manual-acceptance) for MacSchema compatibility checks.
Permissions, documentation and format stability still need clarification with Straumann Software.
