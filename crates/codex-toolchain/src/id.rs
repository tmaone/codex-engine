//! The toolchain id grammar (§11.2): `platform[-arch][-distro]-pkgset[-ext[...]]` with canonical
//! arch spellings, `linux-musl` as its own platform, and aliases normalised on the way in.

use std::fmt;

use serde::{Deserialize, Serialize};

/// The platform token.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Platform {
    /// macOS.
    Darwin,
    /// Linux with glibc.
    Linux,
    /// Linux with musl (a platform of its own).
    LinuxMusl,
    /// FreeBSD.
    Freebsd,
    /// Linux under WSL.
    Wsl,
}

impl Platform {
    /// The canonical spelling.
    pub fn name(self) -> &'static str {
        match self {
            Platform::Darwin => "darwin",
            Platform::Linux => "linux",
            Platform::LinuxMusl => "linux-musl",
            Platform::Freebsd => "freebsd",
            Platform::Wsl => "wsl",
        }
    }

    /// Parse a platform token.
    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "darwin" | "macos" => Some(Platform::Darwin),
            "linux" => Some(Platform::Linux),
            "linux-musl" | "musl" => Some(Platform::LinuxMusl),
            "freebsd" => Some(Platform::Freebsd),
            "wsl" | "wsl2" => Some(Platform::Wsl),
            _ => None,
        }
    }

    /// Whether a distro may follow this platform.
    pub fn linux_like(self) -> bool {
        matches!(self, Platform::Linux | Platform::LinuxMusl | Platform::Wsl)
    }

    /// The platform of the running host.
    pub fn host() -> Self {
        if cfg!(target_os = "macos") {
            Platform::Darwin
        } else if cfg!(target_env = "musl") {
            Platform::LinuxMusl
        } else if cfg!(target_os = "linux") {
            Platform::Linux
        } else if cfg!(target_os = "freebsd") {
            Platform::Freebsd
        } else {
            Platform::Linux
        }
    }
}

/// The architecture token (canonical: never `aarch64` or `amd64`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Arch {
    /// 64-bit ARM (`arm64`; `aarch64` is the alias).
    Arm64,
    /// 64-bit x86 (`x86_64`; `amd64` is the alias).
    X86_64,
    /// 32-bit ARM (`armv7`; `armv7l` is the alias).
    Armv7,
    /// 64-bit RISC-V.
    Riscv64,
}

impl Arch {
    /// The canonical spelling.
    pub fn name(self) -> &'static str {
        match self {
            Arch::Arm64 => "arm64",
            Arch::X86_64 => "x86_64",
            Arch::Armv7 => "armv7",
            Arch::Riscv64 => "riscv64",
        }
    }

    /// Parse an arch token, normalising aliases.
    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "arm64" | "aarch64" | "macarm64" => Some(Arch::Arm64),
            "x86_64" | "amd64" | "x86-64" | "x64" => Some(Arch::X86_64),
            "armv7" | "armv7l" | "armhf" => Some(Arch::Armv7),
            "riscv64" => Some(Arch::Riscv64),
            _ => None,
        }
    }

    /// The architecture of the running host.
    pub fn host() -> Self {
        if cfg!(target_arch = "aarch64") {
            Arch::Arm64
        } else if cfg!(target_arch = "x86_64") {
            Arch::X86_64
        } else if cfg!(target_arch = "arm") {
            Arch::Armv7
        } else if cfg!(target_arch = "riscv64") {
            Arch::Riscv64
        } else {
            Arch::X86_64
        }
    }
}

/// A Linux distribution family (linux only; docker containers are nested toolchains, not a distro).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Distro {
    /// Debian/Ubuntu.
    Debian,
    /// Fedora/RHEL.
    Fedora,
    /// Arch.
    Arch,
    /// Alpine.
    Alpine,
    /// openSUSE.
    Suse,
    /// Gentoo.
    Gentoo,
    /// NixOS.
    Nixos,
}

impl Distro {
    /// The canonical spelling.
    pub fn name(self) -> &'static str {
        match self {
            Distro::Debian => "debian",
            Distro::Fedora => "fedora",
            Distro::Arch => "arch",
            Distro::Alpine => "alpine",
            Distro::Suse => "suse",
            Distro::Gentoo => "gentoo",
            Distro::Nixos => "nixos",
        }
    }

    /// Parse a distro token (aliases: ubuntu/rhel → their family).
    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "debian" | "ubuntu" => Some(Distro::Debian),
            "fedora" | "rhel" | "centos" => Some(Distro::Fedora),
            "arch" | "archlinux" => Some(Distro::Arch),
            "alpine" => Some(Distro::Alpine),
            "suse" | "opensuse" | "sles" => Some(Distro::Suse),
            "gentoo" => Some(Distro::Gentoo),
            "nixos" => Some(Distro::Nixos),
            _ => None,
        }
    }
}

