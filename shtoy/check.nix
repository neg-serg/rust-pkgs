{ pkgs, package }:

# Run against a stub esshader. The caller supplies withViewer = false, so the
# real viewer is not needed for cache listing, rewriting, GLES2 selection,
# channel diagnostics, stdin handling or the invalid --save inputs.
pkgs.runCommand "shtoy-check" { nativeBuildInputs = [ pkgs.gnugrep ]; } ''
  set -eu
  export HOME=$PWD/home
  export XDG_CACHE_HOME=$HOME/.cache
  export XDG_CONFIG_HOME=$HOME/.config
  export TMPDIR=$PWD/tmp
  mkdir -p "$XDG_CACHE_HOME/shtoy" "$XDG_CONFIG_HOME/shtoy/shaders" "$TMPDIR"

  cp -r ${./tests/stubs} stubs
  chmod +x stubs/esshader
  export PATH=$PWD/stubs:$PATH

  shtoy=${package}/bin/shtoy

  # Cached ids come first, then shipped ids the cache does not shadow. Hidden
  # names and non-.frag files are skipped.
  for id in alpha beta; do
    cp ${./tests/fixtures/rewrite.frag} "$XDG_CACHE_HOME/shtoy/$id.frag"
  done
  cp ${./tests/fixtures/rewrite.frag} "$XDG_CACHE_HOME/shtoy/.hidden.frag"
  printf 'not a shader\n' > "$XDG_CACHE_HOME/shtoy/note.txt"
  cp ${./tests/fixtures/rewrite.frag} "$XDG_CONFIG_HOME/shtoy/shaders/alpha.frag"
  cp ${./tests/fixtures/rewrite.frag} "$XDG_CONFIG_HOME/shtoy/shaders/gamma.frag"

  $shtoy --list > list.txt
  printf 'alpha\nbeta\ngamma (shipped)\n' > expected-list.txt
  diff -u expected-list.txt list.txt

  # A source that needs rewriting: #! and #version go away, iFrame becomes a
  # define, and esshader receives a temp copy.
  export SHTOY_CHECK_ARGS=$PWD/args-rewrite.txt
  export SHTOY_CHECK_PREPARED=$PWD/prepared-rewrite.frag
  $shtoy ${./tests/fixtures/rewrite.frag} 2> stderr-rewrite.txt
  head -1 prepared-rewrite.frag | grep -Fx '#define iFrame int(iTime * 60.0)'
  grep -F 'void mainImage' prepared-rewrite.frag
  ! grep -F '#version' prepared-rewrite.frag
  ! grep -F '#!' prepared-rewrite.frag
  test "$(sed -n 1p args-rewrite.txt)" = '-f'
  test "$(sed -n 2p args-rewrite.txt)" = '-s'
  case "$(sed -n 3p args-rewrite.txt)" in
    "$TMPDIR"/shtoy-*.frag) ;;
    *) echo "unexpected shader path: $(sed -n 3p args-rewrite.txt)"; exit 1 ;;
  esac
  test "$(wc -l < args-rewrite.txt)" = 3

  # texture2D without texture(): select GLES2 and pass the source as-is.
  export SHTOY_CHECK_ARGS=$PWD/args-legacy.txt
  export SHTOY_CHECK_PREPARED=$PWD/prepared-legacy.frag
  $shtoy --channel 0 ${./tests/fixtures/legacy.frag} ${./tests/fixtures/legacy.frag} 2> stderr-legacy.txt
  grep -F 'GLES2/GLSL 100 requested by source (texture2D)' stderr-legacy.txt
  grep -F 'texture2D' prepared-legacy.frag
  ! grep -F '#define' prepared-legacy.frag
  test "$(sed -n 4p args-legacy.txt)" = '-l'
  test "$(sed -n 5p args-legacy.txt)" = '-0'
  test "$(sed -n 6p args-legacy.txt)" = '${./tests/fixtures/legacy.frag}'
  test "$(wc -l < args-legacy.txt)" = 6

  # iChannel1 is sampled without a binding: report only that channel.
  export SHTOY_CHECK_ARGS=$PWD/args-channels.txt
  export SHTOY_CHECK_PREPARED=$PWD/prepared-channels.frag
  $shtoy --channel 0 ${./tests/fixtures/legacy.frag} ${./tests/fixtures/channels.frag} 2> stderr-channels.txt
  grep -F 'samples iChannel1 with no texture bound' stderr-channels.txt
  ! grep -F 'iChannel0 with no texture bound' stderr-channels.txt

  # stdin is copied unchanged; --save rejects both a stream and a local file.
  printf 'void mainImage(out vec4 fragColor, in vec2 fragCoord) {\n  fragColor = vec4(1.0);\n}\n' > stdin.frag
  export SHTOY_CHECK_ARGS=$PWD/args-stdin.txt
  export SHTOY_CHECK_PREPARED=$PWD/prepared-stdin.frag
  $shtoy - < stdin.frag 2> stderr-stdin.txt
  diff -u stdin.frag prepared-stdin.frag

  if $shtoy --save - < stdin.frag 2> stderr-save-stdin.txt; then
    echo 'shtoy --save accepted a stream'
    exit 1
  fi
  grep -F -- '--save takes a Shadertoy id or URL, not a stream' stderr-save-stdin.txt

  if $shtoy --save ${./tests/fixtures/rewrite.frag} 2> stderr-save-file.txt; then
    echo 'shtoy --save accepted a file'
    exit 1
  fi
  grep -F -- '--import/--mirror/--save take a Shadertoy id or URL, not a file' stderr-save-file.txt

  touch "$out"
''
