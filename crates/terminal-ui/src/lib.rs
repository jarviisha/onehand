//! Shared PTY ownership and terminal-grid setup used by the shell dock and
//! built-in Neovim crate. Rendering and input remain in the main GPUI process.

// Nothing here is `pub` unless the binary names it: `dead_code` stops at a
// `pub` item in a library, so one that lost its last caller looks exactly like
// a working feature.
#![warn(unreachable_pub)]

pub mod ansi;

use gpui::{App, AppContext as _, Entity, SharedString, Window};
pub use gpui_terminal::GRID_CONTEXT;
use gpui_terminal::{ColorPalette, TerminalConfig, TerminalView};
use onehand_ui::Paint as _;
use portable_pty::{CommandBuilder, NativePtySystem, PtySize, PtySystem as _};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

/// Scrollback kept per terminal: history is bytes in RAM per tab, and nobody
/// scrolls back further than this without reaching for the shell's own pager.
const SCROLLBACK: usize = 2000;

/// What a PTY was started to run.
///
/// The two live in one enum because everything around them is shared — the
/// `TERM` the child inherits, the resize callback, the clipboard hook and the
/// reaping below are the same question whichever program it is, and answering
/// them twice is how the two answers start to differ.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Program<'a> {
    /// The user's login shell.
    Shell,
    /// Neovim, opened on a project root and listening at this socket.
    Neovim(&'a Path),
}

/// One live terminal: its grid and, for a PTY of this machine, the child and
/// the handle that resizes it. A tab fed by a stream ([`stream_tab`]) has
/// neither: its program runs elsewhere.
///
/// The fields are private on purpose: what an owner needs is [`Self::view`] to
/// render and the value itself to keep alive, and a `child` reachable from
/// outside is one somebody can kill without the grid ever learning about it.
pub struct PtyTab {
    view: Entity<TerminalView>,
    label: SharedString,
    /// Kept alive for the tab's life. Dropping the PTY pair hangs up the
    /// terminal, which is what gets a well-behaved shell to leave; [`Drop`]
    /// below is what handles the rest.
    ///
    /// Shared with the view's resize callback, which is why it is behind an
    /// `Arc<Mutex<_>>` rather than owned outright — see [`spawn_pty`]. The
    /// callback is `Send + Sync`, and a `Mutex` is what makes a `MasterPty`
    /// that is only `Send` usable from one.
    pty: Option<Arc<Mutex<Box<dyn portable_pty::MasterPty + Send>>>>,
    /// A PTY's, until [`Drop`] hands it to the thread that reaps it.
    child: Option<Box<dyn portable_pty::Child + Send + Sync>>,
    /// Whether what is typed is dropped rather than written to the program.
    shut: Arc<AtomicBool>,
}

/// The writer under a grid, dropping everything while its tab is locked.
///
/// At the writer, not at the keys, so typing, a paste and what an input
/// method commits are all stopped in one place: each reaches the program
/// through here and nowhere else.
struct Gated<W> {
    inner: W,
    shut: Arc<AtomicBool>,
}

impl<W: Write> Write for Gated<W> {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        match self.shut.load(Ordering::Relaxed) {
            true => Ok(buf.len()),
            false => self.inner.write(buf),
        }
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.inner.flush()
    }
}

/// `writer`, gated by a fresh switch, open.
fn gated(writer: impl Write + Send + 'static) -> (impl Write + Send + 'static, Arc<AtomicBool>) {
    let shut = Arc::new(AtomicBool::new(false));
    let gate = Gated {
        inner: writer,
        shut: shut.clone(),
    };
    (gate, shut)
}

impl PtyTab {
    /// Drop what is typed into this tab while `locked`, rather than writing it
    /// to its program; what the program prints is still drawn.
    pub fn set_locked(&self, locked: bool) {
        self.shut.store(locked, Ordering::Relaxed);
    }

    /// The grid, to mount.
    pub fn view(&self) -> &Entity<TerminalView> {
        &self.view
    }
    pub fn label(&self) -> SharedString {
        self.label.clone()
    }

    /// The child's process id, while the platform gives one: what tells
    /// where it works now, wherever it was started.
    pub fn process_id(&self) -> Option<u32> {
        self.child.as_ref()?.process_id()
    }

