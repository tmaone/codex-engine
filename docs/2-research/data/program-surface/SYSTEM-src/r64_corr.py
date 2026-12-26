"""2-R64 draft cross-OS correspondence map: one row per class, Linux/OpenRC/NixOS vs macOS."""

P = []
def r(cls, axis, cap, linux, macos, status, delta, evidence):
    P.append({"class": cls, "axis": axis, "capability": cap, "linux": linux, "macos": macos,
              "status": status, "delta": delta, "evidence": evidence})

r("init.services", "service", "capability:service-control (existing); candidate capability:service.list",
  "systemd: unit file (type from extension: service/socket/timer/target/mount/automount/swap/path/scope/slice/slice) in a search path, enabled by a .wants link, state from systemctl list-units. OpenRC: script in /etc/init.d, enabled by a symlink in /etc/runlevels/<level>",
  "launchd: plist job in /System/Library/LaunchDaemons, /Library/LaunchDaemons, /Library/LaunchAgents or ~/Library/LaunchAgents, loaded into domain system or gui/<uid>; state from launchctl print",
  "full",
  "1:1 on the object 'managed service + enabled state'. Deltas: systemd has 11 object types (socket/timer/path/... have no launchd type, they are plist keys); launchd has per-domain scoping and no runlevels; OpenRC has runlevels not targets.",
  "docs: ubuntu/5/systemd.service, ubuntu/5/systemd.unit, nixos/5/systemd.unit, macos/5/launchd.plist; man systemctl(1), launchctl(1); protocol 33 §5")

r("init.config-layers", "service (override layers)", "candidate capability:service.override",
  "systemd: drop-in dirs <unit>.d/*.conf, mask via symlink to /dev/null, presets (systemd.preset(5)), generators (systemd.generator(7)); precedence /etc > /run > /usr",
  "launchd: disabled overrides database (launchctl print-disabled, /private/var/db/com.apple.xpc.launchd/disabled*.plist); no drop-in merge, plist replacement only; override precedence is per-domain",
  "partial",
  "both have an 'override/disable' record outside the object file, and both merge by precedence; systemd merges keys from many files, launchd does whole-file substitution and has no generator concept",
  "docs: ubuntu/5/systemd.unit (search path + drop-in), nixos/5/systemd.preset; launchctl(1) print-disabled; macOS lacks any '*.d' merging man page in the corpus (negative)")

r("kernel.knobs", "knob", "candidate capability:system.knob (sysctl read/write)",
  "sysctl(8) over /proc/sys; declared in /etc/sysctl.conf + /etc/sysctl.d/*.conf; NixOS: boot.kernel.sysctl",
  "sysctl(8) over the XNU name tree (kern.*, hw.*, vm.*, machdep.*, net.*); user-level preferences live in `defaults` domains instead",
  "partial",
  "read/write semantics and the sysctl tool name match; the namespaces do not (no /proc/sys tree; hw./machdep. are macOS-only; net.* is BSD-shaped); many macOS behaviours that Linux exposes as knobs are CFPreferences keys",
  "docs: ubuntu/5/sysctl.conf, nixos/5/sysctl.d, macos/5/sysctl.conf; macos/5/defaults? (defaults has no man section-5 page; defaults(1)); measurement: sysctl -a 1795 rows on macOS 27.3")

r("kernel.modules", "kernel module", "candidate capability:kernel-module.list",
  "lsmod + /lib/modules/$(uname -r)/*.ko + /sys/module/*/parameters; declared via modprobe.d, modules-load.d, boot.kernelModules",
  "kexts: kmutil showloaded --list-only / kmutil inspect of boot collections; declared via kmod config (kmutil configure-boot / AuxiliaryKernelExtensions)",
  "partial",
  "both enumerate loaded + available kernel extensions and their parameters; macOS has no per-module parameter tree and no modprobe.d text config, and kext loading needs signed collections",
  "docs: ubuntu/5/modprobe.d, ubuntu/5/modprobe(8)?, linux proc_modules(5); macOS: kmutil(8) (not in the corpus as a man page: negative)")

r("kernel.interfaces", "kernel interface", "none (Linux-only capability)",
  "procfs + sysfs: /proc/*, /proc/<pid>/*, /proc/sys/*, /sys/class|bus|devices; documented by proc(5) and the proc_*(5) page family",
  "no procfs/sysfs; the equivalent interface surfaces are sysctl, ioreg (IOKit registry) and system_profiler",
  "unknown",
  "not a capability equivalence: the Linux surface is a filesystem of kernel objects. Candidate partial mapping: /proc + /sys ~= ioreg + sysctl; no claim of equivalence should be made without the probe",
  "docs: ubuntu/5/proc (and ~190 proc_*(5) pages), nixos/5/sysfs; macos corpus has no proc(5) page (negative)")

