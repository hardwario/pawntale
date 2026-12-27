# Pawntale network protocol, version 1

This document describes how two copies of Pawntale find each other, play and talk. It has everything that you need to write another program that can play with Pawntale. The code is in `crates/pawntale-net`.

There is no server in the middle and there are no accounts. Two programs talk directly to each other over [iroh](https://www.iroh.computer), which encrypts everything.

## Who a player is

Each player has an ed25519 key. The public half (32 bytes) is the *peer id*. iroh proves that the other side really has the key, so nobody can pretend to be somebody else. Names are only for people. They are not checked and do not have to be unique.

## Two ways to connect

| | Local network | Internet |
|---|---|---|
| How players find each other | mDNS, service name `pawntale` | The peer id from an invitation or from an earlier game |
| Server | None | The relay `https://relay.pawntale.org` helps to connect, and carries the encrypted data if there is no direct way |
| iroh settings | No relay, no lookup server | Only this relay, no lookup server. The address of a player is the peer id and this relay |
| Who may call | Everybody, while we are visible | Remembered players, or somebody with a valid invitation |

A program uses the same key for both. The address of a computer stays hidden on the internet if its program uses only the relay. Pawntale always does this for a child profile, and for others if they want it. It is enough if one side does it to hide that side's address.

**The sign on the local network.** The user data of the mDNS record is one digit and then the name in UTF-8. `0` means free, `1` means busy. Example: `0Ema`. The whole sign has 245 bytes at most.

## Invitations

An invitation is a text such as `pawntale:04TJ…` with 72 letters after the colon. It means 45 bytes in base32:

| Bytes | Meaning |
|---|---|
| 1 | Format, now always 1 |
| 32 | Peer id of the player who invites |
| 10 | Random secret |
| 2 | CRC-16/CCITT of the 43 bytes before it (polynomial 1021, start FFFF, highest byte first) |

The letters are `0123456789ABCDEFGHJKMNPQRSTVWXYZ`, which is the alphabet of Crockford. When reading, small and capital letters mean the same, `O` means `0`, and `I` and `L` mean `1`. Spaces, line breaks and hyphens do not matter.

An invitation works once. It is used up as soon as somebody calls with the right secret, also if they decline afterwards.

## Connection and messages

- The ALPN is `pawntale/1`. The number changes only if programs cannot understand each other any more.
- The side that dials opens one bidirectional stream and sends the first message. Everything goes through this stream.
- A message is its length (4 bytes, highest byte first) and then that many bytes of JSON. The limit is 65 536 bytes. A longer message must be refused before reading it.
- Each message is an object with the type in `t`. Messages with an unknown type and unknown fields are ignored. In this way newer programs can say more.
- A connection counts as lost after 12 seconds of silence. iroh sends a sign of life every 5 seconds.
- More than 200 messages at once, or 50 per second for a longer time, break the rules.

Text from the other side is never trusted. Names have 40 characters at most and chat messages 500. Control characters and characters that change the direction of writing are removed.

**The last word.** Whoever ends the meeting sends `bye` or `refuse`, closes their half of the stream and waits up to 2 seconds. The other side then closes the connection. If a connection ends without a last word, it is lost and comes back (see below).

## Greeting

The side that dials says `hello`:

```json
{"t":"hello","v":2,"name":"Ema","child":false,"want":{"call":{"terms":{"inviter":"white","fen":"rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1","chess960":false,"base_ms":300000,"increment_ms":3000,"delay_ms":0}}}}
```

| Field | Meaning |
|---|---|
| `v` | Protocol version, for additions that older programs can ignore |
| `child` | The player has a child profile: only phrases and emoji in the chat |
| `want` | `{"call":{"terms":…}}` invites to a game. `{"join":{"secret":"…"}}` answers an invitation, with its secret in the same base32. `{"resume":{"meeting":"…"}}` continues after a lost connection. `"look"` only asks whether the player is there (see below) |

The terms are what the inviting player proposes:

| Field | Meaning |
|---|---|
| `inviter` | `white` or `black`. If the colour is random, the inviting program decides before it sends this |
| `fen` | The start position. The game must not be over there |
| `chess960` | Castling follows the rules of Chess960 |
| `base_ms` | Time for the whole game, from 1 ms to 30 days. Missing means no time limit |
| `increment_ms` | Added after each move |
| `delay_ms` | The clock waits this long in each move. Only one of the two can be there |

The answer is one of these:

| Message | Meaning |
|---|---|
| `{"t":"welcome","v":2,"name":"Jonas","child":false,"meeting":"8c1f…"}` | Go on. `meeting` is a random name that is needed to resume. After `join` there is also `terms` |
| `{"t":"refuse","why":"busy"}` | No |

| `why` | Meaning |
|---|---|
| `busy` | There is another game or call. Only one is possible at a time |
| `declined` | The player said no. Blocked players get this answer, too |
| `no_answer` | The player did not answer within 2 minutes |
| `not_invited` | Not a remembered player, or the secret is not valid (any more) |
| `gone` | The meeting to resume does not exist any more |
| `terms` | The start position or the time control cannot be played |
| `rules` | The other side broke the rules of this document |

Now the invited player decides. After `call` this is the side that was called, after `join` the side that called. The invited side sends `{"t":"accept"}` or `{"t":"refuse","why":"declined"}`. The other side can send `bye` while it waits. With `accept` the first game begins on both sides.

**Is a friend there?** After `hello` with `"want":"look"`, the other side answers `{"t":"here","busy":false}` and the connection ends. Their player does not notice it. `busy` means that there is a game or a call. Only those who may call get this answer, all others a `refuse`. Pawntale asks remembered players in this way while its player sees them in a list, about every 10 seconds. This came with `v` 2. Programs with `v` 1 close the connection without an answer.

If two players call each other at the same moment, the call from the smaller peer id (compared byte by byte) goes on. The other one is dropped.

## The game

Both programs keep the whole game and check everything with the rules of chess. **If the other side sends something that is not allowed, answer with `refuse` and `rules` and end the meeting.** This is never a matter of bad luck: the rules below make sure that two correct programs always agree, also if messages cross on the way.

Three numbers are important:

- `len` is the number of half-moves on the sender's board before the message.
- `round` starts at 1. It goes up by one with each takeback and with each new game. A message from a lower round is ignored, because its sender did not know yet that the position had changed. A higher round breaks the rules.
- `number` counts the questions of each side during the whole meeting, starting at 1.

| Message | Fields besides `t` and `round` | Meaning |
|---|---|---|
| `move` | `len`, `uci`, `thought_ms`, `left_ms`, `offer` | A move in UCI notation, such as `e7e8q`. Castling is the king's move (`e1g1`), in Chess960 the king takes the own rook (`e1h1`) |
| `end` | `len`, `how` | The sender ends the game |
| `offer_draw` | `len` | A draw offer while the other side is on move |
| `decline_draw` | `len` | No |
| `ask` | `len`, `number`, `what` | `take_back` or `rematch` |
| `answer` | `number`, `yes` | The answer to the question with this number |

### Endings

| `how` | Meaning | Allowed if |
|---|---|---|
| `resign` | The sender gives up | Always |
| `time` | The sender's time is up | There is a time limit, the sender is on move, and it is not the first move of the game |
| `your_time` | The receiver's time is up, but their program does not say so | The receiver is on move and their time was up at least 10 seconds ago, or 18 seconds after a capture. The receiver refuses it only if their own clock says that there was time left |
| `agree` | The sender accepts the draw offer | The offer is open and the sender is on move |
| `claim_draw` | Threefold repetition or 50 moves | The position after `len` half-moves allows it. Both players may claim |

Checkmate, stalemate, too few pieces to win, the fifth repetition and 75 moves end the game by themselves. Nobody sends anything.

If the time is up, but the other player could never give checkmate with the pieces that are left, it is a draw.

**When endings cross**, both sides use the same rule. Each ending has a rank: first `len`, and for the same `len` the player on move goes first. The smaller rank counts. A move that ends the game is an ending by the player on move, with the `len` of that move.

| What crosses | What counts |
|---|---|
| White resigns while Black, on move, gives checkmate | Checkmate |
| Both resign | The resignation of the player on move |
| One accepts a draw while the other one, who offered it, resigns | The draw |
| One resigns while the other one, on move, makes a normal move | The resignation. The move still belongs to the game |

Examples: `{"t":"move","round":1,"len":0,"uci":"e2e4","thought_ms":1200,"left_ms":300000,"offer":false}` and `{"t":"end","round":1,"len":1,"how":"resign"}`.

So after an ending from the player who was not on move, one more move can arrive. It must be accepted.

### Draw offers

An offer is open only while the other side is on move. A player who offers a draw during the own turn sends it together with the move (`"offer":true`). Any move by the other side means "no". Each player can offer once in each position. If both want to offer in the same position, the player on move answers the arriving offer with `agree`.

### Takebacks and rematches

A takeback goes back until the asking player is on move again. That is one half-move if the other side is on move, and two if the asking player is. It is also possible after the end of a game, which then goes on.

- Whoever asks for a takeback cannot move until the answer is there. A move by the other side means "no".
- A takeback request with a `len` that is too small is ignored, because the move on its way is the answer.
- After `yes` both sides go up one round. All offers and questions are gone. The clocks show what they showed after the last move that is left.
- A rematch can be asked for when the game is over. It has the same terms with swapped colours.

Example: `{"t":"ask","round":1,"len":4,"number":1,"what":"take_back"}` and `{"t":"answer","round":1,"number":1,"yes":true}`.

Only one question is open at a time. If two questions cross, a rematch goes before a takeback. If both ask for a takeback, the player on move goes first. The other question disappears on both sides without an answer. If both ask for a rematch, it begins at once, without an answer.

### Time

Each program measures the time of its own player, because only it knows when the player really saw the position. `thought_ms` is the time for this move, and `left_ms` is what the clock shows after it, with the increment. `left_ms` must be there if the game has a time limit, and only then.

The first move of a game is measured but costs nothing. The clocks stand still while the connection is lost.

After a capture, a program may show a scene before the time of the next player begins. It may last 8 seconds at most.

The other side checks whether the times are plausible: the thinking time may be at most 0.1 seconds more and at most 3 seconds less than what was seen from outside, or 11 seconds less after a capture, and the clock must fit the thinking time. Times that do not fit are not refused. Pawntale only marks them for the player.

## Chat

| Message | Meaning |
|---|---|
| `{"t":"chat","say":{"text":"Good luck!"}}` | Free text |
| `{"t":"chat","say":{"phrase":3}}` | A ready-made phrase. Each program shows it in the language of its player |
| `{"t":"chat","say":{"emoji":1}}` | An emoji |

If one of the two players has a child profile, free text is not sent, and it is ignored if it arrives. A program sends at most 5 messages at once and then one per second. The receiver ignores what is much more than that.

## After a lost connection

The game stays on both sides. The side that dialled first dials again, with growing pauses (0.5, 1, 2, 4, 8, then always 15 seconds), and says `hello` with `resume`. The other side waits. It checks the peer id and the name of the meeting and answers with `welcome`, or with `refuse` and `gone`.

Then both sides send what they know, before anything else:

```json
{"t":"sync","game":1,"round":2,"moves":"e2e4 e7e5 g1f3","thought_ms":1200,"left_ms":299000,"end":[3,"resign"],"offer":false,"answered":1,"ask":[2,"rematch"]}
```

| Field | Meaning |
|---|---|
| `game` | 1 for the first game of the meeting, 2 for the first rematch, and so on |
| `round` | As above |
| `moves` | All moves of this game in UCI notation, with spaces between them |
| `thought_ms`, `left_ms` | They belong to the last move |
| `end` | How the sender ended the game, and with which `len`. Missing if they did not |
| `offer` | The sender has an open draw offer |
| `answered` | The sender has settled all questions of the receiver up to this number |
| `ask` | The open question of the sender: its number and what it is |

The receiver takes over what it does not know yet:

1. If the other state has a lower `round`, ignore it. The other side learns the news from ours.
2. If it is one round higher, our open question was answered with "yes". Take the moves back, or begin the rematch. Without such a question it breaks the rules.
3. If our open question has a number up to `answered`, it was answered with "no".
4. Now one list of moves must be the beginning of the other one, and the longer one can have only one move more. If it is their move, play it.
5. Treat `offer`, `end` and `ask` as if the messages had just arrived. What is known already changes nothing.

After this the game goes on as usual. Chat messages from the time without a connection are not repeated.

## Leaving

`{"t":"bye"}` ends the meeting. Whoever leaves a running game loses it.
