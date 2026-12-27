# Privacy

**In short:** Pawntale has no accounts, no ads and no tracking. Your games stay on your computer. When you play over the internet, a server helps the two computers find each other. It sees your internet address, but it cannot read your moves or messages, and we keep no record of who plays.

## Who is responsible

HARDWARIO a.s., U Jezu 525/4, Liberec IV-Perštýn, 460 01 Liberec, Czech Republic, company number (IČO) 04998511. We publish Pawntale and run this website and the server for games over the internet. Players and authorities can write to us in English or Czech at [ask@hardwario.com](mailto:ask@hardwario.com). What happens with such messages is in [our general privacy notice](https://www.hardwario.com/legal/privacy/).

## What stays on your computer

Your settings and names, your games, the players you remember or block, and a secret key by which your friends' computers recognise yours. The chat is saved with a game only if you choose so.

We receive none of this, and the game sends us no statistics and no error reports. To delete it all, delete the folder of the game:

- Windows: `%APPDATA%\Pawntale`
- macOS: `Library/Application Support/Pawntale` in your home folder
- Linux: `.local/share/pawntale` in your home folder

If you play against the computer or with somebody at the same computer, nothing leaves your computer.

## On your local network

When you open "Someone nearby" or "A friend far away", players on the same network see your name and whether you are playing. Their computers also learn the public key of your game and your address on this network. You can switch this off in the settings with "Let players on my network find me". None of it goes to the internet.

## Over the internet

The game connects to the internet when you invite somebody or accept an invitation. If you have played over a network before, it also connects when you open "Someone nearby" or "A friend far away", so that these players can invite you. While you see the list of these friends, your game asks theirs whether they are online, and theirs can ask yours. Friends who connect directly learn each other's internet address in this way, too, unless it is hidden. The game connects right after the start only if you switch that on.

| Who | What they learn | What for |
|---|---|---|
| The other player | Your name, your moves and messages, whether you use the child profile, the public key of your game, and your internet address. **The address stays hidden** if you use the child profile or "Hide my internet address from other players" | To play with you |
| Our server `relay.pawntale.org`, which we rent from DigitalOcean in Frankfurt, Germany | Your internet address, the public key of your game, the keys of the players you connect with, when, and how much data goes through the server | It helps the two computers find each other, and passes on the encrypted data if there is no direct way |

The game uses no other server. You do not have to give us these data, but no game over the internet works without them.

The server is free of charge and comes without a guarantee. It is only for games of Pawntale, and we can block anybody who misuses it.

The public key is a long random number. It does not contain your name, but it stays the same from game to game.

Nobody except the two players can read the moves and messages. They are encrypted all the way from one computer to the other.

**Versions up to 1.0.1** did not use our server yet, but the public servers of number 0, who make the network library iroh. Their information is at [iroh.computer/legal](https://www.iroh.computer/legal). Please install the newest version.

## How long we keep it

Our server knows the data above only while you are connected, and does not write it down. The server's firewall notes attempts to connect that it has refused, with their internet address. We delete these notes after 14 days.

## Companies that help us

DigitalOcean provides the server, and Cloudflare delivers this website. Both work for us under a contract. They are American companies, so some data can get to the United States. Both take part in the EU-US Data Privacy Framework, which the European Commission recognises as sufficient protection. If that ends, the standard contractual clauses of the European Commission apply instead.

## Children

With the child profile there is no free chat, only ready-made phrases and pictures, and other players never see the child's internet address. Our server sees it, as described above, because no connection works without it. Pawntale does not connect anybody with strangers over the internet: a game needs an invitation, or a player from an earlier game.

## This website

It sets no cookies, does not follow you and loads nothing from others. Cloudflare delivers it for us and learns your internet address, as the server of every website does ([their privacy policy](https://www.cloudflare.com/privacypolicy/)). The downloads come from GitHub ([their privacy statement](https://docs.github.com/en/site-policy/privacy-policies/github-general-privacy-statement)).

## Your rights

We use the internet address and the key because of our legitimate interest in making the connection that you asked for and in protecting the server (Article 6(1)(f) GDPR). You can ask us what we know about you, and ask us to correct, delete or restrict it. As we keep no record of players, we will usually find nothing. You can also complain to the Czech Office for Personal Data Protection ([uoou.gov.cz](https://uoou.gov.cz/)) or to the authority in your country.

**You can object to this use of your data at any time,** for reasons that have to do with your situation. Just write to us.

*Valid from 27 December 2026. If something changes, we change this page. Its history is public in the source code of Pawntale.*
