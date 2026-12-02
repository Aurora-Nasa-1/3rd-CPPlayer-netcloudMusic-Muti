## 第三方NCM API提供者
### 原链接 [NCM API RUST](https://github.com/SPlayer-Dev/ncm-api-rs)
为CPPlayer修改的JNI自定义后端，本项目仅参考学习。

---

## 适配的宿主包名与 SDK 接口

### 1. 现代化 KMP SDK (`kmp-sdk-v1` 标准 Native Session)
本模块纯 Rust 完整实现了 CPPlayer `kmp-sdk-v1` 契约，支持全部 162 项业务操作（包括曲库检索、解析、歌词、批量可用性、歌单、专辑、歌手、探索推荐、用户与账号会话、动态与社交、评论、一起听、MV与视频、DJ电台、云盘上传等）。
SDK 的 `AuthActionRequest.countryCode` 是手机号登录和 `captcha.send` 的 typed 可选字段，接受 1–4 位数字；省略时沿用上游默认 `86`。当前 Native v1 positional wire 为兼容旧 Provider，Host 会在 auth-only `extraJson` 槽位传递该字段；Provider 在 wire 解码边界桥接为 typed 字段，业务逻辑不解析 `extraJson`。

`accounts.session`（`getCurrentAccount`）在返回账号资料时会附加调用
`vip_info_v2`，把会员档位与到期时间映射到新契约的 `accountType` / `expiresAtEpochMs`：
`redVipLevel > 0` 为 `SVIP`，否则 `vipLevel` / `vipType` 有效为 `VIP`，未开通为 `Free`；
到期时间取 `redVipExpireTime` 与 `expireTime` 中较晚者（epoch 毫秒）。VIP 接口失败或返回
未知结构时只降级为不填这两个字段，不影响登录态判定。

JNI 符号（导出至 `src/sdk/jni_session.rs`，供 JVM / Android 的标准 NativeSession 路径使用）：
```
Java_cp_player_core_provider_netease_NeteaseJniSession_createNative
Java_cp_player_core_provider_netease_NeteaseJniSession_invokeNative
Java_cp_player_core_provider_netease_NeteaseJniSession_cancelNative
Java_cp_player_core_provider_netease_NeteaseJniSession_closeNative
```
同时导出 `cp.player.sdk.netease.NeteaseJniSession` 与
`cp.player.sdk.jni.NativeSession` 对应符号；后者是宿主当前的标准入口。

新版宿主每个账号最多并行 8 个 SDK 调用。JNI 和 C ABI 会话共享一个 Tokio runtime（2 个工作线程）和 HTTP 连接池；连接池每个上游主机最多保留 2 条空闲连接，Cookie、设备状态和取消信号仍各自隔离。宿主销毁最后一个原生会话时，连接池和 Tokio runtime 一并释放。

### 1.1 C ABI（GraalVM Native Image 宿主）

Windows 的 GraalVM Native Image 构建**不能**走 JNI：JNI 绑定挂在类对象上，宿主为了「每包独立绑定」
要按包 `defineClass` 一份 `cp.player.sdk.jni.NativeSession`，而 native image 既不提供类文件资源
（`getResource("...class")` 恒为 `null`），也不支持运行时定义类。

所以本库**同时导出**一套 C ABI（`src/sdk/cabi.rs`），宿主用 FFM 按符号直调，一个包一个库句柄即可：

```
cpp_abi_version   -> 1                      # 宿主先探测这个，没有就回落到 JNI（JVM）
cpp_create        (providerId, accountId, credential?, settingsJson, err, errCap) -> int64 句柄（0 = 失败，err 里是原因）
cpp_invoke        (handle, operation, req, reqLen, out, outCap, outLen*) -> 0 成功 / 1 容量不足 / 2 ABI 层失败
cpp_cancel        (handle)                  # 线程安全、立即返回，不释放句柄
cpp_close         (handle)
```

规范见宿主仓库 `docs/dev/PROVIDER_NATIVE_ABI.md`。要点：

