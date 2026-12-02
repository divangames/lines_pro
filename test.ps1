$ErrorActionPreference='Stop'
$root=$PSScriptRoot
$env:RUSTUP_HOME=Join-Path $root '.tools\rustup'
$env:CARGO_HOME=Join-Path $root '.tools\cargo'
$toolchain=Join-Path $env:RUSTUP_HOME 'toolchains\stable-x86_64-pc-windows-gnu'
$llvm=Join-Path $root '.tools\llvm\llvm-mingw-20261117-msvcrt-x86_64\bin'
$env:PATH="$env:CARGO_HOME\bin;$llvm;$toolchain\lib\rustlib\x86_64-pc-windows-gnu\bin\self-contained;$env:PATH"
$env:RUSTFLAGS='-C dlltool=llvm-dlltool.exe'
$env:CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=Join-Path $llvm 'x86_64-w64-mingw32-clang.exe'
Push-Location $root
try{& "$env:CARGO_HOME\bin\cargo.exe" test --release --target x86_64-pc-windows-gnu;if($LASTEXITCODE -ne 0){throw 'Tests failed'}}finally{Pop-Location}
