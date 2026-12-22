# Macros in Sync Agent Guidelines

Follow the workspace rules in `../AGENTS.md` and the project contract in [`docs/DEVELOPER_INSTRUCTIONS.md`](docs/DEVELOPER_INSTRUCTIONS.md).

## Build, install, and runtime boundary

Build, package, install, launch, release, and runtime operations are externally managed by default. User authorization for one named operation does not authorize adjacent operations. Keep work to source, configuration, and documentation unless the user explicitly authorizes a specific external operation. Do not add a local build/install script or imply that documentation commands authorize a build.

## Documentation invariants

- Update the README and the relevant specification whenever behavior, platform support, persistence, permissions, macro data, or UI changes.
- Keep planned work clearly labeled. Never describe a UI placeholder or schema field as an implemented function.
- Preserve user macro files on parse, migration, and sync errors; report actionable errors and avoid silent overwrite.
- Keep imported macro actions inspectable and do not add arbitrary shell execution as a default action.
- Keep macOS and Windows user-visible behavior aligned, and document unavoidable differences in the respective platform specs.
- Use `docs/STANDARDS.md` for shared engineering and design invariants.
