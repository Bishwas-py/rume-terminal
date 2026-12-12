#!/bin/sh
# Real macOS VMs for trying Rume, one per simulated Mac, built with Tart.
#   vm.sh build [env ...]   clone the base image, copy the env's home and Rume.app in over SSH
#   vm.sh open <env>        boot it with a window and start Rume inside, like a separate Mac
#   vm.sh list              show the VMs
# Payloads come from: SIM_AS=/Users/admin python3 -I scripts/sim/make.py ~/rume-vm-payload
# The base image's login is admin/admin. macOS allows two VMs running at once.
set -e
TART="${TART:-$HOME/.local/tart-2.43.0/tart.app/Contents/MacOS/tart}"
BASE="${BASE:-ghcr.io/cirruslabs/macos-tahoe-vanilla:latest}"
PAYLOAD="${PAYLOAD:-$HOME/rume-vm-payload}"
APP="/Applications/Rume Terminal.app"
ASK="$HOME/.local/rume-vm/askpass.sh"

mkdir -p "$(dirname "$ASK")"
[ -x "$ASK" ] || { printf '#!/bin/sh\necho admin\n' > "$ASK"; chmod 700 "$ASK"; }
export SSH_ASKPASS="$ASK" SSH_ASKPASS_REQUIRE=force

vm_ssh() {
  ip="$1"; shift
  ssh -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o LogLevel=ERROR "admin@$ip" "$@"
}

boot() {
  vm="$1"; shift
  "$TART" run "$vm" "$@" >/dev/null 2>&1 &
  for _ in $(seq 1 90); do
    ip=$("$TART" ip "$vm" 2>/dev/null) && nc -z -G 1 "$ip" 22 2>/dev/null && { sleep 5; echo "$ip"; return 0; }
    sleep 2
  done
  echo "$vm did not come up" >&2; return 1
}

build() {
  env="$1"; vm="rume-$env"
  [ -d "$PAYLOAD/$env" ] || { echo "no payload for $env"; return 1; }
  "$TART" delete "$vm" >/dev/null 2>&1 || true
  "$TART" clone "$BASE" "$vm"
  ip=$(boot "$vm" --no-graphics)
  tar czf - -C "$PAYLOAD/$env" . | vm_ssh "$ip" 'tar xzf - -C /Users/admin'
  tar czf - -C "$(dirname "$APP")" "$(basename "$APP")" | vm_ssh "$ip" "tar xzf - -C /Applications && sync"
  "$TART" stop "$vm" >/dev/null
  echo "built $vm"
}

case "$1" in
  build) shift; for env in ${@:-$(ls "$PAYLOAD" | grep -v '^_')}; do build "$env"; done ;;
  open)
    ip=$(boot "rume-$2")
    vm_ssh "$ip" "open -a '$APP'" < /dev/null
    echo "rume-$2 is open at $ip" ;;
  list) "$TART" list | grep -v '^OCI' ;;
  *) sed -n '2,7p' "$0" ;;
esac
