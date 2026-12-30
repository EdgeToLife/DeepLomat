# DeepLomat

[Русская версия](README.ru.md)

A translator that never asks whether you're a bot. It is one.

![DeepLomat window: English text on the left, translation and a list of word alternatives on the right](docs/window.png)

Text on the left, translation on the right. The translating is done by an AI you connect yourself: Gemini, OpenAI, Claude or a local model in Ollama. The interface is in Russian.

- **Paste and you're done.** The translation appears right away and the language is detected for you. If the text is already in the target language, it goes to the fallback one instead: Russian to English, everything else to Russian.
- **Click a word** to see other options. Pick one and the sentence adjusts around it. You can also rephrase the whole sentence.
- **A global hotkey** opens the window over any app: `Ctrl + Alt + D`, or `⌃⌥D` on a Mac. The same keys or `Esc` hide it. You can change it in settings.
- **No middleman.** DeepLomat has no server of its own; your text goes only to the AI you picked.

## Install

Download the file for your system from [Releases](../../releases/latest). Until there is a release, the latest build is in [Actions](../../actions/workflows/build.yml): open the most recent run that has Artifacts and take the file from there.

- **Windows:** run `DeepLomat-Windows-setup.exe`. The app isn't signed, so SmartScreen will warn you: More info → Run anyway.
- **macOS 13 or later:** open `DeepLomat-macOS.pkg`; it puts the app in Applications and launches it. The installer isn't signed by Apple, so macOS blocks it at first: allow it in System Settings → Privacy & Security → Open Anyway. Updates install the same way, over the old version.
- **Linux:** `DeepLomat-Linux.deb` for Ubuntu and Debian, `DeepLomat-Linux.AppImage` for the rest.

DeepLomat lives in the tray (the menu bar on a Mac). Closing the window hides it; quit from the icon's menu.

## Connect an AI

Click the sliders icon in the top right corner.

| AI | What you need | Cost |
|---|---|---|
| Gemini | [Google AI Studio key](https://aistudio.google.com/apikey) | free daily limit, but on the free tier Google may use your text to improve its products |
| OpenAI | [OpenAI API key](https://platform.openai.com/api-keys) | pay as you go; a ChatGPT subscription doesn't replace the key |
| Claude | [Claude API key](https://platform.claude.com/settings/keys) | pay as you go; a subscription doesn't replace the key, though Max and Ultra include monthly API credits |
| Ollama | [Ollama](https://ollama.com/download) and a model, e.g. `ollama pull gemma4:e4b` | free, your text never leaves the computer |

A fast, cheap model is selected by default; you can pick another one there.

Keys are kept in the system store: Keychain, Windows Credential Manager or Secret Service on Linux. They never end up in the settings file.

## Build from source

You need [Rust](https://rustup.rs) 1.92 or later. Node isn't required: the interface is plain HTML, CSS and JS with no build step.

You also need Visual Studio Build Tools with C++ on Windows, `xcode-select --install` on macOS, or `sudo apt install build-essential libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev libxdo-dev` on Ubuntu and Debian.

```sh
cd src-tauri
cargo run                              # build and launch
cargo test                             # tests

cargo install tauri-cli --locked       # once
cargo tauri build                      # installer → src-tauri/target/release/bundle
```

## Release

To publish a release, push a version tag and GitHub Actions will build the app for all three systems:

```sh
git tag v0.1.0
git push origin v0.1.0
```

A regular push to `main` runs the tests. The full build runs on every push only in a public repository, where it is free. In a private one Windows and macOS use up the minutes quota, so start it by hand: Actions → Build → Run workflow.

## Troubleshooting

- **The hotkey does nothing.** Another app has probably taken it; settings will say so, pick a different one.
- **Linux with Wayland.** Apps can't grab global keys there. Bind a system shortcut to the `deeplomat` command: launching it again just shows the window.
- **macOS asks for Keychain access after an update.** Click Always Allow. The app is ad-hoc signed, so macOS treats every version as a new app.

## License

[MIT](LICENSE). DeepLomat is an independent project and is not affiliated with DeepL.
