# Kloxy schematic editor

**[Start with the schematic blueprint](docs/reference/architecture.md)** for the component map,
work packages, dependencies and integration order.

Kloxy combines manual electrical drawing and AI-assisted engineering for building automation. A Kloxy
schematic (`.kxs`) works alone or in a project (`.kxp`). EWF remains the supported MacSchema adapter.
[Create a blank KXS schematic or start from a native template](docs/reference/architecture.md#creating-a-schematic).

| Looking for | Read |
|---|---|
| Open work and ownership | [All current plans and stages](docs/STATUS.md) and [work packages](docs/reference/architecture.md#work-packages) |
| How the parts work together | [H01 acceptance scenario](docs/reference/schematic-integration.md) |
| Build and test | [Desktop instructions](kloxy/README.md) and [testing guide](docs/guides/testing.md) |
| Decisions and reference material | [Documentation index](docs/README.md) |
| Longer-term product direction | [Kloxy Studio](docs/reference/studio.md) |

## Repository

| Path | Contents |
|---|---|
| `kloxy/` | Rust crates, desktop app and project tools |
| `docs/` | Plans, decisions, technical reference, guides and measurements |
| `vendor/ewf/downloads/` | Local MacSchema downloads |
| `vendor/ewf/referenz/MacSchema_Data/` | Symbol libraries, article data and forms |
| `vendor/ewf/referenz/MacSchema_Package/` | Installer, sample schematic and macros |

## Compatibility follow-up

- Extend coverage with anonymised real projects and check saved copies in MacSchema on a Mac.
- Clarify permissions, documentation and format stability with Straumann Software.