r("devices.inventory", "device inventory", "candidate capability:device-list",
  "udevadm info --export-db, lsblk, lspci, lsusb, /sys/class/*, DMI id files, /proc/cpuinfo; doc: udev(7), lsblk(8)",
  "system_profiler data types (SPHardwareDataType ...), ioreg -l (IOKit registry); no lspci/lsusb/dmidecode, no /proc/cpuinfo",
  "partial",
  "both answer 'what hardware is this', but macOS has one unified registry (IORegistry) with no sysfs-equivalent filesystem, and ARM Macs have no DMI/BIOS (device tree + AppleVirtualPlatform) → the Linux DMI path is absent",
  "docs: ubuntu/5/sysfs, ubuntu/5/proc_cpuinfo; macOS: system_profiler(1), ioreg(8); measured: ioreg -l -w0 32913 lines on host")

r("devices.udev", "device management rules", "capability:udev? (Linux-only)",
  "udev: rules in /etc/udev/rules.d + /usr/lib/udev/rules.d, hwdb, udev db (udevadm info --export-db); Alpine uses mdev (/etc/mdev.conf)",
  "no udev; device events are handled by IOKit + launchd (devd(8) handles device notifications) and devfs is kernel-managed",
  "unknown",
  "no counterpart for the udev rule language; the nearest is devd.conf(5) for notifications and launchd for device-triggered jobs — this mapping is a research gap the probe cannot close",
  "docs: ubuntu/5/udev.conf/udev(7), alpine has no udev page (negative); macos: devd(8) present in the corpus as a daemon page, no rules-file page")

r("devices.firmware", "firmware", "candidate capability:firmware-info",
  "fwupd (fwupdtool get-devices) if installed; otherwise /sys/class/dmi/id/bios_version + /sys/firmware/efi/efivars; ARM64 QEMU/KVM guests have neither DMI nor TPM",
  "nvram -p (NVRAM variables), system_profiler SPHardwareDataType (firmware version), ioreg SMC nodes, bputil (boot policy)",
  "partial",
  "both expose firmware version + variables; macOS NVRAM variables are the closest thing to EFI variables and there is no firmware-update service equivalent to fwupd",
  "docs: ubuntu/5/sysfs, macos/5/nvram? (nvram is section 8); measurement: nvram -p = 22 variables on host")

r("storage.mounts", "mounted filesystem", "capability:disk-free-space (existing) + candidate capability:mount-list",
  "findmnt / /proc/self/mountinfo; /etc/fstab; swapon --show",
  "mount(8), /etc/fstab, /etc/auto_master, diskutil info; no mountinfo proc file",
  "full",
  "same concept, same tool name (`mount`); deltas: macOS has APFS volume groups (sealed system + data), mountinfo is replaced by getmntinfo(3)/mount output, dump(8)/fsck replaced by diskutil",
  "docs: ubuntu/5/fstab, macos/5/fstab, macos/5/auto_master; man mount(8) both sides")

r("storage.block", "block device / filesystem", "candidate capability:block-device-list",
  "lsblk, blkid, /proc/partitions, LVM (pvs/vgs/lvs), device-mapper, LUKS (cryptsetup), mdraid, filesystem tools (tune2fs, xfs_info, btrfs)",
  "diskutil list / info / apfs list (container + volume + role model), diskutil cs list (legacy); no LVM, no mdraid as separate tools",
  "partial",
  "both enumerate disks/partitions/filesystems; macOS has only APFS/HFS+/exFAT and a single container model, so LVM/LUKS/RAID have no counterpart (FileVault is container-level encryption)",
  "docs: ubuntu/5/ext4, ubuntu/5/lvm.conf, ubuntu/5/crypttab; macos/5? (diskutil is section 8) — diskutil(8)")

r("storage.attributes", "file attributes / snapshot / encryption", "candidate capability:file-xattr, candidate capability:volume-snapshot",
  "getfattr/getfacl/lsattr (tool-dependent); LUKS state in crypttab; snapshots via btrfs/snapper if installed; backup by tool (restic/borg) not OS",
  "xattr(1), ls -ldeO (ACLs+flags), tmutil (snapshots, Time Machine backups, exclusions), fdesetup (FileVault), diskutil apfs listSnapshots",
  "partial",
  "xattr/ACL concept is shared (POSIX ACL on both; macOS adds NFSv4 + resource forks); snapshots and encryption are only enumerable on macOS (tmutil/fdesetup), on Linux they are tool-dependent",
  "docs: macos/5? tmutil(1)/fdesetup(8) in section 8; linux: getfacl(1)/xattr(1) not in the system-man corpus (negative)")

