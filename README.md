# hyprcustard

A desktop you assemble on Hyprland. hyprcustard fills in the parts Hyprland leaves to you: a bar
with its launcher and notifications, wallpaper, a lock screen and idle, desktop keys, clipboard
history, default apps and a voice assistant. It gives all of them, and your GTK and Qt apps, one
look of colors, fonts and style, saved as themes. It adds to your own `hyprland.lua` rather than
taking over, shows which parts of your desktop are filled and by what, and can undo all of it.

**Who it's for:** anyone running Hyprland they set up themselves, whether from the example
config Hyprland ships or from their own Lua, kept in one file or split across several. It
adds to your config rather than replacing it, and you can take it all back out.

It isn't meant for ready-made setups that manage Hyprland for you, such as Omarchy, HyDE,
end-4's dots, ML4W or Caelestia. Those have their own tools for the same settings, which
would set hyprcustard's changes back. If your config comes from one of them, the app says so
when it opens.

hyprcustard is an independent project. It is not affiliated with or endorsed by Hyprland or its
developers.

![The Look page](docs/look.png)

What you can do with it:

* **See your whole desktop**: what fills each part of it, from the bar to password prompts:
  hyprcustard's own piece, a program of yours, or nothing yet.
* **Hyprland's look**: gaps, borders and their gradients, rounding, opacity, dimming, shadow,
  glow, blur, wobble, window groups and their tab bar, zoom and more. Changes show on your
  desktop as you drag.
* **Hyprland's behavior**: layouts, focus, moving and snapping windows, groups, swallowing,
  workspaces, the cursor and touch gestures.
* **Input**: keyboard layouts and key repeat, mouse speed and acceleration, and touchpad,
  touchscreen and drawing tablet settings when you have one, and settings of each device's own,
  such as a mouse slower than the touchpad. A change that could lock you out goes back by itself
  unless you keep it.
* **Displays**: a picture of your screens to drag into place, with each one's resolution, refresh
  rate, scale and rotation. A screen that goes dark comes back by itself. A night light that warms
  the screen from the evening to the morning, through hyprsunset.
* **Sound**: the speakers and microphone everything uses, remembered after you log in again, and
  how each sound card or headset is used: off, stereo, surround or HDMI.
* **Date and time**: the time zone, network time, a 24-hour clock for the bar and the lock screen,
  and a hardware clock in local time for a computer that also starts Windows.
* **Window rules**: change the look for some windows, layers or workspaces only, such as a
  see-through terminal, blur behind the bar, or no gaps when a workspace has one window.
* **Animations**: every Hyprland animation, its speed, style and curve, with a curve editor and
  a preview.
* **Title bars**: bars on every window or only floating ones, drawn in the app's style, with
  buttons of your own.
* **Themes**: one style, one set of fonts and one opacity across the whole desktop. Save the
  whole look under a name, put all or parts of it on again, and share it as a file.
* **Wallpaper**: browse your wallpapers and put one up, through the wallpaper program you
  already use.
* **Colors**: one color scheme, from a palette, your wallpaper or a color you pick, written for
  Hyprland, Waybar, Quickshell, Rofi, Dunst, kitty, Ghostty, Starship, Claude Code, GTK and Qt apps, and
  hyprtoolkit apps such as hyprpwcenter. It can keep
  following your wallpaper as it changes.
* **Icons and cursors**: choose an icon theme and a cursor theme for every app at once.
* **GTK and Qt themes**: preview the GTK 3 and Kvantum themes you have installed, drawn
  by the toolkit itself, and use one with a click. GTK and Qt apps can also use **Custard**,
  hyprcustard's own GTK theme and Qt style, which look like this app and draw in your color
  scheme. A Kvantum theme can take on your color scheme too.
* **Bar**: a ready-made bar for the top or bottom of the screen, running in Quickshell, that
  follows your color scheme, with its own app launcher, power menu and notifications. Set it up,
  choose what it shows, and have it start at login.
* **Lock screen and idle**: hyprlock in your style, colors, font and wallpaper, and hypridle to
  lock, turn the screen off or suspend after the times you choose. Both are optional.
* **Hotkeys**: keys for volume, brightness, screenshots, screen recordings, clipboard history,
  your default apps, the lock screen and the bar's panels, and a list on the bar of what every
  hotkey you have does.
* **Window switcher**: Alt+Tab shows your open windows as live pictures, the last used first;
  let go of Alt to switch.
* **Workspace overview**: Super+Tab shows every workspace with its windows live; click to go,
  drag a window to move it.
* **Drives and battery**: USB sticks and memory cards mount when plugged in, to open or eject
  from the bar, and a laptop warns before its battery runs out.
* **Clipboard**: what you copied stays after its app closes, without holding up the next copy,
  and a key brings back earlier copies from a history.
* **Default apps**: which browser, file manager, editor, viewer and terminal things open in, chosen
  in one place. Apps that run in a terminal work too. The same page picks the keyring that keeps
  apps' passwords, and starts the apps that ask to start at login, which Hyprland skips.
