# Changes

What each release changes, for people using hyprcustard. The release
workflow puts each version's section on its GitHub release.

## 1.0.1

- The README is a setup guide now: installing hyprcustard, the programs it works with, and setting up
  a desktop step by step. What each page does in detail is in `docs/guide.md`.
- Custard Fish's block in your Hyprland config goes by its new name too.

## 1.0.0

The first full release: a desktop you assemble on your own Hyprland config, from the bar, launcher
and notifications to the lock screen, wallpaper, colors and themes, with everything it does undone
on request. What is new since 0.52.0:

- **Fishsticks & Custard is Custard Fish now**, and so is its page. Say "custard fish" to wake it;
  the old phrase still works. Your keys, settings and start at login stay as they are, and an
  update from pacman replaces the old package. Fixed for the new versions of it:
  - Remove on its page failed, because the package has a new name.
  - Its new settings window is no longer floated, pinned and moved with its popup. A window rule
    you already have is updated the next time you open hyprcustard.
  - With one of its new Supertonic voices chosen, the page always said speech models were missing.
- The README says that hyprcustard is an independent project, not affiliated with Hyprland.

## 0.52.0

- **Each app on its own output.** With more than one output, the bar's sound panel now says where each
  app plays. Click that to send it to another, such as music to the speakers and a call to the headset;
  an app that records gets the same for microphones. The choice is remembered for the next time the app
  plays, holds when a headset drops out and comes back, and Default undoes it.

## 0.51.0

- **Colors for Claude Code.** The Colors page can write Claude Code a theme from your scheme. Its own
  ANSI themes mark selected text in the terminal's blue, under code in bright blue, and a scheme gave
  both the same color, so selected code vanished. The theme gives selected text a background it
  reads on, sets the accents, and follows each new scheme. Press Add it for me to use it; in a
  session that is already open, choose hyprcustard with `/theme`.
- **A deeper blue in the terminal.** Many terminal programs put text on plain blue, which was too light
  to read it on. In kitty, Ghostty and Starship plain blue is now deeper; bright blue is as it was.
  Text in plain blue, such as folders in `ls`, is darker with it. Apply your scheme again to get it.

## 0.50.0

- **Windows float at a usable size.** Switching a tiled window to floating used to give it the size
  it opened with, often larger than the screen, with its title bar behind the bar and its corners out
  of reach. It now gets 85% of its tile, in the same place, and always stays on screen with its title
  bar. A size you give it is kept, tiled in between or even closed, until you log out. It works however
  you float the window: a key, the title bar's button, or an app. Your look block shows as unsaved after the update:
  Save turns it on. The switch is Float windows at a usable size, on the Behavior page.
- The Behavior page's two settings for keeping floating windows on screen had 1 and 2 the wrong way
  round in their description: 1 is partly on screen, 2 is wholly.

## 0.49.5

- **The Bluetooth star shows again.** The bar's wireless mark left its blue star out when a device
  was already connected as the bar started. Qt does not paint a shape that is transparent when it is
  made and gets its color before the first frame, so each look of the star is now a shape of its own.
- **Notifications stay with the bar.** One sent before the bar was up, at login or while it
  restarted, made the session start dunst (or another daemon that starts on demand), which then kept
  every notification to itself: they popped up, and the bar's mark and list never heard of them. The
  bar now takes them back each time it starts. A daemon that your config or systemd starts is left
  alone, for you to hand over on the Notifications page.
- **Fishsticks & Custard 0.30:** the Fishsticks page has its new setting, Say what it is looking up,
  for whether it tells you what it is doing before the answer.

## 0.49.4

- **The Overview names what you just added.** A part added there, such as the clipboard keeper, said
  "None" until the next login. It now says what will start, and that it starts at your next login.
- **Fixes from a bug check** of everything since 0.45.0:
  - Default apps: turning off a login line that is part of the code around it, such as one that opens
    a function or a table, could stop your whole config from loading. Such a line is now shown
    without a working switch, and says why.
  - Default apps: Flatpak apps are told apart, so a login line is named for its own app, and one
    Flatpak app in your config no longer keeps the others from starting. When an app would still
    start at login after its line is turned off, the page says so.
  - The app closed itself on a config with accented letters in a command written in `[[ ]]`.
  - The bar: Log out works when hyprcustard is not installed on the `PATH`. Under uwsm, the launcher
    opens apps whose names uwsm turns down, such as Windows programs under Wine.
  - Under uwsm: setting a wallpaper no longer flashes an empty background on a busy machine, or fails
    where apps are set to start as services. hypridle and hyprsunset get units of their own when they
    are started again, and a line with window rules (`[workspace 2 silent] firefox`) is no longer
    changed in a way that stopped it.
  - libadwaita apps: turning Custard on keeps your color scheme loaded, and taking hyprcustard out
    takes it out too.
  - A settings file that cannot be read, such as one with old accented letters, is left alone rather
    than taken for empty and written over.

## 0.49.3

- **The acrylic bar matches your windows.** In Frosted acrylic the bar and its panels were a shade
  lighter than the terminal and the title bars. They now have the same tint.

## 0.49.2

- **No more strips on the bar.** The last colored strip, after what's playing, is gone too, along with
  the blank room around it, so song and window titles have more space.

## 0.49.1

- **A tidier left end on the bar.** The colored strips after the launcher and the clock are gone, and
  the launcher, clock and workspaces sit as close together as the marks on the right do.
- **Fishsticks & Custard's new icon.** Its 0.29 release has a new icon, a custard fish, in place of
  the police box. The Fishsticks & Custard page offers it under **Tray icon**, and shows it if you had
  the police box. Update Fishsticks & Custard to 0.29 to get it.

