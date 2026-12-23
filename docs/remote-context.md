# Remote context

An agent's task that runs on another machine, such as Warpcore's tasks on a home server, can ask this device for the workspace context its request needs. It's off until you turn it on. When it's on, it's narrow:

| Limit | How |
| --- | --- |
| Read only | One method, `POST /v1/context {"request": "…"}`. The router picks the skills; the answer carries their files. Nothing names a file, lists the workspace, or writes. |
| Tailscale only | It listens on this device's Tailscale address, never `0.0.0.0` or the LAN, and drops any peer you didn't allow before reading a byte. |
| Token | `Authorization: Bearer <token>`, at least 32 characters, compared in constant time. |
| Work stays here | Files with another persona (`persona: work`), files marked `remote: false`, and folders you exclude never leave. The answer counts what it held back and never names it. |
| Locked | While the service is locked, the answer is `423` with nothing in it. |

Each answer holds at most 12 files and 240,000 bytes. Code: `crates/sy-service/src/remote.rs`.

## Turn it on

1. **Make a token** and save it in the data folder as `remote-context.token`, readable only by you. Use the same token on the asking side (Warpcore: `SY_REMOTE_TOKEN` in `deploy/.env`).

   ```bash
   openssl rand -hex 32 > "<data folder>/remote-context.token"
   ```

   The data folder is `%LOCALAPPDATA%\snds\sy\data` on Windows, `~/Library/Application Support/design.snds.sy` on a Mac, and `~/.local/share/sy` on Linux.

2. **Add three settings** to `settings.json` in the same folder:

   ```json
   {
     "remote_context_listen": "<this device's Tailscale IP>:7414",
     "remote_context_allow": "<the asking device's Tailscale IP>",
     "remote_context_exclude": "07-projects/<work project>, 08-knowledge/<work folder>"
   }
   ```

   `tailscale ip -4` prints a device's address. Anything that isn't a Tailscale address (100.64.0.0/10, fd7a:115c:a1e0::/48) is refused, and the listener stays off.

3. **Add the ACL line** in the Tailscale admin console (Access controls), so only the asking device reaches the port:

   ```json
   {"action": "accept", "src": ["<asking device>"], "dst": ["<this device>:7414"]}
   ```

   If your policy still has the default allow-all rule, this line alone doesn't narrow anything. The service's own allow list does that either way.

4. **Restart the service.** Its log says `remote context on <address>`, or why it stayed off. If Tailscale isn't up yet, it tries again every 30 seconds.

Warpcore's Linear mirror can use the same listener: add `"remote_linear": "on"` and restart. It then also answers `POST /v1/linear/<call>` ([linear-app-token.md](stage-l/linear-app-token.md#the-mirror-route-l812)).

Warpcore's import can read your agent apps' chats (Claude Code and Codex) through it too: add `"remote_transcripts": "on"` and restart. It then also answers `POST /v1/transcripts/list` and `POST /v1/transcripts/read`. Only a session whose folder is a git repository the access policy classes `personal` is listed or read; an employer repository, a folder that isn't a repository, or no policy finds nothing. Only the words leave: what you typed and what the agent answered, never tool calls or their output.

Warpcore's phone app shows your workspace through it with no setting (tray design G13): `POST /v1/glance` answers its state in words and counts, such as "9 checks need a fix" or "1 harness has 4 changes to choose from", what was handled today, and your devices' names. Each item counts the group its page shows, and has the `sy-app://` link that opens that page on a computer with Synapse. Never a title, a file name or a path. Locked, it says only that.

To turn it off, remove `remote_context_listen` and restart. To revoke the token, replace the file and the asking side's copy.