    /// Whether the child has exited.
    ///
    /// Asked rather than remembered, and asked of the process rather than of
    /// the event that announced it: `try_wait` is the only thing that actually
    /// knows, so a tab holding a dead child is caught however it died — `:q`,
    /// `exit`, a crash, or a `kill` from somewhere else entirely.
    ///
    /// Also reaps it, which is the second half of why this is worth calling: a
    /// child that exited but was never waited on stays a zombie until the whole
    /// app ends.
    pub fn finished(&mut self) -> bool {
        self.child
            .as_mut()
            .is_some_and(|child| matches!(child.try_wait(), Ok(Some(_))))
    }

    /// Whether a command is running in the foreground, `None` when the
    /// system does not say: the PTY's foreground process group against the
    /// child's own, as [`foreground_busy`] reads them.
    pub fn busy(&self) -> Option<bool> {
        #[cfg(unix)]
        let foreground = self
            .pty
            .as_ref()?
            .lock()
            .ok()?
            .process_group_leader()
            .and_then(|pid| u32::try_from(pid).ok());
        #[cfg(not(unix))]
        let foreground = None;
        foreground_busy(self.process_id(), foreground)
    }

    /// Re-apply a font size to this grid.
    ///
    /// The grid is a *measured* glyph lattice, so its zoom is a font size rather
    /// than the rem scale every other panel uses: changing it re-measures the
    /// cell, which changes the cell count, which resizes the PTY. Wrapping a
    /// grid in a rem scale instead would stretch the box around it and leave
    /// every column landing past its glyph.
    pub fn set_font_size(&self, size: gpui::Pixels, cx: &mut App) {
        self.view.update(cx, |view, cx| {
            view.update_config(
                TerminalConfig {
                    font_size: size,
                    ..view.config().clone()
                },
                cx,
            );
        });
    }

    /// Re-apply a palette to this grid, after an appearance change.
    pub fn set_palette(&self, colors: ColorPalette, cx: &mut App) {
        self.view.update(cx, |view, cx| {
            view.update_config(
                TerminalConfig {
                    colors,
                    ..view.config().clone()
                },
                cx,
            );
        });
    }
}

/// Whether a command is running in the foreground of a terminal whose child
/// is `shell`, with `foreground` the process group the terminal says is in
/// front. A shell at its prompt is its own foreground group; anything else in
/// front (a build, a server, an editor, `ssh`) is a command running, while the
/// shell's background jobs never are. `None` when either id is unknown.
fn foreground_busy(shell: Option<u32>, foreground: Option<u32>) -> Option<bool> {
    Some(foreground? != shell?)
}

/// Close the tab's child for real.
///
/// Dropping the PTY alone is not enough twice over: a child that ignores
/// `SIGHUP` (`nohup`, anything that called `setsid`) keeps running with no tab
/// left to show it, and a child that *did* exit stays a zombie until the process
/// ends, because nobody reaps it.
///
/// `kill` then `wait`, in that order and unconditionally — `kill` on an
/// already-dead child is a no-op, and `wait` is what actually collects it.
///
/// On a thread of its own: `kill` gives a child up to a fifth of a second to
/// leave on `SIGHUP` before it sends `SIGKILL`, and a tab is dropped on the UI
/// thread, so closing a few tabs at once froze the window that long each.
impl Drop for PtyTab {
    fn drop(&mut self) {
        if let Some(mut child) = self.child.take() {
            std::thread::spawn(move || {
                let _ = child.kill();
                let _ = child.wait();
            });
        }
    }
}

/// Theme inputs that affect the terminal palette.
///
/// Kept separately because `ColorPalette` intentionally hides its ANSI table.
/// Comparing these lets a render update live terminals once per appearance
/// change instead of rewriting their config on every frame.
#[derive(Clone, Copy, PartialEq)]
pub struct TerminalThemeKey {
    dark: bool,
    colors: [gpui::Hsla; 19],
}

impl TerminalThemeKey {
    pub fn current(cx: &App) -> Self {
        let theme = cx.palette();
        Self {
            dark: theme.dark,
            colors: [
                // The fills a dock's surface has been or could be (the
                // window's, the well's, the reading surface the panels now
                // hand in as the grid's surface). None is read in this file;
                // they are watched because a key blind to one would let every
                // live grid keep painting the old surface after a change that
                // moved only that one.
                theme.window,
                theme.well,
                theme.background,
                theme.foreground,
                theme.muted_foreground,
                theme.caret,
                theme.red,
                theme.red_light,
                theme.green,
                theme.green_light,
                theme.yellow,
                theme.yellow_light,
                theme.blue,
                theme.blue_light,
                theme.magenta,
                theme.magenta_light,
                theme.cyan,
                theme.cyan_light,
                theme.border,
            ],
        }
    }
}

