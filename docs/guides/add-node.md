# Add a node

A **node** is a machine that runs a torrent client and the nxtTorrent **agent** next to it. The agent connects out to
the master; it never opens a port, and it only talks to the client on the same machine.

1. [Before you start](#1-before-you-start)
2. [Prepare the torrent client](#2-prepare-the-torrent-client)
3. [Install on Linux with one command](#3-install-on-linux-with-one-command) (recommended)
4. [Other ways to install](#4-other-ways-to-install): by hand, Docker, Windows
5. [After the installation](#5-after-the-installation)
6. [Troubleshooting](#6-troubleshooting)
7. [Remove or reinstall a node](#7-remove-or-reinstall-a-node)

Commands below are run **as root** on the node unless stated otherwise. The agent's own messages are in French; the
ones you are likely to meet are quoted in [Troubleshooting](#6-troubleshooting).

> The Linux installations (one command and by hand), pairing again and removal were replayed on a fresh Ubuntu 24.04 system
> with systemd (amd64) and a real Transmission 4.0.5. The Docker and Windows steps, arm64 and the other clients were not
> replayed while writing this guide.

## 1. Before you start

- **Master address.** The node must reach the master on its agents' port, **7443/TCP** by default. The name or IP the
  node uses must be one of the master's `MASTER_SANS` (`--san`), for example
  `MASTER_SANS=master.example.org,192.0.2.10`. Restart the master after changing it. This port cannot go through an
  HTTP reverse proxy (see [Behind a reverse proxy](../../README.md#behind-a-reverse-proxy)).
- **System.** Linux with systemd (amd64 or arm64), Docker (amd64 or arm64), or Windows amd64. The Linux binaries are
  static: nothing else to install.
- **Same version.** Take the agent from the same release as your master.

## 2. Prepare the torrent client

The client's web interface (its API) must answer **on the node itself**, at `127.0.0.1`. It does not need to be
reachable from the network. Note its address, user, password and download folder: the installation asks for them.

| Client | `--client` | Default address | Account | What to check |
|---|---|---|---|---|
| qBittorrent | `qbittorrent` | `http://127.0.0.1:8080` | user (default `admin`) and password | Web UI enabled. Recent versions print a temporary password at each start until you set one. |
| Transmission | `transmission` | `http://127.0.0.1:9091` | optional user and password | RPC enabled (`rpc-enabled`), `127.0.0.1` allowed by the RPC whitelist. |
| Deluge 2.x | `deluge` | `http://127.0.0.1:8112` | password only (the **web** password) | `deluge-web` running and able to reach the daemon. Deluge 1.x is not supported. |
| ruTorrent / rTorrent | `rutorrent` | `http://127.0.0.1:8080` | optional HTTP user and password | Plugins `httprpc` and `diskspace` enabled. If ruTorrent lives under a path, include it (`http://127.0.0.1:8080/rutorrent`). Deleting files with a torrent is not supported. |

Versions tested against real clients: qBittorrent 5.3.0, Transmission 4.1.4, Deluge 2.2.0, ruTorrent/rTorrent 0.16.25.

Check from the node that the interface answers (any HTTP status will do):

```bash
curl -si http://127.0.0.1:8080 | head -n 1
```

**Download folder.** Every path the master sends is relative to this folder. The agent only needs to *read* it: the
client does the writing. If the folder is not readable by everyone, give the agent the client's group after the
installation:

```bash
systemctl edit nxt-agent        # add:  [Service]
                                #       SupplementaryGroups=<torrent client's group>
systemctl restart nxt-agent
```

Cross-seeding with hard links is the exception: the agent must then be able to write there, as the same user as the
client.

## 3. Install on Linux with one command

### a. Bring the agent to the node

The script needs the agent's binary. Pick one:

**Copy it yourself** (works when the node cannot reach the Internet). On a machine that can, download the agent for the
node's architecture (`uname -m`: `x86_64` is `amd64`, `aarch64` is `arm64`) and the checksums from the
[release page](https://github.com/next-vertices/nxtTorrent/releases), then:

```bash
sha256sum -c SHA256SUMS --ignore-missing                    # must say: OK
scp nxt-agent-linux-amd64 root@node:/tmp/nxt-agent
ssh root@node 'chmod +x /tmp/nxt-agent'
```

You can also keep the files on your master or any server of your network and fetch them from the node; check the
checksum after downloading. The script finds the binary at `/tmp/nxt-agent` or in the current folder (`./nxt-agent`).

**Or let the script download it.** Set these on the master (an `https` address is required), then restart it:

```bash
MASTER_AGENT_BINARY_URL=https://files.example.org/nxt/nxt-agent-linux-{arch}
MASTER_AGENT_BINARY_SHA256=amd64=<sha256>,arm64=<sha256>
```

`sh deploy/release/master-env.sh SHA256SUMS <base URL>` writes both lines for you. Update them when you update the
master.

### b. Generate the command

In the web interface, open **Pairing** and choose **Install on a Linux server**:

| Field | Example |
|---|---|
| Node name (optional) | `Seedbox 2` |
| Labels (optional) | `ssd`, `vpn-ch`: they decide which torrents the node may receive, and only you set them |
| Master address, as seen from the server | `master.example.org:7443` |
| Torrent client, its address and user | as noted in step 2 |
| Download folder | `/srv/downloads` (absolute path) |

Click **Generate the installation command**.

### c. Run it on the node

Paste the command in a terminal on the node. It starts with `sudo`; on a system without `sudo` where you are already
root (some containers), remove that first word.

The script asks for the client's password (it never goes through the master), then:

- creates the unprivileged account `nxt-agent`;
- installs the binary in `/usr/local/bin/nxt-agent`;
- writes `/etc/nxt/agent.env` (readable by root only);
- installs and starts the hardened service `nxt-agent`;
- enables updates from the web interface;
- pairs the node with the code contained in the command.

The code works **once** and expires after **15 minutes**. The command contains it: do not share it.

## 4. Other ways to install

### By hand (Linux)

In the web interface, **Pairing** then **Code only (manual installation)**, or on the master:

```bash
sudo -u nxt-master nxt-master --data-dir /var/lib/nxt-master pair-code --label ssd
```

On the node, with a copy of this repository's [deploy/systemd](../../deploy/systemd/) folder and the binary renamed to
`agent` in a folder `bin`:

```bash
sh deploy/systemd/install.sh --bin-dir bin agent
runuser -u nxt-agent -- nxt-agent --data-dir /var/lib/nxt-agent pair master.example.org:7443 CODE-XXXX...
nano /etc/nxt/agent.env                 # AGENT_ROOT, AGENT_CLIENT, AGENT_CLIENT_URL, AGENT_CLIENT_USER, AGENT_CLIENT_PASSWORD
systemctl enable --now nxt-agent
nxt-agent self-update enable            # optional: updates from the web interface
```

### Docker

The agent shares the network of the client's container, so that `127.0.0.1` means the client. Start from
[deploy/docker/compose.example.yml](../../deploy/docker/compose.example.yml) and keep its `agent` service (add the
`qbittorrent` one, or point `network_mode` at your own client's container). If the master runs elsewhere:

```bash
docker compose run --rm --no-deps agent pair master.example.org:7443 CODE-XXXX...
docker compose up -d agent
```

Set `AGENT_HOSTNAME` (or `pair --hostname`) to give the node a readable name. Keep the `/data` volume: it holds the
node's identity. Docker nodes are updated by pulling the new image.

### Windows

qBittorrent, Transmission and Deluge are supported. In an **Administrator** PowerShell:

```powershell
.\agent.exe --data-dir C:\nxt\agent pair master.example.org:7443 CODE-XXXX...
$env:AGENT_CLIENT_PASSWORD = "..."
.\agent.exe --data-dir C:\nxt\agent service install --root D:\Downloads --client qbittorrent
.\agent.exe --data-dir C:\nxt\agent service start
```

The service runs as `SYSTEM`, which must be able to read the download folder. Logs are in `agent.log` in the data
folder. Windows nodes are updated by hand: stop the service, replace `agent.exe`, start it again.

## 5. After the installation

- The node appears in **Nodes** within a few seconds, as **online**, with its free disk space and agent version.
- Open its sheet to change its name, labels or location.
- **Updates (Linux):** the one-command installation enables them. Otherwise run `nxt-agent self-update enable` on the
  node. Nothing is installed until an administrator clicks the update button.
- Add a test torrent that requires one of the node's labels and check that it starts.

Useful commands on the node:

```bash
systemctl status nxt-agent
journalctl -u nxt-agent -n 100 --no-pager
nxt-agent --version
```

## 6. Troubleshooting

| What you see | Cause and fix |
|---|---|
| `connexion/vérification TLS impossible: transport error` | The agent cannot set up a verified connection: port 7443 is unreachable, the address used by the node is not in the master's `MASTER_SANS` (add it, restart the master), or the code comes from another master. Then generate a new code. |
| `appairage refusé par le master` | The code is expired or already used: generate a new one. |
| `code d'appairage invalide` | The code is incomplete or mistyped: copy it whole. |
| `ce nœud est déjà appairé` | The node already has an identity (the one-command script then changes nothing): see [Remove or reinstall](#7-remove-or-reinstall-a-node). |
| `Erreur : appairage impossible` | Last line of the one-command script when pairing fails: the reason is on the `Error:` line above it. |
| `aucun binaire d'agent` | The script found no binary: copy it to `/tmp/nxt-agent` and make it executable. |
| `empreinte SHA-256 incorrecte` | The downloaded file does not match the master's checksum: fix `MASTER_AGENT_BINARY_URL` / `_SHA256`. |
| `ce binaire ne s'exécute pas` | Wrong architecture: compare with `uname -m`. |
| Node online but without a client version or torrents; the node's journal shows `client torrent indisponible` | The agent cannot talk to the client: wrong address, user or password in `/etc/nxt/agent.env`, or the client is stopped. Fix, then `systemctl restart nxt-agent`. |
| Service fails with `status=226/NAMESPACE` | The system cannot apply the unit's sandboxing, typically inside a container. On Proxmox, check that the container's *nesting* feature is enabled. |
| `self-update enable`: `doit appartenir à root` | The named folder must belong to root and be writable by root only: `chown root:root <folder> && chmod go-w <folder>`. In an LXC container whose files show another owner (`ls -ln`), fix the container's ID mapping on the host; do not run `chown -R`. |
| Update stays "in progress" | After 30 seconds without data the agent retries, three times. Read `journalctl -u nxt-agent` on the node and the master's log. You can always install by hand: copy the new binary, `install -m 0755 nxt-agent /usr/local/bin/nxt-agent && systemctl restart nxt-agent`. |
| Node stays offline after a long shutdown | The node's certificate lasts 14 days and is renewed while the agent is connected. If it expired in the meantime, pair the node again (below). |

## 7. Remove or reinstall a node

**Remove.** In **Nodes**, open the node's sheet and click **Revoke**. Its tunnel is closed and it can no longer
connect. The torrent client and its files are not touched. Then, on the node:

```bash
nxt-agent self-update disable
systemctl disable --now nxt-agent
rm /etc/systemd/system/nxt-agent.service /usr/local/bin/nxt-agent
rm -r /etc/nxt/agent.env /var/lib/nxt-agent
rm -rf /etc/systemd/system/nxt-agent.service.d /var/lib/nxt-agent-update
systemctl daemon-reload
userdel nxt-agent
```

**Pair again** (expired certificate, lost identity, moved to another master). Generate a code, then on the node:

```bash
systemctl stop nxt-agent
runuser -u nxt-agent -- nxt-agent --data-dir /var/lib/nxt-agent pair --force master.example.org:7443 CODE-XXXX...
systemctl start nxt-agent
```

The node receives a **new identity**: revoke the old entry in **Nodes**, and set the name and labels of the new one
(add `--label` to `pair-code` for the labels).

To run the one-command script again on a machine that was already paired, remove its identity first:

```bash
systemctl stop nxt-agent
rm -r /var/lib/nxt-agent
```