r("boot.chain", "boot", "candidate capability:boot-config",
  "GRUB/systemd-boot config, /proc/cmdline, initramfs (lsinitramfs/dracut/mkinitcpio/mkinitfs), /boot listing, bootctl list",
  "bless --info, /System/Volumes (sealed system volume), nvram boot-args (no kernel cmdline file), Startup Disk, kmutil collections",
  "partial",
  "both have a boot volume + boot policy; Linux keeps kernel cmdline + initramfs as files, macOS stores boot policy in NVRAM and the Secure Enclave and has no initramfs",
  "docs: ubuntu/5/initramfs.conf, ubuntu/5/dracut.conf, nixos/5/loader.conf; macos/5/com.apple.Boot.plist (present!), bless(8)")

r("boot.trust", "secure boot / boot policy", "candidate capability:secure-boot-state",
  "bootctl status (SecureBoot), mokutil --sb-state, /sys/kernel/security/lsm + lockdown, systemd-analyze pcrs/has-tpm2 (TPM2)",
  "bputil -d (Secure Enclave boot policy), csrutil status, csrutil authenticated-root, nvram csr-active-config",
  "partial",
  "both expose a trusted-boot state; Linux is UEFI/TPM-based (often absent on ARM64 VMs), macOS is Apple-Silicon-policy-based with no user-visible keys",
  "docs: ubuntu/5/systemd.pcrlock, macos/5? csrutil(8); measurement: csrutil status 'enabled' on host")

r("identity.accounts", "user account", "capability:current-user (existing) + candidate capability:user-list",
  "getent passwd/group over NSS, /etc/passwd, /etc/shadow (hash algorithm only), /etc/login.defs, /etc/shells",
  "dscl . -list /Users /Groups + dscl read (OpensDirectory local node), /var/db/dslocal/nodes/Default/users, sysadminctl -secureTokenStatus",
  "full",
  "same concept (account record with uid/gid/shell/home). Deltas: NSS files vs OpenDirectory (plist-backed node), macOS accounts carry an AuthenticationAuthority and secure-token attribute, no login.defs",
  "docs: ubuntu/5/passwd, ubuntu/5/shadow, nixos/5/passwd; macos/5/passwd, macos/5/master.passwd; man dscl(1)")

r("identity.authn", "authentication", "candidate capability:auth-config",
  "PAM (/etc/pam.d/*, module stack), sshd -T, sudoers, krb5/sssd",
  "PAM (/etc/pam.d/* incl. authorization and screensaver), sshd -T, sudoers, security authorizationdb (rights DB), Director/OpenDirectory auth",
  "full",
  "PAM and sudoers are literally shared (macOS ships both); the deltas are the authorization rights DB (macOS-only) and the lack of sssd",
  "docs: ubuntu/5/pam.d, nixos/5/pam.conf, macos/5/pam.conf, macos/5/sudoers, macos/5/sshd_config — same page names on both sides")

r("identity.directory", "directory service", "candidate capability:directory-binding",
  "NSS + nsswitch.conf, sssd, winbind, /etc/krb5.conf, LDAP (nslcd)",
  "OpenDirectory (opendirectoryd), dsconfigad (AD bind), dscl /Active Directory, DirectoryService plugins",
  "partial",
  "both bind to LDAP/AD and both have a local source; macOS has one system directory service, Linux has pluggable NSS modules. Our VMs are unbound on both sides (negative)",
  "docs: ubuntu/5/nsswitch.conf, nixos/5/nsswitch.conf; macos/5 has no nsswitch page but has ldap.conf, krb5.conf (present)")

r("identity.privilege", "privilege rules", "candidate capability:privilege-rules",
  "getcap -r, setuid inventory, polkit (pkaction, rules in /etc/polkit-1/rules.d), sudoers",
  "security authorizationdb (rights), sudoers, setuid inventory — no file capabilities, no polkit; TCC is the consent analogue",
  "partial",
  "polkit has no macOS equivalent (Authorization Services rights DB is the historical analogue); file capabilities are Linux-only; TCC is a separate consent model",
  "docs: ubuntu/5/polkitd.conf? (yes ubuntu/5/polkitd.conf present), macos/5? authorizationdb(8) — no page in corpus (negative)")

