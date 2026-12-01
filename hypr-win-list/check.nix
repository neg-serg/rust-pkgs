{ pkgs, package }:

# Exercise the picker without a compositor: stub hyprctl serves fixture documents,
# and stub vicinae selects a line. The caller supplies withRuntimePath = false so
# the real Hyprland and Vicinae closures stay out of this check.
pkgs.runCommand "hypr-win-list-check" { nativeBuildInputs = [ pkgs.gnugrep ]; } ''
  mkdir -p state
  cp -r ${./tests/stubs} stubs
  chmod +x stubs/*

  export HYPR_WIN_LIST_HYPRCTL=$PWD/stubs/hyprctl
  export HYPR_WIN_LIST_VICINAE=$PWD/stubs/vicinae
  export HYPR_WIN_LIST_CHECK_FIXTURES=${./tests/fixtures}
  export HYPR_WIN_LIST_CHECK_STATE=$PWD/state
  export HYPR_WIN_LIST_CHECK_PICK='Game (play)'

  ${package}/bin/hypr-win-list

  # Only two fixture windows are eligible. Special, unmapped, focused and
  # control-character windows must stay hidden.
  test "$(wc -l < state/prompt.log)" = 2
  grep -F 'Editor (dev) — 0xaaa' state/prompt.log
  grep -F 'Game (play) — 0xbbb' state/prompt.log
  ! grep -F 'Secret' state/prompt.log
  ! grep -F 'Unmapped' state/prompt.log
  ! grep -F 'Focused' state/prompt.log
  ! grep -F 'special' state/prompt.log
  ! grep -F '0xccc' state/prompt.log
  ! grep -F '0xddd' state/prompt.log
  ! grep -F '0xeee' state/prompt.log
  ! grep -F '0xfff' state/prompt.log

  # The selected line is split on the separator and dispatched by address.
  test "$(cat state/dispatch.log)" = 'dispatch hl.dsp.focus({window="address:0xbbb"})'
  touch "$out"
''
