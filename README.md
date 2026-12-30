<h1>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="src/assets/flick-lockup-dark.svg">
    <img src="src/assets/flick-lockup-light.svg" alt="Flick" width="174">
  </picture>
</h1>

A local screenshot utility for macOS. Press a shortcut, select part of the screen, mark it up, and paste it anywhere.

It runs from the menu bar and works offline, with no account or uploads.

## Features

- **Capture.** Take an area, a window, or the full screen, with a timer and a shortcut that repeats the last area.
- **Thumbnail.** Copy, save, or drag each capture into another app from the corner of the screen. Swipe it off the screen with two fingers to close it.
- **Annotate.** Add arrows, shapes, text, counters, and highlights.
- **Redact.** Cover private details with a solid color, pixelation, or blur.
- **Backgrounds.** Add a background, even spacing, and a shadow, then save the look as a preset.
- **Pin.** Keep a capture above your other windows.
- **Copy text.** Read text and QR codes from anything on the screen.
- **History.** Find and reuse captures from the last 30 days.
- **Scrolling capture.** Turn a long page or chat into one image.

## Development

Flick uses Tauri 2, Rust, React, and Tailwind CSS. You need macOS 14 or later, stable Rust, Node.js 22, and Xcode.

```sh
npm install
npm run tauri dev                      # run the app with hot reload
npm run tauri build -- --bundles app   # build Flick.app
```

The build signs the app with the "Apple Development" certificate in your keychain. If you don't have one, build without it:

```sh
APPLE_SIGNING_IDENTITY=- npm run tauri build -- --bundles app
```

macOS may then ask for Screen Recording access again after each build.

## License

[MIT](LICENSE)