* **Window shaders**: if you use the [HyprWindowShade](https://github.com/ManofJELLO/HyprWindowShade)
  plugin, set up its shaders on windows, their borders, bars and launchers, tune them with
  sliders, and preview them on a real window before you save.
* **Voice assistant**: install and set up [Fishsticks & Custard](https://github.com/ManofJELLO/fishsticks-and-custard),
  which answers through Claude Code or another agent, and give it keys.

hyprcustard edits your config in clearly marked blocks of its own, backs up every file before
it writes, and can undo each thing it does.

The app itself comes in three styles, and so do its bar, its Qt style and its GTK theme:

| Neumorphic (the default) | Neubrutalism | Frosted acrylic |
|---|---|---|
| ![Neumorphic](docs/style-neumorphic.png) | ![Neubrutalism](docs/style-neubrutalism.png) | ![Frosted acrylic](docs/style-acrylic.png) |

---

## Contents

- [Install](#install) · [What you need](#what-you-need)
- [First steps](#first-steps) · [How saving works](#how-saving-works) · [What it changes in your files](#what-it-changes-in-your-files)
- [Overview](#overview)
- Appearance: [Themes](#themes) · [Wallpaper](#wallpaper) · [Colors](#colors) · [Look](#look) · [Animation](#animation) · [Window rules](#window-rules) · [Title bars](#title-bars) · [Effects](#effects) · [Shaders](#shaders) · [Icons](#icons) · [GTK and Qt](#gtk-and-qt)
- Desktop: [Bar](#bar) · [Notifications](#notifications) · [Lock and idle](#lock-and-idle) · [Keys](#keys) · [Default apps](#default-apps) · [Fishsticks & Custard](#fishsticks--custard)
- System: [Displays](#displays) · [Sound](#sound) · [Date and time](#date-and-time) · [Behavior](#behavior) · [Input](#input) · [Plugins](#plugins) · [Settings](#settings)
- [Command line](#command-line) · [Undoing things](#undoing-things) · [Good to know](#good-to-know) · [Reporting a problem](#reporting-a-problem)

The sections follow the app's sidebar.

---

## Install

### Arch Linux: the pacman repository

Signed packages are published for every release. Set it up once, and hyprcustard then updates
with the rest of your system.

1. Trust the packaging key:

   ```sh
   curl -sL https://raw.githubusercontent.com/ManofJELLO/hyprcustard/main/packaging/hyprcustard.asc \
     | sudo pacman-key --add -
   sudo pacman-key --lsign-key BA48547D9A95A6F8F421253B82ECC5B81415F831
   ```

2. Add the repository to `/etc/pacman.conf`:

   ```ini
   [hyprcustard]
   Server = https://github.com/ManofJELLO/hyprcustard/releases/download/repo
   ```

3. Install it:

   ```sh
   sudo pacman -Sy hyprcustard
   ```

Open it from your app launcher, or run `hyprcustard`.

### Other distributions: the release download

Every [release](https://github.com/ManofJELLO/hyprcustard/releases) has a
`hyprcustard-<version>-x86_64.tar.gz` with a `.sha256` beside it. It holds the two programs,
`hyprcustard` and `custard-watch` (which keeps colors following the wallpaper, keeps what you
copied, starts the apps that ask to start at login, and joins Wi-Fi networks for the bar), plus a desktop
entry. Put both programs somewhere on your `PATH`, and the desktop entry in
`~/.local/share/applications/` if you want it in your launcher. They need Qt 6 (Qt Quick and
Qt Quick Controls) and ffmpeg.

The download is built on Arch Linux against the Qt version Arch has at the time (Qt 6.12 for
0.41). It uses parts of Qt that change between Qt versions, so it may not start on a
distribution with an older Qt. If it doesn't, [build it yourself](#building-it-yourself)
against your own Qt.

### Building it yourself

You need Rust 1.82 or newer, a C++ compiler and Qt 6.4 or newer.

```sh
git clone https://github.com/ManofJELLO/hyprcustard
cd hyprcustard
cargo build --release          # if Qt is not found: QMAKE=/usr/bin/qmake6 cargo build --release
make install PREFIX=~/.local   # or: sudo make install   (/usr/local)
```

Build as yourself before running `make install`, which only copies what was built.

### Coming from hyprwindowshade-gui

hyprcustard takes over where hyprwindowshade-gui left off. On first start it copies your
settings and themes across, and your shader rules, layers and keybinds show up as they were.
Your old settings are left alone. You can keep both installed, but don't edit with both at the
same time.

## What you need

* **Hyprland 0.57 or newer, with a Lua config** (`~/.config/hypr/hyprland.lua`). Hyprland 0.57
  replaced `hyprland.conf` with Lua. The app adds to a Lua config and never makes one up: with
  only a `hyprland.conf`, or no config at all, it saves nothing into your Hyprland config (a file
  holding only its settings would leave Hyprland without your keybinds) and says so at the top
  of the window. With no config at all, it can start one from Hyprland's own example.

  Each release is tested against the Hyprland of its day (0.57 for hyprcustard 0.41).
  Hyprland often renames settings between versions, so on a newer Hyprland the app says, once,
  that it hasn't been tested there.
* **ffmpeg**, to read wallpapers for colors and make wallpaper previews.
* **adw-gtk3** (`adw-gtk-theme` on Arch), so GTK 3 apps can take on your color scheme. The app
  only switches to it when you ask.

Each of these is optional, and only matters for the page that uses it:

| For | Install |
|---|---|
| The Wallpaper page | a wallpaper program: awww (or swww), hyprpaper, swaybg, or mpvpaper for videos. Keep using the one you have. |
| Window shaders | the HyprWindowShade plugin, which the **Plugins** page installs for you through `hyprpm` (on Arch, the `hyprpm` package) |
| The shader preview | `grim`; `swaybg` to show your wallpaper behind it; a terminal such as kitty, foot, alacritty, ghostty, wezterm or xterm |
| SVG icon previews | `qt6-svg` |
| The GTK and Qt page | GTK 3 (`gtk3`) for GTK themes, and adw-gtk3 (`adw-gtk-theme`) for Custard's; for Qt, the Custard style ships with hyprcustard, and Kvantum (`kvantum`) adds its themes. Qt apps read the style through qt6ct (`qt6ct`). |
| The Bar page | Quickshell (`quickshell` on Arch). hyprcustard does not install it for you. |
| The Lock and idle page | `hyprlock` for the lock screen, `hypridle` for what happens while you are away; `brightnessctl` to dim a laptop's screen |
| The Keys page | `hyprshot`, `grimblast`, or `grim` with `slurp` for screenshots, and `wl-clipboard` to copy them; `wpctl` (wireplumber) or `pactl` for volume. The playback and brightness keys go through the bar, or `playerctl` and `brightnessctl` without it. |
| Clipboard history | `cliphist` (on Arch it brings `wl-clipboard`, which puts a chosen entry back on the clipboard). Keeping what you copied after its app closes needs nothing more. |
| Border shaders | HyprWindowShade 0.30 or newer |
| The Fishsticks & Custard page | Fishsticks & Custard (`fishsticks-and-custard`) |

Hyprland doesn't have to be running. Without it you can still edit your config and shaders,
but nothing is shown live and the list of open windows is empty.

---

## First steps

1. **Open the app and look around.** Each page shows what your desktop is using right now.
   Nothing is written until you save or apply something.
2. **Try a change on the Look page.** It appears on your desktop straight away. Press **Save**
   (or Ctrl+S) to keep it, or **Discard changes** to put everything back.
3. **Save the result as a theme** on the Themes page, so you can come back to it after trying
   something else.

The bar along the top shows whether Hyprland is running and the shader plugin is loaded, and
how the page you're on saves its changes.

## How saving works

There are four kinds of page, and each says which it is at the top:

* **Waits for Save**: Look, Behavior, Input, Window rules, Animation, Title bars, Effects, and
  the shader keys on Keys. All but Effects and Keys show a change on your desktop straight away, but only the **Save**
  button at the top writes it to your config. The header counts what is waiting, and closing
  the window with something unsaved asks first.
* **Has its own Save**: Shaders (**Save shader** writes the one file you are looking at), and
  the settings on the Fishsticks page.
* **Waits for Apply**: Displays. **Apply** shows your changes on the screens and asks whether to
  keep them; only then are they written.
* **Saves at once**: Wallpaper, Colors, Icons, GTK and Qt, Bar, Notifications, Lock and idle,
  Default apps, Sound, Date and time, Settings, the desktop keys on Keys, and what you add from the Overview. On Colors, **Apply** is the moment
  your apps change.

Themes mix the two: what reaches other apps is written at once, and what is in your Hyprland
config (windows, rules, title bars, Hyprland's own font) shows straight away but stays only if you
press Save.

## What it changes in your files

**Your own lines are never edited.** Everything hyprcustard writes to `hyprland.lua` goes
between two marker comments of its own, like this:

```lua
-- >>> HyprCustard look (managed by hyprcustard) >>>
...
-- <<< HyprCustard look (managed by hyprcustard) <<<
```

There is one block for each feature you use: **look** (Look, Behavior, Window rules and Animation),
**HyprWindowShade** (shader rules), **wallpaper**, **colors**, **cursor**, **bar**, **keys** (the
bar's launcher and power menu), **hotkeys** (the desktop keys on the Keys page), **desktop** (what you add from the Overview), **terminal** (`TERMINAL`, from Default apps), **displays**, **autostart** and
**Fishsticks & Custard**. Everything above and below them stays exactly as you wrote it.
**What gets written** on the Effects page shows the HyprWindowShade block before it is written.

* **Don't edit inside a block by hand.** The app rewrites it on the next save. If you delete a
  block's two markers, the app forgets that block and leaves the lines alone.
* **Every write is backed up first.** That covers `hyprland.lua`, shader files and app configs.
  Backups go to `~/.config/hyprcustard/backups/`, and the last 10 of each file are kept (you can
  change the number in Settings).
* **Lines of yours are only changed when you ask.** A few features can take over lines you wrote,
  such as the command that starts your wallpaper or a cursor setting. Each one does it only when
  you press a button that says so. The line is commented out with a marker, not deleted, and a
  matching **Give it back** button restores it exactly.

The look block sits at the end of `hyprland.lua` and only sets what you changed, so everything
else still comes from your own settings. If something later in the file sets the same option
again, Save tells you which ones didn't stick.

**A config split into several files works too.** If `hyprland.lua` pulls in other files with
`require("configs")` or `dofile(...)`, the app follows them, the way Hyprland finds them:
`configs.lua`, or `configs/init.lua`, next to `hyprland.lua`. What they set, start and bind is
read along with `hyprland.lua`, and a line of yours the app takes over is commented out in the
file it is in, backed up first. The app's own blocks still only go into `hyprland.lua`. A file
picked as Hyprland runs, such as `require("themes." .. name)`, can't be followed by reading;
Settings lists the files the app reads and any it couldn't follow.

---

## Overview

![The Overview page](docs/overview.png)

Hyprland gives you windows and workspaces; the rest of a desktop is programs you choose. This
page, the first one, lists each part and what fills it now: the bar, notifications, launcher,
wallpaper, voice assistant, lock screen, idle, password prompts, keyring, default apps, apps at
login, screenshots, clipboard, screen sharing and the session manager. Every part is optional.

* **Open** goes to the page that sets a part up. **Show** opens what was found for a part without
  a page: the program, the line of your config that runs it, or what is missing.
* A filled dot is a part that works, a hollow one a part nothing fills or that is not in use.
  Yellow is kept for something your config starts that is not running.
* For a part with nothing installed, the row names packages to choose from. hyprcustard does not
  install them.
* For a program that is installed but never started, **Add to my config** starts it at login from
  a `HyprCustard desktop` block, and **Take it out** removes it again. **Copy** gives you the line
  to put in yourself.
* **Clipboard**: what you copy normally goes when the app you copied from closes. hyprcustard's
  own keeper, `custard-watch --keep-clipboard`, keeps it, and unlike wl-clip-persist it never
  holds up your next copy. With cliphist installed, the keeper also gives it each copy, text and
  pictures, for a history that the Clipboard history key on [Keys](#keys) opens.
* **Session manager** says whether uwsm runs the session. Under uwsm, the lines of your config that
  start programs at login inside Hyprland's own unit are listed, and **Give them units** puts
  `uwsm app --` in front of each one that starts a single program, so that logging out stops it
  before Hyprland (a backup is made first; the lines still work without uwsm, as long as it is
  installed). A line that runs several commands, such as `a & b`, is yours to split.

---

## Themes

![The Themes page](docs/themes.png)

The whole desktop's look in one place, on two tabs.

**Your look** holds what every part of the desktop shares. Change one here and everything that
follows it changes too.

* **Colors**: the scheme in use, and the way to the [Colors](#colors) page.
* **Style**: **Neumorphic**, **Neubrutalism** or **Frosted acrylic**, for this app, the bar, title
  bars, Qt apps that use Custard and Fishsticks & Custard's popup. Switch one off and it keeps the
  style it has. GTK apps take the shapes too when they use Custard, which the
  [GTK and Qt](#gtk-and-qt) page sets up, for GTK 3, GTK 4 and libadwaita apps.
* **Fonts**: the desktop's **interface** and **monospace** fonts, set for Qt and GTK apps at
  once (qt6ct, qt5ct, GTK's `settings.ini` and gsettings). This app, the bar, Hyprland, kitty and
  Ghostty can follow them too, without your own configs being edited. **Make these the desktop's
  default sans-serif and monospace fonts** goes further, to anything that asks fontconfig, through
  a marked block in `~/.config/fontconfig/fonts.conf`. It is off unless you turn it on.
  **Follow the style**, first in each list, is the style's own font and changes with it:
  MonaspiceAr Nerd Font in Neubrutalism, 0xProto Nerd Font in the other two. On Arch they are in
  `otf-monaspace-nerd` and `ttf-0xproto-nerd`.
* **Opacity**: **Keep them in step** gives every see-through background the same opacity. Each can
  be left out. **Follow the style** has it change with the style: 65% in Frosted acrylic, 100% in
  the other two. Set one of your own and it stays. Hyprland's window opacity, which fades text
  too, stays on the Look page.

**Saved themes** keep a look under a name.

* **Save as theme** saves the desktop as it is now, unsaved changes included. You pick the parts
  that go in: windows and animations, window rules, shaders, style, colors, fonts, opacity, the
  bar's layout, title bars, icons and cursor, GTK and Qt themes, and the wallpaper. **Update…**
  does the same over one of your themes.
* **Apply…** lists what a theme would change, with a switch for each part. The windows' part
  stays only if you press Save; the rest goes on, and stays, at once.
* **Put it back** undoes the last theme you applied, also after closing the app.
* A theme with window options gives you exactly those, whatever your own config says. Parts a
  theme does not have are left as they are.
* Four are built in: one for each style, with its font and opacity, which keep your colors and
  window rules, and **Hyprland defaults**, a way back to plain windows.
* **Import…** and **Export…** move themes in and out as files, to share or back up. Yours are
  kept in `~/.config/hyprcustard/hypr-themes/`.

A theme never holds monitors, keys or commands, so one from somebody else changes how your
desktop looks and not what its buttons run. Shaders are the one part that is code: they run on
your graphics card, so leave that part off if you don't trust where it came from. If you already have a different version of one
of its shaders, you choose between **Replace mine** (yours is backed up) and **Keep both**. Fonts,
icons, GTK themes and wallpapers are named, not included: what is missing on your machine is left
out, and the app says so.

## Wallpaper

![The Wallpaper page](docs/wallpaper.png)

Shows previews of your wallpapers, and puts up the one you click using the wallpaper program you
already run, with your own options for it.

* **Folders**: the folder your wallpaper program is using, plus the usual places
  (`~/Pictures/Wallpapers`, `~/wallpapers`, `/usr/share/backgrounds`, …). Add your own folders,
  and remove any with ×. Images and videos are listed, subfolders included.
* **Which monitor**: every monitor, or click one at the top to change only that one.
* **Show it with**: the program that's running, or another you choose. Switching moves every
  monitor over to the new program.

  | Program | Videos | A whole folder |
  |---|---|---|
  | awww / swww | GIFs only | — |
  | hyprpaper | — | — |
  | swaybg | — | — |
  | mpvpaper | yes | yes, with a timer and shuffle |

  If the program can't open a file, your current wallpaper stays up and the page says why.
* **Decode on the graphics card** (mpvpaper): videos take far less of the processor this way. It is
  on when hyprcustard chooses mpvpaper's options. With options of your own, it is off until you
  switch it on.
* **Colors follow the wallpaper**: each pick recolors the desktop to match, using your Colors
  page settings.

**At login.** A pick changes the screen, but whatever starts your wallpaper at login still runs
next time. The page shows the lines that do that. **Start what is on screen instead** comments
those lines out and starts your current pick at login from then on. **Give it back** restores
your lines.

## Colors

![The Colors page](docs/colors.png)

One color scheme for your whole desktop. Nothing changes until you press **Apply**, and the page
shows the scheme first.

**Where the scheme comes from:**

* **A palette**: Gruvbox dark and light, Catppuccin Mocha and Latte, Nord and Rosé Pine are
  built in. Any [base16](https://github.com/tinted-theming/schemes) `.yaml` file you put in
  `~/.config/hyprcustard/schemes/` is added to them.
* **The wallpaper**: whatever is on screen, read from mpvpaper, swaybg, hyprpaper, swww, awww
  or wpaperd. Videos are sampled at several points. **Use every file in the folder** builds one
  scheme that suits a whole folder. With several monitors, you choose whose wallpaper counts.
* **A color**: one you pick, or one of the wallpaper's strongest colors.

For the wallpaper and a picked color you also choose:

* **Style**: tonal spot, vibrant, content, and others. These are the same styles
  [matugen](https://github.com/InioX/matugen) has, though matugen doesn't need to be installed.
* **Background**: **Light**, **Mid** (the main color, muted) or **Dark**, each with a slider for
  how light or dark it is, and **Contrast**.
* **Build on**: the wallpaper's most prominent color, or its most colorful. Use most colorful
  when a small bright subject matters more than a large background.
* **Tint surfaces from the wallpaper itself, not the seed.** Normally backgrounds take the
  hue of the color the scheme is built on, so a bright orange subject on a cool, dark picture
  gives brown backgrounds. With this on, backgrounds take their tint from the wallpaper's own
  shadows (or its highlights, for a light scheme).
* **Nudge the seed's hue**: turns the starting color by a few degrees, such as when a photo
  makes a yellow look orange.

Until you choose, the colors come from the wallpaper. **Defaults** puts these choices back to how
they came, and leaves your list of apps alone.

**Which apps get it.** Every app you have installed is listed and can be turned off:

| App | What changes |
|---|---|
| Hyprland | border and shadow colors |
| Waybar, Rofi, Quickshell | named colors for your style to use |
| Dunst | backgrounds, text and frames |
| kitty, Ghostty | the terminal palette, cursor and selection. Plain blue is deeper than bright blue, so that text can be read on it |
| Starship | the prompt's colors |
| Claude Code | a theme with its accents, and a background for selected text that the text reads on; the rest follows the terminal |
| GTK 3 and GTK 4 apps | window, accent and libadwaita colors |
| Qt apps | the whole Qt palette, through qt6ct, qt5ct or Kvantum |
| Papirus icons | a copy of Papirus with its folders in the scheme's accent |
| Border shaders (HyprWindowShade) | the four colors border shaders draw with: the accent, a second accent, a warning yellow and the error red. A palette of your own is left alone until you set it aside |
| hyprtoolkit apps (hyprpwcenter, hyprlauncher, hyprshutdown, Hyprland's dialogs) | this app's look as far as hyprtoolkit can draw it: its theme's colors, its style (rounding, outlines, acrylic's see-through window), its font and the icon theme |

Each app gets a colors file next to its config. That file only takes effect once the app's
config loads it, and your configs are yours, so for each app the page shows whether it does,
the one line it needs, and an **Add it for me** button. The button backs the config up first.
Quickshell is the exception: its file is a QML singleton beside your `shell.qml`, so there is
no line to add. Use `HyprcustardColors.primary` and the other names in your shell's QML.
Claude Code reads which theme to use as it starts, so in a session that is already open, choose
hyprcustard with `/theme`. The theme goes in `~/.claude`, or in `$CLAUDE_CONFIG_DIR` if that is set for
your whole session and not only in your shell.

After **Apply**, running apps reload where they can: Hyprland, Waybar, Quickshell, kitty, Ghostty,
Dunst and hyprtoolkit apps change at once, and Rofi on its next open. hyprtoolkit apps also follow
a change of the app's theme, style or font, without an Apply. GTK and Qt apps that are already open keep their
colors until you restart them.

**Your own colors.** A Waybar style or Rofi theme usually sets its own colors, which hide the
scheme. The page lists them under that app. **Let the scheme set them…** pairs each one with a
scheme color, which you can change. Then **Hand them over**, and your lines are commented out
and the scheme fills them in, keeping your transparency. **Give them back** undoes it.

**GTK and Qt.** The page reads the theme you run and tells you what will change.

* GTK 4 and libadwaita apps (most GNOME apps) follow the scheme. The [GTK and Qt](#gtk-and-qt)
  page can give them this app's shapes as well.
* GTK 3 apps need a theme that uses GTK's named colors. adw-gtk3 does, and the page offers to
  switch to it.
* Qt apps follow it under qt6ct or qt5ct with a style such as Custard or Fusion. Under Kvantum
  you get a recolored copy of your Kvantum theme.
* If `QT_STYLE_OVERRIDE` is set, it stops qt6ct's style from working. The page shows where it is
  set and can take it out (and put it back). That change takes effect after you log out and in.

**Following the wallpaper.** **Keep following the wallpaper** recolors the desktop whenever the
wallpaper changes, such as a slideshow, a shuffled folder or a new clip at login. A small
program, `custard-watch`, does this in the background:

* It uses no CPU while it waits for a change.
* It waits while anything is fullscreen, so a game or film is never interrupted.
* It makes at most one change every few minutes (5 by default), so a fast slideshow doesn't
  make the desktop flicker.
* It follows the settings you last **applied**, so you can try other colors on the page without
  it reacting.

It starts with Hyprland, or as a systemd user service if you choose. Turning following off stops
it and removes what starts it.

## Look

Everything Hyprland draws: gaps, borders and their gradients, rounding, opacity, dimming,
shadow, glow and blur; wobble and motion blur as windows move; the borders of window groups and
their tab bar; and the desktop behind it all, the splash, zoom, a screen shader and when the
cursor hides.

* The values shown are what Hyprland is using right now, wherever they were set: your config, a
  file it sources, or a change made while running.
* Changes go onto the desktop as you make them. Turn off **Show changes on the desktop as you
  make them** if you would rather change values first and see them on Save.
* A colored bar marks each option set here. **Reset** stops setting one option, **Clear all**
  stops setting all of them, and **Discard changes** puts the page and the desktop back to what
  your config says.
* Colors can be typed as `rrggbbaa`, `rgba(...)`, `0xaarrggbb` or `#aarrggbb`, and a border
  gradient as `33ccffee 00ff99ee 45deg`.

## Animation

![The Animation page](docs/animation.png)

Every animation Hyprland has, from `global` down to `specialWorkspaceOut`, and where each one's
settings come from: **set here**, **set in your config**, **inherits from** a parent, or
**Hyprland's default**. An animation that nothing sets follows its parent, so setting `windows`
also changes `windowsIn`, `windowsOut` and `windowsMove` until you set one of those itself.

For the animation you select:

* **Animate**, **speed** (in milliseconds), **curve**, and **style**, such as `slide`, `popin`
  or `slidefade`, with its setting.
* **Preview**: a stand-in window playing the animation on your curve, at your speed. With live
  changes on, the real animation is already on your desktop.
* **The curve**: drag its two control points. A point above the dashed box overshoots.
  Dragging a curve changes it for everything that uses it. Use **Copy as new curve** to change
  it for this animation only.

## Window rules

Change the look for some things only.

* **Windows**, matched by class or title (regular expressions), or by being floating, tiled,
  fullscreen, a dialog, on a certain workspace, and so on. A window rule can set opacity, border
  size and color, rounding, shadow, glow, blur, dimming and the animation style.
* **Layers** such as `waybar`, `rofi` or `notifications`: blur behind them, dimming, and their
  animation.
* **Workspaces**, such as `1`, `name:web`, or a selector like `w[tv1]` (one tiled window): gaps,
  borders, rounding and shadows.

**Common rules** has ready-made ones, such as **No gaps when there is only one window**. Open
windows and layers are offered by name. Hyprland checks each rule as you make it, so a rule it
won't accept is turned down with the reason.

Rules you wrote yourself are listed under **In your hyprland.lua** and keep working as they are.
**Move here** brings one into the app so you can edit it. Your original line is then commented
out on the next Save, with a note saying where it went.

## Title bars

Bars along the top of your windows, drawn by CustardBars, a plugin that comes with HyprWindowShade
(install it from the [Plugins](#plugins) page). A preview shows them as you change them; your
windows get them when you save.

* **Match the app's style**: the bar and its buttons drawn the way the app draws its own shapes, in
  your theme's colors, and they follow when the style, theme or color scheme changes. The style
  brings its own close, maximize and float buttons. Anything set further down the page still wins.
* **Which windows**: every window, or **floating windows only**, which you can then drag by the
  bar while tiled windows stay bare.
* **Buttons**: the style's own, or ones you set: an icon or a picture, and what a click runs.
  When the style brings its buttons, Save comments out any your `hyprland.lua` adds; bring them
  here to keep them.
* **Loading it at login**: if nothing loads your plugins when Hyprland starts, the page shows the
  line that does and can add it for you.

## Effects

This page is for the [HyprWindowShade](https://github.com/ManofJELLO/HyprWindowShade) plugin,
which puts GLSL shaders on individual windows, their borders and layers. Install it from the
[Plugins](#plugins) page. It has four parts:

* **Windows**: rules that put shaders on windows. Match a window by class or title (or the initial ones),
  then choose a shader for any of the moments the plugin knows: **Always**, **While focused**,
  **On open**, **On close**, **While moving**, **While fullscreen**, and more. Open window
  classes are offered by name.
* **Layers**: shaders and open and close animations on layers such as your bar or launcher,
  by namespace. Layers that are open now are offered by name.
* **Borders**: border shaders, which draw an effect on the ring around a window in place of
  its border. One can follow the focused window, with a second shader over the window's
  content for presets that come in pairs, and an app can have one on every window. Border
  shaders are written against Umbriel's border API (a `vec4 border(vec2 uv)` function), so
  the border effects of Umbriel's collection work; put them in your shader folder or a folder
  inside it, such as `umbriel/effects`. Saving puts them on your running desktop too. Their
  colors come from the Colors page. The Keys page can also toggle one on the focused window.
* **What gets written** shows the exact HyprWindowShade block that Save will write.
  **Remove managed block** takes it out of your config, and nothing else.
  **Import rules you wrote by hand** reads shader rules, layer shaders and binds already in your
  config, outside the block, and brings them into the app. Your originals stay where they are.
  Once the result looks right, delete them yourself, or the two copies will compete.

## Shaders

![The Shaders page](docs/shaders.png)

Every shader in your shader folder (`~/.config/hypr/shaders` by default), with sliders for the
values inside it.

* Moving a slider doesn't change the file yet. Each moved value shows what the file still holds
  (**was 0.6**) and has its own **Revert**. **Save shader** writes them all at once. Nothing is
  written until then, so you can try things freely.
* **Preview → Run it** shows the shader on a real window in the pane beside the sliders, with
  the values you have staged. It runs a second, hidden copy of Hyprland with the plugin loaded,
  so what you see is what you'll get. The window opens, is pushed aside and closes, on a loop,
  so open, move and close effects all show. **On your wallpaper** puts your desktop behind it.
  It needs Hyprland running, the plugin installed and `grim`.
* **Timing**: how long a one-shot animation runs (`// @duration`), and whether a close shader
  plays over Hyprland's own fade (`// @overlay`).
* **Border shaders** are marked, with the ring width they ask for (`// @border`), the room
  they paint beyond it (`// @padding`) and their speed (`// @speed`). Their preview shows
  them on the window's border.

**Shaders you didn't write** get sliders anyway: any `const` number, vector or bool becomes a
slider with a guessed range, and a `vec3` named like a color becomes a color picker.

**Shaders you write** can name their sliders and ranges:

```glsl
// @param 0.0 1.0 0.01 "Dim amount"
const float DIM = 0.6;

// @color "Paper tint"
const vec3 PAPER = vec3(0.98, 0.94, 0.86);

// @bool "Invert"
const bool INVERT = false;
```

`// @param [name] <min> <max> [step] ["Label"]` applies to the next `const`, or to the one
named. Constants like `PI` are left alone, and so is any `const` set by a calculation.

## Icons

![The Icons page](docs/icons.png)

Pick an icon theme and a cursor theme from what's installed, with a preview of each.

* **Icon theme** is set for GTK and Qt apps at once. Apps that are open keep their icons until
  they restart.
* **Cursor** changes straight away in Hyprland, and is set for GTK apps, X apps and your next
  login. Choose its size too.
* If your `hyprland.lua` sets the cursor itself, a cursor picked here only lasts until you log
  out. **Take them over** comments out those lines so the choice lasts, and **Give them back**
  restores them.

## GTK and Qt

![The GTK and Qt page](docs/gtk-and-qt.png)

This page has a card for each of GTK, Custard and Kvantum that is installed. Fonts are on the [Themes](#themes) page.

Click a theme to preview it. The preview is a set of real widgets drawn by GTK or Qt
themselves, offscreen, so nothing opens on your screen. Nothing changes until you press **Use**.

* **GTK 3 apps**: lists the themes in `~/.local/share/themes`, `~/.themes` and
  `/usr/share/themes` that have GTK 3 files. **Use** sets the theme in gsettings and in GTK's
  `settings.ini`, and most open apps switch at once. The preview includes your own `gtk.css`, so
  it shows what your apps will look like. A theme with colors of its own keeps them whatever your
  color scheme is; the page says which themes follow the scheme. GTK 4 apps built on libadwaita
  take no theme; they have a card of their own.
* **GTK apps (Custard)**: hyprcustard's own GTK 3 and GTK 4 theme, written to
  `~/.local/share/themes/Custard` when you press **Use**, which also makes it the GTK theme. It
  wears this app's look: its theme's colors and its style, with raised buttons over pressed-in
  fields and lists (Neumorphic), see-through windows blurred by Hyprland with frosted controls
  (Frosted acrylic), or black outlines and hard shadows (Neubrutalism). It is written again
  whenever the app's theme, style or color scheme changes, so it keeps following. It is built on
  the adw-gtk3 theme (`adw-gtk-theme`), which covers every widget, and gives the main ones this
  app's shapes; the one thing that does not come through is the fine grain of this app's
  shadows, since GTK's shadows are plain blurs. GTK reads a theme as an app starts, so open apps
  keep their look until they restart. In Neubrutalism, GTK 4 buttons lift under the pointer; GTK 3
  cannot move them.
* **libadwaita apps (Custard)**: most newer GNOME apps are built on libadwaita, which takes no
  theme, only the colors the [Colors](#colors) page gives it. Turn this on and they take this
  app's shapes too, following its look as the GTK theme does. It writes
  `~/.config/gtk-4.0/hyprcustard-shapes.css` and one line in `gtk.css` that loads it, which other
  GTK 4 apps read as well. libadwaita does not support being restyled, so some app may have a part
  that looks out of place, and an update of libadwaita may bring more. Turn it off and the line
  and the file are gone.
* **Qt apps (Custard)**: hyprcustard's own Qt 6 style, installed with it. Buttons and closed
  combo boxes are raised, and fields, checks, scrollbars and held buttons are pressed in, with
  the same soft shading as this app; group boxes are cards, and menus are edged and highlighted as
  this app's dropdowns are. On Wayland, menus, tooltips and combo box lists are rounded cards with
  a soft shadow; the card's **opacity** slider lets what is behind them show through, blurred
  when Hyprland's "Blur popups" is on (Qt apps running through XWayland keep opaque, square
  ones). Nothing moves under the pointer: hover only shades, scrollbars keep
  their size, and an open list or menu never scrolls itself because the pointer is on it. It
  draws in the palette qt6ct gives it, which the Colors page makes your
  color scheme, so applying a scheme recolors it. **Use** makes it the style in qt6ct. It needs
  only `qt6-base`: no KDE Frameworks and no Kvantum. Qt 5 apps cannot load it and keep qt5ct's
  style. Without qt6ct you can still pick it with `QT_STYLE_OVERRIDE=Custard`; it then reads
  `~/.config/qt6ct/colors/hyprcustard.conf` itself. Its **Look** follows this app's three
  styles: **Neumorphic**, **Frosted acrylic** (see-through Qt windows, blurred by Hyprland, with
  frosted cards) or **Neubrutalism** (black outlines and hard shadows). To go back to Kvantum,
  use a Kvantum theme again.
* **Qt apps (Kvantum)**: lists the themes in `~/.config/Kvantum` and `/usr/share/Kvantum`.
  **Use** sets the theme in Kvantum's settings and makes Kvantum the style in qt6ct and qt5ct.
  If you have applied a color scheme, **Recolor it with your color scheme** uses the theme's
  shapes with your colors, and the Colors page keeps it up to date from then on. Qt apps change
  the next time they start.
* If your `hyprland.lua` sets the GTK theme with gsettings, a theme used here lasts only until
  Hyprland reloads. **Take it out** comments out that line.

---

## Bar

![The Bar page](docs/bar.png)

A bar for the top or bottom of the screen: a clock (with a month calendar on hover),
workspaces, the window title, what is playing, the tray, the keyboard layout, volume, Wi-Fi and
Bluetooth, and a laptop's battery; with an app launcher, a power menu, and notifications of its own, with
system stats, a list of your hotkeys, the screen's brightness, a night light and the power
profile in the same panel. It runs in
[Quickshell](https://quickshell.org), which you install yourself; the page says when it is
missing.

* **Set up the bar** writes it to `~/.config/quickshell/hyprcustard/`, beside any Quickshell
  config of your own, and it runs as `qs -p ~/.config/quickshell/hyprcustard` (by path,
  so a `shell.qml` of your own directly in `~/.config/quickshell` does not hide it). **Start it**, **Stop it** and
  **Restart it** work on the running bar.
* **Everything on the page applies at once**, to a running bar too, without a restart:
  which monitors it is on, top or bottom, its size and spacing, opacity, font, which modules
  show, the clock format, workspace labels, and what right-clicking volume opens.
* **Style**: **the same as hyprcustard** (and it follows when you change the app's style),
  **flat**, **neumorphic**, **neubrutalism** or **acrylic** (frosted, over the blurred desktop;
  **Add a blur rule** sets up the blur for you: the bar's own layer, `hyprcustard-bar`, gets
  the same blur of the wallpaper as a tiled window, and the launcher and panels, on
  `quickshell`, blur the windows they open over). The launcher, power menu, tray menus, tooltips
  and notifications are drawn in it too. **Light or dark** follows the color scheme, or builds
  the other kind from its main color.
* **Icons** use a Nerd Font when one is installed, and words otherwise. A module with nothing
  to show hides itself: media while nothing plays, the battery on a machine without one.
* **Colors** come from the Colors page, which lists the bar as one of its apps. A new scheme
  shows on the bar at once.
* **Sound panel**: right-click the volume for a panel under it, in the bar's style: the output
  and the input with their volumes and, when there is more than one, a choice of device; a
  Bluetooth headset's **Headphones** (full sound, no mic) or **Headset** (mic on, call quality)
  switch, for one that connects the wrong way (needs `pw-dump` and `wpctl`, from pipewire and
  wireplumber); and each app playing or recording with its own volume and mute. With more than one
  device, each app also says where it plays (or what it records from): click that to send it to
  another, such as music to the speakers and a call to the headset (needs `pw-metadata` and
  `pw-dump`, from pipewire). WirePlumber remembers it for the next time that app plays, an app
  sent to a headset goes back to it when the headset does, and **Default** gives it back. It keeps still while open: an app
  or a device that turns up is counted at the bottom (**Show** adds it), and one that goes stays
  grayed in its place. **Open** your mixer from it for anything more, or have right-click run
  the mixer instead. Also `qs ipc -p ~/.config/quickshell/hyprcustard call sound toggle`.
* **Wireless**: Wi-Fi (or the wired network) and Bluetooth in one mark: Wi-Fi's
  arcs, lit by the signal, and a star in the corner for Bluetooth, blue while a device is
  connected. Click it for a panel in the bar's style: switch Wi-Fi and
  Bluetooth on or off; join a network (a new one asks for its password in its own row),
  disconnect from or forget one; connect, disconnect or forget a paired device, or look for a
  new one and pair it. Wi-Fi goes through NetworkManager or iwd, whichever runs it; a network
  that wants more than a password (WPA Enterprise) opens your Wi-Fi app. Like
  the sound panel it keeps still while open. Also `... call wireless toggle`.
* **Notifications, stats and power**: one mark for all of them. Click it for a panel with, from
  the top:
  * CPU load, memory and both temperatures;
  * the screen's brightness (on a laptop, through `brightnessctl` or your login session), a night
    light (with `hyprsunset`; a schedule of your own in `hyprsunset.conf` carries on) and the power
    profile (with `power-profiles-daemon` or `tuned-ppd`), each where the machine has it;
  * drives you plug in, such as USB sticks and memory cards (with udisks), each with where it is
    mounted, **Open** (in your file manager) and **Eject**. One plugged in is mounted by itself,
    with a notification that it is ready, unless the drive says not to; ones there when you log in
    wait until you open them. Drives the system uses, and locked (encrypted) ones, are left out.
    A drive pulled out while the panel is open stays grayed in its place;
  * **Hotkeys**, which unfolds into every hotkey you have and what it does, read from the running
    Hyprland: your own as well as the app's. `... call system toggle` opens the panel with them
    unfolded;
  * the notification list and do not disturb.

  Right-click it for the power menu. It is there for the rest too where another program shows the
  notifications. One of the readings, such as the CPU's temperature, can stand beside it on the
  bar, and turns red when it runs high.
* **Low battery**: on a laptop, a notification when the battery is low, and an urgent one that
  stays when it is nearly empty, saying what the laptop does at the end. They go by UPower's own
  levels, from `/etc/UPower/UPower.conf` (20% and 5% unless it says otherwise), reach whatever
  shows your notifications, and are taken back once you plug in. It can be turned off.
* **Workspace overview**: every workspace of the screen at a glance, each a small picture of the
  screen with its windows live where they are, and an empty one after them for a new workspace.
  Click a window to go to it, or a workspace to go there; drag a window onto another workspace to
  move it there (the window you were in keeps the focus). 1 to 9 go to a workspace, and Escape or a
  click outside closes it. It holds still while open: only a window you drag changes it. Turn on
  its key on the [Keys](#keys) page, or `... call overview toggle`.
* **Keyboard layout**: the layout you are typing in, such as US or DE, shown only while you have
  more than one. Click it for the next, right-click for the one before.
* **Screen recording**: a red dot and the time while a recording runs; click it to stop. The
  recording keys on the [Keys](#keys) page start one, through wf-recorder, or
  `... call recorder screen` (or `area`, `stop`).
* **Level popup**: the volume, the microphone's mute or the brightness shows for a moment near the
  bottom of the screen when a key changes it. The pointer goes through it, and it can be turned
  off. `... call brightness up` (or `down`) and `... call media toggle` (or `next`, `previous`) are
  there for keys.
* **At login**: **Start it at login** adds a `HyprCustard bar` block to `hyprland.lua`. If your
  config already starts a bar (Waybar, your own Quickshell, and others), the page shows those
  lines. **Start it instead** comments them out so only this bar starts, and **Give them
  back** restores them.
* **Launcher and power menu**, both in the bar's colors and font and opened on the focused
  monitor: click hyprcustard's mark on the bar for the launcher (right-click it for hyprcustard
  itself) and right-click the notification mark for the power menu, or use a key:
  * The launcher searches the installed apps by name, kind and keywords; apps you start often
    come first. It shows them as a list or a grid of icons. Up and Down (also Tab, Ctrl+N/P)
    move, Enter starts, Esc closes. Apps that run in a terminal open in the one the page names.
  * The power menu has Lock, Log out, Suspend, Reboot and Shut down: choose which, in a row
    or a column, with or without icons, and change what each runs. Log out, Reboot and Shut
    down ask first. Log out ends the session the way it was started: `uwsm stop` under uwsm,
    which stops your apps before Hyprland, and Hyprland's own exit otherwise.
  * Both open in the middle of the screen or at a side or corner you choose, clear of the bar,
    on the focused monitor or one you name. The launcher's width, how many apps it lists and
    whether it shows their icons are on the page too.
  * If a key in `hyprland.lua` opens rofi, wofi, fuzzel or another launcher, or a power menu,
    **Open the launcher with this key instead** comments that line out and binds the same key
    in a `HyprCustard keys` block. While the bar is not running, the key still runs your old
    command. **Give it back** restores the line.
  * Without such a key, bind one yourself to `qs ipc -p ~/.config/quickshell/hyprcustard call
    launcher toggle` (or `call power toggle`); `call launcher search <text>` opens it with text
    already typed.
* The folder belongs to hyprcustard and is rewritten when the app updates, and a running bar
  restarts itself to pick up the new files. To make the bar your own, copy the folder under
  another name and start that one. **Remove the bar** deletes only the files hyprcustard wrote,
  and takes its start and keys out of your config.

## Notifications

The bar can show notifications: popups in its colors and style, a list of what has come in, and a
mark that opens it. Choose where they pop up, how long they stay, how many show at once, a blur
behind them and a sound. Only one program can show notifications, so if your config starts dunst,
mako, swaync or another, the page hands it over, and **Give it back** restores it.

**Print jobs** show there too, where [CUPS](https://openprinting.github.io/cups/), the usual Linux
print system, is set up. While something prints, the lines in the mark are green, and the list has
each of your jobs with its printer, how far along it is and a **Cancel** button. A printer that is out of paper, jammed, offline or
paused sends a notification, which goes away once it prints again. A finished job says nothing
unless you ask it to on the page, and the whole thing can be turned off. It sleeps while nothing
prints.

## Lock and idle

![The Lock and idle page](docs/lock.png)

A lock screen, and what happens when nobody is at the desk. Both are optional, and nothing is set
up until you press the button for it.

* **Lock screen**: [hyprlock](https://github.com/hyprwm/hyprlock), drawn in hyprcustard's style,
  colors and font over your wallpaper (a still, for a video), your blurred desktop or a plain
  color. Choose the blur, the clock, the date and your user name, and unlocking with a finger if
  you have enrolled one. It follows your style, colors and wallpaper as they change. **Try it**
  locks the screen; for the first 15 seconds, moving the mouse unlocks it.
* **A key to lock with**: shows the line of your config that locks, or one to copy.
* **While you are away**: [hypridle](https://github.com/hyprwm/hypridle), with how long to wait
  before it dims a laptop's screen, locks, turns the screen off and suspends, and whether to lock
  before the computer sleeps. **Turn it on** starts it now and at login.

hyprcustard writes `hyprcustard-hyprlock.conf` and `hyprcustard-hypridle.conf` in `~/.config/hypr/`,
and a short `hyprlock.conf` and `hypridle.conf` that load them, where settings of your own can go.
If you have either config already, it stays in use unless you choose hyprcustard's; yours is then
renamed to end in `.yours`, and **Go back to mine** puts it back as it was.

## Keys

![The Keys page](docs/keys.png)

**Desktop keys** are the ones a desktop is expected to have: volume, mute, playback, brightness,
screenshots of an area, a window or the screen, screen recordings, clipboard history, your default terminal, browser,
file manager, editor and email app, the lock screen, and the bar's launcher, power menu,
notifications, panels, window switcher and workspace overview. All are off until you turn them on. Each is saved as you change it, in a
block of its own.

* **Turn on the suggested keys** turns on each one that works on this computer, that no key of
  yours does already, and whose key is free.
* A key you already have for something is named beside it, and so is whatever else a key does.
  Your own keys are never changed.
* One that needs a program you don't have says which.
* A key for a default app starts the one chosen on [Default apps](#default-apps) when you press it,
  so it never needs changing here. Terminal apps open in your terminal.
* Screenshots are saved in a folder you choose, and copied, ready to paste.
* **Record the screen** and **Record an area** (Ctrl+Shift+Print and Ctrl+Print) record with
  wf-recorder into a folder you choose (`~/Videos/Recordings` unless you say otherwise), with the
  sound the computer plays if you turn that on. The same key stops it, as does the red dot on
  the bar, and a notification says where it went. They need the bar, wf-recorder, and slurp to
  pick an area.
* **Clipboard history** (Super+V) opens the bar's launcher on what you copied before, kept by
  cliphist; pick one and it is on the clipboard again. It needs the bar, cliphist and
  wl-clipboard. The [Overview](#overview) sets up the keeping.
* **Workspace overview** (Super+Tab) opens the bar's [workspace overview](#bar).
* **Window switcher** (Alt+Tab): hold Alt and press Tab, and the bar shows your open windows as
  live pictures, the last used first. Tab goes on, Shift+Tab back, and letting go of Alt switches;
  Escape leaves things as they were, and a click on a picture switches to it.
  The keys stay with Hyprland, in a submap of their own, so the window in front keeps the
  keyboard and a quick Alt+Tab still switches before the pictures show. It needs the bar, and a
  key held down with it (Alt, Super or Ctrl).

**Shader keys** toggle a shader on the focused window, and **At session start** holds calls to run
when your session starts, such as a shader for every window of one app. **Try it** runs one
without pressing the key.

## Default apps

What opens when you click a link or a file: your web browser, email, file manager, text editor, and
the apps for images, video, music, PDFs and archives. Each list holds the installed apps that say
they can, and a choice is written at once to `~/.config/mimeapps.list`, the file every app looks in.
Only the types you chose for change; the rest of the file stays as it is.

* **Not chosen** names the app that opens them anyway, the first one found. Pick it again to take a
  choice back out.
* An app you chose and later removed is pointed out, and so are types that another app opens.
* **Apps that run in a terminal**, such as yazi or neovim, often don't open from other apps: many
  start them with no terminal, or in one you don't use. Choosing one here writes a small `.desktop`
  file to `~/.local/share/applications` that opens it in your terminal, wherever it is opened from.
* **Terminal** is the one those apps, hyprcustard and its bar use. It goes in
  `~/.config/xdg-terminals.list`, which `xdg-terminal-exec` reads too. **Set TERMINAL too** tells
  launchers such as rofi and fuzzel, and many scripts, through a block in `hyprland.lua`.
* **Keyring** is the program that keeps the passwords apps save, such as your browser's, mail's and
  Git's: GNOME Keyring, KeePassXC, KWallet or oo7, whichever are installed. Plain Hyprland starts
  none, so apps ask each time or keep passwords in plain files. The one you choose starts when an
  app first asks, through a file in `~/.local/share/dbus-1/services` that goes before the
  system's, so an installed GNOME Keyring can't take over from KeePassXC. Nothing goes in your
  config. GNOME Keyring unlocks with your login password only if your login screen hands it over;
  otherwise it asks once.
* **Apps at login** lists the apps that ask to start with the session, from `~/.config/autostart`
  and `/etc/xdg/autostart`. Hyprland doesn't start them, so chat and sync apps quietly never
  open. **Start them** has `custard-watch --autostart` start them at login, from the
  `HyprCustard desktop` block; one your config already starts is skipped, so nothing runs twice.
  Each can be turned off the standard way, with `Hidden=true` in a file of the same name in
  `~/.config/autostart`, which every desktop honors, and **Add an app** puts any installed app
  there. If uwsm or systemd already starts them, or a line of yours runs `dex`, the page says so
  and leaves it at that.
* Below them, the card lists what your own Hyprland config starts at login, in the files it loads
  too: each by the app's name (a terminal running a program shows as, say, "btop in kitty"), with
  its line. Turning one off comments its line out behind a `-- [turned off on hyprcustard's Apps
  page]` mark, with a backup first, and turning it on takes the mark off again, so nothing that
  starts with your session is out of sight.

## Fishsticks & Custard

[Fishsticks & Custard](https://github.com/ManofJELLO/fishsticks-and-custard) is a voice
assistant that answers through Claude Code or another agent. This page installs it, downloads its
speech models, starts it with Hyprland, sets its keys, and edits its settings: the agent, its
window and its voice. Its keys talk to it while held, ask about the screen, dictate into the app
you are in while held, read the selected text aloud, and more. Once installed it is updated with
the rest of your system, by pacman.

---

## Displays

Where your screens stand and how each one runs. Drag them in the picture: an outline shows where a
screen will land, always touching another, so the pointer can cross. Click one for its settings:

* **Use it for** a desktop of its own, the same picture as another screen, or nothing (off).
* **Resolution and refresh rate**, from what the screen offers. A modeline you wrote yourself is
  listed as your own timing, and kept unless you choose another rate.
* **Scale**, only the sizes Hyprland can show sharply, and **rotation**.
* **Adaptive sync**, **10-bit color**, and an exact position in numbers.

Nothing happens until you press **Apply**. That changes the screens and asks **Keep these
settings?**; without an answer they go back after 15 seconds, even if hyprcustard has closed. Once
kept, they are written to a block of their own after your `hl.monitor` lines, which stay as they
are. **Go back to my own lines** takes the block out again.

**Night light**, at the bottom, saves at once. **On a schedule** warms the screen from the time you
pick in the evening until the one in the morning, through hyprsunset, to the warmth you set (the
bar's night light uses the same). hyprsunset reads only `~/.config/hypr/hyprsunset.conf`, so while
the schedule is on that file is hyprcustard's; one of your own waits as `hyprsunset.conf.yours` and
comes back when you turn the schedule off. hyprsunset starts at login from the `HyprCustard
desktop` block, unless your config or systemd starts it already. The bar's night light button
still turns it on or off until the next change.

## Sound

The speakers and microphone apps use, and what each sound device is set to, from PipeWire. A
choice is made at once, and WirePlumber remembers it after you log in again.

* **Output** and **Input** are the defaults. One you chose that is not connected, such as a
  Bluetooth headset that is off, stays chosen and comes back by itself when it is; the page says
  what is used until then.
* **Sound devices** sets how each sound card, HDMI output or headset is used: off, stereo,
  surround, digital, or a headset's music or call mode. Ways that need something plugged in that
  is not are left out. When every device is off, nothing can play, and the page says so.

## Date and time

The time zone, network time and the hardware clock belong to the whole computer, so systemd's
timedated keeps them and asks for your password before changing one, through your polkit agent
(the [Overview](#overview) says whether you have one). Nothing in `/etc` is written by the app.

* **Time zone**: a region, then a place in it. An old name your system still uses, such as
  `US/Pacific`, shows as the place it stands for.
* **Network time** sets the clock from time servers, through systemd-timesyncd, chrony or ntpd.
  With it off, type the date and time to set.
* **24-hour clock** turns the bar's clock and the lock screen's; the Bar page's clock format has
  the rest.
* **Hardware clock**: keep local time in it only for a computer that also starts Windows.

## Behavior

![The Behavior page](docs/behavior.png)

How Hyprland lays out, focuses and moves windows, and how it answers keys, the cursor and
gestures. It works like the Look page: the values shown are what Hyprland is using now, changes
show at once, and only what you change is written, into the same look block.

* **Layout and focus**: dwindle, master or scrolling, each with its own settings below while it
  is the one in use; which windows may take focus; what happens under a fullscreen window.
* **Mouse focus**: whether focus follows the pointer, how far it has to move first, and where
  focus goes when a window closes.
* **Moving and resizing**, and **snapping** floating windows to each other and the screen's edges.
  **Float windows at a usable size** is on from your first save: a tiled window you float gets 85%
  of its tile, or the size you last gave it, and stays on screen with its title bar in reach. A new
  window of the same app gets that size too, until you log out. Hyprland by itself floats a window at the size it opened with, which for
  one that had the screen to itself is larger than the screen. It is a little Lua in the look block,
  as Hyprland has no option for it; turn it off to have Hyprland's own way.
* **Window groups**: how windows join and leave groups, and what the tab bar does with a scroll
  or a middle click.
* **Swallowing**: a terminal giving its place to the app it starts.
* **Keys and workspaces**, the **cursor** (when it warps, when it hides) and **touch gestures**.

Behavior settings are not part of a theme, so switching themes never changes your layout.

## Input

Keyboards, mice, touchpads, touchscreens and drawing tablets, again written into the look block.

* **Keyboard layouts**: pick layouts and variants from the ones your system has, the key that
  switches between them, what Caps Lock does, and a Compose key. Key repeat and Num Lock too.
* **Mouse**: speed, acceleration, left-handed buttons, scrolling, and rotation for a trackball.
* **Touchpad**, **touchscreen** and **drawing tablet**: shown only while one is connected.
* **Each device**: settings of a keyboard's, mouse's or touchpad's own, over the ones for all of
  them: another layout or key repeat for a second keyboard, a speed or scrolling for one mouse,
  or a touchpad turned off. Written as `hl.device` lines in the look block; one in your own
  config shows too, and the value set here wins.
* **Cursor problems**: the switches that fix an invisible or flickering cursor, mostly on NVIDIA.

A change that could leave you unable to undo it (a layout you cannot type in, swapped mouse
buttons, a cursor you cannot see) asks **Keep these settings?** and puts itself back after 15
seconds if you do not answer. A separate process does the same a few seconds later, so the
change still goes back if hyprcustard has hung or closed.

## Plugins

Installs, enables and removes the app's two Hyprland plugins, HyprWindowShade (the shaders) and
CustardBars (the title bars), through `hyprpm`, with its output shown. Both come from one
repository. Run **Update all** after every Hyprland upgrade: it rebuilds them for the new version,
which takes a few minutes.

When `hyprpm` needs your password, hyprcustard asks in a dialog of its own. **Update in a terminal**
and **Install in a terminal** do the same job in a terminal window instead. Use them if you use
`doas` rather than `sudo`.

## Settings

| Setting | What it does |
|---|---|
| Hyprland config | The file hyprcustard writes to. Default `~/.config/hypr/hyprland.lua`. |
| Shader folder | Where your shaders are. Default `~/.config/hypr/shaders`. |
| Backups to keep | How many backups of each file. Default 10. |
| Shader paths | Write the shader folder once and build paths from it, or write each path in full. |
| Load the plugin | Leave it to you, `hyprpm reload`, or `hyprctl plugin load` with a path. |
| Startup delay | Leave at zero, unless the plugin loads too late at login for your startup calls (you'll get a notification saying so). |
| Reload Hyprland after saving | So new rules apply without logging out. |
| Reload shaders after editing one | Usually unneeded: the plugin notices a saved shader by itself. |
| Style | How hyprcustard's shapes are drawn: **Neumorphic** (raised and pressed in, with soft shadows), **Neubrutalism** (thick outlines and hard, offset shadows) or **Frosted acrylic** (the desktop shows through, blurred by Hyprland, with frosted cards over it, and a slider for how much). |
| Styled text caret | Draws the caret in text fields in the style. Off by default. |
| App colors | How hyprcustard itself looks: **Slate** (its own look), **System** (your Qt colors), or **Color scheme**, the scheme last applied on the Colors page. |
| Font | Follow the system font, or choose one. |

To make your own look for the app, **Write an example theme** puts a commented file in
`~/.config/hyprcustard/themes/` to copy and edit. Every color in it is optional.

Settings are kept in `~/.config/hyprcustard/settings.toml`.

---

## Command line

```sh
hyprcustard                 # open the app, or the window of the one already running
hyprcustard --print-block   # print the HyprWindowShade block that would be written
hyprcustard --version
```

Only one copy runs at a time: starting it again shows the window that is already open.

---

## Undoing things

| To undo | Do this |
|---|---|
| A change on the Look, Window rules or Animation page you haven't saved | **Discard changes** |
| An option the Look page sets | **Reset** beside it, or **Clear all**, then Save |
| A theme you applied | **Put it back** on the Themes page, under **Saved themes** |
| A rule you moved into the app | Delete it in the app, and uncomment your original line |
| Everything the app wrote into your config | **Take hyprcustard out** on the Settings page |
| A wallpaper taking over your login line | **Give it back** on the Wallpaper page |
| Colors taking over your Waybar or Rofi colors | **Give them back** under that app on the Colors page |
| The cursor taking over your config's lines | **Give them back** on the Icons page |
| The bar taking over your config's bar lines | **Give them back** on the Bar page |
| The bar's launcher or power menu taking over your key | **Give it back** on the Bar page |
| The bar taking over notifications | **Give it back** on the Notifications page |
| The lock screen or idle | **Take it out**, **Turn it off** or **Go back to mine** on the Lock and idle page |
| The desktop keys | Turn them off on the Keys page |
| A default app | Choose **Not chosen** on the Default apps page |
| The keyring | Choose **Not chosen** under Keyring on the Default apps page |
| An app at login | Turn it back on, or **Remove** one you added, on the Default apps page |
| A line of your config turned off under Apps at login | Turn it back on there; taking hyprcustard out turns it on too |
| The night light's schedule | Turn **On a schedule** off on the Displays page; your own `hyprsunset.conf` comes back |
| The default speakers or microphone | Choose another on the Sound page |
| A program started from the Overview | **Take it out** on the Overview page |
| The desktop's default fonts in `fonts.conf` | Turn the setting off on the Themes page |
| A theme used on the GTK and Qt page | Use your old one again on the same page; Kvantum's and qt6ct's settings are backed up first |
| The shader block | **Remove managed block** on the Effects page, under **What gets written** |
| Anything else | Copy a file back from `~/.config/hyprcustard/backups/` |

To remove hyprcustard completely, first use **Take hyprcustard out** on the Settings page.
**See what it would change** lists each file and what changes in it, before anything is
written:

* It removes every block the app wrote, in `hyprland.lua` and every file it loads.
* It puts back each line of yours the app commented out, exactly as it was.
* It removes the lines that load its colors in other apps, and its fonts block.
* It takes its lock screen, idle and night light configs out, and puts yours back if you had any.

Each file is backed up first. Reload Hyprland afterwards. What it leaves is listed too:
themes, icons, cursors, fonts, default apps, the keyring and apps at login you picked, which are
ordinary settings; the bar's files;
and `~/.config/hyprcustard/`, which holds your saved themes and the backups. Then uninstall
the package, and delete that folder if you don't want the themes.

## Good to know

* **Open apps keep their old colors and icons** until restarted. Hyprland, Waybar,
  Quickshell, kitty, Ghostty and Dunst are the exceptions, and change at once. Qt apps
  that take their palette from qt6ct or qt5ct change a few seconds later.
* **A color set on the Look page and the Colors page compete** for Hyprland's borders. Whichever
  comes later in your config wins, and the page tells you when both are set.
* **Fullscreen windows get no shaders** unless a rule sets **While fullscreen** or **Keep
  stack fullscreen**. That is how the plugin works.
* **A shader that reacts to movement does nothing on a layer**, because layers don't report
  movement to the plugin. The Layers page warns you when you pick one.
* **If the plugin loads slowly at login**, your startup calls may run before it's ready, and
  you'll see a notification. Raise **Startup delay** in Settings.

## Reporting a problem

Open an [issue](https://github.com/ManofJELLO/hyprcustard/issues/new/choose). On the Settings
page, **Reporting a problem → Show the details** gives what helps most:

* the app's and Hyprland's versions, and your distribution;
* which config files the app reads;
* Hyprland's config errors and the plugins it has loaded;
* the problems the app is showing.

You see it before you copy it, and paths in your home folder are written from `~`. Each
release's changes are in [CHANGELOG.md](CHANGELOG.md) and on its release page.

---

## License

MIT. See [LICENSE](LICENSE).
