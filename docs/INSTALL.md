# Installing Typechest

Get the installer from the [releases page](https://github.com/fabwaseem/typechest/releases).

## Check the download

Every release has a file named `SHA256SUMS.txt`. Work out the checksum of your download and compare it with the line for that file.

```powershell
Get-FileHash .\Typechest_0.1.0_x64-setup.exe
```

If they differ, delete the file and download it again.

## Windows

Run the `.exe`. It installs for your account only and needs no administrator rights. If Microsoft's WebView2 runtime is missing, the installer downloads it from Microsoft.

The installer is **not signed**, so Windows may say "Windows protected your PC". If the checksum matches, choose **More info**, then **Run anyway**.

## Linux and macOS

There are no downloads yet. [Development](DEVELOPMENT.md) explains how to build Typechest. It has never been run on these systems.

## Removing Typechest

On Windows, uninstall it as usual. The uninstaller turns off the fonts Typechest turned on.

On Linux and macOS, first open Typechest and choose **Settings**, **Turning fonts on**, **Turn all off**. Then remove the app. If the app is already gone, delete this folder. It holds only Typechest's copies, never your originals:

- Linux: `~/.local/share/fonts/Typechest`
- macOS: `~/Library/Fonts/Typechest`

Your list of fonts, projects and jobs stays in Typechest's data folder. [Privacy](PRIVACY.md) says where that is.