r("policy.mac", "mandatory access control", "candidate capability:mac-policy",
  "SELinux (sestatus, semanage, semodule, labels) and/or AppArmor (aa-status, /etc/apparmor.d); active LSM list in /sys/kernel/security/lsm",
  "none at the syscall level: macOS uses sandbox profiles (sandbox-exec(1), sandbox_init), enforced inside the kernel with no user-visible rule store",
  "unknown",
  "no enumerable counterpart. The capability differs (label-based DAC enforcement vs entitlement/sandbox). macOS sandbox profiles are not enumerable — candidate only, do not claim equivalence",
  "docs: ubuntu/5/apparmor.d, ubuntu/5/semanage.conf, nixos/5? ; macos: sandbox-exec(1) only, no profile-store page (negative)")

r("policy.firewall", "firewall", "candidate capability:firewall-rules",
  "nftables (nft list ruleset) / iptables-save / ufw / firewalld; declared in /etc/nftables.conf, /etc/ufw, /etc/firewalld",
  "pf (pfctl -s rules/info/tables, /etc/pf.conf) + Application Firewall (socketfilterfw --getglobalstate, --listapps)",
  "partial",
  "both have a packet filter with a rule language; macOS layers an app-level firewall on top, and pf is off by default. nft/pf rule grammars are not translatable — capability only, never option-level",
  "docs: ubuntu/5/libnftables-json, macos/5/pf.conf, macos/5/pf.os; man pfctl(8)")

r("policy.consent", "consent / execution policy", "capability:none on Linux (candidate capability:exec-consent)",
  "no OS-level per-app consent database. Nearest: AppArmor/SELinux confinement, polkit rules, and the package-signing trust chain",
  "TCC.db (system + per-user), Gatekeeper (spctl assess/list), code signatures + entitlements, quarantine xattr, XProtect/MRT, systemextensionsctl",
  "unknown",
  "Linux has no counterpart for 'may this app access Documents/Contacts'. The macOS model is consent + notarization; the Linux model is distribution packages and MAC policy",
  "docs: macos/5 has /Library pages? no TCC page (negative); spctl(5)? spctl is section 8 in the corpus (macos/8/spctl present)")

r("policy.audit-integrity", "audit & integrity", "candidate capability:audit-rules + candidate capability:package-verify",
  "auditd (auditctl -l, /etc/audit/rules.d, auditd.conf), IMA policy, dpkg -V / rpm -Va / pacman -Qkk / apk audit, AIDE",
  "OpenBSM audit (/etc/security/audit_control, audit_class, praudit) — off by default; package integrity via pkgutil receipts / codesign; no IMA",
  "partial",
  "both have a kernel audit facility (auditd vs OpenBSM) with rule/class config; package verification exists on both (dpkg -V vs codesign/pkgutil) but macOS has no checksum DB",
  "docs: ubuntu/5/auditd.conf? (ubuntu/5/libaudit.conf present), macos/5/audit_control, macos/5/audit_class, macos/5/audit_user (all present)")

r("network.interfaces", "network interface", "capability:network-interface",
  "ip -j link/addr, /etc/network/interfaces (or netplan/NM/networkd), networkctl",
  "ifconfig -a, networksetup -listallnetworkservices/-listallhardwareports, SystemConfiguration preferences.plist (network services + locations)",
  "partial",
  "same concept; macOS calls the unit a 'network service' and stores it in SystemConfiguration, Linux has one config per tool. Names: en0 vs eth0/ens3",
  "docs: ubuntu/5/netplan? (ubuntu/5/netplan present), macos/5 has no interfaces page; man ifconfig(8)/ip-link(8)")

r("network.addressing", "route / DNS resolver", "candidate capability:route-list, candidate capability:dns-config",
  "ip route/rule, ip neigh, resolvectl status (per-link DNS, DNSSEC), /etc/resolv.conf, /etc/hosts",
  "netstat -rn, ndp -an, scutil --dns (per-domain resolvers), scutil --proxy, ipconfig getpacket, /etc/hosts",
  "partial",
  "route + resolver concepts match; macOS resolver semantics (per-domain, scoped, mDNSResponder) have no resolv.conf expression; Linux has policy routing and per-link resolved",
  "docs: ubuntu/5/hosts, nixos/5/resolv.conf, macos/5/resolver (present!), macos/5/hosts")

r("network.listeners", "listening socket", "candidate capability:socket-list",
  "ss -tulpn (reads /proc/net/tcp,udp), lsof -i, /proc/net/*",
  "lsof -nP -iTCP -sTCP:LISTEN, netstat -anv, lsof",
  "full",
  "same capability (lsof exists on both, netstat on both); Linux also has ss/proc files. Per-process socket attribution needs root on both",
  "docs: ubuntu/5/proc_net? proc_net(5) present; macos/5/services, macos/5/protocols (port name registries both)")

