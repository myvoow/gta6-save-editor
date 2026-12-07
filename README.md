# gta6-save-editor

A small, fast desktop editor for **GTA VI Xbox Series story saves** as stored by the
[LARP](https://github.com/larpcity/larp) / VIctory PC runtimes. Written in Rust with egui.

Based on Save Garage by NotHGM (https://github.com/NotHGM/save-garage)

This is an independent tool. It is **not** the official Save Garage and is not made, checked or supported by
NotHGM.

![screenshot](docs/screenshot.png)

## What it does

- Lists the story saves (`SARC0000`…`SARC0015`) in your LARP `saves` folder.
- **Money tab**: every money row the save holds (Lucia's and Jason's cash, house stash, bank, family savings, rainy
  day fund) with its current value and the game's cap. `Max`, `0`, `All to max` and `Reset` shortcuts. The game's
  mirror stats (pocket, stash, bank, savings, total owned) are kept in sync.
- **JSON block tab**: any of the save's 82 blocks, shown as indented JSON, editable by hand and checked before it is
  accepted.
- **Save** writes a new container version next to the current one, the way LARP does (staged folder, one rename),
  after copying the current version to `backups\` beside the exe. The written file is read back to prove it decodes.
- Interface in English, French, Russian, Ukrainian and Chinese.

Caps are the game's own, per box. Higher bank boxes only exist once the story unlocks them; the editor does not
create new rows.

## Requirements

- Windows 10/11 x64.
- Your own save files from a LARP / VIctory install (`...\data\7952987A\saves`).
- The key file (see below). **No keys are included in this repository.**

### Key file

The saves are AES-256-CTR encrypted with an HMAC-SHA256 trailer. The editor reads the four published values from
`gta6_save_tool.py` of [alfizari/GTA-6-Save-decrypt](https://github.com/alfizari/GTA-6-Save-decrypt) at commit
`ea3b8f4b83cd50c49c253016258994c5e912d7a9`, as text only (it never runs it), and refuses any file whose values don't
match the known fingerprint. Download that file yourself, rename it `gta6_save_tool.py.txt` and put it next to the exe
(or point the "Key file" field at it).

## Build

```powershell
cargo build --release
```

If `link.exe` is not found (Visual Studio 2026 / v18 is not always detected), build from the MSVC environment:

```powershell
cmd /c '"C:\Program Files\Microsoft Visual Studio\18\Community\VC\Auxiliary\Build\vcvars64.bat" && cargo build --release'
```

The exe is `target\release\gta6-save-editor.exe`. `cargo test --release` runs a round-trip check on a real save when
one is present at the path in `src/save.rs`, and skips otherwise.

## Use

1. Close the game.
2. Start the editor, check the saves folder and key file paths, pick a save on the left.
3. Change values in **Money** and click **Apply money**, or edit a block in **JSON block** and click **Apply block**.
4. Click **Save**. Load the save in game, then make a manual save.

Keep your own copy of the `saves` folder before editing: LARP deletes older container versions once it loads a newer
one.

## Save format (short)

| Part | What it is |
|---|---|
| `0` (Save Game Data) | `ASAV` v2 header (0x170 bytes, JOAAT checksum at 0x160), then AES-256-CTR over a PKCS#7-padded raw LZ4 block of the `JSAV`, then a 32-byte HMAC-SHA256 trailer |
| `1` (Save Game Header) | 296 bytes derived from `0`, with a chained JOAAT check |
| `JSAV` | v3 index (hash, offset, size) + one JSON document of 38 code and 44 script blocks |
| Money | Inventory block `0xd3f59a5e`, item `0x7c407083`, classified by parent box; mirrors in Stats block `0x0635cbd9` |

## Legal

- Not affiliated with, made or endorsed by Rockstar Games, Take-Two Interactive or Microsoft. Grand Theft Auto is
  their trademark.
- This repository contains **no game files, game code, keys or assets**. It only reads and writes save files you
  already have, on your own PC, offline.
- Single-player use only. Editing saves may breach the game's terms of use; that risk is yours.
- For users in France: the Intellectual Property Code allows decompiling software when needed for interoperability
  (art. L. 122-6-1 CPI) and says technical measures must not prevent interoperability (art. L. 331-5 CPI), but
  knowingly circumventing an effective technical protection measure can be an offence (art. L. 335-3-1 CPI). Whether
  save-file encryption counts as such a measure has not been decided by a court. This is general information, not
  legal advice.

## Credits and license

- [Save Garage](https://github.com/NotHGM/save-garage) by NotHGM (GPL-3.0 with additional terms, see
  [NOTICE-SaveGarage](NOTICE-SaveGarage)): ASAV container format, block names, money model.
- [gta6-ps5-to-victory](https://github.com/Noamb15/gta6-ps5-to-victory) by Noamb15 (MIT, see
  [NOTICE-gta6-ps5-to-victory](NOTICE-gta6-ps5-to-victory)): ASAV header and Xbox Save Game Header.
- [gta6-save-cli](https://github.com/appdoze/gta6-save-cli) by appdoze (GPL-3.0): money caps and stat mirrors.

Licensed under the GNU GPL v3 or later, see [LICENSE](LICENSE).
