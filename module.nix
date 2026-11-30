# nix-darwin module: the alt app as a launchd agent at login, reading
# $XDG_CONFIG_HOME/alt/config.toml. Activation copies the app to the package's `bundle` path and
# signs it with rcodesign under an identity derived from `seed`, a file activation writes on the
# machine when it is absent: every build meets one designated requirement, so its Accessibility
# permission survives rebuilds. The configuration's JSON Schema
# is at share/alt/config.schema.json in the system profile. With `glove80.enable`, the keyboard's
# firmware is at share/alt/glove80.uf2 there for `alt setup` to flash. The app logs to the
# unified log. `self` is the alt flake.
self:
{
  config,
  lib,
  pkgs,
  ...
}:
let
  service = config.services.alt;
  inherit (service.package) bundle;
  agent = config.launchd.user.agents.alt.serviceConfig.Label;
  user = lib.escapeShellArg config.system.primaryUser;
in
{
  options.services.alt = {
    enable = lib.mkEnableOption "keyboard, pointer, window and display behaviour outside the terminal";

    package = lib.mkOption {
      type = lib.types.package;
      default = pkgs.callPackage ./package.nix { };
      defaultText = lib.literalMD "this flake's package";
      description = "The alt package, whose `app` output holds the app bundle.";
    };

    glove80 = {
      enable = lib.mkEnableOption "the Glove80's firmware, which `alt setup` flashes";

      package = lib.mkOption {
        type = lib.types.package;
        default = self.packages.${pkgs.stdenv.hostPlatform.system}.glove80;
        defaultText = lib.literalMD "this flake's `glove80` package";
        description = "The Glove80 firmware, whose output holds share/alt/glove80.uf2.";
      };
    };

    seed = lib.mkOption {
      type = lib.types.str;
      default = "/var/db/alt/seed";
      description = ''
        Absolute path of the 64-hex-character seed file that the app's signing identity derives
        from. Activation writes it from random bytes when it is absent, readable by root alone,
        and reads it in place after the activation's earlier steps, so a secrets module may
        install one that several machines share.
      '';
    };

    path = lib.mkOption {
      type = lib.types.listOf lib.types.package;
      default = [ ];
      description = "Packages on the PATH of `exec` commands.";
    };
  };

  # nix-darwin's launchd.user.agents.<name>.serviceConfig declares no AssociatedBundleIdentifiers.
  options.launchd.user.agents = lib.mkOption {
    type = lib.types.attrsOf (
      lib.types.submodule {
        options.serviceConfig = lib.mkOption {
          type = lib.types.submodule {
            options.AssociatedBundleIdentifiers = lib.mkOption {
              type = lib.types.nullOr (lib.types.either lib.types.str (lib.types.listOf lib.types.str));
              default = null;
              description = "Bundle identifiers whose apps System Settings names for the job.";
            };
          };
        };
      }
    );
  };

  config = lib.mkIf service.enable {
    environment.systemPackages = [
      service.package
    ]
    ++ lib.optional service.glove80.enable service.glove80.package;
    # Links the schema and the firmware into /run/current-system/sw/share, on XDG_DATA_DIRS.
    environment.pathsToLink = [ "/share/alt" ];

    # Runs as root, after the activation's `mkAfter` steps (order 1500), such as a secrets module
    # installing the seed. Writes the seed when it is absent, derives the signing identity, which fails the activation when it cannot
    # be derived, trusts its certificate for code signing, then copies and signs the app unless the
    # installed executable is this build, by its Mach-O UUID, and validly signed; the agent restarts
    # onto a changed certificate or app.
    system.activationScripts.postActivation.text = lib.mkOrder 1600 ''
      alt_restart=
      if [ ! -e ${lib.escapeShellArg service.seed} ]; then
        /usr/bin/install -d -m 0700 "$(/usr/bin/dirname ${lib.escapeShellArg service.seed})"
        (umask 077 && /usr/bin/openssl rand -hex 32 > ${lib.escapeShellArg service.seed})
      fi
      alt_identity=$(${service.package}/bin/signing-identity ${lib.escapeShellArg service.seed}) || {
        echo "alt: deriving the signing identity failed" >&2
        exit 1
      }
      alt_certificate=$(mktemp)
      printf '%s\n' "$alt_identity" | /usr/bin/sed '/BEGIN PRIVATE KEY/,$d' > "$alt_certificate"
      if ! /usr/bin/security verify-cert -q -p codeSign -c "$alt_certificate" >/dev/null 2>&1; then
        /usr/bin/security add-trusted-cert -d -r trustRoot -p codeSign "$alt_certificate"
        /usr/bin/tccutil reset Accessibility ${service.package.identifier}
        alt_restart=1
      fi
      rm "$alt_certificate"

      alt_app=${service.package.app}/Applications/${baseNameOf bundle}
      alt_uuid() {
        ${lib.getExe' pkgs.cctools "otool"} -l "$1/Contents/MacOS/alt" 2>/dev/null \
          | ${lib.getExe pkgs.gawk} '$1 == "uuid" { print $2; exit }'
      }
      if [ "$(alt_uuid ${bundle})" != "$(alt_uuid "$alt_app")" ] || ! /usr/bin/codesign --verify ${bundle} 2>/dev/null; then
        rm -rf ${bundle}
        cp -R "$alt_app" ${bundle}
        chmod -R u+w ${bundle}
        printf '%s\n' "$alt_identity" \
          | ${lib.getExe pkgs.rcodesign} sign --timestamp-url none --pem-file /dev/stdin ${bundle} >/dev/null
        alt_restart=1
      fi
      unset alt_identity

      if [ -n "$alt_restart" ]; then
        /bin/launchctl kickstart -k "gui/$(/usr/bin/id -u ${user})/${agent}" || true
      fi
    '';

    # The agent runs the app's executable, outside the store, so System Settings names it after
    # the app.
    launchd.user.agents.alt.serviceConfig = {
      ProgramArguments = [
        "${bundle}/Contents/MacOS/alt"
        "run"
      ];
      AssociatedBundleIdentifiers = service.package.identifier;
      EnvironmentVariables.PATH = lib.makeBinPath service.path + ":/usr/bin:/bin";
      RunAtLoad = true;
      KeepAlive = true;
      ProcessType = "Interactive";
    };
  };
}
