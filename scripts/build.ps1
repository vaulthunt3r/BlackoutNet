param([ValidateSet('x86_64-pc-windows-msvc','x86_64-pc-windows-gnu')][string]$Target='x86_64-pc-windows-msvc',[switch]$Package)
$ErrorActionPreference='Stop'
$root=Split-Path $PSScriptRoot -Parent
Push-Location $root
try {
 if(!(Get-Command cargo -ErrorAction SilentlyContinue)){throw 'Install Rust with rustup and reopen the terminal. See docs/BUILD.md.'}
 if(!(Get-Command npm -ErrorAction SilentlyContinue)){throw 'Install Node.js and npm. See docs/BUILD.md.'}
 & npm run build
 if($LASTEXITCODE){throw 'Frontend build failed.'}
 $flags=@()
 if($env:CARGO_ENCODED_RUSTFLAGS){$flags+=($env:CARGO_ENCODED_RUSTFLAGS -split [char]31)}
 elseif($env:RUSTFLAGS){throw 'Use CARGO_ENCODED_RUSTFLAGS instead of RUSTFLAGS so flags with spaces remain intact.'}
 $flags+=@('--remap-path-prefix',($root+'=.'),'--remap-path-prefix',($root.Replace('\','/')+'=.'))
 $cargoCache=if($env:CARGO_HOME){$env:CARGO_HOME}else{Join-Path ([Environment]::GetFolderPath('UserProfile')) '.cargo'}
 $flags+=@('--remap-path-prefix',($cargoCache+'=/cargo-home'))
 $profilePath=[Environment]::GetFolderPath('UserProfile')
 foreach($prefix in @($profilePath,$profilePath.Replace('\','/'))){
  if($prefix){$flags+=@('--remap-path-prefix',($prefix+'=/user-home'))}
 }
 $savedFlags=$env:CARGO_ENCODED_RUSTFLAGS
 try {
  $env:CARGO_ENCODED_RUSTFLAGS=$flags -join [char]31
  & cargo build --locked --release --target $Target --bin blackoutnet
  if($LASTEXITCODE){throw 'Native build failed.'}
 }finally{$env:CARGO_ENCODED_RUSTFLAGS=$savedFlags}
 if($Package){& (Join-Path $PSScriptRoot 'package.ps1') -BinaryDirectory (Join-Path $root ('target/'+$Target+'/release'))}
}finally{Pop-Location}
