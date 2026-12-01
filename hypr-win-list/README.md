# hypr-win-list

Hyprland window picker for [vicinae](https://github.com/vicinaehq/vicinae)'s dmenu mode. One line per
eligible window, the picker returns the chosen one, the compositor focuses it:

```
<glyph> <title> (<workspace>) — <address>
```

The address suffix is what the tool parses back after the picker returns, so the line has to keep the
` — ` separator: the title is trimmed to 36 characters, the workspace label to 16 and the class (shown
only for untitled windows) to 18. Windows are hidden when they are unmapped, on a special workspace
(scratchpads), or already focused, and a title containing control characters is dropped instead of
being offered. The glyph comes from the window class (`kitty`, `mpv`, `zathura`, `steam`, `obs`,
`swayimg`, …) with a generic fallback.

Rust, no crates: `hyprctl` and `vicinae` are shelled out to and the JSON the compositor emits is read
by an in-crate parser. Both binaries land on `PATH` through the package wrapper, because the tool is
started from a Hyprland key binding, where the environment is minimal.

## Usage

```console
$ hypr-win-list
```

No arguments, no options: the tool either focuses a window or does nothing (exit status 0 either way,
so a cancelled picker is not an error). Bind it in Hyprland, e.g.

```lua
hl.bind("SUPER", "TAB", hl.dsp.exec_cmd("hypr-win-list"))
```

Environment:

| variable                 | meaning                                                        |
| ------------------------ | -------------------------------------------------------------- |
| `HYPR_WIN_LIST_HYPRCTL`  | `hyprctl` to use instead of the one on `PATH`                   |
| `HYPR_WIN_LIST_VICINAE`  | `vicinae` to use instead of the one on `PATH`                   |
| `HYPR_WIN_LIST_DEBUG`    | non-empty: log the built entries and the picker count to stderr |

## Install

```console
$ nix run github:neg-serg/rust-pkgs#hypr-win-list
$ nix profile install github:neg-serg/rust-pkgs#hypr-win-list
```

As a NixOS/user-config flake input, where the host supplies its own `hyprland` and `vicinae` (the
wrapper only carries their `bin` directories, so a patched launcher wins over nixpkgs' copy):

```nix
inputs.rust-pkgs.url = "github:neg-serg/rust-pkgs";
inputs.rust-pkgs.inputs.nixpkgs.follows = "nixpkgs";

# in an overlay
hypr-win-list = final.callPackage (inputs.rust-pkgs + "/hypr-win-list/package.nix") {
  inherit (final) hyprland vicinae;
};
```

## Checks

From the `rust-pkgs` repository root:

```console
$ nix flake check -L
```

The `hypr-win-list-picker` check runs the binary against a stub `hyprctl` (three fixture documents
under `tests/fixtures/`) and a stub `vicinae` that answers with a chosen line, then asserts the
offered lines and the dispatched focus call — no Hyprland session needed. CI also builds `.#all`
and runs per-crate `cargo fmt --check` and `cargo clippy`.

## License

MIT — see [LICENSE](LICENSE).
