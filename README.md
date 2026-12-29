# Rustary 0.3.0

Native Windows file launcher with a dark theme, Explorer type-to-search and a floating folder search strip for standard Windows Open and Save dialogs.

## Download

Download [Rustary for Windows x64](https://github.com/ziyanoffl/Rustary/releases/tag/v0.3.0). Run rustary.exe for the desktop launcher. The separate find-local.exe command line tool is optional. These portable builds are unsigned.

## Results and settings

The launcher shows Windows icons and type labels. Applications and shortcuts use display names, while files and folders show the parent path on a second line. Click All, Apps, Files or Folders, or press Tab to cycle categories. Apps includes .exe, .lnk and .appref-ms entries. A shortcut to a document can therefore appear under Apps.

Click Settings or press F2. Add or remove search folders, then exclude specific paths with Add folder or enter a directory name and select Add name to skip it at every depth. Save & rescan updates the index and watchers. Restore defaults resets both lists before saving. The initial exclusions are .git, .svn, .hg, node_modules, __pycache__, $Recycle.Bin, System Volume Information and .venv.

Configuration is stored in %LOCALAPPDATA%\Rustary\settings.txt. Explicit command line roots take precedence over configured roots. Open Explorer windows can still appear in the F6 switcher. Settings uses Windows PowerShell and Windows Forms.

## Using Rustary

Launch Rustary from Start. Press Alt+Space to show or hide it. Esc hides the window, and closing the main window quits. Opening Rustary again restores the existing window. When Alt+Space is taken, Rustary tries Alt+Shift+Space and checks every five seconds for the default shortcut to become available. The window title shows the active shortcut.

- **Explorer** — Focus the file list, then start with an unmodified A–Z or 0–9 key. Rustary starts a query and prioritizes the active folder once it loads. Enter navigates a folder or opens a file. Ctrl+Enter goes to a file’s parent. Use Alt+Space for other initial characters. The address bar, search field and filename editor keep their native behavior.
- **Open and Save As** — Type into the dark strip attached to the dialog. Results open in Rustary. Choosing a folder changes the dialog location. Choosing a file navigates to its parent. Complete the Open or Save action yourself.
- **Automatic Quick Switch** — From a standard dialog, switch to Explorer, navigate to a folder and switch directly back. Rustary changes the dialog location to that folder. For manual switching press Alt+Space in the dialog to list open Explorer folders.
- **Search** — F6 switches between open Explorer folders and indexed results. Arrow keys move the selection. F5 rebuilds the index. Enter opens the selected item, including programs and shortcuts.
- **Examples** — Try `vs` for Visual Studio, `win\note` to match notepad inside Windows or `pic: photo doc\` for an image under Documents. Filters include folder:, file:, doc:, pic:, audio: and video:.

## Index and privacy

By default Rustary scans Desktop, Documents and Downloads under the user profile, plus user and shared Start Menu program folders. Pass one or more folders as arguments to override the defaults. Redirected or cloud folders can require explicit paths. Directory reparse points are not followed during recursion. Active Explorer folder contents are added temporarily. The CLI prints up to 50 results and the desktop app shows up to 100.

    .\rustary.exe "D:\Projects" "D:\Notes"
    .\find-local.exe "D:\Projects" "pic: photo doc\"

The index lives in memory. Filesystem notifications trigger a background rebuild after changes settle. Large roots may cause delays. F5 is available when notifications are unsupported. Rustary stores no keystroke or query history. The current build uses Windows hotkey registration for the first character while Explorer’s file list has focus. A rapid focus change may miss a character. It does not install a system keyboard hook.

## Compatibility

The dialog strip is a separate window that follows the dialog. It can appear above the dialog when there is insufficient space below. Custom dialogs, virtual folders, elevated apps and some Explorer layouts may not work. Explorer automation uses Windows PowerShell and Shell.Application. Multi-tab selection depends on Explorer’s shell window ordering and can vary by Windows version. Only a uniquely resolved tab is navigated. The dialog bridge uses Ctrl+L and checks for a recognized address control before sending the path. Search scoring is independent, without Pinyin or learned ranking.

## Build and test

Use stable Rust MSVC and Visual Studio C++ Build Tools with the Windows SDK. Run in this directory.

    cargo test --locked
    cargo build --release --locked

The two interactive tests require an idle Windows desktop with Rustary closed. They open temporary Explorer and file-dialog windows.

    cargo test --locked --bin rustary -- --ignored --test-threads=1

The executables are in target\release by default. Install by copying both to %LOCALAPPDATA%\Programs\Rustary and creating a Start Menu shortcut for rustary.exe. No automatic startup entry is needed. To remove this portable installation, quit Rustary and delete its installation directory and shortcut.

