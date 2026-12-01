
# LazyRixa

**Your desktop. Your rules.**

LazyRixa is an open-source Linux desktop customization platform designed to make creating, editing, importing, and sharing desktop rice configurations easier.

The project combines a native desktop application with a modular backend, aiming to provide both visual editing tools and direct access to configuration files.

## Project Status

**Version:** 0.1.0-alpha1

**Status:** Experimental Alpha

**Initial platform:** Linux / Hyprland

LazyRixa is currently under active development.

The first alpha focuses on local project management and editing Hyprland configuration files. The planned visual editor, component ecosystem, and community hub are not yet available.

## Current Features

- Create and manage local rice projects
- Import the current Hyprland configuration into a project
- Browse and reopen saved projects
- Read and edit supported configuration files
- Save changes with revision conflict protection
- Export isolated snapshots of rice projects
- Detect the active Hyprland environment
- Communicate between Core and Studio using local IPC
- Launch Core and Studio through a unified launcher
- Install locally through an Arch Linux package

LazyRixa works on project copies and does not directly overwrite the active Hyprland configuration during these workflows.

## Technology Stack

| Component | Technology |
|-----------|------------|
| LazyRixa Core | Rust |
| LazyRixa Studio | C++20 |
| User Interface | Qt 6 / QML |
| Communication | Unix domain sockets |
| IPC Format | JSON with length-prefixed framing |
| Build System | Cargo, CMake, Ninja |
| Initial Desktop Target | Hyprland |

## Architecture

LazyRixa is divided into two primary applications.

### LazyRixa Core

The Rust backend manages:

- IPC requests and responses
- Environment detection
- Project creation and discovery
- Configuration file access
- Import and export operations
- File validation and revision protection

### LazyRixa Studio

The C++ and QML frontend provides:

- Project creation and import dialogs
- Saved project navigation
- Configuration file editing
- Save and export controls
- System information
- Interface themes

Studio communicates with Core through a local Unix domain socket.

## Supported Configuration Files

The initial Hyprland adapter supports:

- `hyprland.lua`
- `hyprland.conf`

Support is currently limited to selected primary configuration files. Imported Lua modules, scripts, assets, and other external dependencies are not automatically collected.

## Development Setup

The project has been developed and tested on Arch Linux with Hyprland.

Install the development dependencies:

```bash
sudo pacman -S --needed \
    base-devel \
    rust \
    cmake \
    ninja \
    qt6-base \
    qt6-declarative \
    qt6-wayland \
    python
```

### Build the Core

```bash
cargo build --manifest-path core/Cargo.toml --release
```

### Build Studio

```bash
cmake -S studio \
    -B studio/build-release \
    -G Ninja \
    -DCMAKE_BUILD_TYPE=Release

cmake --build studio/build-release
```

### Run from the Repository

```bash
./scripts/lazyrixa
```

The launcher starts Core when necessary and opens Studio.

### Run Tests

```bash
cargo fmt --manifest-path core/Cargo.toml --check

cargo clippy --manifest-path core/Cargo.toml --all-targets

cargo test --manifest-path core/Cargo.toml
```

## Arch Linux Packaging

An experimental Arch Linux PKGBUILD is available at:

`packaging/arch/PKGBUILD`

The PKGBUILD expects a source archive named:

`lazyrixa-0.1.0.alpha1.tar.gz`

The source archive must contain the project inside a directory named:

`lazyrixa-0.1.0.alpha1/`

Place the source archive and PKGBUILD in the same packaging directory and set the SHA-256 checksum of the archive in the PKGBUILD before running:

```bash
makepkg -si
```

When installed, LazyRixa can be launched using:

```bash
lazyrixa
```

It also provides a desktop entry for application launchers.

## Local Data

Projects are stored under:

`$XDG_DATA_HOME/lazyrixa/projects/`

If `XDG_DATA_HOME` is not set, the default is:

`~/.local/share/lazyrixa/projects/`

Exported snapshots are stored under the corresponding `lazyrixa/exports/` directory.

Core uses a local IPC socket under:

`$XDG_RUNTIME_DIR/lazyrixa/core.sock`

## Known Limitations

- This is experimental software.
- Hyprland is the only initially supported compositor.
- Importing external rice directories is not yet implemented.
- Import and export do not automatically include all external configuration dependencies.
- The visual drag-and-drop editor is not implemented.
- Live desktop previews and automatic application of configurations are not implemented.
- Advanced Lua parsing and validation are not implemented.
- Filesystem and IPC hardening are ongoing.
- Concurrent modifications by external applications are not fully controlled.
- Installation and testing on other Linux distributions remain limited.

Users should maintain their own backups of important desktop configurations.

## Roadmap

Planned future capabilities include:

- Visual drag-and-drop desktop customization
- Component tree and property inspector
- Code and visual editor integration
- Reusable rice components
- Isolated preview environments
- Controlled live preview and rollback
- Additional compositor adapters
- Plugin support
- LazyRixa Hub for sharing themes and components

These capabilities are planned and are not part of the current alpha unless explicitly marked as implemented.

## License

LazyRixa Core and LazyRixa Studio are licensed under the **GNU General Public License v3.0 or later (GPL-3.0-or-later)**.

See [LICENSE](LICENSE) and [LICENSE-NOTICE](LICENSE-NOTICE).

Rice projects, themes, and plugins created using LazyRixa may use independent licenses, subject to their own dependencies and included content.

## Contributing

LazyRixa is an evolving open-source project.

Contributions, bug reports, documentation improvements, and ideas are welcome.

Before submitting code, review the project license and the current architecture.