/// A package set member: `sys` or a native manager (resolution order, first wins).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Pkg {
    /// The system layer only, no package manager.
    Sys,
    /// Homebrew.
    Brew,
    /// Nix.
    Nix,
    /// apt.
    Apt,
    /// dnf.
    Dnf,
    /// pacman.
    Pacman,
    /// apk.
    Apk,
    /// zypper.
    Zypper,
    /// emerge.
    Emerge,
    /// MacPorts.
    Port,
}

impl Pkg {
    /// The canonical spelling.
    pub fn name(self) -> &'static str {
        match self {
            Pkg::Sys => "sys",
            Pkg::Brew => "brew",
            Pkg::Nix => "nix",
            Pkg::Apt => "apt",
            Pkg::Dnf => "dnf",
            Pkg::Pacman => "pacman",
            Pkg::Apk => "apk",
            Pkg::Zypper => "zypper",
            Pkg::Emerge => "emerge",
            Pkg::Port => "port",
        }
    }

    /// Parse a package token.
    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "sys" => Some(Pkg::Sys),
            "brew" | "homebrew" => Some(Pkg::Brew),
            "nix" => Some(Pkg::Nix),
            "apt" | "apt-get" => Some(Pkg::Apt),
            "dnf" | "yum" => Some(Pkg::Dnf),
            "pacman" => Some(Pkg::Pacman),
            "apk" => Some(Pkg::Apk),
            "zypper" => Some(Pkg::Zypper),
            "emerge" => Some(Pkg::Emerge),
            "port" | "macports" => Some(Pkg::Port),
            _ => None,
        }
    }

    /// The simulate-mode arguments of this manager (§11.3).
    pub fn simulate(self) -> Option<&'static str> {
        match self {
            Pkg::Sys | Pkg::Port => None,
            Pkg::Brew => Some("install -n"),
            Pkg::Nix => Some("build --dry-run"),
            Pkg::Apt => Some("-s"),
            Pkg::Dnf => Some("--assumeno"),
            Pkg::Pacman => Some("--print"),
            Pkg::Apk => Some("--simulate"),
            Pkg::Zypper => Some("--dry-run"),
            Pkg::Emerge => Some("-p"),
        }
    }

    /// Whether this manager is rootless by default (nix, brew, uv only).
    pub fn rootless(self) -> bool {
        matches!(self, Pkg::Brew | Pkg::Nix | Pkg::Port)
    }
}

/// A parsed toolchain id.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ToolchainId {
    /// The platform.
    pub platform: Platform,
    /// The architecture when named.
    #[serde(default)]
    pub arch: Option<Arch>,
    /// The distro family (linux only).
    #[serde(default)]
    pub distro: Option<Distro>,
    /// The package set in resolution order.
    pub pkgs: Vec<Pkg>,
    /// The enabled extension families, sorted.
    #[serde(default)]
    pub ext: Vec<String>,
}

