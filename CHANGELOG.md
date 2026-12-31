# Changes

## 1.5.1

- **Nobody moves before it is their turn any more.** Until now, you could plan a move while the other player was still thinking, and the game played it at once. Children did that too quickly and lost pieces. Planning is off now, also if you have played an older version. If you like it, switch it on in the settings: *Plan a move while the other player thinks*
- In the list of moves, marks such as ?? do not run into the time any more
- It plays together with versions 1.1.0 to 1.5.0

## 1.5.0

- **Four new sets of characters**, besides the knights. *Samurai* with a castle tower for the rook, *vikings* with a palisade of oak logs, *robots* whose eyes and swords glow, and *Greek legends*, where the rook is the Minotaur, the queen wears a crown of golden snakes, and the king holds a bolt of lightning. Everybody still wears their own chess piece, so you always see who is who
- You choose the set next to the question about the scenes and in the settings, and the preview shows it at once. The other player may have a different one
- The robots do not speak. The recorded voices are of people
- It plays together with versions 1.1.0 to 1.4.0

## 1.4.0

- **No blood any more.** Some people found the cinema of the last versions wrong for young players, and they were right. Everything cruel is gone, for adults as well
- **New endings.** Seven of them: somebody is thrown so far that only a star is left, loses all the armour at once, turns to stone and crumbles, or is carried off by a whirlwind. Lightning, ice and the hand from below stay, without wounds
- **The game asks what you like.** At the first start you choose between *plain chess*, *quick scenes* and *cinema mode*, and a preview next to it shows what each one means. You can change it later in the settings, with the same preview. Whoever chooses plain chess never sees a character
- **The characters have voices.** A short "hup" before a blow, and a surprised "oh" from the one who loses. They are quiet, nobody screams, and a switch turns them off
- Cinema mode is now the first choice for everybody, also in the child profile. If you had set the short scenes, please choose them again: this version asks once
- The board does not turn after each move any more when two people share a computer. If you like it, switch it on again in the settings
- The choices in the settings also fit into narrow windows in one line
- Updates for two libraries that the Linux version uses to talk to the system (RUSTSEC-2026-0740 and RUSTSEC-2026-0741)
- It plays together with versions 1.1.0 to 1.3.1

## 1.3.1

- The window for inviting somebody now fits at every size. The choices for colour and captures ran over the right edge, and cut off the buttons for joining and inviting, too
- In narrow windows, no tiny chessboard shows at the edge of the first screen any more
- It plays together with versions 1.1.0 to 1.3.0

## 1.3.0

- **New characters.** All six are new figures with real proportions, for players who have grown out of toys: soldiers and kings in worn steel, a bishop with a long beard and a staff, a rook in heavy plates with an axe, and a queen in a dark gown. Each still wears its chess piece
- They come out of glowing embers and crumble into them again. Stars and coloured confetti are gone
- **New sounds.** Nothing is computed any more. Swords, wood, thunder, ice and fire are recordings, and an orchestra plays at the start, at check and at the end. Every role has a blow of its own, and the same recording never comes twice in a row
- Strings, a bass and a piano play the background music. It is still made up while you play
- The scenes of the cinema are about 30 % shorter, and the camera stays further away, so that more of the board is in the picture
- On Linux, no other program of the same user can cut the game off from the screen reader any more (RUSTSEC-2026-0724)
- It plays together with versions 1.1.0 to 1.2.0

## 1.2.0

- In dramatic scenes, everybody can tell the characters by their pieces. The pawn wears an iron hat with a ball, the knight a helmet with the head of a horse, the bishop a mitre and a long beard, and the rook a whole tower. The queen has a gown, a collar like a fan and a sceptre, and the king a big crown and a collar of white fur
- Every character has a colour and an attack of its own, with new light, smoke, sparks and stars. The board gets darker during the full scene, and weapons leave a trail
- At checkmate, the king loses his crown on the board, and the winner stands in a warm light under confetti
- The 3D board looks more real. Lamps are reflected in the polished pieces, gold and steel shine like metal, grooves have soft shadows, and the board has round edges and a shadow on the floor. A computer without a graphics card leaves out the reflections, because they would slow it down
- New for adults: the **cinema**, a fourth choice for captures with long and cruel scenes. Lightning strikes the victim, a hand from hell takes it down, or it freezes and is kicked into thousands of pieces. Swords and axes cut off heads, arms and legs, and there is blood. The cinema is off until somebody switches it on in the settings and confirms a warning, and the child profile does not offer it at all
- When several moves arrive at once, no wrong piece appears as the attacker any more
- It plays together with versions 1.1.0 and 1.1.1

## 1.1.1

- The first screen, the installer and the website say "Made by HARDWARIO". The game itself is the same as 1.1.0, and both versions play together

## 1.1.0

- Games over the internet use only one server, run by HARDWARIO in Frankfurt. No other company's servers take part any more, and the setting for another relay is gone
- **Both players need this version to play over the internet.** Version 1.0.1 and older only know the old servers. On a local network, all versions play together
- You see which of the friends you have played with are online or playing
- The network settings lead to a page that says who learns what about you
- The licences of all libraries inside the game come with it, in the file `LIBRARIES.txt`
- The Windows installer has the picture and the icon of the game, and its letters are sharp on screens with small dots

*Versions 1.0.0 and 1.0.1 are no longer offered. Please install the newest one.*

## 1.0.1

- The clocks tick evenly. In quiet moments a second could look longer or shorter than it was, and the digits moved from side to side
- No time is lost while a dramatic scene is playing. The next player's clock starts when it is over, also against the computer and over a network
- In the last ten seconds, the time stays as large as before
- Smoother and easier on the battery: a picture is ready in about 30 % less time and takes about a third of the processor time. While the players think, the game needs a third of what it did
- Pictures in the chat, gold buttons, choices and switches react to the pointer. A frame shows when the keyboard is on them
- The names of the players begin at the same line as the button above them
- Linux Mint shows the icon of the game in its menu right after the installation, not only after the next login
- The Windows installer speaks Czech completely. Some of its texts were empty

## 1.0.0

The first version.

- Complete chess rules, with Chess960, clocks, premoves, draw offers and taking back moves
- Two players at one computer, with a board that turns to whoever is to move
- Games against people on the same network, and over the internet with an invitation. No account and no game server
- Ten levels of computer opponents, from one that knows little more than the rules up to Stockfish
- 2D and 3D, and captures played by four characters
- Calm background music that the game makes up as it plays, and pieces that sound like wood. Each has its own switch and volume
- Saved games with times, comments, variations and arrows, as `.pawntale` or PGN
- Analysis, review of mistakes, position editor and a library of games
- Child profile: phrases and emoji instead of free chat
- English and Czech, screen readers, larger texts and calmer pictures
- Everything works with the keyboard alone, and a button on every screen shows the shortcuts
