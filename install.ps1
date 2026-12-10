if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    Write-Host "Rust is not installed. Installing it with rustup..."
    Invoke-WebRequest -Uri https://win.rustup.rs/x86_64 -OutFile "$env:TEMP\rustup-init.exe"
    & "$env:TEMP\rustup-init.exe" -y --profile minimal
    $env:Path += ";$env:USERPROFILE\.cargo\bin"
}

cargo install --git https://github.com/Selfnify/Edr --locked --force

Write-Host ""
Write-Host "edr is installed. Try: edr --help"
Write-Host "If the command is not found, open a new terminal."
