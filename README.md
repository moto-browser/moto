# <img src="res/moto.svg" alt="Moto Logo" width="20px"> Moto

Moto is a web browser based on [Iced](https://iced.rs) and the [Servo browser engine](https://github.com/servo/servo).

![Moto Screenshot](res/moto_screenshot.png)

## Setting Expectations

- This is currently being worked on by one person, on the side, in their free time.
- Development in this repository will be focused on desktop platforms. Android support is planned for the future, but will likely be in a separate `moto-android` repository.

## Short-Term Goals

Experimenting with implementing features to see what a more developed, user-focused browser for Servo can look like. These include things like:

- [x] Favorites/Bookmarks
- [x] History
- [ ] Saved passwords/Autofill
- [ ] Download Managing
- [ ] WebExtensions
- And more!

## Long-Term Goals

The ultimate long term goal of Moto is to become daily-driveable! As development here progresses, the hope is that it will help inform the development of Servo's embedding API, much in the same way that [other embedders](https://servo.org/made-with/) already have.

## Development

See [Servo's requirements for building](https://book.servo.org/building/building.html). Otherwise you should just be able to do `cargo build` and `cargo run`.

Media support requires GStreamer development libraries and runtime plugins:

- **Windows:** Install the GStreamer 1.22.8 MSVC x64 runtime and development packages, and add the GStreamer `bin` directory to `PATH`.
- **Linux:** Install the GStreamer development and plugin packages for your distribution.
- **macOS:** Install the GStreamer framework packages and add `/Library/Frameworks/GStreamer.framework/Versions/1.0/bin` to `PATH`.

When packaging for Windows, `scripts/package-gstreamer.ps1 <output-directory>` will bundle the required GStreamer DLLs next to `moto.exe`.
