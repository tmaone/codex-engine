#!/usr/bin/env python3
"""probes/capabilities/capcensus_dev_src.py — curated (T5) source for the DEVELOPMENT
landscape capability census (2-R78, protocol 34 §4).

Contents
  DEV_TOOLS          the development tool inventory (tool -> role, primary capability). A tool's
                     primary capability is a candidate that the builder confirms by the card
                     record; it is not a fact on its own.
  TOOL_SUFFIX        target-prefixed / versioned aliases of the inventory tools (cross toolchains
                     such as aarch64-linux-gnu-gcc-14, gcc-ar, llvm-nm)
  VERBS / OBJECTS    the dev verb and object lexicons (extract() reads a verb x object pair out of
                     a synopsis or a sub-command short)
  CLASSES            the designed development capability classes: id, verb, object, definition,
                     origin (reuse-programs = an id already defined in CAPCENSUS-programs;
                     reuse-89 = the protocol 31 curated set; new = additive), pairs owned
  TOKEN_CLASS        per-tool sub-command token -> class (the captured command list is the
                     evidence; used where the sub-command carries no short)
  OPTION_ACTIONS     per-tool option label -> class (option-action candidates)

Nothing here is a fact: every candidate is confirmed by the builder against the dev card store
(has_summary / has_subcommand / has_option records in the claim ledger).
"""
from __future__ import annotations

import re