/// The program a tab runs, and the name its tab carries.
///
/// Neovim is looked up on `PATH` here rather than handed to the PTY to fail on,
/// because the two failures do not read alike: a spawn that fails comes back as
/// "No such file or directory" with no subject, and the one thing the user needs
/// told is *which* file. It is a plain `nvim` and not `$EDITOR` — this is the
/// Neovim key, and honouring `$EDITOR` would make it open `vi` or `nano` for
/// someone who set that variable years ago for `git commit`.
fn command(program: Program<'_>) -> Result<(CommandBuilder, SharedString), String> {
    match program {
        Program::Shell => {
            let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/sh".to_string());
            let label = Path::new(&shell)
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| shell.clone());
            Ok((CommandBuilder::new(&shell), label.into()))
        }
        Program::Neovim(server) => {
            let found = std::env::var_os("PATH")
                .into_iter()
                .flat_map(|path| std::env::split_paths(&path).collect::<Vec<_>>())
                .map(|dir| dir.join("nvim"))
                .find(|candidate| candidate.is_file())
                .ok_or_else(|| "Neovim is not installed, or `nvim` is not on PATH".to_string())?;
            let mut command = CommandBuilder::new(found);
            command.arg("--listen");
            command.arg(server);
            Ok((command, "nvim".into()))
        }
    }
}

/// Start `program` in `cwd`.
///
/// Shared because the Workbench spawns Neovim through it and the terminal dock
/// spawns a login shell: every rule below — the inherited `TERM`, the resize
/// callback the vendored view cannot install for itself, the clipboard hook, the
/// child that has to be reaped — belongs to *running a program in a PTY* rather
/// than to either panel, and a second copy of them is a second copy to keep in
/// step.
///
/// `on_exit` runs once the child is gone (see [`grid`]).
pub fn spawn_pty(
    cwd: &PathBuf,
    program: Program<'_>,
    font_size: gpui::Pixels,
    surface: gpui::Hsla,
    cx: &mut App,
    on_exit: impl Fn(&mut Window, &mut App) + 'static,
) -> Result<PtyTab, String> {
    let config = grid_config(font_size, surface, cx);
    // Opened at the config's own grid size so the PTY and the client-side grid
    // start out agreeing. Neither number survives the first paint -- that is
    // where the real geometry is measured and pushed through the resize callback
    // below -- but starting them apart means the shell prints its prompt at one
    // width and is told another a frame later.
    let pty = NativePtySystem::default()
        .openpty(PtySize {
            rows: config.rows as u16,
            cols: config.cols as u16,
            pixel_width: 0,
            pixel_height: 0,
        })
        .map_err(|e| e.to_string())?;
    let (mut command, label) = command(program)?;
    command.cwd(cwd);
    // `alacritty_terminal` ships a `tty::setup_env` it never calls, and an
    // inherited foreign `TERM` breaks key and colour detection in anything
    // curses-based.
    command.env("TERM", "xterm-256color");
    command.env("COLORTERM", "truecolor");
    let child = pty
        .slave
        .spawn_command(command)
        .map_err(|e| e.to_string())?;
    let writer = pty.master.take_writer().map_err(|e| e.to_string())?;
    let reader = pty.master.try_clone_reader().map_err(|e| e.to_string())?;
    let master = Arc::new(Mutex::new(pty.master));
    let resize = {
        let master = master.clone();
        move |cols: usize, rows: usize| {
            if let Ok(master) = master.lock() {
                // A failed resize is not worth tearing the tab down for:
                // the grid has already resized, so the panel stays
                // usable and only the child's idea of its size is stale.
                let _ = master.resize(PtySize {
                    rows: rows as u16,
                    cols: cols as u16,
                    pixel_width: 0,
                    pixel_height: 0,
                });
            }
        }
    };
    let (writer, shut) = gated(writer);
    let view = grid(writer, reader, config, resize, cx, on_exit);
    Ok(PtyTab {
        view,
        label,
        pty: Some(master),
        child: Some(child),
        shut,
    })
}

