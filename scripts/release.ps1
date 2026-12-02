<#
.SYNOPSIS
    网易云 KMP 音源一键发版。

.DESCRIPTION
    一个命令完成「版本号同步 -> 提交 -> 打 tag -> 推送」，随后由 GitHub Actions
    自动完成：四端构建（Android/Linux/Windows/macOS）-> GitHub Release 上传 ->
    更新并推送 CPPlayer-Plugins-KMP 目录（v2/index.json + index.json）。

    只需要 git 凭据；版本号同步由脚本自身完成，不依赖 Python。

.EXAMPLE
    pwsh -File scripts/release.ps1 -Version 1.3.8 -Message "支持 VIP 信息展示与 macOS"
#>
param(
    [Parameter(Mandatory = $true)]
    [string]$Version,

    [string]$Message = "",

    [switch]$DryRun
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot

if ($Version -notmatch '^\d+\.\d+\.\d+(-[\w.-]+)?$') {
    throw "非法版本号 $Version（期望 semver，例如 1.3.8）"
}

Push-Location $root
try {
    $dirty = git status --porcelain
    if ($dirty) {
        throw "工作区不干净，请先提交或暂存改动：`n$dirty"
    }

    $tag = "v$Version"
    if (git tag -l $tag) {
        throw "tag $tag 已存在"
    }

    if ($DryRun) {
        Write-Host "[dry-run] 将发布 $tag；跳过版本同步、提交与推送"
        return
    }

    # 同步版本：Cargo.toml 顶部第一处 version，以及 Cargo.lock 中本 crate 的 version。
    # 不用 Python，避免本机缺少 python 解释器时一键发版直接失败。
    $cargoToml = Join-Path $root 'Cargo.toml'
    $tomlText = [System.IO.File]::ReadAllText($cargoToml)
    $tomlRx = [regex]::new('(?m)^(\s*version\s*=\s*")[^"]*(")')
    if (-not $tomlRx.IsMatch($tomlText)) { throw "Cargo.toml 找不到 [package].version" }
    $tomlText = $tomlRx.Replace($tomlText, "`${1}$Version`${2}", 1)
    [System.IO.File]::WriteAllText($cargoToml, $tomlText, [System.Text.UTF8Encoding]::new($false))

    $cargoLock = Join-Path $root 'Cargo.lock'
    if (Test-Path $cargoLock) {
        $lockText = [System.IO.File]::ReadAllText($cargoLock)
        $lockRx = [regex]::new('(?m)(name = "ncm-api-rs"\r?\n\s*version = ")[^"]*(")')
        if ($lockRx.IsMatch($lockText)) {
            $lockText = $lockRx.Replace($lockText, "`${1}$Version`${2}", 1)
            [System.IO.File]::WriteAllText($cargoLock, $lockText, [System.Text.UTF8Encoding]::new($false))
        }
    }

    git add Cargo.toml Cargo.lock
    git commit -m "chore(release): $tag"
    git tag -a $tag -m $(if ($Message) { $Message } else { "$tag release" })

    git push origin HEAD
    git push origin $tag

    Write-Host "已推送 $tag，CI 将自动构建四端产物并发布到 KMP 插件仓库。"
}
finally {
    Pop-Location
}