# --------------------------------------------------------------------------- tool inventory
# name -> (role, primary capability or None). None = multi-verb tool whose memberships come from
# its sub-command tokens / lexicon phrases only (git, svn, scalar …).
DEV_TOOLS = {
    # compilers
    "gcc": ("compiler", "capability:compile-source"),
    "g++": ("compiler", "capability:compile-source"),
    "c++": ("compiler", "capability:compile-source"),
    "cc": ("compiler", "capability:compile-source"),
    "c89-gcc": ("compiler", "capability:compile-source"),
    "c99-gcc": ("compiler", "capability:compile-source"),
    "clang": ("compiler", "capability:compile-source"),
    "clang++": ("compiler", "capability:compile-source"),
    "swiftc": ("compiler", "capability:compile-source"),
    "swift": ("compiler", "capability:compile-source"),
    # preprocessor / macro processor
    "cpp": ("preprocessor", "capability:preprocess-source"),
    "m4": ("preprocessor", "capability:preprocess-source"),
    # assembler
    "as": ("assembler", "capability:assemble-object"),
    # linker and link helpers
    "ld": ("linker", "capability:link-binary"),
    "ld.bfd": ("linker", "capability:link-binary"),
    "ld.gold": ("linker", "capability:link-binary"),
    "libtool": ("link-helper", "capability:link-binary"),
    "lipo": ("link-helper", "capability:link-binary"),
    "install_name_tool": ("link-helper", "capability:link-binary"),
    # binutils
    "ar": ("binutils", "capability:archive-object"),
    "gcc-ar": ("binutils", "capability:archive-object"),
    "eu-ar": ("binutils", "capability:archive-object"),
    "ranlib": ("binutils", "capability:archive-object"),
    "gcc-ranlib": ("binutils", "capability:archive-object"),
    "eu-ranlib": ("binutils", "capability:archive-object"),
    "nm": ("binutils", "capability:symbols-list"),
    "gcc-nm": ("binutils", "capability:symbols-list"),
    "llvm-nm": ("binutils", "capability:symbols-list"),
    "eu-nm": ("binutils", "capability:symbols-list"),
    "c++filt": ("binutils", "capability:symbols-list"),
    "objdump": ("binutils", "capability:inspect-object-file"),
    "llvm-objdump": ("binutils", "capability:inspect-object-file"),
    "eu-objdump": ("binutils", "capability:inspect-object-file"),
    "readelf": ("binutils", "capability:inspect-object-file"),
    "eu-readelf": ("binutils", "capability:inspect-object-file"),
    "llvm-readelf": ("binutils", "capability:inspect-object-file"),
    "size": ("binutils", "capability:inspect-object-file"),
    "otool": ("binutils", "capability:inspect-object-file"),
    "strip": ("binutils", "capability:strip-symbols"),
    "eu-strip": ("binutils", "capability:strip-symbols"),
    "llvm-strip": ("binutils", "capability:strip-symbols"),
    "strings": ("binutils", "capability:strings-extract"),
    "addr2line": ("binutils", "capability:debug-program"),
    "eu-addr2line": ("binutils", "capability:debug-program"),
    "atos": ("binutils", "capability:debug-program"),
    "dsymutil": ("binutils", "capability:debug-program"),
    "gcov": ("coverage", "capability:measure-coverage"),
    "gcov-dump": ("coverage", "capability:measure-coverage"),
    "gcov-tool": ("coverage", "capability:measure-coverage"),
    "gprof": ("profiler", "capability:profile-program"),
    # build systems and build configuration
    "make": ("build", "capability:build-project"),
    "gmake": ("build", "capability:build-project"),
    "cmake": ("build", "capability:build-project"),
    "meson": ("build", "capability:build-project"),
    "ninja": ("build", "capability:build-project"),
    "xcodebuild": ("build", "capability:build-project"),
    "swift-build": ("build", "capability:build-project"),
    "autoconf": ("build-config", "capability:configure-build"),
    "automake": ("build-config", "capability:configure-build"),
    "aclocal": ("build-config", "capability:configure-build"),
    "autoheader": ("build-config", "capability:configure-build"),
    "autoreconf": ("build-config", "capability:configure-build"),
    "libtoolize": ("build-config", "capability:configure-build"),
    "bison": ("parser-gen", "capability:generate-parser"),
    "yacc": ("parser-gen", "capability:generate-parser"),
    "flex": ("parser-gen", "capability:generate-parser"),
    "lex": ("parser-gen", "capability:generate-parser"),
    "pkg-config": ("dep-resolve", "capability:resolve-dependency"),
    "pkgconf": ("dep-resolve", "capability:resolve-dependency"),
    # version control (multi-verb: members from the sub-command tokens)
    "git": ("vcs", None),
    "svn": ("vcs", None),
    "scalar": ("vcs", None),
    "gitk": ("vcs", None),
    # language / dependency package managers
    "pip": ("lang-pkg", "capability:install-dependency"),
    "pip3": ("lang-pkg", "capability:install-dependency"),
    "cpan": ("lang-pkg", "capability:install-dependency"),
    "nix-env": ("lang-pkg", "capability:install-dependency"),
    "nix-build": ("lang-pkg", "capability:package-artifact"),
    "nix-shell": ("lang-pkg", "capability:install-dependency"),
    "nix-instantiate": ("lang-pkg", "capability:resolve-dependency"),
    "swift-package": ("lang-pkg", "capability:install-dependency"),
    # test runners
    "ctest": ("test", "capability:run-tests"),
    "prove": ("test", "capability:run-tests"),
    "swift-test": ("test", "capability:run-tests"),
    "xctest": ("test", "capability:run-tests"),
    # formatters
    "clang-format": ("format", "capability:format-code"),
    "indent": ("format", "capability:format-code"),
    # debuggers / diagnostics
    "gdb": ("debugger", "capability:debug-program"),
    "lldb": ("debugger", "capability:debug-program"),
    "leaks": ("debugger", "capability:debug-program"),
    "heap": ("debugger", "capability:debug-program"),
    "malloc_history": ("debugger", "capability:debug-program"),
    "vmmap": ("debugger", "capability:debug-program"),
    "sample": ("debugger", "capability:debug-program"),
    "strace": ("tracer", "capability:trace-program"),
    "ltrace": ("tracer", "capability:trace-program"),
    "dtrace": ("tracer", "capability:trace-program"),
    "xctrace": ("tracer", "capability:trace-program"),
    # profilers
    "perf": ("profiler", "capability:profile-program"),
    "valgrind": ("profiler", "capability:profile-program"),
    "callgrind_annotate": ("profiler", "capability:profile-program"),
    # packagers
    "dpkg-buildpackage": ("packager", "capability:package-artifact"),
    "dpkg-deb": ("packager", "capability:package-artifact"),
    "dpkg-source": ("packager", "capability:package-artifact"),
    "makepkg": ("packager", "capability:package-artifact"),
    "fakeroot": ("packager", "capability:package-artifact"),
    # signing
    "gpg": ("signer", "capability:sign-artifact"),
    "gpg2": ("signer", "capability:sign-artifact"),
    "gpgv": ("signer", "capability:sign-artifact"),
    "rpmsign": ("signer", "capability:sign-artifact"),
    # publishing / notarization
    "altool": ("publisher", "capability:publish-artifact"),
    "notarytool": ("publisher", "capability:publish-artifact"),
    "stapler": ("publisher", "capability:publish-artifact"),
    # documentation and symbol indexing
    "doxygen": ("doc", "capability:generate-docs"),
    "help2man": ("doc", "capability:generate-docs"),
    "texi2any": ("doc", "capability:generate-docs"),
    "makeinfo": ("doc", "capability:generate-docs"),
    "ctags": ("index", "capability:index-symbols"),
    "cscope": ("index", None),
    # message translation (i18n)
    "gettext": ("i18n", "capability:translate-messages"),
    "xgettext": ("i18n", "capability:translate-messages"),
    "msgmerge": ("i18n", "capability:translate-messages"),
    "msgfmt": ("i18n", "capability:translate-messages"),
    "po4a": ("i18n", "capability:translate-messages"),
    "autopoint": ("i18n", "capability:translate-messages"),
    "gettextize": ("i18n", "capability:translate-messages"),
}
# target-prefixed / versioned aliases of an inventory tool: aarch64-linux-gnu-gcc-14, gcc-ar-15,
# aarch64-alpine-linux-musl-gcc-ranlib …  (canonical = the matched suffix token)
TOOL_SUFFIX = re.compile(
    r"(gcc-ranlib|gcc-ar|gcc-nm|gcov-dump|gcov-tool|llvm-objdump|llvm-readelf|llvm-strip|"
    r"llvm-ar|llvm-nm|addr2line|objdump|readelf|ranlib|gprof|gcov|strip|gcc|g\+\+|clang|cc|ar|as|ld)$")