r("network.config-sources", "network config source", "candidate capability:network-config",
  "netplan yaml (ubuntu), NetworkManager profiles, systemd-networkd .network/.link, ifupdown /etc/network/interfaces, netifrc /etc/conf.d/net (gentoo), /etc/network/interfaces (alpine)",
  "networksetup per-service settings + SystemConfiguration preferences.plist (locations, service sets); no text config for the base network",
  "partial",
  "both have a declarative source; Linux's is text files in /etc, macOS's is a binary plist behind SystemConfiguration. Only macOS has 'locations' (whole service-set profiles)",
  "docs: ubuntu/5/netplan, ubuntu/5/systemd.network, macos/5/networks(5)? (macos/5/networks present = /etc/networks); no SystemConfiguration man page in corpus (negative)")

r("runtime.processes", "process", "candidate capability:process-list",
  "ps -eo, /proc/<pid>/*, /proc/loadavg, /proc/pressure/*",
  "ps -Ao, vm_stat, sysctl vm.*, uptime, spindump (stacks)",
  "full",
  "same capability; Linux exposes far more per-process detail via /proc/<pid>. macOS has proc_pidinfo(3) + spindump, no procfs",
  "docs: ubuntu/1/ps, macos/1/ps; ubuntu/5/proc_pid* family; no macOS equivalent page")

r("runtime.limits", "resource limits", "candidate capability:resource-limits",
  "ulimit, /proc/<pid>/limits, limits.conf, cgroup v2 tree, namespaces (lsns), seccomp mode",
  "ulimit -a, launchctl limit, launchd job resource keys (SoftResourceLimits), XNU jetsam memory limits; no cgroups/namespaces",
  "partial",
  "ulimit is shared; cgroups/namespaces/seccomp have no macOS counterpart (macOS uses launchd job limits + jetsam). The strongest non-equivalence in the runtime group",
  "docs: ubuntu/5/limits.conf, nixos/5/systemd.resource-control; macos: launchd.plist(5) (present, has Soft/HardResourceLimits)")

r("runtime.sessions", "login session", "candidate capability:session-list",
  "loginctl list-users/list-sessions/seats (systemd), who/w/last/utmp",
  "who/last, lsappinfo list (GUI applications), launchctl print gui/<uid> (session domain), no seat concept, no logind",
  "partial",
  "login records (utmp/wtmp) are shared; session/seat management is logind-only. macOS session scoping lives in launchd domains",
  "docs: ubuntu/5/utmp, macos/5/utmp, macos/5/wtmp (both corpora have them); loginctl(1) vs launchctl(1)")

r("scheduling.jobs", "scheduled job", "candidate capability:schedule-list",
  "cron (/etc/crontab, /etc/cron.d, per-user crontabs, /etc/cron.{hourly,daily,...}), anacron, at (where installed), systemd timers",
  "cron/crontab (still present), at, periodic (/etc/periodic/{daily,weekly,monthly}), launchd StartCalendarInterval/StartInterval, BTM login items",
  "full",
  "vixie cron is literally the same tool on both (macos/5/crontab present); the deltas: systemd timers vs launchd calendar keys, anacron vs periodic, launchd's WatchPaths (no Linux cron analogue)",
  "docs: ubuntu/5/crontab, macos/5/crontab, ubuntu/5/systemd.timer, macos/5/launchd.plist, macos/5/periodic? (periodic is section 8)")

r("logging.config", "system log", "candidate capability:log-config",
  "journald (+ journald.conf, journalctl --disk-usage), rsyslog/syslog-ng, /etc/logrotate.d, /var/log",
  "unified logging (log(1) config/stats, /var/db/diagnostics), syslogd + /etc/syslog.conf + /etc/newsyslog.conf, /etc/asl.conf, /var/log",
  "partial",
  "both keep syslog-style text logs under /var/log and a rotation config (logrotate.conf vs newsyslog.conf); macOS binary unified log has no Linux counterpart, journald' binary log has no macOS counterpart",
  "docs: ubuntu/5/journald.conf, ubuntu/5/logrotate.conf, ubuntu/5/rsyslog.conf; macos/5/newsyslog.conf, macos/5/syslog.conf, macos/5/asl.conf — all present")

r("diagnostics.capture", "diagnostic bundle", "capability:sos? or candidate capability:diagnostic-bundle",
  "sosreport (fedora/opensuse), apport (ubuntu), systemd-coredump + coredumpctl, systemd-analyze blame/critical-chain, /var/crash",
  "sysdiagnose -f (the complete bundle: spindump, log, profiles, system_profiler, ioreg), spindump, /Library/Logs/DiagnosticReports, log show",
  "partial",
  "both produce a support bundle (sosreport ~= sysdiagnose) and keep crash reports; macOS sysdiagnose is one command and much broader; Linux has per-distro tools",
  "docs: ubuntu/5/sos.conf (present), macos: no sysdiagnose page in corpus (negative); man sysdiagnose(1)")

