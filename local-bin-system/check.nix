{ pkgs, package }:

# dsh-statusline renders the session payload it reads on stdin into one line.
# The script pins the protocol subset (branch, the three dirty counts, context
# from ratio or tokens/max, turn), the segment selection through
# DSH_STATUSLINE_PARTS, the worktree naming and that a missing field degrades
# instead of printing an empty line.
#
# The harness (`lib/check-lib.sh`) is staged next to the script as `lib.sh`,
# the name the script sources.
pkgs.runCommand "local-bin-system-dsh-statusline" {
  nativeBuildInputs = [ pkgs.git ];
} ''
  export HOME="$TMPDIR/home"
  mkdir -p "$HOME" "$TMPDIR/src"
  cp ${./check-dsh-statusline.sh} "$TMPDIR/src/check-dsh-statusline.sh"
  cp ${../lib/check-lib.sh} "$TMPDIR/src/lib.sh"
  bash "$TMPDIR/src/check-dsh-statusline.sh" ${package}/bin/dsh-statusline
  touch "$out"
''
