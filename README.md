# alt

Two adjustments to macOS on Apple silicon, without settings:

- A mouse wheel scrolls the opposite way from the trackpad.
- External displays follow the built-in display's brightness, over DDC/CI.

## Install

With [nix-darwin](https://github.com/nix-darwin/nix-darwin), as a launchd agent:

```nix
inputs.alt.url = "github:something-in-reality/alt";

modules = [ inputs.alt.darwinModules.default ];
```

Leave alt's own `nixpkgs` input as it is: the Accessibility permission belongs to one build of the
app.

macOS asks for Accessibility at the first start; the wheel needs it. After an update, clear the
earlier build's permission, then allow the new one when macOS asks:

```sh
tccutil reset Accessibility something-in-reality.alt
launchctl kickstart -k gui/$(id -u)/org.nixos.alt
```

Errors are in `~/Library/Logs/alt.log`.