VERSION_SUFFIX = re.compile(r"(-\d+(\.\d+)*)+$")
ARCH_PREFIX = re.compile(r"^(aarch64|x86_64|i[3-6]86|arm|armv[0-9]+\w*|armhf|riscv64|powerpc\w*|ppc\w*|s390x|mips\w*|loongarch64|sparc\w*|m68k|hppa|alpha)([-_]|$)")


def canonical(name: str):
    """Return (canonical tool, explicit?) for a program name; (None, False) when not a dev tool."""
    if name in DEV_TOOLS:
        return name, True
    base = VERSION_SUFFIX.sub("", name)
    if base in DEV_TOOLS:
        return base, True
    m = TOOL_SUFFIX.search(base)
    if m:
        prefix = base[:m.start()]
        # only a cross-toolchain target prefix (aarch64-linux-gnu-, aarch64-alpine-linux-musl- …)
        if ARCH_PREFIX.match(prefix) and ("linux" in prefix or "none" in prefix or "apple" in prefix
                                         or "darwin" in prefix):
            tok = m.group(1)
            tok = {"llvm-ar": "ar", "llvm-nm": "nm"}.get(tok, tok)
            if tok in DEV_TOOLS:
                return tok, False
    return None, False


# --------------------------------------------------------------------------- dev lexicons
VERBS = {
    "preprocess": r"\bpreprocess(or|es|ing)?\b",
    "compile": r"\b(compil(e|es|er|ers|ing|ation))\b",
    "assemble": r"\b(assembl(e|es|er|ers|ing))\b",
    "link": r"\b(link|links|linker|linkage)\b",
    "archive": r"\barchiv(e|es|er|ers|ing)\b",
    "configure": r"\b(configur(e|es|ing|ation) scripts?|configur(e|es|ing|ation)|configure)\b",
    "generate": r"\b(generat(e|es|ing)|generator)\b",
    "maintain": r"\b(maintain|maintains|regenerate|update)\b",
    "build": r"\b(build|builds|builder|building)\b",
    "test": r"\b(test|tests|testing)\b",
    "check": r"\b(check|checks|verify|verifies|validate|validates)\b",
    "lint": r"\b(lint|lints|linter|static analysis|static analy[sz]er|diagnos\w*)\b",
    "format": r"\b(format|formats|formatter|formatting|indents?)\b",
    "debug": r"\b(debug|debugs|debugger|debugging)\b",
    "trace": r"\b(trace|traces|tracer|tracing|track|tracks)\b",
    "profile": r"\b(profil(e|es|er|ing)|performance (analysis|monitoring|counter)s?|call graph)\b",
    "measure": r"\bmeasur(e|es)\b",
    "pack": r"\b(pack|packs)\b",
    "sign": r"\b(sign|signs|signing)\b",
    "verify": r"\bverif(y|ies|ying)\b",
    "install": r"\b(install|installs)\b",
    "resolve": r"\b(resolv(e|es)|retriev\w*)\b",
    "run": r"\b(run|runs|running)\b",
    "commit": r"\b(commit|commits)\b",
    "stage": r"\b(add (?:file contents|changes) to the (?:index|staging area)|stage|stages)\b",
    "diff": r"\b(diff|diffs|differences?)\b",
    "branch": r"\bbranch(es)?\b",
    "merge": r"\b(merge|merges|merging|rebase|cherry-pick|revert|reappl\w*)\b",
    "push": r"\b(push|pushes)\b",
    "fetch": r"\b(fetch|fetches|download|downloads|pull|pulls)\b",
    "clone": r"\b(clone|clones)\b",
    "create": r"\b(create|creates|creating|initiali[sz]e|initiali[sz]es)\b",
    "show": r"\b(show|shows|display|displays|print|prints|list|lists|write|writes|dump|dumps)\b",
    "search": r"\b(search|searches|find|finds|look for)\b",
    "compare": r"\b(compare|compares|comparison)\b",
    "status": r"\bstatus\b",
    "switch": r"\b(switch|switches)\b",
    "remove": r"\b(delete|deletes|remove|removes|discard|discards)\b",
    "document": r"\b(document|documents|documentation)\b",
    "convert": r"\b(convert|converts|translate|translates|translation)\b",
    "extract": r"\b(extract|extracts)\b",
}
OBJECTS = [
    ("string-constant", r"\b(printable (?:strings|characters)|character sequences|printable character)\b"),
    ("symbol", r"\b(symbols?|symbol table|tag files?|tags files?|name list)\b"),
    ("signature", r"\b(signatures?|signing key|gpg signature|signatures?)\b"),
    ("coverage", r"\b(coverage|gcov)\b"),
    ("parser", r"\b(parsers?|parser generator|lexical analy[sz]ers?|scanners?|text-scanning|pattern-matching)\b"),
    ("message", r"\b(message catalogs?|translation|natural language message|messages?)\b"),
    ("dependency", r"\b(dependenc(y|ies)|deps?|module arguments|build dependency)\b"),
    ("test", r"\b(test|tests|testing|test suite|test bundle|tap harness)\b"),
    ("branch", r"\b(branches|branch|refs|ref|HEAD)\b"),
    ("tag", r"\btags?\b"),
    ("working-tree", r"\b(working tree|worktree|the index|staging area)\b"),
    ("commit", r"\b(commit|commits|revision|revisions|history|commit logs?|repository objects?)\b"),
    ("diff", r"\b(diff|diffs|differences?|changes|patch|patches)\b"),
    ("project", r"\b(projects?|workspaces?|schemes?|buildsystem|build system|build tree|codebase|nix expressions?|derivations?)\b"),
    ("repo", r"\b(repositor(y|ies)|repo|repos|remotes?|upstream|git repositor\w*)\b"),
    ("process", r"\b(system calls?|syscalls?|library calls?|process|processes|signals?)\b"),
    ("program", r"\b(programs?|executables?)\b"),
    ("source", r"\b(source code|source file|source files|sources?|program text|code|grammar specification)\b"),
    ("object-file", r"\bobject files?\b"),
    ("binary", r"\b(binaries|binary|ELF|shared (?:objects?|libraries)|libraries|library|strippable files?|dynamically linked)\b"),
    ("package", r"\b(packages?|debian archives?|source package|binary package|\.deb|\.rpm|dpkg|rpm)\b"),
    ("archive", r"\b(archives?|static library)\b"),
    ("artifact", r"\b(artifacts?|releases?|distributables?|tickets?|app content|app bundles?|submissions?)\b"),
    ("doc", r"\b(documentation|docs|man pages?|texinfo|manuals?|documents?)\b"),
    ("config", r"\b(configuration scripts?|configuration|configure scripts?|makefiles?|makefile\.in|aclocal\.m4)\b"),
    ("build", r"\b(build|builds)\b"),
    ("file", r"\bfiles?\b"),
]
VERB_RE = {k: re.compile(v) for k, v in VERBS.items()}
OBJECT_RE = [(k, re.compile(v)) for k, v in OBJECTS]
SKIP_PHRASE = re.compile(r"^(no help|timeout:|usage[:.]|unknown|copyright|busybox v)", re.I)


