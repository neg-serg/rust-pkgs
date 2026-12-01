{ pkgs, package }:

# Audio-free coverage needs no microphone, MPD or speech backend: exercise the
# phrase table, intent parser and a dry run of the typed pipeline.
pkgs.runCommand "mpd-voice-cli" { } ''
  ${package}/bin/mpd-voice phrases > /dev/null
  ${package}/bin/mpd-voice parse 'next track' > /dev/null
  ${package}/bin/mpd-voice say --dry-run 'volume 40' > /dev/null
  touch "$out"
''