## 0.49.0

- **libadwaita apps can wear Custard.** Most newer GNOME apps are built on libadwaita, which takes
  no theme, only colors. A new card on the GTK and Qt page gives them this app's shapes too, in all
  three styles, and they follow this app's look from then on. It is off until you turn it on, and
  turning it off puts their own shapes back. libadwaita does not support being restyled, so some
  app may have a part that looks out of place.
- **Custard for GTK**: switches match this app's, with an accent knob on a softer track (a plain
  knob in Neubrutalism). In GTK 4 apps, joined buttons are one shape, and round and pill buttons
  stay round.
- **Fishsticks & Custard 0.28.** Its page has the new **Questions at the same time**: how many
  questions asked while it is busy are worked on beside the first.
- **Fixed: Runs without asking** on that page showed *fetch* as allowed by default. Fishsticks &
  Custard has asked before opening web pages since 0.8.3, and adding *fetch* here to allow it was
  not saved. Both are right now.

## 0.48.0

- **Apps at login shows your config's own starts.** The Default apps page's
  Apps at login card listed only autostart entries, so what your Hyprland
  config starts itself was out of sight there. Those lines are now listed
  below the entries, from every file your config loads, each by the app's
  name and its line, with a switch: off comments the line out behind a
  mark, with a backup, and on puts it back. Taking hyprcustard out turns
  them all back on.
- **Fishsticks & Custard 0.27.** The Fishsticks & Custard page has its new
  **Keep listening while it works**: in a conversation, what you say while
  the agent works is added to the work or waits its turn, and only "stop"
  ends it. Off, anything new stops the work.

## 0.47.1

- **Names built from other names.** A command kept in a name such as
  `local top = terminal .. " btop"` is now read through, on the Overview
  and for the launcher keys, where only `local top = "kitty btop"` was
  before. The Session card no longer counts such a line as one to split by
  hand.

## 0.47.0

- **The Overview's Session card** says whether uwsm runs the session. Under
  uwsm it lists the lines of your own config that start programs at login
  inside Hyprland's unit, and **Give them units** puts `uwsm app --` in front
  of each that starts one program, in the files your config loads too, with
  a backup first. Lines that run several commands are listed for you to
  split. Key bindings are left as they are.

## 0.46.1

- **Fishsticks & Custard under uwsm.** `fscd`, started at login from the
  Fishsticks & Custard page, now runs in a unit of its own under uwsm like
  everything else hyprcustard starts; 0.46.0 left it inside Hyprland's. The
  line is brought up to date when the window opens.

## 0.46.0

Sessions started through uwsm, the Universal Wayland Session Manager, are
handled the way uwsm asks. Nothing changes in a session started without it.

- **Apps in units of their own.** Under uwsm, what hyprcustard starts runs
  in a systemd unit of its own instead of inside Hyprland's: the bar, the
  wallpaper, color following, what the Overview starts at login, apps from
  the bar's launcher, mixer and Wi-Fi buttons, and the default apps your
  keys open. Whether the session runs under uwsm is decided at each login,
  so the same config works with either login, and lines written by an
  earlier version are brought up to date when the window opens.
- **Log out** in the bar's power menu runs `uwsm stop` under uwsm, which
  stops your apps before Hyprland, and Hyprland's own exit otherwise
  (`custard-watch --logout`). A command you set for it on the Bar page is
  kept.
- **The cursor and `TERMINAL`** are now shared with apps that systemd or
  D-Bus start (portals, file managers opened from other apps, user
  services), in every session, so those apps get the same cursor as the
  rest. It takes effect from the next login.
- **The bar.** A bar set up by an older version no longer gets settings
  meant for newer files before its own files are updated, which could blur
  its shadows solid.

## 0.45.0

A bug check of the whole program. The fixes most likely to have reached you:

