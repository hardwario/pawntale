# Relay

This is the only server that Pawntale uses. Everybody who plays over the internet is connected to the relay at `relay.pawntale.org`, so two players find each other there. Usually their computers then connect directly. The relay passes on the data if a network blocks the direct way or if a player hides their address, as children always do. It cannot read what it passes on. A game needs about 20 KB.

It is the program [iroh-relay](https://github.com/n0-computer/iroh) without changes, on a small server of HARDWARIO in Frankfurt. There is no other server that could help out: **while it is down, nobody can start a game over the internet.** Games on a local network do not need it.

| File | Contents |
|---|---|
| `relay.toml` | The settings of the relay |
| `pawntale-relay.service` | Starts it with the system, with hardly any rights |
| `pawntale-check.service`, `pawntale-check.timer` | Tell [healthchecks.io](https://healthchecks.io) every minute that the relay works |
| `journal.conf` | The log of the server goes back 14 days at most |
| `setup.sh` | Installs all of it on a server, together with the program |

## Setting up a server

Needed: Debian 13 on an Intel or AMD processor, 1 processor and 2 GB of memory. `relay.pawntale.org` has to lead to it in DNS (A and AAAA). In Cloudflare, the records must be "DNS only", because the proxy blocks UDP.

```
ufw allow 22/tcp      # SSH
ufw allow 80/tcp      # does this network let us out to the internet?
ufw allow 443/tcp     # the relay and its certificate
ufw allow 7842/udp    # tells players their public address
ufw enable
relay/setup.sh root@relay.pawntale.org <email address for the certificate>
```

The certificate comes from Let's Encrypt. The relay renews it by itself.

**So that somebody hears when it is down,** add a check at healthchecks.io with a period of 1 minute and a grace time of 5 minutes. Save its address on the server and run `relay/setup.sh` again:

```
install -m 600 /dev/stdin /etc/pawntale-check <<< 'ADDRESS=https://hc-ping.com/...'
```

The server reports there only if the relay answers and its certificate is good for at least ten more days. When the reports stop, healthchecks.io sends an email. It learns nothing about players.

**After an update of iroh in the game,** change the version and the checksum in `setup.sh` and run it again. Games go on, because the players connect again by themselves.

## Looking after it

```
systemctl status pawntale-relay
journalctl -u pawntale-relay
journalctl -u pawntale-check         # empty if all is well
curl -s localhost:9090/metrics      # on the server only
```

The log contains no addresses of players, and nothing about their games is stored.

`cargo test -p pawntale-net internet -- --ignored` plays real games through this relay.
