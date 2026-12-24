# shellcheck shell=bash
# How much this account may still write in /tmp, where the tests put each stand-in table's
# folder. Sourced by scripts/check-workspace; scripts/test-tmp-room holds its cases.

# Print the MiB left to this account in the folder $1, on a line. Beside the disk's own free
# space an account can have a limit there, which `df` does not show: systemd gives each 80%
# of a /tmp in memory. In #205's session a whole check ended with "Disk quota exceeded" over
# it, 11 minutes in, and nobody knew why. A folder without such a limit has the disk's alone.
room_in() {
  local free limited
  free=$(df --output=avail -k -- "$1" | tail -n 1) || return 1
  # quotactl_fd, Q_GETQUOTA for a user: the hard limit in KiB, a field, and the bytes in use.
  # A folder on a disk without quotas answers "No such process", and an old kernel that it has
  # no such call.
  limited=$(perl -MErrno=ESRCH,ENOSYS -e '
    open(my $folder, "<", $ARGV[0]) or die "$ARGV[0]: $!\n";
    my $quota = "\0" x 72;
    if (syscall(443, fileno($folder), 0x800007 << 8, $< + 0, $quota)) {
      exit if $! == ESRCH || $! == ENOSYS;
      die "cannot read this account\x27s limit in $ARGV[0]: $!\n";
    }
    my ($limit, undef, $used) = unpack("Q3", $quota);
    print int($limit - $used / 1024) if $limit;
  ' "$1") || return 1
  if [[ -n $limited ]] && ((limited < free)); then free=$limited; fi
  echo $((free / 1024))
}

# Fail unless $2 MiB are left in the folder $1.
needs_room() {
  local left
  left=$(room_in "$1") || return 1
  ((left < $2)) || return 0
  echo "error: this account can write $left MiB more in $1, and a check may need $2." \
    "What fills it: du -xsm $1/* 2>/dev/null | sort -rn | head" >&2
  return 1
}