r("locale.time-input", "time / locale", "capability:date-time (existing) + candidate capability:locale-config",
  "timedatectl (timezone, NTP state, timesync-status), localectl (locale, keymap), /etc/localtime, /etc/locale.conf, chrony/timesyncd config, locale -a",
  "systemsetup -gettimezone/-getusingnetworktime/-getnetworktimeserver, /etc/localtime, defaults -g AppleLocale/AppleLanguages, HIToolbox input sources",
  "partial",
  "same three axes (tz, clock sync, locale); the config stores differ (timedatectl/localectl vs defaults domains + systemsetup), keymaps differ (vconsole/kbd vs HIToolbox plists), NTP source is chrony/timesyncd vs timed(8)",
  "docs: ubuntu/5/localtime, ubuntu/5/locale.conf, ubuntu/5/vconsole.conf, macos/5/localtime? (macos/5/localtime present), macos/5/tzfile")

r("env.defaults", "environment defaults", "capability:env-vars (existing) — but that capability is 'run with a modified environment'",
  "/etc/environment, /etc/profile.d, /etc/skel, /etc/shells, environment.d(5), systemd manager env (systemctl show-environment)",
  "launchctl getenv/export (manager env), /etc/paths + /etc/paths.d (path_helper), /etc/profile, /etc/zshrc, com.apple.Terminal defaults, /etc/shells",
  "partial",
  "login-time shell init exists on both (/etc/profile, /etc/profile.d on macOS too); systemd's manager env block and environment.d have no macOS analogue (launchd's manager env is usually empty — measured empty on host)",
  "docs: ubuntu/5/environment, nixos/5/environment.d, macos/5/shells (present), macos/5/termcap; man path_helper(8)")

r("registry.format", "format registry", "candidate capability:format-registry",
  "update-alternatives (dpkg/rpm/opensuse), binfmt_misc (binfmt.d), ld.so.conf + ldconfig cache, magic/mime.types, terminfo, pkg-config",
  "no alternatives/binfmt/ldconfig; the dispatch registry is the mach service namespace (launchd endpoints); /etc/misc tables (magic, mime.types, services, terminfo) are shared",
  "partial",
  "the *table* files are shared (magic(5), mime.types(5), terminfo(5), services(5) exist on both); the *mechanisms* (alternatives, binfmt_misc, ldconfig, pkg-config) are Linux-only, and macOS's registry is Mach ports",
  "docs: ubuntu/5/magic, macos/5/magic, ubuntu/5/binfmt.d, ubuntu/5/elf; macos/5 has ldap.conf but no alternatives/binmt page (negative)")

r("registry.declarative", "declarative drop-in", "no counterpart (Linux-only)",
  "systemd's tmpfiles.d, sysusers.d, sysctl.d, modules-load.d, binfmt.d, presets, sysext.conf, sysupdate.d, environment.d",
  "none: macOS has no declarative '*.d' mechanism; LaunchDaemons/LaunchAgents plists are the only declarative objects",
  "unknown",
  "macOS's closest analogue is the configuration-profile mechanism (payloads that materialise preferences) — a partial, differently-scoped mapping. Do not claim equivalence",
  "docs: ubuntu/5/tmpfiles.d, ubuntu/5/sysusers.d, nixos/5/sysusers.d; macos/5 has no tmpfiles/sysusers page (negative)")

r("registry.subsystems", "subsystem config", "candidate capability:subsystem-config (daemon-specific)",
  "postfix/exim (postconf -n, /etc/aliases), CUPS (lpstat -t, /etc/cups), nginx/apache, mysql/postgres, net-snmp",
  "CUPS (lpstat -t, /etc/cups — present and standard), postfix (present, disabled), apache (httpd disabled), no net-snmp",
  "partial",
  "the same daemons are the universe on both (CUPS is literally the same project); presence differs per family, and NixOS declares them through services.* options rather than files",
  "docs: ubuntu/5/cupsd.conf? (ubuntu/5 has cups? check), macos/5/cupsd.conf, macos/5/printers.conf, macos/5/postconf? (postconf is 1/8); both corpora carry CUPS man pages")

r("packages.installed", "installed package", "capability:installed-package-query (existing)",
  "dpkg/rpm/pacman/apk/nix (per family); dpkg-query -W, rpm -qa, pacman -Q, apk info, nix path-info; conffile universe via ${Conffiles} / rpm -qca",
  "pkgutil --pkgs (receipts) + /Applications + Homebrew; there is no single package DB — the OS is one sealed image",
  "partial",
  "the capability 'query installed packages' exists on both; the universes differ in kind: Linux has a package DB with file ownership, macOS has installer receipts (not a full image manifest) + app bundles",
  "docs: ubuntu/5/dpkg.cfg, nixos/5/nix.conf, macos/1/pkgutil (present); protocol 33 §5 notes the pair")

