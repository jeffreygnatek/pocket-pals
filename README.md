# Pocket Pals 0.2

A small offline desktop companion. Choose Maple or Sesame the cat, or Clover the rabbit. One pet appears at a time. Your selection and position reset when you quit.

![Maple, Clover and Sesame](docs/characters.png)

[Build from source](#build-from-source) · [Project layout](#project-layout) · [Roadmap](ROADMAP.md)

## Linux

The Linux release packages target **x86-64** and require GTK 3.22 or newer and glibc 2.34 or newer. They were built on Debian 12. No root access is needed for the archive.

**Portable build** — Extract the archive, open the resulting folder and run `./pocket-pals`. Keep the adjacent `pets` folder if you plan to customize the profiles.

**Debian or Ubuntu** — Open the .deb in your package installer, or run the following command from the download directory. Then open Pocket Pals from the application launcher.

```sh
sudo apt install ./pocket-pals_0.2.0_amd64.deb
```

**Controls** — Click for a hop. Drag the pet to reposition it. Right-click its body for the pet picker, nap, wake, return and quit actions. A sleeping pet stops scheduling frames. Clicking it wakes it up. Empty space around the body lets clicks through.

| Session | Behavior |
| --- | --- |
| X11 | The pet requests a floating, always-on-top window. A compositor gives the smoothest edges. |
| Wayland with layer shell | Install the GTK 3 layer-shell runtime, e.g. `libgtk-layer-shell0` on Debian. The overlay anchors to the bottom right and moves using margins. Tested on Sway. |
| Wayland without layer shell, including stock GNOME | A regular undecorated window opens. Your desktop controls its position and stacking. Return to corner is unavailable. |

On a desktop with XWayland you can try `GDK_BACKEND=x11 ./pocket-pals`. To try the ordinary Wayland window even when layer shell is available, use `POCKET_PALS_WINDOWED=1 ./pocket-pals`. Use `POCKET_PALS_SOFTWARE=1 ./pocket-pals` to skip Vulkan. The app also chooses software rendering if no suitable adapter is found. If you installed the .deb, use `pocket-pals` in place of `./pocket-pals`.

## macOS and Windows

The locally signed Apple silicon build targets macOS 13 or later. Open **Pocket Pals.app**. Its menu lives under the paw icon in the menu bar and on right-click. It uses mouse movement events for hit testing around the pet and does not save or transmit those positions. Quit a previous version before starting a new one.

The Windows x64 build is an unsigned experimental cross-build. Extract its folder and run **pocket-pals.exe**. The same right-click controls apply. It has been compiled and its library imports checked, but has not been run on Windows.

## Customize

For a portable Linux or Windows build, duplicate a file in `pets/` beside the executable. Give the file a unique name, change the displayed name, choose `cat` or `bunny`, and use six-digit #RRGGBB colors. Restart to reload. Valid files are sorted by filename. If no profiles are available the three built-in ones remain usable. For macOS or the .deb, change the source profiles and repackage. Avoid editing a signed app bundle.

New silhouettes require a mesh in `src/core/model.rs`. Reuse the shared head, eye, body, feet and tail groups. Adjust the approximate Mac hit areas if proportions change. Arbitrary model imports, walking and detailed fur are future work.

## Build from source

Use a recent stable Rust toolchain with Cargo. The tested version was Rust 1.99.1. On Linux, install the C compiler, pkg-config and GTK 3 development files. On Debian these are `build-essential pkg-config libgtk-3-dev`. On Mac, install Xcode command line tools. On Windows, use the Visual Studio C++ build tools with the Rust MSVC toolchain or a matching MinGW toolchain.

```sh
cargo test --locked --release
cargo run --locked --release -- --preview Friends.png
cargo build --locked --release
cargo run --locked --release
```

On Linux, `./package-linux.sh` produces the archive in `dist/` and a .deb if dpkg is available. On Mac, run `./package.sh` to produce a locally signed app. For folders that add Finder metadata, pass a local staging path such as `./package.sh "$(mktemp -d)/Pocket Pals.app"`. On Windows, copy the release executable and the pets folder into the same directory.

## Project layout

- `src/core/` contains the shared model generation, pose controls and animation clock.
- `src/renderer/` contains the wgpu pipeline, WGSL shader and CPU rasterizer. Metal draws directly into the Mac panel. On Linux and Windows the renderer copies a small premultiplied BGRA image to the native panel on each animated frame.
- `src/platforms/` contains the Rust interface, AppKit, GTK and Win32 window implementations. The build script compiles only the selected platform.
- `pets/` contains the character profiles.

The Linux interaction checks used virtual X11 and Sway sessions, Mesa software Vulkan and the built-in CPU path. Real GPU performance, battery use and other desktop environments remain unmeasured.
