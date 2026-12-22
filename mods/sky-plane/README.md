# Sky Plane

A pink flying platform you ride, for Horizon on Android (a prebuilt SDK mod).

- `/plane`, or the P key: get on or off. Holding sneak half a second also jumps off.
- It flies where you look. Forward opens the throttle, back closes it.
- `/plane mode`, or the M key: Slow (60 blocks/s), Normal (1000 blocks/s), Hover.
- The panel in the top left shows the speed, the throttle and the mode. Where the world ahead is not
  loaded yet the plane slows to what is loaded and says so.
- A wall at speed stops it hard; slow, it climbs over.

Fast moves are taken as they are only in your own single-player world: another server checks them as it
checks any player.

Build: `bash mods/sky-plane/build.sh` (cargo-ndk and an Android NDK in `ANDROID_NDK_HOME`) writes
`mods/sky-plane/target/sky_plane.hnmod`. Install it from the launcher (Profile → Install mod) or put it in
`Android/data/dev.horizonlab.horizon/files/mods/`, then turn it on in Options → Mods.