def extract(phrase: str):
    """Read (verb, object) out of one English phrase; None when no verb or no object is recognised."""
    p = (phrase or "").strip().replace("\n", " ")
    if len(p) < 4 or SKIP_PHRASE.match(p):
        return None
    pl = p.lower()
    head = " ".join(pl.split()[:14])
    v, pos = None, None
    for k, rx in VERB_RE.items():
        m = rx.search(head)
        if m and (pos is None or m.start() < pos):
            pos, v = m.start(), k
    if v is None:
        return None
    for k, rx in OBJECT_RE:
        if rx.search(pl):
            return (v, k)
    return (v, "unspecified")


# --------------------------------------------------------------------------- dev classes
CLASSES = [
    # --- compile, preprocess, assemble, link, archive
    {"id": "capability:compile-source", "verb": "compile", "object": "source", "origin": "reuse-programs",
     "definition": "compile (preprocess, translate and optimise) a source file into an object file or executable",
     "pairs": [("compile", "unspecified"), ("compile", "source"), ("compile", "object-file"), ("compile", "binary")]},
    {"id": "capability:preprocess-source", "verb": "preprocess", "object": "source", "origin": "new",
     "definition": "preprocess a source file (macros, includes, conditionals) before compilation",
     "pairs": [("preprocess", "unspecified"), ("preprocess", "source"), ("preprocess", "file")]},
    {"id": "capability:assemble-object", "verb": "assemble", "object": "source", "origin": "new",
     "definition": "assemble an assembly source file into a relocatable object file",
     "pairs": [("assemble", "unspecified"), ("assemble", "source"), ("assemble", "object-file")]},
    {"id": "capability:link-binary", "verb": "link", "object": "binary", "origin": "new",
     "definition": "link object files and libraries into an executable or a shared library",
     "pairs": [("link", "unspecified"), ("link", "object-file"), ("link", "binary"), ("link", "library"),
               ("link", "symbol"), ("build", "library")]},
    {"id": "capability:archive-object", "verb": "archive", "object": "object-file", "origin": "new",
     "definition": "archive object files into a static library (ar archive) and index it",
     "note": "owns the pair (create, archive); the programs census binds that pair to capability:create-archive (tar) — the same English phrase names a different intent in the toolchain domain (recorded in cross_census_pair_collisions)",
     "pairs": [("create", "library"), ("create", "archive"), ("archive", "object-file"), ("archive", "unspecified"),
               ("archive", "archive")]},
    # --- build
    {"id": "capability:build-project", "verb": "build", "object": "project", "origin": "new",
     "merge": "extends curated capability:build-make (make-driven builds) to any build system",
     "definition": "build a project or target with a build system (make, cmake, meson, ninja, xcodebuild)",
     "pairs": [("build", "project"), ("build", "target"), ("build", "unspecified"), ("build", "program"),
               ("build", "derivation"), ("build", "source"), ("build", "build"), ("build", "file"),
               ("maintain", "program"), ("maintain", "project")]},
    {"id": "capability:configure-build", "verb": "configure", "object": "project", "origin": "new",
     "definition": "configure a build (generate configuration scripts, makefiles, build metadata)",
     "pairs": [("configure", "unspecified"), ("configure", "project"), ("configure", "source"),
               ("configure", "build"), ("configure", "file"), ("configure", "config"),
               ("generate", "config"), ("generate", "file"), ("generate", "build"), ("generate", "unspecified")]},
    {"id": "capability:generate-parser", "verb": "generate", "object": "parser", "origin": "new",
     "definition": "generate a parser or lexer from a grammar specification",
     "pairs": [("generate", "parser")]},
    # --- test, lint, format
    {"id": "capability:run-tests", "verb": "run", "object": "test", "origin": "new",
     "definition": "run a project's test suite",
     "pairs": [("run", "test"), ("test", "project"), ("test", "unspecified"), ("test", "test")]},
    {"id": "capability:lint-code", "verb": "lint", "object": "source", "origin": "new",
     "definition": "lint source code for defects and style (static analysis)",
     "pairs": [("lint", "source"), ("lint", "unspecified"), ("lint", "file"), ("lint", "object-file"),
               ("check", "source")]},
    {"id": "capability:format-code", "verb": "format", "object": "source", "origin": "new",
     "definition": "format source code to a style",
     "pairs": [("format", "source"), ("format", "unspecified"), ("format", "file")]},
    # --- debug, trace, profile, coverage
    {"id": "capability:debug-program", "verb": "debug", "object": "program", "origin": "new",
     "definition": "debug a program under a debugger or symboliser",
     "pairs": [("debug", "program"), ("debug", "unspecified"), ("debug", "binary"), ("debug", "file")]},
    {"id": "capability:trace-program", "verb": "trace", "object": "program", "origin": "new",
     "definition": "trace a program's system calls, library calls or probe events",
     "pairs": [("trace", "unspecified"), ("trace", "process"), ("trace", "program"), ("trace", "binary")]},
    {"id": "capability:profile-program", "verb": "profile", "object": "program", "origin": "new",
     "definition": "profile a program's runtime behaviour (counters, call graph, instrumentation)",
     "pairs": [("profile", "unspecified"), ("profile", "program"), ("profile", "binary"), ("profile", "process")]},
    {"id": "capability:measure-coverage", "verb": "measure", "object": "coverage", "origin": "new",
     "definition": "measure and report code coverage of a test run",
     "pairs": [("test", "coverage"), ("show", "coverage"), ("measure", "coverage")]},
    # --- package, sign, publish
    {"id": "capability:package-artifact", "verb": "package", "object": "artifact", "origin": "new",
     "definition": "build a distributable package or artifact (deb, rpm, pkg, nix derivation)",
     "pairs": [("build", "package"), ("pack", "package"), ("pack", "archive"), ("pack", "unspecified"),
               ("create", "package"), ("build", "artifact")]},
    {"id": "capability:sign-artifact", "verb": "sign", "object": "artifact", "origin": "new",
     "definition": "sign or verify a build artifact, package or release",
     "note": "adjacent to capability:sign-file (programs census, file-level signing) and curated capability:code-sign (macOS codesign is absent from the dev frame)",
     "pairs": [("sign", "unspecified"), ("sign", "package"), ("sign", "artifact"), ("sign", "file"),
               ("sign", "signature"), ("check", "signature"), ("verify", "signature")]},
    {"id": "capability:publish-artifact", "verb": "publish", "object": "artifact", "origin": "new",
     "definition": "publish or submit a build artifact to a distribution service",
     "pairs": []},
    # --- version control
    {"id": "capability:version-control-commit", "verb": "commit", "object": "commit", "origin": "reuse-programs",
     "definition": "record changes to a version-control repository",
     "pairs": [("commit", "unspecified"), ("commit", "repo"), ("create", "commit"), ("commit", "commit")]},
    {"id": "capability:version-control-stage", "verb": "stage", "object": "repo", "origin": "new",
     "definition": "stage file changes in the version-control index",
     "pairs": [("stage", "repo"), ("stage", "working-tree")]},
    {"id": "capability:version-control-diff", "verb": "diff", "object": "commit", "origin": "new",
     "definition": "show changes between commits, the index and the working tree",
     "pairs": [("diff", "repo"), ("diff", "commit"), ("diff", "file"), ("diff", "unspecified"), ("show", "diff"),
               ("compare", "commit"), ("compare", "file")]},
    {"id": "capability:version-control-branch", "verb": "branch", "object": "branch", "origin": "new",
     "definition": "list, create, switch or delete branches",
     "pairs": [("branch", "unspecified"), ("show", "branch"), ("create", "branch"), ("remove", "branch"),
               ("switch", "branch"), ("switch", "unspecified"), ("branch", "branch")]},
    {"id": "capability:version-control-merge", "verb": "merge", "object": "branch", "origin": "new",
     "definition": "merge, rebase or cherry-pick revisions and branches",
     "pairs": [("merge", "branch"), ("merge", "repo"), ("merge", "file"), ("merge", "unspecified"),
               ("merge", "commit"), ("merge", "process")]},
    {"id": "capability:version-control-push", "verb": "push", "object": "repo", "origin": "new",
     "definition": "publish commits and refs to a remote repository",
     "pairs": [("push", "repo"), ("push", "unspecified"), ("push", "commit")]},
    {"id": "capability:version-control-fetch", "verb": "fetch", "object": "repo", "origin": "new",
     "definition": "fetch or pull revisions from a remote repository",
     "pairs": [("fetch", "repo"), ("fetch", "unspecified"), ("fetch", "commit")]},
    {"id": "capability:version-control-clone", "verb": "clone", "object": "repo", "origin": "new",
     "definition": "clone a repository into a new directory",
     "pairs": [("clone", "repo"), ("clone", "unspecified"), ("clone", "working-tree")]},
    {"id": "capability:version-control-init", "verb": "create", "object": "repo", "origin": "new",
     "definition": "create (initialise) an empty version-control repository",
     "pairs": [("create", "repo"), ("create", "working-tree")]},
    {"id": "capability:version-control-status", "verb": "status", "object": "repo", "origin": "new",
     "definition": "show the status of the working tree and the index",
     "pairs": [("show", "working-tree"), ("status", "working-tree"), ("status", "repo"), ("status", "unspecified")]},
    {"id": "capability:version-control-log", "verb": "log", "object": "commit", "origin": "new",
     "definition": "show the commit history of a repository",
     "pairs": [("show", "commit")]},
    {"id": "capability:version-control-tag", "verb": "tag", "object": "commit", "origin": "new",
     "definition": "create, list or delete tags",
     "pairs": [("create", "tag"), ("show", "tag"), ("remove", "tag")]},
    # --- dependency management
    {"id": "capability:install-dependency", "verb": "install", "object": "dependency", "origin": "new",
     "definition": "install a language-level dependency or module (pip, cpan, nix-env, swift package)",
     "pairs": [("install", "dependency"), ("install", "package"), ("install", "unspecified")]},
    {"id": "capability:resolve-dependency", "verb": "resolve", "object": "dependency", "origin": "new",
     "definition": "resolve or query dependency versions, flags and lock files",
     "pairs": [("resolve", "dependency"), ("configure", "dependency")]},
    # --- binary inspection (protocol 31 curated ids)
    {"id": "capability:inspect-object-file", "verb": "show", "object": "object-file", "origin": "reuse-89",
     "definition": "display information from an object file or binary (headers, sections, symbols, disassembly)",
     "pairs": [("show", "object-file"), ("show", "binary")]},
    {"id": "capability:symbols-list", "verb": "show", "object": "symbol", "origin": "reuse-89",
     "definition": "list symbols of an object file or binary",
     "pairs": [("show", "symbol")]},
    {"id": "capability:strip-symbols", "verb": "remove", "object": "symbol", "origin": "reuse-89",
     "definition": "discard symbols and other data from an object file or binary",
     "pairs": [("remove", "symbol"), ("remove", "binary"), ("remove", "object-file")]},
    {"id": "capability:strings-extract", "verb": "extract", "object": "string-constant", "origin": "reuse-89",
     "definition": "extract the printable string constants of a file",
     "pairs": [("search", "string-constant"), ("show", "string-constant"), ("extract", "string-constant")]},
    # --- documentation, symbol indexing, i18n
    {"id": "capability:index-symbols", "verb": "index", "object": "source", "origin": "new",
     "definition": "build a symbol index (tag file) for source code",
     "pairs": [("generate", "symbol"), ("create", "symbol")]},
    {"id": "capability:generate-docs", "verb": "generate", "object": "doc", "origin": "new",
     "definition": "generate documentation from source or from a markup source",
     "pairs": [("generate", "doc"), ("convert", "doc"), ("document", "doc"), ("document", "unspecified")]},
    {"id": "capability:translate-messages", "verb": "translate", "object": "message", "origin": "new",
     "definition": "extract, merge, compile or translate program message catalogs",
     "pairs": [("compile", "message"), ("convert", "message"), ("extract", "message"), ("merge", "message")]},
]