- **Your config and backups.** Backups of two files with one name (GTK 3's
  and GTK 4's `settings.ini`) no longer share and prune one set of copies;
  they are now named by the file's path. A Stow link whose file is missing
  stays a link when saved. A `dofile` of a linked file is followed like a
  `require`. A settings file that cannot be read is reported and left alone
  instead of being replaced with defaults.
- **Import.** A shader set at startup after a close-window key is no longer
  imported as a key binding, and rules that match windows by tag import.
- **Theme files** cannot carry a Lua reserved word as a key, which would have
  broken `hyprland.lua`; a color with letters beyond hex is refused instead
  of crashing the app.
- **Idle lock.** A lock command run through `uwsm app --`, `env` or a shell
  locks again; before, the screen never locked on idle, lid or sleep.
- **Terminals from Flatpak** run apps and set `TERMINAL` by their app id.
- **Apps at login.** An app whose menu entry is for one desktop only starts,
  and wallpaper color following no longer quits at login when apps at login
  start at the same moment.
- **The bar.** Alt+Tab lists windows on named workspaces. Print jobs keep
  showing after the system bus restarts, and print jobs and the hotkey list
  keep working after the watcher's build folder is cleaned. A `qs log` tail
  no longer counts as the bar running. Notification daemons with long names
  (mate-notification-daemon) are found and stopped when the bar takes over.
- **The window.** Sliders keep following the state after you drag them;
  dropdowns whose lists change (the theme list after saving a theme) show
  the right entry; the Fishsticks log stays where you scrolled; canceling a
  close no longer stops the shader preview.
- **Smaller ones.** Papirus folders shows as loaded when in use; the lock
  screen keeps its picture when the wallpaper file is gone; the shader list
  follows linked folders; hyprpaper is not handed a path with a comma; a
  launcher key handed to the bar no longer opens the old launcher too.

## 0.44.0

- **Date and time page.** The time zone, by region and place, network time,
  the date and time when that is off, and a hardware clock in local time for
  a computer that also starts Windows, all through systemd's timedated, which
  asks for your password through your polkit agent. A 24-hour clock switch
  turns the bar's clock and the lock screen's together.
- **Each device on the Input page.** A keyboard, mouse or touchpad can have
  settings of its own over the ones for all of them: another layout for a
  second keyboard, a slower mouse, a touchpad turned off. Saved as
  `hl.device` lines in the look block; a risky one asks to be kept, as the
  others do.
- **Keyboard layout on the bar.** The layout you are typing in, shown only
  while you have more than one; click for the next.
- **Screen recording.** Record the screen or an area from the Keys page's
  new keys (Ctrl+Shift+Print, Ctrl+Print), through wf-recorder, with the
  computer's sound if you want it. A red dot on the bar shows the time and
  stops it, and a notification says where the file went.

## 0.43.0

- **Workspace overview.** Super+Tab (the Workspace overview key on the Keys
  page) shows every workspace of the screen, with its windows live where
  they are and an empty one for a new workspace. Click a window or a
  workspace to go there, or drag a window onto another workspace to move it.
- **Drives.** USB sticks, memory cards and other drives you plug in show in
  the bar's notification panel, with where they are mounted, Open and Eject.
  One plugged in is mounted by itself, with a notification that it is ready.
  It needs udisks, which most desktops have.
- **Fishsticks & Custard 0.25.** The FSC page offers its new voice
  settings: hearing when you have finished from how you sound, and live text,
  which shows what you are saying as you say it.
- **Low battery warning.** On a laptop, the bar sends a notification when the
  battery is low and an urgent one that stays when it is nearly empty, by
  UPower's own levels, and takes it back once you plug in. It reaches
  whatever shows your notifications.

## 0.42.0

- **Window switcher.** Alt+Tab shows your open windows as live pictures in
  the bar's style, the last used first. Tab goes on, Shift+Tab back, letting
  go of Alt switches, and Escape leaves things as they were. Turn it on with
  the Window switcher key on the Keys page; it needs the bar. The keys stay
  with Hyprland, in a submap of their own, so a quick Alt+Tab still
  switches.
- **Sound page.** Choose the speakers and microphone everything uses, kept
  after you log in again, and how each sound card, HDMI output or headset is
  used. It says when the device you chose is not connected, or when every
  device is off and nothing can play.
- **Night light schedule.** The Displays page warms the screen from an
  evening time to a morning one, through hyprsunset, at the bar's warmth. Your
  own hyprsunset.conf waits aside while the schedule is on.
- **Keyring.** The Default apps page picks the program that keeps the
  passwords apps save, such as your browser's, mail's and Git's: GNOME
  Keyring, KeePassXC, KWallet or oo7, whichever are installed. Plain Hyprland
  starts none, so apps asked each time or kept passwords in plain files. The
  one chosen starts when an app first asks, and an installed GNOME Keyring no
  longer takes over from KeePassXC. The Overview shows it too.
- **Apps at login.** Apps that ask to start with the session, such as chat
  and sync apps, never started on Hyprland. The Default apps page lists them,
  starts them at login with `custard-watch --autostart`, turns each on or off
  the way every desktop understands, and adds any installed app. One your
  config already starts is skipped, and under uwsm, which starts them itself,
  nothing is added. The Overview warns when some ask and nothing starts them.
- **Fishsticks & Custard 0.24.** The FSC page offers its new voice settings:
  interrupting a reply by talking over it, spoken commands such as "stop" and
  "louder", and the voice's volume.
- **Custard Qt style: alternating row colors stay inside a list's well.**
  They squared off its rounded corners and covered its shading, or
  Neubrutalism's outline, on every other row, so the edge looked dashed.

## 0.41.0

- **Custard for GTK.** hyprcustard now has a GTK theme of its own, for GTK 3
  and GTK 4 apps, beside its Qt style. It wears the app's look: the theme's
  colors and the style, with raised buttons over pressed-in fields and lists
  (Neumorphic), see-through windows that Hyprland blurs with frosted controls
  (Frosted acrylic), or black outlines and hard shadows (Neubrutalism). It
  keeps following when the app's theme, style or color scheme changes. Find it
  on the GTK and Qt page, with a preview drawn by GTK itself. It is built on
  adw-gtk3 (the adw-gtk-theme package). Apps built on libadwaita take no theme.
- **Border shaders.** HyprWindowShade can draw a shader on the ring around a
  window in place of its border, and the Effects page has a new Borders tab
  for it: a border that follows the focused window, with a shader inside the
  window for presets that come in pairs, and a border for every window of an
  app. Border effects from Umbriel's collection work, and the shader folder is
  now read two folders deep so `umbriel/effects` is found. Saving puts them on
  your running desktop at once. The Colors page writes their colors, the Keys
  page can toggle one on the focused window, themes carry them, and the shader
  editor shows a border shader's ring width and previews it on a border.
- **No Lua error after Try it or Reload shaders.** Running a plugin call on
  your desktop from the app showed Hyprland's "expected a dispatcher" error,
  though the call had worked. It no longer does, and neither does a delayed
  startup at login.
- **Custard Qt style: the chosen day in a calendar is rounded**, like a chosen
  row in a list, rather than a square block.
- **Dictation and reading aloud keys** on the Fishsticks & Custard page, for
  FSC 0.23: hold a key to type what you say into the app you're in, or press
  one to hear the selected text read aloud. A fresh setup binds them to
  Alt+Shift+D and Alt+Shift+S, as FSC's own snippet does, along with Alt+S to
  ask about the screen. Updating adds no keys: new ones arrive off, with their
  key filled in, ready to turn on.
- **The clipboard history key checks for wl-clipboard too**, which puts a
  chosen entry back on the clipboard, rather than only for cliphist.
- **Packaging lists what each page uses.** The package's optional dependencies
  now include qt6ct, hyprlock, hypridle, brightnessctl, cliphist,
  wl-clipboard, playerctl, hyprshot, slurp and fishsticks-and-custard.

## 0.40.0

- **Clipboard history, on Super+V.** The bar's launcher shows what you have
  copied, kept by cliphist, pictures with a thumbnail. Type to search, Enter or
  a click copies an entry again, Shift+Delete removes one, and
  Ctrl+Shift+Delete twice clears them all. Turn the key on under Clipboard
  history on the Keys page. Without cliphist it names the package to install.
- **What you copied stays after its app closes.** On Wayland a copy goes when
  the app it came from closes. hyprcustard's clipboard keeper reads each copy
  once, hands it to cliphist, and when the clipboard goes empty puts the last
  copy back, its text and its picture. Unlike wl-clip-persist it never takes a
  copy over while its app is still open, so a slow app's next copy is not held
  up. A copy a password manager marks as secret is neither kept nor stored. A
  form only its own app reads, such as a web page's formatting, still goes
  with the app. The Overview page offers to start it at login, in place of
  cliphist's own watchers and wl-clip-persist.
- **The bar restarts itself on an update.** After an update, the bar used to
  keep some of its old behavior until Restart was pressed on the Bar page. As
  it starts, it now asks hyprcustard whether its files are older than the
  installed version; if they are, it gets the new ones and starts again on
  them. Opening the app does the same for a bar that is already running. No
  message, unless the restart fails.
- **A drawn battery.** The bar's battery is now a drawing, not a font symbol.
  On battery it is filled as far as the charge goes: green from 75%, in the
  text's color from 40%, yellow from 20% and red below. Plugged in, it shows
  a lightning bolt.
- **Fishsticks & Custard can learn your voice, from its page.** For FSC 0.22:
  the Voice card has Learn my voice and Forget it, and an Only my voice
  setting for what the learned voice is used for. The speaker model it needs
  counts toward the speech models once your voice is learned.

## 0.39.1

- A saved theme again keeps what its colors were made from (the wallpaper or
  scheme, the style, the contrast) when the Colors page has not been opened,
  or was changed since without pressing Apply.
- The bar no longer misses a network change that happens just as it starts.
- The shader preview says why when it can get no picture, and stops, instead
  of showing "Starting a compositor…" for good.
- Stopping a shader preview and starting it again just before leaving the page
  no longer leaves one running out of sight.

## 0.39.0

- **Changing a setting no longer makes the window stutter.** Each change made
  the app start about ten small programs to ask the desktop the same questions
  again, with the window frozen meanwhile. It now remembers the answers and
  asks again only when they can have changed.
- **The app opens sooner and uses about half the memory.** A page is built the
  first time you open it, not all 23 at the start, and builds only what it
  shows: the Fishsticks page used to make five controls for each setting
  and hide four.
- The icons on small buttons are drawn, not typed. With some fonts, looking for
  the Effects page's duplicate sign alone held the window up for a tenth of a
  second or more.
- The moving picture on the Animation page stops while another page is open.
- **The shader preview no longer holds the window up.** Its frames are captured
  in the background, so sliders stay smooth while it runs, and a capture that
  gets stuck no longer freezes the app.
- **The preview starts in about half a second**, not one and a half, and says
  it is starting until its first picture is there. It also says so if it stops
  by itself or if grim is not installed, and leaving the page while it starts no
  longer leaves it marked as running.
- While its window is open, the app looks at the desktop every five seconds. It
  now starts two small programs for that instead of fifteen.
- **The bar reads the network when it changes**, not every five seconds, and
  the list of Wi-Fi networks only when you open the wireless panel. The panel
  opens with the networks in reach at that moment.

## 0.38.0

- **The bar's blur matches your windows'.** Hyprland blurs only the wallpaper
  behind a tiled window, but behind the bar it blurred the windows beside it
  too, so the bar looked duller than a terminal at the same opacity. The bar
  now gets the same blur a tiled window has.
- For that the bar has a layer name of its own, `hyprcustard-bar`. The launcher
  and the panels stay on `quickshell`, and still blur the windows they open
  over. A rule that blurred the bar is carried over to the new name the next
  time you open the app, with a backup made first. Any other rule of your own
  for `quickshell` that was meant for the bar needs the new name.

## 0.37.0

- **One icon for notifications, stats and hotkeys.** The system icon is gone.
  CPU load, memory and both temperatures are at the top of the notification
  panel, and the list of your hotkeys unfolds in it when you click Hotkeys.
  The key for system stats and hotkeys opens the panel with them unfolded.
- A reading can stand beside the notification icon: choose which, or nothing,
  on the Bar page. It turns red when it runs high. A bar that had the system
  icon keeps the reading it showed.
- The boom box fills its room, and the jagged lines around it are gone. The
  red line on its dial reaches further the louder it is.
- Wi-Fi is as far from the icon after it as it is from the volume.

## 0.36.0

- **No more tray icon.** Right-click hyprcustard's mark on the bar to open the
  app, or start it from any launcher. Closing the window now quits it, asking
  first about unsaved changes. Your colors, wallpaper and bar never needed it
  running.
- "Keep it in the tray" and "Start at login" are gone from Settings. If it
  started at login, that block is taken out of your Hyprland config the next
  time you open the app, with a backup made first.

## 0.35.0

- **A simpler bar.** The screen's brightness, the night light and the power
  profile moved into the notification panel, each where the machine has it.
  Right-click the notification mark for the power menu, which no longer has a
  button of its own; do not disturb is in the panel and on its key. The mark
  is there for these even where another program shows your notifications.
- CPU load, memory and the two temperatures are no longer modules of their
  own: choose which one shows beside the system icon. Your bar is carried
  over, with the first of the readings it had.
- The separate Bluetooth and Network modules are gone: Wireless shows both in
  one mark, and takes their place on a bar that had either.
- **A boom box for the volume.** Another icon beside the shouting tiger, in
  color or black and white: a jagged explosion around it reaches further the
  louder it is. Choose it under Volume icon on the Bar page.
- The launcher's button is hyprcustard's mark: click it for your apps,
  right-click it for hyprcustard.

## 0.34.1

- Buttons, dropdowns and the rows they are in have room between them, so in
  the neumorphic style one's shadow no longer runs into the next: on every
  page, in the dialogs and in the bar's panels.
- The title bar and shader previews are cards in the app's style. In a narrow
  window the settings no longer scroll behind the preview, and in one too
  short for both it scrolls along with them.
- The chosen row in a list is drawn as the sidebar's is, so its text is
  readable in every color scheme: shaders, effects, window rules, animations.
- A shader parameter's labels stay inside their card in a narrow window.
- The Fishsticks page has the two voice settings new in Fishsticks & Custard
  0.20: talking over a reply, and ignoring quieter voices such as a TV's.

## 0.34.0

- **Keys for your default apps.** The Keys page can put your terminal, browser,
  file manager, text editor and email app on a key. Each starts the one chosen
  on the Default apps page when you press it, so changing your mind there is
  enough. Keys of your own that start one already are named.
- **Tray icons the size of the bar's own.** They were a fixed 16 pixels; now
  they match the marks beside them and grow with the bar's font.

## 0.33.0

- **Default apps.** A new page chooses the browser, email app, file manager,
  text editor, image, video, music, PDF and archive apps, and the terminal.
  It shows what opens each now, and points out an app you chose and have since
  removed. Apps that run in a terminal, such as yazi, open in yours wherever
  they are opened from.
- **Do not disturb is silent.** While it is on, the notification mark looks the
  same whatever waits: no green lines for a print job, and no number where the
  mark is a word.

## 0.32.1

- **A narrower bar.** The volume and notification marks no longer have a number
  beside them (hover for it), and the line before the system stats is gone. The
  system mark's heartbeat is the color of the text, and still turns red when
  its reading runs high.
- **Menus and panels close sooner.** They waited a tenth of a second for their
  shadow before closing at the speed set in Hyprland. The wait is now too short
  to notice.

## 0.32.0

- **Print jobs in the notification list.** While something prints, the lines in
  the bar's notification mark are green, and its list shows each of your jobs,
  how far along it is and a Cancel button. A printer that is out of paper,
  jammed or offline sends a notification, which goes away when it is fixed.
  Both that and a notification for each finished job are switches on the
  Notifications page; the second starts off.
- **Buttons in the bar's panels.** Do not disturb, Clear all and Show in the
  notification list, and Open, Show and Look for devices in the sound and
  wireless panels, are buttons in the bar's style now, rather than words that
  happened to be clickable.
- **Wi-Fi row.** The connected network's Disconnect and Forget buttons fit
  inside its highlighted bar, rather than over its edges.
- **Title bars.** An update of CustardBars (`hyprpm update`) gives a see-through
  window's bar the same blur as the window, so no step shows where they meet.

## 0.31.0

- **Desktop keys.** The Keys page sets the keys a desktop is expected to have:
  volume, playback, brightness, screenshots, the lock screen and the bar's
  launcher, menus and panels. One button turns on the suggested ones that work
  on your computer and that no key of yours does already. Your own keys are
  left alone, and named where they do the same thing.
- **System stats and hotkeys on the bar.** One module shows the reading you
  choose (CPU or GPU temperature, CPU load or memory) beside a new icon. Click
  it for all of them, and a list of every hotkey you have and what it does. A
  bar that showed just one of those readings shows it here now; a bar with
  several keeps them as they are.
- **A popup for volume and brightness.** They show for a moment when a key
  changes them, and so does muting the microphone. It can be turned off on the
  Bar page.
- **A tooltip on the bar no longer flashes over the menu you open.** Clicking
  an icon takes its tooltip off at once, and it stays off until the pointer
  has left the icon.
- **No thin line of wallpaper between a title bar and its window's rounded
  corners.** This one is in the CustardBars plugin: update it with
  `hyprpm update`.

## 0.30.0

- **A Displays page.** Drag your screens into place in a to-scale picture, and
  set each one's resolution, refresh rate, scale, rotation, adaptive sync and
  10-bit color, turn it off, or have it repeat another. Apply shows it and
  asks whether to keep it. Unanswered, the screens go back after 15 seconds,
  even if hyprcustard has closed. Your own monitor lines are not edited, and a
  modeline of yours is kept unless you choose another rate.
- **A Lock and idle page.** A lock screen (hyprlock) in your style, colors, font
  and wallpaper, which follows them as they change, and what happens while you
  are away (hypridle): when to dim a laptop's screen, lock, turn the screen off
  and suspend. Both are optional: nothing is set up, and a config of your own
  stays in use, unless you press the button. "Go back to mine" puts yours back
  as it was.
- **Video wallpapers can be decoded on the graphics card.** A switch on the
  Wallpaper page, for mpvpaper. In our tests it took a third to an eighth of
  the processor time. On when hyprcustard chooses mpvpaper's options; yours
  are left as they are until you switch it on.
- **Title bars keep the wallpaper's colors after login.** When the wallpaper
  changed between sessions, hyprcustard could put the last session's colors
  back on the title bars and on hyprtoolkit apps as it started, or when its
  window was opened.
- **Fishsticks & Custard 0.18's model for slow processors** can be chosen on
  its page.

## 0.29.0

- **Neubrutalism's floating windows are square, with one hard shadow.** With
  title bars in the style, a window with a bar leaves out your rounding and
  Hyprland's soft shadow, so the bar no longer shows around its corners.
  Other windows and other styles keep yours.
- **Fonts that follow the style.** "Follow the style" is first in both font
  lists on the Themes page: MonaspiceAr Nerd Font in Neubrutalism, 0xProto
  Nerd Font in Neumorphic and Frosted acrylic. Fishsticks & Custard's popup
  takes it too.
- **Opacity that follows the style**, on by default: 65% in Frosted acrylic,
  100% in Neumorphic and Neubrutalism. Set one of your own and it stays.
- The ready-made themes bring their style's font and opacity.

## 0.28.1

- **The bar's menus, tooltips, panels and notifications close cleanly.**
  With blur on, their shadows turned nearly black just before they
  disappeared, as Hyprland blurs a closing window's shadow too. The shadow
  now fades first, and the rest after it.

## 0.28.0

- **One look for the whole desktop.** The Themes page has two tabs now.
  **Your look** holds what every part shares: colors, one style, fonts and
  opacity. Each reaches everything that follows it, and the style now
  reaches Qt apps and Fishsticks & Custard's popup too. Anything can be
  switched off to keep its own.
- **Saved themes hold the whole desktop**, not only the windows: style,
  colors, fonts, opacity, the bar's layout, title bars, icons and cursor,
  GTK and Qt themes, and the wallpaper. You pick the parts that go in and
  the parts that are put on, and **Put it back** undoes the last one
  applied. A theme never holds monitors, keys or commands.
- **Three new themes**, one for each style: Neumorphic, Neubrutalism and
  Frosted acrylic. They replace Soft glass and Sharp and quick. Themes you
  saved before this version can no longer be used; their files are left
  where they are.
- **A terminal's selection stands apart from its colors.** It could come out
  the same color as some of the text. Apply your colors again to get it.
- **New setups take their colors from the wallpaper.** **Defaults** on the
  Colors page goes back to how those choices came.
- **An Overview of your desktop.** The app opens on a new page that lists
  each part of a desktop and what fills it: the bar, notifications,
  launcher, wallpaper, assistant, lock screen, idle, password prompts,
  screenshots, clipboard and screen sharing. It knows hyprcustard's own
  pieces and the usual programs, names packages for a part nothing fills,
  and can start an installed program at login, from a block it can take out
  again. It says when hyprlock or hypridle has no config, as both quit
  without one.
- **The sidebar is grouped by what pages are for**: Appearance, Desktop and
  System, rather than by the program behind each.
  - Rules, Layers and Preview are one page, **Effects**.
  - Look rules is now **Window rules**, and Keybinds is **Keys**.
  - **Notifications** has a page of its own, off the Bar page.
  - The two Plugin pages are one, **Plugins**, with hyprpm's output in
    sight of its buttons.
- **Gruvbox Dark and Light are off the list of app colors.** Color scheme
  wears Gruvbox, or any other, with the rest of your desktop. If the app
  wears one now, it stays until you choose another.
- **Gray labels stay gray in neubrutalism.** "Not running" and the like were
  drawn in bright blue.

## 0.27.1

Two title bar fixes are in CustardBars itself: run `hyprpm update` for them.
An unfocused see-through bar dims as much as its window, and a title bar's
buttons no longer work from behind the lock screen.

- **The app no longer fails to start on some configs.** A letter outside
  plain English inside a `[[...]]` string in `hyprland.lua`, or a file it
  loads, crashed it as it read the config.
- **A Wi-Fi password typed into the bar stays private.** Where iwd runs the
  Wi-Fi, the password of a new network was an argument of `iwctl`, which
  every user of the machine could read while it connected. The app's own
  small program tells iwd now. The bar says why a network could not be
  joined, a click during a scan or another connection is no longer lost,
  and "Joining…" ends when the joining does.
- **Forget only forgets.** In the bar's wireless panel, Forget on a saved
  network not joined also started joining it.
- **Taking hyprcustard out gives back everything.** It left commented out
  the border and shadow colors the colors file had taken over, and the
  colors of Waybar's and Rofi's own handed to the scheme.
- **Read-only files stop a change before it starts.** With a config split
  over several files, one of which cannot be written, saving, handing lines
  over and taking the app out could write some files and not the rest.
- **Removing the bar gives its keys back in every file**, not only in
  `hyprland.lua`.
- **Unsaved changes stay on the desktop.** With title bars in the app's
  style, a theme with colors, or a wallpaper the colors follow, took
  unsaved edits off the desktop while the app still showed them.
- **Older themes keep their title bar rules**, which were dropped when the
  title bars moved to CustardBars. Discard no longer marks a config from
  before then to be moved over again.
- **Fishsticks & Custard's opacity moves the others.** With one opacity
  everywhere on, changing it on the FSC page left the rest behind.
- **The sound panel tells devices apart.** One plugged in as another went
  could take its place in the list, under the old name.
- **Previews have their background.** It was black, and see-through windows
  in front of it blended with their own last frame.

## 0.27.0

- **Frosted acrylic's opacity is the one you set.** The acrylic slider
  used to set the cards' opacity, and windows were drawn at only 72% of
  it (90% in light schemes): at 60%, the app's window, Qt windows,
  hyprtoolkit apps and title bars were 43% while the bar and terminals
  were 60%. The slider now sets the window itself, so every see-through
  background matches at the shared opacity; cards are coated over the
  window as before, a little more opaque than it. At the same number,
  windows and cards are now more opaque than they were: lower the
  slider by 10 to 15 points for the old look.
- **The bar's shadows are no longer blurred.** A Hyprland blur rule can
  only leave out pixels fainter than its `ignore_alpha`, and the bar's
  shadows are about as opaque as its sheets: a rule low enough to blur
  the sheets blurred a dark slab around them too. Where a rule blurs the
  bar's layer (or the notifications'), the bar now tells Hyprland exactly
  what to blur, its sheets and cards, through ext-background-effect-v1;
  menus, tooltips, panels and notifications too. The rule's
  `ignore_alpha` can then be set as low as you like. Without such a rule
  nothing changes: the bar never turns blur on by itself.

