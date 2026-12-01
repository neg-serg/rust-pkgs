##
# Package: hypr-win-list
# Purpose: List Hyprland windows in a vicinae dmenu picker and focus the chosen
#   one — one line per window, `<glyph> <title> (<workspace>) — <address>`,
#   with special workspaces, unmapped windows and the focused window hidden.
#
# Rust, no crates: `hyprctl` and `vicinae` are shelled out to and the JSON is
#   read in-crate. Both binaries land on PATH through the wrapper, because the
#   tool is started from a Hyprland key binding, where the environment is
#   minimal.
#
# `withRuntimePath = false` exists for the fixture check: the picker logic only
#   needs the stubs on PATH, so `nix flake check` does not pull the compositor
#   and launcher closures. The argument is deliberately not called `wrap`:
#   `callPackage` fills every function argument whose name exists in the package
#   set, defaults included, and nixpkgs has a Go tool named `wrap` — the default
#   would never have been used.
{
  lib,
  rustPlatform,
  makeWrapper,
  hyprland,
  vicinae,
  withRuntimePath ? true,
}:

rustPlatform.buildRustPackage {
  pname = "hypr-win-list";
  version = (lib.importTOML ./Cargo.toml).package.version;

  src = ./.;

  cargoLock.lockFile = ./Cargo.lock;

  nativeBuildInputs = lib.optional withRuntimePath makeWrapper;

  postInstall = lib.optionalString withRuntimePath ''
    wrapProgram $out/bin/hypr-win-list \
      --prefix PATH : ${
        lib.makeBinPath [
          hyprland
          vicinae
        ]
      }
  '';

  meta = {
    description = "Hyprland window picker for vicinae dmenu";
    homepage = "https://github.com/neg-serg/hypr-win-list";
    license = lib.licenses.mit;
    mainProgram = "hypr-win-list";
    platforms = lib.platforms.linux;
  };
}
