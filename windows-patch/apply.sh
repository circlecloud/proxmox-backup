#!/bin/bash
# Windows 兼容性 patch 恢复脚本
# 用法: bash windows-patch/apply.sh
#
# 此脚本将所有 Windows 兼容性修改应用到当前工作目录。
# 如果 patch 应用失败，会报告失败的文件，需要手动修复。

set -e
SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
WORK_DIR="$(pwd)"

echo "=== Windows 兼容性 patch 恢复 ==="
echo "工作目录: $WORK_DIR"
echo "Patch 目录: $SCRIPT_DIR"
echo ""

FAILED=0

# ---- 步骤 1: 恢复本地 fork crate ----
echo "--- 步骤 1: 恢复本地 fork crate ---"
for archive in \
    proxmox-time-local \
    proxmox-sys-local \
    proxmox-compression-local \
    proxmox-http-local \
    proxmox-shared-memory-local \
    proxmox-router-local \
    proxmox-notify-local \
    pathpatterns-local \
    pxar-local; do
    if [ -f "$SCRIPT_DIR/${archive}.tar.gz" ]; then
        echo "  解压 ${archive}..."
        rm -rf "$WORK_DIR/$archive"
        tar xzf "$SCRIPT_DIR/${archive}.tar.gz" -C "$WORK_DIR/"
    else
        echo "  [跳过] ${archive}.tar.gz 不存在"
    fi
done

# proxmox-fuse stub
if [ -f "$SCRIPT_DIR/proxmox-fuse-stub.tar.gz" ]; then
    echo "  解压 proxmox-fuse-stub..."
    tar xzf "$SCRIPT_DIR/proxmox-fuse-stub.tar.gz" -C /tmp/
fi
echo ""

# ---- 步骤 2: 应用 git diff patch ----
echo "--- 步骤 2: 应用代码 patch ---"
for patch in \
    01-workspace-cargo-toml.patch \
    02-pbs-api-types.patch \
    03-pbs-buildcfg.patch \
    04-pbs-tools.patch \
    05-pbs-key-config.patch \
    06-pbs-datastore.patch \
    07-pbs-client.patch \
    08-proxmox-backup-client.patch; do
    if [ -f "$SCRIPT_DIR/$patch" ]; then
        echo -n "  应用 $patch... "
        if git apply --check "$SCRIPT_DIR/$patch" 2>/dev/null; then
            git apply "$SCRIPT_DIR/$patch"
            echo "OK"
        else
            echo "FAILED (尝试 --3way)"
            if git apply --3way "$SCRIPT_DIR/$patch" 2>/dev/null; then
                echo "    --3way 成功"
            else
                echo "    [失败] 需要手动修复: $patch"
                FAILED=$((FAILED + 1))
            fi
        fi
    fi
done
echo ""

# ---- 步骤 3: 恢复新增文件 ----
echo "--- 步骤 3: 恢复新增文件 ---"

# .cargo/config.toml
if [ -f "$SCRIPT_DIR/09-cargo-config.patch" ]; then
    echo -n "  恢复 .cargo/config.toml... "
    mkdir -p "$WORK_DIR/.cargo"
    # 从 patch 中提取内容（跳过 diff header）
    if git apply --check "$SCRIPT_DIR/09-cargo-config.patch" 2>/dev/null; then
        git apply "$SCRIPT_DIR/09-cargo-config.patch"
        echo "OK"
    else
        # 直接写入
        cat > "$WORK_DIR/.cargo/config.toml" << 'CONF'
[target.x86_64-pc-windows-gnu]
linker = "x86_64-w64-mingw32-gcc"

[net]
git-fetch-with-cli = true
CONF
        echo "OK (直接写入)"
    fi
fi

# 新增的源文件
for patch in "$SCRIPT_DIR"/10-new-*.patch; do
    [ -f "$patch" ] || continue
    basename=$(basename "$patch")
    echo -n "  恢复 $basename... "
    if git apply --check "$patch" 2>/dev/null; then
        git apply "$patch"
        echo "OK"
    else
        # 从 patch 文件名推断目标路径并直接提取
        echo "FAILED (尝试强制应用)"
        git apply --reject "$patch" 2>/dev/null || true
        FAILED=$((FAILED + 1))
    fi
done
echo ""

# ---- 步骤 4: 删除旧的 .cargo/config ----
rm -f "$WORK_DIR/.cargo/config"

# ---- 结果 ----
echo "=== 完成 ==="
if [ $FAILED -eq 0 ]; then
    echo "所有 patch 应用成功！"
    echo ""
    echo "下一步: 验证编译"
    echo "  export OPENSSL_LIB_DIR=/usr/x86_64-w64-mingw32/lib64"
    echo "  export OPENSSL_INCLUDE_DIR=/usr/x86_64-w64-mingw32/include"
    echo "  export OPENSSL_STATIC=1"
    echo "  export REPOID=windows-build"
    echo "  cargo check --target x86_64-pc-windows-gnu -p proxmox-backup-client"
else
    echo "$FAILED 个 patch 应用失败，需要手动修复。"
    echo "参考 CLAUDE.md 中的修改说明进行手动修复。"
fi
