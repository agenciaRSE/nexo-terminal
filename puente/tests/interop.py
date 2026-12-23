"""Check that this edition and the reference one share a mailbox.

    python -I puente/tests/interop.py target/debug/puente.exe C:/dev/agent-bridge
"""
import json
import os
from pathlib import Path
import subprocess as sp
import sys
import tempfile
import time

EXE, REFERENCE = (str(Path(p).resolve()) for p in sys.argv[1:3])
CLEAN = {k: v for k, v in os.environ.items() if not k.startswith(("CLAUDE", "CODEX", "PUENTE", "AI_AGENT"))}
EDITIONS = {"rust": [EXE], "python": [sys.executable, "-I", "-X", "utf8", REFERENCE + "/bridge.py"]}


class Server:
    def __init__(self, edition, client, env):
        self.proc = sp.Popen([*EDITIONS[edition], "mcp", "--client", client], stdin=sp.PIPE, stdout=sp.PIPE, env=env)
        self.id = 0

    def post(self, method, params=None):
        self.id += 1
        line = json.dumps({"jsonrpc": "2.0", "id": self.id, "method": method, "params": params or {}})
        self.proc.stdin.write(line.encode() + b"\n")
        self.proc.stdin.flush()

    def read(self):
        return json.loads(self.proc.stdout.readline())

    def ask(self, method, params=None):
        self.post(method, params)
        return self.read()

    def tool(self, name, /, **args):
        answer = self.ask("tools/call", {"name": "puente_" + name, "arguments": args})["result"]
        return json.loads(answer["content"][0]["text"])

    def close(self):
        self.proc.stdin.close()
        return self.proc.wait(10)


def hook(edition, client, env, data, *extra):
    done = sp.run([*EDITIONS[edition], "hook", "--client", client, *extra], input=json.dumps(data).encode(),
                  capture_output=True, env=env, timeout=30)
    out = done.stdout.decode("ascii")
    return done.returncode, json.loads(out) if out else "", done.stderr.decode("utf-8")


def same(name, make):
    """Run the same request in both editions and compare the answers."""
    a, b = make("rust"), make("python")
    assert a == b, f"{name}\n  rust   {a}\n  python {b}"
    print("igual ", name)


