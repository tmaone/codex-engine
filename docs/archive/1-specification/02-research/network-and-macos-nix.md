# The `net` root domain and the macOS Nix stack

Round-11 research (2026-12-21). Host: macOS 27.3 (26C62), aarch64, user `mds`, no passwordless
sudo (`sudo -n` → password required). `[H]` measured here 2026-12-21; `[D]` upstream docs read
2026-12-21; UNVERIFIED = not checked. Raw probes: `docs/1-specification/02-research/data/network-probe-macos27.3-*.txt`.

## 1. macOS introspection — what each yields, what it costs, what it needs

| Command | Yields | Size / time [H] | Permission |
|---|---|---|---|
| `ifconfig -a`; `ifconfig en0` | per-interface flags, MTU, MAC, inet/inet6 (+prefixlen, scopeid) | 11 lines/en0, 0.03 s | none |
| `networksetup -listallhardwareports` | port → device → MAC (31 lines) | 0.06 s | none |
| `networksetup -listallnetworkservices` | service names (`Ethernet`, `Thunderbolt Bridge`, `Wi-Fi`); `*` = disabled | 4 lines | none |
| `networksetup -getinfo Wi-Fi` | DHCP/static, IP, mask, router, DNS-less | 9 lines | none |
| `networksetup -getdnsservers <svc>` | DNS servers or the sentence "There aren't any…" | 1 line | none |
| `networksetup -getwebproxy/-getsecurewebproxy/-getsocksfirewallproxy/-getautoproxyurl` | Enabled/Server/Port/Auth; PAC URL+Enabled | 2–4 lines | none |
| `scutil --dns` | resolver #n: search domain, nameservers, `if_index` (en0), flags, reach, order; mdns pseudo-resolvers (.local, 254.169.in-addr.arpa, 8.e.f.ip6.arpa…) | 75 lines, 0.03 s | none |
| `scutil --proxy` | `ExceptionsList` (`*.local`, `169.254/16`), `FTPPassive`, HTTPEnable/HTTPProxy/HTTPSEnable/SOCKSEnable/ProxyAutoConfigEnable/URLString when set | 7 lines | none |
| `scutil --nwi` | per-interface IPv4/IPv6/DNS flags, primary | 23 lines | none |
| `scutil --set HostName/ComputerName/LocalHostName` | writes SystemConfiguration | — | user ok for local hostname |
| `route -n get default`; `-inet6 default` | gateway, interface, flags | 8 lines, 0.03 s | none |
| `netstat -rn -anv` | routing tables (90 lines) | 0.04 s | none |
| `netstat -anv` | **389 lines but no TCP/UDP sockets on 27.3**: unix sockets (367 onward: kernel-event, pfkey, routing), empty "Active Multipath Internet connections" header, 0 LISTEN/ESTABLISHED rows. `-p` is *protocol statistics* per `man netstat`, not a socket filter (`-p tcp` → 0 rows, `-p tcp4` → 386 rows, statistics only) | 0.03 s | none |
| `netstat -ib`; `-I en0 -b`; `-m`; `-s -p tcp` | per-interface Ipkts/Ierrs/Ibytes/Opkts/Obytes; mbufs (131/553 in use) | 0.03 s | none |
| `lsof -i -nP` | sockets **of the invoking user only**: 83 rows, 24 python3.1, 12 rapportd, caddy, postgres, sshd-sess; 22 listener rows; system roots' sockets absent | 0.06 s | none (self); root for others |
| `lsof -i -nP -F pcnPT` | machine fields: `p` pid, `c` cmd, `f` fd, `P` proto, `n` name, `T` state (`TST=LISTEN`) | 418 lines | — |
| `nettop -L 1 -P -J bytes_in,bytes_out` | per-process byte counters **incl. root daemons** (mDNSResponder 121 MB in) | 1.1 s | none |
| `arp -an` | IPv4 neighbours (empty here) | 1 line | none |
| `ndp -an` | IPv6 neighbours, 19 rows | 0.03 s | none |
| `ipconfig getpacket en0` / `getsummary en0` | DHCP lease (yiaddr, siaddr, chaddr…), addresses, ConfigMethod | 12 / 8 lines | none |
| `system_profiler SPNetworkDataType -json` | JSON services: `dhcp, DNS, Ethernet, hardware, interface, ip_address, IPv4, IPv6, Proxies, spnetwork_service_order, type` | 0.47 s | none |
| `system_profiler SPAirPortDataType -json` | Wi-Fi hw/software info | **7.5 s** | none |
| `pfctl -s info`, `-s rules` | filter state / ruleset | — | **root**: `pfctl: /dev/pf: Permission denied` |
| `tcpdump -c 1 -i lo0` | packets | — | **root**: `/dev/bpf0: Permission denied`; `/dev/bpf*` root:wheel 0600 |
| `wdutil info` | Wi-Fi details | — | root (usage prints `sudo wdutil`) |
| `airport -I` | — | **binary gone on 27.3** (`command not found`) | — |
| `dig` (DiG 9.10.6), `host`, `whois`, `nc -vz -w 3`, `ping`, `traceroute`, `openssl s_client` | DNS answers 0.05 s; TCP reachability; RTT; hop list; TLS1.3 handshake | 0.05 s | none |