/// A tab whose program runs somewhere else: `reader` gives what it prints,
/// `writer` takes what is typed, and `on_resize` hears every new size in
/// cells. `on_exit` runs once the reader ends.
///
/// No child and no PTY of its own, so it reports no process, never
/// [`PtyTab::finished`], and dropping it ends nothing: the program is
/// whoever is at the stream's other end to stop.
#[allow(clippy::too_many_arguments)]
pub fn stream_tab(
    label: SharedString,
    reader: impl Read + Send + 'static,
    writer: impl Write + Send + 'static,
    on_resize: impl Fn(usize, usize) + Send + Sync + 'static,
    font_size: gpui::Pixels,
    surface: gpui::Hsla,
    cx: &mut App,
    on_exit: impl Fn(&mut Window, &mut App) + 'static,
) -> PtyTab {
    let config = grid_config(font_size, surface, cx);
    let (writer, shut) = gated(writer);
    let view = grid(writer, reader, config, on_resize, cx, on_exit);
    PtyTab {
        view,
        label,
        pty: None,
        child: None,
        shut,
    }
}

/// The size in cells a grid starts at, before its first paint measures the
/// room it is given.
pub fn start_size() -> (u16, u16) {
    let config = TerminalConfig::default();
    (config.cols as u16, config.rows as u16)
}

/// The config every grid starts from.
///
/// The font family is taken from the resolved theme rather than assumed. A
/// family name is only a request and a missing one fails silently, and this is
/// the sharpest case there is: the grid is *measured* from a shaped glyph, so a
/// family that does not resolve does not merely change the typeface — the cell
/// is sized from one font while the row is drawn in another and every column
/// lands past its glyph.
fn grid_config(font_size: gpui::Pixels, surface: gpui::Hsla, cx: &App) -> TerminalConfig {
    TerminalConfig {
        scrollback: SCROLLBACK,
        font_size,
        colors: terminal_palette(surface, cx),
        font_family: cx.palette().mono_font_family.to_string(),
        ..TerminalConfig::default()
    }
}

/// The grid over `reader` and `writer`, with the hooks every tab needs
/// whatever feeds it.
///
/// `on_exit` is how the owner learns the program is gone. **It has to be
/// told**: nothing else notices. The grid keeps rendering the last screen the
/// program drew, which after `:q` or `exit` is an empty one with a cursor on
/// it, and the tab sits there taking keystrokes nothing will ever read.
fn grid(
    writer: impl Write + Send + 'static,
    reader: impl Read + Send + 'static,
    config: TerminalConfig,
    on_resize: impl Fn(usize, usize) + Send + Sync + 'static,
    cx: &mut App,
    on_exit: impl Fn(&mut Window, &mut App) + 'static,
) -> Entity<TerminalView> {
    cx.new(|cx| {
        TerminalView::new(writer, reader, config, cx)
            // The one thing the vendored view cannot do for itself.
            //
            // It re-measures the grid on every paint and resizes its own `Term`
            // when the cell count changes -- but the *PTY* only learns about it
            // through this callback, and upstream leaves it unset. Without it
            // the child's winsize stays at whatever `openpty` was given for the
            // life of the tab: `$COLUMNS`/`$LINES` never move, and every
            // full-screen program (`less`, `htop`, `vim`, `git log`'s pager)
            // draws an 80x24 box inside a panel of some other size. The
            // client-side grid resizing correctly is what makes it look like a
            // rendering bug rather than a missing ioctl.
            //
            // This also covers zoom for free: a font-size change re-measures the
            // cell, which changes the cell count, which comes back through here.
            .with_resize_callback(on_resize)
            // The other thing the grid cannot do for itself, and the app is the
            // right half to do it: the clipboard belongs to the desktop session,
            // not to one tab.
            //
            // This is a program in the shell asking for text to be copied. It is
            // the only way a copy inside a full-screen editor reaches anything
            // outside the terminal -- the editor owns the whole screen, so the
            // selection it is copying is its own idea and there is nothing on
            // the grid for a mouse drag to take. Without this, yanking to the
            // system clipboard silently does nothing at all, which reads as the
            // editor being misconfigured.
            //
            // On Wayland it lands only while this window has the focus, and it
            // is worth knowing why the limit is not ours to lift: taking the
            // selection needs a serial from an input event the compositor
            // handed us, so an application nobody is looking at cannot set the
            // clipboard at all. The protocol that bypasses that is the one the
            // second clipboard stack used to speak, and reading through that
            // stack deadlocked the app outright whenever this same process was
            // the one holding the clipboard -- the read blocked the thread that
            // had to answer it. A yank the user typed always has the focus and
            // the serial; what is lost is a command copying while its window
            // sits behind another application, and that is the cheaper of the
            // two failures by a distance.
            .with_clipboard_store_callback(|_, cx, text| {
                cx.write_to_clipboard(gpui::ClipboardItem::new_string(text.to_string()));
            })
            // The child is gone; tell whoever is holding this tab.
            //
            // **Deferred, and it has to be.** This fires from inside the grid's
            // own render, and the panel that owns the tab is the thing currently
            // rendering that grid -- so it is already being updated, and
            // reaching into it here is a panic rather than an error. Which is
            // the worst possible shape for this particular bug: the app would go
            // down at the moment somebody typed `:q`.
            //
            // `Window::defer` rather than the app's, because putting the caret
            // somewhere it can still be reached needs the window, and a grid
            // that has just been dropped while holding focus takes the whole
            // keymap with it.
            .with_exit_callback({
                let on_exit = std::rc::Rc::new(on_exit);
                move |window, cx| {
                    let on_exit = on_exit.clone();
                    window.defer(cx, move |window, cx| on_exit(window, cx));
                }
            })
    })
}