# --------------------------------------------------------------------- sub-command token map (per tool)
# git tokens whose shorts are absent or weaker than the token itself; applied to the captured
# sub-command node of that tool (protocol 34 §4.2: the help command list is evidence).
TOKEN_CLASS = {
    "git": {
        "commit": "capability:version-control-commit",
        "add": "capability:version-control-stage",
        "stage": "capability:version-control-stage",
        "diff": "capability:version-control-diff",
        "diff-files": "capability:version-control-diff",
        "diff-index": "capability:version-control-diff",
        "diff-tree": "capability:version-control-diff",
        "branch": "capability:version-control-branch",
        "switch": "capability:version-control-branch",
        "checkout": "capability:version-control-branch",
        "merge": "capability:version-control-merge",
        "rebase": "capability:version-control-merge",
        "cherry-pick": "capability:version-control-merge",
        "revert": "capability:version-control-merge",
        "merge-base": "capability:version-control-merge",
        "push": "capability:version-control-push",
        "send-pack": "capability:version-control-push",
        "fetch": "capability:version-control-fetch",
        "pull": "capability:version-control-fetch",
        "clone": "capability:version-control-clone",
        "init-db": "capability:version-control-init",
        "init": "capability:version-control-init",
        "status": "capability:version-control-status",
        "log": "capability:version-control-log",
        "shortlog": "capability:version-control-log",
        "tag": "capability:version-control-tag",
        "mktag": "capability:version-control-tag",
    },
    "pip": {"install": "capability:install-dependency", "uninstall": "capability:install-dependency",
            "download": "capability:resolve-dependency", "wheel": "capability:resolve-dependency",
            "lock": "capability:resolve-dependency", "freeze": "capability:resolve-dependency"},
    "pip3": {"install": "capability:install-dependency", "uninstall": "capability:install-dependency",
             "download": "capability:resolve-dependency", "wheel": "capability:resolve-dependency",
             "lock": "capability:resolve-dependency", "freeze": "capability:resolve-dependency"},
    "swift-package": {"resolve": "capability:resolve-dependency", "update": "capability:resolve-dependency",
                      "show-dependencies": "capability:resolve-dependency"},
}

