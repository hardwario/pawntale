# How the characters are made

The six figures in `assets/characters` come out of these scripts. The bodies, some clothes and many movements are free models by [Quaternius](https://quaternius.com), a few movements and weapons are by [Kay Lousberg](https://kaylousberg.com). Armour, robes, crowns, beards and all colours are made here, in code.

You need [Blender](https://www.blender.org) 5.3 or newer and `cwebp`. Put the free ("Standard") versions of these packs into `target/characters`:

| Folder or file | What |
|---|---|
| `base` | [Universal Base Characters](https://quaternius.com/packs/universalbasecharacters.html) |
| `outfits` | [Modular Character Outfits – Fantasy](https://quaternius.com/packs/modularcharacteroutfitsfantasy.html) |
| `ual` | [Universal Animation Library](https://quaternius.com/packs/universalanimationlibrary.html) and [its second part](https://quaternius.com/packs/universalanimationlibrary2.html) |
| `kay.glb` | the knight of version 1.2.0: `git show v1.2.0:assets/characters/knight.glb > target/characters/kay.glb` |

Then one call makes one figure:

    blender -b --factory-startup --python tools/characters/make.py -- assets/characters queen size=2048 small=1024

- `cast.py` says what each figure wears, `forge.py` has the tools for armour and cloth
- `clips.py` and `moves.py` choose and mix the movements
- `paint.py` has the materials, and `make.py` paints them into one picture for each figure and writes the file

The tests of the game check that every movement and every bone that the scenes use is in the files.
