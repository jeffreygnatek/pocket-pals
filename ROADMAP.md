# Pocket Pals roadmap

## v0.2.0 baseline

The Rust core animates two cats and a rabbit. Each desktop uses its own window and input code. The animation timer stops during naps. The Linux build has been exercised on virtual X11 and Sway sessions. Windows has been cross-compiled only.

## Next priorities

1. **Measure idle overhead.** Record CPU time, memory use, GPU activity and wakeups while a pet is awake, hopping and asleep. Start on an Apple silicon Mac and a physical Linux machine. Confirm that naps schedule no frames and that repeated swaps do not grow memory use.
2. **Check desktop behavior.** Test the Windows build on Windows hardware. Check KDE Plasma, stock GNOME Wayland and mixed-scale displays. Verify that the pet stays reachable when a monitor disconnects and that empty pixels pass clicks through.
3. **Remember the pet.** Store the selected profile, position and sleep state locally. Fall back to an available profile and a visible screen position if a saved choice disappears.
4. **Add optional wandering.** Give each pet short walks and resting periods. Respect the available desktop area and pause movement during drags, menu use and naps.
5. **Expand the character system.** Try a third silhouette using the shared motion controls. Evaluate imported models and fur against the measured resource budget before changing the default renderer.
