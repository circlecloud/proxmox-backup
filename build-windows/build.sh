#!/bin/bash
set -e

# This script patches Cargo.toml to use git sources for proxmox crates
# instead of the Debian package registry, then builds for Windows.

WORKSPACE="/build/src"

# Remove the debian-packages source override
rm -f "$WORKSPACE/.cargo/config"
mkdir -p "$WORKSPACE/.cargo"

cat > "$WORKSPACE/.cargo/config.toml" << 'CARGOEOF'
[target.x86_64-pc-windows-gnu]
linker = "x86_64-w64-mingw32-gcc"

[net]
git-fetch-with-cli = true
CARGOEOF

# Patch workspace Cargo.toml to use git sources for proxmox crates
cd "$WORKSPACE"

# Create a patch script that replaces proxmox crate versions with git refs
python3 - << 'PYEOF'
import re

# Map of proxmox crates to their git repo and subdirectory
PROXMOX_RS_CRATES = {
    "proxmox-apt": "proxmox-apt",
    "proxmox-async": "proxmox-async",
    "proxmox-auth-api": "proxmox-auth-api",
    "proxmox-borrow": "proxmox-borrow",
    "proxmox-compression": "proxmox-compression",
    "proxmox-fuse": "proxmox-fuse",
    "proxmox-http": "proxmox-http",
    "proxmox-human-byte": "proxmox-human-byte",
    "proxmox-io": "proxmox-io",
    "proxmox-lang": "proxmox-lang",
    "proxmox-ldap": "proxmox-ldap",
    "proxmox-metrics": "proxmox-metrics",
    "proxmox-notify": "proxmox-notify",
    "proxmox-openid": "proxmox-openid",
    "proxmox-rest-server": "proxmox-rest-server",
    "proxmox-router": "proxmox-router",
    "proxmox-rrd": "proxmox-rrd",
    "proxmox-schema": "proxmox-schema",
    "proxmox-section-config": "proxmox-section-config",
    "proxmox-serde": "proxmox-serde",
    "proxmox-shared-memory": "proxmox-shared-memory",
    "proxmox-sortable-macro": "proxmox-sortable-macro",
    "proxmox-subscription": "proxmox-subscription",
    "proxmox-sys": "proxmox-sys",
    "proxmox-tfa": "proxmox-tfa",
    "proxmox-time": "proxmox-time",
    "proxmox-uuid": "proxmox-uuid",
}

# Also need proxmox-acme and pathpatterns from different repos
OTHER_CRATES = {
    "proxmox-acme": ("https://git.proxmox.com/git/proxmox-acme-rs.git", None),
    "pathpatterns": ("https://git.proxmox.com/git/pathpatterns.git", None),
    "pxar": ("https://git.proxmox.com/git/pxar.git", None),
}

with open("Cargo.toml", "r") as f:
    content = f.read()

# For proxmox-rs crates, replace version specs with git refs
for crate_name, subdir in PROXMOX_RS_CRATES.items():
    # Match patterns like: proxmox-async = "0.4"
    pattern = rf'^({re.escape(crate_name)}\s*=\s*)"([^"]+)"'
    replacement = rf'\1{{ git = "https://git.proxmox.com/git/proxmox.git", path = "{subdir}" }}'
    content = re.sub(pattern, replacement, content, flags=re.MULTILINE)

    # Match patterns like: proxmox-http = { version = "0.9.0", features = [...] }
    pattern = rf'^({re.escape(crate_name)}\s*=\s*\{{)\s*version\s*=\s*"[^"]+"\s*,'
    replacement = rf'\1 git = "https://git.proxmox.com/git/proxmox.git", path = "{subdir}",'
    content = re.sub(pattern, replacement, content, flags=re.MULTILINE)

for crate_name, (git_url, path) in OTHER_CRATES.items():
    pattern = rf'^({re.escape(crate_name)}\s*=\s*)"([^"]+)"'
    if path:
        replacement = rf'\1{{ git = "{git_url}", path = "{path}" }}'
    else:
        replacement = rf'\1{{ git = "{git_url}" }}'
    content = re.sub(pattern, replacement, content, flags=re.MULTILINE)

    pattern = rf'^({re.escape(crate_name)}\s*=\s*\{{)\s*version\s*=\s*"[^"]+"\s*,'
    if path:
        replacement = rf'\1 git = "{git_url}", path = "{path}",'
    else:
        replacement = rf'\1 git = "{git_url}",'
    content = re.sub(pattern, replacement, content, flags=re.MULTILINE)

with open("Cargo.toml", "w") as f:
    f.write(content)

print("Patched Cargo.toml with git sources")
PYEOF

# Also need to handle the REPOID env var that pbs-buildcfg expects
export REPOID="windows-build"

echo "=== Building proxmox-backup-client for Windows ==="
cargo build \
    --target x86_64-pc-windows-gnu \
    -p proxmox-backup-client \
    --release \
    2>&1

echo "=== Build complete ==="
ls -la target/x86_64-pc-windows-gnu/release/proxmox-backup-client.exe 2>/dev/null || echo "Binary not found"
