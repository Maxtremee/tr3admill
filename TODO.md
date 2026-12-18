# TODO

What every backend has to do is small. The app only
depends on the bridge's line protocol, so a helper process that speaks the same lines drops in
without touching the protocol or UI code:

- stdout: `state <text>`, `seen <name> (<signal> dBm, <type>)`, `rx <hex>`
- stdin: `tx <hex>`
- an empty device name means scan only: print what is advertising for a few seconds, then exit
- exit when the link drops or stdin closes; `treadmill.py` starts it again

FitShow serial service and characteristics (service, write, notify): `fff0 fff2 fff1`, or
`ffe0 ffe1 ffe4`.

## 1. Native Linux support

- [ ] Test `bridge.py` with Bleak on Linux using BlueZ over D-Bus.
- [ ] Tell WSL and native Linux apart (for example `/proc/version` mentions Microsoft under WSL) and
      keep the Windows bridge for WSL.
- [ ] Update the README's Requirements and Setup once it works.

<!-- Linux notes:
     - Needs BlueZ running and the user allowed to use it (usually automatic on desktop distros).
     - Under Wayland, QDialog placement and raise_() behave differently from X11; check the
       Settings dialog opens where it can be seen.
-->

## 2. Poll T3 Code threads across linked machines

`t3status.py` currently reads only local projects. T3's built-in tools confirmed that both
the Mac and a linked WSL machine had active threads. In T3 v0.1.16, `t3 environment list --json`
lists linked machines, but `t3 thread list` rejects `--environment-id`. The local `/mcp` endpoint
rejected a five-minute `orchestration:read` CLI session with HTTP 401 (`invalid_mcp_credential`).

- [ ] Verify [read-only MCP OAuth](https://t3.codes/docs/outside-agents) from Tr3admill.
- [ ] Fetch all pages of `t3_thread_list` across all projects locally and on each linked
      environment. Count each thread once per environment and label attention items by machine.
- [ ] Test that a remote thread waiting for input selects slow even when local threads are busy.
      Keep excluding settled, snoozed and child threads on every machine.
- [ ] Show when a machine is unreachable or authorization expires. Test that missing data
      alone cannot trigger a speed increase and that polling recovers when access returns.
