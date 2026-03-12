# twopane

A vibe-coded two-panel text file viewer inspired by text utilities from the 80s (XTree Gold, Norton Commander).

But faster than Midnight Commander and others, where you have to navigate into and out of the files.

This is a fast preview for text files.

![Screenshot of twopane](thumbnail.png)

## `rust:latest` Docker image needs cargo dependency caching

Naive use of the `rust:latest` Docker image will cause cargo to fetch source dependencies
repeately.

It is absolutely imperative to bind-mount a cache folder for the build process. This is
taken care by the build script.

```
$ ./build.sh
    Updating crates.io index
  Downloaded bitflags v1.3.2
  Downloaded bit-set v0.5.3
  Downloaded atomic v0.6.1

  ... 140 crates later ...

  Downloaded foldhash v0.2.0
  Downloaded deltae v0.3.2
  Downloaded linux-raw-sys v0.11.0
  Downloaded 146 crates (13.5MiB) in 0.51s (largest was `linux-raw-sys` at 2.5MiB)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 3.14s
[3.577s] --> [0]

$ ./build.sh
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.10s
[0.513s] --> [0]
```