## 0.26.0

- **Title bar marks as high as the bar's.** The marks are now the height
  of the bar's "#!" notification hash, and follow the bar's font size.
  Hyprland's drop has its hole back: a thick ring round a drop-shaped
  hole, split at the point.
- **One opacity everywhere.** A new card at the bottom of the Colors page
  keeps every see-through background in step: the bar, popups and
  panels, terminal backgrounds, the app's frosted cards, Qt apps' cards
  and menus (Custard), and FSC's popup. Change any of them, there or on
  its own page, and the rest follow; switch any off to keep its own.
  Hyprland's window opacity, which fades text too, stays on the Look
  page.
- **Terminal background opacity.** The Colors page can set kitty's and
  Ghostty's background opacity in their colors files, which load after
  your own settings. Left alone until you ask.
- **Bar and popup opacity takes effect at once,** in the files the
  applied scheme wrote, rather than at the next Apply.

## 0.25.2

- **Title bar marks are drawn solid and sharp.** 0.25.1 blew small
  outlined marks up to twice their size, so they came out blocky and
  striped. The app now draws each mark solid at exactly the size your
  monitor shows it: the close hash is the bar's own notification hash,
  maximize a solid diamond parted across the middle, and float a filled
  Hyprland drop, all the same height.

## 0.25.1

