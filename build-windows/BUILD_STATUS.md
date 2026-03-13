# Windows 编译进展与剩余步骤

## 已完成

### 编译环境
- 安装了 mingw-w64 交叉编译器 (`gcc-mingw-w64-x86-64`)
- 添加了 Rust Windows 目标 (`x86_64-pc-windows-gnu`)
- 交叉编译了 OpenSSL 3.2.1 for Windows (静态链接)
- 安装了 libclang-dev (bindgen 需要)
- 配置了 `.cargo/config.toml` 指定 Windows linker

### 依赖源修复
- 将 workspace Cargo.toml 中所有 proxmox crate 从 Debian registry 改为 git 源
- 创建了 `proxmox-time-local/` 本地 fork，修复 Windows 兼容性：
  - posix.rs 和 tm_editor.rs 标记为 `#[cfg(unix)]`
  - 新增 windows_time.rs 提供 epoch_i64/epoch_f64/strftime_local/parse_rfc3339
  - calendar_event.rs 的 compute_next_event 在 Windows 上 bail
  - daily_duration.rs 的 time_match 方法标记为 `#[cfg(unix)]`
- 创建了 `pathpatterns-local/` 本地 fork，修复 Windows 兼容性：
  - libc::S_IF* 常量在 Windows 上用本地 const 替代
  - libc 依赖移到 `[target.'cfg(unix)'.dependencies]`
- 创建了 `/tmp/proxmox-fuse-stub/` 空 crate 满足 workspace 解析
- 使用 `[patch]` 段覆盖 git 源中的 proxmox-time 和 pathpatterns

### 编译验证
- ✅ pbs-buildcfg - 编译通过
- ✅ pbs-api-types - 编译通过（修复了 isize→i64、doc comment、autoref 问题）
- ✅ pbs-tools - 编译通过
- ✅ pbs-datastore - 编译通过
- ❌ pbs-client - 编译失败（见下方）

## 剩余步骤

### 1. Fork proxmox-compression（高优先级）
`proxmox-compression/src/tar.rs` 大量使用 `std::os::unix`、`nix::sys::stat`、`libc::S_IF*`。
需要创建 `proxmox-compression-local/` fork，将 tar.rs 中的 Unix 特有代码条件编译。

### 2. Fork proxmox-http（可能需要）
检查 proxmox-http 是否有 Unix socket 相关代码需要条件编译。

### 3. Fork proxmox-router（可能需要）
检查 proxmox-router 的 CLI 模块是否有 Unix 特有代码。

### 4. Fork proxmox-io（可能需要）
检查 proxmox-io 是否有 Unix fd 操作需要条件编译。

### 5. 修复 pbs-client 中剩余的 Unix 引用
可能还有一些 `std::os::unix` 引用在非 `#[cfg(unix)]` 代码中。

### 6. 修复 proxmox-backup-client 编译
在 pbs-client 编译通过后，继续修复客户端二进制的编译问题。

### 7. 链接测试
确保 Windows 二进制能正确链接 OpenSSL、zstd 等静态库。

### 8. 功能测试
在 Windows 环境中测试 backup/restore 基本功能和 VSS 快照。

## 编译命令

```bash
export PATH="$HOME/.cargo/bin:$PATH"
export OPENSSL_LIB_DIR=/usr/x86_64-w64-mingw32/lib64
export OPENSSL_INCLUDE_DIR=/usr/x86_64-w64-mingw32/include
export OPENSSL_STATIC=1
export REPOID="windows-build"

# 检查编译
cargo check --target x86_64-pc-windows-gnu -p proxmox-backup-client

# 完整编译
cargo build --target x86_64-pc-windows-gnu -p proxmox-backup-client --release
```