def main(root):
    folder = root / "Proyecto Ñ & [2]" / "src"
    folder.mkdir(parents=True)
    (folder.parent / ".git").write_text("gitdir: x")
    env = CLEAN | {"PUENTE_HOME": str(root / "state")}
    for first, second in (("rust", "python"), ("python", "rust")):
        a, b = Server(first, "codex", env), Server(second, "kimi", env)
        here = {"cwd": str(folder)}
        me, you = a.tool("connect", name="uno " + first, **here), b.tool("connect", name="dos " + first, **here)
        assert me["project"] == you["project"], (me["project"], you["project"])
        assert me["id"] in [p["id"] for p in you["peers"]]
        # The other side is already waiting when the message arrives.
        b.post("tools/call", {"name": "puente_inbox", "arguments": {"handle": you["handle"], "timeout": 20}})
        time.sleep(0.3)
        sent = a.tool("send", handle=me["handle"], to="DOS " + first.upper(), text="¿Listo? 🚀\nSí")
        got = json.loads(b.read()["result"]["content"][0]["text"])["messages"][0]
        assert (got["id"], got["from"], got["text"]) == (sent["id"], me["id"], "¿Listo? 🚀\nSí")
        reply = b.tool("send", handle=you["handle"], reply_to=got["id"], text="Hecho")
        assert b.tool("ack", handle=you["handle"], ids=[got["id"]])["changed"] == 1
        assert a.tool("receipt", handle=me["handle"], id=sent["id"])["pending"] == 0
        assert a.tool("inbox", handle=me["handle"])["messages"][0]["id"] == reply["id"]
        a.tool("reserve", handle=me["handle"], resources=[r"SRC\Árbol.ts"])
        busy = b.tool("reserve", handle=you["handle"], resources=["src/árbol.ts"])["error"]
        assert (busy["code"], busy["owner"]) == ("BUSY", me["id"])
        assert b.tool("peers", handle=you["handle"])["claims"][0]["owner"] == me["id"]
        for server, user in ((a, me), (b, you)):
            server.tool("leave", handle=user["handle"])
            assert server.close() == 0
        print("bien   intercambio", first, "→", second)

    def protocol(edition):
        s = Server(edition, "agent", env)
        meta = {"_meta": {"io.modelcontextprotocol/protocolVersion": "2026-07-28"}}
        out = [s.ask("tools/list"), s.ask("tools/list", meta), s.ask("ping"), s.ask("nada"),
               s.ask("tools/call", {"name": "otra"}), s.ask("initialize", {"protocolVersion": "2025-06-18"}),
               s.ask("server/discover", meta), s.ask("ping", {"_meta": {"io.modelcontextprotocol/protocolVersion": "x"}}),
               s.tool("peers", handle="p_x"), s.tool("connect", cwd="relativa"), s.tool("connect", cwd="C:\\no existe"),
               s.tool("connect", sesion="x"), s.tool("inbox", handle="p_" + "a" * 32, limit=0),
               s.tool("ack", handle="p_" + "a" * 32, ids=["1"])]
        for raw in (b"{", b"[]", b'{"jsonrpc":"2.0","id":true,"method":"ping"}'):
            s.proc.stdin.write(raw + b"\n")
            s.proc.stdin.flush()
            out.append(s.read())
        s.close()
        for item in out:  # Only the instructions and the wording of errors may differ.
            for part in (item.get("result", {}), item.get("error", {})):
                part.pop("instructions", None)
            if "code" in item.get("error", {}) and isinstance(item["error"]["code"], str):
                item["error"].pop("message")
        return out
    same("protocolo", protocol)

    def turn(client, start, key, extra=lambda n: {}):
        def run(edition):
            state = env | {"PUENTE_HOME": str(root / f"hooks-{client}-{edition}")}
            other = Server("rust", "codex", state)
            sender = other.tool("connect", cwd=str(folder))
            cwd = {"cwd": str(folder), key: "conversación-1"}
            field = "hookEventName" if client == "agy" else "hook_event_name"
            out = [hook(edition, client, state, cwd | {field: start}),
                   hook(edition, client, state, cwd | {field: "Otro"}), hook(edition, client, state, {"x": 1}),
                   hook(edition, client, state | {"PUENTE_DISABLE_HOOKS": "1"}, cwd | {field: start}),
                   hook(edition, client, state, cwd | {field: start, "agent_id": "x"})]
            to = other.tool("peers", handle=sender["handle"])["peers"][0]
            other.tool("send", handle=sender["handle"], to=to["id"], text="aviso")
            events = (["PreInvocation", "PreInvocation", "Stop", "Stop"] if client == "agy" else
                      ["PostToolUse", "PostToolUse", "UserPromptSubmit", "SessionEnd"])
            for n, event in enumerate(events):
                out.append(hook(edition, client, state, cwd | {field: event} | extra(n)))
            active = other.tool("peers", handle=sender["handle"])["peers"]
            other.close()
            text = json.dumps([out, len(active)], ensure_ascii=False).replace(to["id"], "@yo")
            return __import__("re").sub(r"p_[\w-]{32}", "p_", text).replace("\\r\\n", "\\n")
        return run
    for client in ("claude", "codex", "kimi", "opencode"):
        same("eventos de " + client, turn(client, "SessionStart", "session_id"))
    same("eventos de agy", turn("agy", "SessionStart", "conversationId",
                               lambda n: {"invocationNum": n, "terminationReason": "NO_TOOL_CALL"}))

    # An idle Claude Code conversation wakes up once, with either edition on the other side.
    for edition in EDITIONS:
        state = env | {"PUENTE_HOME": str(root / f"idle-{edition}")}
        data = {"cwd": str(folder), "session_id": "s"}
        hook(edition, "claude", state, data | {"hook_event_name": "SessionStart"})
        wait = sp.Popen([EXE, "hook", "--client", "claude", "--idle"], stdin=sp.PIPE, stderr=sp.PIPE, env=state)
        wait.stdin.write(json.dumps(data | {"hook_event_name": "Stop"}).encode())
        wait.stdin.close()
        other = Server("python", "codex", state)
        sender = other.tool("connect", cwd=str(folder))
        for _ in range(100):
            peer = other.tool("peers", handle=sender["handle"])["peers"][0]
            if peer["listening"]:
                break
            time.sleep(0.1)
        assert peer["listening"]
        other.tool("send", handle=sender["handle"], to="*", text="general")
        time.sleep(1.5)
        assert wait.poll() is None, "un envío general no despierta"
        other.tool("send", handle=sender["handle"], to=peer["id"], text="directo")
        assert wait.wait(10) == 2 and peer["id"] in wait.stderr.read().decode("utf-8")
        # A new prompt cancels the wait without waking anyone.
        wait = sp.Popen([EXE, "hook", "--client", "claude", "--idle"], stdin=sp.PIPE, stderr=sp.PIPE, env=state)
        wait.stdin.write(json.dumps(data | {"hook_event_name": "Stop"}).encode())
        wait.stdin.close()
        time.sleep(1)
        hook(edition, "claude", state, data | {"hook_event_name": "UserPromptSubmit"})
        assert wait.wait(10) == 0
        other.close()
        print("bien   despertar con hooks de", edition)
    # The wait must not outlive the program that started it.
    code = ("import subprocess as sp,sys;p=sp.Popen([sys.argv[1],'hook','--client','claude','--idle'],stdin=sp.PIPE);"
            "p.stdin.write(sys.argv[2].encode());p.stdin.close();import time;time.sleep(1.5);print(p.pid)")
    data = json.dumps({"cwd": str(folder), "session_id": "h", "hook_event_name": "Stop"})
    pid = sp.run([sys.executable, "-c", code, EXE, data], env=env, capture_output=True, text=True).stdout.strip()
    time.sleep(2)
    left = sp.run(["tasklist", "/FI", "PID eq " + pid, "/NH"], capture_output=True, text=True, errors="replace").stdout
    assert pid and "puente.exe" not in left, left
    print("bien   la espera termina con su programa")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as temp:
        main(Path(temp).resolve())
