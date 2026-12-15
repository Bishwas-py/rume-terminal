# Shared by Rume's zsh and bash startup files. Reports status, folder, branch and dirty state before each prompt.

_rume_branch() {
  local d=$PWD g h
  while [ -n "$d" ]; do
    g=
    if [ -f "$d/.git/HEAD" ]; then g=$d/.git
    elif [ -f "$d/.git" ]; then
      read -r g < "$d/.git"; g=${g#gitdir: }
      case $g in /*|[A-Za-z]:*) ;; *) g=$d/$g ;; esac
    fi
    if [ -n "$g" ] && [ -f "$g/HEAD" ]; then
      read -r h < "$g/HEAD"
      case $h in ref:*) printf '%s\n' "${h#ref: refs/heads/}" ;; *) printf '%s\n' "${h:0:7}" ;; esac
      return
    fi
    [ "$d" = / ] && return
    d=${d%/*}; [ -z "$d" ] && d=/
  done
}

_rume_report() {
  local b d=
  b=$(_rume_branch)
  [ -n "$b" ] && [ -n "$RUME_GIT" ] && [ -n "$("$RUME_GIT" status --porcelain --untracked-files=no 2>/dev/null | head -1)" ] && d=dirty
  printf '\033]6973;%s;%s;%s;%s\007' "$1" "$(pwd -W 2>/dev/null || pwd)" "$b" "$d"
}

[ -n "$RUME_GONE" ] && printf '\033[90m%s is gone, so this opened in the nearest folder that still exists.\033[0m\n' "${RUME_GONE/#$HOME/~}"
unset RUME_GONE