Absent on this host: `drill, kdig, dog, mtr, nmap, ncat, socat, http, xh, speedtest-cli`.

**Linux** [D, man7 read 2026-12-21 unless marked]: `ip -j addr|link|neigh` are the only JSON
forms — man `ip.8`: "`-j, -json` … currently only supported by `ip addr show`, `ip link show` &
`ip neigh show`" (**`ip -j route` does not exist**). `ss -tulpn`: no `--json` (0 hits in `ss.8`);
`-p` shows process only for own sockets (others need CAP_NET_ADMIN) — UNVERIFIED by probe.
`nft -j list ruleset` JSON [netfilter manpage]; `iptables -S` text (root). `nmcli` has **no JSON**
(0 "JSON" hits in nmcli docs; `-t`, `-f`, `-g` = `--mode tabular --terse --fields`). `resolvectl
--json=` (query) and `networkctl --json=MODE` exist; `resolvectl status` is text; `/etc/resolv.conf`
→ symlink to `/run/systemd/resolve/stub-resolv.conf` (127.0.0.53) — UNVERIFIED host. `/proc/net/
{tcp,tcp6,udp,route,arp,dev,unix}` hex, world-readable absent `hidepid`; `conntrack -L` root;
`ethtool`, `iw dev` — UNVERIFIED. `ss --json` UNVERIFIED as absent; treat as text.

## 2. Probes: DNS, HTTP, TLS, address, speed

- Measured on this host: `curl -w '%{http_code} %{remote_ip} %{ssl_verify_result} %{time_total}
  %{time_namelookup} %{time_connect} %{time_appconnect}'` → `200 … tls=0 total=0.049 dns=0.003
  conn=0.0066 tls=0.043`. `curl --json <data>` present in 8.14.1 (added 7.82, 2022 — UNVERIFIED date).
- TLS expiry: `echo | openssl s_client -connect host:443 -servername host | openssl x509 -noout
  -subject -issuer -dates` works under Apple LibreSSL 3.3.6 (example.com → notAfter Feb 22 2027,
  TLSv1.3 AEAD-CHACHA20-POLY1305). `dig +yaml` is **not** in Apple's 9.10.6.
- "What is my IP" is ambiguous [H 2026-12-21, 0.07–0.44 s]: `ifconfig.me` plain (IPv6 here),
  `ifconfig.co/json` (ip, ip_decimal, country, region, asn, user_agent), `ipinfo.io/json` (ip,
  hostname, city, org, loc), `api.ipify.org` IPv4, `icanhazip.com`, `speed.cloudflare.com/meta`
  → **403**. Every one is a third-party read that discloses the client's address.
