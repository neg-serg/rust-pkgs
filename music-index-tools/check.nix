{ pkgs, package }:

# Both self-checks use the deterministic SHAKE-128 stub embedder: no torch,
# model, venv or music library is needed for the scan/cache/npy/ranking pipeline.
pkgs.runCommand "music-index-tools-selftest" { } ''
  ${package}/bin/music-index --selftest
  ${package}/bin/music-similar --selftest
  touch "$out"
''
