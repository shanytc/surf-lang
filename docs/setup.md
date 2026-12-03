# Installing tools: `--setup`

```console
> sulfur-lang --setup [target] [--force]
```

`--setup` downloads and installs the assemblers and linkers the backends need, then exits. Tools that
are already installed (anywhere the compiler [looks for them](backends-and-linkers.md#where-tools-are-found))
are left alone unless you add `--force`.

| Target | Installs | Notes |
|---|---|---|
| `all` (default) | `masm`, `nasm` and `fasm` | everything the three backends need |
| `masm` | the MASM32 SDK: `ml.exe`, `link.exe`, import libraries | runs MASM32's own installer, which puts it in `C:\masm32` |
| `nasm` | NASM 3.02, plus GoLink if no linker for NASM is installed | NASM has no linker of its own |
| `fasm` | FASM 1.73.32 | needs nothing else: it writes executables itself |
| `golink` | GoLink | a standalone linker |
| `llvm` | LLVM (for `lld-link`) | through `winget install LLVM.LLVM` |

## What happens

```console
> sulfur-lang --setup fasm --force
fasm: downloading https://flatassembler.net/fasmw17332.zip
fasm: checksum ok (57cbffd990908b7526de48fb642937887bf9298f463c2f4039c8c19534406baa)
fasm: installed at C:\Users\you\AppData\Local\sulfur\tools\fasm\FASM.EXE
```

1. **Download** from the project's official site with Windows' built-in `curl.exe`.
2. **Verify**: the file's SHA-256 must equal the checksum pinned in the compiler
   (`src/setup.rs`). If it doesn't, the file is deleted and nothing is installed:

   ```text
   error: fasm: checksum mismatch for https://flatassembler.net/fasmw17332.zip
     expected sha256 57cbffd9...
     got      sha256 ...
   The file is not the one this version of sulfur-lang was checked against (the publisher may have
   updated it, or it was tampered with), so nothing was installed.
   ```

3. **Install**: NASM, FASM and GoLink are unpacked (with Windows' `tar.exe`) into the tools folder,
   `%LOCALAPPDATA%\sulfur\tools\<name>` (or `$SULFUR_TOOLS_DIR`). No administrator rights needed.
   MASM32 is a Windows installer: it is verified the same way, then started, and you follow its
   prompts. LLVM is installed by winget, which verifies its own downloads.
4. **Check**: the compiler looks for the tool again and reports where it is.

## Pinned downloads

| Package | Source | SHA-256 |
|---|---|---|
| NASM 3.02 | `https://www.nasm.us/pub/nasm/releasebuilds/3.02/win64/nasm-3.02-win64.zip` | `161d0bfaff53c2f9e9f3e69fd0672323ebabafd1268976a5cec11be92a19aee7` |
| FASM 1.73.32 | `https://flatassembler.net/fasmw17332.zip` | `57cbffd990908b7526de48fb642937887bf9298f463c2f4039c8c19534406baa` |
| GoLink | `https://www.godevtool.com/Golink.zip` | `f0f682c5fc55217f5b93922475910840f5dcd8467f7891df12d7856554c3d160` |
| MASM32 SDK 11 | `http://www.masm32.com/download/masm32v11r.zip` | `362a88632cd646d46d580d3da8342e0b95bc666a8f54764e5c4153b6d8c7fdeb` |

Notes:

- **MASM32 is downloaded over plain HTTP**, because masm32.com's HTTPS certificate has expired. The
  pinned checksum is what guarantees you get the expected file.
- **FASM's author sometimes re-uploads the zip without changing its version.** When that happens the
  checksum no longer matches and `--setup fasm` refuses to install. Download it yourself from
  <https://flatassembler.net>, check it, unpack it to `C:\fasm` (or set `SULFUR_FASM`), or update the
  pinned checksum in `src/setup.rs` once you trust the new file. (This is also why `winget install fasm.fasm`
  currently fails.)

## Other ways to install

Everything `--setup` does can be done by hand; the compiler finds the tools in their usual places:

| Tool | By hand |
|---|---|
| MASM32 | run the installer from <https://www.masm32.com>; keep the default `C:\masm32` |
| NASM | `winget install NASM.NASM`, or the installer from <https://www.nasm.us> |
| FASM | unpack the zip from <https://flatassembler.net> to `C:\fasm` |
| Visual Studio linker (`msvc`) | Visual Studio or its Build Tools, with the "Desktop development with C++" workload |
| LLVM (`lld`) | `winget install LLVM.LLVM` |
| GoLink | unpack the zip from <https://www.godevtool.com> to `C:\GoLink` |

Anything else: point the compiler at it with `--assembler`/`--linker-path` or the
[environment variables](cli.md#using-specific-tools---assembler---linker-path).

## Removing tools

Delete `%LOCALAPPDATA%\sulfur\tools` (or one folder inside it). MASM32 has its own uninstaller;
LLVM is removed with `winget uninstall LLVM.LLVM`.

## Antivirus warnings

Some antivirus programs flag the programs Sulfur builds (small executables without a C runtime, built
and run straight away). These are false positives; the test suite in particular builds and runs
hundreds of them under `target\tmp`. If it gets in the way, exclude that folder.