- **Title bar buttons are their marks alone.** With **Match the app's
  style** on, the buttons lose their faces, outlines and shadows in every
  style; each still takes clicks over its whole area. The marks are twice
  the size, and stay sharp: close is red like the bar's notification
  mark, maximize takes the bar's text color, light or dark to suit the
  bar, and float your color scheme's teal or blue.

## 0.25.0

- **Title bars come from CustardBars, the app's own plugin, in place of
  hyprbars.** CustardBars comes in the HyprWindowShade repository: on the
  Title bars page's Plugin page, **Update** (or **Install**) builds it,
  then **Enable** it. If hyprbars is still enabled, the Title bars page
  offers to disable it, since it would draw its own bars over these. Your
  title bar settings, buttons and look rules move over as they are; save
  once to write them for CustardBars.
  - Bars go on floating windows only, unless you turn that off. A window
    gains or loses its bar as it floats or tiles.
  - A see-through, blurred bar now matches the blur behind its window,
    unfocused windows included.
  - A button acts when you let go of it, so you can take a click back by
    sliding off the button first.
  - New settings: a line under the bar, button corners, outlines and
    shadows, colors for a button under the pointer or held down, and a
    hard shadow under the window.
- **Title bar buttons wear the app's own marks.** With **Match the app's
  style** on, close is the hash from the bar's "#!" notification mark,
  maximize a diamond parted across the middle (whole while the window is
  maximized), and float Hyprland's drop, all drawn like the notification
  mark: hollow, with fine rules inside.
