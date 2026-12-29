Build a counter in a Bevy window. Start with Rust 1.99 or newer and add these dependencies to Cargo.toml.

```toml
[dependencies]
bevy = "=0.20.1"
bbui = { git = "https://github.com/urothis/bbui", package = "bbui" }
```

```bbui-example
buttons
```

## Run your first window

Create a project with `cargo new counter`. Copy the program into `src/main.rs`, then run `cargo run` from the project directory. Click Add to update the number.

```bbui-program
counter
```

## What happened?

The camera draws the window. The layout root gives the controls space. Your update system receives the button event, changes the count and updates the same tree. The next three lessons take those steps apart.

## Keep a value between clicks

Pin the item, then change its two captions. The same button reports both actions.

```bbui-example
action
```

## Give controls room

Change the shares to divide a row between a control and its readout.

```bbui-example
split
```