- 请求/响应都是 **Wire 字节**，与 JNI 版完全同一份编解码（`src/sdk/jni_session.rs` 的共用实现）；
- **内存全部由宿主分配**，本库不 `free` 宿主的指针、也不返回需要宿主 `free` 的指针（Windows 下 CRT 堆不同）；
- `outCap` 不足时返回 `1`，并把所需长度写进 `outLen`，宿主扩容后重试（幂等）。

两套符号留在同一个 DLL 里，JVM / Android 继续走 JNI。确认导出：

```powershell
dumpbin /EXPORTS target/x86_64-pc-windows-msvc/release/ncm_api_rs.dll | Select-String "cpp_|NativeSession_"
```

### 2. 传统 Legacy JNI 接口（默认不导出）
```
Java_cp_player_core_provider_JniProvider_startNativeServer
Java_cp_player_core_provider_JniProvider_nativeCallApi
Java_cp_player_core_provider_JniProvider_analyzeAudioFile
```

对应宿主类 `cp.player.core.provider.JniProvider`。

1.8.7 及更早的宿主不认识 `contract`，只按 `type` 选择加载器。它们会把声明为
`type: "jni"` 的 SDK 包当成旧 JNI Provider，用旧 JSON 协议调用 `nativeCallApi`；
这看起来能工作，实际上完全绕过了 `kmp-sdk-v1`。所以默认构建**不再导出**这组入口，
打包 manifest 也改为 `type: "native"`：旧宿主会在类型阶段明确拒绝，而不是静默降级。

> ⚠️ 用旧前缀编译的模块在新宿主上 **System.load() 仍能成功**，但首次方法调用会抛
> `UnsatisfiedLinkError`（症状：「模块显示已加载，一调用就崩」）。宿主改包名后必须用
> 新前缀重新编译，见 `src/util/jni.rs` 末尾的 `export_jni!` 调用。
>
> 改包名前先到宿主仓库核实 `JniProvider.kt` 的真实 `package` 声明，不要凭仓库名猜测。
>
> 历史沿革：`cp.player.provider` → `cp.player.kmp.provider` → `cp.player.core.provider`（当前）。
>
> 确实需要兼容 1.8.7 及更早宿主时，才加 `--features legacy-jni-symbols`
> （或 `./build_module.sh --legacy`）。该模式只应用于本地兼容验证，
> 不应作为市场发布包；否则旧宿主会再次绕过 SDK 契约。

## 构建

| 平台 | 命令 | 产物 |
|------|------|------|
| Android（3 ABI） | `./build_module.sh android` | `target/ncm-api-rs-android.zip` |
| Linux x86_64 | `./build_module.sh linux` | `target/ncm-api-rs-linux.zip` |
| Windows x86_64 | `.\build_module_desktop.ps1`（或 `./build_module.sh windows`） | `target/ncm-api-rs-windows.zip` |
| macOS | `./build_module.sh macos` | `target/ncm-api-rs-macos.zip` |

- Android 需要 `cargo install cargo-ndk` 与 NDK（`ANDROID_NDK_HOME`）。

新版宿主可按运行时能力使用动态搜索（`social.events.search`）与纯文字发布
（`social.events.publish`）。歌曲分享继续使用 `social.share`。动态 ID 是音源生成的
不透明标识：它可能同时包含事件 ID 与评论线程 ID，宿主需要原样回传。

JNI 和 C ABI 共享两条 Tokio 工作线程。HTTP 响应直接从字节解析 JSON，
EAPI 加密响应直接解密二进制，不为中间的 Hex 和 UTF-8 文本额外分配整份缓冲。
真机验证时，可用同一应用、同一账号和同一组请求前后对比 Android 的 PSS 与线程数。
- Windows 建议用 PowerShell 脚本：Git Bash 的 `/usr/bin/link.exe` 会顶掉 MSVC 的
  `link.exe`，在 bash 里构建会报 `link: extra operand`。
- 三端打包统一由 `scripts/package_module.py` 完成（零依赖，标准库），shell 只负责调 cargo。

## 发版（全自动版本号）

