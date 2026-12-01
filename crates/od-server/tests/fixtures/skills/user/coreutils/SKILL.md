---
name: coreutils
description: 在 Windows 上通过 pi 的 powershell 工具调用 coreutils 的 91 个 Unix 风格命令（ls/grep/find/cat/sed/sort/wc/tar…）时的完整参考：哪些命令必须加 .exe 后缀、禁止使用哪些 PowerShell cmdlet、TTY 与别名差异、常用用法速查。任何需要列目录、读文件、搜索、文本处理、系统信息、归档的场合都适用。
---

# Coreutils 工具集 — 完整参考

## 概述

**coreutils** 是用 Rust 编写的、让 Windows 上可以使用 Linux 风格 bash 命令的工具集。
基于 Microsoft/coreutils fork，额外集成 uutils 生态包和自研 Windows 原生工具。

- **运行环境**：Windows 11，默认 shell 为 PowerShell（pwsh）
- **安装位置**：`C:\Program Files\coreutils`（`C:\Program Files\coreutils\bin\` 已在 PATH 中）
- **调用方式**：pi 只有 `powershell` 工具，所以每条命令都在 PowerShell 里执行
- **命令数**：本机 `coreutils.exe --list` 共 **91** 个（比上游文档多 `was` / `unwas` / `free`）
- **真源**：`coreutils.exe --list`，任何清单冲突以它为准

> 本文对应上游 skill：<https://github.com/Titor-Z/coreutils/blob/main/opencode/skills/coreutils/SKILL.md>，
> 已按 pi 的工具模型改写（opencode → pi 的 `powershell` 工具）。

---

## 命令列表

### [microsoft] — Microsoft/coreutils 原生

来自 `deps/coreutils/src/uu/*`，标准 Unix 工具：

```
arch       base32     base64     basename   basenc     b2sum      cat
cksum      comm       cp         csplit     cut        date       df
dirname    du         echo       env        expr       factor     false
fmt        fold       head       hostname   join       link       ln
ls         md5sum     mkdir      mktemp     mv         nl         nproc
numfmt     od         paste      pathchk    pr         printenv   printf
ptx        pwd        readlink   realpath   rm         rmdir      seq
sha1sum    sha224sum  sha256sum  sha384sum  sha512sum  shuf       sleep
sort       split      stat       sum        tac        tail       tee
test       touch      tr         true       truncate   tsort      unexpand
uniq       unlink     uptime     wc         yes        [
```

### [uutils] — 额外 uutils 生态包

| 命令 | 来源 | 说明 |
|------|------|------|
| `cmp` | uutils/diffutils | 逐字节比较两个文件 |
| `diff` | uutils/diffutils | 逐行比较文件差异 |
| `find` | uutils/findutils | 搜索目录层次结构中的文件 |
| `grep` | uutils/grep | 打印与模式匹配的行 |
| `sed` | uutils/sed | 流编辑器，转换文本 |
| `tar` | uutils/tar | 归档工具 |
| `xargs` | uutils/findutils | 从标准输入生成和执行命令行 |

### [custom] — 自研扩展

| 命令 | 说明 | 使用方式 |
|------|------|----------|
| `dfree` | TUI 磁盘存储空间分析工具 | `dfree`（需选择磁盘） |
| `la` | `ls -A` 的别名（显示隐藏文件） | `la` |
| `which` | 定位命令在 PATH 中的位置 | `which <cmd>`，`which -a <cmd>` |
| `winfo` | 系统信息 TUI（类似 neofetch） | `winfo` |
| `wtop` | 进程监视器 TUI | `wtop` |
| `was` / `unwas` | 自研工具 | `was` / `unwas` |
| `free` | 内存使用情况 | `free` |

---

## 冲突命令表 — 必须加 `.exe` 后缀

PowerShell 为以下命令设置了内置 alias，直接写命令名会被 PowerShell 拦截并执行成 cmdlet：

| 命令 | PowerShell 拦截对象 | 正确用法 |
|------|--------------------|----------|
| `cat` | `Get-Content` (alias) | `cat.exe` |
| `cp` | `Copy-Item` (alias) | `cp.exe` |
| `echo` | `Write-Output` (alias) | `echo.exe` |
| `ls` | `Get-ChildItem` (alias) | `ls.exe` |
| `mkdir` | `New-Item` (alias) | `mkdir.exe` |
| `mv` | `Move-Item` (alias) | `mv.exe` |
| `pwd` | `Get-Location` (alias) | `pwd.exe` |
| `rm` | `Remove-Item` (alias) | `rm.exe` |
| `rmdir` | `Remove-Item` (alias) | `rmdir.exe` |
| `sleep` | `Start-Sleep` (alias) | `sleep.exe` |
| `sort` | `Sort-Object` (alias) | `sort.exe` |
| `tee` | `Tee-Object` (alias) | `tee.exe` |

**规则**：上表命令在 pi 的 `powershell` 工具里执行时**必须**加 `.exe` 后缀。

无冲突的命令（`grep`、`find`、`head`、`tail`、`wc`、`sed`、`cut`、`tr`、`stat`、
`diff`、`xargs`、`which`、`la`、`df`、`du`、`seq`、`sha256sum` 等）直接写短名即可，
`.exe` 后缀可加可不加。

---

## TTY / profile 执行差异

| 场景 | 行为 |
|------|------|
| 用户手动执行 | 加载 PowerShell profile → alias 生效 → `ls` = `Get-ChildItem` |
| 工具执行 `pwsh -Command` | profile 是否加载取决于调用方式，**不可依赖** |

结论（两条硬规则）：

1. **冲突命令一律加 `.exe`**，无论 profile 是否加载。
2. **不要靠 `-NoProfile` 绕开冲突**，行为不可控。

---

## 禁止清单

```
Get-ChildItem     ❌  →  ls.exe     ✅
Get-Content       ❌  →  cat.exe    ✅
Select-String     ❌  →  grep       ✅
Select-Object     ❌  →  head/tail/sort.exe/awk 风格管道  ✅
Where-Object      ❌  →  grep       ✅
ForEach-Object    ❌  →  xargs / while 循环  ✅
Copy-Item         ❌  →  cp.exe     ✅
Move-Item         ❌  →  mv.exe     ✅
Remove-Item       ❌  →  rm.exe     ✅
New-Item (建文件) ❌  →  touch      ✅
Start-Sleep       ❌  →  sleep.exe  ✅
Write-Output      ❌  →  echo.exe   ✅
```

例外（只有这些 PowerShell 语法是必要的）：调用工具时的参数绑定、`$var` 变量、
`-ErrorAction`/`try` 捕获、以及 coreutils 没有对应物的 cmdlet（如 `Invoke-WebRequest`、
`Compress-Archive`、`Get-Process` 等）。

---

## 常用用法速查

### 文件操作

```powershell
ls.exe -la                     # 列出目录（含隐藏文件）
la                             # 同上
cat.exe file.txt               # 查看文件
head -n 20 file.txt
tail -n 10 file.txt
tac file.txt                   # 倒序输出
cp.exe source dest
mv.exe source dest
rm.exe file
find . -name "*.rs"
grep -r "pattern" .
diff file1 file2
cmp file1 file2                # 逐字节比较
```

### 文本处理

```powershell
sort.exe file.txt              # 排序
sort.exe -u file.txt           # 去重排序
wc -l file.txt                 # 行数
tr 'a-z' 'A-Z' < file.txt      # 小写转大写
sed 's/old/new/g' file.txt     # 替换
```

### 系统信息

```powershell
df -h            # 磁盘空间
free             # 内存
dfree            # TUI 磁盘分析（需交互，工具里别用）
winfo            # TUI neofetch（需交互，工具里别用）
wtop             # TUI 进程监视器（需交互，工具里别用）
which cmd        # 命令路径
which -a cmd     # 所有匹配路径
```

> TUI 命令（`dfree` / `winfo` / `wtop`）在非交互工具调用里会挂住，不要用。

### 归档

```powershell
tar -cf archive.tar dir/
tar -xf archive.tar
tar -czf archive.tar.gz dir/
```

### 管道

```powershell
cat.exe file.txt | grep "error" | sort.exe | uniq
find . -name "*.tmp" | xargs rm.exe
echo.exe "data" | tee output.txt
```

---

## 关于 `coreutils.exe --list`

```powershell
coreutils.exe --list
# arch            [microsoft]
# cmp             [uutils]
# dfree           [custom]
```

标签含义：`[microsoft]` 核心工具 · `[uutils]` 额外 uutils 生态 · `[custom]` 自研 Windows 原生工具。
