# How the characters are made

The figures in `assets/characters` come out of these scripts: five sets of six. The bodies, some clothes and many movements are free models by [Quaternius](https://quaternius.com), a few movements and weapons are by [Kay Lousberg](https://kaylousberg.com). Armour, robes, crowns, beards and all colours are made here, in code.

You need [Blender](https://www.blender.org) 5.3 or newer and `cwebp`. Put the free ("Standard") versions of these packs into `target/characters`:

| Folder or file | What |
|---|---|
| `base` | [Universal Base Characters](https://quaternius.com/packs/universalbasecharacters.html) |
| `outfits` | [Modular Character Outfits – Fantasy](https://quaternius.com/packs/modularcharacteroutfitsfantasy.html) |
| `ual` | [Universal Animation Library](https://quaternius.com/packs/universalanimationlibrary.html) and [its second part](https://quaternius.com/packs/universalanimationlibrary2.html) |
| `kay.glb` | the knight of version 1.2.0: `git show v1.2.0:assets/characters/knight.glb > target/characters/kay.glb` |

Then one call makes one figure:

    blender -b --factory-startup --python tools/characters/make.py -- assets/characters vikings queen

- `cast.py` says what each of the knights wears, and `samurai.py`, `vikings.py`, `robots.py` and `legends.py` do the same for the other sets. `forge.py` has the tools for armour and cloth
- A set has a function for every role, and colours of its own in `SIDE`. The weapons of a role reach equally far in every set (`REACH` in `clips.py`, `tip` in `costume.rs`), so the scenes need no change
- Everybody wears their own chess piece on the head, and it must be clear from far away who is who
- `clips.py` and `moves.py` choose and mix the movements
- `paint.py` has the materials, and `make.py` paints them into one picture for each figure and writes the file

`lineup.py` makes a picture of a whole set, for the README and the website:

    blender -b --factory-startup --python tools/characters/lineup.py -- target/sets vikings

The tests of the game check that every movement and every bone that the scenes use is in the files.
