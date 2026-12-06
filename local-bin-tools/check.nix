{ pkgs, package }:

# dsh-worktree creates real git worktrees outside the checkout so parallel dsh
# sessions never fight over the working copy. The script pins the contract: the
# main checkout's status stays clean, each tree gets its own branch, collisions
# and names fail loudly, a dirty tree needs --force, --copy and the post-create
# hook work, and --open falls back instead of guessing.
#
# The harness (`lib/check-lib.sh`) is staged next to the script as `lib.sh`,
# the name the script sources; a single-file store copy would lose it.
pkgs.runCommand "local-bin-tools-dsh-worktree" {
  nativeBuildInputs = [ pkgs.git ];
} ''
  export HOME="$TMPDIR/home"
  mkdir -p "$HOME" "$TMPDIR/src"
  cp ${./check-dsh-worktree.sh} "$TMPDIR/src/check-dsh-worktree.sh"
  cp ${../lib/check-lib.sh} "$TMPDIR/src/lib.sh"
  bash "$TMPDIR/src/check-dsh-worktree.sh" ${package}/bin/dsh-worktree
  touch "$out"
''