- **Each style's bar is more its own.** Neubrutalism's buttons are square,
  outlined and on hard shadows; they lift under the pointer and sit down
  into the shadow when held, and the window casts a hard shadow too.
  Neumorphic buttons are raised off the bar with the app's light and dark
  shadows. Frosted acrylic's buttons light up under the pointer.

## 0.24.0

- **Title bars in the app's style.** On the Title bars page, **Match the
  app's style** draws hyprbars' bars and buttons the way the app draws
  its own shapes, in your theme's colors:
  - Neumorphic: the bar in the window's own color, with quiet round
    buttons whose icons show on hover.
  - Neubrutalism: the accent at full strength, with a bold black title
    and black buttons.
  - Frosted acrylic: a see-through, blurred bar.

  The bars follow when you change the style, theme or color scheme. They
  come from `hyprcustard-titlebars.lua` beside `hyprland.lua`, which the
  app rewrites; anything you set on the page still wins over the style.
- **Title bars on floating windows only.** A new switch leaves tiled
  windows without a bar. A floating window keeps its bar, and you can
  drag the window by it. The bar comes and goes as a window floats or
  tiles.
- **Bar: do not disturb keeps the notification mark's look.** With do not
  disturb on, the bar shows the same "#!" mark, dimmed and struck
  through, rather than a crossed-out box.

