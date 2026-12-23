// Written by Nexo Terminal. Turn it off in its settings.
// Installed with absolute paths. Only session metadata goes to the local hook.
// Never interpolate a prompt, a path or a message into a shell command.
import { execFile } from "node:child_process"

const exe = __PUENTE_EXE__
const args = ["hook", "--client", "opencode"]

function context(sessionID, cwd, event = "SessionStart") {
  if (!sessionID || !cwd || process.env.PUENTE_DISABLE_HOOKS === "1") {
    return Promise.resolve("")
  }
  return new Promise((resolve) => {
    const child = execFile(exe, args, { windowsHide: true, timeout: 2200, maxBuffer: 8192 },
      (error, stdout) => {
        if (error || !stdout) return resolve("")
        try {
          const message = JSON.parse(stdout).hookSpecificOutput?.additionalContext
          resolve(typeof message === "string" ? message : "")
        } catch {
          resolve("")
        }
      })
    child.stdin.on("error", () => resolve(""))
    child.stdin.end(JSON.stringify({ session_id: sessionID, cwd, hook_event_name: event }))
  })
}

export default {
  id: "puente-notifications",
  async server({ directory }) {
    return {
      async "experimental.chat.system.transform"({ sessionID }, output) {
        const text = await context(sessionID, directory)
        if (text) output.system.push(text)
      },
      async "shell.env"({ sessionID }, output) {
        if (sessionID && process.env.PUENTE_DISABLE_HOOKS !== "1") {
          output.env.OPENCODE_SESSION_ID = sessionID
          output.env.PUENTE_CLIENT = "opencode"
        }
      },
      async event({ event }) {
        if (event.type === "session.deleted") {
          await context(event.properties?.info?.id, directory, "SessionEnd")
        }
      }
    }
  },
  async setup(ctx) {
    await ctx.session.hook("context", async (event) => {
      const session = event.session
      const text = await context(session?.id || event.sessionID, session?.directory || ctx.location.directory)
      if (text) event.system.push({ type: "text", text })
    })
  }
}