r("packages.sources", "package source", "candidate capability:repo-config",
  "sources.list + apt.conf.d, dnf.conf + repos, zypp repos, pacman.d/mirrorlist, /etc/apk/repositories, portage repos.conf; NixOS: flake.lock + nix.conf + channels",
  "softwareupdate catalog settings (defaults com.apple.SoftwareUpdate), App Store, Homebrew taps; no repo config for the OS itself",
  "partial",
  "macOS has no OS package repository to configure — the update channel is the repo. Mapping is therefore to update.channel rather than to sources",
  "docs: ubuntu/5/sources.list, nixos/5/nix.conf, macos/5/cups? no; macos/5? no sources.list page (negative)")

r("image.generations", "generation / immutable image", "capability:none on the others (candidate capability:system-generation)",
  "NixOS: nix-env --list-generations, /nix/var/nix/profiles/system-N-link, GC roots, /nix/store; ostree/rpm-ostree admin status (if present); transactional-update (openSUSE)",
  "no OS generations: a sealed signed system volume + APFS local snapshots (tmutil listlocalsnapshots); rollback = reinstall/recoveryOS",
  "unknown",
  "NixOS generations and macOS sealed-volume snapshots answer 'previous system state' but with different semantics (declarative rebuild vs snapshot). Candidate partial; state it as a claim only after probe evidence",
  "docs: nixos/5/nix-profiles (present!), nixos/5/configuration.nix, macos/5? none (negative)")

r("update.channel", "OS update", "candidate capability:update-history",
  "release-upgrades (ubuntu), dnf/zypper upgrade policy, apk repos, portage profile; NixOS: channels/flake.lock",
  "softwareupdate --history / --list, defaults com.apple.SoftwareUpdate, /Library/Updates",
  "partial",
  "both answer 'what updates are pending / were installed'; macOS is the only family with a first-class history command, Linux answers from the package manager or the generation list",
  "docs: macos/1/softwareupdate (present), ubuntu/5/apt.conf? (ubuntu/5/apt.conf present)")

r("cloud.provisioning", "provisioning", "candidate capability:cloud-init-state",
  "cloud-init (status --long, /var/lib/cloud, instance-data.json), autoinstall/ignition/kickstart at image time",
  "none: equivalent is DEP/MDM enrollment (macos.mdm)",
  "unknown",
  "different model (first-boot provisioning of a cloud image vs ongoing device management). Only ubuntu in our fleet actually runs cloud-init",
  "docs: ubuntu/1/cloud-init? (cloud-init is section 1), macos: profiles(1) only")

r("crypto.trust", "trust store", "candidate capability:trust-store",
  "trust list / /etc/ssl/certs + update-ca-certificates; apt keyrings; gpg keyring; ssh host keys; TPM device",
  "Keychains (System, SystemRoot, login) + security list-keychains / dump-trust-settings / find-certificate; Secure Enclave (no TPM device); ssh host keys",
  "partial",
  "both have a system CA anchor set + per-user key stores; macOS keychain is an API-backed store with access control, Linux splits the function over files+keys, and macOS has no user-visible TPM",
  "docs: ubuntu/5? (update-ca-certificates is 8), macos/5/ssh_config, macos/5/moduli, macos/5/sshd_config; man security(1)")

r("virt.containers", "container", "candidate capability:container-list",
  "docker/podman/containerd/lxc/nspawn if installed; lsns for the namespace universe; /var/lib/containers",
  "containers always run inside a Linux VM (Docker.app/OrbStack/UTM); presence of /var/run/docker.sock is the signal",
  "partial",
  "same runtimes, different placement: on macOS they are a VM product, so the capability holds but the namespace universe does not include the host",
  "docs: none in either corpus (containers are a program-surface, not man-page, surface) — negative note")

r("virt.machines", "platform identity", "candidate capability:virtualisation-info",
  "systemd-detect-virt, DMI product_name/sys_vendor, /sys/firmware/devicetree, lscpu Hypervisor flag, virtio modules",
  "sysctl kern.hv_vmm_present, system_profiler SPHardwareDataType, launchd virtualisation daemons",
  "partial",
  "both answer 'am I a guest and of what'; Linux has several redundant paths (DMI, devicetree, cpuid), macOS one sysctl + profiler",
  "docs: ubuntu/5? none single page; man systemd-detect-virt(1), sysctl(8)")

