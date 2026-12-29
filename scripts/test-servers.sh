#!/usr/bin/env bash
# Runs an SSH and an FTP server for the tests of the Rust core that need one, on Linux.
#
#   scripts/test-servers.sh start   starts both, and prints the variables that name them
#   scripts/test-servers.sh stop    stops both, and removes what they wrote
#
#   servers=$(scripts/test-servers.sh start) && cd src-tauri && env $servers cargo test
#
# They need no root and change nothing on the machine: both run as the current user, listen on
# 127.0.0.1 only, and keep their keys, their password and their files in a folder of their own.
#
# It needs openssh-server, proftpd-core, proftpd-mod-crypto and openssl.
set -euo pipefail

dir=${TMPDIR:-/tmp}/ramure-test-servers
address=127.0.0.1
ssh_port=2222
ftp_port=2121
me=$(id -un)

stop() {
  for name in sshd proftpd; do
    [ -f "$dir/$name.pid" ] && kill "$(cat "$dir/$name.pid")" 2>/dev/null || true
  done
  rm -rf "$dir"
}

# Waits until a server listens on this port, 5 seconds at most, and shows its log if it does not.
listening() {
  for _ in $(seq 50); do
    (exec 3<>"/dev/tcp/$address/$1") 2>/dev/null && return
    sleep 0.1
  done
  echo "Nothing listens on $address:$1" >&2
  cat "$2" >&2
  exit 1
}

start() {
  stop
  mkdir -p "$dir/ftp"
  chmod 700 "$dir"

  ssh-keygen -q -t ed25519 -N '' -f "$dir/host_key"
  ssh-keygen -q -t ed25519 -N '' -f "$dir/user_key"
  cat >"$dir/sshd_config" <<EOF
ListenAddress $address:$ssh_port
HostKey $dir/host_key
PidFile $dir/sshd.pid
AuthorizedKeysFile $dir/user_key.pub
# The folder is under /tmp, which everyone can write to.
StrictModes no
UsePAM no
PasswordAuthentication no
KbdInteractiveAuthentication no
Subsystem sftp internal-sftp
EOF
  # sshd runs itself again for each connection: it wants its full path.
  "$(PATH=$PATH:/usr/sbin command -v sshd)" -f "$dir/sshd_config" -E "$dir/sshd.log"

  # FTPS, encryption asked for by the client (explicit), with a certificate that nobody signed.
  local password
  password=$(openssl rand -hex 16)
  openssl req -x509 -newkey rsa:2048 -nodes -days 2 -subj /CN=localhost \
    -keyout "$dir/ftp.key" -out "$dir/ftp.crt" 2>/dev/null
  echo "ramure:$(openssl passwd -6 "$password"):$(id -u):$(id -g)::$dir/ftp:/bin/sh" >"$dir/ftp.passwd"
  chmod 600 "$dir/ftp.passwd" "$dir/ftp.key"
  cat >"$dir/proftpd.conf" <<EOF
ModulePath /usr/lib/proftpd
LoadModule mod_tls.c
ServerType standalone
DefaultAddress $address
Port $ftp_port
PassivePorts 40000 40019
User $me
Group $(id -gn)
PidFile $dir/proftpd.pid
ScoreboardFile $dir/proftpd.scoreboard
DelayTable none
SystemLog $dir/proftpd.log
WtmpLog off
TransferLog none
UseReverseDNS off
AuthOrder mod_auth_file.c
AuthUserFile $dir/ftp.passwd
RequireValidShell off
AllowOverwrite on
TLSEngine on
TLSRequired on
TLSRSACertificateFile $dir/ftp.crt
TLSRSACertificateKeyFile $dir/ftp.key
TLSOptions NoSessionReuseRequired
EOF
  PATH=$PATH:/usr/sbin proftpd -q -c "$dir/proftpd.conf" >"$dir/proftpd.out" 2>&1 ||
    { cat "$dir/proftpd.out" >&2; exit 1; }

  listening $ssh_port "$dir/sshd.log"
  listening $ftp_port "$dir/proftpd.log"
  echo "RAMURE_SFTP_TEST=$me@$address:$ssh_port:$dir/user_key"
  echo "RAMURE_FTP_TEST=ramure:$password@$address:$ftp_port:explicit"
}

case ${1:-} in
  start) start ;;
  stop) stop ;;
  *) sed -n '2,11s/^# \{0,1\}//p' "$0" >&2; exit 2 ;;
esac