## 0.23.0

- **Bar: Wi-Fi and Bluetooth in one mark.** A new **Wireless** module
  shows Wi-Fi (or the wired network) and Bluetooth together: the usual
  Wi-Fi arcs, lit by the signal, with a small star in the corner for
  Bluetooth that turns blue while a device is connected. Click it for a
  panel in the bar's style:
  - Wi-Fi and Bluetooth on/off switches.
  - Join a Wi-Fi network; a new one asks for its password right in its
    row. Disconnect from or forget a saved one.
  - Connect, disconnect or forget a paired Bluetooth device, with its
    battery level; look for new devices and pair them.

  Wi-Fi works through NetworkManager or iwd, whichever your machine runs;
  a network that needs more than a password opens your Wi-Fi app. A new
  bar has Wireless in place of the separate Bluetooth and Network marks.
  On an existing bar, turn it on under "What it shows" on the Bar page;
  that turns the two separate marks off.
- **Bar: a sound panel.** Right-click the volume for a panel under it:
  the output and the input with their volumes and a choice of device,
  and each app playing or recording with its own volume and mute. "Right-
  click on volume" on the Bar page can still run a mixer instead.
- **Bluetooth headsets: Headphones or Headset.** The sound panel switches
  a Bluetooth headset between Headphones (full sound, no mic) and Headset
  (mic on, call quality), for one that connects the wrong way. It needs
  `pw-dump` and `wpctl`, from the pipewire and wireplumber packages.
