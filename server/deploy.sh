#!/usr/bin/env bash
# Builds gym-server here and (re)starts it on a Linux server. Run it after every change in core/, before the apps get
# the same change. The data there, ~/.local/share/gym, is left alone.
#   bash server/deploy.sh user@server 100.1.2.3
# The address is the one the server listens on, best one in a VPN: the sync itself is not encrypted.
# Look at it: ssh user@server journalctl --user -u gym -e
set -euo pipefail
cd "$(dirname "$0")/.."
server=${1:?Use: server/deploy.sh user@server ADDRESS} address=${2:?Use: server/deploy.sh user@server ADDRESS}
target=x86_64-unknown-linux-musl
rustup target add "$target"
# One file that needs nothing installed there.
CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_LINKER=rust-lld cargo build --release -p gym-core --bin gym-server --target "$target"
tar -cf - -C "target/$target/release" gym-server -C "$PWD/server" gym.service | ssh -o ConnectTimeout=15 "$server" "address=$(printf %q "$address")"'
set -e
mkdir -p ~/.local/bin ~/.config/systemd/user
new=$(mktemp -d ~/.local/bin/.gym-new.XXXXXX)
trap "rm -rf $new" EXIT
tar -xf - -C "$new"
chmod 755 "$new/gym-server"
sed "s/ADDRESS/$address/; s/\r$//" "$new/gym.service" > ~/.config/systemd/user/gym.service
mv "$new/gym-server" ~/.local/bin/gym-server
[ "$(loginctl show-user "$USER" -p Linger --value)" = yes ] || loginctl enable-linger
systemctl --user daemon-reload
systemctl --user enable -q gym
systemctl --user restart gym
for i in $(seq 15); do ss -ltn | grep -q "$address:47822 " && break; sleep 1; done
ss -ltn | grep "$address:47822 " || { journalctl --user -u gym -n 20 --no-pager; exit 1; }
systemctl --user --no-pager status gym | head -12
journalctl --user -u gym --no-pager -o cat | grep "code to pair" | tail -1
'
