# hyprcustard

A complete desktop for Hyprland, set up from one app. Hyprland gives you windows and workspaces;
hyprcustard adds the rest: a bar, an app launcher, notifications, wallpaper, a lock screen,
hotkeys and settings for your screens, sound and input, all in one look.

![A hyprcustard desktop: the bar, the hyprcustard app, a terminal and a file manager in colors taken from the wallpaper](docs/desktop.png)

- **One look everywhere.** Pick a wallpaper and its colors reach your windows, bar, lock screen,
  terminal, and GTK and Qt apps. Save the whole look as a theme, and share it as a file.
- **The parts of a desktop.** A bar with a launcher, notifications, sound, Wi-Fi and Bluetooth
  panels and a power menu; a lock screen; clipboard history; Alt+Tab with live windows; an
  overview of your workspaces.
- **Settings without editing files.** Displays, night light, sound, keyboard and mouse, default
  apps, hotkeys, animations, gaps, blur and window rules.
- **Your config stays yours.** hyprcustard adds to your `hyprland.lua`, backs up every file before
  it writes, and can take everything back out.

Every part is optional. Use all of it as your desktop, or only the pages you like.

It comes in three styles:

| Neumorphic (the default) | Neubrutalism | Frosted acrylic |
|---|---|---|
| ![Neumorphic](docs/style-neumorphic.png) | ![Neubrutalism](docs/style-neubrutalism.png) | ![Frosted acrylic](docs/style-acrylic.png) |

