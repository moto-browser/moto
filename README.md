# Moto

<p align="center">
  <img src="res/moto.svg" alt="Moto Logo" width="256px">
</p>

Moto is an experimental browser based on [Iced](https://iced.rs) and the [Servo browser engine](https://github.com/servo/servo).

## Setting Expectations

- This is currently being worked on by one person, on the side, in their free time.
- Development in this repository will be focused on desktop platforms. Android support is planned for the future, but will likely be in a separate `moto-android` repository.

## Short-Term Goals

Experimenting with implementing features to see what a more developed, user-focused browser for Servo can look like. These include things like:

- Favorites/Bookmarks
- History
- Saved passwords/Autofill
- Download Managing
- WebExtensions
- And more!

## Long-Term Goals

There's not really much set in stone! As experimentation here continues, the hope is that it will help inform the development of Servo's embedding API, much in the same way that [other embedders](https://servo.org/made-with/) already have.

## Development

See [Servo's requirements for building](https://book.servo.org/building/building.html). Otherwise you should just be able to do `cargo build` and `cargo run`.
