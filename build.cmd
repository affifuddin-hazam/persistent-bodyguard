@echo off
rem Builds PersistentBodyguards.asi (Rust, MSVC). Run from a "x64 Native Tools Command Prompt for VS 2022", or set
rem VCVARS to your vcvars64.bat. Paths of the machine it is built on are left out of the binary.
if defined VCVARS call "%VCVARS%" >nul
cd /d %~dp0
set RUSTFLAGS=--remap-path-prefix=%USERPROFILE%\.cargo\registry\src=crates --remap-path-prefix=%CD%=persistent-bodyguard
cargo build --release || exit /b 1
copy /y target\release\persistent_bodyguards.dll target\release\PersistentBodyguards.asi >nul
echo Built target\release\PersistentBodyguards.asi
