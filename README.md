# edr

Share folders and files between machines, all at once. Built for developers.

## Install

Linux and macOS:

```
curl -fsSL https://raw.githubusercontent.com/Selfnify/Edr/main/install.sh | sh
```

Windows (PowerShell):

```
irm https://raw.githubusercontent.com/Selfnify/Edr/main/install.ps1 | iex
```

Windows also needs the Visual Studio C++ Build Tools. The installer will tell you if they are missing.

## Use

On the device that has the files:

```
edr make share
```

On the other device:

```
edr connect <ID>
```

Copy files on the same machine:

```
edr send <folder> --back-to-you <destination>
edr send <folder> --back-to-you <destination> --move
```

## Build from source

```
cargo build --release
```

## License

Apache License 2.0. See [LICENSE](LICENSE).