- **Both panels keep still while open.** A device, network or app that
  turns up is counted at the bottom (**Show** adds it), and one that goes
  stays grayed in its place, so nothing moves under the pointer.
- **hyprtoolkit apps match the app's look.** hyprpwcenter, hyprlauncher
  and other hyprtoolkit apps are a new target on the Colors page. They
  take the app's theme, style (neumorphic, neubrutalism, acrylic or flat
  as far as hyprtoolkit can draw it), font and icon theme, and follow
  when you change them.

## 0.22.0

- **Bar: a shouting tiger for the volume.** The volume's speaker is now a
  speech bubble that is a tiger shouting, drawn rather than taken from a
  font. Its speed lines grow longer as the volume rises; muted, they go
  and it dims. Pick an orange or a black-and-white tiger on the Bar page,
  under "Volume's tiger". It is shown when the bar uses icons.
- **Bar: less empty space on the right.** The spaces between the
  right-hand modules (volume, Bluetooth, network, temperatures,
  notifications…) now follow the font size and are about half what they
  were, which leaves more room on screens narrower than an ultrawide.
  Numbers still never push their neighbors, and each now sits against
  its icon, so a thermometer or battery icon stays put as the number
  changes.

## 0.21.2

- **Split configs, the last two hand-overs.** Fishsticks & Custard's lines
  and the keys for the bar's launcher and power menu are now found and
  taken over in every file your config loads, not only in hyprland.lua.
  Each file's launcher and power keys are bound again at the end of that
  same file, where the names they use (such as `mainMod`) still exist.
- **Configs linked from elsewhere stay linked.** A config file that is a
  symlink (GNU Stow, a dotfiles repo, Home Manager) is now saved into the
  file it points to; before, a save replaced the link with a copy.
- **Read-only configs, including Nix.** A config in the Nix store (Home
  Manager or NixOS) or without write permission gets a note at the top of
  the window saying why nothing is saved, and changes still show live. A
  save into any read-only file is refused in plain words, never replaced.
- The package depends on a font (`ttf-font`), so a minimal Arch install
  shows text rather than empty boxes.

## 0.21.1

- **Bar: the window's title and what is playing no longer run into each
  other.** Each has a fixed limit from the bar's layout, not from the text:
  the title keeps to the middle, the song to its half of the right side,
  and both end in "…" when they are longer. With nothing playing, the title
  may use the whole right side.
- **Bar: separators in the neumorphic style.** The lines between groups of
  modules are back, as small grooves pressed into the bar, faintly tinted
  with their group's color.
- The **Use** button on the GTK and Qt page no longer has its shadow cut
  off on the left.

## 0.21.0

- **A newer Hyprland is said once.** When the Hyprland running is newer than
  the one this hyprcustard was tested with (0.57), a note at the top of the
  window says so, and where to look if something is off. Closed, it stays
  closed until the next Hyprland version.
- **Ready-made setups are named.** A config from Omarchy, HyDE, end-4's dots,
  ML4W, Caelestia or JaKooLit's dots gets a note when the app opens: those
  have their own tools for the same settings, which may set hyprcustard's
  changes back.
- **README:** who hyprcustard is for, and what the release download needs of
  Qt (6.12 for this release; build it yourself on an older Qt).
- Bug report details now say which Hyprland this hyprcustard was tested with.

## 0.20.0

- **Take hyprcustard out.** A new card on the Settings page undoes everything
  the app wrote into your Hyprland config, in every file it loads, and puts
  back each line of yours it commented out, exactly as it was. It also takes
  out the lines that load its colors in other apps. It shows what it would
  change first, and backs every file up.
- **Reporting a problem.** Settings shows the details someone helping would
  ask for: versions, distribution, which config files are read, Hyprland's
  config errors. You can read it before you copy it. Paths in your home
  folder are written from `~`.
- **Starting from Hyprland's example config** is now tested end to end in a
  real Hyprland, page by page.
- A cursor picked on the Icons page is saved for the next login even when
  your config sets the cursor size, as Hyprland's example does, with no
  taking over first.
- The app no longer reads its own colors file as part of your config, which
  could comment out its border colors there.
- The Colors page no longer mistakes hyprcustard's bar for another Quickshell
  setup.
- Fishsticks & Custard's font is picked from the fonts you have installed,
  rather than typed. A font set but not installed stays listed, marked.

## 0.19.1

- **Configs split into several files.** Settings, animations, rules, startup
  lines and cursor lines are read from every file `hyprland.lua` loads with
  `require` or `dofile`. A line the app takes over is commented out in the
  file it is in, backed up first. Settings lists the files read, and any it
  could not follow.
- **No config yet.** With only a `hyprland.conf`, or no config at all, the app
  explains, writes nothing, and offers to start from Hyprland's example
  config.

## 0.19.0

- **Input page.** Keyboard layouts and options, key repeat, mouse, touchpad,
  touchscreen and tablet settings. A change that could lock you out goes back
  by itself after a countdown unless you keep it.
- **Title bars.** hyprbars settings with a live preview, per-app rules, and
  loading at login.