r("power.policy", "power", "candidate capability:power-policy",
  "tuned / power-profiles-daemon / tlp, cpupower governor, /sys/power/state, power_supply, thermal zones — all tool-dependent",
  "pmset -g / -g custom / -g assertions / -g batt / -g sched / -g therm / -g log",
  "partial",
  "only macOS has a single enumerable power policy (pmset); Linux spreads it over sysfs + optional daemons (usually absent on a VM). Confidence low on the Linux side",
  "docs: macos/1/pmset (present); ubuntu/5? no power page (negative)")

r("macos.defaults", "preference domain", "capability:no Linux counterpart (candidate capability:system-preferences)",
  "no system-wide defaults database; gsettings/dconf (desktop-specific), /etc text config per daemon",
  "defaults domains (453 on host) → defaults read per domain; global domain (-g), per-user and /Library domains, ByHost",
  "unknown",
  "a preference-domain model with an enumerable domain list has no Linux equivalent. Nearest: NixOS's declarative options tree is a *declared* analogue of the same idea (name→value per subsystem)",
  "docs: macos/5/plist? (plist is 5 on macOS: macos/5/plist present), macos/5/defaults? no; nixos/5/configuration.nix")

r("macos.ioreg-profile", "hardware registry", "candidate capability:hardware-registry (proposed)",
  "sysfs + /proc/cpuinfo + lspci/lsusb + DMI (several sources, one per bus)",
  "IORegistry (ioreg -l -w0, 32913 lines) + system_profiler data types (one profiler, many sections)",
  "partial",
  "both enumerate hardware; macOS fuses it into one registry tree with properties, Linux splits into sysfs/devices/*. ARM Linux has device tree instead of DMI → the two registries diverge most on ARM (our fleet)",
  "docs: ubuntu/5/sysfs, ubuntu/5/proc_cpuinfo; macos: ioreg(8), system_profiler(1) — neither has a man 5 page (negative)")

r("macos.mdm", "device management", "capability:device-management (macOS-only concept)",
  "no direct counterpart. Nearest: cloud-init (first boot) and configuration management agents (puppet/chef/ansible — not OS-integrated)",
  "MDM/DEP enrollment (profiles status -type enrollment), configuration profiles (profiles list/show), Managed Preferences, /var/db/ConfigurationProfiles",
  "unknown",
  "MDM is a remote-management channel with signed payloads, no Linux equivalent; some Linux fleets use Fleet UEM on top of osquery. Do not map to cloud-init",
  "docs: macos/1/profiles (present); no Linux page (negative)")

r("macos.platform-tools", "platform tool surface", "n/a (per-class mapping)",
  "the Linux counterparts are distributed across policy.*, boot.*, storage.*, identity.* (no single tool surface)",
  "csrutil, spctl, fdesetup, socketfilterfw, sfltool, softwareupdate, tmutil, sysdiagnose, kmutil, bputil, bless, scutil, dscl, nvram, pmset (each maps to its own class)",
  "partial",
  "this class is a probe convenience: it groups macOS-only tools. In the correspondence map each tool is dispatched to its class (e.g. csrutil → boot.trust, fdesetup → storage.attributes)",
  "docs: macos/8 carries ~858 daemon pages incl. many of these tools; measured presence: 30+ tools on PATH, socketfilterfw at /usr/libexec/applicationfirewall/")

r("policy.posture", "derived posture", "candidate capability:hardening-posture",
  "derived: ulimit/limits, kernel hardening sysctls, MAC state, audit state, package verification, absent-control checks; systemd-analyze security score; lynis index",
  "derived: SIP/FileVault/Gatekeeper/firewall state, TCC counts, absent-control checks; no built-in scoring tool (lynis supports macOS but is not installed)",
  "unknown",
  "a derived class: the 'equivalence' is the computation, not an enumerator. Both sides can produce a per-control table once the inputs exist",
  "docs: n/a (derived); protocol 33 §3-§4")

r("behavior.dynamic", "runtime behaviour", "candidate capability:trace-access (deferred)",
  "strace -f, bpfcc opensnoop/execsnoop, inotify/fanotify watchers, auditd syscall rules, lsof at a moment",
  "dtrace (SIP-restricted, needs csrutil allow-dtrace), fs_usage, eslogger (Endpoint Security), log stream, spindump, DTrace providers",
  "partial",
  "both have syscall/file/exec tracing; macOS is the more restricted side (SIP gates dtrace, eslogger needs entitlement) and both are sampling, not enumeration — deferred per §4.4",
  "docs: macos/1/dtrace? (dtrace(1) in section 1 macos, dtruss(1m)); linux strace(1) not in the system-docs corpus (negative)")