- Libraries: `hickory-dns` (ex-`trust-dns`) MIT **or** Apache-2.0 [README, measured]; `trust-dns-
  resolver` crate is its old name; `ldns` BSD-3-Clause. Digest/geo: RDAP (`rdap.org`), `whois`.

## 3. Proxies and TLS

- macOS system proxy lives in SystemConfiguration: `scutil --proxy`, `networksetup -getwebproxy`
  etc.; here nothing enabled (ExceptionsList only). `/etc/environment` does not exist on macOS;
  env vars `HTTP_PROXY/HTTPS_PROXY/ALL_PROXY/NO_PROXY` (+ lowercase) are the shell plane — none
  set here. Linux: GNOME `gsettings org.gnome.system.proxy mode|autoconfig-url|ignore-hosts|
  use-same-proxy` + children `.http/.https/.ftp/.socks` (host, port) — schema XML fetch failed,
  key names UNVERIFIED; `gsettings` not installed here; `/etc/environment`, `~/.config/
  environment.d/*.conf`, `systemd` `Environment=`.
- TLS trust: macOS `/etc/ssl/cert.pem` 322,786 B, **123** `BEGIN CERTIFICATE` blocks (2026-12-11),
  `/etc/resolv.conf` → `../var/run/resolv.conf` (405 B stub; its own header says it is not used for
  resolution); keychains `login.keychain-db` + `/Library/Keychains/System.keychain`;
  `security verify-cert -c /etc/ssl/cert.pem` → "certificate verification successful". Linux:
  `/etc/ssl/certs/ca-certificates.crt` (Debian) or `/etc/pki/tls/certs/ca-bundle.crt` (RHEL),
  `update-ca-certificates`/`update-ca-trust`; env overrides `SSL_CERT_FILE`, `SSL_CERT_DIR`,
  `REQUESTS_CA_BUNDLE`, `CURL_CA_BUNDLE`, `NIX_SSL_CERT_FILE`; `certifi` MPL-2.0 (UNVERIFIED
  text), `mkcert` BSD-3-Clause (local dev CA, writes to keychains/NSS).

## 4. Permissions and privacy

- **Local Network privacy** (macOS 15+): "a local network is an IP network associated with a
  broadcast-capable network interface … Wi-Fi and Ethernet" (TN3179). Exempt per TN3179: "Any
  daemon started by `launchd`", "Any program running as root", "Command-line tools run from
  Terminal or over SSH, including any child processes they spawn". So a TUI in Terminal, the
  launchd/systemd daemon and a root helper are **not** prompted; a GUI app bundle (or something
  LaunchServices starts) is, tracked by its responsible bundle — prompt is per-app, toggled in
  System Settings › Privacy & Security › Local Network ([Apple support mchla4f49138, server-modified
  2026-12-18]).
- Privilege surface: pfctl, tcpdump/wdutil, `ss -p`/`lsof` for other users' sockets, conntrack,
  nft/iptables; `sudo -n` is not available here — declare the capability, one consent, no
  password prompting by the engine.

## 5. The macOS Nix stack, verified

- **nixos.org/download (read 2026-12-21)**: Nix 2.36.1; macOS `curl --proto '=https' --tlsv1.2 -L
  https://nixos.org/nix/install | sh`, "macOS 14.0 or newer is required"; **no "Determinate"
  string anywhere on the page** (grep 0 hits). Linux `--daemon`/`--no-daemon`; Sequoia `_nixbld1`
  fix points at NixOS/nix#10892.
- Two upstream channels: `nixos.org/nix/install` ≡ `channels.nixos.org/nix-latest/install`
  (4,724 B) = **scripted installer**: sha256-pinned `nix-2.36.1-<system>.tar.xz`, unpacked and its
  `install` run — **no receipt**, manual uninstall. `channels.nixos.org/nix-latest/nix-installer`
  (10,647 B) = stub that fetches the **NG binary installer**.
