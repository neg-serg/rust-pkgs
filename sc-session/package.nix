##
# Package: sc-session
# Purpose: SuperDirt session controller — engine start/stop/status, records the
#   output, monitors PipeWire. Rust CLI replacing the old shell recipes; the
#   editor scene itself is `sc-live`.
{ lib, rustPlatform }:

rustPlatform.buildRustPackage rec {
  pname = "sc-session";
  version = (lib.importTOML ./Cargo.toml).package.version;

  src = ./.;

  cargoLock.lockFile = ./Cargo.lock;

  meta = lib.mkMeta {
    description = "SuperDirt session controller — engine start/stop, recording, monitoring";
    longDescription = ''
      CLI for managing a SuperDirt live-coding session on NixOS: starts/stops
      the engine (sclang + scsynth) with the correct PipeWire-jack
      LD_LIBRARY_PATH, records the SuperCollider output into the private SC
      workspace, and monitors the PipeWire graph. The editor side is `sc-live`.
    '';
    homepage = "https://github.com/neg-serg/nixos-config";
    license = lib.licenses.mit;
    mainProgram = "sc-session";
  };
}
