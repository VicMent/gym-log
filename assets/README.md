# Gym sprites

Ship gym/clawd.png, gym/icons.png and gym/sprites.json. The preview files and movements.gif are for browsing. The palette lives in source.

Each transparent PNG has one animation per row, in manifest order. Coordinates start at the top left. For elapsed time in milliseconds, use the following source rectangle.

    column = floor(elapsed_ms / frame_ms) % frames
    rect = (column * width, row * height, width, height)

Use nearest-neighbor sampling and snap edges to physical pixels. Keep the full cell so the character stays anchored. Clawd stands on pixel row 60 within an 80 by 64 cell. Icons use 24 by 24 cells. Frame zero works for static UI and reduced motion. For a held trophy or overhead lockout, use frame 6. The timer loop is decorative, independent of actual elapsed workout time.

Clawd rows are overhead press, squat, deadlift, dumbbell curl, lateral raise, rest, personal record, bench press, pull-ups, push-ups and treadmill running. The last four use zero-based rows 7 through 10. The bell icon represents a kettlebell. Play a single icon cycle for feedback on a logged set, or loop rest while the countdown runs.

Run python assets/build_gym.py from the project root with Python 3.10+ and Pillow 12 to rebuild the sheets, metadata and previews. The generator needs only the palette.