**Contents:** [Before you start](#before-you-start) · [Install](#install) ·
[Set up your desktop](#set-up-your-desktop) · [Everyday use](#everyday-use) ·
[Make it yours](#make-it-yours) · [Your config files](#your-config-files) ·
[Updating](#updating) · [Removing it](#removing-it) · [Getting help](#getting-help)

---

## Before you start

You need **Hyprland 0.57 or newer**, which is configured in Lua (`~/.config/hypr/hyprland.lua`). A
new Hyprland install is fine, and so is a config you wrote yourself. If you have no `hyprland.lua`
yet, hyprcustard offers to start one from Hyprland's own example.

hyprcustard isn't meant for ready-made setups that manage Hyprland for you, such as Omarchy, HyDE,
end-4's dots, ML4W or Caelestia. Their tools change the same settings and would undo its changes.

## Install

### Arch Linux

1. **Trust the key** the packages are signed with:

   ```sh
   curl -sL https://raw.githubusercontent.com/ManofJELLO/hyprcustard/main/packaging/hyprcustard.asc \
     | sudo pacman-key --add -
   sudo pacman-key --lsign-key BA48547D9A95A6F8F421253B82ECC5B81415F831
   ```

2. **Add the repository** at the end of `/etc/pacman.conf`:

   ```ini
   [hyprcustard]
   Server = https://github.com/ManofJELLO/hyprcustard/releases/download/repo
   ```

3. **Install hyprcustard**:

   ```sh
   sudo pacman -Syu hyprcustard
   ```

4. **Install the programs the desktop is built from.** hyprcustard sets these up but doesn't
   install them. For the full desktop:

   ```sh
   sudo pacman -S --needed quickshell awww hyprlock hypridle hyprsunset hyprpolkitagent \
     xdg-desktop-portal-hyprland qt6ct wireplumber cliphist wl-clipboard hyprshot slurp \
     wf-recorder papirus-icon-theme ttf-0xproto-nerd otf-monaspace-nerd
   ```

   On a laptop, add `brightnessctl` and `power-profiles-daemon`.

<details>
<summary>What each one is for, if you want to pick</summary>

| Package | What it gives you |
|---|---|
| `quickshell` | The bar, launcher, notifications, power menu, window switcher and workspace overview |
| `awww` | Wallpaper. `hyprpaper` and `swaybg` work too, and `mpvpaper` (from the AUR) plays videos |
| `hyprlock`, `hypridle` | The lock screen, and locking or sleeping while you are away |
| `hyprsunset` | Night light |
| `hyprpolkitagent` | The window that asks for your password when an app needs it |
| `xdg-desktop-portal-hyprland` | Screen sharing |
| `qt6ct` | Your colors and style in Qt apps |
| `wireplumber` | Volume keys, and the sound page and panel |
| `cliphist`, `wl-clipboard` | Clipboard history |
| `hyprshot`, `slurp`, `wf-recorder` | Screenshots and screen recordings |
| `papirus-icon-theme` | Icons whose folders take your accent color |
| `ttf-0xproto-nerd`, `otf-monaspace-nerd` | The fonts of the three styles, and the bar's icons |
| `brightnessctl` | A laptop's brightness keys, and dimming while idle |
| `power-profiles-daemon` | Power saver, balanced and performance, in the bar's panel |
| `udisks2` | USB sticks that mount when plugged in, to open and eject from the bar |
| `hyprpm` | Hyprland plugins, for title bars and window shaders |

</details>

### Other distributions

Each [release](https://github.com/ManofJELLO/hyprcustard/releases) has a
`hyprcustard-<version>-x86_64.tar.gz`. Put `hyprcustard` and `custard-watch` from it on your
`PATH`, and `hyprcustard.desktop` in `~/.local/share/applications/`. It needs ffmpeg and a recent
Qt 6 (the download is built with Qt 6.12). If it doesn't start with your Qt, build it instead,
with Rust 1.82 or newer, a C++ compiler and Qt 6.4 or newer:

```sh
git clone https://github.com/ManofJELLO/hyprcustard
cd hyprcustard
cargo build --release
make install PREFIX=~/.local
```

Then install the programs in the table above from your distribution. Package names may differ.

---

## Set up your desktop

Log in to Hyprland and run `hyprcustard` from a terminal. With Hyprland's example config, Super+Q
opens kitty, if you have it installed.

Work down this list, or stop wherever you like. Nothing changes until you press something.

### 1. See what you have

![The Overview page](docs/overview.png)

**Overview** lists the parts of a desktop and what fills each one now. A hollow dot is a part that
nothing fills or that isn't in use, and the row says what to install for it. Come back here at the
end to see what is left.

Some parts have no page of their own, such as **Password prompts**. Press **Show** there, then
**Add to my config** to start it at login.

### 2. Put up the bar

On **Bar**, press **Set up the bar**, **Start it**, then **Start it at login**. If your config
already starts another bar, the page offers to replace it and can give it back later.

On **Notifications**, turn on **Show them with the bar**.

### 3. Pick a wallpaper

![The Wallpaper page](docs/wallpaper.png)

On **Wallpaper**, click a picture to put it up. Yours are found in `~/Pictures/Wallpapers` and
other usual places, and you can add folders. Then have it start at login, further down the page.

### 4. Choose colors

![The Colors page](docs/colors.png)

On **Colors**, take them from the wallpaper, a palette such as Catppuccin, Gruvbox or Nord, or any
color you like, and press **Apply**. Below, each of your apps is listed. If one needs a line in its
config to use the colors, **Add it for me** puts it there.

**Keep following the wallpaper** recolors the desktop whenever the wallpaper changes.

### 5. Choose a style and fonts

On **Themes**, pick **Neumorphic**, **Neubrutalism** or **Frosted acrylic**, and the fonts your
apps use. On **GTK and Qt**, choose the **Custard** theme for GTK apps and for Qt apps so they
match. Apps that are already open change when you restart them.

If the page says Qt apps aren't reading qt6ct's settings, add this line to `hyprland.lua`, then log
out and in:

```lua
hl.env("QT_QPA_PLATFORMTHEME", "qt6ct")
```

### 6. Turn on the hotkeys

![The Keys page](docs/keys.png)

First choose your browser, file manager, editor and terminal on **Default apps**. Then, on
**Keys**, press **Turn on the suggested keys**. Keys your config already uses are left alone, and
the page names them so you can choose another.

### 7. Lock screen and sleep

![The Lock and idle page](docs/lock.png)

On **Lock and idle**, set up the lock screen, then choose how long to wait before the computer
locks, turns the screen off or sleeps, and press **Turn it on**.

### 8. Screens, sound and input

**Displays** arranges your screens and sets their resolution, refresh rate and scale. If a change
leaves a screen dark, do nothing: it goes back after 15 seconds. The night light is at the bottom
of the page. **Sound** picks your speakers and microphone, and **Input** sets keyboard layouts and
your mouse and touchpad.

That's your desktop. Log out and back in once to check that everything starts by itself.

---

## Everyday use

![The app launcher over the desktop](docs/launcher.png)

The suggested hotkeys, all of which you can change on **Keys**:

| Key | What it does |
|---|---|
| Super+Space | App launcher |
| Super+Return | Terminal |
| Super+B / Super+E / Super+T | Browser / file manager / text editor |
| Alt+Tab | Switch windows, with live pictures |
| Super+Tab | All workspaces; drag windows between them |
| Super+V | Clipboard history |
| Super+N | Notifications |
| Super+/ | System stats, and a list of all your hotkeys |
| Super+L | Lock |
| Super+Backspace | Log out, sleep, restart or shut down |
| Print / Shift+Print / Alt+Print | Screenshot of an area / the screen / a window |
| Ctrl+Print / Ctrl+Shift+Print | Record an area / the screen; press again to stop |

On the bar:

- **The custard at the left** opens the launcher. Right-click it for hyprcustard's settings.
- **Volume**: right-click for speakers, microphone and each app's volume.
- **Wireless**: click for Wi-Fi and Bluetooth.
- **The mark at the right end**: click for notifications, system stats, brightness, night light and
  drives. Right-click for the power menu.

## Make it yours

![The Look page](docs/look.png)

- **Look**, **Animation** and **Window rules** change how windows look and move. Changes show on
  your desktop as you make them.
- **Bar** chooses what the bar shows, where it sits, and how its launcher and power menu look.
- **Icons** sets icons and the mouse cursor for every app.
- **Title bars** adds bars with close, maximize and float buttons to your windows. They come from
  a Hyprland plugin that the **Plugins** page installs.
- **Effects** and **Shaders** put visual effects on windows, with the
  [HyprWindowShade](https://github.com/ManofJELLO/HyprWindowShade) plugin from the same page.
- **Custard Fish** sets up a [voice assistant](https://github.com/ManofJELLO/custard-fish) that
  answers through Claude Code or another agent.

When you like what you have, **Themes → Saved themes → Save as theme** keeps it, so you can try
something else and come back.

**About saving:** most pages save as you go. Pages that change Hyprland itself, such as Look and
Input, wait for **Save** at the top (or Ctrl+S). The top of the window says which kind of page you
are on.

The [guide](docs/guide.md) explains every page in detail.

## Your config files

hyprcustard writes to `hyprland.lua` only between marker comments like these, and the rest of the
file stays as you wrote it:

```lua
-- >>> HyprCustard look (managed by hyprcustard) >>>
...
-- <<< HyprCustard look (managed by hyprcustard) <<<
```

- Don't edit between the markers. The app rewrites what is there.
- Where one of your own lines does the same job, such as starting another bar, hyprcustard asks
  first. It then comments the line out instead of deleting it, and a button on the same page gives
  it back.
- Backups of every file it changes are in `~/.config/hyprcustard/backups/`.

## Updating

hyprcustard updates with the rest of your system: `sudo pacman -Syu`. The bar restarts itself when
it has a new version.

If you use title bars or window shaders, press **Update all** on the **Plugins** page after each
Hyprland update. Plugins have to be rebuilt for the new version.

## Removing it

On **Settings**, press **Take hyprcustard out**. **See what it would change** shows you first. It
removes everything the app added to your config files and puts back every line of yours it had
commented out. Then uninstall the package:

```sh
sudo pacman -R hyprcustard
```

Your saved themes and backups stay in `~/.config/hyprcustard/` until you delete that folder. To
undo a single thing, see [Undoing things](docs/guide.md#undoing-things) in the guide.

## Getting help

Open an [issue](https://github.com/ManofJELLO/hyprcustard/issues/new/choose) for a problem, a
question or an idea. For a problem, **Settings → Reporting a problem → Show the details** collects
what helps most, for you to look over and copy.

---

hyprcustard is an independent project. It is not affiliated with or endorsed by Hyprland or its
developers.

MIT license. See [LICENSE](LICENSE).
