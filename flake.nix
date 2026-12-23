{
  description = "Galeed Desk";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    rust-overlay = {
      url = "github:oxalica/rust-overlay";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };

  outputs = { self, nixpkgs, rust-overlay }:
    let
      systems = [ "x86_64-linux" "aarch64-linux" ];
      forAll = f: nixpkgs.lib.genAttrs systems (system: f (import nixpkgs {
        inherit system;
        overlays = [ rust-overlay.overlays.default ];
      }));
    in {
      packages = forAll (pkgs:
        let
          toolchain = pkgs.rust-bin.fromRustupToolchainFile ./rust-toolchain.toml;
          rustPlatform = pkgs.makeRustPlatform { cargo = toolchain; rustc = toolchain; };
          runtimeLibs = with pkgs; [ libxkbcommon wayland libglvnd libx11 libxcursor libxrandr libxi ];
        in rec {
          galeed = rustPlatform.buildRustPackage {
            pname = "galeed";
            version = "0.1.4";
            src = self;
            cargoLock.lockFile = ./Cargo.lock;
            # As packaging/linux/build.sh builds it: `app` gives both shipped binaries, and notifications go
            # through the system's own program (notify-send).
            cargoBuildFlags = [ "-p" "app" "--features" "app/system-notifier" ];
            doCheck = false;
            nativeBuildInputs = [ pkgs.pkg-config pkgs.makeWrapper ];
            buildInputs = runtimeLibs;
            postInstall = ''
              # Keep only the two shipped binaries, named as the Linux packages name them.
              for b in $out/bin/*; do
                case "$(basename "$b")" in app|galeed) ;; *) rm "$b" ;; esac
              done
              mv $out/bin/app $out/bin/galeed-desk
              wrapProgram $out/bin/galeed-desk \
                --prefix LD_LIBRARY_PATH : ${pkgs.lib.makeLibraryPath runtimeLibs} \
                --suffix PATH : ${pkgs.lib.makeBinPath [ pkgs.libnotify ]}

              install -Dm644 packaging/linux/galeed-desk.desktop $out/share/applications/galeed-desk.desktop
              for png in packaging/icon/hicolor/*.png; do
                size=$(basename "$png" .png)
                install -Dm644 "$png" $out/share/icons/hicolor/''${size}x''${size}/apps/galeed-desk.png
              done
            '';
            meta = {
              description = "Galeed Desk";
              license = with nixpkgs.lib.licenses; [ mit cc0 ];
              mainProgram = "galeed-desk";
            };
          };
          default = galeed;
        });
    };
}