# --------------------------------------------------------------------- option-action candidates
# (tool, option label) -> class; the captured has_option record of that tool confirms the label.
OPTION_ACTIONS = {
    ("gcc", "test-coverage"): "capability:measure-coverage",
    ("gcc", "profile-arcs"): "capability:measure-coverage",
    ("gcc", "analyzer"): "capability:lint-code",
    ("gcc", "fanalyzer"): "capability:lint-code",
    ("ctest", "build-and-test"): "capability:run-tests",
    ("ctest", "test-command"): "capability:run-tests",
    ("cmake", "build"): "capability:build-project",
    ("meson", "tests"): "capability:run-tests",
    ("xcodebuild", "test"): "capability:run-tests",
    ("xcodebuild", "enablecodecoverage"): "capability:measure-coverage",
    ("xcodebuild", "exportarchive"): "capability:publish-artifact",
    ("dpkg-buildpackage", "sign-backend"): "capability:sign-artifact",
    ("dpkg-buildpackage", "sign-keyid"): "capability:sign-artifact",
    ("dpkg-buildpackage", "no-sign"): "capability:sign-artifact",
    ("gpg", "detach-sign"): "capability:sign-artifact",
    ("gpg", "clearsign"): "capability:sign-artifact",
    ("gpg", "verify"): "capability:sign-artifact",
    ("rpmsign", "addsign"): "capability:sign-artifact",
    ("rpmsign", "resign"): "capability:sign-artifact",
    ("strace", "trace"): "capability:trace-program",
    ("readelf", "lint"): "capability:lint-code",
    ("makepkg", "check"): "capability:run-tests",
    ("makepkg", "sign"): "capability:sign-artifact",
    ("clang-format", "dry-run"): "capability:format-code",
    ("git", "dry-run"): "capability:version-control-commit",
    ("git", "gpg-sign"): "capability:version-control-commit",
    ("git", "signoff"): "capability:version-control-commit",
}
