{
  description = "Reverses the mouse wheel and syncs external displays' brightness on macOS";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";

  outputs =
    { self, nixpkgs }:
    let
      system = "aarch64-darwin";
      pkgs = nixpkgs.legacyPackages.${system};
      inherit (pkgs) lib;
      inherit (lib.importTOML ./Cargo.toml) package;
      app = "Applications/Alt.app";
      infoPlist = pkgs.writeText "Info.plist" (
        lib.generators.toPlist { escape = true; } {
          CFBundleExecutable = package.name;
          CFBundleIdentifier = "something-in-reality.alt";
          CFBundleName = "Alt";
          CFBundlePackageType = "APPL";
          CFBundleShortVersionString = package.version;
          CFBundleVersion = package.version;
          LSAppNapIsDisabled = true;
          LSUIElement = true;
        }
      );
    in
    {
      packages.${system}.default = pkgs.rustPlatform.buildRustPackage {
        pname = package.name;
        inherit (package) version;

        src = lib.fileset.toSource {
          root = ./.;
          fileset = lib.fileset.unions [
            ./Cargo.toml
            ./Cargo.lock
            ./src
          ];
        };
        cargoLock.lockFile = ./Cargo.lock;

        # Keeps the build directory's random name out of the app, so that equal sources give an equal
        # signature.
        preBuild = ''
          export RUSTFLAGS="--remap-path-prefix=$NIX_BUILD_TOP=/build"
        '';

        nativeBuildInputs = [ pkgs.rcodesign ];
        # Links DisplayServices, a private framework.
        buildInputs = [ pkgs.apple-sdk.privateFrameworksHook ];

        postInstall = ''
          mkdir -p $out/${app}/Contents
          mv $out/bin $out/${app}/Contents/MacOS
          cp ${infoPlist} $out/${app}/Contents/Info.plist
        '';
        # An ad hoc signature, which covers the executable as the earlier phases leave it.
        postFixup = "rcodesign sign $out/${app}";

        meta = {
          inherit (package) description;
          platforms = [ system ];
        };
      };

      checks = self.packages;

      formatter.${system} = pkgs.nixfmt;

      devShells.${system}.default = pkgs.mkShell {
        inputsFrom = [ self.packages.${system}.default ];
        packages = [
          pkgs.clippy
          pkgs.rust-analyzer
          pkgs.rustfmt
        ];
        shellHook = "enablePrivateFrameworks";
      };

      darwinModules.default =
        { config, ... }:
        {
          launchd.user.agents.alt = {
            command = "${self.packages.${system}.default}/${app}/Contents/MacOS/alt";
            serviceConfig = {
              KeepAlive = true;
              RunAtLoad = true;
              ProcessType = "Interactive";
              StandardErrorPath = "${config.system.primaryUserHome}/Library/Logs/alt.log";
            };
          };
        };
    };
}