- **NixOS/nix-installer** (github, read 2026-12-21): "the official Nix installer maintained by the
  NixOS community and the Nix team", explicitly different from Determinate's and from the scripted
  installer; LGPL-2.1, 406 stars, pushed 2026-12-17; releases 2.35.4 (2026-10-23) ship
  `nix-installer-aarch64-darwin`, `-aarch64-linux`, `-x86_64-linux`, `.sh`, SHA256SUMS; one-liner
  `curl -sSfL https://channels.nixos.org/nix-latest/nix-installer | sh -s -- install`
  (`--enable-flakes`); macOS aarch64 multi-user, "Stable (see note)". Defaults: `--init launchd`,
  gid 350, 32 `_nixbld` users, `--no-modify-profile` true, `--ssl-cert-file`, `--no-start-daemon`;
  keeps a **receipt**, planners, best-effort reversion. `uninstall [RECEIPT]` defaults to
  `/nix/receipt.json`.
- **Determinate** is now a separate product: `install.determinate.systems/nix` → 307 →
  `/nix/tag/v3.25.0` (2026-12-21); `DeterminateSystems/nix-installer` 3,737 stars, LGPL-2.1,
  pushed 2026-12-20. nixos.org no longer links it.
- **This host** is on the upstream NG installer: `nix-installer 2.36.1 (Nix 2.36.1)`,
  `/nix/receipt.json` 39,212 B (`version` 2.36.1, planner `macos`, 9 actions: create_nix_volume →
  APFS volume `nix` + `/etc/synthetic.conf` + `org.nixos.darwin-store`; provision_nix;
  create_users_and_group gid 350 + 32 users; set_tmutil_exclusions; configure_nix (shell hooks);
  configure_remote_building (`/etc/zshenv`); place_nix_configuration (`/etc/nix/nix.conf`,
  `nix.custom.conf`); create_nix_hook_service; create_upstream_init_service), header
  "Generated by https://github.com/NixOS/nix-installer". LaunchDaemons: `org.nixos.darwin-store`,
  `org.nixos.nix-daemon`, `systems.determinate.nix-installer.nix-hook` (label still Determinate's).
  Hooks: `/etc/zshrc`, `/etc/bashrc`, `/etc/bash.bashrc`, `/etc/zsh/zshrc`, `/etc/profile.d/nix.sh`,
  `/opt/homebrew/etc/fish/conf.d/nix.fish`. `/nix` volume 460 GB, ~1.5 GB used.
- **nix-darwin README (2026-12-21)**: Apple silicon + Nix or Lix only; "26.05 was the last release
  to support Intel Macs"; "As the official Nix installer does not include an automated uninstaller
  … we recommend using the Lix installer"; "nix-darwin manages the Nix installation by default and
  will default to upstream Nix"; flakes recommended; no installer — `sudo nix run
  nix-darwin/master#darwin-rebuild -- switch`, then `sudo darwin-rebuild switch`; flake lives in
  `/etc/nix-darwin` (or `~/.nixpkgs`), `darwinConfigurations."$(scutil --get LocalHostName)"`.
- `nix.enable` (default true): nix-darwin manages Nix, the `nix-daemon` launchd job and
  `/etc/nix/nix.conf` (`environment.etc."nix/nix.conf"` with `knownSha256Hashes`; activation
  **aborts** if `/etc/nix/nix.custom.conf` holds custom settings — the check is in
  `modules/nix/default.nix`). With it on, the installer receipt no longer describes the live state.
- **networking options (35 of 1,167 ids)**: `networking.dns` (list of string, default `[]`,
  example `["8.8.8.8" "8.8.4.4" …]`), `networking.search`, `networking.knownNetworkServices`
  (example `["Wi-Fi" "Ethernet Adaptor" "Thunderbolt Ethernet"]`), `hostName`/`computerName`/
  `localHostName` (`scutil --set`), `domain`, `fqdn`, `dhcpClientId`, `wakeOnLan.enable`
  (`systemsetup -setWakeOnNetworkAccess`), `applicationFirewall.{enable,enableStealthMode,
  allowSigned,allowSignedApp,blockAllIncoming}`, `wg-quick.interfaces.<name>.{address,dns,mtu,
  listenPort,peers…}`; **no proxy option**. Implementation is commands, not files:
  `networksetup -setdnsservers <svc> …`, `-setsearchdomains`, `-setdhcp` per
  `knownNetworkServices` (warns if empty). `/etc/resolv.conf` is never written.
- `system.defaults` → `defaults write <domain> <key> <value>`: user domains
  `~<system.primaryUser>/Library/Preferences/<domain>.plist` (ByHost for e.g. controlcenter),
  system `/Library/Preferences/com.apple.loginwindow`, `/Library/Preferences/SystemConfiguration/
  com.apple.smb.server`, `com.apple.SoftwareUpdate`; `NSGlobalDomain`; escape hatches
  `CustomUserPreferences` / `CustomSystemPreferences` (open submodules). `system.primaryUser`
  (null or string, "transition mechanism"), `system.stateVersion` (int 1–7, default 7).
- **launchd** (249 ids): `launchd.daemons.<name>` → copies plist to `/Library/LaunchDaemons/
  <target>` + `launchctl load -w`; `launchd.user.agents.<name>` → `~<user>/Library/LaunchAgents/
  <name>.plist`, loaded via `launchctl asuser <uid> sudo --user=<user> -- launchctl load -w`
  (`modules/system/launchd.nix`). Sub-options: `command`, `script`, `path`, `environment`,
  `serviceConfig` (full `launchd.plist` keys incl. `KeepAlive`, `RunAtLoad`, `StartInterval`,
  `ExitTimeOut`, `HardResourceLimits.CPU`, `AbandonProcessGroup`, `EnvironmentVariables`).
- **Option docs**: nix-darwin `manual/index.html` 1,232,820 B, **1,167** `id="opt-…"` entries
  (domains: services 306, system 255, launchd 249, programs 106, homebrew 61, nix 55, environment
  37, networking 35, users 20, security 19); each: Type, Default, Example, Declared by
  (`modules/…`). JSON is a `nixosOptionsDoc` build (`doc/manual/default.nix`, `optionsJSON`), exposed
  as `jobs.<system>.docs.optionsJSON` in the flake; `/manual/options.json` is **404**. `darwin-option
  <option>` evaluates the same docs.
- **home-manager**: manual is mdBook — `options.xhtml` redirects to `options/home-manager/
  index.html` (TOC, 36 links); option anchors `id="opt-…"` sit on per-module pages
  (`options/home-manager/programs/git.html`, 22 ids). `options.json` is a 404 at all five paths
  tried; it only exists as the `nixosOptionsDoc` artifact (`docs/default.nix` `buildOptionsDocs` →
  `hmOptionsDocs.optionsJSON`, path `share/doc/home-manager/options.json`). Counts only from
  search.nixos.org (5,630 HM, 1,165 darwin, round 10).
- **Option → target, verified from module bodies**: `programs.git` → `xdg.configFile."git/config"`,
  `"git/ignore"`, `"git/attributes"` (`modules/programs/git.nix:386`); `programs.ssh` →
  `home.file.".ssh/config"` (`ssh.nix:845`); darwin `networking.*` → `networksetup/scutil` commands;
  `system.defaults.*` → `defaults write`; `launchd.*` → plist + `launchctl`; `environment.etc` →
  `/etc/<name>`. Mapping is a per-module parse, as round 10 found.

## (a) `net.*` cells

| Cell | Example | Source (macOS / Linux) | Rate | Permission |
|---|---|---|---|---|
| `net.iface.<dev>.{addr,addr6,mac,mtu,state,prefix}` | `net.iface.en0.addr` | `ifconfig`/`system_profiler SPNetworkDataType -json` / `ip -j addr` | 5 s or event | none |
| `net.link.<dev>.{rx,tx}` | bytes, packets, errors | `netstat -I en0 -b` / `ip -j -s link` | 1–5 s visible | none |
| `net.route.default.{gw,dev}`; `net.routes` | gateway 10.0.1.1, en0 | `route -n get default`, `netstat -rn -anv` / `ip route` (text; no JSON) | 10 s | none |
| `net.dns.{servers,search,resolver[]}` | nameserver, domain, if_index, flags | `scutil --dns` / `resolvectl status`, `/etc/resolv.conf` | 30 s | none |
| `net.dns.system.{servers,search}` | configured per service | `networksetup -getdnsservers` / `nmcli -t -f IP4.DNS` | 60 s | none |
| `net.port.listen[]` | `{proto,addr,port,pid,proc,uid}` | `lsof -nP -iTCP -sTCP:LISTEN` / `ss -tulpn` | 10 s | own sockets only unprivileged; root for all |
| `net.conns[]` | state, local→remote, bytes | `lsof -i -nP -F pcnPT` / `ss -tnp` (+`/proc/net/tcp`) | 5 s | own only unprivileged |
| `net.proc.<pid>.{rx,tx}` | mDNSResponder 121 MB in | `nettop -L 1 -P -J` / `nethogs`, `/proc/<pid>/net` (ns) | 2 s | none (nettop shows daemons) |
| `net.proxy.{http,https,socks,pac,exceptions}` | `*.local`, `169.254/16` | `scutil --proxy`, `networksetup -get*proxy` / `gsettings`, env planes | 60 s | none |
| `net.env.proxy.*` | `HTTP_PROXY` etc. | `env` planes (§17) | per shell | none |
| `net.firewall.{state,rules}` | enabled, rule text | `pfctl -s info -s rules` / `nft -j list ruleset`, `iptables -S` | 60 s | **root** |
| `net.neigh[]` | IPv6/MAC, netif | `ndp -an`, `arp -an` / `ip -j neigh` | 30 s | none |
| `net.dhcp.lease` | yiaddr, router, DNS, lease | `ipconfig getpacket en0` / `networkctl --json=`, `nmcli -t` | 60 s | none |
| `net.wifi.{ssid,...}` | — | `system_profiler SPAirPortDataType -json` (7.5 s); `wdutil` / `iw dev`, `nmcli -t` | 60 s, never prompt path | SSID may need Location (UNVERIFIED) |
| `net.host.{hostname,domain,network}` | localHostName | `scutil --get`, `hostname -f` | 60 s | none |
| `net.addr.local.<dev>` | 10.0.1.6 | `ifconfig` / `ip -j addr` | 30 s | none |
| `net.addr.public` | v4/v6 + asn | probe (ifconfig.co/json, ipinfo…) | **opt-in**, 5 min | third-party disclosure |
| `net.probe.dns.<name>` | A/AAAA/MX/TXT | `dig`/`dog`/`resolvectl query` | on demand | none |
| `net.probe.http.<url>` | status, remote_ip, timings | `curl -w` / `xh` | on demand | none |
| `net.probe.tls.<host>` | issuer, notAfter, chain | `openssl s_client | x509 -dates`; rustls/hickory | on demand | none |
| `net.probe.reach.<host>:<port>` | open/closed, rtt | `nc -vz -w 3`, `ping`, `traceroute`, `mtr` | on demand | none (ICMP may be filtered) |
| `net.reconfig.*` (writes) | dns, proxy, hosts | plan only: `networksetup -setdnsservers`, `gsettings set` | — | admin for some |

## (b) Tools

| Tool | Licence | For |
|---|---|---|
| dig (BIND 9) | ISC (9.10.6, Apple) / MPL-2.0 ≥9.16 | DNS queries, `+short` |
| drill (ldns) | BSD-3-Clause | DNS, DNSSEC |
| kdig (knot) | GPL-3.0 (UNVERIFIED) | DNS, `+json` (UNVERIFIED) |
| dog | **EUPL-1.2** (repo quiet since 2024-05) | DNS, JSON |
| whois | GPL-2.0 (Debian) | registration data |
| curl | curl licence (MIT-like) | HTTP, `--json`, `-w`, TLS |
| wget | GPL-3.0 | HTTP fetch |
| httpie | BSD-3-Clause | JSON-first HTTP |
| xh | MIT | HTTP, fast |
| nmap (+ncat) | **NPSL v0.95** (not OSI; OEM clause) | port scan, `net.scan` optional |
| nc | BSD (Apple/OpenBSD) · NPSL (ncat) | reachability, listen |
| socat | GPL-2.0 (UNVERIFIED repo) | socket plumbing |
| ping / traceroute | iputils GPL-2.0+ · Apple BSD | reachability, path |
| mtr | GPL-2.0 | path + loss |
| openssl | Apache-2.0 (3.x) / LibreSSL here | TLS probe, cert dates |
| hickory-dns | MIT or Apache-2.0 | Rust resolver |
| certifi | MPL-2.0 (UNVERIFIED) | CA bundle for Python |
| mkcert | BSD-3-Clause | local dev CA |
| speedtest-cli | Apache-2.0 (stale) · Ookla CLI proprietary · Cloudflare web (meta 403 here) | bandwidth |
| pfctl / nft / iptables | Apple BSD / GPL-2.0 | firewall read (root) |

## (c) Install / uninstall reality

Upstream in Dec 2026 = **NixOS/nix-installer** (receipted, `uninstall`) or the **scripted
installer** at `nixos.org/nix/install` (no receipt, manual: restore `/etc/*.backup-before-nix`,
`launchctl unload` both plists, `rm /Library/LaunchDaemons/org.nixos.*`, delete `/etc/nix`,
`/nix`, `synthetic.conf` entry, 32 users + `nixbld`, profile lines). Determinate is a third,
separate product. Host receipt at `/nix/receipt.json`; `nix-installer uninstall --no-confirm` reads
it. Ingestion of darwin/HM options as config knowledge: pull the option set (manual HTML ids,
search.nixos.org index, or `docs.optionsJSON`), store `name, type, default, example, description,
declarations[path,url]`, then a module-body pass attaches `writes[{kind: file|default|command|
plist, target, role}]` — this is where macOS differs from Linux: most darwin "config" is a
`networksetup`/`scutil`/`defaults write`/`launchctl` invocation, not a file.

## (d) Cautions

- Privileged reads are all-or-nothing here (no passwordless sudo); declare, never retry.
- Local Network prompt: exempt for Terminal/SSH CLI, launchd daemons, root; a GUI bundle is not.
- Public-IP probes disclose the client; IPv6 vs IPv4 answers differ per service; opt-in, timestamped.
- `netstat` on 27.3 has no TCP table and `-p` is statistics — ports must come from `lsof`/`nettop`.
- `lsof` unprivileged is own-user only → `net.port.listen` is partial; mark completeness.
- `ip -j route` does not exist (fix the §23.7 source column); `ss`/`nmcli` have no JSON.
- nix-darwin `nix.enable=true` rewrites `/etc/nix/nix.conf`, refuses custom `nix.custom.conf`, and
  owns the daemon → receipt drift; uninstalling Nix under nix-darwin breaks networking on macOS
  (installer quirks doc).
- nix-darwin is Apple-silicon only (Intel after 26.05 via `nix-darwin-26.05` + `nixpkgs-26.05-darwin`).
- V224 ("Determinate preferred") is superseded by C62.
