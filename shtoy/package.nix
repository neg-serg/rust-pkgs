##
# Package: shtoy
# Purpose: Run Shadertoy-style shaders fullscreen in esshader — resolve a source
#   (a local file, stdin, a cached or shipped id, or a shadertoy.com URL),
#   prepare it for esshader and hand it to the viewer. The network modes
#   (`--import` through the Shadertoy API, `--mirror` through Sourcegraph) sit
#   behind an HTTP trait.
#
# `withViewer = false` exists for the fixture check: the CLI, the cache layout
#   and the preparation are exercised with a stub `esshader` on PATH, so
#   `nix flake check` does not pull the viewer closure. The argument is
#   deliberately not called `wrap`: `callPackage` fills every function argument
#   whose name exists in the package set, defaults included, and nixpkgs has a
#   Go tool named `wrap` — the default would never have been used.
{
  lib,
  rustPlatform,
  makeWrapper,
  esshader,
  withViewer ? true,
}:

rustPlatform.buildRustPackage {
  pname = "shtoy";
  version = (lib.importTOML ./Cargo.toml).package.version;

  src = ./.;

  cargoLock.lockFile = ./Cargo.lock;

  nativeBuildInputs = lib.optional withViewer makeWrapper;

  # shtoy locates the viewer with a plain PATH lookup (parity with the shell's
  # `command -v esshader`), so the wrapper supplies it and esshader stays out of
  # the system profile.
  postInstall = lib.optionalString withViewer ''
    wrapProgram $out/bin/shtoy --prefix PATH : ${lib.makeBinPath [ esshader ]}
  '';

  meta = {
    description = "Run Shadertoy shaders fullscreen in esshader";
    homepage = "https://github.com/neg-serg/shtoy";
    license = lib.licenses.mit;
    mainProgram = "shtoy";
    platforms = lib.platforms.linux;
  };
}
