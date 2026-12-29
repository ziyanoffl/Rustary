# Rustary — A Listary replacement built in Rust

Rustary is an independent, keyboard-driven Listary replacement for Windows 10 and 11. Open apps, search local files, and bring an Explorer folder into a Save As dialog without copying its path.

![Rustary interface illustration showing a folder and a Markdown file](assets/overview.svg)

[Releases](https://github.com/ziyanoffl/Rustary/releases) · [Build from source](#build-from-source) · [Performance notes](#performance-notes) · [Report a bug](https://github.com/ziyanoffl/Rustary/issues)

[![Windows build](https://github.com/ziyanoffl/Rustary/actions/workflows/windows.yml/badge.svg?branch=main)](https://github.com/ziyanoffl/Rustary/actions/workflows/windows.yml)

**Get the latest build** — Open [Windows builds](https://github.com/ziyanoffl/Rustary/actions/workflows/windows.yml?query=branch%3Amain), choose a successful main run and download **Rustary-Windows-x64** from Artifacts. Sign in to GitHub to download the ZIP. Extract it before launching. Builds are retained for 30 days. The v0.3.0 release predates the compact launcher and folder suggestions.

## First minute

1. Run **rustary.exe**. No administrator access is required. The optional **find-local.exe** is the command-line search tool.
2. Press **Alt+Space**, type **notepad**, then click the result or press **Enter**. The launcher hides after opening the app. Press Alt+Space again to bring it back.
3. In Explorer, focus the file pane and type a few letters. No selection is needed. Results expand upward from the bottom of the window. The active folder gets priority once Windows reports its location.
4. In an Open or Save As dialog, look for the Rustary strip. Click an open folder to navigate there, or type to search. You still control the final Open or Save action.

If another launcher owns Alt+Space, try **Alt+Shift+Space**. Rustary retries the default shortcut every five seconds. Alt+Space temporarily replaces the Windows system menu shortcut while registered.

## Keyboard reference

| Action | Shortcut |
| --- | --- |
| Show or hide the launcher | Alt+Space |
| Delete the selection or the previous word in the search field | Ctrl+Backspace |
| Move through results | ↑ / ↓ or Page Up / Page Down |
| Open a result or navigate a folder | Enter or a single click |
| Go to a file’s parent when launched from Explorer | Ctrl+Enter |
| Cycle All, Apps, Files and Folders | Tab |
| Change search locations and exclusions | F2 or the gear |
| Rebuild the index | F5 |
| Switch between open Explorer folders and indexed results | F6 |
| Hide Rustary and return focus | Esc |
| Quit while the launcher is visible | Alt+F4 |

## WinRust Explorer preview

For this preview, extract the complete ZIP. Close any running Rustary with Alt+F4 while its popup is visible. Double-click **Install.cmd** to check the executable checksum, copy Rustary into a versioned folder under `%LOCALAPPDATA%\Programs\Rustary`, update the Start menu shortcut and launch it. Existing settings are preserved. To stay portable, run **rustary.exe** directly.

Rustary can use [WinRust rust-explorer](https://github.com/HuhDept/WinRust/tree/925a765607bb968f62de58f3e09cdc06644e7a87/plugins/rust-explorer) alongside Windows Explorer. The integration targets source revision `925a765` (crate 0.1.0). Standalone and bundled builds using that window layout and protocol are candidates for testing. No released version has completed desktop validation yet.

- Type an unmodified letter or digit with the file list focused. Rustary translates the first key using the foreground keyboard layout. Space, checkbox clicks and modifier shortcuts remain available to Explorer. For IME composition or dead keys, open Rustary with the shortcut first.
- Enter opens files normally. For folders, WinRust may reuse the active location or open a tab. Ctrl+Enter on a file requests selection in its parent. WinRust acknowledges the request before navigation finishes.
- F6, dialog suggestions, Quick Switch and local ranking use the active filesystem folder of each readable window. Rustary skips ambiguous addresses, virtual locations and search views. Inactive tabs, desktop mode and the recycle bin have no dedicated support.
- WinRust’s optional launcher can own Alt+Space. The existing Alt+Shift+Space fallback applies.

Ctrl+Backspace now uses the Windows edit control’s word boundaries and avoids inserting the DELETE character. The change applies only in Rustary’s search and folder fields. See [Windows validation](VALIDATION.md) for compatibility checks and remaining limitations.

## Search by example

| Query | What it finds |
| --- | --- |
| `vs` | Ordered letters, including Visual Studio |
| `app: notepad` | Applications and shortcuts. The Windows Notepad executable is included explicitly. |
| `folder: invoices` | Folders matching invoices |
| `pic: design\logo` | Images matching logo with design in the parent path |
| `report 2026 doc:` | Documents matching both terms |

Spaces separate terms. A backslash marks a parent-path term. Filters include `app:`, `folder:`, `file:`, `pic:`, `doc:`, `video:` and `audio:`. The Apps category includes executable files and Windows shortcuts. A shortcut can point to a document.

## Open and Save As

**Folder suggestions** show up to three distinct filesystem locations from open Explorer windows. Rustary tries to put the most recently active Explorer tab first. Press F6 in the launcher to see the full open-folder list. Virtual locations such as This PC are skipped.

**Quick Switch** follows a round trip. Start in a standard file dialog, switch directly to Explorer, navigate to a folder and switch back. Rustary updates the dialog location. Selecting a file through the search strip goes to its parent and preserves the filename field.

The strip is a separate window that follows the dialog. It can move above the dialog if there is no space below. Custom dialogs, elevated apps and some multi-tab layouts may not expose usable Windows Shell controls. Rustary uses Ctrl+L and verifies the address control before supplying a folder path. Windows PowerShell is required for settings and Explorer automation.

## Choose what to index

Press **F2**. Add folders under Search locations, exclude individual paths, or use **Add name** to skip every directory with that name. Choose **Save & rescan** to apply changes. Restore defaults resets both lists before saving.

- Default roots are existing Desktop, Documents and Downloads folders under the user profile, plus per-user and shared Start Menu program folders. Add redirected folders explicitly.
- Default exclusions are `.git`, `.svn`, `.hg`, `node_modules`, `__pycache__`, `.venv`, `$Recycle.Bin` and `System Volume Information`.
- Explicit command-line roots override the configured roots. Exclusions affect scanning. The open-folder switcher can still list an excluded folder.
- Rustary stores folder rules in `%LOCALAPPDATA%\Rustary\settings.txt`. The index is held in memory. Directory reparse points are skipped during recursion. The launcher does not store search history.

The folder watcher groups changes into small batches. Rustary updates individual files and scans newly added directory trees. A rename removes the old path and adds the new one. Pending updates can wait until you finish typing to avoid moving a selection. F5, changes to search roots, watcher errors and notification overflow trigger a full rebuild. F5 keeps the previous index available until the replacement is ready.

Rustary uses unprivileged Windows folder notifications. It does not require an NTFS volume service, raw disk access or administrator rights. Windows focus events wake the Explorer integration, with a polling fallback if registration fails.

## Command line

```powershell
# Limit the desktop launcher to these two folders
.\rustary.exe "D:\Projects" "D:\Reference"

# Print up to 50 matches without opening them
.\find-local.exe "D:\Projects" "pic: design\logo"
```

## Performance notes

These are local measurements from one Windows PC. Rustary 0.4.0 and Listary 6.3.5.94 used their existing configurations. They did not index identical locations. The results describe the observed installations and cannot establish which engine searches faster.

| Background measurement | Rustary before optimization | Rustary optimized | Listary |
| --- | ---: | ---: | ---: |
| Median private working set | 81.5 MiB | 75.0 MiB | 209.8 MiB |
| Median total working set | 115.5 MiB | 88.8 MiB | 331.4 MiB |
| Median private committed memory | 89.0 MiB | 79.4 MiB | 290.3 MiB |
| CPU time as a fraction of one logical core | 2.63% | 0.36% | 0.35% |

Seven Windows process performance counter samples were taken over about 13 seconds for each run. Rustary was hidden. Listary was sampled starting ten seconds after launch, summing its main process, service and both hook hosts. Short-lived helper processes are excluded. The CPU numbers for optimized Rustary and Listary are effectively tied. Memory residency depends on startup, paging and the workload. An earlier Listary run measured 127.3 MiB private working set and 1.42% CPU. Shared pages may be counted more than once in total working set.

**Index update test** — In a watched folder, one test file was created, renamed and deleted in separate three-second windows. Across those windows, Rustary consumed 3,000 ms of process CPU time before optimization and 78 ms after it. The figures include other background activity. They measure CPU time rather than elapsed time to update a result. The earlier version rebuilt the full index for each change.

The new index shares a normalized parent path among siblings. On a separate 12,486-entry directory, 11 alternating warm CLI runs per build gave median scans of **39.82 ms** for Rustary 0.3.0 and **38.96 ms** for 0.4.0. The query `file: peimage.ts` took **1.03 ms** and **0.99 ms** respectively. These small differences may be noise. Those timings exclude startup and rendering and are not Listary benchmarks.

## Build from source

Use stable Rust with the x64 MSVC toolchain, Visual Studio C++ Build Tools, and the Windows SDK including the resource compiler. The application icon is embedded during the build.

```powershell
cargo test --locked
cargo build --release --locked
```

Binaries are in `target\release` unless CARGO_TARGET_DIR is set. For a portable installation, copy the executables to a folder you control and create a Start Menu shortcut to rustary.exe. The build is unsigned. No startup entry is created automatically.

### Desktop tests

Run on an idle Windows desktop. The first two tests need Rustary closed and open temporary windows. The final test needs the new Rustary build running and a filesystem folder open in Explorer. It checks the suggestion button and filename without saving a file.

```powershell
cargo test --bin rustary desktop_checks -- --ignored
cargo test --bin rustary explorer_navigation -- --ignored
cargo test --bin rustary live_folder_suggestion -- --ignored
```

## Troubleshooting

- **The launcher disappears.** It hides when it loses focus. Try Alt+Space or relaunch it from Start. If the process has exited, report the Windows version and the sequence of actions.
- **Typing stays in Explorer.** Start with an unmodified letter or digit in the file pane. Address, search and rename fields keep their normal typing behavior. Very fast focus changes can miss the first key.
- **An app is missing.** Check its Start Menu shortcut and scan roots. Apps without a shortcut or indexed executable may not appear.
- **Removing Rustary.** Quit with Alt+F4, delete the installed files and shortcut, and optionally remove the settings file.
