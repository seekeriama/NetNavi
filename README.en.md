# NetNavi

[Tiếng Việt](README.md) | English

A navi that lives in your device: a 3D warrior in blue, white and gold who chats in Vietnamese or English, takes on tasks, remembers things and battles viruses.
The core is written in Rust (Tauri 2) and the interface uses Three.js. Windows and Android share the same source code.

## Running on Windows

    npm install
    npm run tauri dev

Open **Settings**, choose a provider and paste your key: Anthropic (https://platform.claude.com) or OpenRouter (https://openrouter.ai/keys).
Choose **Model on this computer** to use LM Studio (with Local Server on) or Ollama (`http://localhost:11434/v1`). No key is needed.
On Windows, fill in **Server start script** (a `.ps1` file that accepts `-Port`) to have NetNavi start llama-server when it opens and stop it when it quits.
Each provider has its own key, stored in Windows Credential Manager. With OpenRouter you can pick any model in the list, and filter for free ones.
If the `ANTHROPIC_API_KEY` environment variable is set, you don't need to paste a key.

Battle controls: arrow keys to move, Space to shoot (hold to charge), X to slash (3-hit combo), 1-3 to use chips.
Each real-life task you complete earns a new Battle Chip or upgrades one.

## Calling it with "OK Navi" (Windows)

1. Run `.\models.ps1` once to download the listening models and the Vietnamese voice (about 145 MB, SHA-256 checked).
2. Open **Settings**, turn on **Always wait for "OK Navi"**, choose a microphone and click Save.
3. Say "OK Navi", then wait for the chime or go straight into your command. The navi waits up to 7 seconds and records up to 15.

With this on, the app runs in assistant mode, and all you see on screen is a small navi. Left-click it to open the speech bubble, drag it to move it,
or right-click to open the full app, pause listening (the microphone turns off completely), hide the navi or quit. Closing or minimizing the main window brings the small navi back.
Choose how it looks in **Settings**, under **Small on-screen navi**: head with flame, chibi body, dumpling or 3D model. The phone app has this setting too.
When a reminder is due, the navi reads it aloud with a Piper voice that runs on your computer (you can turn this off in Settings).
The navi doesn't listen for "OK Navi" while it is speaking, working or in battle. Spoken commands are currently recognized in Vietnamese only.

## Language

In **Settings**, **Interface language** switches buttons, menus, the game and messages to English. **Navi speaks** sets the language the navi replies in, separately.
Write new interface text as `t('…')` and add the English version to `src/i18n.ts`. Run `node scripts/i18n.mjs` to find missing translations.

## Structure

| File | Role |
|---|---|
| `src-tauri/src/agent.rs` | Personality and the conversation loop with Claude |
| `src-tauri/src/chat.rs` | Connects to OpenRouter and local models |
| `src-tauri/src/local_server.rs` | Starts the local AI server with the app and stops it on exit |
| `src-tauri/src/wake.rs` | Waits for "OK Navi", then records and recognizes the command on the device (sherpa-onnx) |
| `src-tauri/src/speech.rs` | Vietnamese speech on the device |
| `src-tauri/src/desk.rs`, `src/float.ts` | Small navi and speech bubble on the Windows desktop |
| `src/chibi.ts` | Drawings and sizes of the small navi, shared by Windows and Android |
| `src-tauri/src/tray.rs` | System tray, start with Windows |
| `src-tauri/src/tools.rs` | Skills: tasks, memory, notes, knowledge base |
| `src-tauri/src/store.rs` | Persistent data (`navi.json` in the app data folder), levels |
| `src/warrior.ts` | The default warrior, built in code |
| `src/vrm.ts` | Loads your own VRM model |
| `src/stage.ts` | 3D scene, poses, battle drawing |
| `src/battle.ts` | Battle rules |
| `src/i18n.ts` | English translations of the interface and error messages |

## What data is sent

Your messages, what the navi remembers and the results of its skills are sent to the AI provider you chose (with OpenRouter, also to the company behind the model).
With a model on this computer, conversations never leave the machine. The knowledge base is off by default;
when it is on, the passages the navi reads are sent too.

On Windows, microphone audio never leaves the computer and is never written to a file. Only the text of the command after "OK Navi" is sent, just like a typed message.
Anyone who says "OK Navi" near the microphone can call it, because the app doesn't tell voices apart yet. On Windows, conversations are stored in `navi.json` as plain text.

The small navi and bubble windows only receive text to show and report button presses; the Rust core rejects every other command from them. The WebView
can't resolve any domain outside the computer, so every AI connection goes through the Rust core.

Voice: Piper's `vi_VN-vais1000-medium`, trained on VAIS-1000 (CC BY 4.0). Check the note in [THIRD_PARTY.en.md](THIRD_PARTY.en.md)
before using this voice commercially.

## Controlling the computer

Type: "Open Excel", "Volume up", "Volume 30%", "Mute", "Pause music", "Next song", "Search YouTube for lofi music" or "Open map of Vung Tau".
Vietnamese works too, typed or spoken after "OK Navi", for example "Mở Excel" or "Tăng âm lượng".
Familiar phrases (`src-tauri/src/quick.rs`) run right on the computer; only other requests go to the AI.
`src-tauri/src/pc.rs` only opens apps found in the Start menu. It doesn't accept paths or commands, shut down the computer, delete files or type for you.

## Not there yet

- Reading notifications: this needs OTP codes filtered out and a per-app choice.

## Android version

Plug in your phone (with USB debugging on) and run `.\android.ps1` to build and install. You need the Android SDK, the NDK and JDK 21.

- `src-tauri/gen/android/.../KeysPlugin.kt`: API keys encrypted with Android Keystore.
- `src-tauri/src/reminders.rs`: hands reminders to the system, so they still fire when the app is closed.
- `VoicePlugin.kt`, `src-tauri/src/voice.rs`: listening and speaking through the phone's speech services.
- `FloatService.kt`, `FloatPlugin.kt`, `src-tauri/src/floating.rs`: the navi floating over other apps, using images drawn ahead of time by `src/chibi.ts` (or `Stage.portraits()` for the 3D model) to save battery.
- `PhonePlugin.kt`, `src-tauri/src/phone.rs`: apps, alarms, flashlight, volume, music, maps. Calls and texts are only prepared for you to send.
- `src-tauri/src/quick.rs`: everyday commands done right away, without AI.
- `PocketPlugin.kt`, `src-tauri/src/pocket.rs`: AI running on the phone itself.
- Not on the phone yet: the knowledge base.

### On-device AI

Off by default. In **Settings**, download the model (Gemma 4 E2B, 2.5 GB, Apache 2.0, Wi-Fi only, SHA-256 checked), then choose how to use it:

- **First, with online AI for hard tasks**: natural commands and short chats are handled on the phone; knowledge questions, long or compound requests and uncertain commands go to the online AI.
- **Always, never online AI**: messages are never sent to the online AI, even if you switch modes later. Saved memories and tasks are still shared. Knowledge questions get short answers from what the model knows, which can be wrong; English is clearly better than Vietnamese.
- Without a connection, the first mode does the same. For weather, news and prices, the navi tells you plainly that it needs a connection.

The small model only picks commands. `pocket.rs` checks each one before running it (phone numbers and web addresses must appear in what the user said, times must be clearly morning or afternoon…)
and writes the result message itself, so the navi never says it did something it didn't do.

Measured on a Galaxy A56: about 2 GB of RAM, 6 seconds to load (35 the first time), 1 to 4 seconds per reply. The model leaves RAM after 3 idle minutes, or when the phone runs low on memory.
It runs on the GPU only. Speculative decoding must be off, or the Xclipse GPU hangs while loading. LiteRT-LM needs Kotlin 2.3 or later.

`android.ps1` builds the release version and signs it with your own key in `%USERPROFILE%\.netnavi` (created on first run, outside the project). If you lose this key
you can no longer update the app in place: you would have to uninstall it and lose its data. The password in `release.pass` can only be opened by the Windows account that created it.

Security on the phone: API keys, conversations, memories, notes and tasks are encrypted with AES-GCM using a key in Android Keystore;
nothing is backed up elsewhere; debugging is off; other windows can't cover the app. Names of tasks with pending reminders stay as plain text in the app's private storage,
because the system has to read them when the app is closed. This encryption can't protect a rooted phone.

## License

GPL-3.0-or-later, see [LICENSE](LICENSE). The Windows version includes eSpeak NG (GPLv3) for Vietnamese phonemes. Third-party libraries and models: [THIRD_PARTY.en.md](THIRD_PARTY.en.md).
