#!/usr/bin/env python3
"""Check that Gears.toml and apps/votehub-server agree on the gears of the server.

PLAN.md phase 0 asks for `Gears.toml` and `apps/votehub-server` to stay in sync. For
every gear listed in Gears.toml this checks that

* every environment (`[apps.votehub.<env>]`) lists the same gears;
* the root Cargo.toml has a `[workspace.dependencies]` entry with the same key,
  package and version;
* apps/votehub-server/Cargo.toml depends on it;
* apps/votehub-server/src/registered_gears.rs links it (`use <crate> as _;`);

For a VoteHub gear (`source = "local"`, phase 5) the crate is `package`: it must be a
workspace member with a `[workspace.dependencies]` path entry, a dependency of the
server and linked. registered_gears.rs must link nothing that Gears.toml leaves out.

Python 3.9 has no tomllib: the files are read with patterns that fit their layout.

Usage: check_gears_sync.py [ROOT]
"""
from __future__ import annotations

import re
import sys
from pathlib import Path

GEAR = re.compile(
    r'\{\s*source\s*=\s*"remote"\s*,\s*name\s*=\s*"([^"]+)"\s*,'
    r'\s*package\s*=\s*"([^"]+)"\s*,\s*version\s*=\s*"([^"]+)"\s*\}'
)
LOCAL = re.compile(
    r'\{\s*source\s*=\s*"local"\s*,\s*name\s*=\s*"([^"]+)"\s*,\s*package\s*=\s*"([^"]+)"\s*\}'
)
WS_PATH = re.compile(r'^([a-z0-9_-]+)\s*=\s*\{\s*path\s*=\s*"([^"]+)"', re.M)
ENV = re.compile(r"^\[apps\.votehub\.([a-z0-9_-]+)\]\s*$", re.M)
WS_DEP = re.compile(
    r'^([a-z0-9_-]+)\s*=\s*\{\s*package\s*=\s*"([^"]+)"\s*,\s*version\s*=\s*"([^"]+)"',
    re.M,
)
SERVER_DEP = re.compile(r"^([a-z0-9_-]+)\s*=\s*\{\s*workspace\s*=\s*true", re.M)
LINKED = re.compile(r"^use\s+([a-z0-9_]+)\s+as\s+_;", re.M)


def section(text: str, header: str) -> str:
    start = text.index(header) + len(header)
    nxt = re.search(r"^\[", text[start:], re.M)
    return text[start : start + nxt.start()] if nxt else text[start:]


def env_gears(manifest: str) -> dict[str, set[tuple[str, str, str]]]:
    """Gears per environment: (name, package, version); version is "local" for VoteHub gears."""
    envs: dict[str, set[tuple[str, str, str]]] = {}
    marks = list(ENV.finditer(manifest))
    for i, mark in enumerate(marks):
        end = marks[i + 1].start() if i + 1 < len(marks) else len(manifest)
        body = manifest[mark.end() : end]
        gears = set(GEAR.findall(body))
        gears |= {(name, package, "local") for name, package in LOCAL.findall(body)}
        envs[mark.group(1)] = gears
    return envs


def main() -> int:
    root = Path(sys.argv[1] if len(sys.argv) > 1 else ".")
    manifest = (root / "Gears.toml").read_text()
    cargo = (root / "Cargo.toml").read_text()
    server = (root / "apps/votehub-server/Cargo.toml").read_text()
    linked = set(LINKED.findall((root / "apps/votehub-server/src/registered_gears.rs").read_text()))

    errors: list[str] = []
    envs = env_gears(manifest)
    if not envs:
        errors.append("Gears.toml: no [apps.votehub.<env>] sections")
        envs = {"-": set()}
    reference_env, reference = next(iter(envs.items()))
    for env, gears in envs.items():
        if gears != reference:
            diff = sorted(g[0] for g in gears ^ reference)
            errors.append(f"Gears.toml: env '{env}' differs from '{reference_env}': {diff}")

    ws_deps = {key: (pkg, ver) for key, pkg, ver in WS_DEP.findall(section(cargo, "[workspace.dependencies]"))}
    server_deps = set(SERVER_DEP.findall(section(server, "[dependencies]")))
    ws_paths = dict(WS_PATH.findall(section(cargo, "[workspace.dependencies]")))
    members = set(re.findall(r'^\s*"([^"]+)",', section(cargo, "[workspace]"), re.M))
    names = set()
    for name, package, version in sorted(reference):
        if version == "local":
            crate = package.replace("-", "_")
            names.add(crate)
            if ws_paths.get(package) not in members:
                errors.append(
                    f"Cargo.toml: {package} needs a [workspace.dependencies] path entry that is "
                    f"a workspace member (path {ws_paths.get(package)!r})"
                )
            if package not in server_deps:
                errors.append(f"apps/votehub-server/Cargo.toml: no dependency on {package}")
            if crate not in linked:
                errors.append(f"registered_gears.rs: {package} is not linked (use {crate} as _;)")
            continue
        names.add(name.replace("-", "_"))
        if ws_deps.get(name) != (package, version):
            errors.append(
                f"Cargo.toml: [workspace.dependencies] {name} is {ws_deps.get(name)}, "
                f"Gears.toml says ({package!r}, {version!r})"
            )
        if name not in server_deps:
            errors.append(f"apps/votehub-server/Cargo.toml: no dependency on {name}")
        if name.replace("-", "_") not in linked:
            errors.append(f"registered_gears.rs: {name} is not linked (use {name.replace('-', '_')} as _;)")
    for extra in sorted(linked - names):
        errors.append(f"registered_gears.rs: links {extra}, which Gears.toml does not list")

    for error in errors:
        print(f"error: {error}", file=sys.stderr)
    if not errors:
        print(f"gears in sync: {len(reference)} gears, envs {', '.join(envs)}")
    return 1 if errors else 0


if __name__ == "__main__":
    sys.exit(main())
