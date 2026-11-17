# alt

Keyboard, pointer, window and display behaviour on macOS, from `$XDG_CONFIG_HOME/alt/config.toml`.

## Commands

| Command      | Effect                                        |
| ------------ | --------------------------------------------- |
| `alt`        | checks the configuration                      |
| `alt run`    | the daemon                                    |
| `alt edit`   | edits the configuration, writing it once valid |
| `alt log`    | streams the daemon's log                      |
| `alt schema` | prints the configuration's JSON Schema        |
| `alt setup`  | grants Accessibility; flashes the Glove80     |

## Configuration

```toml
[mouse]
natural_scrolling = false

[displays]
sync_brightness = true

[shortcuts]
home = { open = "org.mozilla.firefox" }
ctrl-alt-arrow_left = { tile = "left" }
cmd-h = []

["com.mitchellh.ghostty"]
on_launch = "full_screen"
shortcuts.cmd-h = false
```

[`config.toml`](config.toml) is the full example.

| Table                     | Key                 | Value                                       |
| ------------------------- | ------------------- | ------------------------------------------- |
| `[mouse]`                 | `natural_scrolling` | bool                                        |
| `[displays]`              | `sync_brightness`   | bool; external displays follow the built-in |
| `[shortcuts]`             | any shortcut        | binding                                     |
| `["<bundle identifier>"]` | `on_launch`         | command, run when its main window opens     |
|                           | `shortcuts.<shortcut>` | binding, while the application is in front |

| Shortcut                 | Example                       |
| ------------------------ | ----------------------------- |
| `ctrl-alt-shift-cmd-key` | `cmd-h`, `ctrl-alt-arrow_left`, `f6`, `page_up` |

| Binding          | Effect                          |
| ---------------- | ------------------------------- |
| command          | runs it; drops the key          |
| `[]`             | drops the key                   |
| `false`          | passes the key to the application |

| Verb                | Argument                                   |
| ------------------- | ------------------------------------------ |
| `press`             | shortcut                                   |
| `type`              | text                                       |
| `open`              | bundle identifier                          |
| `force_quit`        | bundle identifier                          |
| `full_screen`       |                                            |
| `full_screen_tile`  | `left`, `right`                            |
| `tile`              | `left`, `right`, `top`, `bottom`, `top_left`, `top_right`, `bottom_left`, `bottom_right` |
| `fill`              |                                            |
| `center`            |                                            |
| `move_to`           | `built_in`, `next`, `previous`, display name |
| `resize`            | `{ width = int, height = int }`            |
| `connect`           | Bluetooth name or address                  |
| `disconnect`        | Bluetooth name or address                  |
| `toggle_connection` | Bluetooth name or address                  |
| `exec`              | shell command                              |
| `notify`            | `strftime` template                        |

A command is a verb, `{ verb = argument }`, or a list of them.

## Nix

```nix
services.alt = {
  enable = true;
  seed = "/path/to/seed";
  glove80.enable = true;
};
```
