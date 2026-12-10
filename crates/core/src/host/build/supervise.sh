# One build's run on a POSIX host, from the folder it is built in:
#   $1 the folder, $2 the commit to check out, $3 where under it the command
#   runs ("" for the folder), $4 the file to touch before it ("" for none),
#   $5 the KiB the disk keeps free, $6 "1" when the host is unprotected,
#   $7 the command, for the login shell.
# Holds the folder against another run of it on this host, takes one of the
# host's build slots, checks the disk again, checks out,
# prints the mark, runs the command in a session of its own, and watches it:
# under the reserve, or with its ssh gone, the command's group is stopped.
# The slot goes only once the group is gone. Exit: the command's code, or
# 5 (no flock), 6 (under the reserve; stderr the KiB free) before the mark.
r=$1 sha=$2 within=$3 mark=$4 reserve=$5 unprotected=$6 cmd=$7
pidf="$r/.git/onehand-route-pid"
slots="$r/../../.slots"
ppid0=$PPID

free_kib() { df -Pk "$r" 2>/dev/null | awk 'NR == 2 { print $4 }'; }
# Whether the shell that started this one is gone, read from /proc so no
# `ps` is needed ($$ is this shell's id in the watch too); without /proc,
# whether that shell still lives.
parent_gone() {
  if [ -r /proc/$$/stat ]; then
    read -r st </proc/$$/stat || return 1
    set -- ${st##*) }
    [ "$2" != "$ppid0" ]
  else
    ! kill -0 "$ppid0" 2>/dev/null
  fi
}

if command -v flock >/dev/null 2>&1; then
  mkdir -p "$slots" || exit 3
  said=
  # One run of a folder at a time: a run left behind by a lost connection
  # never checks out under, nor stops, the next.
  exec 6>>"$r/.git/onehand-run.lock" || exit 3
  until flock -n 6; do
    [ -n "$said" ] || { echo __ONEHAND_WAIT__; said=1; }
    parent_gone && exit 1
    sleep 1
  done
  exec 7>"$slots/admit"
  while :; do
    flock 7
    max=$(cat "$slots/max" 2>/dev/null)
    case $max in '' | *[!0-9]* | 0) max=1 ;; esac
    used=0 free= i=0
    while [ $i -lt 64 ]; do
      # On a descriptor, so no `true` need be on the PATH.
      if (flock -n 8) 8>>"$slots/$i" 2>/dev/null; then
        [ -n "$free" ] || free=$i
      else
        used=$((used + 1))
      fi
      i=$((i + 1))
    done
    if [ $used -lt "$max" ] && [ -n "$free" ]; then
      exec 9>"$slots/$free"
      if flock -n 9; then
        flock -u 7
        break
      fi
      exec 9>&-
    fi
    flock -u 7
    [ -n "$said" ] || { echo __ONEHAND_WAIT__; said=1; }
    parent_gone && exit 1
    sleep 1
  done
  exec 7>&-
  # Stopped while it waited: nothing is checked out or run.
  parent_gone && exit 1
elif [ "$unprotected" != 1 ]; then
  echo "no flock" >&2
  exit 5
fi

f=$(free_kib)
case $f in '' | *[!0-9]*) echo "df said nothing" >&2; exit 6 ;; esac
[ "$f" -ge "$reserve" ] || { echo "$f" >&2; exit 6; }

cd "$r" && rm -f "$pidf" && git checkout -q -f --detach "$sha" 6>&- 9>&- || exit 3
if [ -n "$mark" ]; then touch "$mark" || exit 3; fi
if [ -n "$within" ]; then cd "$within" || exit 3; fi
echo __ONEHAND_BUILD__

lsh=${SHELL:-/bin/sh}
set -- "$lsh" -lc "$cmd"
command -v ionice >/dev/null 2>&1 && set -- ionice -c 3 "$@"
command -v nice >/dev/null 2>&1 && set -- nice -n 10 "$@"

# What a stop ends: the group, as -<id>, or the command alone without setsid.
group() { cat "$pidf" 2>/dev/null; }
stop() {
  g=$(group)
  [ -n "$g" ] || return 0
  kill -TERM "$g" 2>/dev/null
  i=0
  while kill -0 "$g" 2>/dev/null && [ $i -lt 50 ]; do sleep 0.1; i=$((i + 1)); done
  kill -KILL "$g" 2>/dev/null
}

# The watch runs beside the command ($$ is still this shell's id in it); the
# command runs in the foreground, keeping its stdin and its signals.
watch() {
  tick=0
  while :; do
    sleep 1
    tick=$((tick + 1))
    if parent_gone; then stop; return; fi
    [ $tick -ge 5 ] || continue
    tick=0
    f=$(free_kib)
    case $f in '' | *[!0-9]*) f=0 ;; esac
    if [ "$f" -lt "$reserve" ]; then
      # Said first: the run kills this watch once the command is gone.
      echo "__ONEHAND_DISK__ $f"
      stop
      return
    fi
  done
}
watch 6>&- 9>&- </dev/null &
w=$!
if command -v setsid >/dev/null 2>&1; then
  # The subshell keeps setsid from being a group's leader, which it would
  # fork away from; the command's id is then its group's.
  (exec setsid sh -c 'echo "-$$" > "$1"; shift; exec "$@"' onehand "$pidf" "$@") 6>&- 9>&- 2>&1
  s=$?
else
  sh -c 'echo "$$" > "$1"; shift; exec "$@"' onehand "$pidf" "$@" 6>&- 9>&- 2>&1
  s=$?
fi
kill "$w" 2>/dev/null
wait "$w" 2>/dev/null
# What the command left running goes before the slot does.
g=$(group)
if [ -n "$g" ] && kill -0 "$g" 2>/dev/null; then stop; fi
rm -f "$pidf"
exit $s