impl ToolchainId {
    /// Parse an id; aliases are normalised to the canonical spelling.
    pub fn parse(text: &str) -> Result<Self, String> {
        let text = text.trim();
        if text.is_empty() {
            return Err("empty toolchain id".to_string());
        }
        let (base, ext) = match text.find("-ext[") {
            Some(pos) => {
                let rest = &text[pos + 5..];
                let Some(inner) = rest.strip_suffix(']') else {
                    return Err(format!("unterminated extension list in `{text}`"));
                };
                let mut families: Vec<String> = inner
                    .split(',')
                    .map(|f| f.trim().to_string())
                    .filter(|f| !f.is_empty())
                    .collect();
                if families.is_empty() {
                    return Err(format!("`{text}` names an empty extension list"));
                }
                families.sort();
                families.dedup();
                (&text[..pos], Some(families))
            }
            None => (text, None),
        };

        let mut tokens: Vec<&str> = base.split('-').collect();
        if tokens.is_empty() {
            return Err(format!("`{text}` has no platform"));
        }
        let (platform, consumed) =
            if tokens[0] == "linux" && tokens.get(1).is_some_and(|t| *t == "musl") {
                (Platform::LinuxMusl, 2)
            } else {
                match Platform::parse(tokens[0]) {
                    Some(platform) => (platform, 1),
                    None => return Err(format!("unknown platform `{}` in `{text}`", tokens[0])),
                }
            };
        tokens.drain(..consumed);

        let mut arch = None;
        let mut distro = None;
        if let Some(first) = tokens.first()
            && let Some(parsed) = Arch::parse(first)
        {
            arch = Some(parsed);
            tokens.remove(0);
        }
        if let Some(first) = tokens.first()
            && let Some(parsed) = Distro::parse(first)
        {
            if !platform.linux_like() {
                return Err(format!("`{text}` names a distro on a non-linux platform"));
            }
            distro = Some(parsed);
            tokens.remove(0);
        }
        if tokens.is_empty() {
            return Err(format!("`{text}` has no package set"));
        }
        // The package set is the remaining tokens joined by '-'; `+` separates members.
        let pkgset = tokens.join("-");
        let mut pkgs: Vec<Pkg> = Vec::new();
        for name in pkgset.split('+') {
            if name.is_empty() {
                return Err(format!("`{text}` has an empty package in its package set"));
            }
            match Pkg::parse(name) {
                Some(pkg) => {
                    if !pkgs.contains(&pkg) {
                        pkgs.push(pkg);
                    }
                }
                None => return Err(format!("unknown package manager `{name}` in `{text}`")),
            }
        }
        if pkgs.is_empty() {
            return Err(format!("`{text}` has no package set"));
        }
        if pkgs.contains(&Pkg::Sys) && pkgs.len() > 1 {
            return Err(format!("`{text}` combines `sys` with a package manager"));
        }
        if let Some(distro) = distro {
            let expected = match distro {
                Distro::Debian => Pkg::Apt,
                Distro::Fedora => Pkg::Dnf,
                Distro::Arch => Pkg::Pacman,
                Distro::Alpine => Pkg::Apk,
                Distro::Suse => Pkg::Zypper,
                Distro::Gentoo => Pkg::Emerge,
                Distro::Nixos => Pkg::Nix,
            };
            // The native manager of the distro should appear unless the set is `sys` or nix-only.
            if !pkgs.contains(&expected) && !pkgs.contains(&Pkg::Nix) && !pkgs.contains(&Pkg::Sys) {
                return Err(format!(
                    "`{text}` names {} but not its native manager `{}`",
                    distro.name(),
                    expected.name()
                ));
            }
        }
        Ok(ToolchainId {
            platform,
            arch,
            distro,
            pkgs,
            ext: ext.unwrap_or_default(),
        })
    }

    /// The canonical spelling: `platform[-arch][-distro]-pkgset[-ext[...]]`.
    pub fn canonical(&self) -> String {
        let mut out = self.platform.name().to_string();
        if let Some(arch) = self.arch {
            out.push('-');
            out.push_str(arch.name());
        }
        if let Some(distro) = self.distro {
            out.push('-');
            out.push_str(distro.name());
        }
        out.push('-');
        out.push_str(
            &self
                .pkgs
                .iter()
                .map(|pkg| pkg.name())
                .collect::<Vec<_>>()
                .join("+"),
        );
        if !self.ext.is_empty() {
            let mut families = self.ext.clone();
            families.sort();
            out.push_str(&format!("-ext[{}]", families.join(",")));
        }
        out
    }

    /// The id with an extension family enabled or disabled (`ext[family]`).
    pub fn with_ext(&self, family: &str, enabled: bool) -> Self {
        let mut next = self.clone();
        next.ext.retain(|f| f != family);
        if enabled {
            next.ext.push(family.to_string());
            next.ext.sort();
        }
        next
    }

    /// The host's id with the package managers found on `PATH`.
    pub fn host(path_var: &str) -> Self {
        let mut pkgs = Vec::new();
        for (tool, pkg) in [
            ("brew", Pkg::Brew),
            ("nix", Pkg::Nix),
            ("apt-get", Pkg::Apt),
            ("dnf", Pkg::Dnf),
            ("pacman", Pkg::Pacman),
            ("apk", Pkg::Apk),
            ("zypper", Pkg::Zypper),
            ("emerge", Pkg::Emerge),
            ("port", Pkg::Port),
        ] {
            if crate::model::on_path(tool, path_var) {
                pkgs.push(pkg);
            }
        }
        if pkgs.is_empty() {
            pkgs.push(Pkg::Sys);
        }
        ToolchainId {
            platform: Platform::host(),
            arch: Some(Arch::host()),
            distro: None,
            pkgs,
            ext: Vec::new(),
        }
    }
}

impl fmt::Display for ToolchainId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.canonical())
    }
}
