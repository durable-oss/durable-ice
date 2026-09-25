{ pkgs, lib, config, inputs, ... }:

let
  # iced's windowing stack (winit, wayland-sys, xkbcommon-dl) dlopens these
  # at *runtime*. pkg-config finding them is enough for `cargo build`; without
  # them on LD_LIBRARY_PATH too, the examples build and then panic the moment
  # they open a window. Same set as phosphortiger's.
  guiRuntimeLibs = with pkgs; [
    wayland
    libxkbcommon
    fontconfig
    libX11
    libXcursor
    libXrandr
    libxi
    libxcb
  ];
in
{
  packages = with pkgs; [
    git
    libyaml
    openssl
    zig
    pkg-config
    wayland-protocols
  ] ++ guiRuntimeLibs;

  languages.rust = {
    enable = true;
    channel = "nightly";
    targets = [ "x86_64-unknown-linux-musl" ];
    components = [ "rustc" "cargo" "clippy" "rustfmt" "rust-analyzer"];
  };

  enterShell = ''
    export LD_LIBRARY_PATH="${lib.makeLibraryPath guiRuntimeLibs}:$LD_LIBRARY_PATH"
  '';
}