/// Build a terminal palette: VS Code's sixteen ANSI colours for the mode the
/// app is in ([`ansi`]), with the app's own ink as the default text and its
/// caret as the cursor.
///
/// **`surface` is passed in and not read from the theme**, because it is a fact
/// about the panel rather than about the palette: a grid fills every cell it has
/// not been told otherwise about with its default background, so that value has
/// to be the one the panel around it is drawn in or the shell sits in a
/// rectangle of a different shade. Both callers hand it whatever their own card
/// is drawn in, through one function so the two cannot answer differently; the
/// parameter is there so neither has to guess what the other did.
pub fn terminal_palette(surface: gpui::Hsla, cx: &App) -> ColorPalette {
    fn rgb(color: gpui::Hsla) -> (u8, u8, u8) {
        let color = color.to_rgb();
        let c = |v: f32| (v.clamp(0., 1.) * 255.).round() as u8;
        (c(color.r), c(color.g), c(color.b))
    }
    let t = cx.palette();
    let a = ansi::of(t.dark);
    let background = rgb(surface);
    let foreground = rgb(t.foreground);
    let cursor = rgb(t.caret);
    let [black, red, green, yellow, blue, magenta, cyan, white] = [
        a.black, a.red, a.green, a.yellow, a.blue, a.magenta, a.cyan, a.white,
    ]
    .map(ansi::rgb);
    let [
        b_black,
        b_red,
        b_green,
        b_yellow,
        b_blue,
        b_magenta,
        b_cyan,
        b_white,
    ] = [
        a.bright_black,
        a.bright_red,
        a.bright_green,
        a.bright_yellow,
        a.bright_blue,
        a.bright_magenta,
        a.bright_cyan,
        a.bright_white,
    ]
    .map(ansi::rgb);
    ColorPalette::builder()
        .background(background.0, background.1, background.2)
        .foreground(foreground.0, foreground.1, foreground.2)
        .cursor(cursor.0, cursor.1, cursor.2)
        .black(black.0, black.1, black.2)
        .red(red.0, red.1, red.2)
        .green(green.0, green.1, green.2)
        .yellow(yellow.0, yellow.1, yellow.2)
        .blue(blue.0, blue.1, blue.2)
        .magenta(magenta.0, magenta.1, magenta.2)
        .cyan(cyan.0, cyan.1, cyan.2)
        .white(white.0, white.1, white.2)
        .bright_black(b_black.0, b_black.1, b_black.2)
        .bright_red(b_red.0, b_red.1, b_red.2)
        .bright_green(b_green.0, b_green.1, b_green.2)
        .bright_yellow(b_yellow.0, b_yellow.1, b_yellow.2)
        .bright_blue(b_blue.0, b_blue.1, b_blue.2)
        .bright_magenta(b_magenta.0, b_magenta.1, b_magenta.2)
        .bright_cyan(b_cyan.0, b_cyan.1, b_cyan.2)
        .bright_white(b_white.0, b_white.1, b_white.2)
        .build()
}

#[cfg(test)]
mod tests;