tag 是版本的唯一真相源，**打 tag 即发版，不需要手动改 Cargo.toml**：

```
git tag v0.3.0 && git push origin v0.3.0
```

CI 会自动：把 Cargo.toml 同步成 tag 版本（`scripts/set_cargo_version.py`，
在构建前做，二进制内嵌的 `CARGO_PKG_VERSION` 也跟随）→ 四端构建（Android /
Linux / Windows / macOS，macOS 同一 zip 含 arm64 与 x86_64）→
manifest.json 写入 tag 版本 → 产物命名 `ncm-api-rs-<平台>-<版本>.zip` →
创建 GitHub Release 并上传四个 zip → **自动更新并推送 KMP 插件仓库**
`CPPlayer-Plugins-KMP` 的 `v2/index.json` 与旧 `index.json` 投影。

Windows 上一键发版（改版本、提交、打 tag、推送，其余交给 CI）：

```powershell
pwsh -File scripts/release.ps1 -Version 1.3.8 -Message "支持 VIP 信息与 macOS"
```

推送 tag 后在 Actions 页面即可看到 `Build Module` 一次跑完构建、Release 与目录发布。
自动更新插件仓库需要配置仓库 Secret `CATALOG_TOKEN`（对
`Aurora-Nasa-1/CPPlayer-Plugins-KMP` 有写权限的 PAT）；未配置时该步会退化为
`github.token`，跨仓库推送将被 GitHub 拒绝。

也可直接调用打包脚本（例如只重新打包不重新编译）：

```bash
python scripts/package_module.py --platform linux \
  --lib x86_64=target/x86_64-unknown-linux-gnu/release/libncm_api_rs.so
```

## 产物结构

```
ncm-api-rs-android.zip
├── manifest.json
└── lib/
    ├── arm64-v8a/libncm_api_rs.so
    ├── armeabi-v7a/libncm_api_rs.so
    └── x86_64/libncm_api_rs.so
```

宿主 `PlatformSupport.resolveEntryPoint` 先按平台 ABI 查 `lib/<abi>/<entryPoint>`
（Android 取 `Build.SUPPORTED_ABIS`，桌面端为 `x86_64`/`amd64`/`x86`），
找不到才回退根目录，因此库必须放在 `lib/<abi>/` 下。

`manifest.json` 的 `version` 直接取自 `Cargo.toml`，不会与代码版本漂移。

`manifest.json` 的 `apiMap` 是**能力声明**（唯一声明处：`scripts/package_module.py` 的
`API_MAP`，三端共用）。宿主 `ProviderManager` 会把标了 `"unsupported"` 的方法**直接短路**成
`{"code":-1}`、**不发请求**。当前声明 `msg/private/mark/read` 为 `unsupported` ——
上游没有这个端点（2026-10-05 实测 404），不声明的话宿主每开一次私信会话都会拿到一个 500。

`manifest.json` 的 `capabilities` 是**宿主 UI 入口的门控标签**：`messages` 对应「消息」，
`socialFeed` 对应「动态」。它不是运行期方法能力（运行期仍以 `capabilities()` 为准），
但漏掉标签会让宿主把已实现的功能显示成「不支持」。新增 SDK 能力时必须同步
`scripts/package_module.py` 的清单与 `build_module_desktop.ps1` 的兜底清单。

## CI

`.github/workflows/build.yml` 在每次 push / PR 构建四端：

- **Android**：`arm64-v8a` / `armeabi-v7a` / `x86_64`（一个 zip 装三个 ABI）
- **Linux**：`x86_64-unknown-linux-gnu`
- **Windows**：`x86_64-pc-windows-msvc`
- **macOS**：`aarch64-apple-darwin` + `x86_64-apple-darwin`（一个 zip 装两个架构）

产物作为 workflow artifact 上传；打 tag 时自动创建 Release 并附上四个 zip，
随后 `publish-catalog` job 调用宿主仓库的 `scripts/publish-plugin.mjs`
把版本与产物写进 `CPPlayer-Plugins-KMP` 并推送，实现一键发版。
